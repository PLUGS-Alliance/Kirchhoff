//! tests/score.py's labelling geometry, `square` and `keeps`, worked in whole nanometres: a second judge of whether each
//! recorded random pair and each nudged board is good, which shares no code with the server or with score.py.
//!
//! score.py works a distance to a side as a `Fraction`. Here it is the same rational number, `top / bottom`, and it is
//! only ever held against a whole bound, so comparing `top` with `bound * bottom` decides it exactly in 128 bits: on a
//! board of 100 mm, a top is at most about 4e32 and a bound times a bottom about 2e30, where i128 holds 1.7e38.

use crate::number::of;
use crate::score::Facts;
use crate::tries::{get, list_of, text_of};
use json::Json;
use std::cmp::Ordering;

pub type Point = (i64, i64);

/// The square of the distance from a point to the side from `a` to `b`, as `top / bottom`: score.py's `to_side`.
fn to_side(p: Point, a: Point, b: Point) -> (i128, i128) {
    let (wx, wy) = ((p.0 - a.0) as i128, (p.1 - a.1) as i128);
    let (dx, dy) = ((b.0 - a.0) as i128, (b.1 - a.1) as i128);
    let long = dx * dx + dy * dy;
    let along = wx * dx + wy * dy;
    if long == 0 || along <= 0 {
        return (wx * wx + wy * wy, 1);
    }
    if along >= long {
        let (ex, ey) = (wx - dx, wy - dy);
        return (ex * ex + ey * ey, 1);
    }
    // |w - t d|^2 with t = along / long is |w|^2 - along^2 / long.
    ((wx * wx + wy * wy) * long - along * along, long)
}

fn spans(corners: &[Point], axis: Point) -> (i64, i64) {
    let mut low = i64::MAX;
    let mut high = i64::MIN;
    for (x, y) in corners {
        let along = x * axis.0 + y * axis.1;
        low = low.min(along);
        high = high.max(along);
    }
    (low, high)
}

/// score.py's `meet`: every side lies along one of four directions, so these four tell the shapes apart.
fn meet(a: &[Point], b: &[Point]) -> bool {
    for axis in [(1, 0), (0, 1), (1, 1), (1, -1)] {
        let ((a0, a1), (b0, b1)) = (spans(a, axis), spans(b, axis));
        if a1 < b0 || b1 < a0 {
            return false;
        }
    }
    true
}

/// How score.py's `square(a, b)`, the square of the least distance between the two shapes' middles, stands to `bound`.
pub fn against(a: &[Point], b: &[Point], bound: i128) -> Ordering {
    if meet(a, b) {
        return 0.cmp(&bound);
    }
    let mut most = Ordering::Greater;
    for (s, q) in [(a, b), (b, a)] {
        for p in s {
            for i in 0..q.len() {
                let before = if i == 0 { q.len() - 1 } else { i - 1 };
                let (top, bottom) = to_side(*p, q[i], q[before]);
                let here = top.cmp(&(bound * bottom));
                if here == Ordering::Less {
                    return here;
                }
                if here == Ordering::Equal {
                    most = here;
                }
            }
        }
    }
    most
}

/// A shape's middle, its corners, and its radius, from a row of tries/score/shapes-N.json: score.py's `plate`, `track`
/// and `via`.
pub fn shape(row: &Json) -> (String, Vec<Point>, i64) {
    let items = list_of(row);
    let kind = String::from(text_of(&items[0]));
    let at: Vec<i64> = items[1..].iter().map(nm).collect();
    match kind.as_str() {
        "plate" => (kind, vec![(at[0], at[1]), (at[2], at[1]), (at[2], at[3]), (at[0], at[3])], 0),
        "via" => (kind, vec![(at[0], at[1])], at[2] / 2),
        _ => (kind, vec![(at[0], at[1]), (at[2], at[3])], at[4] / 2),
    }
}

/// A whole number of nanometres, as tries/score/shapes-N.json holds them.
fn nm(value: &Json) -> i64 {
    of(value).micro / crate::number::MM
}

/// A number of millimetres, as whole nanometres: score.py's `round(value * MM)` on these files' numbers, which have at
/// most six decimals.
fn in_mm(value: &Json) -> i64 {
    of(value).micro
}

/// What score.py's `shapes` says of one recorded pair: whether it is within 0.5 mm of its limit, as every drawn pair is;
/// whether it is good; and whether its false alarm is known.
pub fn shape_label(f: &Facts, row: &Json) -> (bool, bool, bool) {
    let items = list_of(row);
    let (a, b) = (text_of(&items[0]), text_of(&items[1]));
    let (kind_one, one, r1) = shape(&items[3]);
    let (kind_two, two, r2) = shape(&items[4]);
    let least = (f.apart(a, b) + r1 + r2) as i128;
    let half = (crate::number::MM / 2) as i128;
    let low = if least > half { least - half } else { 0 };
    // max(0, least - 0.5 mm)^2 <= far <= (least + 0.5 mm)^2
    let high = least + half;
    let window = against(&one, &two, low * low) != Ordering::Less && against(&one, &two, high * high) != Ordering::Greater;
    let good = against(&one, &two, least * least) != Ordering::Less;
    // Known: the two kinds are the known ones, and 0 <= sqrt(far) - least <= within.
    let known_kinds = get(get(&f.all, "known"), "shapes");
    let mut kinds: Vec<&str> = list_of(known_kinds).iter().map(text_of).collect();
    kinds.sort();
    kinds.dedup();
    let mut ours = vec![kind_one.as_str(), kind_two.as_str()];
    ours.sort();
    ours.dedup();
    let within = in_mm(get(get(&f.all, "known"), "within")) as i128;
    let known = kinds == ours && good && against(&one, &two, (least + within) * (least + within)) != Ordering::Greater;
    (window, good, known)
}

fn number_of(args: &Json, key: &str) -> i64 {
    in_mm(get(args, key))
}

fn plate_corners(b: (i64, i64, i64, i64)) -> Vec<Point> {
    vec![(b.0, b.1), (b.2, b.1), (b.2, b.3), (b.0, b.3)]
}

fn inside(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> bool {
    b.0 <= a.0 && b.1 <= a.1 && a.2 <= b.2 && a.3 <= b.3
}

fn found<'a>(list: &'a [(String, Json)], name: &str) -> &'a Json {
    for (key, value) in list {
        if key == name {
            return value;
        }
    }
    panic!("{} is missing", name);
}

/// score.py's `keeps`: whether a board like the example keeps the rules, its distances, its widths, its pads and its
/// joints, worked out without the server.
pub fn keeps(f: &Facts, edits: &[(String, Json)]) -> bool {
    let mut size = None;
    let mut kinds: Vec<(String, Json)> = Vec::new();
    let mut prints: Vec<(String, Json)> = Vec::new();
    let mut names: Vec<(String, Json)> = Vec::new();
    let mut places: Vec<(String, Json)> = Vec::new();
    for (tool, args) in edits {
        match tool.as_str() {
            "new_board" => {
                if size.is_none() {
                    size = Some(args.clone());
                }
            }
            "add_net" => kinds.push((String::from(text_of(get(args, "name"))), get(args, "kind").clone())),
            "define_footprint" => prints.push((String::from(text_of(get(args, "name"))), get(args, "pads").clone())),
            "define_device" => names.push((String::from(text_of(get(args, "name"))), get(args, "pins").clone())),
            "place_part" => places.push((String::from(text_of(get(args, "part"))), args.clone())),
            _ => {}
        }
    }
    let size = size.expect("a new_board");
    let kind = |net: &str| -> String { String::from(text_of(found(&kinds, net))) };
    // Each piece of copper: its net, its middle's corners and its radius. Each pad and plate on a net that isn't low.
    let mut copper: Vec<(String, Vec<Point>, i64)> = Vec::new();
    let mut pads: Vec<(String, (i64, i64, i64, i64))> = Vec::new();
    let mut plates: Vec<(String, (i64, i64, i64, i64))> = Vec::new();
    for (tool, args) in edits {
        match tool.as_str() {
            "add_part" => {
                let place = found(&places, text_of(get(args, "name")));
                let pins = get(args, "pins");
                for pad in list_of(found(&prints, text_of(get(args, "footprint")))) {
                    let x = number_of(place, "x") + number_of(pad, "x");
                    let y = number_of(place, "y") + number_of(pad, "y");
                    let (w, h) = (number_of(pad, "w"), number_of(pad, "h"));
                    let pin = text_of(get(pad, "pin"));
                    let net = match pins.get(pin) {
                        Some(Json::Text(net)) if net.len() > 0 => net.clone(),
                        _ => {
                            let mut name = None;
                            for one in list_of(found(&names, text_of(get(args, "device")))) {
                                if text_of(get(one, "number")) == pin {
                                    name = Some(String::from(text_of(get(one, "name"))));
                                }
                            }
                            String::from(text_of(get(pins, &name.expect("the pin's name"))))
                        }
                    };
                    let b = (x - w / 2, y - h / 2, x + w / 2, y + h / 2);
                    let round = matches!(pad.get("round"), Some(Json::Bool(true)));
                    if round {
                        copper.push((net.clone(), vec![(x, y)], w / 2));
                    } else {
                        copper.push((net.clone(), plate_corners(b), 0));
                    }
                    if kind(&net) != "low" {
                        pads.push((net, b));
                    }
                }
            }
            "add_plate" => {
                let b = (number_of(args, "x0"), number_of(args, "y0"), number_of(args, "x1"), number_of(args, "y1"));
                let net = String::from(text_of(get(args, "net")));
                copper.push((net.clone(), plate_corners(b), 0));
                plates.push((net, b));
            }
            "add_track" => {
                let ends = vec![(number_of(args, "x0"), number_of(args, "y0")), (number_of(args, "x1"), number_of(args, "y1"))];
                copper.push((String::from(text_of(get(args, "net"))), ends, number_of(args, "width") / 2));
            }
            _ => {}
        }
    }
    let (width, height) = (number_of(&size, "width"), number_of(&size, "height"));
    for (net, corners, radius) in &copper {
        let off = f.edge(&kind(net)) + radius;
        for (x, y) in corners {
            if *x < off || *y < off || width < x + off || height < y + off {
                return false;
            }
        }
    }
    for i in 0..copper.len() {
        for j in i + 1..copper.len() {
            let ((a, one, ra), (b, two, rb)) = (&copper[i], &copper[j]);
            if a != b {
                let least = (f.apart(&kind(a), &kind(b)) + ra + rb) as i128;
                if against(one, two, least * least) == Ordering::Less {
                    return false;
                }
            }
        }
    }
    let wide = in_mm(get(&f.all, "wide"));
    for (_, (x0, y0, x1, y1)) in &plates {
        if (x1 - x0).min(y1 - y0) < wide {
            return false;
        }
    }
    let mut nets: Vec<&String> = pads.iter().map(|(net, _)| net).collect();
    nets.sort();
    nets.dedup();
    for net in nets {
        let ours: Vec<(i64, i64, i64, i64)> = plates.iter().filter(|(n, _)| n == net).map(|(_, b)| *b).collect();
        let mut group: Vec<usize> = (0..ours.len()).collect();
        for _ in 0..ours.len() {
            for i in 0..ours.len() {
                for j in i + 1..ours.len() {
                    let (a, b) = (ours[i], ours[j]);
                    let shared = (a.2.min(b.2) - a.0.max(b.0), a.3.min(b.3) - a.1.max(b.1));
                    if shared.0.min(shared.1) >= 10_000 && shared.0.max(shared.1) >= wide {
                        let least = group[i].min(group[j]);
                        group[i] = least;
                        group[j] = least;
                    }
                }
            }
        }
        // Each pad lies whole on a plate, the same joined plates carry them all, and no plate is left over.
        let mut common: Option<Vec<usize>> = None;
        for (n, pad) in &pads {
            if n != net {
                continue;
            }
            let mut on: Vec<usize> = Vec::new();
            for (k, b) in ours.iter().enumerate() {
                if inside(*pad, *b) && !on.contains(&group[k]) {
                    on.push(group[k]);
                }
            }
            common = Some(match common {
                None => on,
                Some(before) => before.into_iter().filter(|g| on.contains(g)).collect(),
            });
        }
        let mut groups = group.clone();
        groups.sort();
        groups.dedup();
        if common.map_or(true, |c| c.is_empty()) || groups.len() != 1 {
            return false;
        }
    }
    true
}
