//! The local clock, as Python's `datetime` reads it: the system's time, the offset of the zone this program runs in,
//! and dates and times in ISO 8601 as `datetime` writes and reads them.
//!
//! `civil` turns days into dates and back, `zone` finds the offset at an instant from TZif files and POSIX TZ rules,
//! `iso` writes and reads the texts. Only `now`, `now_text` and `today` here read the clock and the zone's file.

pub mod civil;
pub mod iso;
pub mod zone;

#[cfg(test)]
mod tests;

/// Seconds since 1970-01-01 UTC, and the microseconds past them.
pub fn now() -> (i64, i64) {
    let Ok(since) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return (0, 0);
    };
    (since.as_secs() as i64, since.subsec_micros() as i64)
}

/// `datetime.datetime.now().astimezone().replace(microsecond=0).isoformat()`: `2026-12-20T23:13:38-06:00`.
pub fn now_text() -> String {
    let (seconds, _) = now();
    let offset = zone::offset_at(&zone::local_zone(), seconds);
    iso::write(seconds, offset)
}

/// `datetime.date.today()`, as days since 1970-01-01.
pub fn today() -> i64 {
    let (seconds, _) = now();
    let offset = zone::offset_at(&zone::local_zone(), seconds);
    let (days, _) = civil::floor_div(seconds + offset, 86400);
    days
}
