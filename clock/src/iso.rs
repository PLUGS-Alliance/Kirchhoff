//! ISO 8601 dates and times as Python 3.11's `datetime` writes them (`isoformat`) and reads them (`fromisoformat`,
//! after its C module `_datetimemodule.c`). An instant is counted in microseconds, as Python's `datetime` counts it.

use crate::civil::{civil_from_days, days_from_civil, floor_div, month_days, weekday};

/// A date and time read from a text: microseconds since 1970-01-01 00:00 of its own clock, and its offset east of
/// UTC in microseconds if it has one (an aware `datetime`) or `None` (a naive one).
#[derive(Clone, Copy)]
pub struct Moment {
    pub local: i128,
    pub offset: Option<i128>,
}

impl Moment {
    /// Microseconds since 1970-01-01 00:00 UTC, for an aware moment.
    pub fn utc(&self) -> i128 {
        match self.offset {
            Some(offset) => self.local - offset,
            None => self.local,
        }
    }
}

fn two(value: i64) -> String {
    if value < 10 { format!("0{}", value) } else { format!("{}", value) }
}

/// `datetime.isoformat()` of an aware time with no microseconds: `2026-12-20T23:13:38-06:00`, and `+HH:MM:SS` if the
/// offset has seconds.
pub fn write(seconds_utc: i64, offset: i64) -> String {
    let (days, of_day) = floor_div(seconds_utc + offset, 86400);
    let (year, month, day) = civil_from_days(days);
    let sign = if offset < 0 { '-' } else { '+' };
    let size = if offset < 0 { -offset } else { offset };
    let mut zone = format!("{}{}:{}", sign, two(size / 3600), two(size / 60 % 60));
    if size % 60 != 0 {
        zone = format!("{}:{}", zone, two(size % 60));
    }
    let year_text = format!("{}", year);
    let mut padded = String::new();
    let mut i = year_text.len();
    while i < 4 {
        padded.push('0');
        i += 1;
    }
    padded.push_str(&year_text);
    format!(
        "{}-{}-{}T{}:{}:{}{}",
        padded,
        two(month),
        two(day),
        two(of_day / 3600),
        two(of_day / 60 % 60),
        two(of_day % 60),
        zone
    )
}

/// `str(date)`: `YYYY-MM-DD`.
pub fn write_date(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    let year_text = format!("{}", year);
    let mut padded = String::new();
    let mut i = year_text.len();
    while i < 4 {
        padded.push('0');
        i += 1;
    }
    padded.push_str(&year_text);
    format!("{}-{}-{}", padded, two(month), two(day))
}

fn digits(bytes: &[u8], from: usize, count: usize) -> Result<i64, ()> {
    if from + count > bytes.len() {
        return Err(());
    }
    let mut value: i64 = 0;
    let mut i = from;
    while i < from + count {
        if !bytes[i].is_ascii_digit() {
            return Err(());
        }
        value = value * 10 + (bytes[i] - b'0') as i64;
        i += 1;
    }
    Ok(value)
}

/// The date of ISO year `year`, week `week` (1 to 53) and day `day` (1 Monday to 7).
fn from_week(year: i64, week: i64, day: i64) -> Result<i64, ()> {
    if year < 1 || year > 9999 || week < 1 || day < 1 || day > 7 {
        return Err(());
    }
    if week == 53 {
        // Only a year that starts on a Thursday, or a leap year that starts on a Wednesday, has 53 weeks.
        let first = weekday(days_from_civil(year, 1, 1));
        let leap = crate::civil::is_leap(year);
        if !(first == 4 || (first == 3 && leap)) {
            return Err(());
        }
    } else if week > 53 {
        return Err(());
    }
    // The Monday of week 1 is the Monday of the week that holds 4 January.
    let fourth = days_from_civil(year, 1, 4);
    let monday = fourth - (weekday(fourth) + 6) % 7;
    Ok(monday + (week - 1) * 7 + (day - 1))
}

/// A date's text of 7, 8 or 10 characters: `YYYY-MM-DD`, `YYYYMMDD`, `YYYY-Www`, `YYYYWww`, `YYYY-Www-D`, `YYYYWwwD`.
fn date_part(bytes: &[u8]) -> Result<i64, ()> {
    let year = digits(bytes, 0, 4)?;
    let has_dash = bytes.len() > 4 && bytes[4] == b'-';
    let mut at = if has_dash { 5 } else { 4 };
    if at < bytes.len() && bytes[at] == b'W' {
        at += 1;
        let week = digits(bytes, at, 2)?;
        at += 2;
        let mut day = 1;
        if bytes.len() > at {
            if (bytes[at] == b'-') != has_dash {
                return Err(());
            }
            if has_dash {
                at += 1;
            }
            day = digits(bytes, at, 1)?;
            at += 1;
        }
        if at != bytes.len() {
            return Err(());
        }
        return from_week(year, week, day);
    }
    let month = digits(bytes, at, 2)?;
    at += 2;
    if (at < bytes.len() && bytes[at] == b'-') != has_dash {
        return Err(());
    }
    if has_dash {
        at += 1;
    }
    let day = digits(bytes, at, 2)?;
    if at + 2 != bytes.len() {
        return Err(());
    }
    if year < 1 || month < 1 || month > 12 || day < 1 || day > month_days(year, month) {
        return Err(());
    }
    Ok(days_from_civil(year, month, day))
}

/// `date.fromisoformat(text)`: the days since 1970-01-01, or Python's message.
pub fn read_date(text: &str) -> Result<i64, String> {
    let bytes = text.as_bytes();
    let refused = format!("Invalid isoformat string: {}", pyrepr(text));
    if bytes.len() != 7 && bytes.len() != 8 && bytes.len() != 10 {
        return Err(refused);
    }
    match date_part(bytes) {
        Ok(days) => Ok(days),
        Err(()) => Err(refused),
    }
}

/// Python's `repr` of a text of ASCII, for a message.
fn pyrepr(text: &str) -> String {
    if text.contains('\'') && !text.contains('"') {
        format!("\"{}\"", text)
    } else {
        format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// Where the date ends in a date and time (`_find_isoformat_datetime_separator`).
fn separator(bytes: &[u8]) -> Result<usize, ()> {
    let len = bytes.len();
    if len == 7 {
        return Ok(7);
    }
    if bytes[4] == b'-' {
        if bytes[5] == b'W' {
            if len > 8 && bytes[8] == b'-' {
                if len == 9 {
                    return Err(());
                }
                if len > 10 && bytes[10].is_ascii_digit() {
                    return Ok(8);
                }
                return Ok(10);
            }
            return Ok(8);
        }
        return Ok(10);
    }
    if bytes[4] == b'W' {
        let mut at = 7;
        while at < len && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at < 9 {
            return Ok(at);
        }
        return Ok(if at % 2 == 0 { 7 } else { 8 });
    }
    Ok(8)
}

/// `HH[:MM[:SS[.ffffff]]]`, with or without the colons, as microseconds (`_parse_hh_mm_ss_ff`).
fn clock_part(bytes: &[u8]) -> Result<i128, ()> {
    let len = bytes.len();
    let mut parts = [0i64; 3];
    let mut at = 0;
    let mut has_colon = false;
    let mut part = 0;
    while part < 3 {
        if len - at < 2 {
            return Err(());
        }
        parts[part] = digits(bytes, at, 2)?;
        at += 2;
        let next = if at < len { bytes[at] } else { 0 };
        if part == 0 {
            has_colon = next == b':';
        }
        if at >= len || part >= 2 {
            break;
        }
        if has_colon && next != b':' {
            return Err(());
        }
        if has_colon {
            at += 1;
        }
        part += 1;
    }
    let mut micro: i64 = 0;
    if at < len {
        if bytes[at] != b'.' && bytes[at] != b',' {
            return Err(());
        }
        at += 1;
        let left = len - at;
        let take = if left >= 6 { 6 } else { left };
        if take == 0 {
            return Err(());
        }
        micro = digits(bytes, at, take)?;
        let mut k = take;
        while k < 6 {
            micro *= 10;
            k += 1;
        }
        let mut i = at + take;
        while i < len {
            if !bytes[i].is_ascii_digit() {
                return Err(());
            }
            i += 1;
        }
    }
    if parts[0] > 23 || parts[1] > 59 || parts[2] > 59 {
        return Err(());
    }
    Ok(((parts[0] * 3600 + parts[1] * 60 + parts[2]) as i128) * 1_000_000 + micro as i128)
}

fn time_part(bytes: &[u8]) -> Result<(i128, Option<i128>), ()> {
    if bytes.len() < 2 {
        return Err(());
    }
    // The first '-', else the first '+', else the first 'Z' (Python's `find`, in that order).
    let find = |c: u8| -> Option<usize> {
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == c {
                return Some(i);
            }
            i += 1;
        }
        None
    };
    let zone_at = match find(b'-') {
        Some(at) => Some(at),
        None => match find(b'+') {
            Some(at) => Some(at),
            None => find(b'Z'),
        },
    };
    let Some(at) = zone_at else {
        return Ok((clock_part(bytes)?, None));
    };
    let time = clock_part(&bytes[..at])?;
    if at + 1 == bytes.len() && bytes[at] == b'Z' {
        return Ok((time, Some(0)));
    }
    let zone = &bytes[at + 1..];
    if zone.len() == 0 || zone.len() == 1 || zone.len() == 3 {
        return Err(());
    }
    let size = clock_part(zone)?;
    let offset = if bytes[at] == b'-' { -size } else { size };
    Ok((time, Some(offset)))
}

/// `datetime.fromisoformat(text)`, or Python's message.
pub fn read(text: &str) -> Result<Moment, String> {
    let bytes = text.as_bytes();
    let refused = format!("Invalid isoformat string: {}", pyrepr(text));
    if bytes.len() < 7 || !text.is_ascii() {
        return Err(refused);
    }
    let Ok(cut) = separator(bytes) else {
        return Err(refused);
    };
    let date_end = if cut > bytes.len() { bytes.len() } else { cut };
    let Ok(days) = date_part(&bytes[..date_end]) else {
        return Err(refused);
    };
    let mut local = days as i128 * 86_400_000_000;
    let mut offset = None;
    if cut + 1 < bytes.len() {
        match time_part(&bytes[cut + 1..]) {
            Ok((time, zone)) => {
                local += time;
                offset = zone;
            }
            Err(()) => return Err(refused),
        }
    }
    if let Some(size) = offset {
        if size <= -86_400_000_000 || size >= 86_400_000_000 {
            return Err(refused);
        }
    }
    Ok(Moment { local, offset })
}
