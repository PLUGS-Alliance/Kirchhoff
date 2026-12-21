//! The factory check: writes the files that a board maker and an assembler take, and then reads them back. What it reads is
//! held against the board that the proved crate released, and measured once more, so nobody has to trust the writer.

use crate::build::judge;
use crate::draw::Drawn;
use crate::trip::save;
use board::{see_through, spacing, Kind};
use device::amount::si;
use device::Device;
use drawing::design::{order, placed, turn, Design, On, Shape};
use json::Json;
use units::Quantity;

/// A piece of copper, of mask, or of paste: a box with round corners, in nanometres, with y upwards as Gerber has it.
#[derive(Clone)]
pub struct Bit {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    /// A corner's radius. For a track it is half of its width, and the box is the line itself grown by it.
    pub round: i64,
    /// A slanted track can't be a box. It has its two ends here, and the box round them.
    pub line: Option<(i64, i64, i64, i64)>,
    pub net: String,
}

/// The board as its edits made it, from the board check's log.
pub fn replay(out: &str) -> Result<Drawn, String> {
    let path = format!("{}/board.jsonl", out);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Err(format!("there is no {}: run the board check first", path)),
    };
    let mut drawn = Drawn::new();
    for line in text.lines() {
        let entry = json::parse(line)?;
        let (Some(Json::Text(tool)), Some(args)) = (entry.get("tool"), entry.get("args")) else {
            return Err(format!("{} has a line that is no edit", path));
        };
        let _ = drawn.edit(tool, args.clone())?;
    }
    Ok(drawn)
}

fn bit(x: i64, y: i64, w: i64, h: i64, round: i64, net: &str) -> Bit {
    Bit { x0: x - w / 2, y0: y - h / 2, x1: x + w / 2, y1: y + h / 2, round, line: None, net: String::from(net) }
}

fn stroke(x0: i64, y0: i64, x1: i64, y1: i64, width: i64, net: &str) -> Bit {
    let ((left, right), (low, high)) = (order(x0, x1), order(y0, y1));
    let half = width / 2;
    Bit {
        x0: left - half, y0: low - half, x1: right + half, y1: high + half, round: half,
        line: if x0 != x1 && y0 != y1 { Some(if x0 < x1 { (x0, y0, x1, y1) } else { (x1, y1, x0, y0) }) } else { None },
        net: String::from(net),
    }
}

/// A hole: its middle and its width.
type Hole = (i64, i64, i64);

/// What the files have to hold, straight from the design.
struct Layers {
    front: Vec<Bit>,
    back: Vec<Bit>,
    front_mask: Vec<Bit>,
    back_mask: Vec<Bit>,
    paste: Vec<Bit>,
    holes: Vec<Hole>,
}

/// How much wider the hole in the mask is than its pad, over both sides.
const MASK: i64 = 100_000;

fn layers(design: &Design) -> Layers {
    let mut all = Layers { front: Vec::new(), back: Vec::new(), front_mask: Vec::new(), back_mask: Vec::new(), paste: Vec::new(), holes: Vec::new() };
    for part in &design.parts {
        let (Some(place), Some(footprint)) = (&part.place, part.footprint) else {
            continue;
        };
        let device = &design.devices[part.device];
        for pad in &design.footprints[footprint].pads {
            let at = placed(pad, place);
            let mut net = String::new();
            let mut k = 0;
            while k < device.pins.len() {
                if device.pins[k].number == pad.pin {
                    if let Some(on) = part.nets[k] {
                        net = design.nets[on].name.clone();
                    }
                }
                k += 1;
            }
            let y = design.height - at.y;
            let copper = bit(at.x, y, at.w, at.h, pad.radius, &net);
            let open = bit(at.x, y, at.w + MASK, at.h + MASK, if pad.radius > 0 { pad.radius + MASK / 2 } else { 0 }, "");
            all.front.push(copper.clone());
            all.front_mask.push(open.clone());
            if pad.drill > 0 {
                all.back.push(copper);
                all.back_mask.push(open);
                all.holes.push((at.x, y, pad.drill));
            } else {
                all.paste.push(Bit { net: String::new(), ..copper });
            }
        }
    }
    for copper in &design.copper {
        let net = match copper.on {
            On::Net(net) => design.nets[net].name.as_str(),
            On::Pin(_, _) => "",
        };
        let up = |y: i64| design.height - y;
        match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, back } => {
                let one = Bit { x0: *x0, y0: up(*y1), x1: *x1, y1: up(*y0), round: 0, line: None, net: String::from(net) };
                if *back { all.back.push(one) } else { all.front.push(one) }
            }
            Shape::Track { x0, y0, x1, y1, width, back } => {
                let one = stroke(*x0, up(*y0), *x1, up(*y1), *width, net);
                if *back { all.back.push(one) } else { all.front.push(one) }
            }
            Shape::Via { x, y, size, drill } => {
                let one = bit(*x, up(*y), *size, *size, *size / 2, net);
                all.front.push(one.clone());
                all.back.push(one);
                all.holes.push((*x, up(*y), *drill));
            }
        }
    }
    all
}

/// A length in millimetres, in whole nanometres.
fn length(text: &str) -> Result<i64, String> {
    match drawing::units::decimal(text, 6) {
        Some(value) => Ok(value),
        None => Err(format!("{} is no length", text)),
    }
}

fn mm(value: i64) -> String {
    drawing::units::millimetres(value)
}

/// Writes one layer as Gerber X2, in whole nanometres.
fn gerber(function: &str, polarity: &str, bits: &Vec<Bit>) -> String {
    let mut out = String::from("G04 Made by Kirchhoff, https://github.com/PLUGS-Alliance/Kirchhoff*\n");
    out.push_str(&format!("%TF.GenerationSoftware,PLUGS Alliance,Kirchhoff,1*%\n%TF.FileFunction,{}*%\n%TF.FilePolarity,{}*%\n%FSLAX46Y46*%\n%MOMM*%\n%LPD*%\n", function, polarity));
    let mut tools: Vec<String> = Vec::new();
    let mut heads = String::new();
    let mut body = String::new();
    let (mut now, mut net) = (usize::MAX, String::from("?"));
    for one in bits {
        if one.net != net {
            net = one.net.clone();
            body.push_str(if net.len() == 0 { String::from("%TD.N*%\n") } else { format!("%TO.N,{}*%\n", net) }.as_str());
        }
        let (w, h) = (one.x1 - one.x0, one.y1 - one.y0);
        let drawn = one.line.is_some() || (one.round > 0 && w != h && one.round * 2 == if w < h { w } else { h });
        let flat = one.round == 0;
        let tool = if flat {
            format!("R,{}X{}", mm(w), mm(h))
        } else if drawn || w == h {
            format!("C,{}", mm(one.round * 2))
        } else {
            format!("O,{}X{}", mm(w), mm(h))
        };
        let mut k = 0;
        while k < tools.len() && tools[k] != tool {
            k += 1;
        }
        if k == tools.len() {
            heads.push_str(&format!("%ADD{}{}*%\n", k + 10, tool));
            tools.push(tool);
        }
        if k != now {
            now = k;
            body.push_str(&format!("D{}*\n", k + 10));
        }
        if drawn {
            let (x0, y0, x1, y1) = match one.line {
                Some(line) => line,
                None => (one.x0 + one.round, one.y0 + one.round, one.x1 - one.round, one.y1 - one.round),
            };
            body.push_str(&format!("X{}Y{}D02*\nG01*\nX{}Y{}D01*\n", x0, y0, x1, y1));
        } else {
            body.push_str(&format!("X{}Y{}D03*\n", (one.x0 + one.x1) / 2, (one.y0 + one.y1) / 2));
        }
    }
    out.push_str(&heads);
    out.push_str(&body);
    out.push_str("M02*\n");
    out
}

/// Reads a Gerber file again. It knows what the writer may use, and it refuses anything else.
pub fn read_gerber(text: &str) -> Result<Vec<Bit>, String> {
    let mut tools: Vec<(usize, char, i64, i64)> = Vec::new();
    let (mut bits, mut net) = (Vec::new(), String::new());
    let (mut tool, mut x, mut y) = (usize::MAX, 0, 0);
    let (mut format, mut metric, mut ended) = (false, false, false);
    let whole = |text: &str| -> Result<i64, String> {
        match text.parse::<i64>() {
            Ok(value) => Ok(value),
            Err(_) => Err(format!("{} is no whole number", text)),
        }
    };
    for line in text.lines() {
        if ended {
            return Err(String::from("something follows the end"));
        }
        if line.starts_with("G04") || line.starts_with("%TF") || line == "%LPD*%" || line == "G01*" {
            continue;
        }
        if line == "%FSLAX46Y46*%" {
            format = true;
        } else if line == "%MOMM*%" {
            metric = true;
        } else if line == "%TD.N*%" {
            net = String::new();
        } else if line.starts_with("%TO.N,") && line.ends_with("*%") {
            net = String::from(&line[6..line.len() - 2]);
        } else if line.starts_with("%ADD") && line.ends_with("*%") {
            let mut at = 4;
            while at < line.len() && line.as_bytes()[at].is_ascii_digit() {
                at += 1;
            }
            let kind = line[at..].chars().next().unwrap_or(' ');
            let sizes = &line[at + 2..line.len() - 2];
            let (w, h) = match sizes.split_once('X') {
                Some((w, h)) => (length(w)?, length(h)?),
                None => (length(sizes)?, length(sizes)?),
            };
            tools.push((whole(&line[4..at])? as usize, kind, w, h));
        } else if line == "M02*" {
            ended = true;
        } else if line.starts_with("D") && line.ends_with("*") {
            tool = whole(&line[1..line.len() - 1])? as usize;
        } else if line.starts_with("X") && line.ends_with("*") {
            let Some((left, right)) = line[1..line.len() - 4].split_once('Y') else {
                return Err(format!("{} has no Y", line));
            };
            let (nx, ny) = (whole(left)?, whole(right)?);
            let mut found = None;
            for one in &tools {
                if one.0 == tool {
                    found = Some(*one);
                }
            }
            match &line[line.len() - 4..] {
                "D02*" => {}
                "D01*" => match found {
                    Some((_, 'C', w, _)) => bits.push(stroke(x, y, nx, ny, w, &net)),
                    _ => return Err(format!("{} draws with no round tool", line)),
                },
                "D03*" => match found {
                    Some((_, 'C', w, h)) => bits.push(bit(nx, ny, w, h, w / 2, &net)),
                    Some((_, 'R', w, h)) => bits.push(bit(nx, ny, w, h, 0, &net)),
                    Some((_, 'O', w, h)) => bits.push(bit(nx, ny, w, h, (if w < h { w } else { h }) / 2, &net)),
                    _ => return Err(format!("{} has no tool", line)),
                },
                _ => return Err(format!("{} does nothing known", line)),
            }
            x = nx;
            y = ny;
        } else {
            return Err(format!("{} isn't known", line));
        }
    }
    if !format || !metric || !ended {
        return Err(String::from("it has no format, no unit or no end"));
    }
    Ok(bits)
}

fn drills(holes: &Vec<Hole>) -> String {
    let mut sizes: Vec<i64> = Vec::new();
    for (_, _, size) in holes {
        if !sizes.contains(size) {
            sizes.push(*size);
        }
    }
    sizes.sort();
    let mut out = String::from("M48\n; Made by Kirchhoff. Every hole is plated\n; #@! TF.FileFunction,Plated,1,2,PTH\nFMAT,2\nMETRIC\n");
    let mut k = 0;
    while k < sizes.len() {
        out.push_str(&format!("T{}C{}\n", k + 1, mm(sizes[k])));
        k += 1;
    }
    out.push_str("%\nG90\nG05\n");
    k = 0;
    while k < sizes.len() {
        out.push_str(&format!("T{}\n", k + 1));
        for (x, y, size) in holes {
            if *size == sizes[k] {
                out.push_str(&format!("X{}Y{}\n", mm(*x), mm(*y)));
            }
        }
        k += 1;
    }
    out.push_str("M30\n");
    out
}

pub fn read_drills(text: &str) -> Result<Vec<Hole>, String> {
    let (mut holes, mut tools, mut tool) = (Vec::new(), Vec::new(), 0);
    let (mut metric, mut ended) = (false, false);
    for line in text.lines() {
        if line == "METRIC" {
            metric = true;
        } else if line == "M30" {
            ended = true;
        } else if line.starts_with(";") || line == "M48" || line == "FMAT,2" || line == "%" || line == "G90" || line == "G05" {
            continue;
        } else if line.starts_with("T") {
            match line[1..].split_once('C') {
                Some((name, size)) => tools.push((String::from(name), length(size)?)),
                None => {
                    tool = 0;
                    for (name, size) in &tools {
                        if name.as_str() == &line[1..] {
                            tool = *size;
                        }
                    }
                }
            }
        } else if line.starts_with("X") {
            let Some((x, y)) = line[1..].split_once('Y') else {
                return Err(format!("{} has no Y", line));
            };
            if tool == 0 {
                return Err(format!("{} has no drill", line));
            }
            holes.push((length(x)?, length(y)?, tool));
        } else {
            return Err(format!("{} isn't known", line));
        }
    }
    if !metric || !ended {
        return Err(String::from("it has no unit or no end"));
    }
    Ok(holes)
}

fn key(one: &Bit) -> String {
    let line = match one.line {
        Some((x0, y0, x1, y1)) => format!("{} {} {} {}", x0, y0, x1, y1),
        None => String::new(),
    };
    format!("{} {} {} {} {} {} {}", one.x0, one.y0, one.x1, one.y1, one.round, line, one.net)
}

/// Whether two lists hold the same, in any order.
fn same(name: &str, read: Vec<String>, wants: Vec<String>) -> Result<usize, String> {
    let (mut read, mut wants) = (read, wants);
    read.sort();
    wants.sort();
    let (mut i, mut j) = (0, 0);
    while i < read.len() || j < wants.len() {
        if i < read.len() && j < wants.len() && read[i] == wants[j] {
            i += 1;
            j += 1;
        } else if j == wants.len() || (i < read.len() && read[i] < wants[j]) {
            return Err(format!("{} has a piece that the board hasn't: {}", name, read[i]));
        } else {
            return Err(format!("{} lacks a piece of the board: {}", name, wants[j]));
        }
    }
    Ok(read.len())
}

fn keys(bits: &Vec<Bit>) -> Vec<String> {
    let mut all = Vec::new();
    for one in bits {
        all.push(key(one));
    }
    all
}

/// How far apart two pieces are, in nanometres. It measures from line to line, less the round of each.
fn apart(a: &Bit, b: &Bit) -> f64 {
    let core = |one: &Bit| -> (f64, f64, f64, f64) {
        match one.line {
            Some((x0, y0, x1, y1)) => (x0 as f64, y0 as f64, x1 as f64, y1 as f64),
            None => ((one.x0 + one.round) as f64, (one.y0 + one.round) as f64, (one.x1 - one.round) as f64, (one.y1 - one.round) as f64),
        }
    };
    let rounds = (a.round + b.round) as f64;
    let (p, q) = (core(a), core(b));
    if a.line.is_none() && b.line.is_none() {
        let gap = |a0: f64, a1: f64, b0: f64, b1: f64| if b0 > a1 { b0 - a1 } else if a0 > b1 { a0 - b1 } else { 0.0 };
        let (dx, dy) = (gap(p.0, p.2, q.0, q.2), gap(p.1, p.3, q.1, q.3));
        return (dx * dx + dy * dy).sqrt() - rounds;
    }
    // Along a slanted line, in steps, to the other piece.
    let (line, other) = if a.line.is_some() { (p, b) } else { (q, a) };
    let mut near = 1.0e12;
    let mut k = 0;
    while k <= 200 {
        let t = k as f64 / 200.0;
        let (x, y) = ((line.0 + (line.2 - line.0) * t) as i64, (line.1 + (line.3 - line.1) * t) as i64);
        let point = Bit { x0: x, y0: y, x1: x, y1: y, round: 0, line: None, net: String::new() };
        let d = if other.line.is_some() { 0.0 } else { apart(&point, other) };
        near = if d < near { d } else { near };
        k += 1;
    }
    near - (if a.line.is_some() { a.round } else { b.round }) as f64
}

struct Names {
    copper: [String; 2],
    masks: [String; 2],
    paste: String,
    edge: String,
    holes: String,
}

fn names(design: &Design) -> Names {
    let it = |end: &str| format!("{}-{}", design.name, end);
    Names {
        copper: [it("F_Cu.gbr"), it("B_Cu.gbr")], masks: [it("F_Mask.gbr"), it("B_Mask.gbr")], paste: it("F_Paste.gbr"),
        edge: it("Edge_Cuts.gbr"), holes: it("PTH.drl"),
    }
}

/// Writes every file into a folder.
fn write(device: &Device, design: &Design, folder: &str) -> Result<(), String> {
    let all = layers(design);
    let it = names(design);
    save(folder, &it.copper[0], &gerber("Copper,L1,Top", "Positive", &all.front))?;
    save(folder, &it.copper[1], &gerber("Copper,L2,Bot", "Positive", &all.back))?;
    save(folder, &it.masks[0], &gerber("Soldermask,Top", "Negative", &all.front_mask))?;
    save(folder, &it.masks[1], &gerber("Soldermask,Bot", "Negative", &all.back_mask))?;
    save(folder, &it.paste, &gerber("Paste,Top", "Positive", &all.paste))?;
    save(folder, &it.holes, &drills(&all.holes))?;
    let (w, h) = (design.width, design.height);
    let edge = vec![stroke(0, 0, w, 0, 100_000, ""), stroke(w, 0, w, h, 100_000, ""), stroke(0, h, w, h, 100_000, ""), stroke(0, 0, 0, h, 100_000, "")];
    save(folder, &it.edge, &gerber("Profile,NP", "Positive", &edge))?;
    let mut silk = Vec::new();
    for part in &design.parts {
        if let (Some(place), Some(footprint)) = (&part.place, part.footprint) {
            if let Some((x0, y0, x1, y1)) = design.footprints[footprint].body {
                let (a, b) = (turn(x0, y0, place.turns), turn(x1, y1, place.turns));
                let ((x0, x1), (y0, y1)) = (order(a.0 + place.x, b.0 + place.x), order(h - a.1 - place.y, h - b.1 - place.y));
                for (ax, ay, bx, by) in [(x0, y0, x1, y0), (x1, y0, x1, y1), (x0, y1, x1, y1), (x0, y0, x0, y1)] {
                    dashes(&mut silk, ax, ay, bx, by, &all.front_mask);
                }
            }
        }
    }
    save(folder, &format!("{}-F_Silkscreen.gbr", design.name), &gerber("Legend,Top", "Positive", &silk))?;
    let (mut places, mut lines) = (String::from("Part,Type,X mm,Y mm,Turn degrees,Side\n"), Vec::new());
    for part in &design.parts {
        let Some(place) = &part.place else {
            continue;
        };
        let kind = &design.devices[part.device];
        places.push_str(&format!("{},{},{},{},{},front\n", part.name, kind.name, mm(place.x), mm(h - place.y), place.turns as u32 * 90));
        let path = format!("types.{}", kind.name);
        let land = match part.footprint {
            Some(footprint) => design.footprints[footprint].name.as_str(),
            None => "",
        };
        let row = format!("{},{},\"{}\",{}", device.text(&format!("{}.part", path))?, device.text(&format!("{}.maker", path))?, part.value, land);
        let mut found = false;
        for (known, parts) in &mut lines {
            if *known == row {
                let list: &mut Vec<String> = parts;
                list.push(part.name.clone());
                found = true;
            }
        }
        if !found {
            lines.push((row, vec![part.name.clone()]));
        }
    }
    save(folder, &format!("{}-placement.csv", design.name), &places)?;
    let mut bill = String::from("Count,Parts,Number,Maker,Value,Land\n");
    for (row, parts) in &lines {
        bill.push_str(&format!("{},\"{}\",{}\n", parts.len(), parts.join(" "), row));
    }
    save(folder, &format!("{}-parts.csv", design.name), &bill)
}

/// A line in dashes, without those that would lie on a pad.
fn dashes(out: &mut Vec<Bit>, x0: i64, y0: i64, x1: i64, y1: i64, open: &Vec<Bit>) {
    let long = if x1 - x0 > y1 - y0 { x1 - x0 } else { y1 - y0 };
    let count = long / 400_000 + 1;
    let mut k = 0;
    while k < count {
        let at = |a: i64, b: i64, k: i64| a + (b - a) * k / count;
        let one = stroke(at(x0, x1, k), at(y0, y1, k), at(x0, x1, k + 1), at(y0, y1, k + 1), 150_000, "");
        let mut free = true;
        for hole in open {
            free = free && apart(&one, hole) > 100_000.0;
        }
        if free {
            out.push(one);
        }
        k += 1;
    }
}

/// What is on disk, against the board and against what a board maker can make. It says what it measured.
pub fn check(device: &Device, design: &Design, folder: &str) -> Result<Vec<String>, String> {
    let read = |name: &str| -> Result<String, String> {
        match std::fs::read_to_string(&format!("{}/{}", folder, name)) {
            Ok(text) => Ok(text),
            Err(_) => Err(format!("there is no {}", name)),
        }
    };
    let gerbers = |name: &str| -> Result<Vec<Bit>, String> {
        match read_gerber(&read(name)?) {
            Ok(bits) => Ok(bits),
            Err(fault) => Err(format!("{}: {}", name, fault)),
        }
    };
    let (wants, it) = (layers(design), names(design));
    let copper = [gerbers(&it.copper[0])?, gerbers(&it.copper[1])?];
    let holes = read_drills(&read(&it.holes)?)?;
    let mut said = Vec::new();
    let mut count = same(&it.copper[0], keys(&copper[0]), keys(&wants.front))? + same(&it.copper[1], keys(&copper[1]), keys(&wants.back))?;
    count += same(&it.masks[0], keys(&gerbers(&it.masks[0])?), keys(&wants.front_mask))? + same(&it.masks[1], keys(&gerbers(&it.masks[1])?), keys(&wants.back_mask))?;
    count += same(&it.paste, keys(&gerbers(&it.paste)?), keys(&wants.paste))?;
    let listed = |holes: &Vec<Hole>| {
        let mut all = Vec::new();
        for (x, y, size) in holes {
            all.push(format!("{} {} {}", x, y, size));
        }
        all
    };
    count += same(&it.holes, listed(&holes), listed(&wants.holes))?;
    let edge = gerbers(&it.edge)?;
    let (mut w, mut h) = (0, 0);
    for one in &edge {
        w = if one.x1 - one.round > w { one.x1 - one.round } else { w };
        h = if one.y1 - one.round > h { one.y1 - one.round } else { h };
    }
    if edge.len() != 4 || w != design.width || h != design.height {
        return Err(format!("{} isn't the edge of the board", it.edge));
    }
    said.push(format!("{} pieces read back from 7 files, and each is on the board", count));
    // What a board maker can make.
    let allowed = |name: &str| -> Result<f64, String> { Ok(device.si(&format!("factory.{}", name), Quantity::Length)? * 1.0e9) };
    let (ring, hole, track, gap, between) = (allowed("ring")?, allowed("hole")?, allowed("track")?, allowed("gap")?, allowed("between")?);
    let (mut least_ring, mut least_hole, mut least_track, mut least_between) = (1.0e12, 1.0e12, 1.0e12, 1.0e12);
    let mut i = 0;
    while i < holes.len() {
        let (x, y, size) = holes[i];
        least_hole = if (size as f64) < least_hole { size as f64 } else { least_hole };
        for face in &copper {
            // The copper round a hole: the pad or the ring that has its middle there.
            let mut best = -1.0;
            for one in face {
                if (one.x0 + one.x1) / 2 == x && (one.y0 + one.y1) / 2 == y && one.line.is_none() {
                    let side = if one.x1 - one.x0 < one.y1 - one.y0 { one.x1 - one.x0 } else { one.y1 - one.y0 };
                    let has = (side - size) as f64 / 2.0;
                    best = if has > best { has } else { best };
                }
            }
            least_ring = if best < least_ring { best } else { least_ring };
        }
        let mut j = 0;
        while j < i {
            let (p, q, other) = holes[j];
            let (dx, dy) = ((x - p) as f64, (y - q) as f64);
            let wall = (dx * dx + dy * dy).sqrt() - (size + other) as f64 / 2.0;
            least_between = if wall < least_between { wall } else { least_between };
            j += 1;
        }
        i += 1;
    }
    let kind = |net: &str| -> Kind {
        for one in &design.nets {
            if one.name.as_str() == net {
                return one.kind;
            }
        }
        Kind::Live
    };
    // The distances once more, from the files alone: the least between two nets, and the least between the mains and the panel's side.
    let (mut least_gap, mut least_safe) = (1.0e12, 1.0e12);
    for face in &copper {
        let mut i = 0;
        while i < face.len() {
            let a = &face[i];
            let (w, h) = (a.x1 - a.x0, a.y1 - a.y0);
            let side = if a.line.is_some() { a.round * 2 } else if w < h { w } else { h };
            // The small squares in the ends of tracks lie within wider copper.
            if a.round > 0 {
                least_track = if (side as f64) < least_track { side as f64 } else { least_track };
            }
            let mut j = 0;
            while j < i {
                let b = &face[j];
                if a.net != b.net && a.net.len() > 0 && b.net.len() > 0 {
                    let far = apart(a, b);
                    least_gap = if far < least_gap { far } else { least_gap };
                    let (p, q) = (kind(&a.net), kind(&b.net));
                    if see_through(p, q) && spacing(false, p, q) >= 6_000_000 {
                        least_safe = if far < least_safe { far } else { least_safe };
                    }
                }
                j += 1;
            }
            i += 1;
        }
    }
    for (name, has, wants) in [
        ("the copper round a hole", least_ring, ring), ("the smallest hole", least_hole, hole), ("the thinnest track", least_track, track),
        ("the least gap between nets", least_gap, gap), ("the least wall between holes", least_between, between),
        ("the least distance from the mains to the panel's side", least_safe, 6.0e6),
    ] {
        if has < wants - 1.0 {
            return Err(format!("{} is {:.3} mm, and has to be {:.3}", name, has / 1.0e6, wants / 1.0e6));
        }
        said.push(format!("{} is {:.3} mm, and has to be {:.3}", name, has / 1.0e6, wants / 1.0e6));
    }
    // Every part is in both lists.
    let rows = |text: &str| text.lines().count() - 1;
    let placed = rows(&read(&format!("{}-placement.csv", design.name))?);
    let mut listed = 0;
    for line in read(&format!("{}-parts.csv", design.name))?.lines().skip(1) {
        if let Some((count, _)) = line.split_once(',') {
            listed += count.parse::<usize>().unwrap_or(0);
        }
    }
    if placed != design.parts.len() || listed != design.parts.len() {
        return Err(format!("{} parts are placed and {} are listed, and the board has {}", placed, listed, design.parts.len()));
    }
    said.push(format!("{} parts are in the parts list and in the placement file", placed));
    Ok(said)
}

pub fn station(device: &Device, out: &str) -> Result<bool, String> {
    let drawn = replay(out)?;
    let design = drawn.design()?;
    if let Some(fault) = judge(design) {
        println!("factory: FAIL. The board isn't released: {}", fault);
        return Ok(false);
    }
    let folder = format!("{}/factory", out);
    write(device, design, &folder)?;
    match check(device, design, &folder) {
        Ok(said) => {
            for line in said {
                println!("  {}", line);
            }
            println!("factory: PASS. The files are in {}", folder);
            Ok(true)
        }
        Err(fault) => {
            println!("factory: FAIL. {}", fault);
            Ok(false)
        }
    }
}

/// Spoils the files one at a time and looks whether the check notices. Then changes them without harm.
pub fn planted(device: &Device, out: &str) -> Result<bool, String> {
    let drawn = replay(out)?;
    let design = drawn.design()?;
    let folder = format!("{}/factory-planted", out);
    let it = names(design);
    write(device, design, &folder)?;
    let _ = check(device, design, &folder)?;
    let lines = |text: &str| -> Vec<String> {
        let mut all = Vec::new();
        for line in text.lines() {
            all.push(String::from(line));
        }
        all
    };
    // A flash of a pad on the front, somewhere in the middle of the file.
    let nth = |all: &Vec<String>, end: &str, n: usize| -> usize {
        let (mut k, mut seen) = (0, 0);
        while k < all.len() {
            if all[k].ends_with(end) && all[k].starts_with("X") {
                if seen == n {
                    return k;
                }
                seen += 1;
            }
            k += 1;
        }
        0
    };
    let mut cases: Vec<(&str, bool, String, Vec<String>)> = Vec::new();
    let front = lines(&text_of(&folder, &it.copper[0])?);
    let back = lines(&text_of(&folder, &it.copper[1])?);
    let holes = lines(&text_of(&folder, &it.holes)?);
    let mask = lines(&text_of(&folder, &it.masks[0])?);
    let mut one = front.clone();
    let at = nth(&one, "D03*", 40);
    let _ = one.remove(at);
    cases.push(("a pad left out", true, it.copper[0].clone(), one));
    let mut one = front.clone();
    let at = nth(&one, "D01*", 25);
    one[at] = one[at].replacen("X", "X1", 1);
    cases.push(("a track that ends in the wrong place", true, it.copper[0].clone(), one));
    let mut one = back.clone();
    let at = nth(&one, "D03*", 12);
    let again = one[at].clone();
    one.insert(at, again);
    cases.push(("a piece twice", true, it.copper[1].clone(), one));
    cases.push(("the back file is the front one", true, it.copper[1].clone(), front.clone()));
    let mut one = front.clone();
    let mut k = 0;
    while k < one.len() {
        if one[k].starts_with("%ADD12") {
            one[k] = one[k].replacen(",", ",1", 1);
        }
        k += 1;
    }
    cases.push(("a tool of the wrong size", true, it.copper[0].clone(), one));
    let mut one = front.clone();
    k = 0;
    while k < one.len() {
        if one[k] == "%TO.N,LINK*%" {
            one[k] = String::from("%TO.N,PV*%");
        }
        k += 1;
    }
    cases.push(("copper on the wrong net", true, it.copper[0].clone(), one));
    let mut one = holes.clone();
    let at = nth(&one, "", 30);
    let _ = one.remove(at);
    cases.push(("a hole left out", true, it.holes.clone(), one));
    let mut one = holes.clone();
    k = 0;
    while k < one.len() {
        if one[k] == "METRIC" {
            one[k] = String::from("INCH");
        }
        k += 1;
    }
    cases.push(("holes in inches", true, it.holes.clone(), one));
    let mut one = holes.clone();
    k = 0;
    while k < one.len() {
        if one[k].starts_with("T1C") {
            one[k] = String::from("T1C1.1");
        }
        k += 1;
    }
    cases.push(("a drill as wide as its ring", true, it.holes.clone(), one));
    let mut one = mask.clone();
    let at = nth(&one, "D03*", 7);
    let _ = one.remove(at);
    cases.push(("a pad under the mask", true, it.masks[0].clone(), one));
    let mut one = front.clone();
    let _ = one.pop();
    cases.push(("a file cut short", true, it.copper[0].clone(), one));
    let placement = format!("{}-placement.csv", design.name);
    let mut one = lines(&text_of(&folder, &placement)?);
    let _ = one.remove(9);
    cases.push(("a part not placed", true, placement.clone(), one));
    // These change a file and not what it says.
    let mut one = front.clone();
    one.insert(0, String::from("G04 a remark*"));
    cases.push(("a remark", false, it.copper[0].clone(), one));
    let mut one = back.clone();
    let (a, b) = (nth(&one, "D03*", 3), nth(&one, "D03*", 4));
    if b == a + 1 {
        let other = one[a].clone();
        one[a] = one[b].clone();
        one[b] = other;
    }
    cases.push(("two pieces in the other order", false, it.copper[1].clone(), one));
    let mut one = holes.clone();
    let (a, b) = (nth(&one, "", 5), nth(&one, "", 6));
    if b == a + 1 {
        let other = one[a].clone();
        one[a] = one[b].clone();
        one[b] = other;
    }
    cases.push(("two holes in the other order", false, it.holes.clone(), one));
    let mut one = front.clone();
    k = 0;
    while k < one.len() {
        if one[k] == "G01*" {
            let _ = one.remove(k);
        } else {
            k += 1;
        }
    }
    cases.push(("no G01, which is how Gerber starts anyway", false, it.copper[0].clone(), one));
    let (mut faulty, mut missed, mut sound, mut alarms) = (0, 0, 0, 0);
    for (name, bad, file, text) in &cases {
        let kept = text_of(&folder, file)?;
        save(&folder, file, &(text.join("\n") + "\n"))?;
        let verdict = check(device, design, &folder);
        save(&folder, file, &kept)?;
        let refused = verdict.is_err();
        if *bad {
            faulty += 1;
            missed += if refused { 0 } else { 1 };
        } else {
            sound += 1;
            alarms += if refused { 1 } else { 0 };
        }
        println!("  {} {}: {}", if refused == *bad { "right" } else { "WRONG" }, name, match verdict { Ok(_) => String::from("passed"), Err(fault) => fault });
    }
    let score = 1.0 - missed as f64 / faulty as f64 - alarms as f64 / sound as f64;
    println!("factory-planted: missed {} of {}, refused {} of {} sound ones, score {:.3}", missed, faulty, alarms, sound, if score > 0.0 { score } else { 0.0 });
    Ok(missed == 0)
}

fn text_of(folder: &str, name: &str) -> Result<String, String> {
    match std::fs::read_to_string(&format!("{}/{}", folder, name)) {
        Ok(text) => Ok(text),
        Err(_) => Err(format!("there is no {}", name)),
    }
}
