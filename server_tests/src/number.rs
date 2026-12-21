//! A JSON number as tests/score.py holds it: a Python `int`, or a `float`, exact to the millionth.
//!
//! score.py moves the example's copper by sums such as `round(x + dx, 6)`. Every coordinate and every move it draws
//! has at most three decimals, so Python's float sum is within 1e-14 of the exact one and `round(.., 6)` gives the
//! float nearest the exact sum, whose `repr` is that sum's shortest decimal. So the sum is done here in whole
//! millionths, and `write` spells it as `repr` does: `12` for an int, `12.0` and `12.5` for floats. The sha256 of every
//! board in tries/score/sets.json checks this, byte for byte.

use json::Json;

#[derive(Clone, Copy, PartialEq)]
pub struct Num {
    /// In millionths.
    pub micro: i64,
    /// Whether Python holds it as a float.
    pub float: bool,
}

pub const MM: i64 = 1_000_000;

pub fn int(value: i64) -> Num {
    Num { micro: value * MM, float: false }
}

/// Reads a number as JSON writes it. A number with more than six decimals, or an exponent, isn't one of these.
pub fn read(text: &str) -> Num {
    let bytes = text.as_bytes();
    let mut at = 0;
    let negative = bytes.len() > 0 && bytes[0] == b'-';
    if negative {
        at = 1;
    }
    let mut whole: i64 = 0;
    let mut fraction: i64 = 0;
    let mut places = 0;
    let mut float = false;
    let mut digits = 0;
    while at < bytes.len() {
        let b = bytes[at];
        if b == b'.' && !float {
            float = true;
        } else if b >= b'0' && b <= b'9' {
            digits += 1;
            if float {
                places += 1;
                if places > 6 {
                    panic!("{} has more than six decimals", text);
                }
                fraction = fraction * 10 + (b - b'0') as i64;
            } else {
                whole = whole * 10 + (b - b'0') as i64;
            }
        } else {
            panic!("{} isn't a plain decimal", text);
        }
        at += 1;
    }
    if digits == 0 {
        panic!("{} isn't a number", text);
    }
    while places < 6 {
        fraction *= 10;
        places += 1;
    }
    let micro = whole * MM + fraction;
    Num { micro: if negative { -micro } else { micro }, float }
}

/// Python's `repr`: an int as it is; a float with its decimals, and `.0` if it has none.
pub fn write(n: Num) -> String {
    let negative = n.micro < 0;
    let size = if negative { -n.micro } else { n.micro };
    if n.float && size == 0 && negative {
        panic!("negative zero");
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if !n.float {
        if size % MM != 0 {
            panic!("an int with decimals");
        }
        out.push_str(&format!("{}", size / MM));
        return out;
    }
    if size != 0 && size < 100 {
        // Python writes such a float with an exponent, and score.py makes none.
        panic!("a float under 1e-4");
    }
    out.push_str(&format!("{}.", size / MM));
    let mut fraction = format!("{:06}", size % MM);
    while fraction.len() > 1 && fraction.ends_with('0') {
        fraction.pop();
    }
    out.push_str(&fraction);
    out
}

pub fn add(a: Num, b: Num) -> Num {
    Num { micro: a.micro + b.micro, float: a.float || b.float }
}

pub fn sub(a: Num, b: Num) -> Num {
    Num { micro: a.micro - b.micro, float: a.float || b.float }
}

pub fn neg(a: Num) -> Num {
    if a.float && a.micro == 0 {
        panic!("negative zero");
    }
    Num { micro: -a.micro, float: a.float }
}

/// `2 * dx`.
pub fn twice(a: Num) -> Num {
    Num { micro: 2 * a.micro, float: a.float }
}

/// A whole count of nanometres as millimetres, `nm / MM` in Python: always a float.
pub fn mm(nm: i64) -> Num {
    Num { micro: nm, float: true }
}

pub fn number(n: Num) -> Json {
    Json::Number(write(n))
}

/// The number that a JSON value holds.
pub fn of(value: &Json) -> Num {
    match value {
        Json::Number(text) => read(text),
        _ => panic!("not a number"),
    }
}

/// Python's `==` between two JSON values as `json.loads` reads them, where `15 == 15.0`.
pub fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Number(x), Json::Number(y)) => read(x).micro == read(y).micro,
        (Json::Text(x), Json::Text(y)) => x == y,
        (Json::Null, Json::Null) => true,
        (Json::Bool(x), Json::Bool(y)) => x == y,
        _ => false,
    }
}
