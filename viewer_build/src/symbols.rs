//! The symbols of the schematic, as lines on a grid: viewer/symbols.py. One grid step is about the height of a
//! capital letter. The shapes are method and stay here; the typeface's widths and the words' sizes are facts, in
//! viewer.json.

use crate::facts::Type;
use crate::py;
use pyjson::Value;

/// One drawing step of a symbol.
#[derive(Clone)]
pub enum Op {
    Line(Vec<(f64, f64)>),
    Fill(Vec<(f64, f64)>),
    Circle(f64, f64, f64),
    Rect(f64, f64, f64, f64),
}

/// A word beside a symbol: where, its size, its anchor (`l`, `r` or `m`), the word, and its class.
#[derive(Clone)]
pub struct Word {
    pub x: f64,
    pub y: f64,
    pub size: Value,
    pub anchor: String,
    pub said: String,
    pub class: String,
}

/// A pin: where a wire joins, and the way out, as whole steps.
#[derive(Clone, Copy)]
pub struct Pin {
    pub x: f64,
    pub y: f64,
    pub dx: i64,
    pub dy: i64,
}

/// One part on a sheet: its lines, its pins, the box that wires keep out of, and its words.
#[derive(Clone)]
pub struct Symbol {
    pub reference: String,
    pub ops: Vec<Op>,
    pub pins: Vec<(String, Pin)>,
    pub bounds: [f64; 4],
    pub words: Vec<Word>,
    pub nets: Vec<(String, Option<String>)>,
}

fn size_of(value: &Value) -> f64 {
    py::float_of_value(value)
}

/// How wide a text is, with a little to spare for semibold.
pub fn wide(ty: &Type, text: &str, size: f64) -> f64 {
    let mut sum = 0.0;
    let mut first = true;
    for c in text.chars() {
        let one = ty.width(c);
        // sum() starts at the int 0, and 0 + x is x.
        sum = if first { one } else { sum + one };
        first = false;
    }
    sum * size * ty.bold
}

/// The box that a word takes.
pub fn word_box(ty: &Type, word: &Word) -> [f64; 4] {
    let size = size_of(&word.size);
    let w = wide(ty, &word.said, size);
    let x0 = if word.anchor.as_str() == "l" {
        word.x
    } else if word.anchor.as_str() == "r" {
        word.x - w
    } else {
        word.x - w / 2.0
    };
    [x0, word.y - size * 0.5, x0 + w, word.y + size * 0.5]
}

fn arc(cx: f64, cy: f64, r: f64, a0: i64, a1: i64, steps: i64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i <= steps {
        let degrees = (a0 as f64) + ((a1 - a0) * i) as f64 / (steps as f64);
        let a = degrees.to_radians();
        out.push((cx + r * a.cos_almost_nearest(), cy + r * a.sin_almost_nearest()));
        i += 1;
    }
    out
}

/// A coil along x: `n` half circles between x0 and x1.
fn humps(x0: f64, x1: f64, y: f64, n: i64, up: bool) -> Vec<(f64, f64)> {
    let r = (x1 - x0) / (n as f64) / 2.0;
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let cx = x0 + r * ((2 * i + 1) as f64);
        let mut more = arc(cx, y, r, 180, if up { 360 } else { 0 }, 8);
        out.append(&mut more);
        i += 1;
    }
    out
}

fn put_pin(pins: &mut Vec<(String, Pin)>, name: &str, pin: Pin) {
    let mut i = 0;
    while i < pins.len() {
        if pins[i].0.as_str() == name {
            pins[i].1 = pin;
            return;
        }
        i += 1;
    }
    pins.push((String::from(name), pin));
}

fn pin(x: f64, y: f64, dx: i64, dy: i64) -> Pin {
    Pin { x, y, dx, dy }
}

/// Turns `rot` degrees, a quarter at a time, as Python's `rot // 90 % 4` counts them.
fn quarters(rot: i64) -> i64 {
    py::floor_mod(py::floor_div(rot, 90), 4)
}

impl Symbol {
    pub fn new(reference: &str) -> Symbol {
        Symbol { reference: String::from(reference), ops: Vec::new(), pins: Vec::new(), bounds: [0.0; 4], words: Vec::new(), nets: Vec::new() }
    }

    fn line(&mut self, points: Vec<(f64, f64)>) {
        self.ops.push(Op::Line(points));
    }

    fn fill(&mut self, points: Vec<(f64, f64)>) {
        self.ops.push(Op::Fill(points));
    }

    /// The pin's net, as `s.nets.get(name)`.
    pub fn net_of(&self, name: &str) -> Option<String> {
        for (pin, net) in &self.nets {
            if pin.as_str() == name {
                return net.clone();
            }
        }
        None
    }

    /// Moves the symbol to (x, y), mirrored first if asked, then turned.
    pub fn moved(mut self, x: f64, y: f64, rot: i64, mirror: bool) -> Symbol {
        let turns = quarters(rot);
        let point = |p: (f64, f64)| -> (f64, f64) {
            let (mut px, mut py) = p;
            if mirror {
                px = -px;
            }
            let mut k = 0;
            while k < turns {
                let old = px;
                px = -py;
                py = old;
                k += 1;
            }
            (px + x, py + y)
        };
        let way = |d: (i64, i64)| -> (i64, i64) {
            let (mut dx, mut dy) = d;
            if mirror {
                dx = -dx;
            }
            let mut k = 0;
            while k < turns {
                let old = dx;
                dx = -dy;
                dy = old;
                k += 1;
            }
            (dx, dy)
        };
        let mut ops = Vec::new();
        for op in &self.ops {
            match op {
                Op::Line(points) => {
                    let mut moved = Vec::new();
                    for p in points {
                        moved.push(point(*p));
                    }
                    ops.push(Op::Line(moved));
                }
                Op::Fill(points) => {
                    let mut moved = Vec::new();
                    for p in points {
                        moved.push(point(*p));
                    }
                    ops.push(Op::Fill(moved));
                }
                Op::Circle(cx, cy, r) => {
                    let (mx, my) = point((*cx, *cy));
                    ops.push(Op::Circle(mx, my, *r));
                }
                Op::Rect(x0, y0, x1, y1) => {
                    let (ax, ay) = point((*x0, *y0));
                    let (bx, by) = point((*x1, *y1));
                    ops.push(Op::Rect(min(ax, bx), min(ay, by), max(ax, bx), max(ay, by)));
                }
            }
        }
        self.ops = ops;
        let mut pins = Vec::new();
        for (name, p) in &self.pins {
            let (px, py) = point((p.x, p.y));
            let (dx, dy) = way((p.dx, p.dy));
            pins.push((name.clone(), pin(px, py, dx, dy)));
        }
        self.pins = pins;
        let (ax, ay) = point((self.bounds[0], self.bounds[1]));
        let (bx, by) = point((self.bounds[2], self.bounds[3]));
        self.bounds = [min(ax, bx), min(ay, by), max(ax, bx), max(ay, by)];
        let mut words = Vec::new();
        for w in &self.words {
            let (wx, wy) = point((w.x, w.y));
            let anchor = if mirror && w.anchor.as_str() == "l" {
                String::from("r")
            } else if mirror && w.anchor.as_str() == "r" {
                String::from("l")
            } else {
                w.anchor.clone()
            };
            words.push(Word { x: wx, y: wy, size: w.size.clone(), anchor, said: w.said.clone(), class: w.class.clone() });
        }
        self.words = words;
        self
    }

    fn word(&mut self, x: f64, y: f64, size: &Value, anchor: &str, said: &str, class: &str) {
        self.words.push(Word { x, y, size: size.clone(), anchor: String::from(anchor), said: String::from(said), class: String::from(class) });
    }

    /// Puts the reference and the value beside the symbol: r(ight), l(eft), a(bove), b(elow) or s(plit).
    pub fn name(&mut self, ty: &Type, value: &str, side: &str) {
        let [x0, y0, x1, y1] = self.bounds;
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        let reference = self.reference.clone();
        let gap = 0.35;
        let refsize = size_of(&ty.reference);
        let valsize = size_of(&ty.value);
        if side == "s" {
            self.word(cx, y0 - gap - refsize / 2.0, &ty.reference, "m", &reference, "ref");
            if !value.is_empty() {
                self.word(cx, y1 + gap + valsize / 2.0, &ty.value, "m", value, "value");
            }
        } else if "rl".contains(side) {
            // Python's `side in "rl"` asks for a piece of "rl", so it holds for "", "r", "l" and "rl".
            let (x, anchor) = if side == "r" { (x1 + gap, "l") } else { (x0 - gap, "r") };
            if !value.is_empty() {
                self.word(x, cy - 0.68, &ty.reference, anchor, &reference, "ref");
                self.word(x, cy + 0.68, &ty.value, anchor, value, "value");
            } else {
                self.word(x, cy, &ty.reference, anchor, &reference, "ref");
            }
        } else {
            let mut rows: Vec<(String, Value, &str)> = vec![(reference.clone(), ty.reference.clone(), "ref")];
            if !value.is_empty() {
                rows.push((String::from(value), ty.value.clone(), "value"));
            }
            let mut y = if side == "b" {
                y1 + gap + refsize / 2.0
            } else {
                y0 - gap - refsize / 2.0 - ((rows.len() - 1) as f64) * 1.36
            };
            for (said, size, kind) in rows {
                self.word(cx, y, &size, "m", &said, kind);
                y += 1.36;
            }
        }
    }
}

fn min(a: f64, b: f64) -> f64 {
    // Python's min(a, b): b only where it is smaller.
    if b < a { b } else { a }
}

fn max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

// ---- two pins

fn two(reference: &str, names: &[String], half_w: f64, half_h: f64) -> Symbol {
    let mut s = Symbol::new(reference);
    put_pin(&mut s.pins, &names[0], pin(-2.0, 0.0, -1, 0));
    put_pin(&mut s.pins, &names[1], pin(2.0, 0.0, 1, 0));
    s.bounds = [-half_w, -half_h, half_w, half_h];
    s
}

pub fn resistor(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 1.2, 0.5);
    let mut points = vec![(-2.0, 0.0), (-1.2, 0.0)];
    let mut i = 0;
    while i < 6 {
        points.push((-1.0 + 0.4 * (i as f64), if i % 2 == 0 { -0.45 } else { 0.45 }));
        i += 1;
    }
    points.push((1.2, 0.0));
    points.push((2.0, 0.0));
    s.line(points);
    s
}

pub fn capacitor(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 0.5, 0.9);
    s.line(vec![(-2.0, 0.0), (-0.25, 0.0)]);
    s.line(vec![(2.0, 0.0), (0.25, 0.0)]);
    s.line(vec![(-0.25, -0.85), (-0.25, 0.85)]);
    s.line(vec![(0.25, -0.85), (0.25, 0.85)]);
    if names[0].as_str() == "+" {
        s.line(vec![(-1.15, -0.7), (-0.55, -0.7)]);
        s.line(vec![(-0.85, -1.0), (-0.85, -0.4)]);
    }
    s
}

pub fn coil(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 1.4, 0.6);
    let mut points = vec![(-2.0, 0.0), (-1.4, 0.0)];
    points.append(&mut humps(-1.4, 1.4, 0.0, 4, true));
    points.push((2.0, 0.0));
    s.line(points);
    s
}

/// The current goes from the anode at the left to the cathode at the right. `names` is the cathode, then the anode.
pub fn diode(reference: &str, names: &[String], light: bool) -> Symbol {
    let k = &names[0];
    let a = &names[1];
    let mut s = Symbol::new(reference);
    put_pin(&mut s.pins, a, pin(-2.0, 0.0, -1, 0));
    put_pin(&mut s.pins, k, pin(2.0, 0.0, 1, 0));
    s.bounds = [-0.8, -0.75, 0.8, 0.75];
    s.line(vec![(-2.0, 0.0), (-0.6, 0.0)]);
    s.line(vec![(0.6, 0.0), (2.0, 0.0)]);
    s.fill(vec![(-0.6, -0.7), (-0.6, 0.7), (0.6, 0.0)]);
    s.line(vec![(0.6, -0.7), (0.6, 0.7)]);
    if light {
        for d in [0.0, 0.55] {
            s.line(vec![(-0.1 + d, -0.85), (0.4 + d, -1.5)]);
            s.line(vec![(0.1 + d, -1.4), (0.4 + d, -1.5), (0.42 + d, -1.18)]);
        }
        s.bounds = [-0.8, -1.5, 1.0, 0.75];
    }
    s
}

pub fn fuse(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 1.3, 0.5);
    s.ops.push(Op::Rect(-1.3, -0.45, 1.3, 0.45));
    s.line(vec![(-2.0, 0.0), (2.0, 0.0)]);
    s
}

pub fn varistor(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 1.2, 0.75);
    s.ops.push(Op::Rect(-1.2, -0.45, 1.2, 0.45));
    s.line(vec![(-2.0, 0.0), (-1.2, 0.0)]);
    s.line(vec![(2.0, 0.0), (1.2, 0.0)]);
    s.line(vec![(-1.2, 0.75), (-0.7, 0.75), (0.7, -0.75)]);
    s
}

pub fn thermistor(reference: &str, names: &[String]) -> Symbol {
    let mut s = varistor(reference, names);
    let last = s.ops.len() - 1;
    s.ops[last] = Op::Line(vec![(-1.2, 0.8), (-0.8, 0.8), (0.8, -0.8)]);
    s
}

pub fn crystal(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 0.8, 0.95);
    s.ops.push(Op::Rect(-0.35, -0.9, 0.35, 0.9));
    s.line(vec![(-2.0, 0.0), (-0.7, 0.0)]);
    s.line(vec![(2.0, 0.0), (0.7, 0.0)]);
    s.line(vec![(-0.7, -0.7), (-0.7, 0.7)]);
    s.line(vec![(0.7, -0.7), (0.7, 0.7)]);
    s
}

pub fn plain_two(reference: &str, names: &[String]) -> Symbol {
    let mut s = two(reference, names, 1.3, 0.5);
    s.ops.push(Op::Rect(-1.3, -0.5, 1.3, 0.5));
    s.line(vec![(-2.0, 0.0), (-1.3, 0.0)]);
    s.line(vec![(2.0, 0.0), (1.3, 0.0)]);
    s
}

// ---- three pins and more

pub fn transistor(reference: &str, g: &str, d: &str, so: &str) -> Symbol {
    let mut s = Symbol::new(reference);
    put_pin(&mut s.pins, g, pin(-2.0, 0.0, -1, 0));
    put_pin(&mut s.pins, d, pin(0.0, -2.0, 0, -1));
    put_pin(&mut s.pins, so, pin(0.0, 2.0, 0, 1));
    s.bounds = [-1.1, -1.2, 1.25, 1.2];
    s.line(vec![(-2.0, 0.0), (-1.0, 0.0)]);
    s.line(vec![(-1.0, -0.75), (-1.0, 0.75)]);
    for y in [-0.7, 0.0, 0.7] {
        s.line(vec![(-0.62, y - 0.25), (-0.62, y + 0.25)]);
    }
    s.line(vec![(-0.62, -0.7), (0.0, -0.7), (0.0, -2.0)]);
    s.line(vec![(-0.62, 0.0), (0.0, 0.0), (0.0, 2.0)]);
    s.line(vec![(-0.62, 0.7), (0.0, 0.7)]);
    s.fill(vec![(-0.6, 0.0), (-0.2, -0.2), (-0.2, 0.2)]);
    s.line(vec![(0.0, -1.1), (0.85, -1.1), (0.85, 1.1), (0.0, 1.1)]);
    s.fill(vec![(0.85, -0.3), (0.55, 0.25), (1.15, 0.25)]);
    s.line(vec![(0.55, -0.3), (1.15, -0.3)]);
    s
}

fn coil_down(x: f64, y0: f64, out: f64) -> Vec<(f64, f64)> {
    let mut points = Vec::new();
    for p in humps(0.0, 4.0, 0.0, 5, true) {
        points.push((x + p.1 * out, y0 + p.0));
    }
    points
}

/// The first side stands at the left, and the others at the right, one under another.
pub fn transformer(reference: &str, sides: &[Vec<String>]) -> Symbol {
    let mut s = Symbol::new(reference);
    let a = &sides[0][0];
    let b = &sides[0][1];
    put_pin(&mut s.pins, a, pin(-3.0, -2.0, -1, 0));
    put_pin(&mut s.pins, b, pin(-3.0, 2.0, -1, 0));
    let mut points = vec![(-3.0, -2.0)];
    points.append(&mut coil_down(-0.8, -2.0, -1.0));
    points.push((-3.0, 2.0));
    s.line(points);
    let mut y: i64 = -2;
    let mut k = 1;
    while k < sides.len() {
        let a = &sides[k][0];
        let b = &sides[k][1];
        let fy = y as f64;
        put_pin(&mut s.pins, a, pin(3.0, fy, 1, 0));
        put_pin(&mut s.pins, b, pin(3.0, (y + if y < 0 { 4 } else { 2 }) as f64, 1, 0));
        if y < 0 {
            let mut points = vec![(3.0, fy)];
            points.append(&mut coil_down(0.8, fy, 1.0));
            points.push((3.0, fy + 4.0));
            s.line(points);
            y += 6;
        } else {
            let mut points = vec![(3.0, fy)];
            for p in humps(0.0, 2.0, 0.0, 3, true) {
                points.push((0.8 + p.1, fy + p.0));
            }
            points.push((3.0, fy + 2.0));
            s.line(points);
            y += 4;
        }
        k += 1;
    }
    let mut low = s.pins[0].1.y;
    for (_, p) in &s.pins {
        if p.y > low {
            low = p.y;
        }
    }
    s.line(vec![(-0.17, -2.2), (-0.17, low + 0.2)]);
    s.line(vec![(0.17, -2.2), (0.17, low + 0.2)]);
    s.bounds = [-2.0, -2.4, 2.0, low + 0.4];
    s
}

pub fn choke(reference: &str, sides: &[Vec<String>]) -> Symbol {
    let mut s = Symbol::new(reference);
    let rows: [(usize, f64, bool); 2] = [(0, -2.0, false), (1, 2.0, true)];
    for (k, y, up) in rows {
        put_pin(&mut s.pins, &sides[k][0], pin(-3.0, y, -1, 0));
        put_pin(&mut s.pins, &sides[k][1], pin(3.0, y, 1, 0));
        let mut points = vec![(-3.0, y), (-1.8, y)];
        points.append(&mut humps(-1.8, 1.8, y, 4, up));
        points.push((1.8, y));
        points.push((3.0, y));
        s.line(points);
    }
    s.line(vec![(-1.8, -0.3), (1.8, -0.3)]);
    s.line(vec![(-1.8, 0.3), (1.8, 0.3)]);
    s.bounds = [-2.0, -2.3, 2.0, 2.3];
    s
}

pub fn relay(reference: &str, coil_names: &[String], contacts: &[Vec<String>]) -> Symbol {
    let mut s = Symbol::new(reference);
    put_pin(&mut s.pins, &coil_names[0], pin(-3.0, -2.0, 0, -1));
    put_pin(&mut s.pins, &coil_names[1], pin(-3.0, 2.0, 0, 1));
    s.ops.push(Op::Rect(-4.0, -0.8, -2.0, 0.8));
    s.line(vec![(-4.0, 0.8), (-2.0, -0.8)]);
    s.line(vec![(-3.0, -2.0), (-3.0, -0.8)]);
    s.line(vec![(-3.0, 2.0), (-3.0, 0.8)]);
    let mut x: i64 = 1;
    for names in contacts {
        let fx = x as f64;
        put_pin(&mut s.pins, &names[0], pin(fx, -2.0, 0, -1));
        put_pin(&mut s.pins, &names[1], pin(fx, 2.0, 0, 1));
        s.line(vec![(fx, -2.0), (fx, -0.9)]);
        s.line(vec![(fx, 2.0), (fx, 0.9), (fx - 0.9, -0.8)]);
        s.ops.push(Op::Circle(fx, -0.9, 0.14));
        s.line(vec![(fx - 0.45, 0.0), (fx - 1.1, 0.0)]);
        if names.len() > 2 {
            put_pin(&mut s.pins, &names[2], pin(fx + 2.0, -2.0, 0, -1));
            s.line(vec![(fx + 2.0, -2.0), (fx + 2.0, -0.9), (fx + 1.0, -0.9)]);
            x += 2;
        }
        x += 3;
    }
    s.bounds = [-4.2, -1.2, (x as f64) - 2.2, 1.2];
    s
}

/// A box with a name at each pin. An empty name is a gap. `width` is the hints' `w`, a number or none.
pub fn chip(ty: &Type, reference: &str, left: &[String], right: &[String], width: Option<f64>) -> Symbol {
    let mut s = Symbol::new(reference);
    let pinsize = size_of(&ty.pin);
    let longest = |names: &[String]| -> f64 {
        let mut most = 0.0;
        let mut first = true;
        for n in names {
            let w = wide(ty, n, pinsize);
            if first || w > most {
                most = w;
            }
            first = false;
        }
        // max([...] + [0]): a width of 0 at the end wins only where all are below it.
        if first || 0.0 > most { 0.0 } else { most }
    };
    let need = longest(left) + longest(right) + 1.6;
    let mut w = match width {
        Some(w) => w,
        None => 0.0,
    };
    let even = ((need / 2.0).ceil()) * 2.0;
    if even > w {
        w = even;
    }
    if 4.0 > w {
        w = 4.0;
    }
    let mut rows = left.len();
    if right.len() > rows {
        rows = right.len();
    }
    if rows < 1 {
        rows = 1;
    }
    let half = w / 2.0;
    for (names, side) in [(left, -1i64), (right, 1i64)] {
        let mut i = 0;
        while i < names.len() {
            let name = &names[i];
            if !name.is_empty() {
                let y = (i * 2) as f64;
                let fs = side as f64;
                put_pin(&mut s.pins, name, pin(fs * (half + 1.0), y, side, 0));
                s.line(vec![(fs * (half + 1.0), y), (fs * half, y)]);
                s.word(fs * (half - 0.4), y, &ty.pin, if side < 0 { "l" } else { "r" }, name, "pin");
            }
            i += 1;
        }
    }
    let bottom = ((rows - 1) * 2) as f64 + 1.2;
    s.ops.insert(0, Op::Rect(-half, -1.2, half, bottom));
    s.bounds = [-half, -1.2, half, bottom];
    s
}
