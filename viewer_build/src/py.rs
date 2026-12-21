//! What the port needs of Python 3.11's own behaviour, beyond what `pyjson` and `pyre` give: its string methods, its
//! `str.format` with numbered holes, its `round`, `int` and `//`, its `==` between JSON values, and the two ways the
//! viewer calls `json.dumps`.

use pyjson::{float_repr, Num, Value};

pub type Fault = String;

/// `str.isspace()` of one character.
pub fn is_space(c: char) -> bool {
    pyjson::text::is_space(c)
}

/// `text.strip()`.
pub fn strip(text: &str) -> String {
    String::from(pyjson::strip(text))
}

/// `text.rstrip()`.
pub fn rstrip(text: &str) -> String {
    let chars = pyre::chars_of(text);
    let mut end = chars.len();
    while end > 0 && is_space(chars[end - 1]) {
        end -= 1;
    }
    pyre::piece(&chars, 0, end)
}

fn holds(set: &str, c: char) -> bool {
    for d in set.chars() {
        if d == c {
            return true;
        }
    }
    false
}

/// `text.lstrip(chars)`.
pub fn lstrip_chars(text: &str, set: &str) -> String {
    let chars = pyre::chars_of(text);
    let mut start = 0;
    while start < chars.len() && holds(set, chars[start]) {
        start += 1;
    }
    pyre::piece(&chars, start, chars.len())
}

/// `text.rstrip(chars)`.
pub fn rstrip_chars(text: &str, set: &str) -> String {
    let chars = pyre::chars_of(text);
    let mut end = chars.len();
    while end > 0 && holds(set, chars[end - 1]) {
        end -= 1;
    }
    pyre::piece(&chars, 0, end)
}

/// `text.split()`: the words between runs of white space.
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if is_space(c) {
            if !word.is_empty() {
                out.push(word);
                word = String::new();
            }
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// `text.count(sub)`: how often `sub` stands in `text`, not overlapping, for a `sub` of one character or more.
pub fn count(text: &str, sub: &str) -> usize {
    if sub.is_empty() {
        return text.chars().count() + 1;
    }
    let mut n = 0;
    let mut rest = text;
    while let Some(at) = rest.find(sub) {
        n += 1;
        rest = &rest[at + sub.len()..];
    }
    n
}

/// `text.split(sep)` with a separator of one character or more.
pub fn split_on(text: &str, sep: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    loop {
        match rest.find(sep) {
            Some(at) => {
                out.push(String::from(&rest[..at]));
                rest = &rest[at + sep.len()..];
            }
            None => {
                out.push(String::from(rest));
                return out;
            }
        }
    }
}

/// `text.upper()`, with Unicode's full mapping (ß becomes SS).
pub fn upper(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        for u in c.to_uppercase() {
            out.push(u);
        }
    }
    out
}

/// `text.lower()`.
pub fn lower(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        for u in c.to_lowercase() {
            out.push(u);
        }
    }
    out
}

/// The first character of a text in upper case, as `s[0].upper()` gives it (which may be two characters).
pub fn first_upper(text: &str) -> String {
    let chars = pyre::chars_of(text);
    if chars.is_empty() {
        return String::new();
    }
    let mut out = upper(&pyre::piece(&chars, 0, 1));
    out.push_str(&pyre::piece(&chars, 1, chars.len()));
    out
}

/// `text.capitalize()`: the first character upper, the rest lower. (Python takes the first character's title case,
/// which differs from its upper case only for a few digraphs, and lowers a final sigma by its context; the names here
/// are ASCII.)
pub fn capitalize(text: &str) -> String {
    let chars = pyre::chars_of(text);
    if chars.is_empty() {
        return String::new();
    }
    let mut out = upper(&pyre::piece(&chars, 0, 1));
    out.push_str(&lower(&pyre::piece(&chars, 1, chars.len())));
    out
}

/// `text[n:]`, counting characters.
pub fn after_chars(text: &str, n: usize) -> String {
    let chars = pyre::chars_of(text);
    if n >= chars.len() {
        return String::new();
    }
    pyre::piece(&chars, n, chars.len())
}

/// `text[:n]`, counting characters.
pub fn first_chars(text: &str, n: usize) -> String {
    pyjson::text::first_chars(text, n)
}

/// How many characters a text has, as `len(text)`.
pub fn char_count(text: &str) -> usize {
    text.chars().count()
}

/// `template.format(*args)` for numbered holes `{0}` and automatic ones `{}`, with `{{` and `}}` for a brace. A hole
/// with a name, a field or a format is refused: no template here has one. A group that took no part is `None`.
pub fn format(template: &str, args: &[Option<String>]) -> Result<String, Fault> {
    let chars = pyre::chars_of(template);
    let mut out = String::new();
    let mut i = 0;
    let mut next = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            let mut inside = String::new();
            while j < chars.len() && chars[j] != '}' {
                inside.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return Err(format!("Single '{{' encountered in format string: {}", template));
            }
            let at = if inside.is_empty() {
                next += 1;
                next - 1
            } else {
                match inside.parse::<usize>() {
                    Ok(n) => n,
                    Err(_) => return Err(format!("this port knows only numbered holes, not {{{}}}, in {}", inside, template)),
                }
            };
            if at >= args.len() {
                return Err(format!("Replacement index {} out of range for positional args tuple, in {}", at, template));
            }
            match &args[at] {
                Some(text) => out.push_str(text),
                None => out.push_str("None"),
            }
            i = j + 1;
        } else if c == '}' {
            if i + 1 < chars.len() && chars[i + 1] == '}' {
                out.push('}');
                i += 2;
                continue;
            }
            return Err(format!("Single '}}' encountered in format string: {}", template));
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// `a // b` for whole numbers: the floor of the quotient.
pub fn floor_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// `a % b` for whole numbers: the remainder that has the sign of `b`.
pub fn floor_mod(a: i64, b: i64) -> i64 {
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r }
}

/// `round(x)` of a float, an `int`: the nearest whole number, half to even.
pub fn round_even(x: f64) -> i64 {
    let floor = x.floor();
    let diff = x - floor;
    let whole = if diff < 0.5 {
        floor
    } else if diff > 0.5 {
        floor + 1.0
    } else if (floor / 2.0).floor() * 2.0 == floor {
        floor
    } else {
        floor + 1.0
    };
    whole as i64
}

/// `int(x)` of a float: toward zero.
pub fn trunc(x: f64) -> i64 {
    x.trunc() as i64
}

/// `round(x, places)` of a float.
pub fn round_to(x: f64, places: i64) -> f64 {
    pyjson::round_float(x, places)
}

/// `float(text)`.
pub fn float_of(text: &str) -> Result<f64, Fault> {
    match pyjson::args::python_float(text) {
        Some(x) => Ok(x),
        None => Err(format!("could not convert string to float: {}", pyjson::repr_text(text))),
    }
}

/// `int(text)`.
pub fn int_of(text: &str) -> Result<i128, Fault> {
    match pyjson::args::python_int(text) {
        Some(n) => Ok(n),
        None => Err(format!("invalid literal for int() with base 10: {}", pyjson::repr_text(text))),
    }
}

/// `float(value)` of a JSON value: a number, a bool or a text.
pub fn float_value(value: &Value) -> Result<f64, Fault> {
    match value {
        Value::Text(text) => float_of(text),
        _ => match pyjson::number(value) {
            Some(n) => Ok(n.float()),
            None => Err(format!("float() argument must be a string or a real number, not '{}'", value.type_name())),
        },
    }
}

/// A float that is whole, as Python's `int(x)`: its exact decimal digits.
fn whole_value(x: f64) -> Value {
    Value::Int(pyjson::round_whole(x))
}

/// The viewer's `number(text)`: `float(text)`, and an `int` where that is whole.
pub fn number(value: &Value) -> Result<Value, Fault> {
    let x = float_value(value)?;
    if x.is_nan() || x.is_infinite() {
        return Err(format!("cannot convert float {} to integer", float_repr(x)));
    }
    if x == x.trunc() {
        return Ok(whole_value(x));
    }
    Ok(Value::Float(x))
}

/// A number as a float: `Int` and `Float` values. The caller has made it with `number`.
pub fn float_of_value(value: &Value) -> f64 {
    match pyjson::number(value) {
        Some(n) => n.float(),
        None => f64::NAN,
    }
}

/// A Python number as a JSON value.
pub fn num_value(n: Num) -> Value {
    pyjson::value_of(n)
}

/// `bool(value)`.
pub fn truthy(value: &Value) -> bool {
    value.truthy()
}

/// `a == b` between JSON values, as Python compares them: numbers by value whatever their type (and `True == 1`),
/// lists item by item, dicts by their keys and values in any order.
pub fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Text(x), Value::Text(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            if x.len() != y.len() {
                return false;
            }
            let mut i = 0;
            while i < x.len() {
                if !same(&x[i], &y[i]) {
                    return false;
                }
                i += 1;
            }
            true
        }
        (Value::Object(x), Value::Object(y)) => {
            if x.len() != y.len() {
                return false;
            }
            for (name, value) in x {
                match b.get(name) {
                    Some(other) => {
                        if !same(value, other) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        _ => match (pyjson::number(a), pyjson::number(b)) {
            (Some(Num::Int(x)), Some(Num::Int(y))) => x == y,
            (Some(x), Some(y)) => x.float() == y.float(),
            _ => false,
        },
    }
}

/// A text as JSON writes it with `ensure_ascii=False`: `"`, `\`, the five short escapes, and the other control
/// characters as `\u00XX`; every other character as itself.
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
                if point < 0x20 {
                    let digits = b"0123456789abcdef";
                    out.push_str("\\u00");
                    out.push(digits[(point >> 4) as usize] as char);
                    out.push(digits[(point & 15) as usize] as char);
                } else {
                    out.push(c);
                }
            }
        }
    }
    out.push('"');
}

/// Keys in the order `sorted()` gives them: by code point, which is the order of their UTF-8 bytes.
fn sorted_fields(fields: &Vec<(String, Value)>) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < fields.len() {
        order.push(i);
        i += 1;
    }
    order.sort_by(|a, b| fields[*a].0.as_bytes().cmp(fields[*b].0.as_bytes()));
    order
}

/// `json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)`: the page's model.
pub fn dumps_page(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(text) => out.push_str(text),
        Value::Float(x) => out.push_str(&pyjson::value::float_text(*x)),
        Value::Text(text) => write_text(text, out),
        Value::List(items) => {
            out.push('[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push(',');
                }
                first = false;
                dumps_page(item, out);
            }
            out.push(']');
        }
        Value::Object(fields) => {
            out.push('{');
            let mut first = true;
            for i in sorted_fields(fields) {
                if !first {
                    out.push(',');
                }
                first = false;
                write_text(&fields[i].0, out);
                out.push(':');
                dumps_page(&fields[i].1, out);
            }
            out.push('}');
        }
    }
}

/// `json.dumps(value, ensure_ascii=False)`: `, ` and `: ` between, keys in their own order.
pub fn dumps_unicode(value: &Value, out: &mut String) {
    match value {
        Value::List(items) => {
            out.push('[');
            let mut first = true;
            for item in items {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                dumps_unicode(item, out);
            }
            out.push(']');
        }
        Value::Object(fields) => {
            out.push('{');
            let mut first = true;
            for (name, item) in fields {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                write_text(name, out);
                out.push_str(": ");
                dumps_unicode(item, out);
            }
            out.push('}');
        }
        _ => dumps_page(value, out),
    }
}

/// `"".join(...)` with a separator.
pub fn join(parts: &[String], sep: &str) -> String {
    let mut out = String::new();
    let mut first = true;
    for part in parts {
        if !first {
            out.push_str(sep);
        }
        first = false;
        out.push_str(part);
    }
    out
}

/// `text.replace(old, new)`.
pub fn replace(text: &str, old: &str, new: &str) -> String {
    if old.is_empty() {
        return String::from(text);
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(old) {
        out.push_str(&rest[..at]);
        out.push_str(new);
        rest = &rest[at + old.len()..];
    }
    out.push_str(rest);
    out
}

/// A text value.
pub fn text(value: &str) -> Value {
    Value::Text(String::from(value))
}

/// A list of texts.
pub fn texts(values: &[String]) -> Value {
    let mut out = Vec::new();
    for v in values {
        out.push(Value::Text(v.clone()));
    }
    Value::List(out)
}

/// A float value.
pub fn float(x: f64) -> Value {
    Value::Float(x)
}

/// An int value.
pub fn int(n: i64) -> Value {
    Value::Int(format!("{}", n))
}

/// `str(value)` of a JSON value.
pub fn str_of(value: &Value) -> String {
    pyjson::str_of(value)
}
