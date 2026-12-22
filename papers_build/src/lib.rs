//! The papers that go with the device, and a drawing of its box: a port of papers/build.py that writes the same files,
//! byte for byte.
//!
//! The core is pure: it reads files and the specification only through viewer_build's `World` port. Its words,
//! colours, limits and file names are papers/<device>.json's, the file the Python reads too. The drawing's own
//! geometry (its margins, the sizes of its type and lines) is method, and stays here as it stays in the Python.

use pyjson::Value;
use viewer_build::model::{join, loads, utf8};
use viewer_build::py::{self, Fault};
use viewer_build::World;

#[cfg(test)]
mod tests;


fn get<'a>(value: &'a Value, key: &str, what: &str) -> Result<&'a Value, Fault> {
    match value.get(key) {
        Some(v) => Ok(v),
        None => Err(format!("{} has no {}", what, key)),
    }
}

fn path<'a>(value: &'a Value, keys: &[&str]) -> Result<&'a Value, Fault> {
    let mut here = value;
    let mut said = String::from("the file");
    for k in keys {
        here = get(here, k, &said)?;
        said = format!("{}[{}]", said, k);
    }
    Ok(here)
}

fn text<'a>(value: &'a Value, keys: &[&str]) -> Result<&'a str, Fault> {
    match path(value, keys)? {
        Value::Text(t) => Ok(t.as_str()),
        _ => Err(format!("{} is not a text", keys.join("."))),
    }
}

fn nth(value: &Value, k: usize) -> Result<&Value, Fault> {
    match value {
        Value::List(items) if k < items.len() => Ok(&items[k]),
        Value::List(_) => Err(String::from("list index out of range")),
        _ => Err(String::from("not a list")),
    }
}

fn number(value: &Value) -> Result<f64, Fault> {
    match pyjson::number(value) {
        Some(n) => Ok(n.float()),
        None => Err(format!("{} is not a number", pyjson::repr(value))),
    }
}

fn r(x: f64) -> String {
    pyjson::float_repr(x)
}

fn f0(x: f64) -> String {
    pyjson::fixed(x, 0)
}

fn f1(x: f64) -> String {
    pyjson::fixed(x, 1)
}

/// Python's `format(value, spec)` for the specs the papers use: `.Nf`, `.N%` and `.N` on a text, which cuts it.
pub fn format(value: &Value, spec: &str) -> Result<String, Fault> {
    let chars: Vec<char> = spec.chars().collect();
    let mut i = 0;
    let mut places: Option<usize> = None;
    if i < chars.len() && chars[i] == '.' {
        i += 1;
        let mut n = 0usize;
        let from = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            n = n * 10 + (chars[i] as usize - '0' as usize);
            i += 1;
        }
        if i == from {
            return Err(String::from("Format specifier missing precision"));
        }
        places = Some(n);
    }
    let kind = if i < chars.len() { Some(chars[i]) } else { None };
    if i + 1 < chars.len() || (kind.is_some() && kind != Some('f') && kind != Some('%')) {
        return Err(format!("the papers' builder doesn't take the format {}", spec));
    }
    match (value, kind) {
        (Value::Int(_) | Value::Float(_) | Value::Bool(_), Some('f')) => Ok(pyjson::fixed(number(value)?, places.unwrap_or(6))),
        (Value::Int(_) | Value::Float(_) | Value::Bool(_), Some('%')) => Ok(pyjson::percent(number(value)?, places.unwrap_or(6))),
        (Value::Text(t), None) => match places {
            Some(n) => Ok(py::first_chars(t, n)),
            None => Ok(t.clone()),
        },
        _ => Err(format!("the papers' builder can't format {} with {}", pyjson::repr(value), spec)),
    }
}

/// Puts the figures where the text says {device.rating.power.0} or {release.sha256:.16}: a path through `given`, and
/// Python's format after the colon.
pub fn fill(template: &str, given: &Value) -> Result<String, Fault> {
    let rx = pyre::compile("\\{([\\w.]+)(?::([^}]*))?\\}", 0)?;
    let mut fault: Option<Fault> = None;
    let out = rx.sub(template, |m| {
        let mut at = given;
        for step in py::split_on(&m.text(1), ".") {
            let next = match at {
                Value::List(items) => match py::int_of(&step) {
                    Ok(k) if k >= 0 && (k as usize) < items.len() => Some(&items[k as usize]),
                    Ok(k) if k < 0 && ((-k) as usize) <= items.len() => Some(&items[items.len() - ((-k) as usize)]),
                    _ => None,
                },
                Value::Object(_) => at.get(&step),
                _ => None,
            };
            match next {
                Some(v) => at = v,
                None => {
                    fault = Some(format!("{} has nothing at {}", m.text(0), step));
                    return String::new();
                }
            }
        }
        match m.group(2) {
            Some(spec) if !spec.is_empty() => match format(at, spec) {
                Ok(t) => t,
                Err(f) => {
                    fault = Some(f);
                    String::new()
                }
            },
            _ => pyjson::str_of(at),
        }
    });
    match fault {
        Some(f) => Err(f),
        None => Ok(out),
    }
}

/// The number in front of a unit: `figure(entry)` of papers/build.py.
pub fn figure(entry: &Value) -> Result<f64, Fault> {
    let first = match nth(entry, 0)? {
        Value::Text(t) => t.clone(),
        other => return Err(format!("{} is not a figure", pyjson::repr(other))),
    };
    let rx = pyre::compile("-?[\\d.]+", 0)?;
    match rx.match_at_start(&first) {
        Some(m) => py::float_of(&m.text(0)),
        None => Err(format!("{} has no number in front", first)),
    }
}

/// A length in mm, a share or a plain figure out of the device file: `amount()` of materials/check.py, whose table of
/// units this keeps as it is.
pub fn amount(entry: &Value) -> Result<f64, Fault> {
    let first = match entry {
        Value::List(_) => nth(entry, 0)?,
        _ => entry,
    };
    let Value::Text(t) = first else {
        return Err(format!("{} is not an amount", pyjson::repr(first)));
    };
    let rx = pyre::compile("(-?[\\d.]+) ?(.*)", 0)?;
    let Some(m) = rx.fullmatch(t) else {
        return Err(format!("{} is not an amount", t));
    };
    let value = py::float_of(&m.text(1))?;
    let scale = match m.text(2).as_str() {
        "mm" => 1.0,
        "um" => 1e-3,
        "m" => 1e3,
        "" => 1.0,
        other => return Err(format!("the unit {} is not a length", other)),
    };
    Ok(value * scale)
}

fn round_int(x: f64) -> Value {
    py::int(py::round_even(x))
}

/// What the run left, as papers/build.py's `read()` takes it.
pub struct Read {
    pub device: Value,
    pub size: Value,
    pub places: Vec<(String, Value)>,
    pub release: Value,
    pub materials: Value,
}

pub fn read<W: World>(world: &mut W, facts: &Value, device_at: &str, results: &str) -> Result<Read, Fault> {
    let names = get(facts, "files", "the papers' facts")?;
    let mut device = loads(&utf8(world.read(device_at)?, device_at)?, device_at)?;
    if device.get("rules").is_none() {
        device = world.compose(&device)?;
    }
    let log = join(results, text(names, &["board_log"])?);
    let mut calls = Vec::new();
    for line in pyjson::splitlines(&utf8(world.read(&log)?, &log)?) {
        calls.push(loads(&line, "a line of the board's log")?);
    }
    let mut size = None;
    let mut places: Vec<(String, Value)> = Vec::new();
    for c in &calls {
        let tool = get(c, "tool", "an edit")?;
        if py::same(tool, &py::text("new_board")) && size.is_none() {
            size = Some(get(c, "args", "an edit")?.clone());
        }
        if py::same(tool, &py::text("place_part")) {
            let args = get(c, "args", "an edit")?;
            let Value::Text(part) = get(args, "part", "a place_part")? else {
                return Err(String::from("a place_part's part is not a name"));
            };
            let mut done = false;
            for p in places.iter_mut() {
                if p.0 == *part {
                    p.1 = args.clone();
                    done = true;
                }
            }
            if !done {
                places.push((part.clone(), args.clone()));
            }
        }
    }
    let Some(size) = size else {
        return Err(String::from("the board's log has no new_board"));
    };
    let release_at = join(results, text(names, &["release"])?);
    let release = loads(&utf8(world.read(&release_at)?, &release_at)?, &release_at)?;
    let materials_at = join(results, text(names, &["materials"])?);
    let materials = loads(&utf8(world.read(&materials_at)?, &materials_at)?, &materials_at)?;
    Ok(Read { device, size, places, release, materials })
}

fn type_of<'a>(device: &'a Value, reference: &str) -> Result<&'a Value, Fault> {
    let Value::Text(t) = path(device, &["parts", reference, "type"])? else {
        return Err(format!("the type of {} is not a name", reference));
    };
    path(device, &["types", t.as_str()])
}

fn pins(device: &Value, reference: &str) -> Result<i64, Fault> {
    match get(type_of(device, reference)?, "pins", reference)? {
        Value::List(items) => Ok(items.len() as i64),
        Value::Object(fields) => Ok(fields.len() as i64),
        _ => Err(format!("the pins of {} are not a list", reference)),
    }
}

/// The box's own sums: its sizes, its earth, and what stands between a finger and the mains.
pub fn box_of(device: &Value, materials: &Value, facts: &Value) -> Result<Vec<(String, Value)>, Fault> {
    let case = get(device, "case", "the device")?;
    let shell = get(device, "box", "the device")?;
    let inside = path(materials, &["measured", "inside_mm"])?;
    let wall = amount(get(shell, "wall", "the box")?)?;
    let rim = amount(get(case, "flange", "the case")?)?;
    let outer = [
        number(nth(inside, 0)?)? + 2.0 * (wall + rim),
        number(nth(inside, 1)?)? + 2.0 * (wall + rim),
        number(nth(inside, 2)?)? + 2.0 * wall,
    ];
    let c = |k: &str| -> Result<f64, Fault> { figure(get(case, k, "the case")?) };
    let screws = py::trunc(c("screws")?);
    let around = 2.0 * (outer[0] - rim + outer[1] - rim);
    // A wire inside comes off and touches the box, before the fuse. The breaker in the house has to open at once.
    let cord = c("cord")? * c("cord_wire")? / 1000.0;
    let loop_ = 2.0 * c("house_wire")? / 1000.0 + 2.0 * cord + c("bond")? / 1000.0;
    let amps = figure(path(device, &["rating", "voltage"])?)? / loop_;
    let trips = c("breaker")? * c("breaker_trips")? / 100.0;
    let place = get(get(facts, "metal", "the papers' facts")?, "place", "metal")?;
    let stuff = get(get(facts, "metal", "the papers' facts")?, "stuff", "metal")?;
    // sum() of Python, from the whole number 0.
    let mut metal = 0.0;
    let Value::List(rows) = get(materials, "rows", "materials.json")? else {
        return Err(String::from("materials.json's rows are not a list"));
    };
    for row in rows {
        if py::same(get(row, "place", "a row")?, place) && py::same(get(row, "stuff", "a row")?, stuff) {
            metal += number(get(row, "grams", "a row")?)?;
        }
    }
    if screws == 0 {
        return Err(String::from("division by zero: the box has no screws"));
    }
    let mass = number(get(materials, "mass", "materials.json")?)?;
    let recycled = metal * c("recycled")? / 100.0;
    Ok(vec![
        (
            String::from("outside_mm"),
            Value::List(vec![Value::Float(py::round_to(outer[0], 1)), Value::Float(py::round_to(outer[1], 1)), Value::Float(py::round_to(outer[2], 1))]),
        ),
        (String::from("screws"), py::int(screws)),
        (String::from("between_screws_mm"), round_int(around / screws as f64)),
        (String::from("earth_fault_A"), round_int(amps)),
        (String::from("breaker_opens_at_A"), round_int(trips)),
        (String::from("box_at_V_in_that_fault"), round_int(amps * (c("bond")? / 1000.0 + cord + c("house_wire")? / 1000.0))),
        (String::from("recycled_g"), round_int(recycled)),
        (String::from("recycled_share"), Value::Float(py::round_to(recycled / mass, 3))),
    ])
}

/// Where the screws stand: one at each corner of the rim, and the rest along the long sides.
pub fn holes(w: f64, h: f64, rim: f64, screws: i64) -> Vec<(f64, f64)> {
    let side = py::floor_div(screws - 4, 2);
    let mut across = Vec::new();
    let mut k = 0;
    while k < side + 2 {
        across.push(rim / 2.0 + (w - rim) * (k as f64) / ((side + 1) as f64));
        k += 1;
    }
    let mut out = Vec::new();
    for y in [rim / 2.0, h - rim / 2.0] {
        for x in &across {
            out.push((*x, y));
        }
    }
    out
}

fn found_float(found: &Value, k: usize) -> Result<f64, Fault> {
    number(nth(get(found, "outside_mm", "box.json")?, k)?)
}

fn sorted2(a: f64, b: f64) -> (f64, f64) {
    if b < a { (b, a) } else { (a, b) }
}

/// The box from above with the lid off, and cut through its length.
pub fn drawing(device: &Value, size: &Value, places: &[(String, Value)], found: &Value, facts: &Value) -> Result<String, Fault> {
    let case = get(device, "case", "the device")?;
    let shell = get(device, "box", "the device")?;
    let (w, h, deep) = (found_float(found, 0)?, found_float(found, 1)?, found_float(found, 2)?);
    let wall = amount(get(shell, "wall", "the box")?)?;
    let rim = amount(get(case, "flange", "the case")?)?;
    let side = amount(get(shell, "side", "the box")?)?;
    let off = rim + wall + side;
    let ink = text(facts, &["colours", "ink"])?;
    let line = text(facts, &["colours", "line"])?;
    let paper = text(facts, &["colours", "paper"])?;
    let font = text(facts, &["font"])?;
    let words = |k: &str| text(facts, &["drawing", k]);
    let width = pyjson::str_of(get(size, "width", "the board")?);
    let height = pyjson::str_of(get(size, "height", "the board")?);
    let mut s: Vec<String> = vec![
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-30 -24 {} {}\" font-family=\"{}\" font-size=\"6\" fill=\"{}\">", f0(w + 60.0), f0(h + deep + 100.0), font, ink),
        format!("<rect x=\"-30\" y=\"-24\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", f0(w + 60.0), f0(h + deep + 100.0), paper),
        format!("<g fill=\"none\" stroke=\"{}\" stroke-width=\".7\">", line),
        format!("<rect width=\"{}\" height=\"{}\" rx=\"4\"/>", r(w), r(h)),
        format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>", r(rim), r(rim), r(w - 2.0 * rim), r(h - 2.0 * rim)),
        format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            r(rim + wall),
            r(rim + wall),
            r(w - 2.0 * rim - 2.0 * wall),
            r(h - 2.0 * rim - 2.0 * wall)
        ),
        format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" stroke-dasharray=\"3 2\"/>", r(off), r(off), width, height),
    ];
    let screws = match get(found, "screws", "box.json")? {
        Value::Int(t) => py::int_of(t)? as i64,
        _ => return Err(String::from("box.json's screws is not a whole number")),
    };
    for (x, y) in holes(w, h, rim, screws) {
        s.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"2\"/>", f1(x), f1(y)));
    }
    s.push(String::from("</g>"));
    // {**case['wears'], **{ref: '' for ref in beside}}: a part beside that also wears keeps its place and loses its why.
    let mut drawn: Vec<(String, bool)> = Vec::new();
    let Value::Object(wears) = get(case, "wears", "the case")? else {
        return Err(String::from("the case's wears is not an object"));
    };
    for (k, why) in wears {
        drawn.push((k.clone(), why.truthy()));
    }
    let Value::List(beside) = path(facts, &["beside", "parts"])? else {
        return Err(String::from("the papers' beside parts are not a list"));
    };
    for b in beside {
        let Value::Text(k) = b else {
            return Err(String::from("a part beside is not a name"));
        };
        match drawn.iter().position(|d| d.0 == *k) {
            Some(i) => drawn[i].1 = false,
            None => drawn.push((k.clone(), false)),
        }
    }
    for (reference, why) in &drawn {
        let Some(at) = places.iter().find(|p| p.0 == *reference).map(|p| &p.1) else {
            return Err(format!("{} is not placed on the board", reference));
        };
        let Value::Text(land) = get(type_of(device, reference)?, "land", reference)? else {
            return Err(format!("the land of {} is not a name", reference));
        };
        let Value::List(body_entries) = path(device, &["lands", land.as_str(), "body"])? else {
            return Err(format!("the body of {} is not a list", land));
        };
        let mut body = Vec::new();
        for v in body_entries {
            body.push(amount(v)?);
        }
        if body.len() < 4 {
            return Err(format!("the body of {} is short", land));
        }
        let turn = match at.get("turn") {
            Some(v) => match v {
                Value::Int(t) => py::int_of(t)? as i64,
                _ => py::trunc(number(v)?),
            },
            None => 0,
        };
        let turn = py::floor_mod(turn, 360);
        let a = (turn as f64).to_radians();
        let c = py::round_even(a.cos_almost_nearest()) as f64;
        let n = py::round_even(a.sin_almost_nearest()) as f64;
        let corners = [(body[0] * c - body[1] * n, body[0] * n + body[1] * c), (body[2] * c - body[3] * n, body[2] * n + body[3] * c)];
        let (x0, x1) = sorted2(corners[0].0, corners[1].0);
        let (y0, y1) = sorted2(corners[0].1, corners[1].1);
        let ax = number(get(at, "x", reference)?)?;
        let ay = number(get(at, "y", reference)?)?;
        let fill_colour = text(facts, &["colours", if *why { "wears" } else { "part" }])?;
        s.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\".4\"/>",
            f1(off + ax + x0),
            f1(off + ay + y0),
            f1(x1 - x0),
            f1(y1 - y0),
            fill_colour,
            line
        ));
        s.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
            f1(off + ax + (x0 + x1) / 2.0),
            f1(off + ay + (y0 + y1) / 2.0 + 2.0),
            reference
        ));
    }
    // The earth stud beside the cord, on the rim.
    s.push(format!("<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\".7\"/>", f1(w - rim / 2.0), f1(h * 0.4), paper, line));
    s.push(format!("<text x=\"{}\" y=\"{}\">{}</text>", r(w + 2.0), f1(h * 0.4 + 2.0), words("earth")?));
    s.push(format!("<text x=\"0\" y=\"-12\" font-size=\"8\">{}</text>", words("above")?));
    s.push(format!("<text x=\"{}\" y=\"-3\" text-anchor=\"middle\">{}</text>", f0(w / 2.0), f0(w)));
    s.push(format!("<text x=\"-4\" y=\"{}\" text-anchor=\"end\">{}</text>", f0(h / 2.0), f0(h)));
    let y = h + 34.0;
    let below = amount(get(shell, "below", "the box")?)?;
    let board = amount(get(shell, "board", "the box")?)?;
    s.push(format!("<text x=\"0\" y=\"{}\" font-size=\"8\">{}</text>", r(y - 10.0), words("cut")?));
    s.push(format!("<g fill=\"{}\" stroke=\"{}\" stroke-width=\".6\">", text(facts, &["colours", "cut"])?, line));
    s.push(format!("<path d=\"M0 {} V{} H{} V{} Z\"/>", r(y + wall), r(y), r(w), r(y + wall)));
    s.push(format!(
        "<path d=\"M{} {} V{} H{} V{} H{} V{} H{} V{} H{} V{} H0 V{} Z\"/>",
        r(rim),
        r(y + wall),
        r(y + deep),
        r(w - rim),
        r(y + wall),
        r(w),
        r(y + 2.0 * wall),
        r(w - rim - wall),
        r(y + deep - wall),
        r(rim + wall),
        r(y + 2.0 * wall),
        r(y + wall)
    ));
    s.push(String::from("</g>"));
    s.push(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", r(off), f1(y + deep - wall - below - board), width, r(board), line));
    s.push(format!("<text x=\"-4\" y=\"{}\" text-anchor=\"end\">{}</text>", f0(y + deep / 2.0), f0(deep)));
    s.push(format!("<text x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>", f0(w / 2.0), r(y + 18.0), words("lid")?));
    let given = pyjson::object(vec![("found", found.clone())]);
    s.push(format!("<text x=\"0\" y=\"{}\" fill=\"{}\">{}</text>", r(y + deep + 12.0), line, fill(words("screws")?, &given)?));
    s.push(format!("<text x=\"0\" y=\"{}\" fill=\"{}\">{}</text>", r(y + deep + 21.0), line, words("wears")?));
    s.push(String::from("</svg>"));
    Ok(format!("{}\n", py::join(&s, "\n")))
}

/// `html.escape(text)`: `&`, `<`, `>`, `"` and `'`.
pub fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn label(device: &Value, release: &Value, found: &Value, facts: &Value) -> Result<String, Fault> {
    let given = pyjson::object(vec![
        ("device", device.clone()),
        ("release", release.clone()),
        ("found", found.clone()),
        ("blank", get(facts, "blank", "the papers' facts")?.clone()),
    ]);
    let mut s = vec![
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 120 70\" font-family=\"{}\" font-size=\"4\" fill=\"{}\">",
            text(facts, &["font"])?,
            text(facts, &["colours", "ink"])?
        ),
        format!(
            "<rect x=\".5\" y=\".5\" width=\"119\" height=\"69\" rx=\"3\" fill=\"{}\" stroke=\"{}\"/>",
            text(facts, &["colours", "paper"])?,
            text(facts, &["colours", "line"])?
        ),
    ];
    let Value::List(lines) = get(facts, "label", "the papers' facts")? else {
        return Err(String::from("the label is not a list of lines"));
    };
    let mut k = 0;
    for l in lines {
        let Value::Text(l) = l else {
            return Err(String::from("a line of the label is not a text"));
        };
        let bold = if k == 0 { " font-size=\"6\" font-weight=\"700\"" } else { "" };
        s.push(format!("<text x=\"5\" y=\"{}\"{}>{}</text>", 9 + 7 * k, bold, escape(&fill(l, &given)?)));
        k += 1;
    }
    s.push(String::from("</svg>"));
    Ok(format!("{}\n", py::join(&s, "\n")))
}

/// A source as the device file gives it, with its short name spelt out.
pub fn sourced(device: &Value, entry: &Value, facts: &Value) -> Result<String, Fault> {
    let Value::Text(said) = nth(entry, 2)? else {
        return Err(String::from("a limit's source is not a text"));
    };
    let (key, where_) = match said.find(',') {
        Some(i) => (String::from(&said[..i]), String::from(&said[i + 1..])),
        None => (said.clone(), String::new()),
    };
    let name = match get(device, "sources", "the device")?.get(&key) {
        Some(Value::Text(t)) => t.clone(),
        Some(_) => return Err(format!("the source {} is not a text", key)),
        None => String::new(),
    };
    let unsourced = get(facts, "unsourced", "the papers' facts")?;
    let listed = match unsourced {
        Value::List(items) => items.iter().any(|i| py::same(i, &py::text(&key))),
        _ => false,
    };
    if name.is_empty() || listed {
        return Ok(said.clone());
    }
    let parts = py::split_on(&name, ",");
    let mut out = parts[0].clone();
    if parts.len() > 1 {
        out.push_str(", ");
        out.push_str(&py::strip(&parts[1]));
    }
    if !where_.is_empty() {
        out.push(',');
        out.push_str(&where_);
    }
    Ok(out)
}

fn joined_lines(facts: &Value, key: &str) -> Result<String, Fault> {
    let Value::List(lines) = get(facts, key, "the papers' facts")? else {
        return Err(format!("the papers' {} is not a list of lines", key));
    };
    let mut out = Vec::new();
    for l in lines {
        let Value::Text(t) = l else {
            return Err(format!("a line of the papers' {} is not a text", key));
        };
        out.push(t.clone());
    }
    Ok(py::join(&out, "\n"))
}

pub fn declaration(device: &Value, release: &Value, materials: &Value, found: &Value, facts: &Value) -> Result<String, Fault> {
    let rules = get(device, "rules", "the device")?;
    let table = get(facts, "limits", "the papers' facts")?;
    let row_text = text(table, &["row"])?;
    let mut rows = Vec::new();
    let Value::List(table_rows) = get(table, "rows", "the limits")? else {
        return Err(String::from("the limits' rows are not a list"));
    };
    for row in table_rows {
        let Value::Text(key) = get(row, "key", "a row of the limits")? else {
            return Err(String::from("a limit's key is not a name"));
        };
        let rule = get(rules, key, "the rules")?;
        let given = pyjson::object(vec![
            ("what", get(row, "what", "a row")?.clone()),
            ("before", get(row, "before", "a row")?.clone()),
            ("amount", nth(rule, 0)?.clone()),
            ("after", get(row, "after", "a row")?.clone()),
            ("source", py::text(&sourced(device, rule, facts)?)),
            ("mark", nth(rule, 1)?.clone()),
        ]);
        rows.push(fill(row_text, &given)?);
    }
    let given = pyjson::object(vec![
        ("device", device.clone()),
        ("release", release.clone()),
        ("materials", materials.clone()),
        ("found", found.clone()),
        ("blank", get(facts, "blank", "the papers' facts")?.clone()),
        ("rows", py::text(&py::join(&rows, "\n"))),
    ]);
    fill(&joined_lines(facts, "declaration")?, &given)
}

pub fn guide(device: &Value, found: &Value, facts: &Value) -> Result<String, Fault> {
    let table = get(facts, "wears", "the papers' facts")?;
    let before = match get(table, "steps_before", "the wears")? {
        Value::Int(t) => py::int_of(t)? as i64,
        _ => return Err(String::from("steps_before is not a whole number")),
    };
    let mut rows = Vec::new();
    let Value::Object(wears) = path(device, &["case", "wears"])? else {
        return Err(String::from("the case's wears is not an object"));
    };
    for (reference, why) in wears {
        let kind = type_of(device, reference)?;
        let n = pins(device, reference)?;
        let given = pyjson::object(vec![
            ("ref", py::text(reference)),
            ("maker", get(kind, "maker", reference)?.clone()),
            ("part", get(kind, "part", reference)?.clone()),
            ("value", path(device, &["parts", reference.as_str(), "value"])?.clone()),
            ("why", why.clone()),
            ("joints", py::int(n)),
            ("steps", py::int(before + n)),
        ]);
        rows.push(fill(text(table, &["row"])?, &given)?);
    }
    let given = pyjson::object(vec![
        ("device", device.clone()),
        ("found", found.clone()),
        ("blank", get(facts, "blank", "the papers' facts")?.clone()),
        ("rows", py::text(&py::join(&rows, "\n"))),
    ]);
    fill(&joined_lines(facts, "guide")?, &given)
}

/// The papers, in the order in which the Python writes them, and the box's figures.
pub struct Papers {
    pub folder: String,
    pub files: Vec<(String, String)>,
    pub found: Value,
}

/// The facts of the papers of a device: the file that its class's file names under `files.papers`. The class is the one
/// that the device file names, or the pinned one, so two devices of a class have the same papers.
pub fn facts_of<W: World>(world: &mut W, root: &str, device_at: &str) -> Result<Value, Fault> {
    let device = parsed(world, device_at)?;
    let name = match spec_core::declared_class(&device) {
        Some(name) => name,
        None => classes::name_of(None, &parsed(world, &join(root, classes::PIN))?)?,
    };
    let class = classes::Class::from_bytes(&name, &world.read(&join(root, &classes::path(&name)))?)?;
    let at = classes::place(root, &class.need("files.papers")?);
    loads(&utf8(world.read(&at)?, &at)?, &at)
}

fn parsed<W: World>(world: &mut W, at: &str) -> Result<json::Json, Fault> {
    match spec_core::read_json(&world.read(at)?, at) {
        Ok(found) => Ok(found),
        Err(spec_core::Refused(why)) => Err(why),
    }
}

/// The papers of the device at `device_at` and the run in `results`. A refusal is papers/build.py's SystemExit.
pub fn make<W: World>(world: &mut W, root: &str, device_at: &str, results: &str) -> Result<Papers, Fault> {
    let facts = facts_of(world, root, device_at)?;
    let read = read(world, &facts, device_at, results)?;
    let mut found_fields = box_of(&read.device, &read.materials, &facts)?;
    let found = Value::Object(found_fields.clone());
    let names = get(&facts, "files", "the papers' facts")?;
    let name = |k: &str| -> Result<String, Fault> { Ok(String::from(text(names, &[k])?)) };
    let declaration_text = declaration(&read.device, &read.release, &read.materials, &found, &facts)?;
    let guide_text = guide(&read.device, &found, &facts)?;
    let mut files = vec![
        (name("drawing")?, drawing(&read.device, &read.size, &read.places, &found, &facts)?),
        (name("label")?, label(&read.device, &read.release, &found, &facts)?),
        (name("declaration")?, declaration_text.clone()),
        (name("guide")?, guide_text.clone()),
    ];
    let blank = text(&facts, &["blank"])?;
    let blanks = py::count(&declaration_text, blank) + py::count(&guide_text, blank);
    found_fields.push((String::from("blanks_for_a_maker"), py::int(blanks as i64)));
    let found = Value::Object(found_fields);
    files.push((name("box")?, format!("{}\n", pyjson::dumps_indent(&found, 1))));
    let whole = |k: &str| -> Result<f64, Fault> { number(get(&found, k, "box.json")?) };
    if whole("earth_fault_A")? < whole("breaker_opens_at_A")? {
        return Err(fill(text(&facts, &["refused", "earth"])?, &pyjson::object(vec![("found", found.clone())]))?);
    }
    if whole("between_screws_mm")? > number(get(&facts, "screws_apart_most_mm", "the papers' facts")?)? {
        return Err(fill(text(&facts, &["refused", "screws"])?, &pyjson::object(vec![("found", found.clone())]))?);
    }
    Ok(Papers { folder: join(results, &name("folder")?), files, found })
}

/// The names of the papers that are not what `make` would write, in its order.
pub fn stale<W: World>(world: &mut W, papers: &Papers) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    for (name, wanted) in &papers.files {
        let at = join(&papers.folder, name);
        let same = if world.exists(&at) { pyjson::text::universal(&utf8(world.read(&at)?, &at)?) == *wanted } else { false };
        if !same {
            out.push(name.clone());
        }
    }
    Ok(out)
}
