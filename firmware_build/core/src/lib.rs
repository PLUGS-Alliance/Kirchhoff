//! What firmware/build.py works out, without reading a file or starting a program: the control code with its contracts
//! left out, the flash image and the names in an ELF file, the sum that the program works out over itself, and the
//! texts of symbols.json and release.json. The adapter (//firmware_build) reads and writes the files and starts the twin
//! and rustc.

#[cfg(test)]
mod tests;

pub mod release;
pub mod sum;

use pyjson::Value;

/// Whether a character counts in a word, as `\b` of Python's `re` sees it: a letter, a digit or `_`.
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `re.match(r'\s+(requires|ensures)\b', line)`.
fn starts_a_contract(line: &str) -> bool {
    let trimmed = line.trim_start_matches(|c: char| c.is_whitespace());
    if trimmed.len() == line.len() {
        return false;
    }
    for word in ["requires", "ensures"] {
        if let Some(rest) = trimmed.strip_prefix(word) {
            match rest.chars().next() {
                Some(next) if word_char(next) => {}
                _ => return true,
            }
        }
    }
    false
}

/// `re.match(r'\s*#\[(partial|total|derive\(Drop\))\]\s*$', line)`.
fn rattle_mark(line: &str) -> bool {
    let trimmed = line.trim_matches(|c: char| c.is_whitespace());
    trimmed == "#[partial]" || trimmed == "#[total]" || trimmed == "#[derive(Drop)]"
}

fn braces(line: &str) -> i64 {
    let mut depth = 0i64;
    for c in line.chars() {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
        }
    }
    depth
}

/// `re.sub(r'//.*', '', text)`: each comment to the end of its line.
fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut first = true;
    for line in text.split('\n') {
        if !first {
            out.push('\n');
        }
        first = false;
        match line.find("//") {
            Some(at) => out.push_str(&line[..at]),
            None => out.push_str(line),
        }
    }
    out
}

/// The control code as Rust: without the clauses between a signature and its body, and without Rattle's own marks.
/// `Err` is build.py's message where it stops.
pub fn leave_out_contracts(text: &str) -> Result<String, String> {
    let mut kept: Vec<&str> = Vec::new();
    let mut depth = 0i64;
    for line in text.split('\n') {
        if depth == 0 && starts_a_contract(line) {
            depth = braces(line);
            if depth < 0 {
                return Err(format!("a contract that this script cannot follow: {}", line));
            }
            continue;
        }
        if depth != 0 {
            depth += braces(line);
            continue;
        }
        if rattle_mark(line) {
            continue;
        }
        kept.push(line);
    }
    let made = kept.join("\n");
    let bare = without_comments(&made);
    for word in ["ensures", "requires", "specs.", "ghost", "prove!", "≡"] {
        if bare.contains(word) {
            return Err(format!("the control code still holds `{}` after its contracts were left out", word));
        }
    }
    Ok(made)
}

fn word32(data: &[u8], at: usize) -> Result<u32, String> {
    if at + 4 > data.len() {
        return Err(String::from("the ELF file ends too soon"));
    }
    Ok(u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]))
}

fn word16(data: &[u8], at: usize) -> Result<u32, String> {
    if at + 2 > data.len() {
        return Err(String::from("the ELF file ends too soon"));
    }
    Ok(u16::from_le_bytes([data[at], data[at + 1]]) as u32)
}

/// The bytes for the flash, and where each name is, from a 32-bit little-endian ELF file. Names are in the order they
/// were first met, and a name met again takes its later place, as a Python dict does. Names that are empty or start
/// with `$` (the assembler's marks) are left out.
pub fn read_elf(data: &[u8], flash: u32) -> Result<(Vec<u8>, Vec<(String, (u32, u32))>), String> {
    let start = word32(data, 28)? as usize;
    let sections = word32(data, 32)? as usize;
    let segments = word16(data, 44)? as usize;
    let count = word16(data, 48)? as usize;
    let mut image: Vec<u8> = Vec::new();
    let mut k = 0;
    while k < segments {
        let at = start + 32 * k;
        let kind = word32(data, at)?;
        let offset = word32(data, at + 4)? as usize;
        let place = word32(data, at + 12)?;
        let size = word32(data, at + 16)? as usize;
        if kind == 1 && size != 0 {
            if place < flash {
                return Err(format!("a segment at {:#x} lies below the flash", place));
            }
            let from = (place - flash) as usize;
            while image.len() < from + size {
                image.push(0xFF);
            }
            if offset + size > data.len() {
                return Err(String::from("a segment runs past the end of the ELF file"));
            }
            image[from..from + size].copy_from_slice(&data[offset..offset + size]);
        }
        k += 1;
    }
    let mut table: Vec<[u32; 10]> = Vec::new();
    let mut k = 0;
    while k < count {
        let mut row = [0u32; 10];
        let mut i = 0;
        while i < 10 {
            row[i] = word32(data, sections + 40 * k + 4 * i)?;
            i += 1;
        }
        table.push(row);
        k += 1;
    }
    let mut names: Vec<(String, (u32, u32))> = Vec::new();
    for row in &table {
        if row[1] != 2 {
            continue;
        }
        let link = row[6] as usize;
        if link >= table.len() {
            return Err(String::from("a symbol table links to no section"));
        }
        let texts = table[link][4] as usize;
        let offset = row[4] as usize;
        let size = row[5] as usize;
        let mut at = offset;
        while at < offset + size {
            let name = word32(data, at)? as usize;
            let value = word32(data, at + 4)?;
            let length = word32(data, at + 8)?;
            let begin = texts + name;
            let mut end = begin;
            while end < data.len() && data[end] != 0 {
                end += 1;
            }
            if end >= data.len() {
                return Err(String::from("a symbol's name has no end"));
            }
            let Ok(text) = std::str::from_utf8(&data[begin..end]) else {
                return Err(String::from("a symbol's name is not UTF-8"));
            };
            if !text.is_empty() && !text.starts_with('$') {
                let mut found = false;
                for one in names.iter_mut() {
                    if one.0.as_str() == text {
                        one.1 = (value, length);
                        found = true;
                    }
                }
                if !found {
                    names.push((String::from(text), (value, length)));
                }
            }
            at += 16;
        }
    }
    Ok((image, names))
}

/// The image filled with 0xFF up to `end` (where the linker says it ends), with the program's sum after it.
pub fn sealed_image(mut image: Vec<u8>, end: usize) -> Result<Vec<u8>, String> {
    while image.len() < end {
        image.push(0xFF);
    }
    if end != image.len() {
        return Err(String::from("the image does not end where the linker says"));
    }
    if image.len() % 4 != 0 {
        return Err(String::from("unpack requires a buffer of a multiple of 4 bytes"));
    }
    let mut words = Vec::new();
    let mut at = 0;
    while at < image.len() {
        words.push(u32::from_le_bytes([image[at], image[at + 1], image[at + 2], image[at + 3]]));
        at += 4;
    }
    let total = sum::total(&words);
    image.extend_from_slice(&total.to_le_bytes());
    Ok(image)
}

/// symbols.json: each name and its place, sorted by name, as `json.dumps(..., indent=1)` and a newline.
pub fn symbols_text(names: &[(String, (u32, u32))]) -> String {
    let mut sorted: Vec<(String, u32)> = Vec::new();
    for (name, (at, _)) in names {
        sorted.push((name.clone(), *at));
    }
    sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut fields = Vec::new();
    for (name, at) in sorted {
        fields.push((name, pyjson::int(at as i128)));
    }
    let mut text = pyjson::dumps_indent(&Value::Object(fields), 1);
    text.push('\n');
    text
}

/// What release.json says of one build.
pub struct Release {
    pub device: Value,
    pub sha256: String,
    pub bytes: usize,
    pub version: String,
    pub level: String,
    /// Each source file's name and sha256, sorted by name.
    pub sources: Vec<(String, String)>,
    /// build.json's `software`, with `{version}` in each text as the compiler's version.
    pub software: Value,
}

fn with_version(value: &Value, version: &str) -> Value {
    match value {
        Value::Text(text) => Value::Text(text.replace("{version}", version)),
        Value::List(items) => {
            let mut out = Vec::new();
            for one in items {
                out.push(with_version(one, version));
            }
            Value::List(out)
        }
        Value::Object(fields) => {
            let mut out = Vec::new();
            for (name, one) in fields {
                out.push((name.clone(), with_version(one, version)));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// release.json, as `json.dumps(record, indent=1)` and a newline.
pub fn release_text(release: &Release) -> String {
    let mut sources = Vec::new();
    for (name, digest) in &release.sources {
        sources.push((name.clone(), pyjson::text(digest)));
    }
    let record = Value::Object(vec![
        (String::from("device"), release.device.clone()),
        (String::from("sha256"), pyjson::text(&release.sha256)),
        (String::from("bytes"), pyjson::int(release.bytes as i128)),
        (String::from("compiler"), pyjson::text(&format!("rustc {}", release.version))),
        (String::from("level"), pyjson::text(&release.level)),
        (String::from("sources"), Value::Object(sources)),
        (String::from("software"), with_version(&release.software, &release.version)),
    ]);
    let mut text = pyjson::dumps_indent(&record, 1);
    text.push('\n');
    text
}

/// The line build.py prints at the end.
pub fn said(bytes: usize, version: &str, level: &str) -> String {
    format!("{} bytes, by rustc {} at level {}", bytes, version, level)
}

/// `host:` and `release:` of `rustc -vV`.
pub fn host_and_version(about: &str) -> Result<(String, String), String> {
    let mut host = None;
    let mut version = None;
    for line in about.split('\n') {
        if let Some(rest) = line.strip_prefix("host: ") {
            if host.is_none() {
                host = Some(String::from(rest));
            }
        }
        if let Some(rest) = line.strip_prefix("release: ") {
            if version.is_none() {
                version = Some(String::from(rest));
            }
        }
    }
    match (host, version) {
        (Some(host), Some(version)) => Ok((host, version)),
        _ => Err(String::from("'NoneType' object is not subscriptable")),
    }
}
