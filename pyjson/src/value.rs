//! JSON values as Python's `json` module reads and writes them (Python 3.11, its C scanner).
//!
//! `loads` follows `json.loads`: the same values, and on a fault the same message and position, so that a port can
//! print `Expecting value: line 1 column 1 (char 0)` where the Python printed it. `dumps` follows `json.dumps` with
//! `ensure_ascii=True`, with and without `indent`.

use crate::format::float_repr;

/// A value of Python's `json`: `None`, a `bool`, an `int` (kept as its decimal text, as Python's `int` is
/// unbounded), a `float`, a `str`, a `list` or a `dict` (its fields in the order they were first set).
#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Int(String),
    Float(f64),
    Text(String),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    /// `value.get(key)` of a `dict`; `None` for any other value too.
    pub fn get(&self, key: &str) -> Option<&Value> {
        if let Value::Object(fields) = self {
            for (name, value) in fields {
                if name.as_str() == key {
                    return Some(value);
                }
            }
        }
        None
    }

    /// `bool(value)`: `None`, `False`, 0, 0.0, "", [] and {} are false.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Int(text) => text.as_str() != "0",
            Value::Float(x) => *x != 0.0,
            Value::Text(text) => !text.is_empty(),
            Value::List(items) => !items.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text.as_str()),
            _ => None,
        }
    }

    pub fn fields(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(fields) => Some(fields),
            _ => None,
        }
    }

    pub fn items(&self) -> Option<&Vec<Value>> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    /// Python's name of the value's type, for a message.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "NoneType",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Text(_) => "str",
            Value::List(_) => "list",
            Value::Object(_) => "dict",
        }
    }

    /// `d[key] = value` on a `dict`: a key it has keeps its place and takes the new value; a new key goes at the end.
    pub fn put(&mut self, key: &str, value: Value) {
        if let Value::Object(fields) = self {
            put(fields, key, value);
        }
    }
}

/// `d[key] = value` on a dict's fields.
pub fn put(fields: &mut Vec<(String, Value)>, key: &str, value: Value) {
    let mut i = 0;
    while i < fields.len() {
        if fields[i].0.as_str() == key {
            fields[i].1 = value;
            return;
        }
        i += 1;
    }
    fields.push((String::from(key), value));
}

pub fn text(value: &str) -> Value {
    Value::Text(String::from(value))
}

pub fn int(value: i128) -> Value {
    Value::Int(format!("{}", value))
}

/// A dict from pairs, in their order. A name given twice keeps its first place and its last value, as in Python.
pub fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut fields = Vec::new();
    for (name, value) in pairs {
        put(&mut fields, name, value);
    }
    Value::Object(fields)
}

// ---- Reading

/// Why `json.loads` refused a text: Python's message, and the place as an index of characters.
#[derive(Clone)]
pub struct Fault {
    pub message: String,
    pub position: usize,
    pub line: usize,
    pub column: usize,
}

impl Fault {
    /// `str(JSONDecodeError)`: `Expecting value: line 1 column 1 (char 0)`.
    pub fn text(&self) -> String {
        format!("{}: line {} column {} (char {})", self.message, self.line, self.column, self.position)
    }
}

/// How deep lists and dicts may nest before Python's recursion limit stops its decoder.
const DEEPEST: usize = 990;

/// `json.loads(text)`.
pub fn loads(source: &str) -> Result<Value, Fault> {
    let mut reader = Reader { source, bytes: source.as_bytes(), depth: 0 };
    let start = reader.space(0);
    let (value, end) = match reader.value(start) {
        Ok(found) => found,
        Err(Stop::At(at)) => return Err(reader.fault("Expecting value", at)),
        Err(Stop::Fault(fault)) => return Err(fault),
    };
    let end = reader.space(end);
    if end != reader.bytes.len() {
        return Err(reader.fault("Extra data", end));
    }
    Ok(value)
}

/// Python's `StopIteration(idx)` (no value starts here), or a decoding error.
enum Stop {
    At(usize),
    Fault(Fault),
}

struct Reader<'a> {
    source: &'a str,
    bytes: &'a [u8],
    depth: usize,
}

fn is_digit(byte: u8) -> bool {
    byte >= b'0' && byte <= b'9'
}

fn hex_value(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some((byte - b'0') as u32),
        b'a'..=b'f' => Some((byte - b'a') as u32 + 10),
        b'A'..=b'F' => Some((byte - b'A') as u32 + 10),
        _ => None,
    }
}

impl<'a> Reader<'a> {
    /// A fault at a byte, told as Python tells it: the character's index, its line and column.
    fn fault(&self, message: &str, at: usize) -> Fault {
        let mut position = 0;
        let mut line = 1;
        let mut last_newline: Option<usize> = None;
        let mut i = 0;
        while i < at && i < self.bytes.len() {
            let byte = self.bytes[i];
            if byte & 0xc0 != 0x80 {
                if byte == b'\n' {
                    line += 1;
                    last_newline = Some(position);
                }
                position += 1;
            }
            i += 1;
        }
        let column = match last_newline {
            Some(newline) => position - newline,
            None => position + 1,
        };
        Fault { message: String::from(message), position, line, column }
    }

    fn at(&self, i: usize) -> u8 {
        if i < self.bytes.len() { self.bytes[i] } else { 0 }
    }

    /// Past `[ \t\n\r]*`.
    fn space(&self, mut i: usize) -> usize {
        while i < self.bytes.len() {
            match self.bytes[i] {
                b' ' | b'\t' | b'\n' | b'\r' => i += 1,
                _ => return i,
            }
        }
        i
    }

    fn has(&self, i: usize, word: &str) -> bool {
        let want = word.as_bytes();
        if i + want.len() > self.bytes.len() {
            return false;
        }
        let mut k = 0;
        while k < want.len() {
            if self.bytes[i + k] != want[k] {
                return false;
            }
            k += 1;
        }
        true
    }

    /// `scan_once`: one value starting at `i`, and the place after it.
    fn value(&mut self, i: usize) -> Result<(Value, usize), Stop> {
        if i >= self.bytes.len() {
            return Err(Stop::At(i));
        }
        match self.bytes[i] {
            b'"' => {
                let (text, end) = self.string(i + 1)?;
                Ok((Value::Text(text), end))
            }
            b'{' => {
                if self.depth >= DEEPEST {
                    return Err(Stop::Fault(self.fault("maximum recursion depth exceeded", i)));
                }
                self.depth += 1;
                let found = self.object(i + 1);
                self.depth -= 1;
                found
            }
            b'[' => {
                if self.depth >= DEEPEST {
                    return Err(Stop::Fault(self.fault("maximum recursion depth exceeded", i)));
                }
                self.depth += 1;
                let found = self.list(i + 1);
                self.depth -= 1;
                found
            }
            b'n' if self.has(i, "null") => Ok((Value::Null, i + 4)),
            b't' if self.has(i, "true") => Ok((Value::Bool(true), i + 4)),
            b'f' if self.has(i, "false") => Ok((Value::Bool(false), i + 5)),
            b'N' if self.has(i, "NaN") => Ok((Value::Float(f64::NAN), i + 3)),
            b'I' if self.has(i, "Infinity") => Ok((Value::Float(f64::INFINITY), i + 8)),
            b'-' if self.has(i, "-Infinity") => Ok((Value::Float(f64::NEG_INFINITY), i + 9)),
            _ => self.number(i),
        }
    }

    /// `_match_number_unicode`.
    fn number(&self, start: usize) -> Result<(Value, usize), Stop> {
        let end = self.bytes.len();
        let mut i = start;
        if self.at(i) == b'-' {
            i += 1;
            if i >= end {
                return Err(Stop::At(start));
            }
        }
        if self.at(i) >= b'1' && self.at(i) <= b'9' {
            i += 1;
            while i < end && is_digit(self.bytes[i]) {
                i += 1;
            }
        } else if self.at(i) == b'0' {
            i += 1;
        } else {
            return Err(Stop::At(start));
        }
        let mut is_float = false;
        if i + 1 < end && self.bytes[i] == b'.' && is_digit(self.bytes[i + 1]) {
            is_float = true;
            i += 2;
            while i < end && is_digit(self.bytes[i]) {
                i += 1;
            }
        }
        if i + 1 < end && (self.bytes[i] == b'e' || self.bytes[i] == b'E') {
            let e_start = i;
            i += 1;
            if i + 1 < end && (self.bytes[i] == b'-' || self.bytes[i] == b'+') {
                i += 1;
            }
            while i < end && is_digit(self.bytes[i]) {
                i += 1;
            }
            if is_digit(self.bytes[i - 1]) {
                is_float = true;
            } else {
                i = e_start;
            }
        }
        let text = &self.source[start..i];
        if is_float {
            let x = match text.parse::<f64>() {
                Ok(x) => x,
                Err(_) => f64::NAN,
            };
            Ok((Value::Float(x), i))
        } else {
            Ok((Value::Int(int_text(text)), i))
        }
    }

    /// `scanstring`: the text after a quote at `begin - 1`, and the place after its closing quote.
    fn string(&self, after_quote: usize) -> Result<(String, usize), Stop> {
        let begin = after_quote - 1;
        let len = self.bytes.len();
        let mut out: Vec<u8> = Vec::new();
        let mut end = after_quote;
        loop {
            let mut next = end;
            let mut c: u8 = 0;
            while next < len {
                c = self.bytes[next];
                if c == b'"' || c == b'\\' {
                    break;
                }
                if c <= 0x1f {
                    return Err(Stop::Fault(self.fault("Invalid control character at", next)));
                }
                next += 1;
            }
            if next >= len {
                return Err(Stop::Fault(self.fault("Unterminated string starting at", begin)));
            }
            out.extend_from_slice(&self.bytes[end..next]);
            next += 1;
            if c == b'"' {
                end = next;
                break;
            }
            if next == len {
                return Err(Stop::Fault(self.fault("Unterminated string starting at", begin)));
            }
            let escape = self.bytes[next];
            if escape != b'u' {
                end = next + 1;
                let plain = match escape {
                    b'"' => b'"',
                    b'\\' => b'\\',
                    b'/' => b'/',
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    _ => return Err(Stop::Fault(self.fault("Invalid \\escape", end - 2))),
                };
                out.push(plain);
                continue;
            }
            next += 1;
            end = next + 4;
            if end >= len {
                return Err(Stop::Fault(self.fault("Invalid \\uXXXX escape", next - 1)));
            }
            let mut point: u32 = 0;
            while next < end {
                match hex_value(self.bytes[next]) {
                    Some(digit) => point = point * 16 + digit,
                    None => return Err(Stop::Fault(self.fault("Invalid \\uXXXX escape", end - 5))),
                }
                next += 1;
            }
            if point >= 0xd800 && point <= 0xdbff && end + 6 < len && self.bytes[end] == b'\\' && self.bytes[end + 1] == b'u'
            {
                let mut low: u32 = 0;
                let mut k = end + 2;
                let stop = end + 6;
                while k < stop {
                    match hex_value(self.bytes[k]) {
                        Some(digit) => low = low * 16 + digit,
                        None => return Err(Stop::Fault(self.fault("Invalid \\uXXXX escape", stop - 5))),
                    }
                    k += 1;
                }
                if low >= 0xdc00 && low <= 0xdfff {
                    point = 0x10000 + ((point - 0xd800) << 10) + (low - 0xdc00);
                    end = stop;
                }
            }
            // A surrogate alone can't be held in a Rust text: it becomes U+FFFD (see the README).
            let c = match char::from_u32(point) {
                Some(c) => c,
                None => '\u{fffd}',
            };
            let mut one = String::new();
            one.push(c);
            out.extend_from_slice(one.as_bytes());
        }
        match String::from_utf8(out) {
            Ok(text) => Ok((text, end)),
            Err(_) => Err(Stop::Fault(self.fault("Invalid text", begin))),
        }
    }

    /// `_parse_object_unicode`, after its `{`.
    fn object(&mut self, start: usize) -> Result<(Value, usize), Stop> {
        let mut fields: Vec<(String, Value)> = Vec::new();
        let mut i = self.space(start);
        if self.at(i) == b'}' && i < self.bytes.len() {
            return Ok((Value::Object(fields), i + 1));
        }
        loop {
            if i >= self.bytes.len() || self.bytes[i] != b'"' {
                return Err(Stop::Fault(self.fault("Expecting property name enclosed in double quotes", i)));
            }
            let (name, after) = self.string(i + 1)?;
            i = self.space(after);
            if i >= self.bytes.len() || self.bytes[i] != b':' {
                return Err(Stop::Fault(self.fault("Expecting ':' delimiter", i)));
            }
            i = self.space(i + 1);
            let (value, after) = match self.value(i) {
                Ok(found) => found,
                Err(Stop::At(at)) => return Err(Stop::Fault(self.fault("Expecting value", at))),
                Err(fault) => return Err(fault),
            };
            put(&mut fields, name.as_str(), value);
            i = self.space(after);
            if i < self.bytes.len() && self.bytes[i] == b'}' {
                return Ok((Value::Object(fields), i + 1));
            }
            if i >= self.bytes.len() || self.bytes[i] != b',' {
                return Err(Stop::Fault(self.fault("Expecting ',' delimiter", i)));
            }
            i = self.space(i + 1);
        }
    }

    /// `_parse_array_unicode`, after its `[`.
    fn list(&mut self, start: usize) -> Result<(Value, usize), Stop> {
        let mut items: Vec<Value> = Vec::new();
        let mut i = self.space(start);
        if i < self.bytes.len() && self.bytes[i] == b']' {
            return Ok((Value::List(items), i + 1));
        }
        loop {
            let (value, after) = match self.value(i) {
                Ok(found) => found,
                Err(Stop::At(at)) => return Err(Stop::Fault(self.fault("Expecting value", at))),
                Err(fault) => return Err(fault),
            };
            items.push(value);
            i = self.space(after);
            if i < self.bytes.len() && self.bytes[i] == b']' {
                return Ok((Value::List(items), i + 1));
            }
            if i >= self.bytes.len() || self.bytes[i] != b',' {
                return Err(Stop::Fault(self.fault("Expecting ',' delimiter", i)));
            }
            i = self.space(i + 1);
        }
    }
}

/// An integer's JSON text as Python's `int` prints it: `-0` is `0`.
fn int_text(text: &str) -> String {
    if text == "-0" {
        return String::from("0");
    }
    String::from(text)
}

// ---- Writing

/// `json.dumps(value)`: `, ` and `: ` between, every character past ASCII escaped.
pub fn dumps(value: &Value) -> String {
    let mut out = String::new();
    write(value, None, 0, &mut out);
    out
}

/// `json.dumps(value, indent=indent)`: each item on its own line, `,` at the end of a line and `: ` after a name.
pub fn dumps_indent(value: &Value, indent: usize) -> String {
    let mut out = String::new();
    write(value, Some(indent), 0, &mut out);
    out
}

fn newline(indent: Option<usize>, level: usize, out: &mut String) {
    if let Some(width) = indent {
        out.push('\n');
        let mut i = 0;
        while i < width * level {
            out.push(' ');
            i += 1;
        }
    }
}

/// How `json` writes a float: `repr`, and `NaN`, `Infinity`, `-Infinity`.
pub fn float_text(x: f64) -> String {
    if x.is_nan() {
        String::from("NaN")
    } else if x.is_infinite() {
        String::from(if x > 0.0 { "Infinity" } else { "-Infinity" })
    } else {
        float_repr(x)
    }
}

fn write(value: &Value, indent: Option<usize>, level: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(text) => out.push_str(text),
        Value::Float(x) => out.push_str(&float_text(*x)),
        Value::Text(text) => write_text(text, out),
        Value::List(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push(',');
                    if indent.is_none() {
                        out.push(' ');
                    }
                }
                first = false;
                newline(indent, level + 1, out);
                write(item, indent, level + 1, out);
            }
            newline(indent, level, out);
            out.push(']');
        }
        Value::Object(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            let mut first = true;
            for (name, item) in fields {
                if !first {
                    out.push(',');
                    if indent.is_none() {
                        out.push(' ');
                    }
                }
                first = false;
                newline(indent, level + 1, out);
                write_text(name, out);
                out.push_str(": ");
                write(item, indent, level + 1, out);
            }
            newline(indent, level, out);
            out.push('}');
        }
    }
}

fn hex4(value: u32, out: &mut String) {
    let digits = b"0123456789abcdef";
    let mut shift = 12;
    loop {
        out.push(digits[((value >> shift) & 15) as usize] as char);
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
}

/// A string as `json.dumps` writes it with `ensure_ascii=True`: `"`, `\`, the five short escapes, and every other
/// character outside ` ` to `~` as `\uXXXX`, in two halves past U+FFFF.
pub fn write_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                let point = c as u32;
                if point >= 0x20 && point <= 0x7e {
                    out.push(c);
                } else if point < 0x10000 {
                    out.push_str("\\u");
                    hex4(point, out);
                } else {
                    let rest = point - 0x10000;
                    out.push_str("\\u");
                    hex4(0xd800 + (rest >> 10), out);
                    out.push_str("\\u");
                    hex4(0xdc00 + (rest & 0x3ff), out);
                }
            }
        }
    }
    out.push('"');
}
