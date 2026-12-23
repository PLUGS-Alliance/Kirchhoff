//! Letters made of single strokes, as a laser or a pen writes them, for the markings on parts and boards.

use crate::geom::{add, cross, p, scale, sub, unit, P};
use crate::mesh::Prim;
use json::Json;

pub struct Letter {
    pub is: char,
    pub wide: f64,
    pub strokes: Vec<Vec<(f64, f64)>>,
}

pub struct Letters {
    pub all: Vec<Letter>,
}

fn figure(value: &Json) -> f64 {
    match value {
        Json::Number(text) => match text.parse::<f64>() {
            Ok(v) => v,
            Err(_) => 0.0,
        },
        _ => 0.0,
    }
}

impl Letters {
    pub fn parse(text: &str) -> Result<Letters, String> {
        let root = json::parse(text)?;
        let mut all = Vec::new();
        let Some(Json::List(list)) = root.get("letters") else {
            return Err(String::from("the letters' file holds no letters"));
        };
        for one in list {
            let (Some(Json::Text(is)), Some(wide), Some(Json::List(rows))) = (one.get("is"), one.get("wide"), one.get("strokes")) else {
                return Err(String::from("a letter needs its name, its width and its strokes"));
            };
            let mut strokes = Vec::new();
            for row in rows {
                if let Json::List(numbers) = row {
                    let mut stroke = Vec::new();
                    let mut k = 0;
                    while k + 1 < numbers.len() {
                        stroke.push((figure(&numbers[k]), figure(&numbers[k + 1])));
                        k += 2;
                    }
                    strokes.push(stroke);
                }
            }
            let mut name = ' ';
            for c in is.chars() {
                name = c;
            }
            all.push(Letter { is: name, wide: figure(wide), strokes });
        }
        Ok(Letters { all })
    }

    pub fn find(&self, c: char) -> Option<&Letter> {
        for one in &self.all {
            if one.is == c {
                return Some(one);
            }
        }
        None
    }

    /// How wide a line is for a cap height of 1, and the letters that this file lacks.
    pub fn wide(&self, line: &str) -> (f64, String) {
        let (mut w, mut lost) = (0.0, String::new());
        let mut first = true;
        for c in line.chars() {
            match self.find(c) {
                Some(one) => {
                    w += one.wide + if first { 0.0 } else { GAP };
                    first = false;
                }
                None => lost.push(c),
            }
        }
        (w, lost)
    }

    /// A line's strokes, its middle at (0, 0), `tall` high: x to the right and y up the letters.
    pub fn line(&self, text: &str, tall: f64) -> Vec<Vec<(f64, f64)>> {
        let (whole, _) = self.wide(text);
        let mut at = -whole / 2.0;
        let mut out = Vec::new();
        for c in text.chars() {
            if let Some(one) = self.find(c) {
                for stroke in &one.strokes {
                    let mut moved = Vec::new();
                    for (x, y) in stroke {
                        moved.push(((at + x) * tall, (y - 0.5) * tall));
                    }
                    out.push(moved);
                }
                at += one.wide + GAP;
            }
        }
        out
    }
}

/// Between two letters, for a cap height of 1.
const GAP: f64 = 0.24;

/// Strokes laid on a flat face as thin ribbons with round ends: `at` the text's middle on the face, `right` and `up`
/// the ways that the text runs on it, `pen` the stroke's width, `round` how many sides a round end has.
pub fn lay(prim: &mut Prim, strokes: &Vec<Vec<(f64, f64)>>, at: P, right: P, up: P, pen: f64, round: usize) {
    let out = unit(cross(right, up));
    let place = |q: (f64, f64)| -> P { add(at, add(scale(right, q.0), scale(up, q.1))) };
    for stroke in strokes {
        if stroke.len() == 0 {
            continue;
        }
        let mut k = 0;
        while k + 1 < stroke.len() {
            let (a, b) = (place(stroke[k]), place(stroke[k + 1]));
            let along = sub(b, a);
            if crate::geom::long(along) > 1.0e-7 {
                let side = scale(unit(cross(out, along)), pen / 2.0);
                prim.quad(sub(a, side), sub(b, side), add(b, side), add(a, side), out);
            }
            k += 1;
        }
        // A round dab at each point joins the pieces and rounds the ends.
        for q in stroke {
            dab(prim, place(*q), right, up, out, pen / 2.0, round);
        }
    }
}

fn dab(prim: &mut Prim, at: P, right: P, up: P, out: P, r: f64, round: usize) {
    let middle = prim.vertex(at, out);
    let mut ring = Vec::new();
    let mut k = 0;
    while k < round {
        let t = std::f64::consts::PI * 2.0 * k as f64 / round as f64;
        ring.push(prim.vertex(add(at, add(scale(right, r * t.cos()), scale(up, r * t.sin()))), out));
        k += 1;
    }
    let mut k = 0;
    while k < round {
        prim.triangle(middle, ring[k], ring[(k + 1) % round], out);
        k += 1;
    }
}

/// Text on a round face that stands up: each point wraps about the axis `h` through `o`, at the radius `r`. The text's
/// middle looks along `out`.
pub fn wrap(prim: &mut Prim, strokes: &Vec<Vec<(f64, f64)>>, o: P, out: P, h: P, r: f64, pen: f64, round: usize) {
    // Seen from outside with `h` up, the text's right is h x out.
    let right = unit(cross(h, out));
    for stroke in strokes {
        let mut k = 0;
        while k < stroke.len() {
            let here = stroke[k];
            let t = here.0 / r;
            let n = add(scale(out, t.cos()), scale(right, t.sin()));
            let along = add(scale(right, t.cos()), scale(out, -t.sin()));
            let at = add(o, add(scale(n, r), scale(h, here.1)));
            if k + 1 < stroke.len() {
                let next = stroke[k + 1];
                let t1 = next.0 / r;
                let n1 = add(scale(out, t1.cos()), scale(right, t1.sin()));
                let to = add(o, add(scale(n1, r), scale(h, next.1)));
                let way = sub(to, at);
                if crate::geom::long(way) > 1.0e-7 {
                    let mid = unit(add(n, n1));
                    let side = scale(unit(cross(mid, way)), pen / 2.0);
                    prim.quad(sub(at, side), sub(to, side), add(to, side), add(at, side), mid);
                }
            }
            dab(prim, at, along, h, n, pen / 2.0, round);
            k += 1;
        }
    }
}

/// Where a mark lies just off a face, so that it is seen and not lost in it.
pub fn off(at: P, n: P, by: f64) -> P {
    add(at, scale(n, by))
}

pub fn flat(x: f64, y: f64, z: f64) -> P {
    p(x, y, z)
}
