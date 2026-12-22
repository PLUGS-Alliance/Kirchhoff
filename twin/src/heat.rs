//! The heat station: how warm each part gets in the closed box, at full power, for as long as it likes.
//!
//! The board is a grid of square cells on both faces, with the copper that really joins each cell to the next. The box's
//! floor, lid and walls are a grid too, and every part that loses much stands on its cells with its inside as one point.
//! A solver in floating point finds the temperatures. Nobody has to trust it: steady heat follows the same law as
//! current in resistors, so the proved crate `circuit` checks the temperatures against that law, node by node, and holds
//! them against what each part can take.

use crate::coarse::Coarse;
use crate::factory::replay;
use crate::findings::{most, note, Finding};
use crate::rigs::{of, wants, Rig};
use crate::trip::save;
use circuit::{in_range, Level, Rating, Resistor, Strain};
use device::amount::round;
use device::Device;
use drawing::design::{placed, turn, Design, Shape};
use json::Json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use units::Quantity;

/// What the station takes from the device file, in SI units.
#[derive(Clone)]
pub struct Set {
    cell: f64,
    side: f64,
    below: f64,
    above: f64,
    under: f64,
    wall: f64,
    board: f64,
    copper: f64,
    plating: f64,
    metal: f64,
    emissivity: f64,
    /// What a square metre inside the box radiates to the wall across from it for each kelvin, in W/(m² K). It is taken at
    /// the temperature of the air outside, which is the least that anything here has, so it is never too much.
    glow: f64,
    potting: f64,
    glass_along: f64,
    glass_through: f64,
    copper_conducts: f64,
    solder: f64,
    solder_thick: f64,
    lead_thick: f64,
    lead_long: f64,
    pin_long: f64,
    air: f64,
    /// Whether the lid gives heat to the air. Close behind a hot panel it doesn't.
    lid_open: bool,
    /// How much more each part loses than the circuit check found, as a factor.
    more: f64,
    /// The temperature that the circuit check's resistances hold for, and how much more a part loses for each kelvin above.
    warm: f64,
    slope: f64,
    board_most: f64,
    /// Blocks on the floor that come close to the board under these parts, with a soft pad between.
    blocks: Vec<String>,
    /// Parts that the lid comes down to, with the same soft pad between. A box that can be opened needs them.
    lid_blocks: Vec<String>,
    gap: f64,
    pad: f64,
    around: f64,
    clear: f64,
    /// What each part loses, in watts, and whether that grows as it warms.
    losses: Vec<(String, f64, bool)>,
}

/// A part that loses enough to be a point of its own.
struct Body {
    name: String,
    kind: String,
    inside: f64,
    ceiling: f64,
    /// How much more it loses for each kelvin above what the circuit check took.
    slope: f64,
    /// Its footprint on the board, in metres.
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    tall: f64,
    /// Its pads: the box of each, whether it goes through, and the width of its hole.
    pads: Vec<[f64; 5]>,
}

pub struct Found {
    /// Each part's name, its watts, its temperature and its ceiling, in kelvins.
    parts: Vec<(String, f64, f64, f64)>,
    board: f64,
    floor: f64,
    lid: f64,
    out: f64,
    lost: f64,
    nodes: usize,
    joints: usize,
    /// The front face's temperatures, for the picture.
    front: Vec<f64>,
    across: usize,
    verdict: Result<(), String>,
    /// The network that was solved, for ngspice.
    net: Network,
    insides: Vec<usize>,
    air: usize,
    /// What the solver found, above the air. The temperatures of `parts` are the upper limits that the check took.
    rise: Vec<f64>,
}

const ZERO: f64 = 273.15;

pub fn read(device: &Device, out: &str) -> Result<Set, String> {
    read_with(device, out, "losses.json")
}

fn read_with(device: &Device, out: &str, list: &str) -> Result<Set, String> {
    let long = |name: &str| device.si(&format!("box.{}", name), Quantity::Length);
    let conducts = |name: &str| device.si(&format!("box.{}", name), Quantity::Conductivity);
    let hot = |name: &str| device.si(&format!("box.{}", name), Quantity::Temperature);
    let share = |name: &str| device.si(&format!("box.{}", name), Quantity::Share);
    let mut losses = Vec::new();
    let path = format!("{}/{}", out, list);
    let text = match crate::kept::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Err(format!("there is no {}: run the station {} first", path, if of(device)? == Rig::SwitchedLoad { "load" } else { "circuit" })),
    };
    let found = json::parse(&text)?;
    let Json::Object(fields) = &found else {
        return Err(format!("{} holds no losses", path));
    };
    for (name, value) in fields {
        if device.has(&format!("parts.{}", name)) {
            let Json::Number(value) = value else {
                return Err(format!("{} has no number for {}", path, name));
            };
            // A loss that can't be read isn't a loss of nothing.
            let watts = match value.parse::<f64>() {
                Ok(watts) if watts >= 0.0 && watts < 1.0e6 => watts,
                _ => return Err(format!("{} gives {} W for {}, and that can't be", path, value, name)),
            };
            losses.push((name.clone(), watts, true));
        }
    }
    for (name, _) in device.fields("box.losses")? {
        losses.push((name.clone(), device.si(&format!("box.losses.{}", name), Quantity::Power)?, false));
    }
    // `parts` are those whose copper the board check grows over a block. `floor` has more blocks, under parts whose copper
    // stays as it is, and `lid` has the parts that the lid comes down to.
    // A box with no blocks has none of them, and then their figures are of nothing.
    let (mut blocks, mut lid_blocks) = (Vec::new(), Vec::new());
    let stands = device.has("box.blocks");
    // Between two faces of one emissivity e that look at each other, e / (2 - e) of what a black pair would pass goes over.
    // A box that gives no figure for its inside radiates nothing there: its parts then come out too warm, and not too cool. A box that
    // is filled gives none, since nothing shines through what fills it.
    let glow = if device.has("box.inside_emissivity") {
        let e = share("inside_emissivity")?;
        4.0 * 5.670374e-8 * hot("air")?.powi(3) * e / (2.0 - e)
    } else {
        0.0
    };
    let block = |name: &str| if stands { long(&format!("blocks.{}", name)) } else { Ok(0.0) };
    for list in ["parts", "floor", "lid"] {
        let path = format!("box.blocks.{}", list);
        if (list != "parts" || !stands) && !device.has(&path) {
            continue;
        }
        for name in device.list(&path)? {
            let Json::Text(name) = name else {
                return Err(format!("{} holds something that is no name", path));
            };
            // A pad on nothing would cool nothing, and the station would say so of the wrong part.
            if !device.has(&format!("parts.{}", name)) {
                return Err(format!("{} names {}, and there is no such part", path, name));
            }
            if list == "lid" { lid_blocks.push(name.clone()) } else { blocks.push(name.clone()) }
        }
    }
    Ok(Set {
        blocks, lid_blocks, gap: block("gap")?, pad: if stands { conducts("blocks.conducts")? } else { 0.0 }, around: block("around")?, clear: block("clear")?,
        cell: long("cell")?, side: long("side")?, below: long("below")?, above: long("above")?, under: long("under")?, wall: long("wall")?,
        board: long("board")?, copper: long("copper")?, plating: long("plating")?, metal: conducts("metal")?, emissivity: share("emissivity")?, glow,
        potting: conducts("potting")?, glass_along: conducts("glass_along")?, glass_through: conducts("glass_through")?,
        copper_conducts: conducts("copper_conducts")?, solder: conducts("solder")?, solder_thick: long("solder_thick")?,
        lead_thick: long("lead_thick")?, lead_long: long("lead_long")?, pin_long: long("pin_long")?, air: hot("air")?,
        lid_open: device.text("box.lid")? == "open", more: 1.0 + share("more")?, warm: hot("warm")?, slope: share("slope")?, board_most: hot("board_most")?,
        losses,
    })
}

/// A network of heat: points with what is fed in, and what joins them in whole thousandths of a kelvin per watt, just
/// as the proved check takes it.
struct Network {
    feeds: Vec<f64>,
    joints: Vec<(usize, usize, u64)>,
}

impl Network {
    fn point(&mut self) -> usize {
        self.feeds.push(0.0);
        self.feeds.len() - 1
    }

    /// Joins two points by a conductance in watts per kelvin. One below a millionth is left out, which only makes the
    /// parts warmer.
    fn join(&mut self, a: usize, b: usize, open: f64) {
        if open > 1.0e-6 && a != b {
            let resists = (1000.0 / open + 0.5) as u64;
            self.joints.push((a, b, if resists == 0 { 1 } else { resists }));
        }
    }

    /// The joints again, point by point: where each point's own begin, and for each the other end and its conductance. A point's joints
    /// stand in the order of the list. Rounding makes a sum depend on its order, so this gives the same bits as going down the list.
    fn rows(&self, opens: &Vec<f64>) -> Rows {
        let n = self.feeds.len();
        let mut first = vec![0usize; n + 1];
        for (a, b, _) in &self.joints {
            first[*a + 1] += 1;
            first[*b + 1] += 1;
        }
        let mut k = 0;
        while k < n {
            first[k + 1] += first[k];
            k += 1;
        }
        let mut next = first.clone();
        let mut ends = vec![(0u32, 0.0f64); 2 * self.joints.len()];
        for ((a, b, _), open) in self.joints.iter().zip(opens.iter()) {
            ends[next[*a]] = (*b as u32, *open);
            next[*a] += 1;
            ends[next[*b]] = (*a as u32, *open);
            next[*b] += 1;
        }
        Rows { first, ends }
    }

    /// The temperatures above the air, by conjugate gradients. `air` is the one point that is held. Smaller copies of the network say where
    /// each step goes: see `coarse`.
    ///
    /// It ends when no point is out of balance by more than a ten thousand millionth of a kelvin's worth of its own conductance.
    fn solve(&self, feeds: &Vec<f64>, air: usize, start: &Vec<f64>) -> Vec<f64> {
        let n = self.feeds.len();
        let mut own = vec![0.0f64; n];
        let mut opens = Vec::new();
        for (a, b, r) in &self.joints {
            let g = 1000.0 / *r as f64;
            own[*a] += g;
            own[*b] += g;
            opens.push(g);
        }
        let rows = self.rows(&opens);
        let (mut first, mut ends, mut ground) = (vec![0usize; n + 1], Vec::with_capacity(rows.ends.len()), vec![0.0f64; n]);
        for k in 0..n {
            for (other, open) in &rows.ends[rows.first[k]..rows.first[k + 1]] {
                if k == air {
                    continue;
                }
                if *other as usize == air {
                    ground[k] += *open;
                } else {
                    ends.push((*other, *open));
                }
            }
            first[k + 1] = ends.len();
        }
        let mut coarse = Coarse::new(first, ends, ground);
        let mut x = start.clone();
        x[air] = 0.0;
        let (mut q, mut left, mut z, mut p) = (vec![0.0f64; n], vec![0.0f64; n], vec![0.0f64; n], vec![0.0f64; n]);
        rows.flows(&x, air, &mut q);
        // The worst that any point is out of balance, against its own conductance.
        let mut worst = 0.0f64;
        for k in 0..n {
            left[k] = if k == air { 0.0 } else { feeds[k] - q[k] };
            own[k] = if k == air || own[k] == 0.0 { 1.0 } else { own[k] };
            let off = (left[k] / own[k]).abs();
            worst = if off > worst { off } else { worst };
        }
        let mut before = 0.0f64;
        let mut turns = 0;
        while turns < 2000 && !(worst < 1.0e-10) {
            coarse.guess(&left, &mut z);
            z[air] = 0.0;
            let mut rho = 0.0;
            for (left, z) in left.iter().zip(z.iter()) {
                rho += *left * *z;
            }
            let carry = if turns == 0 { 0.0 } else { rho / before };
            before = rho;
            for (p, z) in p.iter_mut().zip(z.iter()) {
                *p = *z + carry * *p;
            }
            let step = rho / rows.flows(&p, air, &mut q);
            worst = 0.0;
            for ((((x, left), p), q), own) in x.iter_mut().zip(left.iter_mut()).zip(p.iter()).zip(q.iter()).zip(own.iter()) {
                *x += step * *p;
                *left -= step * *q;
                let off = (*left / *own).abs();
                worst = if off > worst { off } else { worst };
            }
            turns += 1;
        }
        x
    }
}

/// A network's joints, point by point: see `Network::rows`.
struct Rows {
    first: Vec<usize>,
    ends: Vec<(u32, f64)>,
}

impl Rows {
    /// What flows out of each point at these temperatures, into `out`, with nothing at `air`. Gives the sum of each flow times its
    /// point's temperature.
    fn flows(&self, x: &Vec<f64>, air: usize, out: &mut Vec<f64>) -> f64 {
        let mut sum = 0.0;
        let mut from = 0;
        let mut k = 0;
        for ((to, here), out) in self.first.iter().skip(1).zip(x.iter()).zip(out.iter_mut()) {
            let mut flow = 0.0;
            if k != air {
                for (other, open) in &self.ends[from..*to] {
                    flow += *open * (*here - x[*other as usize]);
                }
            }
            *out = flow;
            sum += *here * flow;
            from = *to;
            k += 1;
        }
        sum
    }
}

/// How much heat a square metre of surface gives to the air for each kelvin. McAdams's figures for still air, from
/// https://www.electronics-cooling.com/2001/08/simplified-formula-for-estimating-natural-convection-heat-transfer-coefficient-on-a-flat-plate/,
/// and radiation to things as warm as the air. `figure` is 1.42 for an upright face, 1.32 for a hot face that looks up
/// and 0.59 for one that looks down.
fn film(figure: f64, long: f64, warmer: f64, air: f64, emissivity: f64) -> f64 {
    let rise = if warmer > 0.1 { warmer } else { 0.1 };
    let hot = air + rise;
    figure * (rise / long).powf(0.25) + emissivity * 5.670374e-8 * (hot * hot + air * air) * (hot + air)
}

/// Which net's copper covers each point of a face, on a fine grid. 0 is none.
fn painted(design: &Design, back: bool, wide: usize, high: usize, fine: i64) -> Vec<u16> {
    let mut face = vec![0u16; wide * high];
    let mut paint = |x0: i64, y0: i64, x1: i64, y1: i64, net: usize| {
        // A fine square counts if its middle is covered.
        let first = |v: i64| if v <= 0 { 0 } else { ((v + fine / 2 - 1) / fine) as usize };
        let last = |v: i64, most: usize| {
            let k = if v < fine / 2 { 0 } else { ((v - fine / 2) / fine + 1) as usize };
            if k < most { k } else { most }
        };
        let mut j = first(y0);
        while j < last(y1, high) {
            let mut i = first(x0);
            while i < last(x1, wide) {
                face[j * wide + i] = net as u16 + 1;
                i += 1;
            }
            j += 1;
        }
    };
    for part in &design.parts {
        if let (Some(place), Some(footprint)) = (&part.place, part.footprint) {
            for pad in &design.footprints[footprint].pads {
                if back && pad.drill == 0 {
                    continue;
                }
                let device = &design.devices[part.device];
                let mut k = 0;
                while k < device.pins.len() && device.pins[k].number != pad.pin {
                    k += 1;
                }
                if let Some(net) = part.nets[k] {
                    let at = placed(pad, place);
                    paint(at.x - at.w / 2, at.y - at.h / 2, at.x + at.w / 2, at.y + at.h / 2, net);
                }
            }
        }
    }
    for copper in &design.copper {
        let net = match copper.on {
            drawing::design::On::Net(net) => net,
            _ => continue,
        };
        match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, back: on } => {
                if *on == back {
                    paint(*x0, *y0, *x1, *y1, net);
                }
            }
            Shape::Track { x0, y0, x1, y1, width, back: on } => {
                if *on == back {
                    let long = if (x1 - x0).abs() > (y1 - y0).abs() { (x1 - x0).abs() } else { (y1 - y0).abs() };
                    let steps = long / fine + 1;
                    let mut k = 0;
                    while k <= steps {
                        let (x, y) = (x0 + (x1 - x0) * k / steps, y0 + (y1 - y0) * k / steps);
                        paint(x - width / 2, y - width / 2, x + width / 2, y + width / 2, net);
                        k += 1;
                    }
                }
            }
            Shape::Via { x, y, size, drill: _ } => paint(x - size / 2, y - size / 2, x + size / 2, y + size / 2, net),
        }
    }
    face
}

fn bodies(device: &Device, design: &Design, set: &Set) -> Result<Vec<Body>, String> {
    let mut all = Vec::new();
    for part in &design.parts {
        let kind = &design.devices[part.device].name;
        let path = format!("types.{}.heat", kind);
        if !device.has(&path) {
            continue;
        }
        let (Some(place), Some(footprint)) = (&part.place, part.footprint) else {
            continue;
        };
        let land = &design.footprints[footprint];
        let Some((x0, y0, x1, y1)) = land.body else {
            return Err(format!("{} has no outline", part.name));
        };
        let (a, b) = (turn(x0, y0, place.turns), turn(x1, y1, place.turns));
        let metres = |v: i64| v as f64 * 1.0e-9;
        let (p, q) = (drawing::design::order(a.0, b.0), drawing::design::order(a.1, b.1));
        let mut pads = Vec::new();
        for pad in &land.pads {
            let at = placed(pad, place);
            pads.push([metres(at.x), metres(at.y), metres(at.w), metres(at.h), metres(pad.drill)]);
        }
        all.push(Body {
            name: part.name.clone(), kind: kind.clone(),
            inside: device.si(&format!("{}.inside", path), Quantity::ThermalResistance)?,
            ceiling: device.si(&format!("{}.ceiling", path), Quantity::Temperature)?,
            slope: if device.has(&format!("{}.slope", path)) { device.si(&format!("{}.slope", path), Quantity::Share)? } else { set.slope },
            x0: metres(place.x + p.0), x1: metres(place.x + p.1), y0: metres(place.y + q.0), y1: metres(place.y + q.1),
            tall: device::amount::read(device.text(&format!("lands.{}.height", land.name))?, Quantity::Length)? as f64 * 1.0e-9,
            pads,
        });
    }
    Ok(all)
}

/// How much two spans share.
fn shared(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    let (low, high) = (if a0 > b0 { a0 } else { b0 }, if a1 < b1 { a1 } else { b1 });
    if high > low { high - low } else { 0.0 }
}

/// What can be made wrong on purpose in the temperatures, after the solver and before the check.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Spoiled {
    No,
    /// Every temperature is given half a kelvin too low.
    Low,
    /// One part's heat isn't fed in when the solver runs, and the check is told of it.
    Forgotten,
    /// The middle of the board is given 3 kelvins too low.
    Patch,
}

pub fn run(device: &Device, design: &Design, set: &Set, spoiled: Spoiled) -> Result<Found, String> {
    let parts = bodies(device, design, set)?;
    let (width, height) = (design.width as f64 * 1.0e-9, design.height as f64 * 1.0e-9);
    let (nx, ny) = ((width / set.cell + 0.5) as usize, (height / set.cell + 0.5) as usize);
    let times = 10;
    let fine = (set.cell * 1.0e9 + 0.5) as i64 / times as i64;
    let faces = [painted(design, false, nx * times, ny * times, fine), painted(design, true, nx * times, ny * times, fine)];
    let mut tallest = 0.0;
    for part in &parts {
        tallest = if part.tall > tallest { part.tall } else { tallest };
    }
    let lid_at = tallest + set.above;
    let tall = set.below + set.board + lid_at;
    let cells = nx * ny;
    // The points: front, back, floor and lid, cell by cell; then the walls; then each part's inside and its face; then the air.
    let mut net = Network { feeds: vec![0.0; 4 * cells], joints: Vec::new() };
    let at = |layer: usize, i: usize, j: usize| layer * cells + j * nx + i;
    let area = set.cell * set.cell;
    // Where a block comes up under the board. It keeps clear of every pin that comes through.
    let mut blocked = vec![false; cells];
    let mut pins = Vec::new();
    for part in &design.parts {
        if let (Some(place), Some(footprint)) = (&part.place, part.footprint) {
            for pad in &design.footprints[footprint].pads {
                if pad.drill > 0 {
                    let at = placed(pad, place);
                    pins.push(((at.x - at.w / 2) as f64 * 1.0e-9 - set.clear, (at.y - at.h / 2) as f64 * 1.0e-9 - set.clear,
                        (at.x + at.w / 2) as f64 * 1.0e-9 + set.clear, (at.y + at.h / 2) as f64 * 1.0e-9 + set.clear));
                }
            }
        }
    }
    for part in &parts {
        if !set.blocks.contains(&part.name) {
            continue;
        }
        let mut k = 0;
        while k < cells {
            let (x, y) = ((k % nx) as f64 * set.cell, (k / nx) as f64 * set.cell);
            let (mx, my) = (x + set.cell / 2.0, y + set.cell / 2.0);
            if mx > part.x0 - set.around && mx < part.x1 + set.around && my > part.y0 - set.around && my < part.y1 + set.around {
                let mut free = true;
                for pin in &pins {
                    free = free && shared(x, x + set.cell, pin.0, pin.2) * shared(y, y + set.cell, pin.1, pin.3) <= 0.0;
                }
                blocked[k] = blocked[k] || free;
            }
            k += 1;
        }
    }
    let mut j = 0;
    while j < ny {
        let mut i = 0;
        while i < nx {
            // Along the board: the copper that crosses from one cell to the next, and half of the board's glass.
            for (right, down) in [(1, 0), (0, 1)] {
                if i + right >= nx || j + down >= ny {
                    continue;
                }
                let mut layer = 0;
                while layer < 2 {
                    let face = &faces[layer];
                    let mut crosses = 0;
                    let mut k = 0;
                    while k < times {
                        let (ax, ay) = if right == 1 { (i * times + times - 1, j * times + k) } else { (i * times + k, j * times + times - 1) };
                        let here = face[ay * nx * times + ax];
                        let there = face[(ay + down) * nx * times + ax + right];
                        if here != 0 && here == there {
                            crosses += 1;
                        }
                        k += 1;
                    }
                    let open = set.copper_conducts * set.copper * crosses as f64 / times as f64 + set.glass_along * set.board / 2.0;
                    net.join(at(layer, i, j), at(layer, i + right, j + down), open);
                    layer += 1;
                }
                // Along the floor and the lid.
                net.join(at(2, i, j), at(2, i + right, j + down), set.metal * set.wall);
                net.join(at(3, i, j), at(3, i + right, j + down), set.metal * set.wall);
            }
            net.join(at(0, i, j), at(1, i, j), set.glass_through * area / set.board);
            let near = blocked[j * nx + i];
            net.join(at(1, i, j), at(2, i, j), if near { set.pad * area / set.gap } else { set.potting * area / set.below + set.glow * area });
            i += 1;
        }
        j += 1;
    }
    let cell_of = |x: f64, y: f64| {
        let (i, j) = ((x / set.cell) as usize, (y / set.cell) as usize);
        (if i < nx { i } else { nx - 1 }, if j < ny { j } else { ny - 1 })
    };
    // Plated holes carry heat through the board.
    let mut holes = Vec::new();
    for copper in &design.copper {
        if let Shape::Via { x, y, size: _, drill } = &copper.shape {
            holes.push((*x as f64 * 1.0e-9, *y as f64 * 1.0e-9, *drill as f64 * 1.0e-9));
        }
    }
    for part in &parts {
        for pad in &part.pads {
            if pad[4] > 0.0 {
                holes.push((pad[0], pad[1], pad[4]));
            }
        }
    }
    for (x, y, drill) in &holes {
        let (i, j) = cell_of(*x, *y);
        net.join(at(0, i, j), at(1, i, j), set.copper_conducts * 3.14159 * drill * set.plating / set.board);
    }
    // The parts. What a body covers of each cell has no potting above it.
    let mut covered = vec![0.0f64; cells];
    let (mut insides, mut tops) = (Vec::new(), Vec::new());
    for part in &parts {
        let inside = net.point();
        let face = net.point();
        insides.push(inside);
        tops.push(face);
        net.join(inside, face, 1.0 / part.inside);
        let mut j = 0;
        while j < ny {
            let mut i = 0;
            while i < nx {
                let (x0, y0) = (i as f64 * set.cell, j as f64 * set.cell);
                let over = shared(x0, x0 + set.cell, part.x0, part.x1) * shared(y0, y0 + set.cell, part.y0, part.y1);
                let mut soldered = 0.0;
                for pad in &part.pads {
                    if pad[4] > 0.0 {
                        continue;
                    }
                    let (px, py) = (shared(x0, x0 + set.cell, pad[0] - pad[2] / 2.0, pad[0] + pad[2] / 2.0), shared(y0, y0 + set.cell, pad[1] - pad[3] / 2.0, pad[1] + pad[3] / 2.0));
                    if px * py <= 0.0 {
                        continue;
                    }
                    let least = if pad[2] < pad[3] { pad[2] } else { pad[3] };
                    let under = shared(pad[0] - pad[2] / 2.0, pad[0] + pad[2] / 2.0, part.x0, part.x1) * shared(pad[1] - pad[3] / 2.0, pad[1] + pad[3] / 2.0, part.y0, part.y1);
                    if under > 0.5 * pad[2] * pad[3] {
                        // The part lies on this pad.
                        soldered += px * py;
                    } else {
                        // A lead goes out to this pad.
                        net.join(face, at(0, i, j), set.copper_conducts * least * set.lead_thick / set.lead_long * px * py / (pad[2] * pad[3]));
                    }
                }
                if soldered > 0.0 {
                    net.join(face, at(0, i, j), set.solder * soldered / set.solder_thick);
                }
                if over > soldered {
                    net.join(face, at(0, i, j), set.potting * (over - soldered) / set.under);
                }
                if over > 0.0 {
                    covered[j * nx + i] += over;
                    let open = if set.lid_blocks.contains(&part.name) { set.pad / set.gap } else { set.potting / (lid_at - part.tall) + set.glow };
                    net.join(face, at(3, i, j), open * over);
                }
                i += 1;
            }
            j += 1;
        }
        for pad in &part.pads {
            if pad[4] > 0.0 {
                // A wire through the board, a little thinner than its hole, joined to both faces.
                let (i, j) = cell_of(pad[0], pad[1]);
                let thick = 0.8 * pad[4];
                let open = set.copper_conducts * 0.785 * thick * thick / set.pin_long;
                net.join(face, at(0, i, j), open / 2.0);
                net.join(face, at(1, i, j), open / 2.0);
            }
        }
    }
    j = 0;
    while j < ny {
        let mut i = 0;
        while i < nx {
            let free = area - covered[j * nx + i];
            if free > 0.0 {
                net.join(at(0, i, j), at(3, i, j), set.potting * free / lid_at + set.glow * free);
            }
            i += 1;
        }
        j += 1;
    }
    // The walls: from the floor's edge up to the lid's, with one point halfway.
    let mut walls = Vec::new();
    let mut edge = |net: &mut Network, i: usize, j: usize| {
        let wall = net.point();
        let open = set.metal * set.wall * set.cell / (tall / 2.0 + set.side);
        net.join(at(2, i, j), wall, open);
        net.join(wall, at(3, i, j), open);
        walls.push(wall);
    };
    let mut k = 0;
    while k < nx {
        edge(&mut net, k, 0);
        edge(&mut net, k, ny - 1);
        k += 1;
    }
    k = 0;
    while k < ny {
        edge(&mut net, 0, k);
        edge(&mut net, nx - 1, k);
        k += 1;
    }
    let air = net.point();
    let n = net.feeds.len();
    let built = net.joints.len();
    // What each part loses goes in at its inside, or at its place on the board if it is small.
    let mut feeds_at: Vec<(String, usize, f64, f64)> = Vec::new();
    for (name, watts, grows) in &set.losses {
        let mut point = usize::MAX;
        let mut slope = set.slope;
        let mut k = 0;
        while k < parts.len() {
            if parts[k].name == *name {
                point = insides[k];
                slope = parts[k].slope;
            }
            k += 1;
        }
        if point == usize::MAX {
            for part in &design.parts {
                if part.name == *name {
                    if let Some(place) = &part.place {
                        let (i, j) = cell_of(place.x as f64 * 1.0e-9, place.y as f64 * 1.0e-9);
                        point = at(0, i, j);
                    }
                }
            }
        }
        if point == usize::MAX {
            return Err(format!("{} loses heat and isn't on the board", name));
        }
        feeds_at.push((name.clone(), point, watts * set.more, if *grows { slope } else { 0.0 }));
    }
    // The films and the losses follow the temperatures, so both are found in rounds.
    let mut rise = vec![0.0f64; n];
    let mut films = [8.0, 8.0, 8.0];
    let (floor_long, wall_long) = ((width + height) / 2.0, tall);
    let mut round_ = 0;
    let mean = |rise: &Vec<f64>, from: usize, count: usize| {
        let (mut sum, mut k) = (0.0, 0);
        while k < count {
            sum += rise[from + k];
            k += 1;
        }
        sum / count as f64
    };
    let mut used = films;
    let mut feeds = vec![0.0f64; n];
    while round_ < 200 {
        net.joints.truncate(built);
        let mut k = 0;
        while k < cells {
            net.join(2 * cells + k, air, films[0] * area);
            if set.lid_open {
                net.join(3 * cells + k, air, films[1] * area);
            }
            k += 1;
        }
        for wall in &walls {
            net.join(*wall, air, films[2] * set.cell * tall);
        }
        used = films;
        feeds = vec![0.0f64; n];
        for (_, point, watts, slope) in &feeds_at {
            let over = set.air + rise[*point] - set.warm;
            feeds[*point] += watts * (1.0 + if over > 0.0 { slope * over } else { 0.0 });
        }
        let next = net.solve(&feeds, air, &rise);
        let mut most = 0.0f64;
        k = 0;
        while k < n {
            let moved = (next[k] - rise[k]).abs();
            most = if moved > most { moved } else { most };
            k += 1;
        }
        rise = next;
        let mut wall_mean = 0.0;
        for wall in &walls {
            wall_mean += rise[*wall] / walls.len() as f64;
        }
        // A thousandth less than what the temperatures found would give, so that the films used are never too good.
        films = [
            0.999 * film(0.59, floor_long, mean(&rise, 2 * cells, cells), set.air, set.emissivity),
            0.999 * film(1.32, floor_long, mean(&rise, 3 * cells, cells), set.air, set.emissivity),
            0.999 * film(1.42, wall_long, wall_mean, set.air, set.emissivity),
        ];
        if most > 2000.0 {
            return Err(String::from("it runs away: the warmer it gets, the more it loses"));
        }
        // Finer than this, the rounding of the solver itself can keep it from ever coming to rest.
        if most < 1.0e-4 {
            break;
        }
        round_ += 1;
    }
    let mut verdict: Result<(), String> = Ok(());
    if round_ == 200 {
        verdict = Err(String::from("the temperatures don't settle"));
    }
    let mut k = 0;
    while k < 3 {
        if used[k] > films[k] / 0.9985 {
            verdict = Err(String::from("the films were taken too good"));
        }
        k += 1;
    }
    // The limits for the proved check. It wants each point to lose more at its upper limit than it can gain, so the solver
    // gets a little extra everywhere: enough to cover the rounding to a millionth of a kelvin.
    let mut open = vec![0.0f64; n];
    for (a, b, r) in &net.joints {
        open[*a] += 1000.0 / *r as f64;
        open[*b] += 1000.0 / *r as f64;
    }
    let (mut more, mut less) = (feeds.clone(), vec![0.0f64; n]);
    k = 0;
    while k < n {
        let extra = 3.0e-6 + 2.0e-6 * open[k];
        more[k] += extra;
        less[k] = -extra;
        k += 1;
    }
    if spoiled == Spoiled::Forgotten {
        let (_, point, _, _) = &feeds_at[0];
        more[*point] = 3.0e-6 + 2.0e-6 * open[*point];
    }
    let high = net.solve(&more, air, &rise);
    let low = net.solve(&less, air, &vec![0.0f64; n]);
    let steps = |kelvins: f64| -> u32 { (kelvins * 1.0e6 + 0.5) as u32 + 1_000_000_000 };
    let mut levels: Vec<Level> = Vec::new();
    k = 0;
    while k < n {
        let mut top = set.air + high[k];
        if spoiled == Spoiled::Low && k != air {
            top -= 0.5;
        }
        if spoiled == Spoiled::Patch && k < cells && k % nx > nx / 3 && k % nx < nx / 2 {
            top -= 3.0;
        }
        levels.push(Level { low: steps(set.air + low[k]), high: steps(top), held: k == air, feed: (feeds[k] * 1.0e6 + 1.0) as u32 });
        k += 1;
    }
    // The zero of temperature, which the ceilings are told from.
    levels.push(Level { low: 1_000_000_000, high: 1_000_000_000, held: true, feed: 0 });
    let mut resistors: Vec<Resistor> = Vec::new();
    for (a, b, r) in &net.joints {
        resistors.push(Resistor { a: *a, b: *b, least: *r, most: *r });
    }
    let mut ratings: Vec<Rating> = Vec::new();
    k = 0;
    while k < parts.len() {
        ratings.push(Rating { net: insides[k], ground: n, low: 1_000_000_000, high: steps(parts[k].ceiling) });
        k += 1;
    }
    k = 0;
    while k < 2 * cells {
        ratings.push(Rating { net: k, ground: n, low: 1_000_000_000, high: steps(set.board_most) });
        k += 1;
    }
    if verdict.is_ok() {
        verdict = match in_range(&levels, &resistors, &ratings) {
            Ok(_) => Ok(()),
            Err(Strain::TooHigh(k)) if k < parts.len() => Err(format!("{} gets to {} degC inside, over its {}", parts[k].name, round(set.air + high[insides[k]] - ZERO, 1), round(parts[k].ceiling - ZERO, 0))),
            Err(Strain::TooHigh(k)) => {
                let k = k - parts.len();
                Err(format!("the board gets to {} degC or more, at {} mm by {} mm, over its {}", round(set.air + high[k] - ZERO, 1), round((k % cells % nx) as f64 * set.cell * 1000.0, 0), round((k % cells / nx) as f64 * set.cell * 1000.0, 0), round(set.board_most - ZERO, 0)))
            }
            Err(Strain::TooLow(_)) => Err(String::from("something is colder than cold can be")),
            Err(Strain::Unproved(k)) => Err(format!("the proved check refuses the temperature of point {} of {}", k, n)),
            Err(Strain::BadResistor(k)) => Err(format!("the proved check refuses joint {}", k)),
        };
    }
    let mut found = Found {
        parts: Vec::new(), board: 0.0, floor: set.air + mean(&rise, 2 * cells, cells), lid: set.air + mean(&rise, 3 * cells, cells), out: 0.0, lost: 0.0,
        nodes: n, joints: net.joints.len(), front: Vec::new(), across: nx, verdict, insides: insides.clone(), air, rise: Vec::new(), net: Network { feeds: feeds.clone(), joints: Vec::new() },
    };
    k = 0;
    while k < 2 * cells {
        found.board = if set.air + high[k] > found.board { set.air + high[k] } else { found.board };
        if k < cells {
            found.front.push(set.air + high[k]);
        }
        k += 1;
    }
    k = 0;
    while k < parts.len() {
        found.parts.push((parts[k].name.clone(), feeds[insides[k]], set.air + high[insides[k]], parts[k].ceiling));
        k += 1;
    }
    for watts in &feeds {
        found.lost += watts;
    }
    for (a, b, r) in &net.joints {
        if *b == air {
            found.out += rise[*a] * 1000.0 / *r as f64;
        }
    }
    found.net.joints = net.joints;
    found.rise = rise;
    Ok(found)
}

/// Several boxes at once, each worked out by a thread of its own, in the order asked. None knows of another, so each comes out as it
/// does alone.
fn beside(device: &Device, design: &Design, sets: Vec<(Set, Spoiled)>) -> Vec<Result<Found, String>> {
    let cores = match thread::available_parallelism() {
        Ok(count) => count.get(),
        Err(_) => 4,
    };
    let count = sets.len();
    crate::progress::list("boxes", count);
    let all = Arc::new(sets);
    let next = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    while handles.len() < cores && handles.len() < count {
        let (all, next, device, design) = (all.clone(), next.clone(), device.copy(), design.clone());
        handles.push(thread::spawn(move || {
            let mut found = Vec::new();
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= all.len() {
                    return found;
                }
                let one = run(&device, &design, &all[k].0, all[k].1);
                crate::progress::ran(None);
                found.push((k, one));
            }
        }));
    }
    crate::verdict::in_order(handles)
}

/// The front of the board by its temperature, in the house's colours: white at the air's and ember at the warmest.
fn picture(design: &Design, set: &Set, found: &Found) -> String {
    let (w, h) = (design.width / 1_000_000, design.height / 1_000_000);
    let mut text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" font-family=\"Atkinson Hyperlegible Next, sans-serif\">\n<rect width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>\n", w, h + 8, w, h + 8);
    let mut most = set.air + 1.0;
    for one in &found.front {
        most = if *one > most { *one } else { most };
    }
    let mm = set.cell * 1000.0;
    let mut k = 0;
    while k < found.front.len() {
        let share = (found.front[k] - set.air) / (most - set.air);
        text.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#c8351b\" fill-opacity=\"{}\"/>\n",
            round((k % found.across) as f64 * mm, 2), round((k / found.across) as f64 * mm, 2), round(mm + 0.02, 2), round(mm + 0.02, 2), round(share * share, 3)));
        k += 1;
    }
    for part in &design.parts {
        for (name, _, hot, _) in &found.parts {
            if *name == part.name {
                if let Some(place) = &part.place {
                    let (x, y) = (place.x as f64 * 1.0e-6, place.y as f64 * 1.0e-6);
                    text.push_str(&format!("<text x=\"{}\" y=\"{}\" font-size=\"3.4\" text-anchor=\"middle\" fill=\"#211b18\">{} {}</text>\n", round(x, 1), round(y, 1), name, round(*hot - ZERO, 0)));
                }
            }
        }
    }
    text.push_str(&format!("<text x=\"2\" y=\"{}\" font-size=\"4\" fill=\"#675d55\">Degrees Celsius inside each part. The colour is the board: white at {}, full at {}.</text>\n</svg>\n", h + 6, round(set.air - ZERO, 0), round(most - ZERO, 0)));
    text
}

/// The station judges the heat twice. If the clamp's diodes turn off slowly, they take much of what the transformers leak. If
/// they are quick, the clamp's resistors take it. Any speed between the two loses less.
///
/// A device with no power stage has no clamp. The station `load` says what its parts lose, and that is judged once.
pub fn station(device: &Device, out: &str) -> Result<bool, String> {
    if of(device)? == Rig::SwitchedLoad {
        let (holds, all) = judged(device, out, vec![("its rated current", "losses.json", "heat")])?.remove(0);
        // A grade reads this file. Without it a plug that is too hot would read as one that nobody tried.
        let over = all.iter().filter(|one| !one.holds()).count();
        note(out, "heat", holds, &format!("{} of {} parts are over their ceiling at the rated current", over, all.len()), &all)?;
        say!("heat: {}", if holds { "PASS. The proved check takes every temperature, and each part is below its ceiling" } else { "FAIL" });
        return Ok(holds);
    }
    let both = judged(device, out, vec![("slow clamp diodes", "losses.json", "heat"), ("quick clamp diodes", "losses-clamp.json", "heat-clamp")])?;
    let holds = both.iter().all(|one| one.0);
    say!("heat: {}", if holds { "PASS. The proved check takes every temperature, and each part is below its ceiling" } else { "FAIL" });
    Ok(holds)
}

/// For each list of losses, whether the proved check takes every temperature, and what each part comes to against its ceiling. Each
/// is asked for by its title, its file and the name that its answer is kept under.
fn judged(device: &Device, out: &str, asked: Vec<(&str, &str, &str)>) -> Result<Vec<(bool, Vec<Finding>)>, String> {
    let drawn = replay(out)?;
    let design = drawn.design()?;
    let mut sets = Vec::new();
    for (_, list, _) in &asked {
        sets.push((read_with(device, out, list)?, Spoiled::No));
    }
    let answers = beside(device, design, sets.clone());
    let mut all = Vec::new();
    for (((title, _, name), (set, _)), found) in asked.into_iter().zip(sets).zip(answers) {
        say!("  with {}:", title);
        all.push(tell(out, design, &set, found?, name)?);
    }
    Ok(all)
}

fn tell(out: &str, design: &Design, set: &Set, found: Found, name: &str) -> Result<(bool, Vec<Finding>), String> {
    say!("  {} points and {} joints: {} W go in and {} W come out, with the air at {} degC", found.nodes, found.joints, round(found.lost, 2), round(found.out, 2), round(set.air - ZERO, 0));
    say!("  the box's floor is at {} degC, its lid at {}, and the board at {} at most", round(found.floor - ZERO, 1), round(found.lid - ZERO, 1), round(found.board - ZERO, 1));
    let mut text = String::from("{\n");
    let mut all = Vec::new();
    for (name, watts, hot, ceiling) in &found.parts {
        all.push(most(&[&format!("part:{}", name)], "temperature inside", *hot - ZERO, *ceiling - ZERO, "degC"));
        say!("  {:4} {:>6} W  {:>6} degC inside, and {} at most", name, round(*watts, 2), round(*hot - ZERO, 1), round(*ceiling - ZERO, 0));
        text.push_str(&format!("  \"{}\": {{\"watts\": {}, \"celsius\": {}, \"ceiling\": {}}},\n", name, round(*watts, 4), round(*hot - ZERO, 2), round(*ceiling - ZERO, 0)));
    }
    let balanced = (found.out - found.lost).abs() < 0.001 * found.lost;
    text.push_str(&format!("  \"air\": {}, \"floor\": {}, \"lid\": {}, \"board\": {}, \"in\": {}, \"out\": {}\n}}\n", round(set.air - ZERO, 2), round(found.floor - ZERO, 2), round(found.lid - ZERO, 2), round(found.board - ZERO, 2), round(found.lost, 3), round(found.out, 3)));
    save(out, &format!("{}.json", name), &text)?;
    save(out, &format!("{}.svg", name), &picture(design, set, &found))?;
    match &found.verdict {
        Ok(_) if balanced => Ok((true, all)),
        Ok(_) => {
            say!("  FAILS: what goes in doesn't come out");
            Ok((false, all))
        }
        Err(fault) => {
            say!("  FAILS: {}", fault);
            Ok((false, all))
        }
    }
}

/// The grid that ngspice gets, in metres. The station's own is finer.
const COARSE: f64 = 0.005;

/// Writes the network of heat as a circuit for ngspice: kelvins for volts, watts for amperes, and the air for ground.
pub fn deck(device: &Device, out: &str) -> Result<bool, String> {
    let drawn = replay(out)?;
    let set = Set { cell: COARSE, ..read(device, out)? };
    let found = run(device, drawn.design()?, &set, Spoiled::No)?;
    let mut text = String::from("* The heat in the box: kelvins above the air for volts, and watts for amperes\n");
    let name = |k: usize| if k == found.air { String::from("0") } else { format!("p{}", k) };
    let mut k = 0;
    for (a, b, r) in &found.net.joints {
        text.push_str(&format!("R{} {} {} {}\n", k, name(*a), name(*b), *r as f64 / 1000.0));
        k += 1;
    }
    k = 0;
    while k < found.net.feeds.len() {
        if found.net.feeds[k] > 0.0 {
            text.push_str(&format!("I{} 0 p{} {}\n", k, k, found.net.feeds[k]));
        }
        k += 1;
    }
    text.push_str(".options reltol=1e-6\n.save");
    for inside in &found.insides {
        text.push_str(&format!(" v(p{})", inside));
    }
    text.push_str("\n.tran 1 200\n.end\n");
    save(&format!("{}/heat", out), "heat.cir", &text)?;
    say!("heat-deck: {} joints", found.net.joints.len());
    Ok(true)
}

/// Holds ngspice's temperatures against the station's own.
pub fn answer(device: &Device, out: &str) -> Result<bool, String> {
    let drawn = replay(out)?;
    let set = Set { cell: COARSE, ..read(device, out)? };
    let found = run(device, drawn.design()?, &set, Spoiled::No)?;
    let told = crate::answer::Answer::open(&format!("{}/heat/heat.raw", out))?;
    let (mut worst, mut at) = (0.0, String::new());
    let mut k = 0;
    while k < found.insides.len() {
        let theirs = told.value(told.rows - 1, told.column(&format!("v(p{})", found.insides[k]))?);
        let off = (theirs - found.rise[found.insides[k]]).abs();
        if off >= worst {
            worst = off;
            at = format!("{}, {} K above the air by ngspice", found.parts[k].0, round(theirs, 3));
        }
        k += 1;
    }
    let holds = worst < 0.01;
    say!("heat-answer: {}. {} parts are within {} K of ngspice, the farthest {}", if holds { "PASS" } else { "FAIL" }, found.insides.len(), round(worst, 4), at);
    Ok(holds)
}

/// Spoils the box, the figures and the temperatures one at a time, and looks whether the station notices.
pub fn planted(device: &Device, out: &str) -> Result<bool, String> {
    // The faults name parts of the micro-inverter. On another device they would change nothing, and count as missed.
    wants(device, Rig::FlybackBridge)?;
    let drawn = replay(out)?;
    let design = drawn.design()?;
    // On the design's own grid. With cells twice as large the parts come out cooler, and a lid against a hot panel passed.
    let set = read(device, out)?;
    let lost = |part: &str, times: f64| {
        let mut all = Vec::new();
        for (name, watts, grows) in &set.losses {
            all.push((name.clone(), if part.len() == 0 || *name == part { watts * times } else { *watts }, *grows));
        }
        all
    };
    let same = || set.clone();
    let cases = vec![
        ("temperatures given half a kelvin too low", true, same(), Spoiled::Low),
        ("a part's heat left out of the solver", true, same(), Spoiled::Forgotten),
        ("a patch of the board given 3 kelvins too low", true, same(), Spoiled::Patch),
        ("no blocks, and a board of 1.6 mm, as it first was", true, Set { blocks: Vec::new(), board: 0.0016, ..same() }, Spoiled::No),
        ("the pads between the lid and the parts left out", true, Set { lid_blocks: Vec::new(), ..same() }, Spoiled::No),
        ("the lid against a hot panel", true, Set { lid_open: false, ..same() }, Spoiled::No),
        ("air at 70 degC", true, Set { air: ZERO + 70.0, ..same() }, Spoiled::No),
        ("the diode D4 loses five times as much", true, Set { losses: lost("D4", 5.0), ..same() }, Spoiled::No),
        ("the transformer T2 loses four times as much", true, Set { losses: lost("T2", 4.0), ..same() }, Spoiled::No),
        ("everything loses half as much again", true, Set { losses: lost("", 1.5), ..same() }, Spoiled::No),
        ("air at 40 degC", false, Set { air: ZERO + 40.0, ..same() }, Spoiled::No),
        ("a thinner board, 0.8 mm", false, Set { board: 0.0008, ..same() }, Spoiled::No),
        ("the box filled with silicone, 0.6 W/(m K)", false, Set { potting: 0.6, ..same() }, Spoiled::No),
        // Both were faults while silicone filled the box. With a block from the lid to each, a sum by hand says that they hold.
        ("the diode D4 loses three times as much", false, Set { losses: lost("D4", 3.0), ..same() }, Spoiled::No),
        ("the transformer T2 loses twice as much", false, Set { losses: lost("T2", 2.0), ..same() }, Spoiled::No),
        ("everything loses a tenth less", false, Set { losses: lost("", 0.9), ..same() }, Spoiled::No),
        ("walls twice as thick", false, Set { wall: set.wall * 2.0, ..same() }, Spoiled::No),
    ];
    let (mut faulty, mut missed, mut sound, mut alarms) = (0, 0, 0, 0);
    let mut work = Vec::new();
    for (_, _, set, spoiled) in &cases {
        work.push((set.clone(), *spoiled));
    }
    let answers = beside(device, design, work);
    for ((name, bad, _, _), found) in cases.into_iter().zip(answers) {
        let refused = match found {
            Ok(found) => found.verdict.err(),
            Err(fault) => Some(fault),
        };
        if bad {
            faulty += 1;
            missed += if refused.is_some() { 0 } else { 1 };
        } else {
            sound += 1;
            alarms += if refused.is_some() { 1 } else { 0 };
        }
        say!("  {} {}: {}", if refused.is_some() == bad { "right" } else { "WRONG" }, name, refused.unwrap_or(String::from("passed")));
    }
    let score = 1.0 - missed as f64 / faulty as f64 - alarms as f64 / sound as f64;
    say!("heat-planted: missed {} of {}, refused {} of {} sound ones, score {:.3}", missed, faulty, alarms, sound, if score > 0.0 { score } else { 0.0 });
    Ok(missed == 0)
}
