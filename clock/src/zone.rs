//! The offset from UTC of local time at an instant, as the C library's `localtime` finds it, which is what Python's
//! `datetime.now().astimezone()` and `date.today()` use.
//!
//! The zone is `$TZ` if it is set: empty is UTC, a name is a file under `/usr/share/zoneinfo` (a leading `:` is
//! dropped), and a text that names no file is a POSIX TZ rule. Without `$TZ` it is the file `/etc/localtime`.
//!
//! A zone file is TZif (RFC 8536, "The Time Zone Information Format", 2019). Its transitions say which local time
//! type holds from each instant. Before the first transition, or with none, the first type that is not daylight
//! time holds, as glibc's `__tzfile_compute` chooses. After the last, the rule in the file's footer holds: a POSIX TZ
//! rule (POSIX.1-2017, section 8.3, `TZ`), worked out for the instant's year as glibc's `__tz_compute` does.

use crate::civil::{days_from_civil, floor_div, is_leap, month_days};

/// When a rule's change falls: day `n` of 1 to 365 with no 29 February (`Jn`), day `n` of 0 to 365 (`n`), or day
/// `d` (0 Sunday) of week `w` (1 to 5, 5 the last) of month `m` (`Mm.w.d`). Then the local time of day, in seconds.
#[derive(Clone, Copy)]
pub enum Date {
    Julian(i64),
    Day(i64),
    Month(i64, i64, i64),
}

#[derive(Clone, Copy)]
pub struct Change {
    pub date: Date,
    pub seconds: i64,
}

/// A POSIX TZ rule. Offsets are seconds east of UTC (the text writes them west).
#[derive(Clone, Copy)]
pub struct Rule {
    pub standard: i64,
    pub daylight: Option<(i64, Change, Change)>,
}

/// A zone: its transitions (instants, and the type each starts), its types (offset east, daylight or not), and the
/// footer's rule.
#[derive(Clone)]
pub struct Zone {
    pub transitions: Vec<(i64, usize)>,
    pub types: Vec<(i64, bool)>,
    pub rule: Option<Rule>,
    /// A zone given only as a rule, in `$TZ`: the rule holds at every instant.
    pub rule_only: bool,
}

struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        if self.at + count > self.bytes.len() {
            return Err(String::from("the zone file ends too soon"));
        }
        let part = &self.bytes[self.at..self.at + count];
        self.at += count;
        Ok(part)
    }

    fn number(&mut self, size: usize) -> Result<i64, String> {
        let part = self.take(size)?;
        let mut value: i64 = 0;
        for byte in part {
            value = value * 256 + *byte as i64;
        }
        // Two's complement, for 4 or 8 bytes.
        if size == 4 && value >= 1i64 << 31 {
            value -= 1i64 << 32;
        }
        Ok(value)
    }

    fn signed8(&mut self) -> Result<i64, String> {
        let part = self.take(8)?;
        let mut value: u64 = 0;
        for byte in part {
            value = (value << 8) | *byte as u64;
        }
        Ok(value as i64)
    }
}

struct Counts {
    isut: usize,
    isstd: usize,
    leap: usize,
    time: usize,
    types: usize,
    chars: usize,
}

fn counts(reader: &mut Bytes) -> Result<(u8, Counts), String> {
    let magic = reader.take(4)?;
    if magic != b"TZif" {
        return Err(String::from("not a zone file"));
    }
    let version = reader.take(1)?[0];
    reader.take(15)?;
    let mut six = [0usize; 6];
    let mut i = 0;
    while i < 6 {
        six[i] = reader.number(4)? as usize;
        i += 1;
    }
    Ok((version, Counts { isut: six[0], isstd: six[1], leap: six[2], time: six[3], types: six[4], chars: six[5] }))
}

/// Reads a TZif file.
pub fn read_tzif(bytes: &[u8]) -> Result<Zone, String> {
    let mut reader = Bytes { bytes, at: 0 };
    let (version, first) = counts(&mut reader)?;
    let mut wide = 4;
    let mut have = first;
    if version >= b'2' {
        // Skip the version 1 data, then read the version 2 header and its 64-bit data.
        let skip = have.time * 5 + have.types * 6 + have.chars + have.leap * 8 + have.isstd + have.isut;
        reader.take(skip)?;
        let (_, second) = counts(&mut reader)?;
        have = second;
        wide = 8;
    }
    let mut instants = Vec::new();
    let mut i = 0;
    while i < have.time {
        instants.push(if wide == 8 { reader.signed8()? } else { reader.number(4)? });
        i += 1;
    }
    let mut kinds = Vec::new();
    i = 0;
    while i < have.time {
        kinds.push(reader.take(1)?[0] as usize);
        i += 1;
    }
    let mut types = Vec::new();
    i = 0;
    while i < have.types {
        let offset = reader.number(4)?;
        let daylight = reader.take(1)?[0] != 0;
        reader.take(1)?;
        types.push((offset, daylight));
        i += 1;
    }
    if types.is_empty() {
        return Err(String::from("the zone file has no local time type"));
    }
    let mut transitions = Vec::new();
    i = 0;
    while i < instants.len() {
        if kinds[i] >= types.len() {
            return Err(String::from("the zone file names a type it lacks"));
        }
        transitions.push((instants[i], kinds[i]));
        i += 1;
    }
    let mut rule = None;
    if version >= b'2' {
        reader.take(have.chars + have.leap * (wide + 4) + have.isstd + have.isut)?;
        let rest = &bytes[reader.at..];
        if rest.len() >= 2 && rest[0] == b'\n' {
            let mut end = 1;
            while end < rest.len() && rest[end] != b'\n' {
                end += 1;
            }
            if let Ok(text) = core::str::from_utf8(&rest[1..end]) {
                if !text.is_empty() {
                    rule = parse_rule(text).ok();
                }
            }
        }
    }
    Ok(Zone { transitions, types, rule, rule_only: false })
}

struct Text<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Text<'a> {
    fn peek(&self) -> u8 {
        if self.at < self.bytes.len() { self.bytes[self.at] } else { 0 }
    }

    fn name(&mut self) -> Result<(), String> {
        if self.peek() == b'<' {
            self.at += 1;
            while self.at < self.bytes.len() && self.bytes[self.at] != b'>' {
                self.at += 1;
            }
            if self.peek() != b'>' {
                return Err(String::from("a zone name with no >"));
            }
            self.at += 1;
            return Ok(());
        }
        let start = self.at;
        while self.peek().is_ascii_alphabetic() {
            self.at += 1;
        }
        if self.at - start < 3 {
            return Err(String::from("a zone name shorter than three letters"));
        }
        Ok(())
    }

    fn whole(&mut self) -> Result<i64, String> {
        let start = self.at;
        let mut value: i64 = 0;
        while self.peek().is_ascii_digit() && self.at - start < 6 {
            value = value * 10 + (self.peek() - b'0') as i64;
            self.at += 1;
        }
        if self.at == start {
            return Err(String::from("a number is missing in the zone rule"));
        }
        Ok(value)
    }

    /// `[+-]hh[:mm[:ss]]`, in seconds, with its sign.
    fn time(&mut self) -> Result<i64, String> {
        let mut sign = 1;
        if self.peek() == b'+' {
            self.at += 1;
        } else if self.peek() == b'-' {
            sign = -1;
            self.at += 1;
        }
        let mut seconds = self.whole()? * 3600;
        if self.peek() == b':' {
            self.at += 1;
            seconds += self.whole()? * 60;
            if self.peek() == b':' {
                self.at += 1;
                seconds += self.whole()?;
            }
        }
        Ok(sign * seconds)
    }

    fn change(&mut self) -> Result<Change, String> {
        let date = if self.peek() == b'J' {
            self.at += 1;
            Date::Julian(self.whole()?)
        } else if self.peek() == b'M' {
            self.at += 1;
            let month = self.whole()?;
            if self.peek() != b'.' {
                return Err(String::from("a month rule with no week"));
            }
            self.at += 1;
            let week = self.whole()?;
            if self.peek() != b'.' {
                return Err(String::from("a month rule with no day"));
            }
            self.at += 1;
            let day = self.whole()?;
            if month < 1 || month > 12 || week < 1 || week > 5 || day > 6 {
                return Err(String::from("a month rule out of range"));
            }
            Date::Month(month, week, day)
        } else {
            Date::Day(self.whole()?)
        };
        let mut seconds = 7200;
        if self.peek() == b'/' {
            self.at += 1;
            seconds = self.time()?;
        }
        Ok(Change { date, seconds })
    }
}

/// Reads a POSIX TZ rule: `std offset [dst [offset] [,start[/time],end[/time]]]`.
pub fn parse_rule(text: &str) -> Result<Rule, String> {
    let mut reader = Text { bytes: text.as_bytes(), at: 0 };
    reader.name()?;
    let standard = -reader.time()?;
    if reader.at >= reader.bytes.len() {
        return Ok(Rule { standard, daylight: None });
    }
    reader.name()?;
    let mut daylight = standard + 3600;
    if reader.peek() != b',' && reader.at < reader.bytes.len() {
        daylight = -reader.time()?;
    }
    let (start, end) = if reader.peek() == b',' {
        reader.at += 1;
        let start = reader.change()?;
        if reader.peek() != b',' {
            return Err(String::from("a zone rule with no end"));
        }
        reader.at += 1;
        (start, reader.change()?)
    } else {
        // glibc's default when the rule gives no dates: the United States' since 2007.
        (Change { date: Date::Month(3, 2, 0), seconds: 7200 }, Change { date: Date::Month(11, 1, 0), seconds: 7200 })
    };
    if reader.at != reader.bytes.len() {
        return Err(String::from("something after the zone rule"));
    }
    Ok(Rule { standard, daylight: Some((daylight, start, end)) })
}

/// The instant a change falls in `year`, given the offset that holds before it (glibc's `compute_change`).
fn change_at(change: &Change, year: i64, before: i64) -> i64 {
    let mut t = days_from_civil(year, 1, 1) * 86400;
    match change.date {
        Date::Julian(n) => {
            t += (n - 1) * 86400;
            if is_leap(year) && n >= 60 {
                t += 86400;
            }
        }
        Date::Day(n) => t += n * 86400,
        Date::Month(month, week, day) => {
            let mut m = 1;
            while m < month {
                t += month_days(year, m) * 86400;
                m += 1;
            }
            // Zeller's congruence: the day of the week of the month's first day.
            let m1 = (month + 9) % 12 + 1;
            let yy0 = if month <= 2 { year - 1 } else { year };
            let yy1 = yy0 / 100;
            let yy2 = yy0 % 100;
            let mut dow = ((26 * m1 - 2) / 10 + 1 + yy2 + yy2 / 4 + yy1 / 4 - 2 * yy1) % 7;
            if dow < 0 {
                dow += 7;
            }
            let mut d = day - dow;
            if d < 0 {
                d += 7;
            }
            let mut i = 1;
            while i < week {
                if d + 7 >= month_days(year, month) {
                    break;
                }
                d += 7;
                i += 1;
            }
            t += d * 86400;
        }
    }
    t - before + change.seconds
}

/// The offset east of UTC that `rule` gives at the instant `t` (glibc's `__tz_compute`).
pub fn rule_offset(rule: &Rule, t: i64) -> i64 {
    let Some((daylight, start, end)) = rule.daylight else {
        return rule.standard;
    };
    let (days, _) = floor_div(t, 86400);
    let (year, _, _) = crate::civil::civil_from_days(days);
    let begins = change_at(&start, year, rule.standard);
    let ends = change_at(&end, year, daylight);
    let in_daylight = if begins > ends { t < ends || t >= begins } else { t >= begins && t < ends };
    if in_daylight { daylight } else { rule.standard }
}

/// The offset east of UTC that `zone` gives at the instant `t`, in seconds since 1970-01-01 UTC.
pub fn offset_at(zone: &Zone, t: i64) -> i64 {
    if zone.rule_only {
        if let Some(rule) = &zone.rule {
            return rule_offset(rule, t);
        }
    }
    let count = zone.transitions.len();
    if count == 0 || t < zone.transitions[0].0 {
        let mut i = 0;
        while i < zone.types.len() && zone.types[i].1 {
            i += 1;
        }
        if i == zone.types.len() {
            i = 0;
        }
        return zone.types[i].0;
    }
    if t >= zone.transitions[count - 1].0 {
        if let Some(rule) = &zone.rule {
            return rule_offset(rule, t);
        }
        return zone.types[zone.transitions[count - 1].1].0;
    }
    // The last transition at or before `t`.
    let mut low = 0;
    let mut high = count - 1;
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if zone.transitions[middle].0 <= t {
            low = middle;
        } else {
            high = middle;
        }
    }
    zone.types[zone.transitions[low].1].0
}

/// The zone this program runs in: `$TZ`, or `/etc/localtime`. A zone that can't be read is UTC, as for glibc.
pub fn local_zone() -> Zone {
    let utc = Zone { transitions: Vec::new(), types: vec![(0, false)], rule: None, rule_only: false };
    let named = match std::env::var("TZ") {
        Ok(value) => Some(value),
        Err(_) => None,
    };
    let path = match &named {
        None => String::from("/etc/localtime"),
        Some(value) => {
            let name = match value.strip_prefix(':') {
                Some(rest) => rest,
                None => value.as_str(),
            };
            if name.is_empty() {
                return utc;
            }
            if name.starts_with('/') { String::from(name) } else { format!("/usr/share/zoneinfo/{}", name) }
        }
    };
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(zone) = read_tzif(&bytes) {
            return zone;
        }
    }
    if let Some(value) = &named {
        if let Ok(rule) = parse_rule(value) {
            return Zone { transitions: Vec::new(), types: vec![(rule.standard, false)], rule: Some(rule), rule_only: true };
        }
    }
    utc
}
