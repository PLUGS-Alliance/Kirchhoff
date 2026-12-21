//! Numbers as Python 3.11 writes and rounds them.
//!
//! Python formats a float from its exact binary value, rounding half to even (David Gay's `dtoa.c`, which CPython
//! carries as `Python/dtoa.c`). So does this module: `exact` writes a double's value in decimal, every digit of it
//! (a double is m·2^e, so it is m·5^-e·10^e for e < 0: a whole number of at most 767 digits and a power of ten),
//! and `round_at` rounds that to a number of places, half to even, by looking at the digits that are dropped.
//! From these come `format(x, '.2f')`, `',.0f'`, `'.0%'`, `'g'` and `round(x, n)`.
//!
//! `repr(x)` is the shortest text that reads back as `x`. That one comes from the library's `{:?}`, which chooses
//! the same digits; Python only writes the exponent differently.

/// A double's magnitude written out: `digits` (most significant first, none for zero, no leading zero) times
/// 10^`scale`.
#[derive(Clone)]
pub struct Exact {
    pub digits: Vec<u8>,
    pub scale: i64,
}

const BASE: u64 = 1_000_000_000;

/// `limbs` (base 10^9, least significant first) times `factor`, which is below 2^32.
fn multiply(limbs: &mut Vec<u64>, factor: u64) {
    let mut carry: u64 = 0;
    let mut i = 0;
    while i < limbs.len() {
        let product = limbs[i] * factor + carry;
        limbs[i] = product % BASE;
        carry = product / BASE;
        i += 1;
    }
    while carry > 0 {
        limbs.push(carry % BASE);
        carry /= BASE;
    }
}

/// The exact decimal value of `|x|`, for a finite `x`.
pub fn exact(x: f64) -> Exact {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mantissa, exponent) = if biased == 0 { (fraction, -1074i64) } else { (fraction | (1u64 << 52), biased - 1075) };
    if mantissa == 0 {
        return Exact { digits: Vec::new(), scale: 0 };
    }
    let mut limbs: Vec<u64> = Vec::new();
    let mut rest = mantissa;
    while rest > 0 {
        limbs.push(rest % BASE);
        rest /= BASE;
    }
    let mut scale = 0i64;
    if exponent >= 0 {
        let mut left = exponent;
        while left >= 29 {
            multiply(&mut limbs, 1u64 << 29);
            left -= 29;
        }
        if left > 0 {
            multiply(&mut limbs, 1u64 << (left as u64));
        }
    } else {
        let mut left = -exponent;
        scale = exponent;
        while left >= 13 {
            multiply(&mut limbs, 1_220_703_125);
            left -= 13;
        }
        let mut power: u64 = 1;
        while left > 0 {
            power *= 5;
            left -= 1;
        }
        if power > 1 {
            multiply(&mut limbs, power);
        }
    }
    let mut digits: Vec<u8> = Vec::new();
    let mut i = limbs.len();
    while i > 0 {
        i -= 1;
        let limb = limbs[i];
        let mut place: u64 = BASE / 10;
        while place > 0 {
            let digit = ((limb / place) % 10) as u8;
            if !digits.is_empty() || digit != 0 {
                digits.push(digit);
            }
            place /= 10;
        }
    }
    // Zeros at the end move into the scale, so that 0.5 is 5·10^-1.
    while digits.len() > 1 && digits[digits.len() - 1] == 0 {
        digits.pop();
        scale += 1;
    }
    Exact { digits, scale }
}

/// The whole number nearest to `value`·10^`places`, half to even, as decimal digits (no leading zero; empty for 0).
pub fn round_at(value: &Exact, places: i64) -> Vec<u8> {
    let shift = value.scale + places;
    let mut kept: Vec<u8> = Vec::new();
    if shift >= 0 {
        kept.extend_from_slice(&value.digits);
        if !kept.is_empty() {
            let mut i = 0;
            while i < shift {
                kept.push(0);
                i += 1;
            }
        }
        return kept;
    }
    let drop = (-shift) as usize;
    let count = value.digits.len();
    // The dropped part, as a share of one unit of the last kept place: above, at, or below a half.
    let (first, rest_nonzero) = if drop > count {
        (0u8, count > 0)
    } else {
        let at = count - drop;
        kept.extend_from_slice(&value.digits[..at]);
        let mut nonzero = false;
        let mut i = at + 1;
        while i < count {
            if value.digits[i] != 0 {
                nonzero = true;
            }
            i += 1;
        }
        (value.digits[at], nonzero)
    };
    let last_odd = match kept.last() {
        Some(digit) => digit % 2 == 1,
        None => false,
    };
    let up = first > 5 || (first == 5 && (rest_nonzero || last_odd));
    if up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, 1);
                break;
            }
            i -= 1;
            if kept[i] == 9 {
                kept[i] = 0;
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let mut lead = 0;
    while lead < kept.len() && kept[lead] == 0 {
        lead += 1;
    }
    kept.split_off(lead)
}

fn digit_text(digits: &[u8]) -> String {
    let mut out = String::new();
    for digit in digits {
        out.push((b'0' + *digit) as char);
    }
    out
}

/// `inf`, `-inf`, `nan` as `format` writes them.
fn special(x: f64) -> Option<String> {
    if x.is_nan() {
        Some(String::from("nan"))
    } else if x.is_infinite() {
        Some(String::from(if x > 0.0 { "inf" } else { "-inf" }))
    } else {
        None
    }
}

fn sign(x: f64) -> &'static str {
    if x.is_sign_negative() { "-" } else { "" }
}

/// Digits that stand for `whole`·10^-`places`, with a point: `places` digits after it and at least one before.
fn with_point(whole: &[u8], places: usize) -> String {
    let mut padded: Vec<u8> = Vec::new();
    let mut i = whole.len();
    while i < places + 1 {
        padded.push(0);
        i += 1;
    }
    padded.extend_from_slice(whole);
    let point = padded.len() - places;
    let mut out = digit_text(&padded[..point]);
    if places > 0 {
        out.push('.');
        out.push_str(&digit_text(&padded[point..]));
    }
    out
}

/// `format(x, '.Nf')`: `places` digits after the point, rounded half to even. A negative zero keeps its sign.
pub fn fixed(x: f64, places: usize) -> String {
    if let Some(text) = special(x) {
        return text;
    }
    let whole = round_at(&exact(x), places as i64);
    format!("{}{}", sign(x), with_point(&whole, places))
}

/// `format(x, ',.Nf')`: as `fixed`, with a comma between each three digits before the point.
pub fn fixed_grouped(x: f64, places: usize) -> String {
    let plain = fixed(x, places);
    if special(x).is_some() {
        return plain;
    }
    let (signed, unsigned) = match plain.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", plain.as_str()),
    };
    let (before, after) = match unsigned.find('.') {
        Some(at) => (&unsigned[..at], &unsigned[at..]),
        None => (unsigned, ""),
    };
    let bytes = before.as_bytes();
    let mut out = String::from(signed);
    let mut i = 0;
    while i < bytes.len() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out.push_str(after);
    out
}

/// `format(x, '.N%')`: Python multiplies the double by 100 first, with that product's rounding, then writes it as
/// `.Nf` with `%` after.
pub fn percent(x: f64, places: usize) -> String {
    format!("{}%", fixed(x * 100.0, places))
}

/// `format(x, '.Pg')`, and `format(x, 'g')` with `precision` 6.
///
/// The value is rounded to `precision` significant digits, half to even. If its exponent after rounding is below
/// -4 or at least `precision`, it is written with an exponent (`1e+06`, `2.5e-05`); otherwise with a point. Zeros at
/// the end of the digits are dropped, and a point with nothing after it.
pub fn general(x: f64, precision: usize) -> String {
    if let Some(text) = special(x) {
        return text;
    }
    let precision = if precision == 0 { 1 } else { precision };
    let value = exact(x);
    if value.digits.is_empty() {
        return format!("{}0", sign(x));
    }
    let mut exponent = value.digits.len() as i64 - 1 + value.scale;
    let mut digits = round_at(&value, precision as i64 - 1 - exponent);
    if digits.len() > precision {
        // Rounding carried into a new place: 9.999995 to 10.0000.
        exponent += 1;
        digits.truncate(precision);
    }
    while digits.len() < precision {
        digits.push(0);
    }
    while digits.len() > 1 && digits[digits.len() - 1] == 0 {
        digits.pop();
    }
    let mut out = String::from(sign(x));
    if exponent < -4 || exponent >= precision as i64 {
        out.push((b'0' + digits[0]) as char);
        if digits.len() > 1 {
            out.push('.');
            out.push_str(&digit_text(&digits[1..]));
        }
        out.push_str(&exponent_text(exponent));
        return out;
    }
    if exponent >= 0 {
        let whole = (exponent + 1) as usize;
        let mut i = 0;
        while i < whole {
            out.push(if i < digits.len() { (b'0' + digits[i]) as char } else { '0' });
            i += 1;
        }
        if digits.len() > whole {
            out.push('.');
            out.push_str(&digit_text(&digits[whole..]));
        }
    } else {
        out.push_str("0.");
        let mut zeros = -exponent - 1;
        while zeros > 0 {
            out.push('0');
            zeros -= 1;
        }
        out.push_str(&digit_text(&digits));
    }
    out
}

/// `e+06`, `e-05`, `e+300`: a sign and at least two digits.
fn exponent_text(exponent: i64) -> String {
    let (signed, size) = if exponent < 0 { ('-', -exponent) } else { ('+', exponent) };
    if size < 10 {
        format!("e{}0{}", signed, size)
    } else {
        format!("e{}{}", signed, size)
    }
}

/// `repr(x)`: the fewest digits that read back as `x`, with an exponent below 1e-4 and from 1e16 up, written `1e-05`
/// and `1e+16`.
pub fn float_repr(x: f64) -> String {
    if x.is_nan() {
        return String::from("nan");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    let shown = format!("{:?}", x);
    match shown.find('e') {
        None => shown,
        Some(at) => {
            let mantissa = &shown[..at];
            let exponent = match shown[at + 1..].parse::<i64>() {
                Ok(exponent) => exponent,
                Err(_) => 0,
            };
            format!("{}{}", mantissa, exponent_text(exponent))
        }
    }
}

/// The double nearest to a decimal text, as Python's `float()` reads it.
pub fn read_float(text: &str) -> f64 {
    match text.parse::<f64>() {
        Ok(x) => x,
        Err(_) => f64::NAN,
    }
}

/// `round(x, places)` for a float: the decimal nearest `x` with `places` digits after the point (half to even, on
/// `x`'s exact value), read back as the nearest double. This is CPython's `double_round`.
pub fn round_float(x: f64, places: i64) -> f64 {
    if x.is_nan() || x.is_infinite() || x == 0.0 {
        return x;
    }
    let whole = round_at(&exact(x), places);
    if whole.is_empty() {
        return if x.is_sign_negative() { -0.0 } else { 0.0 };
    }
    read_float(&format!("{}{}e{}", sign(x), digit_text(&whole), -places))
}

/// `round(x)` for a float: the nearest whole number, half to even, as Python prints that `int`. Python refuses to
/// round an infinity or a NaN; here they are written as `format` writes them.
pub fn round_whole(x: f64) -> String {
    if let Some(text) = special(x) {
        return text;
    }
    let whole = round_at(&exact(x), 0);
    if whole.is_empty() {
        return String::from("0");
    }
    format!("{}{}", sign(x), digit_text(&whole))
}

/// A number of Python: an `int` (within 128 bits here) or a `float`, with Python's arithmetic between the two.
#[derive(Clone, Copy)]
pub enum Num {
    Int(i128),
    Float(f64),
}

impl Num {
    pub fn float(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(x) => x,
        }
    }

    pub fn add(self, other: Num) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(a + b),
            _ => Num::Float(self.float() + other.float()),
        }
    }

    pub fn sub(self, other: Num) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(a - b),
            _ => Num::Float(self.float() - other.float()),
        }
    }

    pub fn mul(self, other: Num) -> Num {
        match (self, other) {
            (Num::Int(a), Num::Int(b)) => Num::Int(a * b),
            _ => Num::Float(self.float() * other.float()),
        }
    }

    /// `a / b`, always a float. Two ints are each read as a double first, which is exact below 2^53.
    pub fn div(self, other: Num) -> Num {
        Num::Float(self.float() / other.float())
    }

    pub fn abs(self) -> Num {
        match self {
            Num::Int(a) => Num::Int(if a < 0 { -a } else { a }),
            Num::Float(x) => Num::Float(if x < 0.0 { -x } else if x == 0.0 { 0.0 } else { x }),
        }
    }

    pub fn is_zero(self) -> bool {
        match self {
            Num::Int(a) => a == 0,
            Num::Float(x) => x == 0.0,
        }
    }

    /// `str(n)` and `repr(n)`.
    pub fn text(self) -> String {
        match self {
            Num::Int(a) => format!("{}", a),
            Num::Float(x) => float_repr(x),
        }
    }
}
