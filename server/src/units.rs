//! Decimal numbers in the protocol, and whole numbers inside. Nothing is rounded.

/// Reads a decimal number as a whole count of its last place, such as millimetres with 6 places as nanometres.
/// It is exact: any further decimal has to be 0.
pub fn decimal(text: &str, places: u32) -> Option<i64> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let negative = bytes.len() > 0 && bytes[0] == b'-';
    if negative {
        i = 1;
    }
    let mut value: i64 = 0;
    let mut digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value * 10 + (bytes[i] - b'0') as i64;
        digits += 1;
        if digits > 10 {
            return None;
        }
        i += 1;
    }
    if digits == 0 {
        return None;
    }
    let mut read = 0;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            let digit = (bytes[i] - b'0') as i64;
            if read < places {
                value = value * 10 + digit;
                read += 1;
            } else if digit != 0 {
                return None;
            }
            i += 1;
        }
    }
    if i < bytes.len() {
        return None;
    }
    while read < places {
        value *= 10;
        read += 1;
    }
    Some(if negative { -value } else { value })
}

/// Writes such a count as a decimal number, with no needless zeros.
pub fn plain(value: i64, places: u32) -> String {
    let size = if value < 0 { -value } else { value };
    let mut unit: i64 = 1;
    let mut i = 0;
    while i < places {
        unit *= 10;
        i += 1;
    }
    let mut text = String::new();
    if value < 0 {
        text.push('-');
    }
    text.push_str(&format!("{}", size / unit));
    let mut rest = size % unit;
    if rest > 0 {
        text.push('.');
        unit /= 10;
        while rest > 0 {
            text.push((b'0' + (rest / unit) as u8) as char);
            rest %= unit;
            unit /= 10;
        }
    }
    text
}

/// Nanometres as millimetres.
pub fn millimetres(value: i64) -> String {
    plain(value, 6)
}

/// Microvolts as volts.
pub fn volts(value: i64) -> String {
    plain(value, 6)
}

/// Milliamperes as amperes.
pub fn amps(value: i64) -> String {
    plain(value, 3)
}

/// Milliohms as ohms.
pub fn ohms(value: i64) -> String {
    plain(value, 3)
}
