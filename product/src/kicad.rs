//! The board for KiCad, with a real part's 3D model on each land, the board as thick as the design says, and the holes
//! that hold it down. Each model is placed by matching the pads of KiCad's own footprint for it onto the land's pads.

use crate::files::{mm, Files};
use device::amount::round;
use drawing::design::Design;

/// A pad of a KiCad footprint, in millimetres with y down the page.
pub struct Pad {
    pub name: String,
    pub x: f64,
    pub y: f64,
}

/// The pads of a KiCad footprint file, leaving out holes with no copper.
pub fn pads(text: &str) -> Vec<Pad> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut from = 0;
    while from < text.len() {
        let at = match text[from..].find("(pad ") {
            Some(at) => from + at,
            None => break,
        };
        // The pad's whole expression, to its closing bracket.
        let mut depth = 0;
        let mut end = at;
        while end < bytes.len() {
            if bytes[end] == b'(' {
                depth += 1;
            } else if bytes[end] == b')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            end += 1;
        }
        let block = &text[at..end];
        from = end;
        if block.contains("np_thru_hole") {
            continue;
        }
        let name = match block.find('"') {
            Some(q) => match block[q + 1..].find('"') {
                Some(r) => String::from(&block[q + 1..q + 1 + r]),
                None => continue,
            },
            None => continue,
        };
        let place = match block.find("(at ") {
            Some(a) => &block[a + 4..],
            None => continue,
        };
        let mut numbers = Vec::new();
        for word in place.split_whitespace() {
            let clean = word.trim_end_matches(')');
            match clean.parse::<f64>() {
                Ok(v) => numbers.push(v),
                Err(_) => break,
            }
            if word.ends_with(')') || numbers.len() == 3 {
                break;
            }
        }
        if numbers.len() >= 2 {
            out.push(Pad { name, x: numbers[0], y: numbers[1] });
        }
    }
    out
}

/// How a KiCad footprint lies on a land: turned by quarter turns, then moved, both with y down the page.
#[derive(Clone, Copy)]
pub struct Fit {
    pub turns: u8,
    pub dx: f64,
    pub dy: f64,
    /// The farthest that any of the land's pads lies from the nearest of KiCad's.
    pub worst: f64,
    /// How many of the land's pads land on a KiCad pad of the same name.
    pub names: usize,
    /// How many of the land's pads have the middle of their KiCad pad off them: then the model's lead would stand off the
    /// copper that the part is soldered to. Two lands for one package can put their pads' middles apart (IPC's 2512 and
    /// Vishay's, by 0.55 mm), and still both under the part's ends.
    pub off: usize,
}

const TURNS: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];

fn nearest(x: f64, y: f64, theirs: &Vec<(String, f64, f64)>) -> (usize, f64) {
    let (mut best, mut d) = (0, f64::MAX);
    let mut k = 0;
    while k < theirs.len() {
        let (dx, dy) = (theirs[k].1 - x, theirs[k].2 - y);
        let here = (dx * dx + dy * dy).sqrt();
        if here < d {
            best = k;
            d = here;
        }
        k += 1;
    }
    (best, d)
}

/// Finds the turn and the shift that lay KiCad's pads best on the land's: the least worst distance, and then the most
/// pads with the same name. The shift is the mean of each pad's own, once each pad has found its partner.
pub fn fit(ours: &Vec<(String, f64, f64, f64, f64)>, theirs: &Vec<Pad>) -> Option<Fit> {
    if ours.len() == 0 || theirs.len() == 0 {
        return None;
    }
    let mut best: Option<Fit> = None;
    let mut r = 0;
    while r < 4 {
        let (c, s) = TURNS[r];
        let mut turned = Vec::new();
        for pad in theirs {
            turned.push((pad.name.clone(), c * pad.x - s * pad.y, s * pad.x + c * pad.y));
        }
        let mut j = 0;
        while j < turned.len() {
            let (mut dx, mut dy) = (ours[0].1 - turned[j].1, ours[0].2 - turned[j].2);
            // Twice: once from the anchor, once from the mean of every pair.
            let mut pass = 0;
            let (mut worst, mut names) = (0.0, 0);
            while pass < 2 {
                let (mut sx, mut sy) = (0.0, 0.0);
                worst = 0.0;
                names = 0;
                for pad in ours {
                    let (k, d) = nearest(pad.1 - dx, pad.2 - dy, &turned);
                    sx += pad.1 - (turned[k].1 + dx);
                    sy += pad.2 - (turned[k].2 + dy);
                    worst = if d > worst { d } else { worst };
                    if turned[k].0.as_str() == pad.0.as_str() {
                        names += 1;
                    }
                }
                if pass == 0 {
                    dx += sx / ours.len() as f64;
                    dy += sy / ours.len() as f64;
                }
                pass += 1;
            }
            let mut off = 0;
            for pad in ours {
                let (k, _) = nearest(pad.1 - dx, pad.2 - dy, &turned);
                let (ox, oy) = (turned[k].1 + dx - pad.1, turned[k].2 + dy - pad.2);
                if ox.abs() > pad.3 / 2.0 || oy.abs() > pad.4 / 2.0 {
                    off += 1;
                }
            }
            let here = Fit { turns: r as u8, dx, dy, worst, names, off };
            best = match best {
                None => Some(here),
                Some(old) => {
                    let (a, b) = ((here.worst * 100.0).round(), (old.worst * 100.0).round());
                    if a < b || (a == b && here.names > old.names) { Some(here) } else { Some(old) }
                }
            };
            j += 1;
        }
        r += 1;
    }
    best
}

/// The land's pads, in millimetres with y down the page.
pub fn land_pads(design: &Design, footprint: usize) -> Vec<(String, f64, f64, f64, f64)> {
    let mut out = Vec::new();
    for pad in &design.footprints[footprint].pads {
        out.push((pad.pin.clone(), pad.x as f64 / 1.0e6, pad.y as f64 / 1.0e6, pad.w as f64 / 1.0e6, pad.h as f64 / 1.0e6));
    }
    out
}

/// What one part's model is and how it lies.
pub struct Model {
    pub part: String,
    pub footprint: String,
    pub model: String,
    pub fit: Fit,
}

/// Every part's model that the catalogue names, matched onto its land.
pub fn models(files: &Files) -> Result<Vec<Model>, String> {
    let design = &files.design;
    let mut out = Vec::new();
    // Each land and footprint is matched once.
    let mut seen: Vec<(usize, String, Fit)> = Vec::new();
    for part in &design.parts {
        let footprint = match (part.footprint, &part.place) {
            (Some(f), Some(_)) => f,
            _ => continue,
        };
        let kind = files.type_of(&part.name)?;
        let file = files.part(kind)?;
        if !file.has("body.kicad.footprint") {
            continue;
        }
        let name = String::from(file.text("body.kicad.footprint")?);
        let model = String::from(file.text("body.kicad.model")?);
        let mut known = None;
        for (f, n, found) in &seen {
            if *f == footprint && n.as_str() == name.as_str() {
                known = Some(*found);
            }
        }
        let matched = match known {
            Some(fit) => fit,
            None => {
                let path = format!("{}/{}.kicad_mod", files.kicad, name);
                let text = match std::fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(_) => return Err(format!("couldn't read {}", path)),
                };
                let found = match fit(&land_pads(design, footprint), &pads(&text)) {
                    Some(found) => found,
                    None => return Err(format!("{} has no pads to match", path)),
                };
                seen.push((footprint, name.clone(), found));
                found
            }
        };
        out.push(Model { part: part.name.clone(), footprint: name, model, fit: matched });
    }
    Ok(out)
}

/// The KiCad board: the drawing crate's file with the stack made as thick as the design's board, a model in each part,
/// and a hole at each place that holds the board down.
pub fn board(files: &Files, base: &str, models: &Vec<Model>, holes: &Vec<(f64, f64)>) -> Result<String, String> {
    let thick = mm(&files.device, "box.board")?;
    let copper = mm(&files.device, "box.copper")?;
    // KiCad's stack: mask, copper, core, copper, mask. The masks are 10 um, as the drawing crate writes them.
    let core = thick - 2.0 * copper - 0.02;
    let mut text = String::from(base);
    let before = text.len();
    text = text.replace("(general (thickness 1.6)", &format!("(general (thickness {})", round(thick, 4)));
    text = text.replace("(type \"core\") (thickness 1.44)", &format!("(type \"core\") (thickness {})", round(core, 4)));
    if text.len() == before && thick != 1.6 {
        return Err(String::from("the drawing crate's KiCad file no longer has the stack this step changes"));
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    let mark = "\t(footprint \"kirchhoff:";
    loop {
        let at = match rest.find(mark) {
            Some(at) => at,
            None => break,
        };
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // This footprint runs to the first line that is a lone closing bracket at one tab.
        let end = match rest.find("\n\t)\n") {
            Some(end) => end,
            None => return Err(String::from("a footprint in the KiCad file has no end")),
        };
        let block = &rest[..end];
        let reference = match block.find("(property \"Reference\" \"") {
            Some(r) => {
                let tail = &block[r + 23..];
                match tail.find('"') {
                    Some(q) => &tail[..q],
                    None => "",
                }
            }
            None => "",
        };
        out.push_str(block);
        for model in models {
            if model.part.as_str() == reference {
                out.push_str(&format!(
                    "\n\t\t(model \"${{KICAD10_3DMODEL_DIR}}/{}\"\n\t\t\t(offset (xyz {} {} 0))\n\t\t\t(scale (xyz 1 1 1))\n\t\t\t(rotate (xyz 0 0 {}))\n\t\t)",
                    model.model, round(model.fit.dx, 4), round(-model.fit.dy, 4), -90 * model.fit.turns as i64
                ));
            }
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    // The holes, as KiCad's own mounting hole: a hole with no copper.
    let hole = mm(&files.product, "mounts.hole")?;
    let mut extra = String::new();
    let mut k = 0;
    while k < holes.len() {
        extra.push_str(&format!(
            "\t(footprint \"MountingHole:MountingHole_3.2mm_M3\"\n\t\t(layer \"F.Cu\")\n\t\t(at {} {})\n\t\t(property \"Reference\" \"H{}\" (at 0 -4 0) (layer \"F.Fab\") (effects (font (size 1 1) (thickness 0.15))))\n\t\t(property \"Value\" \"MountingHole\" (at 0 4 0) (layer \"F.Fab\") (effects (font (size 1 1) (thickness 0.15))))\n\t\t(pad \"\" np_thru_hole circle (at 0 0) (size {} {}) (drill {}) (layers \"*.Cu\" \"*.Mask\"))\n\t)\n",
            round(holes[k].0, 3), round(holes[k].1, 3), k + 1, round(hole, 3), round(hole, 3), round(hole, 3)
        ));
        k += 1;
    }
    // Before the file's last bracket.
    match out.rfind(')') {
        Some(last) => {
            let mut done = String::from(&out[..last]);
            done.push_str(&extra);
            done.push_str(&out[last..]);
            Ok(done)
        }
        None => Err(String::from("the KiCad file has no end")),
    }
}
