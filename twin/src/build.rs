//! The board room: places the parts, routes the copper, and has the proved crate judge every distance, joint and width.

use crate::draw::{number, schematic, Drawn};
use board::{limits, width_for, Kind};
use device::Device;
use drawing::api;
use drawing::design::Design;
use drawing::units::millimetres;
use json::{object, text, Json};
use layout::place::{place, Block, Group, Placed, Task as Placing};
use layout::route::{route, Net, Piece, Routed, Shape, Task as Routing, DRILL, VIA};
use layout::Area;
use std::thread;

/// What the proved crate's numbers say of each net: its kind, its stand and how wide its copper has to be.
struct Nets {
    kinds: Vec<Kind>,
    stands: Vec<usize>,
    widths: Vec<u32>,
    /// The net of each pin, and where each part's pins start.
    pins: Vec<usize>,
    starts: Vec<usize>,
}

fn nets(design: &Design) -> Result<Nets, String> {
    let (flat, names) = design.flat()?;
    let found = match limits(&flat) {
        Ok(found) => found,
        Err(fault) => return Err(drawing::design::explain(fault, &names)),
    };
    let mut widths = Vec::new();
    for milliamps in &found {
        // A net that no fuse feeds, and that nobody stated a current for, has no limit.
        if *milliamps == 0 {
            widths.push(0);
            continue;
        }
        match width_for(*milliamps) {
            Some(width) => widths.push(width),
            None => return Err(format!("no copper here is wide enough for {} mA", milliamps)),
        }
    }
    let mut pins = Vec::new();
    for pin in &flat.pins {
        pins.push(pin.net);
    }
    let mut starts = Vec::new();
    let mut sum = 0;
    for part in &design.parts {
        starts.push(sum);
        sum += part.nets.len();
    }
    Ok(Nets { kinds: flat.nets.clone(), stands: flat.stands.clone(), widths, pins, starts })
}

/// How wide the router makes a net's copper: what its current asks, and 0.25 mm at least.
fn made(width: u32) -> i64 {
    if width > 250_000 { width as i64 } else { 250_000 }
}

fn mm(nanometres: i64) -> f64 {
    nanometres as f64 / 1.0e6
}

/// Each part as the placer sees it.
fn blocks(device: &Device, design: &Design, nets: &Nets) -> Result<Vec<Block>, String> {
    let mut all = Vec::new();
    let mut p = 0;
    for part in &design.parts {
        let Some(footprint) = part.footprint else {
            return Err(format!("{} has no footprint", part.name));
        };
        let land = &design.footprints[footprint];
        let kind = &design.devices[part.device];
        let body = match land.body {
            Some((x0, y0, x1, y1)) => Area { x0: mm(x0), y0: mm(y0), x1: mm(x1), y1: mm(y1) },
            None => return Err(format!("{} has no body", land.name)),
        };
        let mut groups: Vec<Group> = Vec::new();
        let mut pads = Vec::new();
        for pad in &land.pads {
            let pin = kind.pin(&pad.pin)?;
            let net = nets.pins[nets.starts[p] + pin];
            let (x, y, w, h) = (mm(pad.x), mm(pad.y), mm(pad.w) / 2.0, mm(pad.h) / 2.0);
            let area = Area { x0: x - w, y0: y - h, x1: x + w, y1: y + h };
            pads.push((net, x, y));
            let heavy = nets.widths[net] > 250_000;
            let mut k = 0;
            while k < groups.len() {
                let group = &groups[k];
                // Wide nets count one by one, and the others with their like.
                let same = if heavy { group.net == net } else { group.net == usize::MAX };
                if same && board::distance(group.kind, nets.kinds[net]) == board::distance(nets.kinds[net], nets.kinds[net])
                    && board::edge(group.kind) == board::edge(nets.kinds[net])
                    && group.stand == nets.stands[net]
                {
                    break;
                }
                k += 1;
            }
            if k < groups.len() {
                groups[k].area = groups[k].area.around(&area);
            } else {
                groups.push(Group {
                    area,
                    kind: nets.kinds[net],
                    stand: nets.stands[net],
                    net: if heavy { net } else { usize::MAX },
                    // A chip with many pins needs room for what leaves it.
                    room: if heavy { 0.5 + 0.4 * mm(nets.widths[net] as i64) } else { 0.35 + 0.05 * kind.pins.len() as f64 },
                });
            }
        }
        let edge = match device.text(&format!("board.edges.{}", part.name)) {
            Ok("left") => 1,
            Ok("right") => 2,
            _ => 0,
        };
        all.push(Block { body, groups, pads, edge });
        p += 1;
    }
    Ok(all)
}

fn placing(device: &Device, design: &Design, nets: &Nets, moves: usize) -> Result<Placing, String> {
    let (mut weights, mut flat) = (Vec::new(), Vec::new());
    let mut counts: Vec<usize> = Vec::new();
    for _ in &nets.kinds {
        counts.push(0);
    }
    for net in &nets.pins {
        counts[*net] += 1;
    }
    let mut n = 0;
    while n < nets.kinds.len() {
        // A wide net is in the way of the others, so its length counts more. A supply with many pins counts less.
        let wide = nets.widths[n] as f64 / 1.0e6;
        let many = if counts[n] > 8 { 0.4 } else { 1.0 };
        weights.push((1.0 + 1.5 * wide) * many);
        flat.push(nets.widths[n] > 250_000);
        n += 1;
    }
    Ok(Placing { width: mm(design.width), height: mm(design.height), blocks: blocks(device, design, nets)?, weights, flat, moves })
}

/// Puts the placer's places into the drawing.
fn put(drawn: &mut Drawn, placed: &Placed) -> Result<(), String> {
    let mut names = Vec::new();
    for part in &drawn.design()?.parts {
        names.push(part.name.clone());
    }
    let mut k = 0;
    while k < names.len() {
        let spot = &placed.spots[k];
        let whole = |value: f64| millimetres((value * 10.0 + 0.5) as i64 * 100_000);
        drawn.edit("place_part", object(vec![
            ("part", text(&names[k])),
            ("x", number(whole(spot.x))),
            ("y", number(whole(spot.y))),
            ("turn", number(format!("{}", spot.turns * 90))),
        ]))?;
        k += 1;
    }
    Ok(())
}

/// What the router has to join, once the parts are in place.
fn routing(device: &Device, design: &Design, nets: &Nets, tries: usize) -> Result<Routing, String> {
    let (flat, _) = design.flat()?;
    let mut all = Vec::new();
    let mut n = 0;
    while n < nets.kinds.len() {
        all.push(Net {
            kind: nets.kinds[n],
            stand: nets.stands[n],
            width: made(nets.widths[n]),
            heavy: nets.widths[n] > 0,
            pads: Vec::new(),
            inner: Vec::new(),
        });
        n += 1;
    }
    for item in &flat.items {
        let radius = item.radius as i64;
        all[item.net].pads.push(Shape {
            x0: item.core.x0 as i64 - radius,
            y0: item.core.y0 as i64 - radius,
            x1: item.core.x1 as i64 + radius,
            y1: item.core.y1 as i64 + radius,
            front: item.front,
            back: item.back,
        });
        all[item.net].inner.push(Shape {
            x0: item.inner.x0 as i64,
            y0: item.inner.y0 as i64,
            x1: item.inner.x1 as i64,
            y1: item.inner.y1 as i64,
            front: item.front,
            back: item.back,
        });
    }
    let mut quiet = Vec::new();
    for part in &design.parts {
        let (Some(place), Some(footprint)) = (&part.place, part.footprint) else {
            continue;
        };
        let land = &design.footprints[footprint];
        if !device.has(&format!("lands.{}.quiet", land.name)) {
            continue;
        }
        if let Some((x0, y0, x1, y1)) = land.body {
            let (ax, ay) = drawing::design::turn(x0, y0, place.turns);
            let (bx, by) = drawing::design::turn(x1, y1, place.turns);
            let ((x0, x1), (y0, y1)) = (drawing::design::order(ax, bx), drawing::design::order(ay, by));
            quiet.push(Shape { x0: place.x + x0, y0: place.y + y0, x1: place.x + x1, y1: place.y + y1, front: true, back: false });
        }
    }
    Ok(Routing { width: design.width, height: design.height, nets: all, quiet, tries })
}

/// Puts the router's copper into the drawing.
fn lay(drawn: &mut Drawn, routed: &Routed) -> Result<(), String> {
    let mut names = Vec::new();
    for net in &drawn.design()?.nets {
        names.push(net.name.clone());
    }
    let mut n = 0;
    while n < names.len() {
        for piece in &routed.copper[n] {
            let place = |value: i64| number(millimetres(value));
            match piece {
                Piece::Plate(shape) => {
                    drawn.edit("add_plate", object(vec![
                        ("net", text(&names[n])),
                        ("x0", place(shape.x0)), ("y0", place(shape.y0)), ("x1", place(shape.x1)), ("y1", place(shape.y1)),
                        ("side", text(if shape.back { "back" } else { "front" })),
                    ]))?;
                }
                Piece::Track { x0, y0, x1, y1, width, back } => {
                    drawn.edit("add_track", object(vec![
                        ("net", text(&names[n])),
                        ("x0", place(*x0)), ("y0", place(*y0)), ("x1", place(*x1)), ("y1", place(*y1)),
                        ("width", place(*width)),
                        ("side", text(if *back { "back" } else { "front" })),
                    ]))?;
                }
                Piece::Via { x, y } => {
                    drawn.edit("add_via", object(vec![
                        ("net", text(&names[n])),
                        ("x", place(*x)), ("y", place(*y)),
                        ("size", place(VIA)), ("drill", place(DRILL)),
                    ]))?;
                }
            }
        }
        n += 1;
    }
    Ok(())
}

/// Places that cross or overlap come last.
fn worth(placed: &Placed) -> f64 {
    placed.length + 100.0 * placed.clash + 300.0 * placed.crossed as f64
}

pub struct Try {
    pub seed: u64,
    pub placed: Placed,
    pub routed: Option<Routed>,
}

/// Places the parts from several seeds at once, and routes the best of them.
pub fn search(device: &Device, seeds: &Vec<u64>, moves: usize, routes: usize, tries: usize, loud: bool) -> Result<(Drawn, Option<String>), String> {
    let drawn = schematic(device)?;
    let known = nets(drawn.design()?)?;
    if loud {
        let mut wide = String::new();
        let mut n = 0;
        while n < drawn.design()?.nets.len() {
            if known.widths[n] > 0 {
                wide.push_str(&format!(" {} {:.2}", drawn.design()?.nets[n].name, known.widths[n] as f64 / 1.0e6));
            }
            n += 1;
        }
        println!("  nets whose current sets their width, in mm:{}", wide);
    }
    let mut handles = Vec::new();
    for seed in seeds {
        let task = placing(device, drawn.design()?, &known, moves)?;
        let seed = *seed;
        handles.push(thread::spawn(move || Try { seed, placed: place(&task, seed), routed: None }));
    }
    let mut found = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok(one) => found.push(one),
            Err(never) => match never {},
        }
    }
    found.sort_by(|a, b| worth(&a.placed).total_cmp(&worth(&b.placed)));
    let mut handles = Vec::new();
    let mut k = 0;
    for one in found {
        if loud {
            println!("  seed {}: {:.0} mm of nets, parts in each other's way by {:.2} mm, {} crossings of wide nets", one.seed, one.placed.length, one.placed.clash, one.placed.crossed);
        }
        if k < routes {
            let mut drawn = schematic(device)?;
            put(&mut drawn, &one.placed)?;
            let task = routing(device, drawn.design()?, &known, tries)?;
            handles.push(thread::spawn(move || {
                let routed = route(&task);
                (one, drawn, routed)
            }));
        }
        k += 1;
    }
    let mut all = Vec::new();
    for handle in handles {
        let (one, drawn, routed) = match handle.join() {
            Ok(done) => done,
            Err(never) => match never {},
        };
        let mut open = 0;
        for (_, pads) in &routed.open {
            open += pads;
        }
        let mut pieces = 0;
        for copper in &routed.copper {
            pieces += copper.len();
        }
        if loud {
            let mut left = String::new();
            for (net, pads) in &routed.open {
                if left.len() < 60 {
                    let name = if *net < drawn.design()?.nets.len() { drawn.design()?.nets[*net].name.clone() } else { String::from("?") };
                    left.push_str(&format!(" {} ({})", name, pads));
                }
            }
            println!("  seed {}: {} joints open after {} routes, {} pieces{}", one.seed, open, routed.tries, pieces, left);
        }
        all.push((open, pieces, one.seed, drawn, routed));
    }
    // The proved crate judges each, those with the fewest open joints first.
    all.sort_by(|a, b| (a.0 * 100_000 + a.1).cmp(&(b.0 * 100_000 + b.1)));
    let mut first: Option<(Drawn, Option<String>)> = None;
    for (open, _, seed, mut drawn, routed) in all {
        if open > 0 && first.is_some() {
            break;
        }
        lay(&mut drawn, &routed)?;
        let fault = judge(drawn.design()?);
        if loud {
            println!("  seed {}: {}", seed, match &fault { Some(fault) => fault.as_str(), None => "released" });
        }
        if fault.is_none() {
            return Ok((drawn, None));
        }
        if first.is_none() {
            first = Some((drawn, fault));
        }
    }
    match first {
        Some(found) => Ok(found),
        None => Err(String::from("nothing was routed")),
    }
}

/// What the proved crate has against a board, or `None` if it releases it.
pub fn judge(design: &Design) -> Option<String> {
    let judged = match api::admitted(design) {
        Ok(admitted) => api::try_release(design, admitted),
        Err(fault) => Err(fault),
    };
    match judged {
        Ok(_) => None,
        Err(fault) => Some(format!("{}", fault)),
    }
}

/// The room.
pub fn room(device: &Device, out: &str, first: u64, last: u64) -> Result<bool, String> {
    let mut seeds = Vec::new();
    let mut seed = first;
    while seed <= last {
        seeds.push(seed);
        seed += 1;
    }
    let (drawn, fault) = search(device, &seeds, 2_000_000, 60, 12000, true)?;
    super::trip::save(out, "board.jsonl", &drawn.log)?;
    super::trip::save(out, "board.svg", &drawing::view::draw(drawn.design()?, ""))?;
    match fault {
        None => {
            println!("board: PASS. Every distance, joint and width holds");
            Ok(true)
        }
        Some(fault) => {
            println!("board: FAIL. {}", fault);
            Ok(false)
        }
    }
}
