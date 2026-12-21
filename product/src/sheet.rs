//! A drawing for the shop: one A3 sheet for each part, as SVG, drawn from the same solid that `brep` writes as STEP.
//! It has a plan seen from above, with what is hidden dashed; sections cut through the solid; a table of every round
//! hole and boss, and of every block or pedestal, by its place in the shop's frame; the shop's notes; and a title block.
//! The STEP model governs: the sheet says what the model can't, and where the model's figures come from.

use crate::brep::{union, Body, Seg};
use crate::pack::fixed;

const INK: &str = "#211b18";
const MUTED: &str = "#675d55";
const FLAG: &str = "#c8351b";
const FONT: &str = "Atkinson Hyperlegible Next";

/// A number for the sheet: to 0.01 mm, without trailing noughts.
pub fn num(v: f64) -> String {
    let mut s = fixed(v, 2);
    if s.contains(".") {
        while s.ends_with("0") {
            s.pop();
        }
        if s.ends_with(".") {
            s.pop();
        }
    }
    if s.as_str() == "-0" {
        return String::from("0");
    }
    s
}

fn esc(s: &str) -> String {
    s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
}

/// The sheet as it is drawn, in millimetres on the paper, from its top left corner.
pub struct Paper {
    parts: Vec<String>,
}

impl Paper {
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, class: &str) {
        self.parts.push(format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" class=\"{}\"/>", fixed(x0, 3), fixed(y0, 3), fixed(x1, 3), fixed(y1, 3), class));
    }

    fn text(&mut self, x: f64, y: f64, size: f64, anchor: &str, weight: u32, colour: &str, words: &str) {
        self.parts.push(format!(
            "<text x=\"{}\" y=\"{}\" font-size=\"{}\" text-anchor=\"{}\" font-weight=\"{}\" fill=\"{}\">{}</text>",
            fixed(x, 3), fixed(y, 3), fixed(size, 2), anchor, weight, colour, esc(words)
        ));
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, class: &str) {
        self.parts.push(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" class=\"{}\"/>", fixed(x, 3), fixed(y, 3), fixed(w, 3), fixed(h, 3), class));
    }

    fn path(&mut self, d: &str, class: &str) {
        self.parts.push(format!("<path d=\"{}\" class=\"{}\"/>", d, class));
    }
}

/// Where a view sits on the paper: the paper's point for the shop's (0, 0), and the scale.
#[derive(Clone, Copy)]
struct View {
    ox: f64,
    oy: f64,
    k: f64,
}

impl View {
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        (self.ox + x * self.k, self.oy - y * self.k)
    }
}

/// One piece of an outline as a path's command, from where the path is.
fn piece(v: &View, s: &Seg) -> String {
    let (bx, by) = v.at(s.b.0, s.b.1);
    if s.arc {
        let mut t = (s.b.1 - s.c.1).atan2(s.b.0 - s.c.0) - (s.a.1 - s.c.1).atan2(s.a.0 - s.c.0);
        while t <= 0.0 {
            t += 2.0 * std::f64::consts::PI;
        }
        let large = if t > std::f64::consts::PI { 1 } else { 0 };
        // Anticlockwise in the shop's frame is clockwise on paper, where y runs down: sweep flag 0.
        format!("A {} {} 0 {} 0 {} {}", fixed(s.r * v.k, 3), fixed(s.r * v.k, 3), large, fixed(bx, 3), fixed(by, 3))
    } else {
        format!("L {} {}", fixed(bx, 3), fixed(by, 3))
    }
}

fn solid_at(body: &Body, q: (f64, f64), z: f64) -> bool {
    let mut odd = false;
    for pr in &body.prisms {
        if pr.z0 < z && z < pr.z1 && crate::brep::inside(&pr.segs, q) {
            odd = !odd;
        }
    }
    odd
}

fn levels(body: &Body) -> Vec<f64> {
    let mut zs: Vec<f64> = Vec::new();
    for pr in &body.prisms {
        for z in vec![pr.z0, pr.z1] {
            if !zs.iter().any(|v| (v - z).abs() < 1.0e-6) {
                zs.push(z);
            }
        }
    }
    let mut k = 1;
    while k < zs.len() {
        let mut j = k;
        while j > 0 && zs[j - 1] > zs[j] {
            let t = zs[j - 1];
            zs[j - 1] = zs[j];
            zs[j] = t;
            j -= 1;
        }
        k += 1;
    }
    zs
}

/// Whether there is solid over a point anywhere above height `z`.
fn covered(body: &Body, zs: &Vec<f64>, q: (f64, f64), z: f64) -> bool {
    let mut k = 0;
    while k + 1 < zs.len() {
        let m = (zs[k] + zs[k + 1]) / 2.0;
        if m > z + 1.0e-6 && solid_at(body, q, m) {
            return true;
        }
        k += 1;
    }
    false
}

/// The plan, seen from above: each piece of each outline, drawn full where it can be seen and dashed where solid above
/// hides it.
fn plan(paper: &mut Paper, body: &Body, v: &View) {
    let zs = levels(body);
    for pr in &body.prisms {
        // A piece is drawn by itself, so it can be dashed or not.
        for s in &pr.segs {
            let (m, d) = middle(s);
            let e = 0.05;
            let l = (m.0 - d.1 * e, m.1 + d.0 * e);
            let r = (m.0 + d.1 * e, m.1 - d.0 * e);
            let hidden = covered(body, &zs, l, pr.z1) && covered(body, &zs, r, pr.z1);
            let (ax, ay) = v.at(s.a.0, s.a.1);
            paper.path(&format!("M {} {} {}", fixed(ax, 3), fixed(ay, 3), piece(v, s)), if hidden { "hidden" } else { "edge" });
        }
    }
}

fn middle(s: &Seg) -> ((f64, f64), (f64, f64)) {
    if s.arc {
        let a0 = (s.a.1 - s.c.1).atan2(s.a.0 - s.c.0);
        let mut t = (s.b.1 - s.c.1).atan2(s.b.0 - s.c.0) - a0;
        while t <= 0.0 {
            t += 2.0 * std::f64::consts::PI;
        }
        let u = a0 + t / 2.0;
        ((s.c.0 + s.r * u.cos(), s.c.1 + s.r * u.sin()), (-u.sin(), u.cos()))
    } else {
        let (dx, dy) = (s.b.0 - s.a.0, s.b.1 - s.a.1);
        let l = (dx * dx + dy * dy).sqrt();
        (((s.a.0 + s.b.0) / 2.0, (s.a.1 + s.b.1) / 2.0), (dx / l, dy / l))
    }
}

/// Where an outline crosses a line across the plan: along X at Y = `c` (`along_x`), or along Y at X = `c`.
fn crossings(segs: &Vec<Seg>, c: f64, along_x: bool) -> Vec<f64> {
    let mut out = Vec::new();
    // Ask in the frame where the line runs along the first axis.
    let flip = |q: (f64, f64)| if along_x { q } else { (q.1, q.0) };
    let c = c + 1.234567e-7;
    for s in segs {
        let (a, b, cc) = (flip(s.a), flip(s.b), flip(s.c));
        if s.arc {
            let dy = c - cc.1;
            if dy.abs() < s.r {
                let dx = (s.r * s.r - dy * dy).sqrt();
                for x in vec![cc.0 - dx, cc.0 + dx] {
                    // On the arc, which goes anticlockwise in the shop's frame from a to b.
                    let (px, py) = if along_x { (x, c) } else { (c, x) };
                    let a0 = (s.a.1 - s.c.1).atan2(s.a.0 - s.c.0);
                    let mut t = (s.b.1 - s.c.1).atan2(s.b.0 - s.c.0) - a0;
                    while t <= 0.0 {
                        t += 2.0 * std::f64::consts::PI;
                    }
                    let mut u = (py - s.c.1).atan2(px - s.c.0) - a0;
                    while u < 0.0 {
                        u += 2.0 * std::f64::consts::PI;
                    }
                    if u < t {
                        out.push(x);
                    }
                }
            }
        } else if (a.1 > c) != (b.1 > c) {
            out.push(a.0 + (c - a.1) / (b.1 - a.1) * (b.0 - a.0));
        }
    }
    out
}

fn sorted(mut v: Vec<f64>) -> Vec<f64> {
    let mut k = 1;
    while k < v.len() {
        let mut j = k;
        while j > 0 && v[j - 1] > v[j] {
            let t = v[j - 1];
            v[j - 1] = v[j];
            v[j] = t;
            j -= 1;
        }
        k += 1;
    }
    v
}

/// A section: the solid cut along X at Y = `c` (`along_x`) or along Y at X = `c`, as rectangles (along, Z) of what is
/// cut, with the bores taken out where the cut goes through them.
fn section(body: &Body, c: f64, along_x: bool, window: Option<(f64, f64, f64, f64)>) -> Result<Vec<Vec<Seg>>, String> {
    let zs = levels(body);
    let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut k = 0;
    while k + 1 < zs.len() {
        let (z0, z1) = (zs[k], zs[k + 1]);
        let m = (z0 + z1) / 2.0;
        let mut xs = Vec::new();
        for pr in &body.prisms {
            if pr.z0 < m && m < pr.z1 {
                for x in crossings(&pr.segs, c, along_x) {
                    xs.push(x);
                }
            }
        }
        let xs = sorted(xs);
        let mut i = 0;
        while i + 1 < xs.len() {
            if xs[i + 1] - xs[i] > 1.0e-6 {
                rects.push((xs[i], z0, xs[i + 1], z1));
            }
            i += 2;
        }
        k += 1;
    }
    // The bores that the cut goes through.
    for b in &body.bores {
        let (across, cut_along) = if along_x { (b.at.1, b.out.0) } else { (b.at.0, b.out.1) };
        if cut_along.abs() < 0.5 || (across - c).abs() >= b.r {
            continue;
        }
        let half = (b.r * b.r - (across - c) * (across - c)).sqrt();
        let face = if along_x { b.at.0 } else { b.at.1 };
        // From the outside face inwards, through the wall: as far as the solid goes.
        let (lo, hi) = if cut_along > 0.0 { (face - 50.0, face) } else { (face, face + 50.0) };
        let hole = (lo, b.at.2 - half, hi, b.at.2 + half);
        let mut next = Vec::new();
        for r in &rects {
            if r.2 <= hole.0 || r.0 >= hole.2 || r.3 <= hole.1 || r.1 >= hole.3 {
                next.push(*r);
                continue;
            }
            if r.0 < hole.0 {
                next.push((r.0, r.1, hole.0, r.3));
            }
            if r.2 > hole.2 {
                next.push((hole.2, r.1, r.2, r.3));
            }
            let (x0, x1) = (if r.0 > hole.0 { r.0 } else { hole.0 }, if r.2 < hole.2 { r.2 } else { hole.2 });
            if r.1 < hole.1 {
                next.push((x0, r.1, x1, hole.1));
            }
            if r.3 > hole.3 {
                next.push((x0, hole.3, x1, r.3));
            }
        }
        rects = next;
    }
    if let Some((a0, z0, a1, z1)) = window {
        let mut next = Vec::new();
        for r in &rects {
            let c = (if r.0 > a0 { r.0 } else { a0 }, if r.1 > z0 { r.1 } else { z0 }, if r.2 < a1 { r.2 } else { a1 }, if r.3 < z1 { r.3 } else { z1 });
            if c.2 - c.0 > 1.0e-6 && c.3 - c.1 > 1.0e-6 {
                next.push(c);
            }
        }
        rects = next;
    }
    union(&rects)
}

fn outline_path(v: &View, segs: &Vec<Seg>) -> String {
    let (ax, ay) = v.at(segs[0].a.0, segs[0].a.1);
    let mut d = format!("M {} {}", fixed(ax, 3), fixed(ay, 3));
    for s in segs {
        d.push(' ');
        d.push_str(&piece(v, s));
    }
    d.push_str(" Z");
    d
}

/// A row of a table, and whether a figure in it is still to be confirmed.
pub struct Row {
    pub cells: Vec<String>,
    pub flag: bool,
}

/// What goes on a sheet besides the solid.
pub struct Sheet {
    pub title: String,
    pub part: String,
    pub file: String,
    pub sheet: String,
    pub cuts: Vec<(String, bool, f64)>,
    /// Details: a name, the cut as for a section, the window (along from, Z from, along to, Z to), the scale, and what
    /// it shows.
    pub details: Vec<(String, bool, f64, (f64, f64, f64, f64), f64, String)>,
    pub holes: Vec<Row>,
    pub hole_head: Vec<String>,
    pub blocks: Vec<Row>,
    pub block_head: Vec<String>,
    pub block_title: String,
    pub notes: Vec<String>,
    pub fields: Vec<(String, String)>,
    pub labels: Vec<(String, f64, f64)>,
}

/// Words broken into lines of at most `width` letters.
fn wrap(words: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut now = String::new();
    for w in words.split(" ") {
        if now.len() + w.len() + 1 > width && !now.is_empty() {
            lines.push(now.clone());
            now = String::new();
        }
        if !now.is_empty() {
            now.push(' ');
        }
        now.push_str(w);
    }
    if !now.is_empty() {
        lines.push(now);
    }
    lines
}

fn table(paper: &mut Paper, x: f64, y: f64, title: &str, head: &Vec<String>, widths: &Vec<f64>, rows: &Vec<Row>, size: f64) -> f64 {
    let row_h = size * 1.45;
    paper.text(x, y, size * 1.2, "start", 700, INK, title);
    let mut yy = y + row_h * 1.2;
    let mut total = 0.0;
    for w in widths {
        total += *w;
    }
    let mut cx = x;
    let mut k = 0;
    while k < head.len() {
        paper.text(cx + 0.8, yy, size, "start", 700, INK, &head[k]);
        cx += widths[k];
        k += 1;
    }
    paper.line(x, yy + row_h * 0.35, x + total, yy + row_h * 0.35, "thin");
    for r in rows {
        yy += row_h;
        let mut cx = x;
        let mut k = 0;
        while k < r.cells.len() && k < widths.len() {
            let colour = if r.flag && k + 1 == r.cells.len() { FLAG } else { INK };
            paper.text(cx + 0.8, yy, size, "start", 400, colour, &r.cells[k]);
            cx += widths[k];
            k += 1;
        }
    }
    yy + row_h * 0.6
}

/// The heights of a section, written down its left side, each with a short leader to its level.
fn heights(paper: &mut Paper, v: &View, zs: &Vec<f64>, x: f64, size: f64) {
    let mut last = -1.0e9;
    let mut k = zs.len();
    while k > 0 {
        k -= 1;
        let z = &zs[k];
        let (_, py) = v.at(0.0, *z);
        let mut ty = py + size * 0.35;
        if ty < last + size * 1.15 {
            ty = last + size * 1.15;
        }
        last = ty;
        paper.line(x - 1.0, py, x + 2.0, py, "thin");
        paper.line(x - 1.0, py, x - 3.0, ty - size * 0.35, "thin");
        paper.text(x - 3.5, ty, size, "end", 400, INK, &format!("Z {}", num(*z)));
    }
}

/// The sheet, as an SVG document 420 by 297 mm.
pub fn draw(body: &Body, s: &Sheet) -> Result<String, String> {
    let mut paper = Paper { parts: Vec::new() };
    // The part's extent.
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for pr in &body.prisms {
        for sg in &pr.segs {
            for q in vec![sg.a, sg.b] {
                x0 = if q.0 < x0 { q.0 } else { x0 };
                y0 = if q.1 < y0 { q.1 } else { y0 };
                x1 = if q.0 > x1 { q.0 } else { x1 };
                y1 = if q.1 > y1 { q.1 } else { y1 };
            }
        }
    }
    let zs = levels(body);
    let (zlo, zhi) = (zs[0], zs[zs.len() - 1]);
    let k = 0.5;
    // The border and the frame.
    paper.rect(8.0, 8.0, 404.0, 281.0, "frame");
    // The plan, from above.
    let plan_view = View { ox: 40.0 - x0 * k, oy: 40.0 + y1 * k, k };
    paper.text(40.0, 22.0, 4.2, "start", 700, INK, &format!("{}: plan, seen from above", s.title));
    paper.text(40.0, 27.5, 2.6, "start", 400, MUTED, "Scale 1:2. Hidden edges dashed. Datum A: X = 0, datum B: Y = 0, datum C: Z = 0, as the STEP model has them.");
    plan(&mut paper, body, &plan_view);
    for (label, x, y) in &s.labels {
        let (px, py) = plan_view.at(*x, *y);
        paper.text(px, py + 0.9, 2.2, "middle", 700, FLAG, label);
    }
    // Overall sizes, and the datums.
    let (px0, py0) = plan_view.at(x0, y0);
    let (px1, py1) = plan_view.at(x1, y1);
    paper.line(px0, py1 - 7.0, px1, py1 - 7.0, "dim");
    paper.line(px0, py1 - 9.0, px0, py1 - 1.0, "thin");
    paper.line(px1, py1 - 9.0, px1, py1 - 1.0, "thin");
    paper.text((px0 + px1) / 2.0 + 12.0, py1 - 8.0, 2.6, "middle", 400, INK, &num(x1 - x0));
    paper.line(px0 - 9.0, py0, px0 - 9.0, py1, "dim");
    paper.line(px0 - 11.0, py0, px0 - 1.0, py0, "thin");
    paper.line(px0 - 11.0, py1, px0 - 1.0, py1, "thin");
    paper.text(px0 - 10.0, (py0 + py1) / 2.0 + 12.0, 2.6, "end", 400, INK, &num(y1 - y0));
    paper.text(px0 - 1.5, (py0 + py1) / 2.0 - 12.0, 3.0, "end", 700, INK, "A");
    paper.text((px0 + px1) / 2.0 - 12.0, py0 + 4.5, 3.0, "middle", 700, INK, "B");
    // The sections.
    let mut sy = py0 + 22.0;
    let mut sx = 40.0;
    for (name, along_x, c) in &s.cuts {
        let loops = section(body, *c, *along_x, None)?;
        let (lo, hi) = if *along_x { (x0, x1) } else { (y0, y1) };
        let v = View { ox: sx - lo * k, oy: sy + zhi * k, k };
        if sx + (hi - lo) * k > 230.0 {
            sx = 40.0;
            sy += (zhi - zlo) * k + 24.0;
        }
        let v = View { ox: sx - lo * k, oy: sy + zhi * k, k: v.k };
        let mut d = String::new();
        for l in &loops {
            d.push_str(&outline_path(&v, l));
            d.push(' ');
        }
        paper.path(&d, "cut");
        paper.text(sx, sy - 4.0, 3.2, "start", 700, INK, &format!("Section {}", name));
        paper.text(sx + 22.0, sy - 4.0, 2.4, "start", 400, MUTED, &format!("cut along {} at {} = {}, seen from {}; the cut face only; scale 1:2", if *along_x { "X" } else { "Y" }, if *along_x { "Y" } else { "X" }, num(*c), if *along_x { "the front" } else { "the right" }));
        let mut used: Vec<f64> = Vec::new();
        for l in &loops {
            for sg in l {
                for z in vec![sg.a.1, sg.b.1] {
                    if !used.iter().any(|u| (u - z).abs() < 1.0e-6) {
                        used.push(z);
                    }
                }
            }
        }
        heights(&mut paper, &v, &sorted(used), sx - 2.0, 2.2);
        // Where the cut lies on the plan.
        if *along_x {
            let (ax, ay) = plan_view.at(x0 - 4.0, *c);
            let (bx, _) = plan_view.at(x1 + 4.0, *c);
            paper.line(ax, ay, bx, ay, "cutline");
            paper.text(ax - 1.0, ay + 1.0, 3.0, "end", 700, INK, name);
            paper.text(bx + 1.0, ay + 1.0, 3.0, "start", 700, INK, name);
        } else {
            let (ax, ay) = plan_view.at(*c, y0 - 4.0);
            let (_, by) = plan_view.at(*c, y1 + 4.0);
            paper.line(ax, ay, ax, by, "cutline");
            paper.text(ax, ay + 4.0, 3.0, "middle", 700, INK, name);
            paper.text(ax, by - 1.5, 3.0, "middle", 700, INK, name);
        }
        sx += (hi - lo) * k + 30.0;
    }
    // The details, at a larger scale, under the sections.
    for (name, along_x, c, w, scale, what) in &s.details {
        let (a0, z0, a1, z1) = *w;
        if sx + (a1 - a0) * scale > 230.0 {
            sx = 40.0;
            sy += (zhi - zlo) * k + 24.0;
        }
        let top = sy;
        let v = View { ox: sx - a0 * scale, oy: top + z1 * scale, k: *scale };
        let loops = section(body, *c, *along_x, Some(*w))?;
        let mut d = String::new();
        for l in &loops {
            d.push_str(&outline_path(&v, l));
            d.push(' ');
        }
        paper.path(&d, "cut");
        paper.text(sx, top - 4.0, 3.2, "start", 700, INK, &format!("Detail {}", name));
        paper.text(sx + 18.0, top - 6.4, 2.4, "start", 400, MUTED, what);
        paper.text(sx + 18.0, top - 3.2, 2.4, "start", 400, MUTED, &format!("cut along {} at {} = {}; scale {}:1", if *along_x { "X" } else { "Y" }, if *along_x { "Y" } else { "X" }, num(*c), num(*scale)));
        let mut used: Vec<f64> = Vec::new();
        for l in &loops {
            for sg in l {
                for z in vec![sg.a.1, sg.b.1] {
                    if z > z0 + 1.0e-6 && z < z1 - 1.0e-6 && !used.iter().any(|u| (u - z).abs() < 1.0e-6) {
                        used.push(z);
                    }
                }
            }
        }
        heights(&mut paper, &v, &sorted(used), sx - 2.0, 2.4);
        // Its widths, along the bottom: each place where the outline turns, from the left.
        let mut xs: Vec<f64> = Vec::new();
        for l in &loops {
            for sg in l {
                for x in vec![sg.a.0, sg.b.0] {
                    if x > a0 + 1.0e-6 && x < a1 - 1.0e-6 && !xs.iter().any(|u| (u - x).abs() < 1.0e-6) {
                        xs.push(x);
                    }
                }
            }
        }
        let xs = sorted(xs);
        let (_, base_y) = v.at(0.0, z0);
        let mut last = -1.0e9;
        for x in &xs {
            let (px, _) = v.at(*x, 0.0);
            let mut tx = px;
            if tx < last + 11.0 {
                tx = last + 11.0;
            }
            last = tx;
            paper.line(px, base_y + 1.0, px, base_y + 3.0, "thin");
            paper.line(px, base_y + 3.0, tx, base_y + 5.0, "thin");
            paper.text(tx, base_y + 7.5, 2.2, "middle", 400, INK, &format!("{} {}", if *along_x { "X" } else { "Y" }, num(*x)));
        }
        sx += (a1 - a0) * scale + 30.0;
    }
    // The tables, on the right.
    let widths_h = vec![8.0, 44.0, 13.0, 13.0, 13.0, 12.0, 11.0, 57.0];
    let mut ty = table(&mut paper, 236.0, 20.0, "Holes and bosses", &s.hole_head, &widths_h, &s.holes, 2.3);
    let widths_b = vec![8.0, 20.0, 20.0, 20.0, 20.0, 15.0, 68.0];
    ty = table(&mut paper, 236.0, ty + 6.0, &s.block_title, &s.block_head, &widths_b, &s.blocks, 2.3);
    // The notes: under the tables if they fit above the title block, else under the sections.
    let mut lines: Vec<(usize, String, bool, bool)> = Vec::new();
    let mut n = 1;
    for note in &s.notes {
        let mut first = true;
        for l in &wrap(note, 120) {
            lines.push((n, l.clone(), first, note.contains("confirm")));
            first = false;
        }
        n += 1;
    }
    let need = 4.6 + lines.len() as f64 * 3.25;
    let (nx, mut ny) = if ty + 6.0 + need < 238.0 { (236.0, ty + 6.0) } else { (20.0, sy + (zhi - zlo) * k + 14.0) };
    if ny + need > 286.0 {
        return Err(format!("the notes on the {} sheet run off the paper, to {} mm", s.part, num(ny + need)));
    }
    paper.text(nx, ny, 3.2, "start", 700, INK, "Notes");
    ny += 4.6;
    for (n, l, first, flag) in &lines {
        if *first {
            paper.text(nx, ny, 2.4, "start", 700, INK, &format!("{}.", n));
        }
        paper.text(nx + 5.0, ny, 2.4, "start", 400, if *flag { FLAG } else { INK }, l);
        ny += 3.25;
    }
    if ty > 238.0 {
        return Err(format!("the tables on the {} sheet run into the title block, to {} mm", s.part, num(ty)));
    }
    // The title block.
    let (bx, by, bw, bh) = (236.0, 241.0, 176.0, 48.0);
    paper.rect(bx, by, bw, bh, "frame");
    paper.text(bx + 3.0, by + 8.0, 5.0, "start", 700, INK, &s.title);
    paper.text(bx + bw - 3.0, by + 8.0, 2.6, "end", 400, MUTED, &format!("Sheet {}", s.sheet));
    let mut fy = by + 14.0;
    let mut col = 0;
    for (key, value) in &s.fields {
        let fx = bx + 3.0 + if col == 0 { 0.0 } else { 88.0 };
        paper.text(fx, fy, 2.1, "start", 700, MUTED, key);
        paper.text(fx + 22.0, fy, 2.3, "start", 400, INK, value);
        if col == 1 {
            fy += 4.6;
        }
        col = 1 - col;
    }
    let mut svg = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"420mm\" height=\"297mm\" viewBox=\"0 0 420 297\">\n");
    svg.push_str(&format!(
        "<style>\n@font-face {{ font-family: \"{}\"; src: url(\"fonts/AtkinsonHyperlegibleNext.ttf\") format(\"truetype\"); font-weight: 200 800; }}\ntext {{ font-family: \"{}\", sans-serif; }}\n.frame {{ fill: none; stroke: {}; stroke-width: 0.5; }}\n.edge {{ fill: none; stroke: {}; stroke-width: 0.35; stroke-linecap: round; }}\n.hidden {{ fill: none; stroke: {}; stroke-width: 0.18; stroke-dasharray: 1.2 0.8; }}\n.thin {{ stroke: {}; stroke-width: 0.13; }}\n.dim {{ stroke: {}; stroke-width: 0.18; marker-start: url(#arrow); marker-end: url(#arrow); }}\n.cutline {{ stroke: {}; stroke-width: 0.25; stroke-dasharray: 4 1 1 1; }}\n.cut {{ fill: url(#hatch); fill-rule: evenodd; stroke: {}; stroke-width: 0.35; }}\n</style>\n",
        FONT, FONT, INK, INK, MUTED, INK, INK, INK, INK
    ));
    svg.push_str(&format!(
        "<defs>\n<pattern id=\"hatch\" width=\"1.4\" height=\"1.4\" patternUnits=\"userSpaceOnUse\" patternTransform=\"rotate(45)\"><line x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1.4\" stroke=\"{}\" stroke-width=\"0.15\"/></pattern>\n<marker id=\"arrow\" viewBox=\"0 0 6 6\" refX=\"3\" refY=\"3\" markerWidth=\"6\" markerHeight=\"6\" markerUnits=\"userSpaceOnUse\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 6 3 L 0 6 z\" fill=\"{}\" transform=\"scale(0.5) translate(3 3)\"/></marker>\n</defs>\n",
        INK, INK
    ));
    svg.push_str("<rect width=\"420\" height=\"297\" fill=\"#ffffff\"/>\n");
    for part in &paper.parts {
        svg.push_str(part);
        svg.push('\n');
    }
    svg.push_str("</svg>\n");
    Ok(svg)
}
