//! Solder: what the paste and the wave leave on each pad. It climbs the part's metal and thins out to the pad's edge.

use shape::family::Contact;
use shape::geom::{add, cross, p, sub, unit, P};
use shape::mesh::Prim;
use shape::solid::{level, less, loft, more, Frame};

/// A pad where it lies on the board, in millimetres, with its corners' radius and its hole.
#[derive(Clone)]
pub struct Pad {
    pub x: f64,
    pub z: f64,
    pub w: f64,
    pub d: f64,
    pub r: f64,
    pub drill: f64,
}

/// How far outside a rectangle a point is, 0 inside it.
fn outside(x: f64, z: f64, c: &Contact) -> f64 {
    let (dx, dz) = (more((x - c.x).abs() - c.w / 2.0, 0.0), more((z - c.z).abs() - c.d / 2.0, 0.0));
    (dx * dx + dz * dz).sqrt()
}

/// How far inside the pad's edge a point is.
fn inside(x: f64, z: f64, pad: &Pad) -> f64 {
    let r = pad.r;
    let (qx, qz) = ((x - pad.x).abs() - pad.w / 2.0 + r, (z - pad.z).abs() - pad.d / 2.0 + r);
    let (ox, oz) = (more(qx, 0.0), more(qz, 0.0));
    -((ox * ox + oz * oz).sqrt() + less(more(qx, qz), 0.0) - r)
}

/// The solder on a pad on the board's face, round the feet that stand on it, in facets of about `cell`.
pub fn face(prim: &mut Prim, pad: &Pad, feet: &Vec<Contact>, top: f64, cell: f64) {
    let (fewest, greatest) = if cell > 0.15 { (4, 10) } else { (8, 40) };
    let step = |long: f64| -> usize {
        let n = (long / cell) as usize;
        if n < fewest { fewest } else if n > greatest { greatest } else { n }
    };
    let (nx, nz) = (step(pad.w), step(pad.d));
    let high = |x: f64, z: f64| -> f64 {
        let edge = more(inside(x, z, pad), 0.0);
        // A thin skin everywhere, rounded off at the pad's edge.
        let mut h = 0.035 * (1.0 - (-edge / 0.10).exp());
        for foot in feet {
            let out = outside(x, z, foot);
            let rise = less(foot.rise * 0.62, 1.1);
            let s = out / more(out + edge, 1.0e-6);
            // Never farther from the metal than solder reaches: about as far as it climbs.
            let reach = more(rise * 1.5, 0.15);
            let s = more(s, out / reach);
            if s < 1.0 {
                h = more(h, rise * (1.0 - s) * (1.0 - s) * (1.0 - 0.35 * s));
            }
        }
        h
    };
    let at = |i: usize, j: usize| -> P {
        // Closer together at the edges, where the solder bends most.
        let ease = |k: usize, n: usize| -> f64 { -(std::f64::consts::PI * k as f64 / n as f64).cos() * 0.5 };
        let x = pad.x + pad.w * ease(i, nx);
        let z = pad.z + pad.d * ease(j, nz);
        p(x, top + high(x, z), z)
    };
    let mut grid = Vec::new();
    let mut j = 0;
    while j <= nz {
        let mut i = 0;
        while i <= nx {
            grid.push(at(i, j));
            i += 1;
        }
        j += 1;
    }
    let wide = nx + 1;
    let mut ids = Vec::new();
    let mut j = 0;
    while j <= nz {
        let mut i = 0;
        while i <= nx {
            let q = grid[j * wide + i];
            let along = sub(grid[j * wide + if i < nx { i + 1 } else { i }], grid[j * wide + if i > 0 { i - 1 } else { i }]);
            let down = sub(grid[(if j < nz { j + 1 } else { j }) * wide + i], grid[(if j > 0 { j - 1 } else { j }) * wide + i]);
            ids.push(prim.vertex(q, unit(cross(down, along))));
            i += 1;
        }
        j += 1;
    }
    let up = p(0.0, 1.0, 0.0);
    let mut j = 0;
    while j < nz {
        let mut i = 0;
        while i < nx {
            let k = j * wide + i;
            let mid = (grid[k].x + grid[k + wide + 1].x) / 2.0;
            let deep = (grid[k].z + grid[k + wide + 1].z) / 2.0;
            if inside(mid, deep, pad) > 0.0 {
                prim.triangle(ids[k], ids[k + 1], ids[k + wide + 1], up);
                prim.triangle(ids[k], ids[k + wide + 1], ids[k + wide], up);
            }
            i += 1;
        }
        j += 1;
    }
}

/// The solder of a lead through a hole: a cone that sweeps up the lead, on the board's back, where the wave touched it, and
/// a low ring on its face where it came through.
pub fn hole(prim: &mut Prim, pad: &Pad, lead: Option<&Contact>, top: f64, bottom: f64, cell: f64) {
    let thin = match lead {
        Some(c) => c.round / 2.0,
        None => 0.0,
    };
    for (y, way, rise) in [(bottom, -1.0, less(less(pad.w, pad.d) * 0.42, 1.2)), (top, 1.0, less(less(pad.w, pad.d) * 0.16, 0.45))] {
        let middle = match lead {
            Some(c) => p(c.x, 0.0, c.z),
            None => p(pad.x, 0.0, pad.z),
        };
        let (a, b) = (pad.w / 2.0 - 0.03, pad.d / 2.0 - 0.03);
        let mut levels = Vec::new();
        let steps = if cell > 0.15 { 3 } else { 9 };
        let mut k = 0;
        while k <= steps {
            let u = k as f64 / steps as f64;
            // Falls in quickly from the pad's edge, then runs up along the lead.
            let s = (1.0 - u) * (1.0 - u) * (1.0 - u * 0.4);
            let (la, lb) = (thin + (a - thin) * s, thin + (b - thin) * s);
            let corner = less(la, lb);
            let r = corner * (1.0 - s) + less(more(pad.r, 0.05), corner) * s;
            let mut one = level(rise * u, more(la, 0.001), more(lb, 0.001), more(less(r, corner), 0.0008));
            one.cu = (middle.x - pad.x) * (1.0 - s);
            one.cw = (middle.z - pad.z) * (1.0 - s);
            levels.push(one);
            k += 1;
        }
        let f = Frame { o: add(p(pad.x, 0.0, pad.z), p(0.0, y, 0.0)), u: p(1.0, 0.0, 0.0), h: p(0.0, way, 0.0), w: p(0.0, 0.0, 1.0) };
        loft(prim, &f, &levels, if cell > 0.15 { 2 } else { 5 }, false);
    }
}
