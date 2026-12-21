//! The board's parts as rectangles, read from the drawing server's log (`board.jsonl`): each footprint's body, each
//! part's footprint, and where each part was placed and turned. Lengths are the log's millimetres.

use crate::util::{f, num, t, text};
use pyjson::Value;

pub struct Placed {
    pub part: String,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

pub struct Board {
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub parts: Vec<Placed>,
    pub counts: Vec<(String, usize)>,
}

struct Body {
    name: String,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

/// The four corners of a body turned by `turn` degrees about its origin, then moved to (x, y): their bounding box.
fn placed(b: &Body, x: f64, y: f64, turn: f64) -> (f64, f64, f64, f64) {
    let r = turn * std::f64::consts::PI / 180.0;
    let (c, s) = (r.cos(), r.sin());
    let corners = [(b.x0, b.y0), (b.x1, b.y0), (b.x1, b.y1), (b.x0, b.y1)];
    let mut lo = (f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for (px, py) in corners.iter() {
        let qx = x + px * c - py * s;
        let qy = y + px * s + py * c;
        if qx < lo.0 {
            lo.0 = qx;
        }
        if qy < lo.1 {
            lo.1 = qy;
        }
        if qx > hi.0 {
            hi.0 = qx;
        }
        if qy > hi.1 {
            hi.1 = qy;
        }
    }
    (lo.0, lo.1, hi.0, hi.1)
}

/// Reads the log, one JSON call a line. A line that is not JSON is skipped and counted under "unread".
pub fn read(log: &str) -> Board {
    let mut name = String::new();
    let (mut width, mut height) = (0.0, 0.0);
    let mut bodies: Vec<Body> = Vec::new();
    let mut uses: Vec<(String, String)> = Vec::new();
    let mut places: Vec<(String, f64, f64, f64)> = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for line in log.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let call = match pyjson::loads(line) {
            Ok(v) => v,
            Err(_) => {
                bump(&mut counts, "unread");
                continue;
            }
        };
        let tool = text(call.get("tool"));
        bump(&mut counts, &tool);
        let args = match call.get("args") {
            Some(a) => a,
            None => continue,
        };
        if tool == "new_board" {
            name = text(args.get("name"));
            width = num(args.get("width")).unwrap_or(0.0);
            height = num(args.get("height")).unwrap_or(0.0);
        } else if tool == "define_footprint" {
            if let Some(body) = args.get("body") {
                bodies.push(Body {
                    name: text(args.get("name")),
                    x0: num(body.get("x0")).unwrap_or(0.0),
                    y0: num(body.get("y0")).unwrap_or(0.0),
                    x1: num(body.get("x1")).unwrap_or(0.0),
                    y1: num(body.get("y1")).unwrap_or(0.0),
                });
            }
        } else if tool == "add_part" {
            uses.push((text(args.get("name")), text(args.get("footprint"))));
        } else if tool == "place_part" {
            places.push((
                text(args.get("part")),
                num(args.get("x")).unwrap_or(0.0),
                num(args.get("y")).unwrap_or(0.0),
                num(args.get("turn")).unwrap_or(0.0),
            ));
        }
    }
    let mut parts = Vec::new();
    for (part, x, y, turn) in &places {
        let mut footprint = String::new();
        for (p, fp) in &uses {
            if p == part {
                footprint = fp.clone();
            }
        }
        for b in &bodies {
            if b.name == footprint {
                let (x0, y0, x1, y1) = placed(b, *x, *y, *turn);
                parts.push(Placed { part: part.clone(), x0: x0, y0: y0, x1: x1, y1: y1 });
                break;
            }
        }
    }
    Board { name: name, width: width, height: height, parts: parts, counts: counts }
}

fn bump(counts: &mut Vec<(String, usize)>, key: &str) {
    for c in counts.iter_mut() {
        if c.0 == key {
            c.1 += 1;
            return;
        }
    }
    counts.push((String::from(key), 1));
}

pub fn to_value(b: &Board) -> Value {
    let mut parts = Vec::new();
    for p in &b.parts {
        parts.push(Value::List(vec![
            t(&p.part),
            f(crate::util::round(p.x0, 2)),
            f(crate::util::round(p.y0, 2)),
            f(crate::util::round(p.x1, 2)),
            f(crate::util::round(p.y1, 2)),
        ]));
    }
    let mut counts = Vec::new();
    for (k, c) in &b.counts {
        counts.push((k.clone(), crate::util::n(*c)));
    }
    let mut o = Vec::new();
    o.push((String::from("name"), t(&b.name)));
    o.push((String::from("width"), f(b.width)));
    o.push((String::from("height"), f(b.height)));
    o.push((String::from("parts"), Value::List(parts)));
    o.push((String::from("calls"), Value::Object(counts)));
    Value::Object(o)
}
