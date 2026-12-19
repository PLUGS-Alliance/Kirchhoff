//! JSON, as much as the protocol needs. A number keeps its text, so a length never goes through a float.

#[derive(Clone)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// How deep lists and objects may nest.
const DEEPEST: usize = 32;

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Object(fields) = self {
            for (name, value) in fields {
                if name.as_str() == key {
                    return Some(value);
                }
            }
        }
        None
    }

    pub fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Number(text) => out.push_str(text),
            Json::Text(text) => write_text(text, out),
            Json::List(items) => {
                out.push('[');
                let mut first = true;
                for item in items {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    item.write(out);
                }
                out.push(']');
            }
            Json::Object(fields) => {
                out.push('{');
                let mut first = true;
                for (name, value) in fields {
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    write_text(name, out);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

pub fn text(value: &str) -> Json {
    Json::Text(String::from(value))
}

pub fn object(fields: Vec<(&str, Json)>) -> Json {
    let mut all = Vec::new();
    for (name, value) in fields {
        all.push((String::from(name), value));
    }
    Json::Object(all)
}

fn write_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => {
                if (c as u32) < 32 {
                    out.push_str("\\u00");
                    out.push(hex((c as u32) / 16));
                    out.push(hex((c as u32) % 16));
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

fn hex(digit: u32) -> char {
    if digit < 10 {
        (b'0' + digit as u8) as char
    } else {
        (b'a' + (digit as u8 - 10)) as char
    }
}

/// Reads one value that fills the whole text.
pub fn parse(source: &str) -> Result<Json, String> {
    let mut reader = Reader { bytes: source.as_bytes(), at: 0 };
    let value = reader.value(0)?;
    reader.space();
    if reader.at < reader.bytes.len() {
        return Err(reader.fault("something after the end"));
    }
    Ok(value)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn fault(&self, what: &str) -> String {
        format!("JSON: {} at byte {}", what, self.at)
    }

    fn peek(&self) -> u8 {
        if self.at < self.bytes.len() { self.bytes[self.at] } else { 0 }
    }

    fn space(&mut self) {
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b' ' | b'\n' | b'\r' | b'\t' => self.at += 1,
                _ => return,
            }
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, String> {
        for &byte in word.as_bytes() {
            if self.peek() != byte {
                return Err(self.fault("an unknown word"));
            }
            self.at += 1;
        }
        Ok(value)
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > DEEPEST {
            return Err(self.fault("too many levels"));
        }
        self.space();
        match self.peek() {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => Ok(Json::Text(self.string()?)),
            b'[' => self.list(depth),
            b'{' => self.object(depth),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(self.fault("a value is missing")),
        }
    }

    fn list(&mut self, depth: usize) -> Result<Json, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.peek() == b']' {
            self.at += 1;
            return Ok(Json::List(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.space();
            match self.peek() {
                b',' => self.at += 1,
                b']' => {
                    self.at += 1;
                    return Ok(Json::List(items));
                }
                _ => return Err(self.fault("a list that doesn't end")),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.at += 1;
        let mut fields: Vec<(String, Json)> = Vec::new();
        self.space();
        if self.peek() == b'}' {
            self.at += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.space();
            if self.peek() != b'"' {
                return Err(self.fault("a name is missing"));
            }
            let name = self.string()?;
            for (other, _) in &fields {
                if other.as_str() == name.as_str() {
                    return Err(self.fault("the same name twice"));
                }
            }
            self.space();
            if self.peek() != b':' {
                return Err(self.fault("a colon is missing"));
            }
            self.at += 1;
            let value = self.value(depth + 1)?;
            fields.push((name, value));
            self.space();
            match self.peek() {
                b',' => self.at += 1,
                b'}' => {
                    self.at += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(self.fault("an object that doesn't end")),
            }
        }
    }

    fn digits(&mut self, out: &mut String) -> Result<(), String> {
        if !self.peek().is_ascii_digit() {
            return Err(self.fault("a digit is missing"));
        }
        while self.peek().is_ascii_digit() {
            out.push(self.peek() as char);
            self.at += 1;
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, String> {
        let mut out = String::new();
        if self.peek() == b'-' {
            out.push('-');
            self.at += 1;
        }
        self.digits(&mut out)?;
        if self.peek() == b'.' {
            out.push('.');
            self.at += 1;
            self.digits(&mut out)?;
        }
        if self.peek() == b'e' || self.peek() == b'E' {
            out.push('e');
            self.at += 1;
            if self.peek() == b'-' || self.peek() == b'+' {
                out.push(self.peek() as char);
                self.at += 1;
            }
            self.digits(&mut out)?;
        }
        Ok(Json::Number(out))
    }

    fn unit(&mut self) -> Result<u32, String> {
        let mut unit = 0;
        for _ in 0..4 {
            let byte = self.peek();
            let digit = match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => return Err(self.fault("a bad \\u")),
            };
            unit = unit * 16 + digit as u32;
            self.at += 1;
        }
        Ok(unit)
    }

    fn escape(&mut self, bytes: &mut Vec<u8>) -> Result<(), String> {
        let byte = self.peek();
        self.at += 1;
        let plain = match byte {
            b'"' | b'\\' | b'/' => byte,
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'b' => 8,
            b'f' => 12,
            b'u' => {
                let mut point = self.unit()?;
                if point >= 0xD800 && point < 0xDC00 {
                    if self.peek() != b'\\' {
                        return Err(self.fault("half a character"));
                    }
                    self.at += 1;
                    if self.peek() != b'u' {
                        return Err(self.fault("half a character"));
                    }
                    self.at += 1;
                    let low = self.unit()?;
                    if low < 0xDC00 || low > 0xDFFF {
                        return Err(self.fault("half a character"));
                    }
                    point = 0x10000 + (point - 0xD800) * 0x400 + (low - 0xDC00);
                }
                let c = match char::from_u32(point) {
                    Some(c) => c,
                    None => return Err(self.fault("a bad \\u")),
                };
                let mut whole = String::new();
                whole.push(c);
                bytes.extend_from_slice(whole.as_bytes());
                return Ok(());
            }
            _ => return Err(self.fault("an unknown escape")),
        };
        bytes.push(plain);
        Ok(())
    }

    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut bytes: Vec<u8> = Vec::new();
        loop {
            if self.at >= self.bytes.len() {
                return Err(self.fault("a text that doesn't end"));
            }
            let byte = self.bytes[self.at];
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => self.escape(&mut bytes)?,
                _ => {
                    if byte < 32 {
                        return Err(self.fault("a control character"));
                    }
                    bytes.push(byte);
                }
            }
        }
        match String::from_utf8(bytes) {
            Ok(text) => Ok(text),
            Err(_) => Err(self.fault("a text that isn't UTF-8")),
        }
    }
}
