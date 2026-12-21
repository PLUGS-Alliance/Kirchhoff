//! How Python writes what the engine writes, so that its files and its stamp's id can be set beside the Python
//! Bench's: `json.dumps` with its indent, `sort_keys` and `ensure_ascii`, `round(x, n)`, and a float as `repr` gives it.
//! Once the Python Bench is gone, the plain formats can replace these.

use json::Json;
use spec_core::python;

/// A float as a JSON number, written as Python's `repr` writes it.
pub fn float(x: f64) -> Json {
    Json::Number(python::float_repr(x))
}

/// Python's `round(x, digits)` for a double: the decimal nearest the exact binary value, ties to even, read back as
/// the double nearest it. The method is the one gates/src/amount.rs uses for the same promise.
pub fn round(x: f64, digits: u32) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let negative = x < 0.0;
    let bits = if negative { (-x).to_bits() } else { x.to_bits() };
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    let (whole, power) = if exponent == 0 { (fraction, -1074i64) } else { (fraction | (1u64 << 52), exponent - 1075) };
    if power >= 0 {
        return x;
    }
    let scale = 10u128.pow(digits);
    let scaled = (whole as u128) * scale;
    let shift = (-power) as u32;
    let rounded: u128 = if shift >= 127 {
        0
    } else {
        let kept = scaled >> shift;
        let rest = scaled - (kept << shift);
        let half = 1u128 << (shift - 1);
        if rest > half || (rest == half && kept % 2 == 1) { kept + 1 } else { kept }
    };
    let value = (rounded as f64) / (scale as f64);
    if negative { -value } else { value }
}

/// `json.dumps(value, indent=..., sort_keys=..., ensure_ascii=...)`, with Python's default separators: `", "` and
/// `": "` on one line, `","` and `": "` with an indent.
pub fn dumps(value: &Json, indent: Option<usize>, sort_keys: bool, ascii: bool) -> String {
    let mut out = String::new();
    dump(value, indent, 0, sort_keys, ascii, &mut out);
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

fn dump(value: &Json, indent: Option<usize>, level: usize, sort_keys: bool, ascii: bool, out: &mut String) {
    let between = if indent.is_some() { "," } else { ", " };
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Number(text) => out.push_str(&number(text)),
        Json::Text(text) => quote(text, ascii, out),
        Json::List(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push_str(between);
                }
                first = false;
                newline(indent, level + 1, out);
                dump(item, indent, level + 1, sort_keys, ascii, out);
            }
            newline(indent, level, out);
            out.push(']');
        }
        Json::Object(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            let mut order: Vec<usize> = Vec::new();
            let mut i = 0;
            while i < fields.len() {
                order.push(i);
                i += 1;
            }
            if sort_keys {
                sort_by_key(&mut order, fields);
            }
            out.push('{');
            let mut first = true;
            for at in order {
                if !first {
                    out.push_str(between);
                }
                first = false;
                newline(indent, level + 1, out);
                quote(&fields[at].0, ascii, out);
                out.push_str(": ");
                dump(&fields[at].1, indent, level + 1, sort_keys, ascii, out);
            }
            newline(indent, level, out);
            out.push('}');
        }
    }
}

/// Python sorts keys by code point, which for UTF-8 is the order of the bytes. An insertion sort keeps it stable.
fn sort_by_key(order: &mut Vec<usize>, fields: &[(String, Json)]) {
    let mut i = 1;
    while i < order.len() {
        let mut j = i;
        while j > 0 && fields[order[j - 1]].0.as_bytes() > fields[order[j]].0.as_bytes() {
            order.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
}

/// A number's text as Python's `json` reads it and writes it back: an integer as itself, a float by `repr`.
fn number(text: &str) -> String {
    python::number_text(text)
}

fn hex4(point: u32, out: &mut String) {
    out.push_str("\\u");
    let digits = b"0123456789abcdef";
    let mut shift = 12;
    loop {
        out.push(digits[((point >> shift) & 15) as usize] as char);
        if shift == 0 {
            break;
        }
        shift -= 4;
    }
}

/// A text as Python's `json` writes it: `ensure_ascii` escapes all but the printable ASCII, a character past the
/// Basic Multilingual Plane as two surrogates.
fn quote(text: &str, ascii: bool, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        let point = c as u32;
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            _ => {
                if point < 0x20 || (ascii && point > 0x7e) {
                    if point > 0xffff {
                        let rest = point - 0x10000;
                        hex4(0xd800 + (rest >> 10), out);
                        hex4(0xdc00 + (rest & 0x3ff), out);
                    } else {
                        hex4(point, out);
                    }
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

/// `format(x, 'g')`.
pub fn general(x: f64) -> String {
    python::general(x)
}

/// An object's field by key, as `dict.get`.
pub fn get<'a>(fields: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    for (name, value) in fields {
        if name.as_str() == key {
            return Some(value);
        }
    }
    None
}

/// `d[key] = value`: in place if the key is there, at the end if not, as a Python dict keeps its order.
pub fn set(fields: &mut Vec<(String, Json)>, key: &str, value: Json) {
    for field in fields.iter_mut() {
        if field.0.as_str() == key {
            field.1 = value;
            return;
        }
    }
    fields.push((String::from(key), value));
}

/// The last `count` characters, as `text[-count:]` takes them.
pub fn last_chars(text: &str, count: usize) -> String {
    let all: Vec<char> = text.chars().collect();
    let from = if all.len() > count { all.len() - count } else { 0 };
    let mut out = String::new();
    let mut i = from;
    while i < all.len() {
        out.push(all[i]);
        i += 1;
    }
    out
}

/// `format(text, '<width')`.
pub fn left(text: &str, width: usize) -> String {
    python::left(text, width)
}

/// The first `count` characters, as `text[:count]` takes them.
pub fn first_chars(text: &str, count: usize) -> String {
    python::first_chars(text, count)
}

#[test]
fn rounds_as_python() {
    assert!(round(2.675, 2) == 2.67);
    assert!(round(0.125, 2) == 0.12);
    assert!(round(0.375, 2) == 0.38);
    assert!(round(79.36789, 1) == 79.4);
    assert!(round(-1.5, 0) == -2.0);
}

#[test]
fn dumps_as_python() {
    let value = json::parse("{\"b\":[1,2.5,\"é\"],\"a\":{},\"c\":[]}").unwrap();
    assert!(dumps(&value, None, true, true).as_str() == "{\"a\": {}, \"b\": [1, 2.5, \"\\u00e9\"], \"c\": []}");
    assert!(dumps(&value, Some(1), false, false).as_str() == "{\n \"b\": [\n  1,\n  2.5,\n  \"é\"\n ],\n \"a\": {},\n \"c\": []\n}");
}
