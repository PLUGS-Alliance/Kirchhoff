//! Points and solids in the box, in millimetres: x along the board's width, y up from the inside face of the floor, and
//! z along the board's height as its files draw it, down the page. A glTF file has y up and z towards the viewer, so
//! the same numbers serve it, in metres.

#[derive(Clone, Copy)]
pub struct P {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub fn p(x: f64, y: f64, z: f64) -> P {
    P { x, y, z }
}

pub fn add(a: P, b: P) -> P {
    p(a.x + b.x, a.y + b.y, a.z + b.z)
}

pub fn sub(a: P, b: P) -> P {
    p(a.x - b.x, a.y - b.y, a.z - b.z)
}

pub fn scale(a: P, k: f64) -> P {
    p(a.x * k, a.y * k, a.z * k)
}

pub fn dot(a: P, b: P) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

pub fn cross(a: P, b: P) -> P {
    p(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

pub fn long(a: P) -> f64 {
    dot(a, a).sqrt()
}

pub fn unit(a: P) -> P {
    let l = long(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { p(0.0, 1.0, 0.0) }
}

/// A box with its sides along the axes.
#[derive(Clone, Copy)]
pub struct Cube {
    pub lo: P,
    pub hi: P,
}

fn less(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn more(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

pub fn cube(a: P, b: P) -> Cube {
    Cube { lo: p(less(a.x, b.x), less(a.y, b.y), less(a.z, b.z)), hi: p(more(a.x, b.x), more(a.y, b.y), more(a.z, b.z)) }
}

impl Cube {
    pub fn grown(&self, by: f64) -> Cube {
        Cube { lo: p(self.lo.x - by, self.lo.y - by, self.lo.z - by), hi: p(self.hi.x + by, self.hi.y + by, self.hi.z + by) }
    }

    pub fn with(&self, other: &Cube) -> Cube {
        Cube {
            lo: p(less(self.lo.x, other.lo.x), less(self.lo.y, other.lo.y), less(self.lo.z, other.lo.z)),
            hi: p(more(self.hi.x, other.hi.x), more(self.hi.y, other.hi.y), more(self.hi.z, other.hi.z)),
        }
    }

    pub fn centre(&self) -> P {
        scale(add(self.lo, self.hi), 0.5)
    }

    pub fn size(&self) -> P {
        sub(self.hi, self.lo)
    }
}

fn gap(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    if b0 > a1 {
        b0 - a1
    } else if a0 > b1 {
        a0 - b1
    } else {
        0.0
    }
}

fn shared(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    less(a1, b1) - more(a0, b0)
}

/// How far apart two boxes are, through the air; 0 where they touch or share room.
pub fn apart(a: &Cube, b: &Cube) -> f64 {
    let dx = gap(a.lo.x, a.hi.x, b.lo.x, b.hi.x);
    let dy = gap(a.lo.y, a.hi.y, b.lo.y, b.hi.y);
    let dz = gap(a.lo.z, a.hi.z, b.lo.z, b.hi.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// How far apart two boxes are seen from above, along the board.
pub fn apart_flat(a: &Cube, b: &Cube) -> f64 {
    let dx = gap(a.lo.x, a.hi.x, b.lo.x, b.hi.x);
    let dz = gap(a.lo.z, a.hi.z, b.lo.z, b.hi.z);
    (dx * dx + dz * dz).sqrt()
}

/// How deep two boxes go into each other: the least that they share along any axis, or 0.
pub fn into(a: &Cube, b: &Cube) -> f64 {
    let x = shared(a.lo.x, a.hi.x, b.lo.x, b.hi.x);
    let y = shared(a.lo.y, a.hi.y, b.lo.y, b.hi.y);
    let z = shared(a.lo.z, a.hi.z, b.lo.z, b.hi.z);
    if x <= 0.0 || y <= 0.0 || z <= 0.0 {
        return 0.0;
    }
    less(x, less(y, z))
}

/// Whether one box lies over another, seen from above, wholly.
pub fn over(top: &Cube, under: &Cube) -> bool {
    top.lo.x >= under.lo.x && top.hi.x <= under.hi.x && top.lo.z >= under.lo.z && top.hi.z <= under.hi.z
}

pub fn to_cube(q: P, b: &Cube) -> f64 {
    let dx = gap(q.x, q.x, b.lo.x, b.hi.x);
    let dy = gap(q.y, q.y, b.lo.y, b.hi.y);
    let dz = gap(q.z, q.z, b.lo.z, b.hi.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// A round rod from one point to another: a piece of a wire, or a screw.
#[derive(Clone, Copy)]
pub struct Rod {
    pub a: P,
    pub b: P,
    pub r: f64,
}

/// The box round a disc of a rod at one point: as wide as the rod across its axis, and no wider along it.
pub fn disc(q: P, axis: P, r: f64) -> Cube {
    let u = unit(axis);
    let across = |c: f64| -> f64 {
        let s = 1.0 - c * c;
        if s > 0.0 { r * s.sqrt() } else { 0.0 }
    };
    let h = p(across(u.x), across(u.y), across(u.z));
    Cube { lo: sub(q, h), hi: add(q, h) }
}

pub fn rod_cube(rod: &Rod) -> Cube {
    let along = sub(rod.b, rod.a);
    disc(rod.a, along, rod.r).with(&disc(rod.b, along, rod.r))
}

/// From a rod's surface to a box, by points along the rod every quarter of a millimetre.
pub fn rod_to_cube(rod: &Rod, b: &Cube) -> f64 {
    let along = sub(rod.b, rod.a);
    let steps = (long(along) / 0.25) as usize + 1;
    let mut least = f64::MAX;
    let mut k = 0;
    while k <= steps {
        let at = add(rod.a, scale(along, k as f64 / steps as f64));
        let d = apart(&disc(at, along, rod.r), b);
        least = if d < least { d } else { least };
        k += 1;
    }
    least
}

/// How deep a rod goes into a box: what it would have to move to come out, at the deepest of its points.
pub fn rod_into(rod: &Rod, b: &Cube) -> f64 {
    let along = sub(rod.b, rod.a);
    let steps = (long(along) / 0.25) as usize + 1;
    let mut most = 0.0;
    let mut k = 0;
    while k <= steps {
        let q = add(rod.a, scale(along, k as f64 / steps as f64));
        let d = into(&disc(q, along, rod.r), b);
        most = if d > most { d } else { most };
        k += 1;
    }
    most
}

/// A point in a part's own frame, turned by its quarter turns and moved to its place on the board. The board's files
/// count turns anticlockwise as KiCad does, with y down the page.
pub fn turned(x: f64, y: f64, turns: u8) -> (f64, f64) {
    match turns % 4 {
        0 => (x, y),
        1 => (y, -x),
        2 => (-x, -y),
        _ => (-y, x),
    }
}

/// What is left of a box once another is taken out of it, as up to six boxes: below and above it the whole of `a`, and
/// beside it the slabs on each side, first across x and then across z between those.
pub fn without(a: &Cube, g: &Cube) -> Vec<Cube> {
    let mut out = Vec::new();
    if g.lo.x >= a.hi.x || g.hi.x <= a.lo.x || g.lo.y >= a.hi.y || g.hi.y <= a.lo.y || g.lo.z >= a.hi.z || g.hi.z <= a.lo.z {
        out.push(*a);
        return out;
    }
    let (y0, y1) = (more(a.lo.y, g.lo.y), less(a.hi.y, g.hi.y));
    if g.lo.y > a.lo.y {
        out.push(cube(a.lo, p(a.hi.x, g.lo.y, a.hi.z)));
    }
    if g.hi.y < a.hi.y {
        out.push(cube(p(a.lo.x, g.hi.y, a.lo.z), a.hi));
    }
    if g.lo.x > a.lo.x {
        out.push(cube(p(a.lo.x, y0, a.lo.z), p(g.lo.x, y1, a.hi.z)));
    }
    if g.hi.x < a.hi.x {
        out.push(cube(p(g.hi.x, y0, a.lo.z), p(a.hi.x, y1, a.hi.z)));
    }
    let (x0, x1) = (more(a.lo.x, g.lo.x), less(a.hi.x, g.hi.x));
    if g.lo.z > a.lo.z {
        out.push(cube(p(x0, y0, a.lo.z), p(x1, y1, g.lo.z)));
    }
    if g.hi.z < a.hi.z {
        out.push(cube(p(x0, y0, g.hi.z), p(x1, y1, a.hi.z)));
    }
    out
}
