//! The board check: places the parts, routes the copper, and has the proved crate judge every distance, joint and width.

use crate::draw::{number, schematic, Drawn};
use board::{limits, width_for, Kind};
use device::Device;
use units::Quantity;
use drawing::api;
use drawing::design::Design;
use drawing::units::millimetres;
use json::{object, text, Json};
use layout::place::{place, Block, Group, Placed, Task as Placing};
use layout::route::{route, Net, Piece, Routed, Shape, Task as Routing, DRILL, VIA};
use layout::Area;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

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
                    // A chip with many pins needs space for what leaves it.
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
    let (mut weights, mut flat, mut all) = (Vec::new(), Vec::new(), Vec::new());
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
        all.push((nets.kinds[n], nets.stands[n], wide / 2.0));
        n += 1;
    }
    Ok(Placing { width: mm(design.width), height: mm(design.height), blocks: blocks(device, design, nets)?, weights, flat, nets: all, moves })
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
fn routing(device: &Device, design: &Design, nets: &Nets, tries: usize, turns: u64) -> Result<Routing, String> {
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
    Ok(Routing { width: design.width, height: design.height, nets: all, quiet, tries, turns })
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
pub fn search(device: &Device, seeds: &Vec<u64>, moves: usize, tries: usize, turns: u64, enough: usize) -> Result<(Drawn, Option<String>), String> {
    let drawn = schematic(device)?;
    let known = nets(drawn.design()?)?;
    let mut wide = String::new();
    let mut n = 0;
    while n < drawn.design()?.nets.len() {
        if known.widths[n] > 0 {
            wide.push_str(&format!(" {} {:.2}", drawn.design()?.nets[n].name, known.widths[n] as f64 / 1.0e6));
        }
        n += 1;
    }
    say!("  nets whose current sets their width, in mm:{}", wide);
    // Each worker takes the next seed, until enough boards have all their joints.
    let cores = match thread::available_parallelism() {
        Ok(count) => count.get(),
        Err(_) => 4,
    };
    let next = Arc::new(AtomicUsize::new(0));
    let whole = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    while handles.len() < cores && handles.len() < seeds.len() {
        let (mine, device) = (seeds.clone(), device.copy());
        let (next, whole) = (next.clone(), whole.clone());
        handles.push(thread::spawn(move || {
            let mut found = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= mine.len() || whole.load(Ordering::SeqCst) >= enough {
                    return found;
                }
                let began = Instant::now();
                match build(&device, mine[k], moves, tries, turns) {
                    Ok((placed, drawn, routed)) => {
                        println!("  seed {}: {} joints open after {} routes, {:.0} mm of nets, {} crossings, {:.0} s, pads {:.1} mm in the way, parts {:.1}", mine[k], routed.left(), routed.tries, placed.length, placed.crossed, began.elapsed().as_secs_f64(), placed.tight, placed.clash);
                        if routed.left() == 0 {
                            let _ = whole.fetch_add(1, Ordering::SeqCst);
                        }
                        found.push((routed.left(), pieces(&routed), mine[k], drawn, routed));
                    }
                    Err(fault) => say!("  seed {}: {}", mine[k], fault),
                }
            }
        }));
    }
    let mut all = Vec::new();
    for handle in handles {
        match handle.join() {
            Ok(found) => {
                for one in found {
                    all.push(one);
                }
            }
            Err(never) => match never {},
        }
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
        {
            say!("  seed {}: {}", seed, match &fault { Some(fault) => fault.as_str(), None => "released" });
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

/// What is known of a board that copper is added to: whether the proved crate takes it as it is, and how many items it checks there. Copper
/// comes last in its list, so a board with more of it is taken if this one is and what is new keeps its distances.
struct Known {
    taken: bool,
    items: usize,
}

impl Known {
    fn new(design: &Design) -> Known {
        Known { taken: api::admitted(design).is_ok(), items: api::items(design).unwrap_or(0) }
    }

    /// Whether the board would be taken with one more edit that adds copper.
    fn takes(&self, drawn: &Drawn, tool: &str, args: &Json) -> bool {
        let mut trial = drawn.design.clone();
        self.taken && api::apply(&mut trial, tool, args).is_ok() && match &trial {
            Some(design) => api::takes_more(design, self.items),
            None => false,
        }
    }

    /// Adds a piece of copper, and looks at the board as it is then.
    fn add(&mut self, drawn: &mut Drawn, tool: &str, args: Json) -> Result<(), String> {
        let _ = drawn.edit(tool, args)?;
        let design = drawn.design()?;
        self.taken = self.taken && api::takes_more(design, self.items);
        self.items = api::items(design).unwrap_or(0);
        Ok(())
    }
}

/// Adds a piece of copper if it is far enough from everything else.
fn fits(known: &mut Known, drawn: &mut Drawn, tool: &str, args: Json) -> bool {
    known.takes(drawn, tool, &args) && known.add(drawn, tool, args).is_ok()
}

/// Spreads the heat of the parts that stand on a block of the box: copper grows from each tab on both faces as far as it
/// may, and plated holes go through the tab where the rules allow them. Each piece is an edit like any other, so one that
/// comes too close to something is refused, and then it is left out.
pub fn cool(device: &Device, drawn: &mut Drawn) -> Result<(usize, usize), String> {
    // A device whose case has no blocks for its parts to stand on has nothing to spread the heat to.
    if !device.has("box.blocks") {
        return Ok((0, 0));
    }
    let long = |name: &str| device.get(&format!("box.blocks.{}", name), Quantity::Length);
    let (grow, swinging, pitch) = (long("grow")?, long("grow_swinging")?, long("pitch")?);
    let known = nets(drawn.design()?)?;
    let quiet = routing(device, drawn.design()?, &known, 1, 1)?.quiet;
    let mut tabs = Vec::new();
    for name in device.list("box.blocks.parts")? {
        let Json::Text(name) = name else {
            return Err(String::from("box.blocks.parts holds something that is no name"));
        };
        let design = drawn.design()?;
        for part in &design.parts {
            let (true, Some(place), Some(footprint)) = (part.name == *name, &part.place, part.footprint) else {
                continue;
            };
            // Its tab is its largest pad, if that is large.
            let mut best: Option<(drawing::design::Placed, usize)> = None;
            let kind = &design.devices[part.device];
            for pad in &design.footprints[footprint].pads {
                let mut k = 0;
                while k < kind.pins.len() && kind.pins[k].number != pad.pin {
                    k += 1;
                }
                let at = drawing::design::placed(pad, place);
                let larger = match &best {
                    Some((old, _)) => at.w * at.h > old.w * old.h,
                    None => at.w * at.h > 3_000_000_000_000,
                };
                if let (true, Some(net)) = (larger, part.nets[k]) {
                    best = Some((at, net));
                }
            }
            if let Some(best) = best {
                tabs.push(best);
            }
        }
    }
    let mut board = Known::new(drawn.design()?);
    let (mut holes, mut plates) = (0, 0);
    for (at, net) in tabs {
        let name = drawn.design()?.nets[net].name.clone();
        let place = |value: i64| number(millimetres(value));
        let (x0, x1, y0, y1) = (at.x - at.w / 2, at.x + at.w / 2, at.y - at.h / 2, at.y + at.h / 2);
        let mut through = 0;
        // Holes help only if they reach copper on the back.
        let behind = object(vec![
            ("net", text(&name)), ("x0", place(x0)), ("y0", place(y0)), ("x1", place(x1)), ("y1", place(y1)), ("side", text("back")),
        ]);
        let reaches = board.takes(drawn, "add_plate", &behind);
        if known.widths[net] == 0 && reaches {
            let (nx, ny) = ((at.w - 1_000_000) / pitch + 1, (at.h - 1_000_000) / pitch + 1);
            for j in 0..ny {
                for i in 0..nx {
                    let (x, y) = (at.x + (2 * i - nx + 1) * pitch / 2, at.y + (2 * j - ny + 1) * pitch / 2);
                    let hole = object(vec![("net", text(&name)), ("x", place(x)), ("y", place(y)), ("size", place(VIA)), ("drill", place(DRILL))]);
                    if fits(&mut board, drawn, "add_via", hole) {
                        through += 1;
                    }
                }
            }
        }
        holes += through;
        let mut most = grow;
        for swings in device.list("box.blocks.swinging")? {
            if let Json::Text(swings) = swings {
                most = if *swings == name { swinging } else { most };
            }
        }
        for back in [false, true] {
            if back && through == 0 {
                continue;
            }
            let plate = |x0: i64, y0: i64, x1: i64, y1: i64| object(vec![
                ("net", text(&name)), ("x0", place(x0)), ("y0", place(y0)), ("x1", place(x1)), ("y1", place(y1)),
                ("side", text(if back { "back" } else { "front" })),
            ]);
            let free = |board: &Known, drawn: &Drawn, at: [i64; 4]| -> bool {
                for area in &quiet {
                    if !back && at[0] < area.x1 && area.x0 < at[2] && at[1] < area.y1 && area.y0 < at[3] {
                        return false;
                    }
                }
                board.takes(drawn, "add_plate", &plate(at[0], at[1], at[2], at[3]))
            };
            let whole = [x0, y0, x1, y1];
            if back && !free(&board, drawn, whole) {
                continue;
            }
            // From the whole tab first, and then from each half of it, so that the copper can go round a corner.
            let (mx, my) = ((x0 + x1) / 2, (y0 + y1) / 2);
            let starts = [whole, [x0, y0, mx, y1], [mx, y0, x1, y1], [x0, y0, x1, my], [x0, my, x1, y1]];
            let mut laid: Vec<[i64; 4]> = Vec::new();
            for start in starts {
                let wide = known.widths[net] as i64;
                if start != whole && (start[2] - start[0] < wide || start[3] - start[1] < wide) {
                    continue;
                }
                let mut area = start;
                // Each side moves out by half a millimetre at a time, in turn, until something is in the way.
                let mut open = [true, true, true, true];
                let step = 500_000;
                let mut gone = 0;
                while gone < most {
                    gone += step;
                    for side in 0..4 {
                        if open[side] {
                            let mut next = area;
                            next[side] += if side < 2 { -step } else { step };
                            open[side] = free(&board, drawn, next);
                            if open[side] {
                                area = next;
                            }
                        }
                    }
                }
                let mut new = back || area != start;
                for old in &laid {
                    new = new && !(old[0] <= area[0] && old[1] <= area[1] && area[2] <= old[2] && area[3] <= old[3]);
                }
                if new {
                    laid.push(area);
                    board.add(drawn, "add_plate", plate(area[0], area[1], area[2], area[3]))?;
                    plates += 1;
                }
            }
        }
    }
    Ok((holes, plates))
}

/// Judges the board that is there already, and changes nothing.
pub fn judged(out: &str) -> Result<bool, String> {
    let drawn = crate::factory::replay(out)?;
    match judge(drawn.design()?) {
        None => {
            say!("board-judge: PASS");
            Ok(true)
        }
        Some(fault) => {
            say!("board-judge: FAIL. {}", fault);
            Ok(false)
        }
    }
}

/// Writes the released board for KiCad, with the rules that the proved crate held it to. KiCad is a yardstick here, and
/// no part of the twin.
pub fn kicad(out: &str) -> Result<bool, String> {
    let drawn = crate::factory::replay(out)?;
    let design = drawn.design()?;
    let (released, sound) = api::try_release(design, api::admitted(design)?)?;
    let folder = format!("{}/kicad", out);
    super::trip::save(&folder, "board.kicad_pcb", &drawing::kicad::board(design, &released, &sound))?;
    super::trip::save(&folder, "board.kicad_dru", &drawing::kicad::rules(design))?;
    super::trip::save(&folder, "board.kicad_pro", &drawing::kicad::project(design))?;
    say!("kicad: written to {}", folder);
    Ok(true)
}

/// Cools the board that is there already.
pub fn cooled(device: &Device, out: &str) -> Result<bool, String> {
    let mut drawn = crate::factory::replay(out)?;
    finish(device, out, &mut drawn)
}

fn finish(device: &Device, out: &str, drawn: &mut Drawn) -> Result<bool, String> {
    let (holes, plates) = cool(device, drawn)?;
    say!("  for the heat: {} plated holes under tabs, and {} plates of copper round them", holes, plates);
    super::trip::save(out, "board.jsonl", &drawn.log)?;
    super::trip::save(out, "board.svg", &drawing::view::draw(drawn.design()?, ""))?;
    match judge(drawn.design()?) {
        None => {
            say!("board: PASS. Every distance, joint and width holds");
            Ok(true)
        }
        Some(fault) => {
            say!("board: FAIL. {}", fault);
            Ok(false)
        }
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

/// Places the parts and routes the copper, all from one seed.
fn build(device: &Device, seed: u64, moves: usize, tries: usize, turns: u64) -> Result<(Placed, Drawn, Routed), String> {
    let mut drawn = schematic(device)?;
    let known = nets(drawn.design()?)?;
    let placed = place(&placing(device, drawn.design()?, &known, moves)?, seed);
    put(&mut drawn, &placed)?;
    let routed = route(&routing(device, drawn.design()?, &known, tries, turns)?);
    Ok((placed, drawn, routed))
}

/// A revision of a board can keep the places of the board before it, so that the two are compared like for like.
/// `board.like.places` names the folder where that board was released, and `board.like.but` says where each part goes that
/// moves. The copper is all routed afresh, and the proved crate judges it as it judges any other board.
fn like(device: &Device, out: &str, tries: usize, turns: u64) -> Result<bool, String> {
    let began = Instant::now();
    let mut drawn = schematic(device)?;
    let known = nets(drawn.design()?)?;
    let before = crate::factory::replay(device.text("board.like.places")?)?;
    let mut places = Vec::new();
    for part in &drawn.design()?.parts {
        let moved = format!("board.like.but.{}", part.name);
        if device.has(&moved) {
            let at = |axis: &str| -> Result<i64, String> { device.get(&format!("{}.{}", moved, axis), Quantity::Length) };
            places.push((part.name.clone(), at("x")?, at("y")?, device.count(&format!("{}.turn", moved))?));
            continue;
        }
        let mut found = None;
        for old in &before.design()?.parts {
            if let (true, Some(place)) = (old.name == part.name, &old.place) {
                found = Some((part.name.clone(), place.x, place.y, place.turns as i64 * 90));
            }
        }
        match found {
            Some(place) => places.push(place),
            None => return Err(format!("{} has no place on the board before, and board.like.but gives it none", part.name)),
        }
    }
    for (name, x, y, turn) in &places {
        drawn.edit("place_part", object(vec![
            ("part", text(name)),
            ("x", number(millimetres(*x))),
            ("y", number(millimetres(*y))),
            ("turn", number(format!("{}", turn))),
        ]))?;
    }
    let routed = route(&routing(device, drawn.design()?, &known, tries, turns)?);
    println!("  places kept from {}: {} joints open after {} routes, {:.0} s", device.text("board.like.places")?, routed.left(), routed.tries, began.elapsed().as_secs_f64());
    lay(&mut drawn, &routed)?;
    super::trip::save(out, "board-routed.jsonl", &drawn.log)?;
    if let Some(fault) = judge(drawn.design()?) {
        super::trip::save(out, "board.svg", &drawing::view::draw(drawn.design()?, ""))?;
        println!("board: FAIL. {}", fault);
        return Ok(false);
    }
    finish(device, out, &mut drawn)
}

fn pieces(routed: &Routed) -> usize {
    let mut count = 0;
    for copper in &routed.copper {
        count += copper.len();
    }
    count
}

/// The seed that the device file keeps for its board. `board-search` finds one.
pub fn seed(device: &Device) -> Result<u64, String> {
    match device.text("board.seed")?.parse::<u64>() {
        Ok(seed) => Ok(seed),
        Err(_) => Err("board.seed is not a whole number".to_string()),
    }
}

/// The seeds from one to another.
pub fn span(first: u64, last: u64) -> Vec<u64> {
    let mut seeds = Vec::new();
    let mut seed = first;
    while seed <= last {
        seeds.push(seed);
        seed += 1;
    }
    seeds
}

/// The station. A board that can be routed takes a few hundred routes. One that can't takes all the tries and turns it's given,
/// so a search over many seeds gives each of them few.
pub fn station(device: &Device, out: &str, seeds: &Vec<u64>, tries: usize, turns: u64, enough: usize) -> Result<bool, String> {
    if device.has("board.like.places") {
        return like(device, out, tries, turns);
    }
    let (mut drawn, fault) = search(device, seeds, 1_500_000, tries, turns, enough)?;
    super::trip::save(out, "board-routed.jsonl", &drawn.log)?;
    if let Some(fault) = fault {
        super::trip::save(out, "board.svg", &drawing::view::draw(drawn.design()?, ""))?;
        say!("board: FAIL. {}", fault);
        return Ok(false);
    }
    finish(device, out, &mut drawn)
}
