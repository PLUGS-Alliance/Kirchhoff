//! Texts as Python 3.11 splits, strips and prints them.

use crate::format::{float_repr, Num};
use crate::value::Value;

/// `str.isspace()` of one character: Unicode's white space, and the four separators U+001C to U+001F.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || (c >= '\u{1c}' && c <= '\u{1f}')
}

/// `text.strip()`.
pub fn strip(text: &str) -> &str {
    let mut start = text.len();
    let mut end = 0;
    for (at, c) in text.char_indices() {
        if !is_space(c) {
            if start == text.len() {
                start = at;
            }
            end = at + c.len_utf8();
        }
    }
    if start >= end {
        return "";
    }
    &text[start..end]
}

/// What Python's text mode reads: `\r\n` and `\r` become `\n` (universal newlines). Both are single bytes in
/// UTF-8, never inside another character.
pub fn universal(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push(b'\n');
            if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    match String::from_utf8(out) {
        Ok(text) => text,
        Err(_) => String::new(),
    }
}

fn is_line_end(c: char) -> bool {
    c == '\n'
        || c == '\r'
        || c == '\u{b}'
        || c == '\u{c}'
        || c == '\u{1c}'
        || c == '\u{1d}'
        || c == '\u{1e}'
        || c == '\u{85}'
        || c == '\u{2028}'
        || c == '\u{2029}'
}

/// `text.splitlines()`: lines end at `\n`, `\r`, `\r\n`, `\v`, `\f`, U+001C to U+001E, U+0085, U+2028 and U+2029; the
/// ends are not kept, and there is no empty line after a last end.
pub fn splitlines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut skip_newline = false;
    for (at, c) in text.char_indices() {
        if skip_newline {
            skip_newline = false;
            if c == '\n' {
                start = at + 1;
                continue;
            }
        }
        if is_line_end(c) {
            lines.push(String::from(&text[start..at]));
            start = at + c.len_utf8();
            skip_newline = c == '\r';
        }
    }
    if start < text.len() {
        lines.push(String::from(&text[start..]));
    }
    lines
}

/// The lines of a file as `for line in open(file)` gives them: split after each `\n` once `\r\n` and `\r` are `\n`,
/// each line with its end.
pub fn file_lines(text: &str) -> Vec<String> {
    let whole = universal(text);
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = whole.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            lines.push(String::from(&whole[start..i + 1]));
            start = i + 1;
        }
        i += 1;
    }
    if start < whole.len() {
        lines.push(String::from(&whole[start..]));
    }
    lines
}

/// `text[:count]`: the first `count` characters.
pub fn first_chars(text: &str, count: usize) -> String {
    let mut out = String::new();
    let mut taken = 0;
    for c in text.chars() {
        if taken >= count {
            break;
        }
        out.push(c);
        taken += 1;
    }
    out
}

/// `text.find(c)` and `text.rfind(c)` count characters, not bytes.
pub fn char_index(text: &str, byte_at: usize) -> usize {
    text[..byte_at].chars().count()
}

fn hex_digits(value: u32, places: usize) -> String {
    let digits = b"0123456789abcdef";
    let mut out = Vec::new();
    let mut rest = value;
    let mut i = 0;
    while i < places {
        out.push(digits[(rest % 16) as usize]);
        rest /= 16;
        i += 1;
    }
    out.reverse();
    match String::from_utf8(out) {
        Ok(text) => text,
        Err(_) => String::new(),
    }
}

/// Whether Python prints a character as itself in `repr`. Approximated: controls, separators other than the space,
/// and the common format characters are escaped (the same rule as `spec/core`'s `python.rs`).
fn is_printable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    if c.is_control() || c.is_whitespace() {
        return false;
    }
    let point = c as u32;
    let within = |low: u32, high: u32| low <= point && point <= high;
    !(point == 0xad
        || within(0x600, 0x605)
        || within(0x200b, 0x200f)
        || within(0x202a, 0x202e)
        || within(0x2060, 0x2064)
        || within(0x2066, 0x206f)
        || point == 0xfeff
        || within(0xfff9, 0xfffb))
}

/// `repr(text)`: single quotes, unless the text has a single quote and no double quote.
pub fn repr_text(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        if c == quote || c == '\\' {
            out.push('\\');
            out.push(c);
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if is_printable(c) {
            out.push(c);
        } else {
            let point = c as u32;
            if point < 0x100 {
                out.push_str("\\x");
                out.push_str(&hex_digits(point, 2));
            } else if point < 0x10000 {
                out.push_str("\\u");
                out.push_str(&hex_digits(point, 4));
            } else {
                out.push_str("\\U");
                out.push_str(&hex_digits(point, 8));
            }
        }
    }
    out.push(quote);
    out
}

/// `str(value)`: a text as itself, the rest as `repr`.
pub fn str_of(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        _ => repr(value),
    }
}

/// `repr(value)`.
pub fn repr(value: &Value) -> String {
    match value {
        Value::Null => String::from("None"),
        Value::Bool(true) => String::from("True"),
        Value::Bool(false) => String::from("False"),
        Value::Int(text) => text.clone(),
        Value::Float(x) => float_repr(*x),
        Value::Text(text) => repr_text(text),
        Value::List(items) => {
            let mut out = String::from("[");
            let mut first = true;
            for item in items {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(&repr(item));
            }
            out.push(']');
            out
        }
        Value::Object(fields) => {
            let mut out = String::from("{");
            let mut first = true;
            for (name, item) in fields {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                out.push_str(&repr_text(name));
                out.push_str(": ");
                out.push_str(&repr(item));
            }
            out.push('}');
            out
        }
    }
}

/// A JSON value as a Python number: an `int`, a `float`, or a `bool` (which is an `int`). `None` for the rest.
pub fn number(value: &Value) -> Option<Num> {
    match value {
        Value::Int(text) => match text.parse::<i128>() {
            Ok(i) => Some(Num::Int(i)),
            Err(_) => None,
        },
        Value::Float(x) => Some(Num::Float(*x)),
        Value::Bool(b) => Some(Num::Int(if *b { 1 } else { 0 })),
        _ => None,
    }
}

/// A number as a JSON value.
pub fn value_of(n: Num) -> Value {
    match n {
        Num::Int(i) => Value::Int(format!("{}", i)),
        Num::Float(x) => Value::Float(x),
    }
}
