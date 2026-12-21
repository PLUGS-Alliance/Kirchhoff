//! The page: viewer/build.py's `make` and `check`. The model goes into page.html's holes with the style, the font and
//! the scripts; the stamp sums every file that was read.

use crate::facts::Facts;
use crate::model::{self, join};
use crate::py::{self, Fault};
use crate::{Inputs, World};
use pyjson::Value;

/// The folder of the viewer's own files, under the root.
pub const VIEWER: &str = "viewer";

/// What `make` gives: the page and its model.
pub struct Made {
    pub page: String,
    pub model: Value,
}

/// `text` with `&`, `<`, `>` and `"` written as HTML's entities. page_safe proves that the result holds none of `<`,
/// `>` and `"`.
pub fn escape(text: &str) -> Result<String, Fault> {
    utf8(page_safe::escape(text.as_bytes()))
}

/// Bytes that page_safe made from UTF-8 by changing ASCII bytes alone, which leaves them UTF-8.
fn utf8(bytes: Vec<u8>) -> Result<String, Fault> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(_) => Err(String::from("an escaped text is not UTF-8")),
    }
}

/// The model as JSON that can stand inside a `<script>`: no `<` (so no `</script>` ends it early), and no U+2028 or
/// U+2029, which old JavaScript reads as line ends.
pub fn script_data(model: &Value) -> Result<String, Fault> {
    let mut data = String::new();
    py::dumps_page(model, &mut data);
    let mut lines = String::new();
    for c in data.chars() {
        match c {
            '\u{2028}' => lines.push_str("\\u2028"),
            '\u{2029}' => lines.push_str("\\u2029"),
            _ => lines.push(c),
        }
    }
    // page_safe proves that no `<` is left.
    utf8(page_safe::guard(lines.as_bytes()))
}

/// Bytes as base64, with `=` to pad, as `base64.b64encode`.
pub fn base64(bytes: &[u8]) -> String {
    let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i + 2 < bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(table[((n >> 18) & 63) as usize] as char);
        out.push(table[((n >> 12) & 63) as usize] as char);
        out.push(table[((n >> 6) & 63) as usize] as char);
        out.push(table[(n & 63) as usize] as char);
        i += 3;
    }
    let left = bytes.len() - i;
    if left == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(table[((n >> 18) & 63) as usize] as char);
        out.push(table[((n >> 12) & 63) as usize] as char);
        out.push_str("==");
    } else if left == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(table[((n >> 18) & 63) as usize] as char);
        out.push(table[((n >> 12) & 63) as usize] as char);
        out.push(table[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

fn read_text<W: World>(world: &mut W, path: &str) -> Result<String, Fault> {
    // Path.read_text: UTF-8, with universal newlines.
    Ok(pyjson::text::universal(&model::utf8(world.read(path)?, path)?))
}

/// The page, as text, and its model. `sheets` is the folder of the schematic's hints, or none for viewer/sheets;
/// `commit` the commit to print, or none to ask git.
pub fn make<W: World>(world: &mut W, root: &str, device: &str, results: &str, sheets: Option<&str>, commit: Option<&str>) -> Result<Made, Fault> {
    let here = join(root, VIEWER);
    let facts = Facts::read(&read_text(world, &join(&here, "viewer.json"))?)?;
    let mut inputs = Inputs::new(root);
    let sheets = match sheets {
        Some(s) if !s.is_empty() => String::from(s),
        _ => join(&here, "sheets"),
    };
    let mut made = model::build(&facts, world, &mut inputs, device, results, &sheets, root)?;
    // The viewer's own files and its builder's sources, named from the root: the stamp holds their sums, so a page
    // made by other code is out of step, and leaves them out of its list of files.
    let mut own: Vec<String> = Vec::new();
    for name in facts.texts(&["own"])? {
        let bytes = world.read(&join(root, &name))?;
        inputs.note(&name, &sha256::hex(&bytes));
        own.push(name);
    }
    let commit = match commit {
        Some(c) => String::from(c),
        None => {
            let mut paths = vec![String::from(device)];
            for key in ["board_log", "verdicts", "findings"] {
                let path = join(results, &facts.text(&[key])?);
                if world.exists(&path) {
                    paths.push(path);
                }
            }
            let dirty = facts.text(&["dirty"])?;
            world.commit_of(root, &paths, &dirty)
        }
    };
    let mut files: Vec<String> = Vec::new();
    for (name, _) in &inputs.sums {
        if !own.contains(name) {
            files.push(name.clone());
        }
    }
    files.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let stamp = py::first_chars(&inputs.stamp(), 12);
    made.put("stamp", pyjson::object(vec![("hash", py::text(&stamp)), ("commit", py::text(&commit)), ("files", py::texts(&files))]));

    let page = read_text(world, &join(&here, "page.html"))?;
    let font = base64(&world.read(&join(&here, "font.woff2"))?);
    let title = match made.get("title") {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let rating = match made.get("rating") {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    let mut blocks = String::new();
    if let Some(Value::List(list)) = made.get("sheet").and_then(|s| s.get("blocks")) {
        for b in list {
            let name = match b.get("name") {
                Some(Value::Text(t)) => t.clone(),
                _ => return Err(String::from("a block's name is not a text")),
            };
            let mut says = Vec::new();
            if let Some(Value::List(lines)) = b.get("says") {
                for l in lines {
                    if let Value::Text(t) = l {
                        says.push(t.clone());
                    }
                }
            }
            blocks.push_str(&format!("<li><b>{}</b> {}</li>", escape(&name)?, escape(&py::join(&says, " "))?));
        }
    }
    let holes: Vec<(&str, String)> = vec![
        ("title", escape(&title)?),
        ("rating", escape(&rating)?),
        ("style", py::replace(&read_text(world, &join(&here, "style.css"))?, "{{font}}", &font)),
        ("data", script_data(&made)?),
        ("solid", read_text(world, &join(&here, "solid.js"))?),
        ("scores", read_text(world, &join(&here, "scores.js"))?),
        ("app", read_text(world, &join(&here, "app.js"))?),
        ("blocks", blocks),
    ];
    let rx = pyre::compile("\\{\\{(\\w+)\\}\\}", 0)?;
    let mut missing: Option<String> = None;
    let page = rx.sub(&page, |m| {
        let key = m.text(1);
        for (name, text) in &holes {
            if *name == key.as_str() {
                return text.clone();
            }
        }
        missing = Some(key);
        String::new()
    });
    if let Some(key) = missing {
        return Err(format!("page.html has a hole {{{{{}}}}} that the builder doesn't fill", key));
    }
    Ok(Made { page, model: made })
}

/// Nothing if the page was made from the present inputs, or why not.
pub fn check<W: World>(world: &mut W, root: &str, device: &str, results: &str, out: &str, sheets: Option<&str>) -> Result<Option<String>, Fault> {
    if !world.exists(out) {
        return Ok(Some(format!("{} isn't there", out)));
    }
    let old = read_text(world, out)?;
    let rx = pyre::compile("\"stamp\":(\\{[^{}]*\\})", 0)?;
    let Some(m) = rx.search(&old) else {
        return Ok(Some(format!("{} has no stamp", out)));
    };
    let stamp = model::loads(&m.text(1), "the page's stamp")?;
    let commit = match stamp.get("commit") {
        Some(Value::Text(t)) => t.clone(),
        _ => return Err(String::from("the page's stamp has no commit")),
    };
    let old_hash = match stamp.get("hash") {
        Some(Value::Text(t)) => t.clone(),
        _ => return Err(String::from("the page's stamp has no hash")),
    };
    let made = make(world, root, device, results, sheets, Some(&commit))?;
    let new_hash = match made.model.get("stamp").and_then(|s| s.get("hash")) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    if new_hash != old_hash {
        return Ok(Some(format!("{} was made from other inputs: its stamp is {}, and the present one is {}", out, old_hash, new_hash)));
    }
    if made.page != old {
        return Ok(Some(format!("{} was changed by hand: its stamp is right and its text isn't", out)));
    }
    Ok(None)
}

/// The line that build.py prints after it writes the page.
pub fn summary(out: &str, made: &Made) -> Vec<String> {
    let count = |key: &str| -> usize {
        match made.model.get(key) {
            Some(Value::List(items)) => items.len(),
            _ => 0,
        }
    };
    let board = made.model.get("board");
    let mut line = format!(
        "{}: {} MB, {} parts, {} nets, {} stations, {} figures, ",
        out,
        pyjson::fixed(made.page.len() as f64 / 1e6, 2),
        count("parts"),
        count("nets"),
        count("stations"),
        count("findings")
    );
    let on_board = match board {
        Some(b @ Value::Object(_)) => {
            let n = |k: &str| match b.get(k) {
                Some(Value::List(items)) => items.len(),
                _ => 0,
            };
            line.push_str(&format!("{} plates, {} tracks, {} vias", n("plates"), n("tracks"), n("vias")));
            true
        }
        _ => {
            line.push_str("no board yet");
            false
        }
    };
    let hash = match made.model.get("stamp").and_then(|s| s.get("hash")) {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    };
    line.push_str(&format!(", stamp {}", hash));
    let mut lines = vec![line];
    if let Some(Value::List(off)) = made.model.get("off") {
        if !off.is_empty() && on_board {
            let mut refs = Vec::new();
            for r in off {
                refs.push(py::str_of(r));
            }
            lines.push(format!("  not on the board: {}", py::join(&refs, " ")));
        }
    }
    lines
}
