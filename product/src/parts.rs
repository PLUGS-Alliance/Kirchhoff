//! Every part of the board in its place, with its solder and its marking, gathered into one mesh for each finish. The scene
//! for the path tracer and the file for the phone viewer are both drawn from this, one finer than the other.

use crate::files::{mm, Files};
use crate::glb::colour;
use crate::joint;
use crate::land::{land, sit, Sat};
use json::Json;
use shape::family::{mark, Contact, Fine};
use shape::geom::{p, turned, P};
use shape::letters::Letters;
use shape::mesh::Prim;
use shape::solid::{brick, less, more, Work};

/// What a trial leaves out, to see how much it adds to the picture; and with a plus sign, what else to draw.
pub struct Without {
    pub print: bool,
    pub solder: bool,
    pub shapes: bool,
    pub edges: bool,
    pub texture: bool,
    pub finishes: bool,
    /// The whole device: the box, its wires and what goes through its walls, and its lid if `lid`.
    pub whole: bool,
    pub lid: bool,
}

impl Without {
    pub fn of(list: &str) -> Without {
        let has = |name: &str| list.split(',').any(|one| one == name);
        Without { print: has("print"), solder: has("solder"), shapes: has("shapes"), edges: has("edges"), texture: has("texture"), finishes: has("finishes"), whole: has("+box") || has("+lid"), lid: has("+lid") }
    }
}

/// One finish from the catalogue, in the renderer's own figures.
pub struct Skin {
    pub colour: (f64, f64, f64),
    pub metal: f64,
    pub rough: f64,
    pub coat: f64,
    pub coat_rough: f64,
}

pub fn part(one: &Json, name: &str) -> f64 {
    match one.get(name) {
        Some(Json::Text(text)) => match text.parse::<f64>() {
            Ok(v) => v,
            Err(_) => 0.5,
        },
        _ => 0.5,
    }
}

pub fn shade(one: &Json) -> &str {
    match one.get("colour") {
        Some(Json::Text(text)) => text.as_str(),
        _ => "#808080",
    }
}

pub fn skin(all: &Json, name: &str, flat: bool) -> Result<Skin, String> {
    let Some(one) = all.get("finishes").and_then(|list| list.get(name)) else {
        return Err(format!("catalogue/finishes.json has no finish {}", name));
    };
    if flat {
        return Ok(Skin { colour: colour(shade(one)), metal: 0.0, rough: 0.6, coat: 0.0, coat_rough: 0.2 });
    }
    Ok(Skin { colour: colour(shade(one)), metal: part(one, "metal"), rough: part(one, "rough"), coat: part(one, "coat"), coat_rough: part(one, "coat_rough") })
}

/// Where a point of a part's own frame lies on the board.
#[derive(Clone, Copy)]
pub struct Spot {
    pub x: f64,
    pub z: f64,
    pub turns: u8,
    pub top: f64,
}

impl Spot {
    pub fn at(&self, q: P) -> P {
        let (x, z) = turned(q.x, q.z, self.turns);
        p(self.x + x, self.top + q.y, self.z + z)
    }

    pub fn way(&self, q: P) -> P {
        let (x, z) = turned(q.x, q.z, self.turns);
        p(x, q.y, z)
    }
}

/// Adds one mesh to another, moved to where it lies.
pub fn lay(to: &mut Prim, from: &Prim, spot: &Spot, dx: f64, dz: f64) {
    let base = (to.pos.len() / 3) as u32;
    let mut k = 0;
    while k + 2 < from.pos.len() {
        let q = spot.at(p(from.pos[k] + dx, from.pos[k + 1], from.pos[k + 2] + dz));
        let n = spot.way(p(from.nor[k], from.nor[k + 1], from.nor[k + 2]));
        to.vertex(q, n);
        k += 3;
    }
    for i in &from.idx {
        to.idx.push(base + i);
    }
}

/// The bare board: its two faces with every hole cut out, and its sides with the holes' walls.
pub struct Bare {
    pub top: Prim,
    pub bottom: Prim,
    pub edge: Prim,
    pub barrels: Prim,
}

pub fn bare(w: f64, h: f64, thick: f64, holes: &Vec<(f64, f64, f64, bool)>) -> Bare {
    let mut out = Bare { top: Prim::new(0), bottom: Prim::new(1), edge: Prim::new(2), barrels: Prim::new(0) };
    let (up, down) = (p(0.0, 1.0, 0.0), p(0.0, -1.0, 0.0));
    // Each hole stands in a square of its own; the rest of the board is cut into bands between the squares.
    let mut squares = Vec::new();
    let mut cuts = vec![0.0, h];
    for (x, z, d, _) in holes {
        let r = d / 2.0 + 0.08;
        let (z0, z1) = (more(z - r, 0.0), less(z + r, h));
        squares.push((more(x - r, 0.0), z0, less(x + r, w), z1));
        cuts.push(z0);
        cuts.push(z1);
    }
    cuts.sort_by(|a, b| if a < b { std::cmp::Ordering::Less } else if a > b { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal });
    let mut k = 0;
    while k + 1 < cuts.len() {
        let (z0, z1) = (cuts[k], cuts[k + 1]);
        k += 1;
        if z1 - z0 < 1.0e-7 {
            continue;
        }
        let mid = (z0 + z1) / 2.0;
        let mut spans = Vec::new();
        for (x0, a, x1, b) in &squares {
            if *a < mid && *b > mid {
                spans.push((*x0, *x1));
            }
        }
        spans.sort_by(|a, b| if a.0 < b.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
        spans.push((w, w));
        let mut x = 0.0;
        for (x0, x1) in &spans {
            if *x0 > x + 1.0e-7 {
                out.top.quad(p(x, thick, z0), p(*x0, thick, z0), p(*x0, thick, z1), p(x, thick, z1), up);
                out.bottom.quad(p(x, 0.0, z0), p(*x0, 0.0, z0), p(*x0, 0.0, z1), p(x, 0.0, z1), down);
            }
            x = more(x, *x1);
        }
    }
    let sides = 32;
    for (x, z, d, plated) in holes {
        let (r, q) = (d / 2.0, d / 2.0 + 0.08);
        let mut k = 0;
        while k < sides {
            let (a, b) = (std::f64::consts::PI * 2.0 * k as f64 / sides as f64, std::f64::consts::PI * 2.0 * (k + 1) as f64 / sides as f64);
            let ring = |t: f64| (x + r * t.cos(), z + r * t.sin());
            let square = |t: f64| {
                let m = q / more(t.cos().abs(), t.sin().abs());
                (x + m * t.cos(), z + m * t.sin())
            };
            let (i0, i1, o0, o1) = (ring(a), ring(b), square(a), square(b));
            out.top.quad(p(i0.0, thick, i0.1), p(o0.0, thick, o0.1), p(o1.0, thick, o1.1), p(i1.0, thick, i1.1), up);
            out.bottom.quad(p(i0.0, 0.0, i0.1), p(o0.0, 0.0, o0.1), p(o1.0, 0.0, o1.1), p(i1.0, 0.0, i1.1), down);
            let mid = (a + b) / 2.0;
            let wall = if *plated { &mut out.barrels } else { &mut out.edge };
            wall.quad(p(i0.0, 0.0, i0.1), p(i1.0, 0.0, i1.1), p(i1.0, thick, i1.1), p(i0.0, thick, i0.1), p(-mid.cos(), 0.0, -mid.sin()));
            k += 1;
        }
    }
    out.edge.quad(p(0.0, 0.0, 0.0), p(w, 0.0, 0.0), p(w, thick, 0.0), p(0.0, thick, 0.0), p(0.0, 0.0, -1.0));
    out.edge.quad(p(0.0, 0.0, h), p(w, 0.0, h), p(w, thick, h), p(0.0, thick, h), p(0.0, 0.0, 1.0));
    out.edge.quad(p(0.0, 0.0, 0.0), p(0.0, 0.0, h), p(0.0, thick, h), p(0.0, thick, 0.0), p(-1.0, 0.0, 0.0));
    out.edge.quad(p(w, 0.0, 0.0), p(w, 0.0, h), p(w, thick, h), p(w, thick, 0.0), p(1.0, 0.0, 0.0));
    out
}

pub fn read(path: &str) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(_) => Err(format!("couldn't read {}", path)),
    }
}

/// The contacts of a part that lies on its land, in the land's own frame.
pub fn contacts(sat: &Sat) -> Vec<Contact> {
    let mut out = sat.made.contacts.clone();
    for c in &mut out {
        c.x += sat.seat.dx;
        c.z += sat.seat.dz;
    }
    out
}

/// The solder on every pad of one part, in the land's own frame with the board's top at 0.
pub fn solder(prim: &mut Prim, files: &Files, footprint: usize, metal: &Vec<Contact>, thick: f64, cell: f64) -> usize {
    let mut joints = 0;
    for pad in &files.design.footprints[footprint].pads {
        let one = joint::Pad { x: pad.x as f64 / 1.0e6, z: pad.y as f64 / 1.0e6, w: pad.w as f64 / 1.0e6, d: pad.h as f64 / 1.0e6, r: pad.radius as f64 / 1.0e6, drill: pad.drill as f64 / 1.0e6 };
        let mut feet = Vec::new();
        let mut near: Option<Contact> = None;
        for c in metal {
            if one.drill > 0.0 && c.round > 0.0 {
                let d = ((c.x - one.x) * (c.x - one.x) + (c.z - one.z) * (c.z - one.z)).sqrt();
                if d < one.drill {
                    near = Some(c.clone());
                }
            } else if one.drill == 0.0 && c.round == 0.0 && (c.x - one.x).abs() < (c.w + one.w) / 2.0 && (c.z - one.z).abs() < (c.d + one.d) / 2.0 {
                feet.push(c.clone());
            }
        }
        if one.drill > 0.0 {
            joint::hole(prim, &one, near.as_ref(), 0.0, -thick, cell);
        } else {
            joint::face(prim, &one, &feet, 0.0, cell);
        }
        joints += 1;
    }
    joints
}

fn find(names: &mut Vec<String>, sets: &mut Vec<Prim>, name: &str) -> usize {
    let mut k = 0;
    while k < names.len() {
        if names[k].as_str() == name {
            return k;
        }
        k += 1;
    }
    names.push(String::from(name));
    sets.push(Prim::new(k));
    k
}

/// The board with all that stands on it.
pub struct Gathered {
    pub names: Vec<String>,
    pub sets: Vec<Prim>,
    /// Whose each triangle is, for each set: a number in `who`.
    pub owners: Vec<Vec<usize>>,
    pub who: Vec<String>,
    /// Each fitted part: its number in the design, and its box on the board.
    pub fitted: Vec<(usize, P, P)>,
    pub strokes: usize,
    pub joints: usize,
    /// Characters that the alphabet has no letter for.
    pub lost: String,
}

impl Gathered {
    fn add(&mut self, finish: &str, from: &Prim, spot: &Spot, dx: f64, dz: f64, owner: usize) {
        let k = find(&mut self.names, &mut self.sets, finish);
        if self.owners.len() < self.sets.len() {
            self.owners.push(Vec::new());
        }
        lay(&mut self.sets[k], from, spot, dx, dz);
        while self.owners[k].len() < self.sets[k].idx.len() / 3 {
            self.owners[k].push(owner);
        }
    }

    pub fn triangles(&self) -> usize {
        let mut n = 0;
        for one in &self.sets {
            n += one.idx.len() / 3;
        }
        n
    }
}

/// The finishes of the catalogue, and the alphabet that the markings are written with.
pub fn catalogue(files: &Files) -> Result<(Json, Letters), String> {
    let base = files.product.text("catalogue")?;
    let looks = json::parse(&read(&format!("{}/../finishes.json", base))?)?;
    let letters = Letters::parse(&read(&format!("{}/../letters.json", base))?)?;
    Ok((looks, letters))
}

/// Gathers the parts. `cell` is how large a facet of the solder is, in millimetres.
pub fn gather(files: &Files, letters: &Letters, fine: Fine, cell: f64, without: &Without) -> Result<Gathered, String> {
    let design = &files.design;
    let thick = mm(&files.device, "box.board")?;
    let mut out = Gathered { names: Vec::new(), sets: Vec::new(), owners: Vec::new(), who: vec![String::from("board")], fitted: Vec::new(), strokes: 0, joints: 0, lost: String::new() };
    let mut n = 0;
    while n < design.parts.len() {
        let one = &design.parts[n];
        n += 1;
        let (Some(f), Some(place)) = (one.footprint, &one.place) else {
            continue;
        };
        let spot = Spot { x: place.x as f64 / 1.0e6, z: place.y as f64 / 1.0e6, turns: place.turns, top: thick };
        let kind = files.type_of(&one.name)?;
        // On a phone nobody sees the rounded edge of a part of a few millimetres.
        let small = match land(design, f).body {
            Some((x0, z0, x1, z1)) => fine.per <= 3 && more(x1 - x0, z1 - z0) < 8.0,
            None => false,
        };
        let detail = if small { Fine { edge: 0.02, ..fine } } else { fine };
        let Some(mut sat) = sit(files, n - 1, detail)? else {
            continue;
        };
        out.who.push(one.name.clone());
        let owner = out.who.len() - 1;
        if without.shapes {
            // The trial's part: a plain block as large as the body, on its pins.
            let (lo, hi) = (sat.made.lo, sat.made.hi);
            let first = match sat.made.work.names.first() {
                Some(name) => name.clone(),
                None => String::from("epoxy"),
            };
            let mut plain = Work::new();
            brick(plain.on(&first), lo, hi, 0.02);
            sat.made.work = plain;
        }
        if !without.print {
            let (laid, missing) = mark(&mut sat.made, files.part(kind)?, letters, &one.value, if fine.per > 3 { 8 } else { 4 })?;
            out.strokes += laid;
            for c in missing.chars() {
                if !out.lost.contains(c) {
                    out.lost.push(c);
                }
            }
        }
        let mut k = 0;
        while k < sat.made.work.names.len() {
            let name = sat.made.work.names[k].clone();
            out.add(&name, &sat.made.work.prims[k], &spot, sat.seat.dx, sat.seat.dz, owner);
            k += 1;
        }
        if !without.solder {
            let metal = contacts(&sat);
            let mut own = Prim::new(0);
            out.joints += solder(&mut own, files, f, &metal, thick, cell);
            out.add("solder", &own, &spot, 0.0, 0.0, owner);
        }
        let shift = p(sat.seat.dx, 0.0, sat.seat.dz);
        let (a, b) = (spot.at(shape::geom::add(sat.made.lo, shift)), spot.at(shape::geom::add(sat.made.hi, shift)));
        out.fitted.push((n - 1, p(less(a.x, b.x), a.y, less(a.z, b.z)), p(more(a.x, b.x), b.y, more(a.z, b.z))));
    }
    Ok(out)
}

/// The board's holes as they are drilled: those that leads go through and screws', with whether each is plated; and the
/// small ones under the mask.
pub fn drilled(files: &Files, results: &str, screws: &Vec<(f64, f64)>) -> Result<(Vec<(f64, f64, f64, bool)>, Vec<(f64, f64, f64)>), String> {
    let h = files.design.height as f64 / 1.0e6;
    let (mut through, mut small) = (Vec::new(), Vec::new());
    for (x, z, d) in &crate::gerber::holes(&read(&format!("{}/factory/{}-PTH.drl", results, files.design.name))?, h)? {
        if *d > 0.6 { through.push((*x, *z, *d, true)) } else { small.push((*x, *z, *d)) }
    }
    let screw = mm(&files.product, "mounts.hole")?;
    for (x, z) in screws {
        through.push((*x, *z, screw, false));
    }
    Ok((through, small))
}
