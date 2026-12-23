//! Reads the Gerber and drill files that go to the board's maker, as far as the twin's factory room writes them: round and
//! square apertures, flashes and straight strokes. The picture of the board is drawn from these, so it shows what the
//! maker gets and not what the design meant.

/// One piece of a layer, in millimetres with y down the page: a rectangle with round corners, or a stroke.
#[derive(Clone, Copy)]
pub enum Piece {
    Flash { x: f64, y: f64, w: f64, h: f64, r: f64 },
    Stroke { x0: f64, y0: f64, x1: f64, y1: f64, w: f64 },
}

fn number(text: &str) -> Result<f64, String> {
    match text.trim().parse::<f64>() {
        Ok(v) => Ok(v),
        Err(_) => Err(format!("{} is no number", text)),
    }
}

/// The number after a letter, in the file's millionths of a millimetre.
fn after(line: &str, letter: char) -> Option<f64> {
    let mut digits = String::new();
    let mut on = false;
    for c in line.chars() {
        if on {
            if c == '-' || c == '+' || c >= '0' && c <= '9' {
                digits.push(c);
            } else {
                break;
            }
        } else if c == letter {
            on = true;
        }
    }
    if !on {
        return None;
    }
    match digits.parse::<f64>() {
        Ok(v) => Some(v / 1.0e6),
        Err(_) => None,
    }
}

/// Reads a layer of a board `tall` millimetres high, whose file counts y up from its foot.
pub fn layer(text: &str, tall: f64) -> Result<Vec<Piece>, String> {
    let mut tools: Vec<(String, f64, f64, f64)> = Vec::new();
    let mut out = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    let mut tool = usize::MAX;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("%ADD") {
            let body = line.trim_start_matches("%ADD").trim_end_matches("*%");
            let mut name = String::new();
            let mut rest = String::new();
            for c in body.chars() {
                if rest.len() == 0 && c >= '0' && c <= '9' { name.push(c) } else { rest.push(c) }
            }
            let mut halves = rest.split(',');
            let kind = halves.next().unwrap_or("");
            let mut sizes = Vec::new();
            if let Some(list) = halves.next() {
                for one in list.split('X') {
                    sizes.push(number(one)?);
                }
            }
            if sizes.len() == 0 {
                return Err(format!("the aperture {} has no size", body));
            }
            let (w, h) = (sizes[0], if sizes.len() > 1 { sizes[1] } else { sizes[0] });
            let r = match kind {
                "R" => 0.0,
                "C" | "O" => (if w < h { w } else { h }) / 2.0,
                other => return Err(format!("there is no reading an aperture of the kind {}", other)),
            };
            tools.push((name, w, h, r));
            continue;
        }
        if line.starts_with("%") || line.starts_with("G04") || line.starts_with("G01") && line.len() < 5 || line.len() == 0 {
            continue;
        }
        if line.starts_with("D") {
            let name = line.trim_start_matches("D").trim_end_matches("*");
            tool = usize::MAX;
            let mut k = 0;
            while k < tools.len() {
                if tools[k].0.as_str() == name {
                    tool = k;
                }
                k += 1;
            }
            if tool == usize::MAX {
                return Err(format!("there is no aperture {}", name));
            }
            continue;
        }
        if line.starts_with("G36") || line.starts_with("G02") || line.starts_with("G03") {
            return Err(format!("there is no reading {}", line));
        }
        if !line.starts_with("X") && !line.starts_with("Y") {
            continue;
        }
        let nx = after(line, 'X').unwrap_or(x);
        let ny = match after(line, 'Y') {
            Some(v) => tall - v,
            None => y,
        };
        if line.ends_with("D03*") || line.ends_with("D01*") {
            if tool == usize::MAX {
                return Err(String::from("a mark before any aperture"));
            }
            let (_, w, h, r) = tools[tool].clone();
            if line.ends_with("D03*") {
                out.push(Piece::Flash { x: nx, y: ny, w, h, r });
            } else {
                out.push(Piece::Stroke { x0: x, y0: y, x1: nx, y1: ny, w });
            }
        }
        x = nx;
        y = ny;
    }
    Ok(out)
}

/// Reads the drill file: each hole's middle and its width.
pub fn holes(text: &str, tall: f64) -> Result<Vec<(f64, f64, f64)>, String> {
    let mut tools: Vec<(String, f64)> = Vec::new();
    let mut out = Vec::new();
    let mut wide = 0.0;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("T") {
            let mut halves = line.split('C');
            let name = String::from(halves.next().unwrap_or(""));
            match halves.next() {
                Some(size) => tools.push((name, number(size)?)),
                None => {
                    for (have, size) in &tools {
                        if *have == name {
                            wide = *size;
                        }
                    }
                }
            }
        } else if line.starts_with("X") {
            let mut halves = line.trim_start_matches("X").split('Y');
            let (x, y) = (number(halves.next().unwrap_or(""))?, number(halves.next().unwrap_or(""))?);
            out.push((x, tall - y, wide));
        }
    }
    Ok(out)
}
