//! A case of the home station: the station's file, `stations/home-gridlabd.json`, names its houses, its weather, its
//! limits and its planted faults; one case of it is a house, a weather, a start and a length.
//!
//! Every figure comes from a file. The paths in the station's file are from the repository's root, which is the
//! folder above the station's own folder.

use crate::figure::{amount, figure, quantity, temperature, text};
use crate::place::{differs, house, load};
use home::house::{etp, Properties};
use home::run::{Case, Heating};
use json::Json;

/// What the judge allows, from the station's `limits`.
pub struct Limits {
    /// The four parameters, as a part of GridLAB-D's.
    pub parameters: f64,
    /// The air and the mass at each record, K, for a house that floats and for one under its thermostat.
    pub floating: f64,
    pub controlled: f64,
    /// Each start and stop of the heating, s.
    pub switch: i64,
    /// The heat over the run, as a part of GridLAB-D's.
    pub heat: f64,
    /// Two runs of the port are the same answer when no record differs by more than this, K.
    pub same: f64,
}

/// How a planted fault changes its target.
#[derive(Clone, Copy)]
pub enum Change {
    Times(f64),
    Set(f64),
    Add(f64),
}

/// One planted fault, from the station's `faults`.
pub struct Fault {
    pub id: String,
    pub says: String,
    pub target: String,
    pub change: Change,
    /// Planted only in a case whose thermostat acts.
    pub controlled_only: bool,
}

pub struct Found {
    pub name: String,
    pub properties: Properties,
    pub case: Case,
    /// The first hour of the weather, as GridLAB-D's clock writes it, `YYYY-MM-DD`.
    pub date: (i64, i64, i64),
    /// Whether the thermostat acts, so that switches are judged.
    pub controlled: bool,
    pub limits: Limits,
    pub faults: Vec<Fault>,
    /// The files the case rests on, from the repository's root.
    pub files: Vec<String>,
    /// How far above the heating's setpoint GridLAB-D's cooling setpoint is put, K, so that it never cools.
    pub cooling_above_heating: f64,
    /// GridLAB-D's clock's time zone. It must keep no daylight time, or its records' times would jump an hour.
    pub clock_zone: String,
}

fn need<T>(v: Option<T>, what: &str) -> Result<T, String> {
    match v {
        Some(x) => Ok(x),
        None => Err(format!("{} is missing", what)),
    }
}

fn part<'a>(j: &'a Json, key: &str) -> Result<&'a Json, String> {
    match j.get(key) {
        Some(p) => Ok(p),
        None => Err(format!("{} is missing", key)),
    }
}

fn seconds(v: f64, what: &str) -> Result<i64, String> {
    if !(v > 0.0) || v != v.floor() {
        return Err(format!("{} is not a whole number of seconds above 0", what));
    }
    Ok(v as i64)
}

/// The root of the repository, from the station's path: the folder above the station's folder, ending in a slash.
pub fn root_of(station: &str) -> String {
    let parts: Vec<&str> = station.split('/').collect();
    if parts.len() <= 2 {
        return String::new();
    }
    let mut root = String::new();
    let mut k = 0;
    while k + 2 < parts.len() {
        root.push_str(parts[k]);
        root.push('/');
        k += 1;
    }
    root
}

/// The ids of the station's cases.
pub fn cases(station: &str) -> Result<Vec<String>, String> {
    let s = load("", station)?;
    let mut ids = Vec::new();
    match s.get("cases") {
        Some(Json::List(items)) => {
            for item in items.iter() {
                ids.push(need(text(item, "id")?, "a case's id")?);
            }
        }
        _ => return Err(String::from("the station has no cases")),
    }
    Ok(ids)
}

/// A day written `YYYY-MM-DD`.
fn ymd(text: &str, what: &str) -> Result<(i64, i64, i64), String> {
    let bits: Vec<&str> = text.split('-').collect();
    if text.len() != 10 || bits.len() != 3 {
        return Err(format!("{} is not YYYY-MM-DD", what));
    }
    let mut out = [0i64; 3];
    let mut k = 0;
    while k < 3 {
        out[k] = match bits[k].parse::<i64>() {
            Ok(v) => v,
            Err(_) => return Err(format!("{} is not YYYY-MM-DD", what)),
        };
        k += 1;
    }
    Ok((out[0], out[1], out[2]))
}

/// A typical year from an EPW file, laid on the calendar from the day `from`, `YYYY-MM-DD`, for `length` seconds.
/// Each hour's temperature holds from the start of that hour, so that EPW's hour 1, which ends at 01:00, holds from
/// 00:00. Past the year's end it goes round to 1 January again.
fn typical_year(root: &str, path: &str, w: &Json, from: &str, length: i64) -> Result<(Vec<(i64, f64)>, (i64, i64, i64)), String> {
    let file = need(text(w, "file")?, "the weather's file")?;
    let mark = need(text(w, "mark")?, "the weather's mark")?;
    if mark != "K" && mark != "E" && mark != "?" {
        return Err(format!("{} has the mark {}", path, mark));
    }
    need(text(w, "source")?, "the weather's source")?;
    let (_, hours) = crate::epw::read(&format!("{}{}", root, file))?;
    let (y, m, d) = ymd(from, "the case's from")?;
    // The hour of the typical year at which the run starts.
    let first = (days(y, m, d) - days(y, 1, 1)) * 24;
    if first < 0 || first >= hours.len() as i64 {
        return Err(format!("{} is not a day of a year of {} hours", from, hours.len()));
    }
    if m == 2 && d == 29 {
        return Err(String::from("a typical year has no 29 February"));
    }
    let mut out = Vec::new();
    let mut k = 0i64;
    while k * 3600 <= length {
        let at = ((first + k) % hours.len() as i64) as usize;
        out.push((k * 3600, hours[at].dry_bulb));
        k += 1;
    }
    Ok((out, (y, m, d)))
}

/// A weather file of `conditions/weather/`: hourly outdoor temperatures from midnight of its first day, or an EPW
/// typical year, which the case lays on the calendar with its `from`.
fn weather(root: &str, path: &str, from: Option<String>, length: i64) -> Result<(Vec<(i64, f64)>, (i64, i64, i64)), String> {
    let w = load(root, path)?;
    match text(&w, "kind")? {
        Some(k) if k == "weather" => {}
        _ => return Err(format!("{} is not of kind weather", path)),
    }
    if text(&w, "format")?.as_deref() == Some("epw") {
        return match from {
            Some(f) => typical_year(root, path, &w, &f, length),
            None => Err(format!("{} is a typical year, and the case doesn't say from which day", path)),
        };
    }
    let every = seconds(need(quantity(&w, "every", "s")?, "the weather's every")?, "the weather's every")?;
    let first = need(text(&w, "first_hour")?, "the weather's first_hour")?;
    if first.len() != 16 || &first[10..] != " 00:00" {
        return Err(format!("{}'s first_hour is not YYYY-MM-DD 00:00", path));
    }
    let bits: Vec<&str> = first[..10].split('-').collect();
    if bits.len() != 3 {
        return Err(format!("{}'s first_hour is not YYYY-MM-DD 00:00", path));
    }
    let mut ymd = [0i64; 3];
    let mut k = 0;
    while k < 3 {
        ymd[k] = match bits[k].parse::<i64>() {
            Ok(v) => v,
            Err(_) => return Err(format!("{}'s first_hour is not YYYY-MM-DD 00:00", path)),
        };
        k += 1;
    }
    let series = part(&w, "outdoor_temperature")?;
    let unit = need(text(series, "unit")?, "the outdoor temperature's unit")?;
    let mark = need(text(series, "mark")?, "the outdoor temperature's mark")?;
    if mark != "K" && mark != "E" && mark != "?" {
        return Err(format!("{}'s outdoor temperature has the mark {}", path, mark));
    }
    need(text(series, "source")?, "the outdoor temperature's source")?;
    let mut out = Vec::new();
    match series.get("values") {
        Some(Json::List(items)) => {
            let mut at = 0i64;
            for item in items.iter() {
                let v = match item {
                    Json::Number(t) => amount(&format!("{} {}", t, unit))?,
                    _ => return Err(format!("{} has an outdoor temperature that is not a number", path)),
                };
                if !v.temperature {
                    return Err(format!("{}'s outdoor temperature is not in degC or degF", path));
                }
                out.push((at, v.value));
                at += every;
            }
        }
        _ => return Err(format!("{} has no outdoor temperatures", path)),
    }
    Ok((out, (ymd[0], ymd[1], ymd[2])))
}

fn limits(s: &Json) -> Result<Limits, String> {
    let l = part(s, "limits")?;
    let switch = need(quantity(l, "switch", "s")?, "limits.switch")?;
    Ok(Limits {
        parameters: need(quantity(l, "parameters", "")?, "limits.parameters")?,
        floating: need(quantity(l, "temperature_floating", "K")?, "limits.temperature_floating")?,
        controlled: need(quantity(l, "temperature_controlled", "K")?, "limits.temperature_controlled")?,
        switch: if switch >= 0.0 && switch == switch.floor() { switch as i64 } else { return Err(String::from("limits.switch is not whole seconds")) },
        heat: need(quantity(l, "heat", "")?, "limits.heat")?,
        same: need(quantity(l, "same_answer", "K")?, "limits.same_answer")?,
    })
}

fn faults(s: &Json) -> Result<Vec<Fault>, String> {
    let mut all = Vec::new();
    match s.get("faults") {
        Some(Json::List(items)) => {
            for item in items.iter() {
                let id = need(text(item, "id")?, "a fault's id")?;
                let by = need(text(item, "by")?, "a fault's by")?;
                let size = match figure(item, "amount")? {
                    Some(f) => f.amount.value,
                    None => return Err(format!("the fault {} has no amount", id)),
                };
                let change = match by.as_str() {
                    "times" => Change::Times(size),
                    "set" => Change::Set(size),
                    "add" => Change::Add(size),
                    other => return Err(format!("the fault {} changes by {}, not times, set or add", id, other)),
                };
                all.push(Fault {
                    says: need(text(item, "says")?, "a fault's says")?,
                    target: need(text(item, "target")?, "a fault's target")?,
                    change,
                    controlled_only: match text(item, "when")?.as_deref() {
                        None => false,
                        Some("controlled") => true,
                        Some(other) => return Err(format!("the fault {} is planted when {}, and only controlled is known", id, other)),
                    },
                    id,
                });
            }
        }
        _ => return Err(String::from("the station has no faults")),
    }
    Ok(all)
}

/// The case `id` of the station at `station`.
pub fn read(station: &str, id: &str) -> Result<Found, String> {
    let root = root_of(station);
    let s = load("", station)?;
    match text(&s, "kind")? {
        Some(k) if k == "port-check" => {}
        _ => return Err(format!("{} is not a station of kind port-check", station)),
    }
    let mut chosen: Option<&Json> = None;
    if let Some(Json::List(items)) = s.get("cases") {
        for item in items.iter() {
            if text(item, "id")?.as_deref() == Some(id) {
                chosen = Some(item);
            }
        }
    }
    let c = match chosen {
        Some(c) => c,
        None => return Err(format!("{} has no case {}", station, id)),
    };
    let house_path = need(text(c, "house")?, "the case's house")?;
    let weather_path = need(text(c, "weather")?, "the case's weather")?;
    let h = house(&root, &house_path)?;

    // A figure that GridLAB-D fixes whatever its model says has to be GridLAB-D's in the house too, or the two runs
    // would not be of the same house.
    let fixed = part(&s, "fixed_by_reference")?;
    let reference = need(text(fixed, "house")?, "fixed_by_reference.house")?;
    let mut keys = Vec::new();
    if let Some(Json::List(items)) = fixed.get("keys") {
        for item in items.iter() {
            if let Json::Text(t) = item {
                keys.push(t.clone());
            }
        }
    }
    if let Some(k) = differs(&root, &house_path, &reference, &keys)? {
        return Err(format!("{} changes {}, which GridLAB-D fixes, so it can't be checked against GridLAB-D", house_path, k));
    }

    let floating = match c.get("free_floating") {
        Some(Json::Bool(b)) => *b,
        None => false,
        Some(_) => return Err(String::from("free_floating is not true or false")),
    };
    let settings = part(&s, "settings")?;
    let every = seconds(need(quantity(settings, "record_every", "s")?, "settings.record_every")?, "settings.record_every")?;
    let length = seconds(need(quantity(c, "length", "s")?, "the case's length")?, "the case's length")?;
    let (outdoor, date) = weather(&root, &weather_path, text(c, "from")?, length)?;
    let mut thermostat = h.thermostat;
    thermostat.full = !floating;
    let case = Case {
        house: etp(&h.properties)?,
        heating: if floating { Heating::None } else { h.heating },
        thermostat,
        devices: h.devices.clone(),
        weather: outdoor,
        air: need(temperature(c, "start_air")?, "the case's start_air")?,
        mass: need(temperature(c, "start_mass")?, "the case's start_mass")?,
        seconds: length,
        every,
        within: need(quantity(settings, "crossing_within", "s")?, "settings.crossing_within")?,
    };
    let mut files = vec![String::from(station)];
    for f in h.files.iter() {
        files.push(f.clone());
    }
    let w = load(&root, &weather_path)?;
    files.push(weather_path);
    if let Some(f) = text(&w, "file")? {
        files.push(f);
    }
    if !files.contains(&reference) {
        files.push(reference);
    }
    Ok(Found {
        name: String::from(id),
        properties: h.properties,
        case,
        date,
        controlled: !floating,
        limits: limits(&s)?,
        faults: faults(&s)?,
        files,
        cooling_above_heating: need(quantity(settings, "cooling_above_heating", "K")?, "settings.cooling_above_heating")?,
        clock_zone: need(text(settings, "clock_zone")?, "settings.clock_zone")?,
    })
}

/// Days from 1970-01-01 to a civil date (Howard Hinnant's method).
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// The civil date of a day from 1970-01-01.
pub fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// GridLAB-D's clock text for a second of the run.
pub fn stamp(found: &Found, t: i64) -> String {
    let (y, m, d) = found.date;
    let day = days(y, m, d) + t / 86400;
    let s = t % 86400;
    let (yy, mm, dd) = civil(day);
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", yy, mm, dd, s / 3600, (s / 60) % 60, s % 60)
}

/// The second of the run that GridLAB-D's clock text names, its zone left off.
pub fn second(found: &Found, stamp: &str) -> Result<i64, String> {
    let bad = || format!("couldn't read the time {}", stamp);
    let s = stamp.trim();
    if s.len() < 19 {
        return Err(bad());
    }
    let n = |from: usize, to: usize| -> Result<i64, String> {
        match s[from..to].parse::<i64>() {
            Ok(v) => Ok(v),
            Err(_) => Err(format!("couldn't read the time {}", stamp)),
        }
    };
    let (y, m, d) = found.date;
    let day = days(n(0, 4)?, n(5, 7)?, n(8, 10)?) - days(y, m, d);
    Ok(day * 86400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}
