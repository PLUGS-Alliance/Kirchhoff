//! A case: one house, its devices, its heating and thermostat, and its weather, read from a JSON file in SI units.

use home::house::{etp, Properties};
use home::run::{Case, Device, Heating, Thermostat};
use json::Json;

pub struct Found {
    pub name: String,
    pub properties: Properties,
    pub case: Case,
    /// The first hour of the weather, as GridLAB-D's clock writes it, `YYYY-MM-DD`.
    pub date: (i64, i64, i64),
    /// Whether the thermostat acts, so that switches are judged.
    pub controlled: bool,
}

fn number(j: &Json, key: &str) -> Result<f64, String> {
    match j.get(key) {
        Some(Json::Number(text)) => match text.parse::<f64>() {
            Ok(v) => Ok(v),
            Err(_) => Err(format!("{} is not a number", key)),
        },
        Some(_) => Err(format!("{} is not a number", key)),
        None => Err(format!("{} is missing", key)),
    }
}

fn number_or(j: &Json, key: &str, default: f64) -> Result<f64, String> {
    match j.get(key) {
        None => Ok(default),
        Some(_) => number(j, key),
    }
}

fn text(j: &Json, key: &str) -> Result<String, String> {
    match j.get(key) {
        Some(Json::Text(t)) => Ok(t.clone()),
        _ => Err(format!("{} is missing or not text", key)),
    }
}

fn part<'a>(j: &'a Json, key: &str) -> Result<&'a Json, String> {
    match j.get(key) {
        Some(p) => Ok(p),
        None => Err(format!("{} is missing", key)),
    }
}

pub fn read(path: &str) -> Result<Found, String> {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    let top = json::parse(&source)?;
    let name = text(&top, "name")?;
    let h = part(&top, "house")?;
    let rsi = part(h, "rsi")?;
    let mut p = Properties::gridlabd();
    p.floor_area = number(h, "floor_area_m2")?;
    p.stories = number_or(h, "stories", p.stories)?;
    p.ceiling_height = number_or(h, "ceiling_height_m", p.ceiling_height)?;
    p.aspect_ratio = number_or(h, "aspect_ratio", p.aspect_ratio)?;
    p.window_wall_ratio = number_or(h, "window_wall_ratio", p.window_wall_ratio)?;
    p.doors = number_or(h, "doors", p.doors)?;
    p.interior_exterior_wall_ratio = number_or(h, "interior_exterior_wall_ratio", p.interior_exterior_wall_ratio)?;
    p.rsi_roof = number(rsi, "roof")?;
    p.rsi_wall = number(rsi, "wall")?;
    p.rsi_floor = number(rsi, "floor")?;
    p.rsi_window = number(rsi, "window")?;
    p.rsi_door = number(rsi, "door")?;
    p.air_changes = number(h, "air_changes_per_hour")?;
    p.mass_per_floor_area = number_or(h, "mass_per_floor_area_j_per_k_m2", p.mass_per_floor_area)?;
    p.surface_coefficient = number_or(h, "surface_coefficient_w_per_k_m2", p.surface_coefficient)?;
    let house = etp(&p)?;

    let heat = part(&top, "heating")?;
    let heating = match text(heat, "kind")?.as_str() {
        "none" => Heating::None,
        "gas" => Heating::Gas(number(heat, "watts")?),
        "resistance" => Heating::Resistance(number(heat, "watts")?),
        other => return Err(format!("no heating of kind {}", other)),
    };
    let st = part(&top, "thermostat")?;
    let controlled = match text(st, "control")?.as_str() {
        "full" => true,
        "none" => false,
        other => return Err(format!("no thermostat control {}", other)),
    };
    let thermostat = Thermostat {
        full: controlled,
        heat_setpoint: number(st, "heat_setpoint_c")?,
        deadband: number(st, "deadband_k")?,
        cycle_time: number(st, "cycle_time_s")? as i64,
    };
    let mut devices = Vec::new();
    if let Some(Json::List(items)) = top.get("devices") {
        for item in items.iter() {
            devices.push(Device {
                name: text(item, "name")?,
                power: number(item, "watts")?,
                heat_fraction: number(item, "heat_fraction")?,
            });
        }
    }
    let w = part(&top, "weather")?;
    let mut weather = Vec::new();
    match w.get("hourly_outdoor_c") {
        Some(Json::List(items)) => {
            let mut hour = 0;
            for item in items.iter() {
                let value = match item {
                    Json::Number(t) => match t.parse::<f64>() {
                        Ok(v) => v,
                        Err(_) => return Err(String::from("an outdoor temperature is not a number")),
                    },
                    _ => return Err(String::from("an outdoor temperature is not a number")),
                };
                weather.push((hour * 3600, value));
                hour += 1;
            }
        }
        _ => return Err(String::from("weather.hourly_outdoor_c is missing")),
    }
    let date = text(w, "first_day")?;
    let bits: Vec<&str> = date.split('-').collect();
    if bits.len() != 3 {
        return Err(String::from("weather.first_day is not YYYY-MM-DD"));
    }
    let mut ymd = [0i64; 3];
    let mut k = 0;
    while k < 3 {
        ymd[k] = match bits[k].parse::<i64>() {
            Ok(v) => v,
            Err(_) => return Err(String::from("weather.first_day is not YYYY-MM-DD")),
        };
        k += 1;
    }
    let start = part(&top, "start")?;
    let hours = number(&top, "hours")?;
    let case = Case {
        house,
        heating,
        thermostat,
        devices,
        weather,
        air: number(start, "air_c")?,
        mass: number(start, "mass_c")?,
        seconds: (hours * 3600.0) as i64,
        every: number(&top, "every_s")? as i64,
    };
    Ok(Found { name, properties: p, case, date: (ymd[0], ymd[1], ymd[2]), controlled })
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
