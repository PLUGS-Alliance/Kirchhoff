//! A drawing of the board, sized to read on a phone. The colours are fixed here.

use crate::design::{order, placed, turn, Design, Shape};
use crate::units::millimetres;
use board::Kind;

const INK: &str = "#211b18";
const MUTED: &str = "#675d55";
const WHITE: &str = "#ffffff";
const LINE: &str = "#e6ddd0";
const EMBER: &str = "#c8351b";
const DEEP: &str = "#a32a14";
const BRIGHT: &str = "#f04a2d";
const APRICOT: &str = "#f5a56b";

/// The fill of a kind's copper, and a colour for text on it at 4.5:1 or better.
fn colours(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Live => (EMBER, WHITE),
        Kind::Rectified => (DEEP, WHITE),
        Kind::Divided => (BRIGHT, INK),
        Kind::Neutral => (MUTED, WHITE),
        Kind::Hot => (INK, WHITE),
        Kind::Earth => (APRICOT, INK),
        Kind::Low => (LINE, INK),
        Kind::Contact => (EMBER, WHITE),
        Kind::Riding => (INK, WHITE),
        Kind::Swing => (APRICOT, INK),
        Kind::Battery => (BRIGHT, INK),
    }
}

fn mm(value: i64) -> String {
    millimetres(value)
}

fn bar(out: &mut String, x: i64, y: i64, w: i64, h: i64, fill: &str, stroke: &str) {
    out.push_str(&format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"{}/>\n",
        mm(x), mm(y), mm(w), mm(h), fill, stroke
    ));
}

fn words(out: &mut String, x: i64, y: i64, size: i64, fill: &str, anchor: &str, upright: bool, text: &str) {
    let turn = if upright { format!(" transform=\"rotate(-90 {} {})\"", mm(x), mm(y)) } else { String::new() };
    out.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\" text-anchor=\"{}\" dominant-baseline=\"central\"{}>",
        mm(x), mm(y), mm(size), fill, anchor, turn
    ));
    escape(text, out);
    out.push_str("</text>\n");
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// Draws one face's copper. The back is drawn first, with a dashed edge.
fn copper(design: &Design, back: bool, out: &mut String) {
    for copper in &design.copper {
        let (fill, _) = colours(design.kind_of(&copper.on));
        let edge = if back {
            format!(" stroke=\"{}\" stroke-width=\"0.15\" stroke-dasharray=\"0.6 0.4\"", INK)
        } else {
            match design.kind_of(&copper.on) {
                Kind::Low => format!(" stroke=\"{}\" stroke-width=\"0.1\"", MUTED),
                _ => String::new(),
            }
        };
        match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, back: on } => {
                if *on == back {
                    bar(out, *x0, *y0, *x1 - *x0, *y1 - *y0, fill, &edge);
                }
            }
            Shape::Track { x0, y0, x1, y1, width, back: on } => {
                if *on == back {
                    stroke(out, (*x0, *y0), (*x1, *y1), *width, fill);
                }
            }
            Shape::Via { x, y, size, drill } => {
                if !back {
                    disc(out, *x, *y, *size, fill, INK);
                    disc(out, *x, *y, *drill, WHITE, INK);
                }
            }
        }
    }
}

fn stroke(out: &mut String, from: (i64, i64), to: (i64, i64), width: i64, colour: &str) {
    out.push_str(&format!(
        "<path d=\"M{} {}L{} {}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>\n",
        mm(from.0), mm(from.1), mm(to.0), mm(to.1), colour, mm(width)
    ));
}

fn disc(out: &mut String, x: i64, y: i64, across: i64, fill: &str, stroke: &str) {
    out.push_str(&format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.15\"/>\n",
        mm(x), mm(y), mm(across / 2), fill, stroke
    ));
}

#[derive(Clone, Copy)]
struct Area {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

fn around(x: i64, y: i64, w: i64, h: i64) -> Area {
    Area { x0: x - w / 2, y0: y - h / 2, x1: x + w / 2, y1: y + h / 2 }
}

/// The first of these areas that meets none of the others.
fn free(wanted: &Vec<Area>, taken: &Vec<Area>) -> Option<Area> {
    for a in wanted {
        let mut fits = true;
        for b in taken {
            if a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1 {
                fits = false;
            }
        }
        if fits {
            return Some(*a);
        }
    }
    None
}

/// Names each net once, on its largest plate, and each part on its outline. A name that would hide a pad moves along.
fn labels(design: &Design, unit: i64, out: &mut String) {
    let many = design.parts.len() > 20;
    let mut taken = Vec::new();
    for part in &design.parts {
        if let (Some(place), Some(footprint)) = (&part.place, part.footprint) {
            for pad in &design.footprints[footprint].pads {
                let at = placed(pad, place);
                taken.push(around(at.x, at.y, at.w, at.h));
            }
        }
    }
    let mut net = 0;
    while net < design.nets.len() {
        let name = design.nets[net].name.as_str();
        let mut largest: i64 = 0;
        let mut best: Option<(Area, bool)> = None;
        let mut size = unit;
        let mut long = name.len() as i64 * size * 2 / 3;
        // A name that fits nowhere gets a second try at three quarters of the size.
        for attempt in 0..2 {
            if attempt == 1 {
                if best.is_some() {
                    break;
                }
                size = unit * 3 / 4;
                long = name.len() as i64 * size * 2 / 3;
            }
            for copper in &design.copper {
                if let Shape::Plate { x0, y0, x1, y1, .. } = &copper.shape {
                    let (w, h) = (*x1 - *x0, *y1 - *y0);
                    if design.net_of(&copper.on) != Some(net) || w * h <= largest {
                        continue;
                    }
                    let upright = h > w;
                    let (along, over) = if upright { (h, w) } else { (w, h) };
                    if along < long || over < size {
                        continue;
                    }
                    let (x, y) = ((*x0 + *x1) / 2, (*y0 + *y1) / 2);
                    let mut wanted = Vec::new();
                    for step in [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5] {
                        let shift = (along - long) / 2 * step / 5;
                        wanted.push(if upright { around(x, y + shift, size, long) } else { around(x + shift, y, long, size) });
                    }
                    if let Some(spot) = free(&wanted, &taken) {
                        largest = w * h;
                        best = Some((spot, upright));
                    }
                }
            }
        }
        if let Some((spot, upright)) = best {
            let (_, on) = colours(design.nets[net].kind);
            words(out, (spot.x0 + spot.x1) / 2, (spot.y0 + spot.y1) / 2, size, on, "middle", upright, name);
            taken.push(spot);
        }
        net += 1;
    }
    for copper in &design.copper {
        taken.push(match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, .. } => Area { x0: *x0, y0: *y0, x1: *x1, y1: *y1 },
            Shape::Track { x0, y0, x1, y1, width, .. } => Area {
                x0: (if x0 < x1 { *x0 } else { *x1 }) - *width / 2,
                y0: (if y0 < y1 { *y0 } else { *y1 }) - *width / 2,
                x1: (if x0 < x1 { *x1 } else { *x0 }) + *width / 2,
                y1: (if y0 < y1 { *y1 } else { *y0 }) + *width / 2,
            },
            Shape::Via { x, y, size, .. } => around(*x, *y, *size, *size),
        });
    }
    for part in &design.parts {
        let (place, footprint) = match (&part.place, part.footprint) {
            (Some(place), Some(footprint)) => (place, &design.footprints[footprint]),
            _ => continue,
        };
        // A small part gets a small name, so that most names fit.
        let unit = if footprint.pads.len() <= 3 && many { unit * 2 / 3 } else { unit };
        let (wide, high) = (part.name.len() as i64 * unit * 3 / 4, unit * 5 / 4);
        let body = match &footprint.body {
            Some((x0, y0, x1, y1)) => {
                let (ax, ay) = turn(*x0, *y0, place.turns);
                let (bx, by) = turn(*x1, *y1, place.turns);
                let ((left, right), (top, bottom)) = (order(ax, bx), order(ay, by));
                Area { x0: place.x + left, y0: place.y + top, x1: place.x + right, y1: place.y + bottom }
            }
            None => around(place.x, place.y, unit * 2, unit * 2),
        };
        let mut wanted = Vec::new();
        wanted.push(around((body.x0 + body.x1) / 2, (body.y0 + body.y1) / 2, wide, high));
        for y in [body.y0, body.y1, body.y0 - high, body.y1 + high] {
            for step in [5, 1, 2, 3, 4, 6, 7, 8, 9] {
                wanted.push(around(body.x0 + (body.x1 - body.x0) * step / 10, y, wide, high));
            }
        }
        if let Some(spot) = free(&wanted, &taken) {
            bar(out, spot.x0, spot.y0, wide, high, WHITE, "");
            words(out, (spot.x0 + spot.x1) / 2, (spot.y0 + spot.y1) / 2, unit, INK, "middle", false, &part.name);
            taken.push(spot);
        }
    }
}

/// Breaks a text into lines of about `most` characters.
fn lines(text: &str, most: usize) -> Vec<String> {
    let mut all = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        if line.len() > 0 && line.len() + 1 + word.len() > most {
            all.push(line);
            line = String::new();
        }
        if line.len() > 0 {
            line.push(' ');
        }
        line.push_str(word);
    }
    all.push(line);
    all
}

fn same(a: Kind, b: Kind) -> bool {
    crate::api::kind_name(a) == crate::api::kind_name(b)
}

pub fn draw(design: &Design, status: &str) -> String {
    let margin: i64 = 2_000_000;
    // Text is sized by the board's width, so that it stays readable when the drawing fills a phone's.
    let unit = (design.width + 2 * margin) / 40;
    let said = lines(status, 62);
    let foot = unit * 9 / 2 + unit * 3 / 2 * (said.len() as i64 + 1);
    let width = design.width + 2 * margin;
    let height = design.height + 2 * margin + foot;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-{0} -{0} {1} {2}\" font-family=\"'Atkinson Hyperlegible Next', system-ui, sans-serif\">\n",
        mm(margin), mm(width), mm(height)
    );
    bar(&mut out, -margin, -margin, width, height, WHITE, "");
    bar(&mut out, 0, 0, design.width, design.height, WHITE, &format!(" stroke=\"{}\" stroke-width=\"0.3\"", INK));
    copper(design, true, &mut out);
    copper(design, false, &mut out);
    for part in &design.parts {
        let (place, footprint) = match (&part.place, part.footprint) {
            (Some(place), Some(footprint)) => (place, &design.footprints[footprint]),
            _ => continue,
        };
        let device = &design.devices[part.device];
        for pad in &footprint.pads {
            let at = placed(pad, place);
            // An open pin stays white.
            let mut fill = WHITE;
            let mut k = 0;
            while k < device.pins.len() {
                if device.pins[k].number == pad.pin {
                    if let Some(net) = part.nets[k] {
                        fill = colours(design.nets[net].kind).0;
                    }
                }
                k += 1;
            }
            let line = if at.w < 1_000_000 || at.h < 1_000_000 { "0.08" } else { "0.15" };
            let edge = format!(" rx=\"{}\" stroke=\"{}\" stroke-width=\"{}\"", mm(pad.radius), INK, line);
            bar(&mut out, at.x - at.w / 2, at.y - at.h / 2, at.w, at.h, fill, &edge);
            if pad.drill > 0 {
                disc(&mut out, at.x, at.y, pad.drill, WHITE, INK);
            }
        }
        if let Some((x0, y0, x1, y1)) = &footprint.body {
            let (ax, ay) = turn(*x0, *y0, place.turns);
            let (bx, by) = turn(*x1, *y1, place.turns);
            let ((left, right), (top, bottom)) = (order(ax, bx), order(ay, by));
            let stroke = format!(" stroke=\"{}\" stroke-width=\"0.2\" stroke-dasharray=\"1 0.6\"", INK);
            bar(&mut out, place.x + left, place.y + top, right - left, bottom - top, "none", &stroke);
        }
    }
    labels(design, unit, &mut out);
    let mut y = design.height + margin + unit;
    let mut x = 0;
    for (kind, name) in [
        (Kind::Live, "Live"), (Kind::Rectified, "Rectified"), (Kind::Divided, "Divided"), (Kind::Neutral, "Neutral"),
        (Kind::Hot, "Hot ground"), (Kind::Earth, "Earth"), (Kind::Low, "Low voltage"),
        (Kind::Riding, "Standing low voltage"), (Kind::Swing, "Insulated, over 60 V"), (Kind::Battery, "Battery"),
    ] {
        let mut there = false;
        for net in &design.nets {
            if same(net.kind, kind) {
                there = true;
            }
        }
        if !there {
            continue;
        }
        // As wide as its words, so that a long name doesn't run into the next.
        let wide = (unit * 5 / 2 + unit * 6 / 10 * name.len() as i64).max(unit * 8);
        if x + wide > design.width {
            x = 0;
            y += unit * 3 / 2;
        }
        bar(&mut out, x, y - unit / 2, unit, unit, colours(kind).0, &format!(" stroke=\"{}\" stroke-width=\"0.1\"", INK));
        words(&mut out, x + unit * 3 / 2, y, unit * 11 / 10, INK, "start", false, name);
        x += wide;
    }
    y += unit * 2;
    let size = format!("{}, {} x {} mm", design.name, mm(design.width), mm(design.height));
    words(&mut out, 0, y, unit * 11 / 10, MUTED, "start", false, &size);
    for line in &said {
        y += unit * 3 / 2;
        words(&mut out, 0, y, unit * 11 / 10, INK, "start", false, line);
    }
    out.push_str("</svg>\n");
    out
}
