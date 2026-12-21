//! The board on the page beside the files that go to the factory, which have y pointing up: viewer/test.py's
//! `factory`, `gerber`, `same` and `ends`, as they were when it was retired on 21 December 2026.
//!
//! Figures are kept as Python's ints and floats (`Num`), so that a message prints them as test.py printed them. The
//! tolerances (2e-3 mm, cells of 0.1 mm, 3 mm round a part that the device file has changed, 0.01 mm to find the
//! first mask's pad) are the test's own method.

use pyjson::{Num, Value};

/// A figure that a file lacks, such as a hole's size before any tool: it is never near another.
const NONE: Num = Num::Float(f64::NAN);

/// One line of the check's answer: its name, what is wrong, and its note; or a check that was not run, and why.
pub enum Said {
    Checked(String, Vec<String>, String),
    Skipped(String, String),
}

fn list(value: Option<&Value>) -> Vec<Value> {
    match value {
        Some(Value::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

fn num(value: Option<&Value>) -> Num {
    match value.and_then(pyjson::number) {
        Some(n) => n,
        None => NONE,
    }
}

fn at(value: &Value, k: usize) -> Num {
    match value {
        Value::List(items) if k < items.len() => num(Some(&items[k])),
        _ => NONE,
    }
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// `round(n, places)`: an int stays as it is.
fn round(n: Num, places: i64) -> Num {
    match n {
        Num::Int(i) => Num::Int(i),
        Num::Float(x) => Num::Float(pyjson::round_float(x, places)),
    }
}

/// Python's `repr` of a list of numbers.
fn shown(row: &[Num]) -> String {
    let mut out = String::from("[");
    let mut i = 0;
    while i < row.len() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&round(row[i], 3).text());
        i += 1;
    }
    out.push(']');
    out
}

fn truthy(n: Num) -> bool {
    !n.is_zero()
}

/// What a Gerber file flashes, as (x, y, w, h), and what it draws, as (x0, y0, x1, y1, width).
pub fn gerber(text: &str) -> Result<(Vec<Vec<Num>>, Vec<Vec<Num>>), String> {
    let aperture = pyre::compile("%ADD(\\d+)([RC]),([\\d.]+)(?:X([\\d.]+))?\\*%", 0)?;
    let pick = pyre::compile("D(\\d\\d+)\\*", 0)?;
    let step = pyre::compile("(?:X(-?\\d+))?(?:Y(-?\\d+))?D0([123])\\*", 0)?;
    let mut shapes: Vec<(String, (Num, Num))> = Vec::new();
    let (mut flashes, mut strokes) = (Vec::new(), Vec::new());
    let mut now: Option<(Num, Num)> = None;
    let mut here = (Num::Int(0), Num::Int(0));
    for line in pyjson::splitlines(text) {
        if let Some(m) = aperture.match_at_start(&line) {
            let w = Num::Float(float(&m.text(3))?);
            let h = match m.group(4) {
                Some(g) if !g.is_empty() => Num::Float(float(g)?),
                _ => w,
            };
            let name = m.text(1);
            shapes.retain(|(n, _)| *n != name);
            shapes.push((name, (w, h)));
        } else if let Some(m) = pick.match_at_start(&line) {
            let name = m.text(1);
            match shapes.iter().find(|(n, _)| *n == name) {
                Some((_, shape)) => now = Some(*shape),
                None => return Err(format!("KeyError: '{}'", name)),
            }
        } else if let Some(m) = step.match_at_start(&line) {
            let coordinate = |g: Option<&str>, old: Num| -> Result<Num, String> {
                match g {
                    Some(t) if !t.is_empty() => match t.parse::<i128>() {
                        Ok(i) => Ok(Num::Float(i as f64 / 1e6)),
                        Err(_) => Err(format!("invalid literal for int() with base 10: '{}'", t)),
                    },
                    _ => Ok(old),
                }
            };
            let to = (coordinate(m.group(1), here.0)?, coordinate(m.group(2), here.1)?);
            let Some((w, h)) = now else {
                return Err(String::from("TypeError: a Gerber file draws before it picks an aperture"));
            };
            let kind = m.text(3);
            if kind.as_str() == "3" {
                flashes.push(vec![to.0, to.1, w, h]);
            } else if kind.as_str() == "1" {
                strokes.push(vec![here.0, here.1, to.0, to.1, w]);
            }
            here = to;
        }
    }
    Ok((flashes, strokes))
}

fn float(text: &str) -> Result<f64, String> {
    match pyjson::args::python_float(text) {
        Some(x) => Ok(x),
        None => Err(format!("could not convert string to float: '{}'", text)),
    }
}

/// The holes of a drill file, as (x, y, size).
pub fn drill(text: &str) -> Result<Vec<Vec<Num>>, String> {
    let tool = pyre::compile("T(\\d+)C([\\d.]+)", 0)?;
    let pick = pyre::compile("T(\\d+)", 0)?;
    let hole = pyre::compile("X(-?[\\d.]+)Y(-?[\\d.]+)", 0)?;
    let mut sizes: Vec<(String, Num)> = Vec::new();
    let mut size = NONE;
    let mut holes = Vec::new();
    for line in pyjson::splitlines(text) {
        if let Some(m) = tool.match_at_start(&line) {
            let name = m.text(1);
            let d = Num::Float(float(&m.text(2))?);
            sizes.retain(|(n, _)| *n != name);
            sizes.push((name, d));
        } else if let Some(m) = pick.fullmatch(&line) {
            let name = m.text(1);
            size = match sizes.iter().find(|(n, _)| *n == name) {
                Some((_, d)) => *d,
                None => NONE,
            };
        } else if let Some(m) = hole.match_at_start(&line) {
            holes.push(vec![Num::Float(float(&m.text(1))?), Num::Float(float(&m.text(2))?), size]);
        }
    }
    Ok(holes)
}

/// A track, with its ends in one order, as either end may come first.
pub fn ends(track: &[Num]) -> Vec<Num> {
    let first = (track[0].float(), track[1].float());
    let second = (track[2].float(), track[3].float());
    let swap = second.0 < first.0 || (second.0 == first.0 && second.1 < first.1);
    if swap {
        vec![track[2], track[3], track[0], track[1], track[4]]
    } else {
        vec![track[0], track[1], track[2], track[3], track[4]]
    }
}

fn within(row: &[Num], but: &[[f64; 4]]) -> bool {
    let (x, y) = (row[0].float(), row[1].float());
    but.iter().any(|b| b[0] < x && x < b[2] && b[1] < y && y < b[3])
}

fn near_enough(theirs: &[Num], mine: &[Num]) -> bool {
    let mut i = 0;
    while i < theirs.len() && i < mine.len() {
        if !((theirs[i].float() - mine[i].float()).abs() <= 2e-3) {
            return false;
        }
        i += 1;
    }
    true
}

/// Two lists of figures, in any order: what is in one of them only. `but` holds boxes to leave out.
pub fn same(mine: &[Vec<Num>], theirs: &[Vec<Num>], what: &str, but: &[[f64; 4]]) -> Vec<String> {
    let mut out = Vec::new();
    // Rows by their place rounded to 0.1 mm, the places in the order they were first seen.
    let mut near: Vec<((f64, f64), Vec<Vec<Num>>)> = Vec::new();
    for row in theirs {
        let key = (round(row[0], 1).float(), round(row[1], 1).float());
        match near.iter_mut().find(|(k, _)| *k == key) {
            Some((_, rows)) => rows.push(row.clone()),
            None => near.push((key, vec![row.clone()])),
        }
    }
    for row in mine {
        let (x, y) = (round(row[0], 1), round(row[1], 1));
        let mut found = false;
        for i in [0.0, -1.0, 1.0] {
            for j in [0.0, -1.0, 1.0] {
                if found {
                    continue;
                }
                let key = (pyjson::round_float(x.float() + i / 10.0, 1), pyjson::round_float(y.float() + j / 10.0, 1));
                if let Some((_, rows)) = near.iter_mut().find(|(k, _)| *k == key) {
                    if let Some(at) = rows.iter().position(|r| near_enough(r, row)) {
                        rows.remove(at);
                        found = true;
                    }
                }
            }
        }
        if !found && !within(row, but) {
            out.push(format!("the viewer has a {} at {}, and the factory's files don't", what, shown(row)));
        }
    }
    for (_, rows) in &near {
        for row in rows {
            if !within(row, but) {
                out.push(format!("the factory's files have a {} at {}, and the viewer doesn't", what, shown(row)));
            }
        }
    }
    out
}

/// The first file of the folder whose name ends so, in the order of the names.
fn find(names: &[String], end: &str) -> Option<String> {
    let mut hits: Vec<&String> = names.iter().filter(|n| n.ends_with(end)).collect();
    hits.sort();
    hits.first().map(|n| (*n).clone())
}

/// The checks of the board beside the factory's files. `names` are the files in RESULTS/factory, or none if there is
/// no such folder; `read(name)` gives one's text.
pub fn factory<F: FnMut(&str) -> Result<String, String>>(made: &Value, names: Option<Vec<String>>, mut read: F) -> Result<Vec<Said>, String> {
    let name = "the board beside the factory's files";
    let board = match made.get("board") {
        Some(b @ Value::Object(_)) => b.clone(),
        _ => return Ok(vec![Said::Skipped(String::from(name), String::from("there is no board, or no factory folder"))]),
    };
    let names = names.unwrap_or_default();
    let Some(mask_file) = find(&names, "F_Mask.gbr") else {
        return Ok(vec![Said::Skipped(String::from(name), String::from("there is no board, or no factory folder"))]);
    };
    let high = num(board.get("h"));
    let parts = list(made.get("parts"));
    let mut pads: Vec<Value> = Vec::new();
    for p in &parts {
        pads.extend(list(p.get("pads")));
    }
    let changed: Vec<String> = list(made.get("changed")).iter().map(|c| text_of(Some(c))).collect();
    let mut but: Vec<[f64; 4]> = Vec::new();
    for p in &parts {
        if changed.contains(&text_of(p.get("ref"))) {
            if let Some(place @ Value::Object(_)) = p.get("place") {
                let b = list(place.get("box"));
                if b.len() == 4 {
                    let v = |k: usize| num(Some(&b[k]));
                    but.push([
                        v(0).sub(Num::Int(3)).float(),
                        high.sub(v(3)).sub(Num::Int(3)).float(),
                        v(2).add(Num::Int(3)).float(),
                        high.sub(v(1)).add(Num::Int(3)).float(),
                    ]);
                }
            }
        }
    }
    let left = if but.is_empty() { String::new() } else { format!(", without the places of {} parts that the device file has changed since", but.len()) };
    let mut out = Vec::new();

    let (mask, _) = gerber(&read(&mask_file)?)?;
    let Some(first) = mask.first() else {
        return Err(String::from("IndexError: the solder mask flashes nothing"));
    };
    let mut grown = Num::Float(f64::NAN);
    for pad in &pads {
        if (at(pad, 1).float() - first[0].float()).abs() < 0.01 && (high.sub(at(pad, 2)).float() - first[1].float()).abs() < 0.01 {
            grown = first[2].sub(at(pad, 3));
            break;
        }
    }
    let mut turned = 0;
    for p in &parts {
        if let Some(place @ Value::Object(_)) = p.get("place") {
            if place.truthy() && num(place.get("turn")).float() % 360.0 != 0.0 {
                turned += 1;
            }
        }
    }
    let mine: Vec<Vec<Num>> = pads.iter().map(|pad| vec![at(pad, 1), high.sub(at(pad, 2)), at(pad, 3).add(grown), at(pad, 4).add(grown)]).collect();
    out.push(Said::Checked(
        String::from("every pad stands where the solder mask opens, at its size"),
        same(&mine, &mask, "pad", &but),
        format!("{} pads, {} of the parts turned, the mask {} mm larger{}", pads.len(), turned, pyjson::fixed(grown.float(), 2), left),
    ));

    let plates = list(board.get("plates"));
    let tracks = list(board.get("tracks"));
    let vias = list(board.get("vias"));
    for (back, end) in [(0.0, "F_Cu.gbr"), (1.0, "B_Cu.gbr")] {
        let Some(file) = find(&names, end) else {
            return Err(format!("TypeError: no file ends in {}", end));
        };
        let (flashes, strokes) = gerber(&read(&file)?)?;
        let mut mine: Vec<Vec<Num>> = Vec::new();
        for p in &plates {
            if at(p, 1).float() == back {
                let (x0, y0, x1, y1) = (at(p, 2), at(p, 3), at(p, 4), at(p, 5));
                mine.push(vec![x0.add(x1).div(Num::Int(2)), high.sub(y0.add(y1).div(Num::Int(2))), x1.sub(x0), y1.sub(y0)]);
            }
        }
        for pad in &pads {
            if truthy(at(pad, 5)) || back == 0.0 {
                mine.push(vec![at(pad, 1), high.sub(at(pad, 2)), at(pad, 3), at(pad, 4)]);
            }
        }
        for v in &vias {
            mine.push(vec![at(v, 1), high.sub(at(v, 2)), at(v, 3), at(v, 3)]);
        }
        let mut drawn: Vec<Vec<Num>> = Vec::new();
        for t in &tracks {
            if at(t, 1).float() == back {
                drawn.push(vec![at(t, 2), high.sub(at(t, 3)), at(t, 4), high.sub(at(t, 5)), at(t, 6)]);
            }
        }
        let side = if back == 1.0 { "back" } else { "front" };
        let mut bad = same(&mine, &flashes, "piece of copper", &but);
        let ours: Vec<Vec<Num>> = drawn.iter().map(|t| ends(t)).collect();
        let theirs: Vec<Vec<Num>> = strokes.iter().map(|t| ends(t)).collect();
        bad.extend(same(&ours, &theirs, "track", &[]));
        out.push(Said::Checked(
            format!("the {} copper is the copper in {}", side, end),
            bad,
            format!("{} plates, pads and vias, {} tracks{}", mine.len(), drawn.len(), left),
        ));
    }

    let Some(file) = find(&names, "PTH.drl") else {
        return Err(String::from("AttributeError: there is no drill file"));
    };
    let holes = drill(&read(&file)?)?;
    let mut mine: Vec<Vec<Num>> = Vec::new();
    for v in &vias {
        mine.push(vec![at(v, 1), high.sub(at(v, 2)), at(v, 4)]);
    }
    for pad in &pads {
        if truthy(at(pad, 5)) {
            mine.push(vec![at(pad, 1), high.sub(at(pad, 2)), at(pad, 5)]);
        }
    }
    out.push(Said::Checked(String::from("every hole is a hole of the drill file"), same(&mine, &holes, "hole", &but), format!("{} holes{}", mine.len(), left)));
    Ok(out)
}
