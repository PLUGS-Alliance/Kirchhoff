//! The page's own text on its own grounds, in both themes: viewer/test.py's `contrast`, as it was when it was retired on
//! 21 December 2026. It reads style.css, not the model. The pairs of text and ground, and the least ratio of 4.5 to 1,
//! are the test's own method; the colours are the custom properties in style.css.

/// `dict(re.findall(r"--([\w-]+):(#[0-9a-f]{6})", text))`: a name given twice keeps its last colour.
fn colours(text: &str) -> Result<Vec<(String, String)>, String> {
    let rx = pyre::compile("--([\\w-]+):(#[0-9a-f]{6})", 0)?;
    let mut out: Vec<(String, String)> = Vec::new();
    for m in rx.find_all(text) {
        let (name, colour) = (m.text(1), m.text(2));
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(kept) => kept.1 = colour,
            None => out.push((name, colour)),
        }
    }
    Ok(out)
}

/// The same names with the same colours, in any order.
fn same(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a.len() == b.len() && a.iter().all(|(n, c)| b.iter().any(|(m, d)| m == n && d == c))
}

/// `text.index(sub)`, as a byte offset, or Python's fault.
fn index(text: &str, sub: &str) -> Result<usize, String> {
    match text.find(sub) {
        Some(at) => Ok(at),
        None => Err(String::from("ValueError: substring not found")),
    }
}

fn piece(text: &str, from: usize, to: usize) -> &str {
    if from >= to {
        ""
    } else {
        &text[from..to]
    }
}

/// The relative luminance of `#rrggbb`, by sRGB's curve.
fn bright(hex: &str) -> f64 {
    let mut v = [0.0f64; 3];
    let mut k = 0;
    while k < 3 {
        let byte = u8::from_str_radix(&hex[1 + 2 * k..3 + 2 * k], 16).unwrap_or(0);
        let x = byte as f64 / 255.0;
        v[k] = if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
        k += 1;
    }
    0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]
}

/// Each pair of text and ground under 4.5 to 1, and whether the two ways to the dark theme differ.
pub fn contrast(style: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let light = colours(piece(style, index(style, ":root{")?, index(style, "@media")?))?;
    let dark_from = index(style, ":root[data-theme=dark]{")?;
    let dark = &style[dark_from..];
    let dark_own = colours(piece(dark, 0, index(dark, "}")?))?;
    let mut dark_all = light.clone();
    for (name, colour) in &dark_own {
        match dark_all.iter_mut().find(|(n, _)| n == name) {
            Some(kept) => kept.1 = colour.clone(),
            None => dark_all.push((name.clone(), colour.clone())),
        }
    }
    let auto = colours(piece(style, index(style, "@media")?, dark_from))?;
    if !same(&auto, &dark_own) {
        out.push(String::from("the dark theme by the system's choice and by the reader's choice differ"));
    }
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for t in ["ink", "ink-muted", "link"] {
        for g in ["surface-100", "surface-200", "glow-soft"] {
            pairs.push((t, g));
        }
    }
    pairs.push(("white", "button"));
    pairs.push(("surface-100", "ink"));
    pairs.push(("surface-200", "ink"));
    for (theme, c) in [("light", &light), ("dark", &dark_all)] {
        for (text, ground) in &pairs {
            let colour = |name: &str| -> Result<String, String> {
                match c.iter().find(|(n, _)| n.as_str() == name) {
                    Some((_, colour)) => Ok(colour.clone()),
                    None => Err(format!("KeyError: '{}'", name)),
                }
            };
            let (x, y) = (bright(&colour(text)?), bright(&colour(ground)?));
            let (a, b) = if x <= y { (x, y) } else { (y, x) };
            let ratio = (b + 0.05) / (a + 0.05);
            if ratio < 4.5 {
                out.push(format!("{}: {} on {} is {} to 1", theme, text, ground, pyjson::fixed(ratio, 2)));
            }
        }
    }
    Ok(out)
}
