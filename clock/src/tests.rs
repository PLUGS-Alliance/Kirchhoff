//! The answers here are the C library's (`date -d ... +%z` under each `TZ`) and Python 3.11's, from a run of each.

use crate::civil::{civil_from_days, days_from_civil, weekday};
use crate::iso::{read, read_date, write, write_date};
use crate::zone::{offset_at, parse_rule, read_tzif, Zone};

#[test]
fn days_and_dates_agree() {
    assert!(days_from_civil(1970, 1, 1) == 0);
    assert!(days_from_civil(2026, 12, 20) == 20807);
    assert!(days_from_civil(2000, 3, 1) == 11017);
    assert!(days_from_civil(1, 1, 1) == -719162);
    let mut days = -800000;
    while days < 3000000 {
        let (y, m, d) = civil_from_days(days);
        assert!(days_from_civil(y, m, d) == days);
        days += 997;
    }
    assert!(weekday(days_from_civil(2026, 12, 20)) == 0);
}

#[test]
fn moments_are_written_as_python_writes_them() {
    // datetime.fromtimestamp(1798780418, timezone(timedelta(hours=-6))).isoformat()
    assert!(write(1798780418, -21600).as_str() == "2026-12-31T23:13:38-06:00");
    assert!(write(0, 0).as_str() == "1970-01-01T00:00:00+00:00");
    assert!(write(0, 19800).as_str() == "1970-01-01T05:30:00+05:30");
    assert!(write(0, -3601).as_str() == "1969-12-31T22:59:59-01:00:01");
    assert!(write_date(20807).as_str() == "2026-12-20");
}

#[test]
fn moments_are_read_as_python_reads_them() {
    let Ok(m) = read("2026-12-20T23:13:38-06:00") else { panic!("not read") };
    assert!(m.offset == Some(-21_600_000_000));
    assert!(m.utc() == 1797830018i128 * 1_000_000);
    let Ok(a) = read("2026-12-20T02:14:59-06:00") else { panic!("not read") };
    let Ok(b) = read("2026-12-20T02:22:31-06:00") else { panic!("not read") };
    assert!(b.utc() - a.utc() == 452_000_000);
    let Ok(z) = read("2026-12-20 08:14:59.5Z") else { panic!("not read") };
    assert!(z.offset == Some(0) && z.utc() - a.utc() == 500_000);
    let Ok(naive) = read("2026-12-20") else { panic!("not read") };
    assert!(naive.offset.is_none());
    assert!(read("2026-13-01").is_err());
    assert!(read("yesterday").is_err());
    let Err(said) = read("02:14") else { panic!("read") };
    assert!(said.as_str() == "Invalid isoformat string: '02:14'");
    assert!(read_date("2026-12-20") == Ok(20807));
    assert!(read_date("20261220") == Ok(20807));
    assert!(read_date("2026-W51-7") == Ok(20807));
    assert!(read_date("2026-02-29").is_err());
    assert!(read_date("").is_err());
}

#[test]
fn rules_give_the_offsets_that_glibc_gives() {
    // TZ=MST7MDT,M3.2.0,M11.1.0: daylight time from 8 March 2026 09:00 UTC to 1 November 2026 08:00 UTC.
    let Ok(rule) = parse_rule("MST7MDT,M3.2.0,M11.1.0") else { panic!("not read") };
    let zone = Zone { transitions: Vec::new(), types: vec![(-25200, false)], rule: Some(rule), rule_only: true };
    let start = days_from_civil(2026, 3, 8) * 86400 + 9 * 3600;
    let end = days_from_civil(2026, 11, 1) * 86400 + 8 * 3600;
    assert!(offset_at(&zone, start - 1) == -25200);
    assert!(offset_at(&zone, start) == -21600);
    assert!(offset_at(&zone, end - 1) == -21600);
    assert!(offset_at(&zone, end) == -25200);
    // Southern: TZ=AEST-10AEDT,M10.1.0,M4.1.0/3. Daylight from 4 October 2026 16:00 UTC; ends 4 April 2027 16:00 UTC.
    let Ok(south) = parse_rule("AEST-10AEDT,M10.1.0,M4.1.0/3") else { panic!("not read") };
    let zone = Zone { transitions: Vec::new(), types: vec![(36000, false)], rule: Some(south), rule_only: true };
    let begins = days_from_civil(2026, 10, 3) * 86400 + 16 * 3600;
    assert!(offset_at(&zone, begins - 1) == 36000);
    assert!(offset_at(&zone, begins) == 39600);
    let ends = days_from_civil(2027, 4, 3) * 86400 + 16 * 3600;
    assert!(offset_at(&zone, ends - 1) == 39600);
    assert!(offset_at(&zone, ends) == 36000);
    let Ok(fixed) = parse_rule("<-06>6") else { panic!("not read") };
    assert!(fixed.standard == -21600 && fixed.daylight.is_none());
    assert!(read_tzif(b"not a zone").is_err());
}
