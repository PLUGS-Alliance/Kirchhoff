//! Figures as the data files write them: `[value with its unit, mark, source]`, as `DATA-MODEL.md` sets out.
//!
//! A value is a number, a space, and its unit, such as `2500 ft2`, `0.47 BtuGLD/(h ft2 degF)` or `0.5 /h`. A pure
//! number has no unit. The reader turns it into SI and knows what it is made of, so a house file may give a figure in
//! any units it likes, and a figure given in the wrong kind of unit, such as a length where an area belongs, is
//! refused. The mark is `K` known, `E` estimated or `?` a guess. The source names a key of the file's `sources`.
//!
//! The units are the SI ones and the ones GridLAB-D and North American house data use. `BtuGLD` is GridLAB-D's Btu,
//! 3,412 of them to a kilowatt-hour (see [`home::gld`]). It is 4 parts in 100,000 more than the international table's
//! `Btu`, and a check that asks for agreement to 1 part in a billion has to know which one a figure is in.
//!
//! `degC` and `degF` on their own are temperatures, and come out in °C. Anywhere else, as in `BtuGLD/(lb degF)`, they
//! are a difference of temperature, as `K` and `degR` are.
//!
//! This reader belongs in the shared `model/` crate that `DATA-MODEL.md` plans, once that crate exists. The proved
//! `units` crate has no area per watt, no per-hour and no British units yet, so it can't read these figures.

use home::gld;
use json::Json;

/// What a quantity is made of: the powers of the metre, the kilogram, the second and the kelvin.
#[derive(Clone, Copy, PartialEq)]
pub struct Dims {
    pub m: i64,
    pub kg: i64,
    pub s: i64,
    pub k: i64,
}

const NUMBER: Dims = Dims { m: 0, kg: 0, s: 0, k: 0 };

fn times(a: Dims, b: Dims, power: i64) -> Dims {
    Dims { m: a.m + b.m * power, kg: a.kg + b.kg * power, s: a.s + b.s * power, k: a.k + b.k * power }
}

/// A value in SI, what it is made of, and whether it is a temperature, in °C, and not a difference.
#[derive(Clone, Copy)]
pub struct Amount {
    pub value: f64,
    pub dims: Dims,
    pub temperature: bool,
}

/// One unit's size in SI and what it is made of.
fn unit(symbol: &str) -> Option<(f64, Dims)> {
    let length = Dims { m: 1, kg: 0, s: 0, k: 0 };
    let mass = Dims { m: 0, kg: 1, s: 0, k: 0 };
    let time = Dims { m: 0, kg: 0, s: 1, k: 0 };
    let heat = Dims { m: 0, kg: 0, s: 0, k: 1 };
    let energy = Dims { m: 2, kg: 1, s: -2, k: 0 };
    let power = Dims { m: 2, kg: 1, s: -3, k: 0 };
    match symbol {
        "m" => Some((1.0, length)),
        "cm" => Some((0.01, length)),
        "mm" => Some((0.001, length)),
        "ft" => Some((gld::FOOT, length)),
        "in" => Some((gld::INCH, length)),
        "kg" => Some((1.0, mass)),
        "lb" => Some((gld::POUND, mass)),
        "us" => Some((1.0e-6, time)),
        "ms" => Some((1.0e-3, time)),
        "s" => Some((1.0, time)),
        "min" => Some((60.0, time)),
        "h" => Some((gld::HOUR, time)),
        "d" => Some((24.0 * gld::HOUR, time)),
        "K" => Some((1.0, heat)),
        "degC" => Some((1.0, heat)),
        "degF" => Some((gld::DEGREE_F, heat)),
        "degR" => Some((gld::DEGREE_F, heat)),
        "J" => Some((1.0, energy)),
        "kJ" => Some((1.0e3, energy)),
        "MJ" => Some((1.0e6, energy)),
        "Wh" => Some((gld::HOUR, energy)),
        "kWh" => Some((1.0e3 * gld::HOUR, energy)),
        "BtuGLD" => Some((gld::BTU, energy)),
        "W" => Some((1.0, power)),
        "kW" => Some((1.0e3, power)),
        "%" => Some((0.01, NUMBER)),
        // Angles are numbers, in radians inside.
        "deg" => Some((std::f64::consts::PI / 180.0, NUMBER)),
        "arcmin" => Some((std::f64::consts::PI / 10800.0, NUMBER)),
        _ => None,
    }
}

/// A symbol with a power after it, such as `ft2`.
fn factor(token: &str) -> Result<(f64, Dims), String> {
    let bytes = token.as_bytes();
    let mut cut = bytes.len();
    while cut > 0 && bytes[cut - 1] >= b'0' && bytes[cut - 1] <= b'9' {
        cut -= 1;
    }
    let (symbol, power) = if cut == bytes.len() || cut == 0 {
        (token, 1)
    } else {
        match token[cut..].parse::<i64>() {
            Ok(p) => (&token[..cut], p),
            Err(_) => return Err(format!("no unit {}", token)),
        }
    };
    match unit(symbol) {
        Some((size, dims)) => {
            let mut scale = 1.0;
            let mut k = 0;
            while k < power {
                scale *= size;
                k += 1;
            }
            Ok((scale, times(NUMBER, dims, power)))
        }
        None => Err(format!("no unit {}", token)),
    }
}

/// The factors of a product, such as `h ft2 degF`, with or without brackets round it.
fn product(text: &str) -> Result<(f64, Dims), String> {
    let t = text.trim();
    let t = if t.starts_with('(') && t.ends_with(')') { &t[1..t.len() - 1] } else { t };
    let mut scale = 1.0;
    let mut dims = NUMBER;
    for token in t.split_whitespace() {
        let (s, d) = factor(token)?;
        scale *= s;
        dims = times(dims, d, 1);
    }
    Ok((scale, dims))
}

/// A unit such as `BtuGLD/(h ft2 degF)`, `m2 K/W` or `/h`: a product, over as many products as there are slashes.
pub fn size(text: &str) -> Result<(f64, Dims), String> {
    let parts: Vec<&str> = text.split('/').collect();
    let (mut scale, mut dims) = product(parts[0])?;
    let mut k = 1;
    while k < parts.len() {
        if parts[k].trim().is_empty() {
            return Err(format!("the unit {} has nothing after a slash", text));
        }
        let (s, d) = product(parts[k])?;
        scale /= s;
        dims = times(dims, d, -1);
        k += 1;
    }
    Ok((scale, dims))
}

/// A value and its unit, such as `70 degF`, in SI.
pub fn amount(text: &str) -> Result<Amount, String> {
    let t = text.trim();
    let (number, rest) = match t.find(' ') {
        Some(at) => (&t[..at], t[at + 1..].trim()),
        None => (t, ""),
    };
    let value = match number.parse::<f64>() {
        Ok(v) => v,
        Err(_) => return Err(format!("{} doesn't start with a number", text)),
    };
    if !value.is_finite() {
        return Err(format!("{} isn't a finite number", text));
    }
    if rest == "degC" {
        return Ok(Amount { value, dims: Dims { m: 0, kg: 0, s: 0, k: 1 }, temperature: true });
    }
    if rest == "degF" {
        return Ok(Amount { value: gld::celsius(value), dims: Dims { m: 0, kg: 0, s: 0, k: 1 }, temperature: true });
    }
    let (scale, dims) = size(rest)?;
    Ok(Amount { value: value * scale, dims, temperature: false })
}

/// A figure: its amount, mark and source.
#[derive(Clone)]
pub struct Figure {
    pub amount: Amount,
    pub mark: String,
    pub source: String,
}

fn as_text(j: &Json) -> Option<String> {
    match j {
        Json::Text(t) => Some(t.clone()),
        _ => None,
    }
}

/// The figure under `key`, if there is one. It must be a list of three texts, and its mark must be K, E or ?.
pub fn figure(j: &Json, key: &str) -> Result<Option<Figure>, String> {
    let items = match j.get(key) {
        None => return Ok(None),
        Some(Json::List(items)) => items,
        Some(_) => return Err(format!("{} is not [value with its unit, mark, source]", key)),
    };
    if items.len() != 3 {
        return Err(format!("{} is not [value with its unit, mark, source]", key));
    }
    let (value, mark, source) = match (as_text(&items[0]), as_text(&items[1]), as_text(&items[2])) {
        (Some(v), Some(m), Some(s)) => (v, m, s),
        _ => return Err(format!("{} is not [value with its unit, mark, source], each as text", key)),
    };
    if mark != "K" && mark != "E" && mark != "?" {
        return Err(format!("{} has the mark {}, and a mark is K, E or ?", key, mark));
    }
    if source.trim().is_empty() {
        return Err(format!("{} has no source", key));
    }
    let amount = match amount(&value) {
        Ok(a) => a,
        Err(e) => return Err(format!("{}: {}", key, e)),
    };
    Ok(Some(Figure { amount, mark, source }))
}

/// The value under `key` in SI, if there is one, refused unless it is made as `like` is, such as `m2` or `W/(m2 K)`.
pub fn quantity(j: &Json, key: &str, like: &str) -> Result<Option<f64>, String> {
    match figure(j, key)? {
        None => Ok(None),
        Some(f) => {
            let (_, want) = size(like)?;
            if f.amount.temperature || f.amount.dims != want {
                return Err(format!("{} is not made as {} is", key, like));
            }
            Ok(Some(f.amount.value))
        }
    }
}

/// The temperature under `key`, in °C, if there is one.
pub fn temperature(j: &Json, key: &str) -> Result<Option<f64>, String> {
    match figure(j, key)? {
        None => Ok(None),
        Some(f) => {
            if !f.amount.temperature {
                return Err(format!("{} is not a temperature in degC or degF", key));
            }
            Ok(Some(f.amount.value))
        }
    }
}

/// A thermal resistance per area, m²·K/W, given either as itself or as its inverse, a U-value in W/(m²·K).
pub fn resistance(j: &Json, key: &str) -> Result<Option<f64>, String> {
    match figure(j, key)? {
        None => Ok(None),
        Some(f) => {
            let (_, r) = size("m2 K/W")?;
            let (_, u) = size("W/(m2 K)")?;
            if !f.amount.temperature && f.amount.dims == r {
                Ok(Some(f.amount.value))
            } else if !f.amount.temperature && f.amount.dims == u && f.amount.value > 0.0 {
                Ok(Some(1.0 / f.amount.value))
            } else {
                Err(format!("{} is neither an RSI in m2 K/W nor a U-value in W/(m2 K)", key))
            }
        }
    }
}

/// The text under `key`, if there is one.
pub fn text(j: &Json, key: &str) -> Result<Option<String>, String> {
    match j.get(key) {
        None => Ok(None),
        Some(Json::Text(t)) => Ok(Some(t.clone())),
        Some(_) => Err(format!("{} is not text", key)),
    }
}
