//! Families of parts. Each takes a part's figures from its catalogue file, `body.form.dims`, and makes the part as its
//! maker draws it, standing on the board at y = 0 in the land's own frame: x along the land's x, z along its y, y up.
//! Beside the solids it gives the contacts: where the part's metal comes down on the board, by pin.

use crate::geom::{add, p, scale, P};
use crate::letters::{lay, wrap, Letters};
use crate::solid::{bar, block, brick, eased, hoop, leaning, less, level, loft, more, pierced, prism, strap, turned, wire, wound, Frame, Lean, Work};
use device::amount::read;
use device::Device;
use json::Json;
use units::Quantity;

/// Where a pin's metal meets the board: a foot of `w` by `d` round (x, z), or a round lead of `round` through a hole.
#[derive(Clone)]
pub struct Contact {
    pub pin: String,
    pub x: f64,
    pub z: f64,
    pub w: f64,
    pub d: f64,
    pub round: f64,
    /// How far up the metal goes that solder can climb.
    pub rise: f64,
}

/// A flat face that a marking goes on: its middle, the ways its text runs, and its size.
#[derive(Clone, Copy)]
pub struct Face {
    pub at: P,
    pub right: P,
    pub up: P,
    pub wide: f64,
    pub tall: f64,
    /// For a round face, its radius and its axis's place; the text then wraps round the axis `up`.
    pub round: f64,
}

pub struct Made {
    pub work: Work,
    pub contacts: Vec<Contact>,
    pub faces: Vec<Face>,
    /// The body without its leads, as the least box round it.
    pub lo: P,
    pub hi: P,
    /// The least pitch that the maker lets this part's leads be bent to, and the pitch that the land asks.
    pub bent: Option<(f64, f64)>,
    /// How far a bent lead's straight part has before the body, against what it needs; for the finding's words.
    pub family: String,
}

/// A part's figures, read by name.
pub struct Figures<'a> {
    file: &'a Device,
    /// The value of this one part, for a type whose sizes differ from value to value.
    value: &'a str,
    /// The share of each edge's rounding that is drawn: 1, or close to 0 for a trial with sharp edges.
    edge: f64,
}

/// The entry of `body.form.sizes` that is for this value, if there is one.
fn sized<'a>(file: &'a Device, value: &str) -> Option<&'a Json> {
    if let Ok(Json::List(all)) = file.at("body.form.sizes") {
        for one in all {
            if text(one, "for") == Some(value) {
                return Some(one);
            }
        }
    }
    None
}

impl<'a> Figures<'a> {
    pub fn of(file: &'a Device, value: &'a str, edge: f64) -> Figures<'a> {
        Figures { file, value, edge }
    }

    /// The radius that an edge is drawn with.
    fn e(&self, radius: f64) -> f64 {
        radius * self.edge
    }

    pub fn need(&self, name: &str) -> Result<f64, String> {
        if let Some(one) = sized(self.file, self.value) {
            if let Some(dims) = one.get("dims") {
                if let Some(own) = dims.get(name) {
                    return value(own);
                }
            }
        }
        length(self.file, &format!("body.form.dims.{}", name))
    }

    pub fn or(&self, name: &str, other: f64) -> f64 {
        match self.need(name) {
            Ok(v) => v,
            Err(_) => other,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.need(name).is_ok()
    }

    fn finish(&self, name: &str, other: &str) -> String {
        match self.file.text(&format!("body.form.finish.{}", name)) {
            Ok(text) => String::from(text),
            Err(_) => String::from(other),
        }
    }

    fn word(&self, name: &str, other: &str) -> String {
        match self.file.text(&format!("body.form.{}", name)) {
            Ok(text) => String::from(text),
            Err(_) => String::from(other),
        }
    }
}

/// A figure's length in millimetres.
pub fn length(file: &Device, path: &str) -> Result<f64, String> {
    value(file.at(path)?)
}

fn value(one: &Json) -> Result<f64, String> {
    let text = match one {
        Json::Text(text) => text,
        Json::List(items) if items.len() == 3 => match &items[0] {
            Json::Text(text) => text,
            _ => return Err(String::from("a figure without an amount")),
        },
        _ => return Err(String::from("not a length")),
    };
    Ok(read(text, Quantity::Length)? as f64 / 1.0e6)
}

fn point(one: Option<&Json>, what: &str) -> Result<P, String> {
    match one {
        Some(Json::List(items)) if items.len() == 3 => {
            let (x, y, z) = (value(&items[0])?, value(&items[1])?, value(&items[2])?);
            // The file has z up and y down the page, as the land does; here y is up.
            Ok(p(x, z, y))
        }
        _ => Err(format!("{} needs a place of three lengths", what)),
    }
}

fn text<'a>(one: &'a Json, name: &str) -> Option<&'a str> {
    match one.get(name) {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// How finely round things are drawn: 1 for the picture, less for a phone.
#[derive(Clone, Copy)]
pub struct Fine {
    /// Pieces to a quarter turn of a body as large as `at` millimetres.
    pub per: usize,
    pub wire: usize,
    /// How far down a lead goes from the board's top face: through the board, and as far past it as it is cut.
    pub through: f64,
    /// The share of each edge's rounding that is drawn: 1 for a picture.
    pub edge: f64,
}

/// Makes a part, or gives None if its file holds no form. `pitch` is how far apart the land's first two pads are, which
/// is where a part's soft leads are bent to.
pub fn make(file: &Device, value: &str, pitch: f64, fine: Fine) -> Result<Option<Made>, String> {
    if !file.has("body.form.family") {
        return Ok(None);
    }
    let family = String::from(file.text("body.form.family")?);
    let f = Figures::of(file, value, fine.edge);
    let mut made = match family.as_str() {
        "chip" => chip(&f)?,
        "gull" => gull(&f)?,
        "tab" => tab(&f)?,
        "folded" => folded(&f)?,
        "axial" => axial(&f, pitch, fine)?,
        "disc" => disc(&f, fine)?,
        "box" => film(&f, fine)?,
        "can" => can(&f, fine)?,
        "solids" => solids(&f, fine)?,
        other => return Err(format!("there is no family of parts called {}", other)),
    };
    made.family = family;
    Ok(Some(made))
}

fn empty() -> Made {
    Made { work: Work::new(), contacts: Vec::new(), faces: Vec::new(), lo: p(0.0, 0.0, 0.0), hi: p(0.0, 0.0, 0.0), bent: None, family: String::new() }
}

fn foot(pin: &str, x: f64, z: f64, w: f64, d: f64, rise: f64) -> Contact {
    Contact { pin: String::from(pin), x, z, w, d, round: 0.0, rise }
}

fn lead(pin: &str, x: f64, z: f64, round: f64) -> Contact {
    Contact { pin: String::from(pin), x, z, w: round, d: round, round, rise: round }
}

fn top_face(h: f64, a: f64, b: f64) -> Face {
    Face { at: p(0.0, h, 0.0), right: p(1.0, 0.0, 0.0), up: p(0.0, 0.0, -1.0), wide: a, tall: b, round: 0.0 }
}

/// Small parts with a metal cap at each end: resistors, ceramic capacitors, lamps, fuses, crystals and shunts.
fn chip(f: &Figures) -> Result<Made, String> {
    let mut m = empty();
    let (l, w, t) = (f.need("length")?, f.need("width")?, f.need("height")?);
    let end = f.need("terminal")?;
    let over = f.or("terminal_top", end);
    let (body, caps) = (f.finish("body", "ceramic"), f.finish("leads", "tin"));
    let (a, b) = (l / 2.0, w / 2.0);
    let look = f.word("look", "resistor");
    let skin = less(0.02, t * 0.04);
    if look.as_str() == "crystal" || look.as_str() == "led" {
        let base = f.or("base_height", t * 0.5);
        brick(m.work.on(&body), p(-a, skin, -b), p(a, base, b), f.e(0.05));
        let (la, lb) = (f.or("lid_length", l * 0.8) / 2.0, f.or("lid_width", w * 0.8) / 2.0);
        let lid = f.finish("lid", if look.as_str() == "led" { "lens" } else { "nickel" });
        brick(m.work.on(&lid), p(-la, base - 0.01, -lb), p(la, t, lb), f.e(if look.as_str() == "led" { 0.05 } else { 0.08 }));
        for s in [-1.0, 1.0] {
            // The metal wraps the ends of the base.
            let (x0, x1) = (s * (a - end), s * (a + skin));
            brick(m.work.on(&caps), p(less(x0, x1), 0.0, -b - skin), p(more(x0, x1), base * 0.75, b + skin), f.e(0.03));
        }
        m.faces.push(top_face(t, la * 2.0, lb * 2.0));
    } else if look.as_str() == "shunt" {
        // A strip of metal: its element under a coat between two thick ends.
        let strip = f.or("base_height", t * 0.55);
        brick(m.work.on(&body), p(-a + over, t - strip, -b), p(a - over, t, b), f.e(0.08));
        for s in [-1.0, 1.0] {
            let (x0, x1) = (s * (a - end), s * a);
            brick(m.work.on(&caps), p(less(x0, x1), 0.0, -b), p(more(x0, x1), t * 0.98, b), f.e(0.06));
            let (y0, y1) = (s * (a - over - 0.05), s * (a - end + 0.05));
            brick(m.work.on(&caps), p(less(y0, y1), t - strip * 0.9, -b * 0.99), p(more(y0, y1), t * 0.97, b * 0.99), f.e(0.04));
        }
        m.faces.push(top_face(t, l - 2.0 * over, w));
    } else {
        brick(m.work.on(&body), p(-a + skin, skin, -b + skin), p(a - skin, t - skin, b - skin), f.e(if look.as_str() == "mlcc" { t * 0.08 } else { 0.02 }));
        if look.as_str() == "resistor" || look.as_str() == "fuse" {
            // The glaze over the element, between the top metal.
            let glaze = f.finish("top", "glaze");
            brick(m.work.on(&glaze), p(-a + over * 0.9, t - 2.0 * skin, -b * 0.94), p(a - over * 0.9, t + 0.004, b * 0.94), f.e(0.02));
        }
        for s in [-1.0, 1.0] {
            let round = if look.as_str() == "mlcc" { t * 0.10 } else { 0.03 };
            let (x0, x1) = (s * (a - end), s * a);
            if (over - end).abs() < 0.03 {
                brick(m.work.on(&caps), p(less(x0, x1), 0.0, -b), p(more(x0, x1), t, b), f.e(round));
            } else {
                let y0 = s * (a - over);
                brick(m.work.on(&caps), p(less(x0, x1), 0.0, -b), p(more(x0, x1), t * 0.3, b), f.e(0.03));
                brick(m.work.on(&caps), p(less(y0, x1), t * 0.7, -b), p(more(y0, x1), t, b), f.e(0.03));
                let e0 = s * (a - 0.06);
                brick(m.work.on(&caps), p(less(e0, x1), 0.0, -b), p(more(e0, x1), t, b), f.e(0.03));
            }
        }
        m.faces.push(top_face(t + 0.004, l - 2.0 * over, w));
    }
    for (pin, s) in [("1", -1.0), ("2", 1.0)] {
        m.contacts.push(foot(pin, s * (a - end / 2.0), 0.0, end, f.or("terminal_wide", w), t));
    }
    m.lo = p(-a, 0.0, -b);
    m.hi = p(a, t, b);
    Ok(m)
}

/// One lead of a gull-wing part: its pin, the side it leaves by (0 left, 1 bottom, 2 right, 3 top), its place along that
/// side from the middle, going down or right, and its width.
struct Wing {
    pin: String,
    side: usize,
    at: f64,
    wide: f64,
}

fn row(out: &mut Vec<Wing>, from: usize, count: usize, side: usize, pitch: f64, wide: f64, without: &Vec<String>) {
    let mut k = 0;
    while k < count {
        let pin = format!("{}", from + k);
        let along = (k as f64 - (count as f64 - 1.0) / 2.0) * pitch;
        // Counted anticlockwise from above: down the left, right along the bottom, up the right, left along the top.
        let at = if side < 2 { along } else { -along };
        if !without.iter().any(|one| *one == pin) {
            out.push(Wing { pin, side, at, wide });
        }
        k += 1;
    }
}

/// Parts with bent flat leads: SOIC, MSOP, LQFP, SOT-23 and SOT-223.
fn gull(f: &Figures) -> Result<Made, String> {
    let mut m = empty();
    let (long, across, tall) = (f.need("body_long")?, f.need("body_wide")?, f.need("height")?);
    let (span, pitch, wide, thick, toe) = (f.need("span")?, f.need("pitch")?, f.need("lead_wide")?, f.need("lead_thick")?, f.need("foot")?);
    let off = f.or("standoff", 0.05);
    let pins = f.word("pins", "dual");
    let mut without = Vec::new();
    if let Ok(Json::List(list)) = f.file.at("body.form.without") {
        for one in list {
            if let Json::Text(pin) = one {
                without.push(pin.clone());
            }
        }
    }
    let count = match f.file.at("body.form.count") {
        Ok(Json::Text(text)) => match text.parse::<usize>() {
            Ok(n) => n,
            Err(_) => return Err(String::from("body.form.count is no count")),
        },
        _ => 0,
    };
    let mut wings = Vec::new();
    match pins.as_str() {
        "dual" => {
            row(&mut wings, 1, count / 2, 0, pitch, wide, &without);
            row(&mut wings, count / 2 + 1, count / 2, 2, pitch, wide, &without);
        }
        "quad" => {
            let mut side = 0;
            while side < 4 {
                row(&mut wings, side * count / 4 + 1, count / 4, side, pitch, wide, &without);
                side += 1;
            }
        }
        // Pins 1 to n down the left; one more on the right, as wide as the tab.
        "tabbed" => {
            row(&mut wings, 1, count, 0, pitch, wide, &without);
            wings.push(Wing { pin: f.word("tab_pin", "2"), side: 2, at: 0.0, wide: f.need("tab_wide")? });
        }
        // Two on the left and one on the right.
        "three" => {
            row(&mut wings, 1, 2, 0, pitch, wide, &without);
            wings.push(Wing { pin: String::from("3"), side: 2, at: 0.0, wide });
        }
        other => return Err(format!("no way to set out pins is called {}", other)),
    }
    let (epoxy, tin) = (f.finish("body", "epoxy"), f.finish("leads", "tin"));
    let (a, b) = (across / 2.0, long / 2.0);
    let body = tall - off;
    let part = f.or("lead_exit", off + body * 0.5);
    let e = f.e(less(0.08, body * 0.06));
    let slope = f.or("top_inset", (tall - part) * 0.12);
    let under = less(slope, (part - off) * 0.2);
    // Some makers bevel the long edge by the first row of pins, in place of a dimple.
    let mut top = Lean { u0: slope, u1: slope, w0: slope, w1: slope };
    let stand = Frame::up(p(0.0, 0.0, 0.0));
    let mut shell = leaning(off, tall, part, a, b, 0.12, under, &top, e);
    if f.has("bevel_wide") {
        let (wide, deep) = (f.need("bevel_wide")?, f.need("bevel_tall")?);
        // Up to the bevel's foot the side leans as the others do; from there the top moves over by the bevel.
        let share = (tall - deep - part) / (tall - part);
        let mut knee = level(tall - deep, a - slope * share, b - slope * share, 0.12);
        knee.cu = 0.0;
        top.u0 = slope + wide;
        let mut with = leaning(off, tall, part, a, b, 0.12, under, &top, e);
        let last = with.len();
        // The levels above the parting line, but for the knee, keep the bevel's shift.
        let mut out = Vec::new();
        let mut k = 0;
        while k < last {
            if k + 4 == last {
                out.push(knee);
                let edge = &mut with[k];
                edge.a = a - slope - wide * (1.0 - e / deep) / 2.0;
                edge.b = b - slope;
                edge.cu = wide * (1.0 - e / deep) / 2.0;
                edge.cw = 0.0;
            }
            out.push(with[k]);
            k += 1;
        }
        shell = out;
    }
    loft(m.work.on(&epoxy), &stand, &shell, 2, true);
    let lean = slope / more(tall - part, 0.001);
    for one in &wings {
        // Where this side's leads leave the body, and where their feet end.
        let (edge, tip) = if one.side % 2 == 0 { (a, span / 2.0) } else { (b, f.or("span_long", span) / 2.0) };
        let heel = tip - toe;
        let shoulder = edge + more((heel - edge) * 0.5, thick * 0.8);
        let line = eased(&vec![p(edge - 0.15, part, 0.0), p(shoulder, part, 0.0), p(heel + toe * 0.12, thick / 2.0, 0.0), p(tip, thick / 2.0, 0.0)], thick * 1.6, 4);
        let (mut path, mut widths) = (Vec::new(), Vec::new());
        for q in &line {
            path.push(match one.side {
                0 => p(-q.x, q.y, one.at),
                1 => p(one.at, q.y, q.x),
                2 => p(q.x, q.y, one.at),
                _ => p(one.at, q.y, -q.x),
            });
            widths.push(one.wide);
        }
        let way = if one.side % 2 == 0 { p(0.0, 0.0, 1.0) } else { p(1.0, 0.0, 0.0) };
        strap(m.work.on(&tin), &path, way, &widths, thick);
        let mid = tip - toe / 2.0;
        let (x, z, w, d) = match one.side {
            0 => (-mid, one.at, toe, one.wide),
            1 => (one.at, mid, one.wide, toe),
            2 => (mid, one.at, toe, one.wide),
            _ => (one.at, -mid, one.wide, toe),
        };
        m.contacts.push(foot(&one.pin, x, z, w, d, thick * 1.5));
    }
    if f.has("pad_long") {
        let (pl, pw) = (f.need("pad_long")?, f.need("pad_wide")?);
        brick(m.work.on(&tin), p(-pw / 2.0, 0.005, -pl / 2.0), p(pw / 2.0, off + 0.05, pl / 2.0), f.e(0.01));
        m.contacts.push(foot(&f.word("pad_pin", "9"), 0.0, 0.0, pw, pl, 0.0));
    }
    // The dimple that marks pin 1, at the top left.
    let head = lean * (tall - part);
    if f.has("pin1_round") {
        let r = f.need("pin1_round")? / 2.0;
        let (x, z) = (-a + f.or("pin1_from_side", f.or("pin1_from_edge", head + r * 2.6)), -b + f.or("pin1_from_end", f.or("pin1_from_edge", head + r * 2.6)));
        let deep = m.work.on("epoxy, moulded smooth");
        turned(deep, &Frame::up(p(x, 0.0, z)), &vec![(0.0001, tall + 0.003), (r, tall + 0.003)], 4, false);
    }
    // Read with pin 1 at the lower left, as makers print it: down the land from its top left corner.
    let face = Face { at: p(0.0, tall, 0.0), right: p(0.0, 0.0, 1.0), up: p(1.0, 0.0, 0.0), wide: (b - head) * 2.0, tall: (a - head) * 2.0, round: 0.0 };
    m.faces.push(face);
    m.lo = p(-a, off, -b);
    m.hi = p(a, tall, b);
    Ok(m)
}

/// Quarter turns, anticlockwise seen from above, of a point in the land's frame.
fn quarter(x: f64, z: f64, turns: i64) -> (f64, f64) {
    match ((turns % 4) + 4) % 4 {
        0 => (x, z),
        1 => (z, -x),
        2 => (-x, -z),
        _ => (-z, x),
    }
}

/// DPAK and D2PAK: a moulded body on a metal tab that is the middle pin, with the outer leads bent down to the board.
/// Drawn with the tab at the top of the page and the leads at the bottom, pin 1 at the left, then turned.
fn tab(f: &Figures) -> Result<Made, String> {
    let mut m = empty();
    let (long, across, tall, overall) = (f.need("body_long")?, f.need("body_wide")?, f.need("height")?, f.need("overall")?);
    let (pitch, wide, thick, toe) = (f.need("pitch")?, f.need("lead_wide")?, f.need("lead_thick")?, f.need("foot")?);
    let (plate, out) = (f.need("tab_thick")?, f.need("tab_out")?);
    let tab_wide = f.or("tab_wide", across * 0.95);
    let shoulder_wide = f.or("lead_wide_top", wide);
    let turns = match f.word("turns", "0").parse::<i64>() {
        Ok(n) => n,
        Err(_) => 0,
    };
    let (epoxy, tin) = (f.finish("body", "epoxy"), f.finish("leads", "tin"));
    // The tab's far edge at the top; everything else from it.
    let top = -overall / 2.0;
    let (z0, z1) = (top + out, top + out + long);
    let mid = (z0 + z1) / 2.0;
    let spin = |q: P| -> P {
        let (x, z) = quarter(q.x, q.z, turns);
        p(x, q.y, z)
    };
    let (ux, uz) = quarter(1.0, 0.0, turns);
    let (vx, vz) = quarter(0.0, 1.0, turns);
    let stand = Frame { o: spin(p(0.0, 0.0, mid)), u: p(ux, 0.0, uz), h: p(0.0, 1.0, 0.0), w: p(vx, 0.0, vz) };
    // The body: its foot a little above the board, moulded round the plate.
    let foot_up = 0.02;
    let part = f.or("parting_line", plate + (tall - plate) * 0.12);
    let side = f.or("top_inset_side", (tall - part) * 0.12);
    let lean = Lean { u0: side, u1: side, w0: f.or("top_inset_tab", side), w1: f.or("top_inset_leads", side) };
    loft(m.work.on(&epoxy), &stand, &leaning(foot_up, tall, part, across / 2.0, long / 2.0, 0.25, 0.08, &lean, f.e(0.12)), 3, true);
    // The round marks that the mould's pins leave.
    if f.has("dimple_round") {
        let r = f.need("dimple_round")? / 2.0;
        let o = spin(p(0.0, tall + 0.003, z1 - f.or("dimple_from_leads", long * 0.2)));
        turned(m.work.on("epoxy, moulded smooth"), &Frame::up(o), &vec![(0.0001, 0.0), (r, 0.0)], 5, false);
    }
    // The tab: past the body at the top, and bare under it.
    let pad_long = f.or("pad_long", long * 0.8);
    let pad_wide = f.or("pad_wide", across * 0.75);
    {
        let o = spin(p(0.0, 0.0, top + (out + 0.4) / 2.0));
        let g = Frame { o, u: stand.u, h: stand.h, w: stand.w };
        loft(m.work.on(&tin), &g, &block(0.0, plate, tab_wide / 2.0, (out + 0.4) / 2.0, 0.25, f.e(0.05), f.e(0.08)), 3, true);
        let o = spin(p(0.0, 0.0, top + (out + pad_long) / 2.0));
        let g = Frame { o, u: stand.u, h: stand.h, w: stand.w };
        loft(m.work.on(&tin), &g, &block(0.0, 0.1, pad_wide / 2.0, (out + pad_long) / 2.0 - 0.02, 0.1, 0.01, 0.01), 1, true);
    }
    let tip = top + overall;
    let exit = f.or("lead_exit", plate + (tall - plate) * 0.10 + thick / 2.0);
    let names = [("1", -1.0), ("3", 1.0)];
    // Two leads with no stub between them give the whole pitch between the two.
    let between = if f.word("stubbed", "yes").as_str() == "no" { pitch / 2.0 } else { pitch };
    for (pin, s) in names {
        let named = f.word(&format!("pin_{}", pin), pin);
        let x = s * between;
        let heel = tip - toe;
        let bend = z1 + more((heel - z1) * 0.55, thick);
        let line = eased(&vec![p(x, exit, z1 - 0.2), p(x, exit, bend), p(x, thick / 2.0, less(heel + toe * 0.15, tip - 0.3)), p(x, thick / 2.0, tip)], thick * 1.8, 5);
        let (mut path, mut widths) = (Vec::new(), Vec::new());
        for q in &line {
            path.push(spin(*q));
            let (from, to) = (z1 + f.or("bulge_from", -1.0), z1 + f.or("bulge_to", f.or("lead_wide_top_long", bend - z1 - thick * 0.5)));
            widths.push(if q.z >= from && q.z <= to { shoulder_wide } else { wide });
        }
        strap(m.work.on(&tin), &path, stand.u, &widths, thick);
        let (cx, cz) = quarter(x, tip - toe / 2.0, turns);
        let (w, d) = if turns % 2 == 0 { (wide, toe) } else { (toe, wide) };
        m.contacts.push(foot(&named, cx, cz, w, d, thick * 1.5));
    }
    // The middle lead is cut off short, and floats.
    let stub = f.or("stub_out", (tip - toe - z1) * 0.6);
    if f.word("stubbed", "yes").as_str() == "yes" {
        let w = f.or("stub_wide", shoulder_wide);
        strap(m.work.on(&tin), &vec![spin(p(0.0, exit, z1 - 0.2)), spin(p(0.0, exit, z1 + stub))], stand.u, &vec![w, w], thick);
    }
    let reach = out + pad_long;
    let (cx, cz) = quarter(0.0, top + reach / 2.0, turns);
    let (w, d) = if turns % 2 == 0 { (pad_wide, reach) } else { (reach, pad_wide) };
    m.contacts.push(foot(&f.word("tab_pin", "2"), cx, cz, w, d, plate));
    m.faces.push(Face { at: spin(p(0.0, tall, mid)), right: stand.u, up: scale(stand.w, -1.0), wide: across * 0.8, tall: long * 0.8, round: 0.0 });
    let (c0, c1) = (spin(p(-across / 2.0, 0.0, z0)), spin(p(across / 2.0, tall, z1)));
    m.lo = p(less(c0.x, c1.x), 0.0, less(c0.z, c1.z));
    m.hi = p(more(c0.x, c1.x), tall, more(c0.z, c1.z));
    Ok(m)
}

/// SMA and SMB diodes: a moulded body with a flat lead folded under each end. Pin 1 is at the left.
fn folded(f: &Figures) -> Result<Made, String> {
    let mut m = empty();
    let (long, across, tall, overall) = (f.need("body_long")?, f.need("body_wide")?, f.need("height")?, f.need("overall")?);
    let (wide, thick, toe) = (f.need("lead_wide")?, f.need("lead_thick")?, f.need("foot")?);
    let off = f.or("standoff", 0.1);
    let (epoxy, tin) = (f.finish("body", "epoxy"), f.finish("leads", "tin"));
    let (a, b) = (long / 2.0, across / 2.0);
    let part = f.or("lead_exit", off + (tall - off) * 0.5);
    let slope = f.or("top_inset", (tall - part) * 0.10);
    let lean = Lean { u0: slope, u1: slope, w0: slope, w1: slope };
    loft(m.work.on(&epoxy), &Frame::up(p(0.0, 0.0, 0.0)), &leaning(off + f.or("bump_tall", 0.0) * 0.6, tall, part, a, b, 0.15, slope * 0.8, &lean, f.e(0.08)), 3, true);
    if f.has("bump_long") {
        // The middle of the underside stands lower than the ends, between the folded leads.
        let half = f.need("bump_long")? / 2.0;
        brick(m.work.on(&epoxy), p(-half, off, -b * 0.8), p(half, off + f.or("bump_tall", 0.2), b * 0.8), f.e(0.05));
    }
    let tip = overall / 2.0;
    for (pin, s) in [("1", -1.0), ("2", 1.0)] {
        let line = eased(&vec![p(s * (a - 0.2), part, 0.0), p(s * (tip - thick / 2.0), part, 0.0), p(s * (tip - thick / 2.0), thick / 2.0, 0.0), p(s * (tip - toe), thick / 2.0, 0.0)], thick * 1.5, 5);
        let mut widths = Vec::new();
        for _ in &line {
            widths.push(wide);
        }
        strap(m.work.on(&tin), &line, p(0.0, 0.0, 1.0), &widths, thick);
        m.contacts.push(foot(pin, s * (tip - toe / 2.0), 0.0, toe, wide, part));
    }
    let head = slope;
    // The cathode's band, across the top by pin 1.
    if f.word("band", "yes").as_str() == "yes" {
        let wide = f.or("band_wide", long * 0.10);
        let from = -a + head + f.or("band_from_end", 0.2);
        let y = tall + 0.004;
        let g = m.work.on("ink, light");
        g.quad(p(from, y, -b + head + 0.08), p(from + wide, y, -b + head + 0.08), p(from + wide, y, b - head - 0.08), p(from, y, b - head - 0.08), p(0.0, 1.0, 0.0));
    }
    let shift = long * 0.10;
    m.faces.push(Face { at: p(shift, tall, 0.0), right: p(1.0, 0.0, 0.0), up: p(0.0, 0.0, -1.0), wide: (a - head) * 2.0 - 2.6 * shift, tall: (b - head) * 2.0, round: 0.0 });
    m.lo = p(-a, off, -b);
    m.hi = p(a, tall, b);
    Ok(m)
}

/// Parts that lie on the board with a wire out of each end, bent down into its hole.
fn axial(f: &Figures, pitch: f64, fine: Fine) -> Result<Made, String> {
    let mut m = empty();
    let (long, round, pin) = (f.need("body_long")?, f.need("body_round")?, f.need("lead_round")?);
    let (cap_long, cap_round) = (f.or("cap_long", 0.0), f.or("cap_round", round));
    let biggest = more(round, cap_round);
    let up = f.or("off_board", 0.0) + biggest / 2.0;
    let lie = Frame::along(p(0.0, up, 0.0), "x");
    let (body, ends) = (f.finish("body", "enamel"), f.finish("caps", "tin"));
    let r = round / 2.0;
    if cap_long > 0.0 && body.as_str() == "glass" || f.word("look", "").as_str() == "fuse" {
        bar(m.work.on(&body), &lie, -long / 2.0 + cap_long * 0.6, long / 2.0 - cap_long * 0.6, r, 0.05, fine.per);
        for s in [-1.0, 1.0] {
            let (h0, h1) = if s < 0.0 { (-long / 2.0, -long / 2.0 + cap_long) } else { (long / 2.0 - cap_long, long / 2.0) };
            let outer = f.or("cap_outer_long", cap_long);
            if outer < cap_long {
                bar(m.work.on(&ends), &lie, h0, h1, f.or("cap_inner_round", cap_round) / 2.0, f.e(0.15), fine.per);
            }
            let (o0, o1) = if s < 0.0 { (h0, h0 + outer) } else { (h1 - outer, h1) };
            bar(m.work.on(&ends), &lie, o0, o1, cap_round / 2.0, f.e(0.25), fine.per);
        }
    } else {
        // Lacquer over a rod with a cap pressed on each end: thicker at the ends, tapering onto the wire.
        let c = if cap_long > 0.0 { cap_long } else { long * 0.16 };
        let waist = f.or("middle_round", round * 0.93) / 2.0;
        let l = long / 2.0;
        let line = vec![
            (pin / 2.0, -l - 0.0), (r * 0.55, -l + 0.15), (r * 0.86, -l + 0.45), (r, -l + 1.0), (r, -l + c), (waist, -l + c + 0.9),
            (waist, l - c - 0.9), (r, l - c), (r, l - 1.0), (r * 0.86, l - 0.45), (r * 0.55, l - 0.15), (pin / 2.0, l),
        ];
        turned(m.work.on(&body), &lie, &line, fine.per, true);
        // Colour bands, if it carries any: from the end nearer to pin 1.
        if let Ok(Json::List(bands)) = f.file.at("body.form.bands") {
            let mut k = 0;
            let n = bands.len();
            while k < n {
                if let Json::Text(name) = &bands[k] {
                    let step = (long - 2.0 * c - 3.2) / more(n as f64 - 0.4, 1.0);
                    let wide = f.or("band_wide", step * 0.55);
                    let even = -l + c + 1.2 + step * k as f64 + if k + 1 == n { step * 0.4 } else { 0.0 };
                    let from = f.or(&format!("band_{}", k + 1), even + wide / 2.0) - wide / 2.0;
                    // On the fat end the band lies on the cap, not on the waist.
                    let on = if from + wide / 2.0 < -l + c + 0.4 || from + wide / 2.0 > l - c - 0.4 { r } else { waist };
                    turned(m.work.on(name), &lie, &vec![(on + 0.02, from), (on + 0.02, from + wide)], fine.per, false);
                }
                k += 1;
            }
        }
    }
    let tin = f.finish("leads", "tin");
    let bend = f.or("bend", pin * 1.5);
    for (name, s) in [("1", -1.0), ("2", 1.0)] {
        let x = s * pitch / 2.0;
        // A wire that has no room to bend beyond the body is still drawn, straight down through the body's end: the check
        // on the pitch says that it can't be made.
        let line = eased(&vec![p(s * (long / 2.0 - 0.2), up, 0.0), p(x, up, 0.0), p(x, -fine.through, 0.0)], bend, 6);
        wire(m.work.on(&tin), &line, pin / 2.0, fine.wire);
        m.contacts.push(lead(name, x, 0.0, pin));
    }
    if f.has("pitch_least") {
        m.bent = Some((f.need("pitch_least")?, pitch));
    }
    m.faces.push(Face { at: p(0.0, up, 0.0), right: p(1.0, 0.0, 0.0), up: p(0.0, 0.0, -1.0), wide: long - 2.0 * cap_long, tall: round, round: round / 2.0 });
    m.lo = p(-long / 2.0, up - biggest / 2.0, -biggest / 2.0);
    m.hi = p(long / 2.0, up + biggest / 2.0, biggest / 2.0);
    Ok(m)
}

/// Dipped discs that stand on their edge: varistors and ceramic safety capacitors.
fn disc(f: &Figures, fine: Fine) -> Result<Made, String> {
    let mut m = empty();
    let (round, thick, pitch, pin) = (f.need("round")?, f.need("thick")?, f.need("pitch")?, f.need("lead_round")?);
    let offset = f.or("lead_offset", 0.0);
    let above = f.need("above")?;
    let coat = f.finish("body", "epoxy, blue");
    let tin = f.finish("leads", "tin");
    let middle = above - round / 2.0;
    let face = Frame { o: p(0.0, middle, 0.0), u: p(1.0, 0.0, 0.0), h: p(0.0, 0.0, 1.0), w: p(0.0, 1.0, 0.0) };
    // A lens with a flat in the middle: the coat runs thin at the rim.
    let (r, t) = (round / 2.0, thick / 2.0);
    let line = vec![
        (r * 0.70, -t), (r * 0.84, -t * 0.96), (r * 0.93, -t * 0.80), (r * 0.985, -t * 0.45), (r, 0.0),
        (r * 0.985, t * 0.45), (r * 0.93, t * 0.80), (r * 0.84, t * 0.96), (r * 0.70, t),
    ];
    turned(m.work.on(&coat), &face, &line, fine.per, true);
    let legs = f.or("coat", 1.5);
    for (name, s) in [("1", -1.0), ("2", 1.0)] {
        let (x, z) = (s * pitch / 2.0, s * offset / 2.0);
        // The wire meets the disc's face inside the coat.
        let inside = less(pitch / 2.0, r * 0.8);
        let drop = (r * r - inside * inside).sqrt();
        let in_y = middle - drop + r * 0.12;
        // A lead that leaves the disc to one side of its hole is dressed over to it.
        let line = if offset > 0.0 { eased(&vec![p(x, in_y, z), p(x, more(in_y - legs - 0.6, 0.9), z), p(x, 0.3, 0.0), p(x, -fine.through, 0.0)], pin, 4) } else { vec![p(x, in_y, z), p(x, -fine.through, z)] };
        wire(m.work.on(&tin), &line, pin / 2.0, fine.wire);
        // The coat runs down onto the wire.
        let foot_y = more(in_y - legs - r * 0.12, 0.2);
        let drip = vec![(pin / 2.0 + 0.02, foot_y), (pin * 0.85, foot_y + (in_y - foot_y) * 0.35), (pin * 1.35, in_y - 0.1), (pin * 1.9, in_y + r * 0.12)];
        turned(m.work.on(&coat), &Frame::up(p(x, 0.0, z)), &drip, 3, true);
        m.contacts.push(lead(name, x, 0.0, pin));
    }
    m.faces.push(Face { at: p(0.0, middle, t), right: p(1.0, 0.0, 0.0), up: p(0.0, 1.0, 0.0), wide: round * 0.72, tall: round * 0.62, round: 0.0 });
    m.faces.push(Face { at: p(0.0, middle, -t), right: p(-1.0, 0.0, 0.0), up: p(0.0, 1.0, 0.0), wide: round * 0.72, tall: round * 0.62, round: 0.0 });
    m.lo = p(-r, above - round, -t);
    m.hi = p(r, above, t);
    Ok(m)
}

/// Film capacitors in a plastic box, filled from below.
fn film(f: &Figures, fine: Fine) -> Result<Made, String> {
    let mut m = empty();
    let (l, w, t, pitch, pin) = (f.need("length")?, f.need("width")?, f.need("height")?, f.need("pitch")?, f.need("lead_round")?);
    let case = f.finish("body", "case, grey");
    let tin = f.finish("leads", "tin");
    let feet = f.or("rib_height", f.or("standoff", 0.4));
    let e = f.or("corner_round", 0.4) * 0.6;
    let (a, b) = (l / 2.0, w / 2.0);
    loft(m.work.on(&case), &Frame::up(p(0.0, 0.0, 0.0)), &block(feet, t, a, b, e, f.e(0.05), f.e(e)), 4, true);
    // Four feet hold it off the board, so that flux can be washed out.
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let (x, z) = (sx * (a - 0.9), sz * (b - 0.6));
        brick(m.work.on(&case), p(x - 0.8, 0.0, z - 0.5), p(x + 0.8, feet + 0.1, z + 0.5), f.e(0.05));
    }
    for (name, s) in [("1", -1.0), ("2", 1.0)] {
        let x = s * pitch / 2.0;
        wire(m.work.on(&tin), &vec![p(x, feet + 0.1, 0.0), p(x, -fine.through, 0.0)], pin / 2.0, fine.wire);
        m.contacts.push(lead(name, x, 0.0, pin));
    }
    m.faces.push(top_face(t, l - 2.0 * e, w - 2.0 * e));
    m.faces.push(Face { at: p(0.0, (t + feet) / 2.0, b), right: p(1.0, 0.0, 0.0), up: p(0.0, 1.0, 0.0), wide: l - 2.0 * e, tall: t - feet - 2.0 * e, round: 0.0 });
    m.faces.push(Face { at: p(0.0, (t + feet) / 2.0, -b), right: p(-1.0, 0.0, 0.0), up: p(0.0, 1.0, 0.0), wide: l - 2.0 * e, tall: t - feet - 2.0 * e, round: 0.0 });
    m.lo = p(-a, 0.0, -b);
    m.hi = p(a, t, b);
    Ok(m)
}

/// Electrolytic capacitors: an aluminium can in a printed sleeve that rolls over its top edge, with a vent scored in the
/// top, a groove near the foot, and a rubber bung. Pin 1 is plus; the stripe is on the side of pin 2.
fn can(f: &Figures, fine: Fine) -> Result<Made, String> {
    let mut m = empty();
    let (round, long, pitch, pin) = (f.need("round")?, f.need("length")?, f.need("pitch")?, f.need("lead_round")?);
    let r = round / 2.0;
    let sleeve = f.finish("body", "sleeve, black");
    let stand = Frame::up(p(0.0, 0.0, 0.0));
    let n = fine.per + 2;
    let lip = if f.has("top_opening") { r - f.need("top_opening")? / 2.0 } else { r * 0.17 };
    let line = vec![
        (r * 0.80, 0.35), (r * 0.90, 0.30), (r * 0.975, 0.55), (r, 1.1), (r, 2.6), (r * 0.985, 2.9), (r * 0.945, 3.3), (r * 0.935, 3.7), (r * 0.945, 4.1), (r * 0.985, 4.5), (r, 4.8),
        (r, long - 1.1), (r * 0.985, long - 0.55), (r * 0.95, long - 0.18), (r * 0.90, long), (r - lip, long), (r - lip - 0.05, long - 0.10),
    ];
    turned(m.work.on(&sleeve), &stand, &line, n, false);
    // The can's bare top, inside the sleeve's rolled edge, with its scored vent.
    let deck = long - 0.12;
    turned(m.work.on("aluminium, drawn"), &stand, &vec![(0.0001, deck), (r - lip, deck)], n, false);
    let rubber = m.work.on("rubber");
    turned(rubber, &stand, &vec![(0.0001, 0.35), (r * 0.82, 0.35)], n, false);
    let arms = match f.word("vent", "3").parse::<usize>() {
        Ok(k) => k,
        Err(_) => 3,
    };
    let mut k = 0;
    while k < arms {
        let t = 2.0 * std::f64::consts::PI * k as f64 / arms as f64 + 0.5;
        let (dx, dz) = (t.cos(), t.sin());
        let (reach, half) = ((r - lip) * 0.72, 0.16);
        let y = deck + 0.004;
        let g = m.work.on("aluminium, scored");
        g.quad(p(-dz * half, y, dx * half), p(dx * reach - dz * half, y, dz * reach + dx * half), p(dx * reach + dz * half, y, dz * reach - dx * half), p(dz * half, y, -dx * half), p(0.0, 1.0, 0.0));
        k += 1;
    }
    let tin = f.finish("leads", "tin");
    for (name, s) in [("1", -1.0), ("2", 1.0)] {
        let x = s * pitch / 2.0;
        wire(m.work.on(&tin), &vec![p(x, 0.45, 0.0), p(x, -fine.through, 0.0)], pin / 2.0, fine.wire);
        m.contacts.push(lead(name, x, 0.0, pin));
    }
    // The stripe down the sleeve by the minus pin, a little proud of it, with its minus signs.
    let print = f.finish("print", "ink, light");
    let half = f.or("stripe", r * 0.75) / 2.0 / r;
    let (rs, y0, y1) = (r + 0.012, 5.2, long - 1.2);
    let steps = 10;
    let mut k = 0;
    while k < steps {
        let (t0, t1) = (-half + 2.0 * half * k as f64 / steps as f64, -half + 2.0 * half * (k + 1) as f64 / steps as f64);
        let mid = (t0 + t1) / 2.0;
        m.work.on(&print).quad(p(rs * t0.cos(), y0, rs * t0.sin()), p(rs * t1.cos(), y0, rs * t1.sin()), p(rs * t1.cos(), y1, rs * t1.sin()), p(rs * t0.cos(), y1, rs * t0.sin()), p(mid.cos(), 0.0, mid.sin()));
        k += 1;
    }
    let mut y = y0 + 3.0;
    while y < y1 - 1.5 {
        let rm = rs + 0.012;
        let w = half * 0.45;
        m.work.on(&sleeve).quad(p(rm * w.cos(), y - 0.35, -rm * w.sin()), p(rm * w.cos(), y - 0.35, rm * w.sin()), p(rm * w.cos(), y + 0.35, rm * w.sin()), p(rm * w.cos(), y + 0.35, -rm * w.sin()), p(1.0, 0.0, 0.0));
        y += 5.0;
    }
    for side in [1.0, -1.0] {
        m.faces.push(Face { at: p(0.0, long * 0.56, 0.0), right: p(0.0, 0.0, side), up: p(0.0, 1.0, 0.0), wide: r * 2.4, tall: long * 0.5, round: r });
    }
    m.lo = p(-r, 0.0, -r);
    m.hi = p(r, long, r);
    Ok(m)
}

/// Any other part, as a list of simple solids that its file gives one by one.
fn solids(f: &Figures, fine: Fine) -> Result<Made, String> {
    let mut m = empty();
    let list = f.file.list("body.form.solids")?;
    let (mut lo, mut hi) = (p(f64::MAX, f64::MAX, f64::MAX), p(-f64::MAX, -f64::MAX, -f64::MAX));
    for one in list {
        let what = text(one, "what").unwrap_or("a solid");
        let finish = text(one, "finish").unwrap_or("epoxy");
        let size = |name: &str| -> Result<f64, String> {
            match one.get(name) {
                Some(v) => value(v),
                None => Err(format!("{} needs its {}", what, name)),
            }
        };
        let e = match size("edge") {
            Ok(v) => v,
            Err(_) => 0.15,
        };
        let axis = text(one, "axis").unwrap_or("z");
        let (mut a, mut b) = (p(0.0, 0.0, 0.0), p(0.0, 0.0, 0.0));
        match text(one, "form").unwrap_or("box") {
            "box" => {
                let (q0, q1) = (point(one.get("from"), what)?, point(one.get("to"), what)?);
                a = p(less(q0.x, q1.x), less(q0.y, q1.y), less(q0.z, q1.z));
                b = p(more(q0.x, q1.x), more(q0.y, q1.y), more(q0.z, q1.z));
                // A box with a corner radius lies along its axis: a wound coil's section, or a rounded plate.
                match size("corner") {
                    Ok(corner) => {
                        let mid = scale(add(a, b), 0.5);
                        let half = scale(add(b, scale(a, -1.0)), 0.5);
                        let g = Frame::along(mid, axis);
                        let (ha, hb, hh) = match axis {
                            "x" => (half.z, half.y, half.x),
                            "y" => (half.x, half.y, half.z),
                            _ => (half.x, half.z, half.y),
                        };
                        loft(m.work.on(finish), &g, &block(-hh, hh, ha, hb, less(corner, less(ha, hb)), f.e(e), f.e(e)), 5, true);
                    }
                    Err(_) => brick(m.work.on(finish), a, b, f.e(e)),
                }
            }
            "cylinder" => {
                let (c, r, half) = (point(one.get("centre"), what)?, size("diameter")? / 2.0, size("length")? / 2.0);
                bar(m.work.on(finish), &Frame::along(c, axis), -half, half, r, f.e(less(e, less(r, half) * 0.9)), if r > 2.0 { fine.per } else { 3 });
                let reach = match axis {
                    "x" => p(half, r, r),
                    "y" => p(r, r, half),
                    _ => p(r, half, r),
                };
                a = add(c, scale(reach, -1.0));
                b = add(c, reach);
            }
            "ring" => {
                let (c, r1, r0, half) = (point(one.get("centre"), what)?, size("diameter")? / 2.0, size("inside")? / 2.0, size("length")? / 2.0);
                hoop(m.work.on(finish), &Frame::along(c, axis), r0, r1, -half, half, f.e(less(e, less((r1 - r0) / 2.0, half) * 0.9)), fine.per);
                let reach = match axis {
                    "x" => p(half, r1, r1),
                    "y" => p(r1, r1, half),
                    _ => p(r1, half, r1),
                };
                a = add(c, scale(reach, -1.0));
                b = add(c, reach);
            }
            // Any outline drawn out along an axis: for z the places are (x, y), for x they are (y, z), for y (x, z).
            "prism" => {
                let (h0, h1) = (size("from")?, size("to")?);
                let mut outline = Vec::new();
                if let Some(Json::List(points)) = one.get("points") {
                    for q in points {
                        match q {
                            Json::List(two) if two.len() == 2 => outline.push((value(&two[0])?, value(&two[1])?)),
                            _ => return Err(format!("{} has a point that is not two lengths", what)),
                        }
                    }
                }
                if outline.len() < 3 {
                    return Err(format!("{} needs an outline of three points or more", what));
                }
                let zero = p(0.0, 0.0, 0.0);
                let g = match axis {
                    "x" => Frame { o: zero, u: p(0.0, 0.0, 1.0), h: p(1.0, 0.0, 0.0), w: p(0.0, 1.0, 0.0) },
                    "y" => Frame { o: zero, u: p(1.0, 0.0, 0.0), h: p(0.0, 0.0, 1.0), w: p(0.0, 1.0, 0.0) },
                    _ => Frame::up(zero),
                };
                prism(m.work.on(finish), &g, &outline, h0, h1, f.e(e));
                let (mut u0, mut u1, mut w0, mut w1) = (f64::MAX, -f64::MAX, f64::MAX, -f64::MAX);
                for (u, w) in &outline {
                    u0 = less(u0, *u);
                    u1 = more(u1, *u);
                    w0 = less(w0, *w);
                    w1 = more(w1, *w);
                }
                let (c0, c1) = (g.at(u0, h0, w0), g.at(u1, h1, w1));
                a = p(less(c0.x, c1.x), less(c0.y, c1.y), less(c0.z, c1.z));
                b = p(more(c0.x, c1.x), more(c0.y, c1.y), more(c0.z, c1.z));
            }
            // An upright plate with a round hole down through it.
            "plate" => {
                let (q0, q1) = (point(one.get("from"), what)?, point(one.get("to"), what)?);
                a = p(less(q0.x, q1.x), less(q0.y, q1.y), less(q0.z, q1.z));
                b = p(more(q0.x, q1.x), more(q0.y, q1.y), more(q0.z, q1.z));
                let c = point(one.get("centre"), what)?;
                let corner = match size("corner") {
                    Ok(v) => v,
                    Err(_) => 0.05,
                };
                pierced(m.work.on(finish), a, b, corner, f.e(e), c.x, c.z, size("inside")? / 2.0, fine.per);
            }
            // Wire wound on a ring core.
            "wound" => {
                let (c, r1, r0, half, d) = (point(one.get("centre"), what)?, size("diameter")? / 2.0, size("inside")? / 2.0, size("length")? / 2.0, size("wire")?);
                let turns = match text(one, "turns").unwrap_or("10").parse::<usize>() {
                    Ok(n) => n,
                    Err(_) => return Err(format!("{} needs a count of turns", what)),
                };
                let part = |name: &str| -> f64 {
                    match text(one, name).unwrap_or("0").parse::<f64>() {
                        Ok(v) => v / 360.0,
                        Err(_) => 0.0,
                    }
                };
                wound(m.work.on(finish), &Frame::along(c, axis), r0, r1, -half, half, d / 2.0, turns, part("start"), part("span"), fine.wire);
                let r = r1 + d;
                let reach = match axis {
                    "x" => p(half + d, r, r),
                    "y" => p(r, r, half + d),
                    _ => p(r, half + d, r),
                };
                a = add(c, scale(reach, -1.0));
                b = add(c, reach);
            }
            // Wire along a path.
            "wire" => {
                let d = size("diameter")?;
                let mut path = Vec::new();
                if let Some(Json::List(points)) = one.get("path") {
                    for q in points {
                        path.push(point(Some(q), what)?);
                    }
                }
                if path.len() < 2 {
                    return Err(format!("{} needs a path of two places or more", what));
                }
                wire(m.work.on(finish), &eased(&path, d * 1.6, 4), d / 2.0, fine.wire);
                a = path[0];
                b = path[0];
                for q in &path {
                    a = p(less(a.x, q.x - d / 2.0), less(a.y, q.y - d / 2.0), less(a.z, q.z - d / 2.0));
                    b = p(more(b.x, q.x + d / 2.0), more(b.y, q.y + d / 2.0), more(b.z, q.z + d / 2.0));
                }
            }
            other => return Err(format!("{} has the form {}, which there is no way to draw", what, other)),
        }
        // The body's box leaves out what goes down through the board.
        if text(one, "pin").is_none() {
            lo = p(less(lo.x, a.x), less(lo.y, more(a.y, 0.0)), less(lo.z, a.z));
            hi = p(more(hi.x, b.x), more(hi.y, b.y), more(hi.z, b.z));
        }
    }
    if let Ok(Json::List(pins)) = f.file.at("body.form.pins_at") {
        for one in pins {
            let (Some(name), Some(Json::List(at))) = (text(one, "pin"), one.get("at")) else {
                return Err(String::from("a pin needs its name and its place"));
            };
            if at.len() != 2 {
                return Err(String::from("a pin's place is two lengths"));
            }
            let (x, z) = (value(&at[0])?, value(&at[1])?);
            let part = |name: &str| -> Option<f64> {
                match one.get(name) {
                    Some(v) => match value(v) {
                        Ok(v) => Some(v),
                        Err(_) => None,
                    },
                    None => None,
                }
            };
            let tin = text(one, "finish").unwrap_or("tin");
            match (part("round"), part("wide"), part("deep")) {
                (Some(d), _, _) => {
                    let from = part("from").unwrap_or(0.6);
                    wire(m.work.on(tin), &vec![p(x, from, z), p(x, -fine.through, z)], d / 2.0, fine.wire);
                    m.contacts.push(lead(name, x, z, d));
                }
                (None, Some(w), Some(d)) if text(one, "through").unwrap_or("no") == "yes" => {
                    let from = part("from").unwrap_or(0.6);
                    brick(m.work.on(tin), p(x - w / 2.0, -fine.through, z - d / 2.0), p(x + w / 2.0, from, z + d / 2.0), f.e(0.05));
                    let mut c = lead(name, x, z, (w * w + d * d).sqrt());
                    c.w = w;
                    c.d = d;
                    m.contacts.push(c);
                }
                (None, Some(w), Some(d)) => m.contacts.push(foot(name, x, z, w, d, part("rise").unwrap_or(0.3))),
                _ => return Err(format!("pin {} needs its diameter, or its width and depth", name)),
            }
        }
    }
    if let Ok(Json::List(faces)) = f.file.at("body.form.faces") {
        for one in faces {
            let at = point(one.get("at"), "a face")?;
            let size = |name: &str| -> f64 {
                match one.get(name) {
                    Some(v) => match value(v) {
                        Ok(v) => v,
                        Err(_) => 1.0,
                    },
                    None => 1.0,
                }
            };
            let (right, up) = match text(one, "looks").unwrap_or("up") {
                "-y" => (p(-1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)),
                "y" => (p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)),
                "x" => (p(0.0, 0.0, -1.0), p(0.0, 1.0, 0.0)),
                "-x" => (p(0.0, 0.0, 1.0), p(0.0, 1.0, 0.0)),
                "up, turned" => (p(0.0, 0.0, -1.0), p(-1.0, 0.0, 0.0)),
                "up, about" => (p(-1.0, 0.0, 0.0), p(0.0, 0.0, 1.0)),
                _ => (p(1.0, 0.0, 0.0), p(0.0, 0.0, -1.0)),
            };
            m.faces.push(Face { at, right, up, wide: size("wide"), tall: size("tall"), round: 0.0 });
        }
    }
    m.lo = lo;
    m.hi = hi;
    Ok(m)
}

/// Prints a part's marking on its faces: the file's lines, or for a value that differs from part to part, `value`.
/// Gives back how many strokes it laid and any letter that our alphabet lacks.
pub fn mark(made: &mut Made, file: &Device, letters: &Letters, value: &str, round: usize) -> Result<(usize, String), String> {
    let mut lines: Vec<String> = Vec::new();
    let own = match sized(file, value) {
        Some(one) => one.get("lines"),
        None => None,
    };
    let given = match own {
        Some(list) => Some(list),
        None => match file.at("body.form.marking.lines") {
            Ok(list) => Some(list),
            Err(_) => None,
        },
    };
    if let Some(Json::List(list)) = given {
        for one in list {
            if let Json::Text(line) = one {
                let line = line.replace("{value}", value);
                if line.len() > 0 {
                    lines.push(line);
                }
            }
        }
    }
    if lines.len() == 0 || made.faces.len() == 0 {
        return Ok((0, String::new()));
    }
    let ink = match file.text("body.form.marking.finish") {
        Ok(text) => String::from(text),
        Err(_) => String::from("laser"),
    };
    let mut lost = String::new();
    let mut widest = 0.01;
    for line in &lines {
        let (w, missing) = letters.wide(line);
        widest = if w > widest { w } else { widest };
        lost.push_str(&missing);
    }
    let mut laid = 0;
    // Which faces carry it: all of them, or the ones that the file lists by place.
    let mut wanted: Vec<usize> = Vec::new();
    if let Ok(Json::List(list)) = file.at("body.form.marking.faces") {
        for one in list {
            if let Json::Text(k) = one {
                if let Ok(k) = k.parse::<usize>() {
                    wanted.push(k);
                }
            }
        }
    }
    let faces = made.faces.clone();
    let mut k = 0;
    while k < faces.len() {
        if wanted.len() > 0 && !wanted.iter().any(|w| *w == k) || wanted.len() == 0 && k > 0 {
            k += 1;
            continue;
        }
        let face = faces[k];
        let n = lines.len() as f64;
        let mut tall = less(face.wide * 0.84 / widest, face.tall * 0.72 / (n + (n - 1.0) * 0.55));
        if let Ok(set) = length(file, "body.form.marking.tall") {
            tall = less(set, tall);
        }
        let pen = tall * match file.text("body.form.marking.pen") {
            Ok("bold") => 0.17,
            _ => 0.115,
        };
        let mut j = 0;
        while j < lines.len() {
            let up = ((n - 1.0) / 2.0 - j as f64) * tall * 1.55;
            let strokes = letters.line(&lines[j], tall);
            laid += strokes.len();
            if face.round > 0.0 {
                let mut moved = Vec::new();
                for stroke in &strokes {
                    let mut line = Vec::new();
                    for (x, y) in stroke {
                        line.push((*x, *y + up));
                    }
                    moved.push(line);
                }
                if made.family.as_str() == "axial" {
                    // Along the body, which lies: the text is on its top, bent over it.
                    around(made.work.on(&ink), &moved, face, pen);
                } else {
                    wrap(made.work.on(&ink), &moved, face.at, face.right, face.up, face.round + 0.014, pen, round);
                }
            } else {
                let out = crate::geom::unit(crate::geom::cross(face.right, face.up));
                let at = add(face.at, add(scale(face.up, up), scale(out, 0.008)));
                lay(made.work.on(&ink), &strokes, at, face.right, face.up, pen, round);
            }
            j += 1;
        }
        k += 1;
    }
    Ok((laid, lost))
}

/// Text that runs along a lying rod and bends over it.
fn around(prim: &mut crate::mesh::Prim, strokes: &Vec<Vec<(f64, f64)>>, face: Face, pen: f64) {
    let r = face.round + 0.014;
    for stroke in strokes {
        let mut k = 0;
        while k < stroke.len() {
            let place = |q: (f64, f64)| -> (P, P) {
                let t = q.1 / r;
                let n = p(0.0, t.cos(), -t.sin());
                (add(p(face.at.x + q.0, face.at.y, face.at.z), scale(n, r)), n)
            };
            let (a, n) = place(stroke[k]);
            if k + 1 < stroke.len() {
                let (b, n1) = place(stroke[k + 1]);
                let out = crate::geom::unit(add(n, n1));
                let way = crate::geom::sub(b, a);
                if crate::geom::long(way) > 1.0e-7 {
                    let side = scale(crate::geom::unit(crate::geom::cross(out, way)), pen / 2.0);
                    prim.quad(crate::geom::sub(a, side), crate::geom::sub(b, side), add(b, side), add(a, side), out);
                }
            }
            k += 1;
        }
    }
}

/// The level that a caller may want for a plain lofted solid.
pub fn plain(h: f64, a: f64, b: f64, r: f64) -> crate::solid::Level {
    level(h, a, b, r)
}
