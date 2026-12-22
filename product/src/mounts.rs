//! Where the board can be held down. The board's files have no holes, so this finds places for them: each far enough
//! from copper for the hole's edge and for the earthed boss under it, by the board's own proved rules, and clear of the
//! parts above and the blocks below. It looks outward from points near the corners and the middles of the long sides.

use crate::files::{count, mm, Files};
use crate::scene::{block_cells, body_rect, kind_of};
use board::{distance, edge, Kind};
use drawing::design::{placed, Shape};

enum Flat {
    Rect(f64, f64, f64, f64),
    Line(f64, f64, f64, f64, f64),
    Round(f64, f64, f64),
}

struct Copper {
    shape: Flat,
    kind: Kind,
    /// On the back, or through the board, so that it faces the boss with nothing between.
    back: bool,
}

fn to_rect(x: f64, z: f64, r: (f64, f64, f64, f64)) -> f64 {
    let dx = if x < r.0 { r.0 - x } else if x > r.2 { x - r.2 } else { 0.0 };
    let dz = if z < r.1 { r.1 - z } else if z > r.3 { z - r.3 } else { 0.0 };
    (dx * dx + dz * dz).sqrt()
}

fn to_line(x: f64, z: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (vx, vz) = (b.0 - a.0, b.1 - a.1);
    let along = vx * vx + vz * vz;
    let t = if along > 0.0 { ((x - a.0) * vx + (z - a.1) * vz) / along } else { 0.0 };
    let t = if t < 0.0 { 0.0 } else if t > 1.0 { 1.0 } else { t };
    let (px, pz) = (a.0 + t * vx - x, a.1 + t * vz - z);
    (px * px + pz * pz).sqrt()
}

fn far(shape: &Flat, x: f64, z: f64) -> f64 {
    match shape {
        Flat::Rect(x0, z0, x1, z1) => to_rect(x, z, (*x0, *z0, *x1, *z1)),
        Flat::Line(x0, z0, x1, z1, r) => to_line(x, z, (*x0, *z0), (*x1, *z1)) - r,
        Flat::Round(cx, cz, r) => ((x - cx) * (x - cx) + (z - cz) * (z - cz)).sqrt() - r,
    }
}

pub struct Found {
    pub sites: Vec<(f64, f64)>,
    pub notes: Vec<String>,
}

pub fn find(files: &Files) -> Result<Found, String> {
    let design = &files.design;
    let product = &files.product;
    let (width, height) = (design.width as f64 / 1.0e6, design.height as f64 / 1.0e6);
    let board = mm(&files.device, "box.board")?;
    let hole = mm(product, "mounts.hole")? / 2.0;
    let boss = mm(product, "mounts.boss")? / 2.0;
    let keep = mm(product, "mounts.keep")?;
    let step = mm(product, "mounts.step")?;
    let want = count(product, "mounts.count")? as usize;
    let screw = files.part(product.text("mounts.screw")?)?;
    // What stands on the board round each hole: the screw's head, or the pillar under the lid that presses there.
    let mut head = mm(screw, "body.head")? / 2.0;
    if product.has("mounts.pillar") {
        let wide = mm(files.part(product.text("mounts.pillar")?)?, "body.outside")? / 2.0;
        head = if wide > head { wide } else { head };
    }
    let mut copper: Vec<Copper> = Vec::new();
    let mut k = 0;
    while k < design.parts.len() {
        let part = &design.parts[k];
        if let (Some(place), Some(f)) = (&part.place, part.footprint) {
            let pins = &design.devices[part.device].pins;
            for pad in &design.footprints[f].pads {
                let mut j = 0;
                while j < pins.len() && pins[j].number != pad.pin {
                    j += 1;
                }
                if j == pins.len() {
                    continue;
                }
                let on = match part.nets[j] {
                    Some(n) => drawing::design::On::Net(n),
                    None => drawing::design::On::Pin(k, j),
                };
                let at = placed(pad, place);
                let (x, z, w, h) = (at.x as f64 / 1.0e6, at.y as f64 / 1.0e6, at.w as f64 / 1.0e6, at.h as f64 / 1.0e6);
                copper.push(Copper { shape: Flat::Rect(x - w / 2.0, z - h / 2.0, x + w / 2.0, z + h / 2.0), kind: kind_of(design, &on), back: pad.drill > 0 });
            }
        }
        k += 1;
    }
    for piece in &design.copper {
        let kind = kind_of(design, &piece.on);
        let n = 1.0e6;
        match &piece.shape {
            Shape::Plate { x0, y0, x1, y1, back } => copper.push(Copper { shape: Flat::Rect(*x0 as f64 / n, *y0 as f64 / n, *x1 as f64 / n, *y1 as f64 / n), kind, back: *back }),
            Shape::Track { x0, y0, x1, y1, width: w, back } => copper.push(Copper { shape: Flat::Line(*x0 as f64 / n, *y0 as f64 / n, *x1 as f64 / n, *y1 as f64 / n, *w as f64 / 2.0 / n), kind, back: *back }),
            Shape::Via { x, y, size, .. } => copper.push(Copper { shape: Flat::Round(*x as f64 / n, *y as f64 / n, *size as f64 / 2.0 / n), kind, back: true }),
        }
    }
    let mut bodies = Vec::new();
    let mut k = 0;
    while k < design.parts.len() {
        if let Some(r) = body_rect(design, k) {
            bodies.push(r);
        }
        k += 1;
    }
    let blocks = block_cells(files)?;
    // The most that any rule here can ask, so that far copper is passed over at once.
    let reach = boss + 6.0 + hole + 1.0;
    let ok = |x: f64, z: f64| -> bool {
        let margin = boss + keep;
        if x < margin || z < margin || x > width - margin || z > height - margin {
            return false;
        }
        for one in &copper {
            let d = far(&one.shape, x, z);
            if d > reach {
                continue;
            }
            let to_earth = distance(one.kind, Kind::Earth) as f64 / 1.0e6;
            if d < hole + edge(one.kind) as f64 / 1.0e6 {
                return false;
            }
            if one.back {
                if d < boss + to_earth {
                    return false;
                }
            } else {
                let across = if d > boss { d - boss } else { 0.0 };
                if (across * across + board * board).sqrt() < to_earth {
                    return false;
                }
            }
        }
        for b in &bodies {
            if to_rect(x, z, *b) < head + keep {
                return false;
            }
        }
        for b in &blocks {
            if to_rect(x, z, *b) < boss + keep {
                return false;
            }
        }
        true
    };
    let m = boss + keep;
    let anchors = [(m, m), (width - m, m), (m, height - m), (width - m, height - m), (width / 2.0, m), (width / 2.0, height - m)];
    let mut sites: Vec<(f64, f64)> = Vec::new();
    let mut notes = Vec::new();
    let radius = mm(product, "mounts.reach")?;
    let least_apart = mm(product, "mounts.apart")?;
    let span = (radius / step) as i64;
    for (ax, az) in anchors {
        if sites.len() >= want {
            break;
        }
        // Every point of the grid within the radius, nearest first: ring by ring.
        let mut best: Option<(f64, f64, f64)> = None;
        let mut ring = 0;
        while ring <= span && best.is_none() {
            let mut i = -ring;
            while i <= ring {
                let mut j = -ring;
                while j <= ring {
                    if i.abs() == ring || j.abs() == ring {
                        let (x, z) = (ax + i as f64 * step, az + j as f64 * step);
                        let d = ((x - ax) * (x - ax) + (z - az) * (z - az)).sqrt();
                        let apart = sites.iter().all(|s| ((s.0 - x) * (s.0 - x) + (s.1 - z) * (s.1 - z)).sqrt() >= least_apart);
                        if d <= radius && apart && ok(x, z) {
                            best = match best {
                                Some(b) if b.2 <= d => Some(b),
                                _ => Some((x, z, d)),
                            };
                        }
                    }
                    j += 1;
                }
                i += 1;
            }
            ring += 1;
        }
        match best {
            Some((x, z, _)) => sites.push((x, z)),
            None => notes.push(format!("no place for a hole within {} mm of ({}, {})", radius, ax, az)),
        }
    }
    Ok(Found { sites, notes })
}
