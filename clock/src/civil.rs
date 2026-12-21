//! Days since 1970-01-01 and the proleptic Gregorian calendar, both ways.
//!
//! The algorithms are H. Hinnant's `days_from_civil` and `civil_from_days` ("chrono-Compatible Low-Level Date
//! Algorithms", 2013, http://howardhinnant.github.io/date_algorithms.html): a year is counted from March, so that the
//! leap day is the last day of its year, and 400 years (an era) are 146097 days.

/// Whether `year` has a 29 February.
pub fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// The days in a month.
pub fn month_days(year: i64, month: i64) -> i64 {
    if month == 2 {
        return if is_leap(year) { 29 } else { 28 };
    }
    if month == 4 || month == 6 || month == 9 || month == 11 { 30 } else { 31 }
}

/// Days from 1970-01-01 to `year`-`month`-`day`.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let year_of_era = y - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146097 + day_of_era - 719468
}

/// The date `days` after 1970-01-01: year, month (1 to 12) and day (1 to 31).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let day_of_era = z - era * 146097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    let y = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// The day of the week, 0 for Sunday: 1970-01-01 was a Thursday.
pub fn weekday(days: i64) -> i64 {
    let w = (days + 4) % 7;
    if w < 0 { w + 7 } else { w }
}

/// `a` divided by `b` > 0, rounded down, and what is left (0 to b - 1).
pub fn floor_div(a: i64, b: i64) -> (i64, i64) {
    let q = a / b;
    let r = a % b;
    if r < 0 { (q - 1, r + b) } else { (q, r) }
}
