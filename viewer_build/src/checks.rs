//! The checks of viewer/test.py that read the model and nothing else a browser would: what the page lacks of the
//! device file, what the schematic joins, what lies on what, which parts are off the board, what each track ends on,
//! where each figure comes from. Each gives the list of what is wrong; an empty one passes.
//!
//! The tolerances (a point on a line within 1e-3, words 0.08 apart, a word's height 0.72 of its size) are the test's
//! own method, as they are in viewer/test.py.

use crate::facts::Type;
use crate::py;
use crate::symbols::wide;
use pyjson::Value;

fn list(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::List(items)) => items.as_slice(),
        _ => &[],
    }
}

fn fields(value: Option<&Value>) -> &[(String, Value)] {
    match value {
        Some(Value::Object(f)) => f.as_slice(),
        _ => &[],
    }
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

fn num(value: Option<&Value>) -> f64 {
    match value {
        Some(v) => py::float_of_value(v),
        None => f64::NAN,
    }
}

fn at(value: &Value, k: usize) -> Option<&Value> {
    match value {
        Value::List(items) if k < items.len() => Some(&items[k]),
        _ => None,
    }
}

/// `net or None`: a net, or none for an empty one.
fn net_or_none(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::Text(t)) if !t.is_empty() => Some(t.clone()),
        _ => None,
    }
}

fn shown(net: &Option<String>) -> String {
    match net {
        Some(n) => n.clone(),
        None => String::from("None"),
    }
}

/// What the page lacks of the device file: parts, nets, pins, and what joins what.
pub fn whole(made: &Value, device: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let parts = list(made.get("parts"));
    for (reference, part) in fields(device.get("parts")) {
        let Some(mine) = parts.iter().find(|p| text_of(p.get("ref")) == *reference) else {
            out.push(format!("part {} is missing", reference));
            continue;
        };
        let pins = list(mine.get("pins"));
        for (pin, net) in fields(part.get("pins")) {
            // A dict keeps the last of a name given twice.
            let mut found: Option<&Value> = None;
            for p in pins {
                if text_of(p.get("name")) == *pin {
                    found = Some(p);
                }
            }
            match found {
                None => out.push(format!("pin {}.{} is missing", reference, pin)),
                Some(p) => {
                    let (a, b) = (net_or_none(p.get("net")), net_or_none(Some(net)));
                    if a != b {
                        out.push(format!("pin {}.{} joins {}, and the device file says {}", reference, pin, shown(&a), shown(&b)));
                    }
                }
            }
        }
    }
    let nets = list(made.get("nets"));
    for n in list(device.get("nets")) {
        let name = text_of(n.get("name"));
        if !nets.iter().any(|m| text_of(m.get("name")) == name) {
            out.push(format!("net {} is missing", name));
        }
    }
    out
}

type Point = (f64, f64);

fn dist(a: Point, b: Point) -> f64 {
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    (dx * dx + dy * dy).sqrt()
}

fn least(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn most(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// Whether the point p lies on the line from a to b.
pub fn on(p: Point, a: Point, b: Point) -> bool {
    let e = 1e-3;
    if !(least(a.0, b.0) - e <= p.0 && p.0 <= most(a.0, b.0) + e && least(a.1, b.1) - e <= p.1 && p.1 <= most(a.1, b.1) + e) {
        return false;
    }
    ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)).abs() <= e * most(1.0, dist(a, b))
}

fn point(value: &Value, i: usize, j: usize) -> Point {
    (num(at(value, i)), num(at(value, j)))
}

fn root(group: &[usize], i: usize) -> usize {
    let mut i = i;
    while group[i] != i {
        i = group[i];
    }
    i
}

/// Follows the drawn wires and names, and compares what they join with the device file.
pub fn joined(made: &Value, device: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: Vec<(String, Vec<(String, Option<String>)>)> = Vec::new();
    // For each net, its pieces: whether a name stands in it, the pins in it, and the block.
    let mut places: Vec<(String, Vec<(bool, Vec<String>, String)>)> = Vec::new();
    let empty = Value::Null;
    for block in list(made.get("sheet").unwrap_or(&empty).get("blocks")) {
        let block_name = text_of(block.get("name"));
        let mut lines: Vec<(String, Point, Point)> = Vec::new();
        let mut pins: Vec<(String, Point, String)> = Vec::new();
        for w in list(block.get("wires")) {
            let net = text_of(w.get("net"));
            for l in list(w.get("lines")) {
                lines.push((net.clone(), point(l, 0, 1), point(l, 2, 3)));
            }
        }
        for s in list(block.get("symbols")) {
            let reference = text_of(s.get("ref"));
            if seen.iter().any(|e| e.0 == reference) {
                out.push(format!("{} is drawn twice", reference));
            }
            let mut mine = Vec::new();
            for p in list(s.get("pins")) {
                let name = text_of(at(p, 0));
                let net = net_or_none(at(p, 1));
                if let Some(n) = &net {
                    pins.push((n.clone(), point(p, 2, 3), format!("{}.{}", reference, name)));
                }
                mine.retain(|e: &(String, Option<String>)| e.0 != name);
                mine.push((name, match at(p, 1) {
                    Some(Value::Text(t)) => Some(t.clone()),
                    _ => None,
                }));
            }
            seen.retain(|e| e.0 != reference);
            seen.push((reference, mine));
        }
        let mut tags: Vec<(String, Point)> = Vec::new();
        for t in list(block.get("tags")) {
            tags.push((text_of(t.get("net")), point(t.get("at").unwrap_or(&empty), 0, 1)));
        }
        // Two nets may cross, and must not touch: no end of one lies on the other.
        for (net, a, b) in &lines {
            for (other, c, d) in &lines {
                if net != other && (on(*a, *c, *d) || on(*b, *c, *d)) {
                    out.push(format!("in {}, a wire of {} touches one of {}", block_name, net, other));
                }
            }
            for (other, p, who) in &pins {
                if net != other && on(*p, *a, *b) {
                    out.push(format!("in {}, a wire of {} touches {}, which is on {}", block_name, net, who, other));
                }
            }
        }
        let mut nets: Vec<String> = Vec::new();
        for p in &pins {
            if !nets.contains(&p.0) {
                nets.push(p.0.clone());
            }
        }
        for net in &nets {
            let mut mine: Vec<(Point, Point)> = Vec::new();
            for (n, a, b) in &lines {
                if n == net {
                    mine.push((*a, *b));
                }
            }
            // (is a name, where, whose)
            let mut nodes: Vec<(bool, Point, String)> = Vec::new();
            for (n, p, who) in &pins {
                if n == net {
                    nodes.push((false, *p, who.clone()));
                }
            }
            for (n, p) in &tags {
                if n == net {
                    nodes.push((true, *p, String::new()));
                }
            }
            let m = mine.len();
            let mut group: Vec<usize> = (0..m + nodes.len()).collect();
            let mut i = 0;
            while i < m {
                let (a, b) = mine[i];
                let mut j = 0;
                while j < i {
                    let (c, d) = mine[j];
                    if on(a, c, d) || on(b, c, d) || on(c, a, b) || on(d, a, b) {
                        let (ri, rj) = (root(&group, i), root(&group, j));
                        group[ri] = rj;
                    }
                    j += 1;
                }
                let mut k = 0;
                while k < nodes.len() {
                    if on(nodes[k].1, a, b) {
                        let (rk, ri) = (root(&group, m + k), root(&group, i));
                        group[rk] = ri;
                    }
                    k += 1;
                }
                i += 1;
            }
            let mut k = 0;
            while k < nodes.len() {
                let mut j = 0;
                while j < k {
                    if dist(nodes[k].1, nodes[j].1) < 1e-3 {
                        let (rk, rj) = (root(&group, m + k), root(&group, m + j));
                        group[rk] = rj;
                    }
                    j += 1;
                }
                k += 1;
            }
            let mut pieces: Vec<(usize, Vec<usize>)> = Vec::new();
            let mut k = 0;
            while k < nodes.len() {
                let r = root(&group, m + k);
                match pieces.iter().position(|p| p.0 == r) {
                    Some(at) => pieces[at].1.push(k),
                    None => pieces.push((r, vec![k])),
                }
                k += 1;
            }
            for (_, piece) in &pieces {
                let named = piece.iter().any(|k| nodes[*k].0);
                let mut who = Vec::new();
                for k in piece {
                    if !nodes[*k].0 {
                        who.push(nodes[*k].2.clone());
                    }
                }
                let entry = (named, who, block_name.clone());
                match places.iter().position(|p| p.0 == *net) {
                    Some(at) => places[at].1.push(entry),
                    None => places.push((net.clone(), vec![entry])),
                }
            }
        }
    }
    for (net, pieces) in &places {
        if pieces.len() > 1 {
            for (named, who, where_) in pieces {
                if !named {
                    out.push(format!("{} on {} in {}: neither a wire nor a name joins them to the rest", py::join(who, ", "), net, where_));
                }
            }
        }
    }
    for (reference, part) in fields(device.get("parts")) {
        let Some(mine) = seen.iter().find(|e| e.0 == *reference) else {
            out.push(format!("{} is not in the schematic", reference));
            continue;
        };
        for (pin, net) in fields(part.get("pins")) {
            let want = net_or_none(Some(net));
            let have = mine.1.iter().find(|e| e.0 == *pin);
            let same = match have {
                Some((_, n)) => *n == want,
                None => false,
            };
            if !same {
                let said = match have {
                    Some((_, Some(n))) => n.clone(),
                    Some((_, None)) => String::from("None"),
                    None => String::from("nothing"),
                };
                out.push(format!("the schematic has {}.{} on {}, and the device file on {}", reference, pin, said, py::str_of(net)));
            }
        }
    }
    out
}

fn box_of(ty: &Type, words: &Value) -> [f64; 4] {
    let (x, y, size) = (num(at(words, 0)), num(at(words, 1)), num(at(words, 2)));
    let anchor = text_of(at(words, 3));
    let w = wide(ty, &text_of(at(words, 4)), size);
    let x0 = if anchor.as_str() == "l" {
        x
    } else if anchor.as_str() == "r" {
        x - w
    } else {
        x - w / 2.0
    };
    [x0, y - size * 0.36, x0 + w, y + size * 0.36]
}

fn four(value: Option<&Value>) -> [f64; 4] {
    let v = value.unwrap_or(&Value::Null);
    [num(at(v, 0)), num(at(v, 1)), num(at(v, 2)), num(at(v, 3))]
}

/// Words, names of nets, symbols and wires that lie on one another in the schematic.
pub fn collide(made: &Value, ty: &Type) -> Vec<String> {
    let slack = 0.08;
    let meet = |a: &[f64; 4], b: &[f64; 4]| a[0] + slack < b[2] && b[0] + slack < a[2] && a[1] + slack < b[3] && b[1] + slack < a[3];
    let mut out = Vec::new();
    let empty = Value::Null;
    for block in list(made.get("sheet").unwrap_or(&empty).get("blocks")) {
        let name = text_of(block.get("name"));
        // (what, which, whose, where)
        let mut things: Vec<(&str, String, Option<String>, [f64; 4])> = Vec::new();
        for s in list(block.get("symbols")) {
            let reference = text_of(s.get("ref"));
            things.push(("the body of", reference.clone(), Some(reference.clone()), four(s.get("box"))));
            for t in list(s.get("texts")) {
                things.push(("the words", text_of(at(t, 4)), Some(reference.clone()), box_of(ty, t)));
            }
        }
        for t in list(block.get("tags")) {
            things.push(("the name", text_of(t.get("net")), None, four(t.get("box"))));
        }
        let (bw, bh) = (num(block.get("w")), num(block.get("h")));
        let mut i = 0;
        while i < things.len() {
            let a = &things[i];
            let mut j = 0;
            while j < i {
                let b = &things[j];
                if (a.2.is_none() || a.2 != b.2) && meet(&a.3, &b.3) {
                    out.push(format!("in {}, {} {} and {} {}", name, a.0, a.1, b.0, b.1));
                } else if a.2.is_some() && a.2 == b.2 && a.0 == "the words" && b.0 == "the words" && meet(&a.3, &b.3) {
                    out.push(format!("in {}, the words {} and {} of {}", name, a.1, b.1, shown(&a.2)));
                }
                j += 1;
            }
            if !(a.3[0] >= 0.0 && a.3[1] >= 0.0 && a.3[2] <= bw && a.3[3] <= bh) {
                out.push(format!("in {}, {} {} stands outside the block", name, a.0, a.1));
            }
            for w in list(block.get("wires")) {
                let net = text_of(w.get("net"));
                for l in list(w.get("lines")) {
                    if a.0 == "the name" && a.1 == net {
                        continue;
                    }
                    let (x0, y0, x1, y1) = (num(at(l, 0)), num(at(l, 1)), num(at(l, 2)), num(at(l, 3)));
                    let line = [least(x0, x1) - slack, least(y0, y1) - slack, most(x0, x1) + slack, most(y0, y1) + slack];
                    let inner = [a.3[0] + slack, a.3[1] + slack, a.3[2] - slack, a.3[3] - slack];
                    if meet(&a.3, &line) && meet(&inner, &line) {
                        out.push(format!("in {}, a wire of {} runs through {} {}", name, net, a.0, a.1));
                    }
                }
            }
            i += 1;
        }
    }
    out
}

/// The parts that the page puts on the board, or off it, wrongly.
pub fn off_board(made: &Value, device: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let parts = list(made.get("parts"));
    let off = list(made.get("off"));
    for (reference, _) in fields(device.get("parts")) {
        let placed = parts.iter().any(|p| text_of(p.get("ref")) == *reference && p.get("place").is_some());
        let listed = off.iter().any(|o| text_of(Some(o)) == *reference);
        if placed == listed {
            out.push(reference.clone());
        }
    }
    out
}

/// A pad joins the net that its own copper is on: each track's end on a pad has the pad's net.
pub fn nets_of_copper(made: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let empty = Value::Null;
    let board = made.get("board").unwrap_or(&empty);
    let mut names = Vec::new();
    for n in list(made.get("nets")) {
        names.push(text_of(n.get("name")));
    }
    for p in list(made.get("parts")) {
        let pins = list(p.get("pins"));
        for pad in list(p.get("pads")) {
            let k = num(at(pad, 0)) as i64;
            let (x, y, w, h) = (num(at(pad, 1)), num(at(pad, 2)), num(at(pad, 3)), num(at(pad, 4)));
            let hole = match at(pad, 5) {
                Some(v) => v.truthy(),
                None => false,
            };
            let net = if k >= 0 && (k as usize) < pins.len() { net_or_any(pins[k as usize].get("net")) } else { None };
            for t in list(board.get("tracks")) {
                let n = num(at(t, 0)) as i64;
                let back = match at(t, 1) {
                    Some(v) => v.truthy(),
                    None => false,
                };
                let ends = [point(t, 2, 3), point(t, 4, 5)];
                let lands = ends.iter().any(|(a, b)| (a - x).abs() < w / 2.0 - 0.01 && (b - y).abs() < h / 2.0 - 0.01);
                // names[n], with Python's count from the end for n < 0.
                let at_n = if n >= 0 { n as usize } else { (names.len() as i64 + n) as usize };
                let name = names.get(at_n).cloned();
                if (hole || !back) && lands && name != net {
                    let pin = if k >= 0 && (k as usize) < pins.len() { text_of(pins[k as usize].get("name")) } else { String::new() };
                    out.push(format!("a track of {} ends on {}.{}, which is on {}", shown(&name), text_of(p.get("ref")), pin, shown(&net)));
                }
            }
        }
    }
    out
}

fn net_or_any(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

/// The figures that a text holds, each rounded to 9 places, as test.py's `numbers`.
pub fn numbers(text: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let Ok(rx) = pyre::compile("-?\\d+(?:\\.\\d+)?(?:e-?\\d+)?", 0) else {
        return out;
    };
    for t in rx.find_texts(text) {
        if let Ok(x) = py::float_of(&t) {
            out.push(pyjson::round_float(x, 9).to_bits());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn has(set: &[u64], value: &Value) -> bool {
    let x = pyjson::round_float(py::float_of_value(value), 9);
    // 0.0 and -0.0 are one in a set of floats.
    set.binary_search(&x.to_bits()).is_ok() || (x == 0.0 && (set.binary_search(&0.0f64.to_bits()).is_ok() || set.binary_search(&(-0.0f64).to_bits()).is_ok()))
}

/// Every figure on the page stands in the file that it names, and its limit there or in the device's own files.
/// `source(name)` gives the text of a results file.
pub fn figures<F: FnMut(&str) -> Option<String>>(made: &Value, of_device: &[u64], mut source: F) -> Vec<String> {
    let mut out = Vec::new();
    let mut known: Vec<(String, Vec<u64>)> = Vec::new();
    for f in list(made.get("findings")) {
        let src = text_of(f.get("src"));
        if !known.iter().any(|k| k.0 == src) {
            let set = match source(&src) {
                Some(t) => numbers(&t),
                None => Vec::new(),
            };
            known.push((src.clone(), set));
        }
        let Some(set) = known.iter().find(|k| k.0 == src).map(|k| &k.1) else {
            continue;
        };
        let (station, what) = (text_of(f.get("station")), py::str_of(f.get("what").unwrap_or(&Value::Null)));
        let value = f.get("value").unwrap_or(&Value::Null);
        if !has(set, value) {
            out.push(format!("{}: {}: {} isn't in {}", station, what, py::str_of(value), src));
        }
        if let Some(limit) = f.get("limit") {
            if !matches!(limit, Value::Null) && !has(set, limit) && !has(of_device, limit) {
                out.push(format!("{}: {}: the limit {} isn't in {} nor in the device file", station, what, py::str_of(limit), src));
            }
        }
    }
    out
}

/// The figures that name a part or a net which isn't there.
pub fn names_there(made: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let parts = list(made.get("parts"));
    let nets = list(made.get("nets"));
    for f in list(made.get("findings")) {
        for o in list(f.get("on")) {
            let o = text_of(Some(o));
            if o.as_str() == "device" {
                continue;
            }
            let Some(colon) = o.find(':') else {
                out.push(format!("{}: {}", py::str_of(f.get("what").unwrap_or(&Value::Null)), o));
                continue;
            };
            let name = &o[colon + 1..];
            let there = if o.starts_with("part:") {
                parts.iter().any(|p| text_of(p.get("ref")).as_str() == name)
            } else {
                nets.iter().any(|n| text_of(n.get("name")).as_str() == name)
            };
            if !there {
                out.push(format!("{}: {}", py::str_of(f.get("what").unwrap_or(&Value::Null)), o));
            }
        }
    }
    out
}

/// What the page shows of a file beside the results that the file doesn't say: the names whose values differ.
pub fn beside(made: &Value, key: &str, file: &Value, left_out: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let empty = Value::Null;
    let shown = made.get(key).unwrap_or(&empty);
    for (k, v) in fields(Some(file)) {
        if left_out.contains(&k.as_str()) {
            continue;
        }
        let same = match shown.get(k) {
            Some(mine) => py::same(mine, v),
            None => false,
        };
        if !same {
            out.push(k.clone());
        }
    }
    out
}

/// The stations and figures of a findings.json that the page doesn't show as the file says, and whether the figure
/// furthest past its limit comes first.
pub fn shown_as_given(made: &Value, given: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let stations = list(made.get("stations"));
    let findings = list(made.get("findings"));
    for station in list(given.get("stations")) {
        let name = text_of(station.get("station"));
        let verdict = station.get("verdict").unwrap_or(&Value::Null);
        let shown_verdict = stations.iter().find(|s| text_of(s.get("station")) == name).and_then(|s| s.get("verdict"));
        let same = match shown_verdict {
            Some(v) => py::same(v, verdict),
            None => false,
        };
        if !same {
            out.push(format!("{} isn't shown as {}", name, py::str_of(verdict)));
        }
        for f in list(station.get("findings")) {
            let value = f.get("value").unwrap_or(&Value::Null);
            let limit = f.get("limit").unwrap_or(&Value::Null);
            let sense = match f.get("sense") {
                Some(s) => s.clone(),
                None => py::text("at most"),
            };
            let there = findings.iter().any(|g| {
                text_of(g.get("station")) == name
                    && py::same(g.get("value").unwrap_or(&Value::Null), value)
                    && py::same(g.get("limit").unwrap_or(&Value::Null), limit)
                    && py::same(g.get("sense").unwrap_or(&Value::Null), &sense)
            });
            if !there {
                out.push(format!("{} isn't shown", py::str_of(f.get("what").unwrap_or(&Value::Null))));
            }
        }
    }
    out
}

/// What the page asks of the network, outside its model: a link to another host, an import, a fetch.
pub fn network(page: &str) -> Result<Vec<String>, py::Fault> {
    let model = pyre::compile("<script type=\"application/json\".*?</script>", pyre::DOTALL)?;
    let outside = model.sub(page, |_| String::new());
    let rx = pyre::compile("(?:src|href)=\"(?:https?:)?//[^\"]*\"|@import[^;]*|url\\((?!data:)[^)]*\\)|\\bfetch\\([^)]*\\)|XMLHttpRequest|WebSocket", 0)?;
    Ok(rx.find_texts(&outside))
}

/// Home paths and addresses of people on the page.
pub fn private(page: &str) -> Result<Vec<String>, py::Fault> {
    let rx = pyre::compile("/home/\\w+|/Users/\\w+|[\\w.]+@[\\w.]+\\.\\w{2,}", 0)?;
    Ok(rx.find_texts(page))
}
