//! Draws the board's layers as pictures from the pieces of its Gerber files, with smooth edges, and works out from them
//! what its two faces look like: colour, roughness, metal, coat and slope.

use crate::gerber::Piece;

pub struct Sheet {
    pub w: usize,
    pub h: usize,
    /// Pixels to a millimetre.
    pub fine: f64,
    pub cover: Vec<u8>,
}

impl Sheet {
    pub fn new(w: usize, h: usize, fine: f64) -> Sheet {
        Sheet { w, h, fine, cover: vec![0; w * h] }
    }

    fn mark(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, off: &dyn Fn(f64, f64) -> f64) {
        let clip = |v: f64, most: usize| -> usize { if v < 0.0 { 0 } else if v > most as f64 { most } else { v as usize } };
        let (i0, i1) = (clip(x0 * self.fine - 1.0, self.w), clip(x1 * self.fine + 2.0, self.w));
        let (j0, j1) = (clip(y0 * self.fine - 1.0, self.h), clip(y1 * self.fine + 2.0, self.h));
        let mut j = j0;
        while j < j1 {
            let y = (j as f64 + 0.5) / self.fine;
            let mut i = i0;
            while i < i1 {
                let x = (i as f64 + 0.5) / self.fine;
                let c = 0.5 - off(x, y) * self.fine;
                if c > 0.0 {
                    let v = if c >= 1.0 { 255 } else { (c * 255.0) as u8 };
                    let at = j * self.w + i;
                    if v > self.cover[at] {
                        self.cover[at] = v;
                    }
                }
                i += 1;
            }
            j += 1;
        }
    }

    pub fn draw(&mut self, piece: &Piece) {
        match *piece {
            Piece::Flash { x, y, w, h, r } => self.mark(x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0, &|px, py| {
                let (qx, qy) = ((px - x).abs() - w / 2.0 + r, (py - y).abs() - h / 2.0 + r);
                let (ox, oy) = (if qx > 0.0 { qx } else { 0.0 }, if qy > 0.0 { qy } else { 0.0 });
                let inside = if qx > qy { qx } else { qy };
                (ox * ox + oy * oy).sqrt() + if inside < 0.0 { inside } else { 0.0 } - r
            }),
            Piece::Stroke { x0, y0, x1, y1, w } => {
                let r = w / 2.0;
                let (lx, hx) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
                let (ly, hy) = if y0 < y1 { (y0, y1) } else { (y1, y0) };
                let (dx, dy) = (x1 - x0, y1 - y0);
                let long = dx * dx + dy * dy;
                self.mark(lx - r, ly - r, hx + r, hy + r, &|px, py| {
                    let t = if long > 0.0 { ((px - x0) * dx + (py - y0) * dy) / long } else { 0.0 };
                    let t = if t < 0.0 { 0.0 } else if t > 1.0 { 1.0 } else { t };
                    let (ex, ey) = (px - x0 - t * dx, py - y0 - t * dy);
                    (ex * ex + ey * ey).sqrt() - r
                });
            }
        }
    }
}

/// A look of the bare board: a colour as a screen shows it, how rough and how metal it is, and its clear coat.
#[derive(Clone, Copy)]
pub struct Look {
    pub colour: [f64; 3],
    pub rough: f64,
    pub metal: f64,
    pub coat: f64,
    pub coat_rough: f64,
}

pub struct Looks {
    pub mask_copper: Look,
    pub mask_bare: Look,
    pub pad: Look,
    pub laminate: Look,
    pub ink: Look,
}

pub struct Maps {
    pub colour: Vec<u8>,
    pub surface: Vec<u8>,
    pub slope: Vec<u8>,
    pub layers: Vec<u8>,
}

fn blend(a: &Look, b: &Look, t: f64) -> Look {
    let m = |x: f64, y: f64| x + (y - x) * t;
    Look {
        colour: [m(a.colour[0], b.colour[0]), m(a.colour[1], b.colour[1]), m(a.colour[2], b.colour[2])],
        rough: m(a.rough, b.rough), metal: m(a.metal, b.metal), coat: m(a.coat, b.coat), coat_rough: m(a.coat_rough, b.coat_rough),
    }
}

/// Softens a layer by a few pixels, as the mask flows over the edge of the copper.
fn soft(v: &Vec<f32>, w: usize, h: usize, reach: usize) -> Vec<f32> {
    let mut across = vec![0.0f32; w * h];
    let n = (2 * reach + 1) as f32;
    let mut j = 0;
    while j < h {
        let row = j * w;
        let mut sum = 0.0f32;
        let mut k = 0;
        while k <= reach && k < w {
            sum += v[row + k];
            k += 1;
        }
        let mut i = 0;
        while i < w {
            across[row + i] = sum / n;
            if i + reach + 1 < w {
                sum += v[row + i + reach + 1];
            }
            if i >= reach {
                sum -= v[row + i - reach];
            }
            i += 1;
        }
        j += 1;
    }
    let mut out = vec![0.0f32; w * h];
    let mut sums = vec![0.0f32; w];
    let mut k = 0;
    while k <= reach && k < h {
        let mut i = 0;
        while i < w {
            sums[i] += across[k * w + i];
            i += 1;
        }
        k += 1;
    }
    let mut j = 0;
    while j < h {
        let mut i = 0;
        while i < w {
            out[j * w + i] = sums[i] / n;
            if j + reach + 1 < h {
                sums[i] += across[(j + reach + 1) * w + i];
            }
            if j >= reach {
                sums[i] -= across[(j - reach) * w + i];
            }
            i += 1;
        }
        j += 1;
    }
    out
}

fn byte(v: f64) -> u8 {
    let q = (v * 255.0).round();
    if q < 0.0 { 0 } else if q > 255.0 { 255 } else { q as u8 }
}

/// What one face looks like. `copper_thick` is how high the copper stands, in millimetres; `dimples` are the vias that the
/// mask covers, which sink a little.
pub fn face(copper: &Sheet, open: &Sheet, ink: Option<&Sheet>, dimples: &Vec<(f64, f64, f64)>, copper_thick: f64, looks: &Looks) -> Maps {
    let (w, h) = (copper.w, copper.h);
    let n = w * h;
    let (mut colour, mut surface, mut layers, mut slope) = (Vec::with_capacity(n * 3), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 3));
    let mut height: Vec<f32> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        let (c, o) = (copper.cover[k] as f64 / 255.0, open.cover[k] as f64 / 255.0);
        let i = match ink {
            Some(sheet) => sheet.cover[k] as f64 / 255.0 * (1.0 - o),
            None => 0.0,
        };
        let covered = blend(&looks.mask_bare, &looks.mask_copper, c);
        let bare = blend(&looks.laminate, &looks.pad, c);
        let look = blend(&blend(&covered, &bare, o), &looks.ink, i);
        colour.push(byte(look.colour[0]));
        colour.push(byte(look.colour[1]));
        colour.push(byte(look.colour[2]));
        surface.push(byte(look.rough));
        surface.push(byte(look.metal));
        surface.push(byte(look.coat));
        surface.push(byte(look.coat_rough));
        layers.push(copper.cover[k]);
        layers.push(open.cover[k]);
        layers.push(byte(i));
        layers.push(255);
        // The mask evens out about half of the step at the copper's edge, and is itself a step of 20 um at an opening.
        height.push((c * copper_thick * (0.55 + 0.45 * o) + (1.0 - o) * 0.02 + i * 0.012) as f32);
        k += 1;
    }
    for (x, y, d) in dimples {
        let r = d / 2.0;
        let reach = (r * 1.6 * copper.fine) as i64 + 1;
        let (ci, cj) = ((x * copper.fine) as i64, (y * copper.fine) as i64);
        let mut j = cj - reach;
        while j <= cj + reach {
            let mut i = ci - reach;
            while i <= ci + reach {
                if i >= 0 && j >= 0 && i < w as i64 && j < h as i64 {
                    let (dx, dy) = ((i as f64 + 0.5) / copper.fine - x, (j as f64 + 0.5) / copper.fine - y);
                    let q = (dx * dx + dy * dy) / (r * r * 1.7);
                    if q < 1.0 {
                        let at = j as usize * w + i as usize;
                        height[at] -= (0.055 * (1.0 - q) * (1.0 - q)) as f32;
                    }
                }
                i += 1;
            }
            j += 1;
        }
    }
    let reach = if copper.fine > 25.0 { 2 } else { 1 };
    let height = soft(&soft(&height, w, h, reach), w, h, reach);
    let mut j = 0;
    while j < h {
        let mut i = 0;
        while i < w {
            let (l, r) = (if i > 0 { i - 1 } else { i }, if i + 1 < w { i + 1 } else { i });
            let (u, d) = (if j > 0 { j - 1 } else { j }, if j + 1 < h { j + 1 } else { j });
            let sx = (height[j * w + r] - height[j * w + l]) as f64 * copper.fine / 2.0;
            let sy = (height[d * w + i] - height[u * w + i]) as f64 * copper.fine / 2.0;
            let long = (sx * sx + sy * sy + 1.0).sqrt();
            // The renderer counts the second channel up the picture.
            slope.push(byte(0.5 - 0.5 * sx / long));
            slope.push(byte(0.5 + 0.5 * sy / long));
            slope.push(byte(0.5 + 0.5 / long));
            i += 1;
        }
        j += 1;
    }
    Maps { colour, surface, slope, layers }
}
