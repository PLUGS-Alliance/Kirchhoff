//! A weather file in the EnergyPlus weather format, EPW, as Canada's CWEC typical years come.
//!
//! An EPW file has eight lines of heading, then one line for each hour of a year: year, month, day, hour (1 to 24, the
//! hour that ends at that time), minute, a field of data flags, then the dry-bulb temperature (°C), the dew point, the
//! relative humidity, the pressure, and the radiation: global, direct normal and diffuse horizontal, W·h/m² over the
//! hour, in the 14th, 15th and 16th fields. A typical year is made of months from different years, so the year column
//! changes from month to month. Only the month, day and hour place a row. Further along each line are the sky cover,
//! in tenths, in the 23rd and 24th fields, and the wind, its direction and speed, in the 21st and 22nd.
//!
//! The format is EnergyPlus's (Crawley, Lawrie and others, EnergyPlus's Auxiliary Programs, "Weather Converter
//! Program"). This reader takes what the house needs, the temperature and the light, and what GridLAB-D's climate
//! reads besides, so that `tmy3.rs` can hand GridLAB-D the same year. It refuses a file whose rows aren't the 8,760
//! hours of a year in order.

/// One hour of the year.
#[derive(Clone, Copy)]
pub struct Hour {
    /// The year that the month was taken from.
    pub year: i64,
    pub month: i64,
    pub day: i64,
    /// 1 to 24: the hour that ends at this time.
    pub hour: i64,
    /// °C.
    pub dry_bulb: f64,
    /// W·h/m² over the hour.
    pub global: f64,
    pub direct_normal: f64,
    pub diffuse: f64,
    /// W·h/m² over the hour above the air: on level ground, and square to the sun.
    pub extraterrestrial: f64,
    pub extraterrestrial_normal: f64,
    /// %.
    pub humidity: f64,
    /// Pa.
    pub pressure: f64,
    /// Degrees from north, and m/s.
    pub wind_direction: f64,
    pub wind_speed: f64,
    /// Tenths of the sky.
    pub total_cover: f64,
    pub opaque_cover: f64,
}

/// The year's place, from the EPW's first line.
pub struct Location {
    pub city: String,
    pub region: String,
    /// The station's number.
    pub id: String,
    pub latitude: f64,
    pub longitude: f64,
    /// Hours from UTC.
    pub zone: f64,
    pub elevation: f64,
}

fn field(parts: &[&str], k: usize, line: usize) -> Result<f64, String> {
    if k >= parts.len() {
        return Err(format!("line {} of the weather file is short", line));
    }
    match parts[k].trim().parse::<f64>() {
        Ok(v) => Ok(v),
        Err(_) => Err(format!("field {} of line {} of the weather file is not a number", k + 1, line)),
    }
}

fn whole(parts: &[&str], k: usize, line: usize) -> Result<i64, String> {
    let v = field(parts, k, line)?;
    if v != v.floor() {
        return Err(format!("field {} of line {} of the weather file is not a whole number", k + 1, line));
    }
    Ok(v as i64)
}

/// The days in each month of a year that is not a leap year, as a typical year has.
fn days_in(month: i64) -> i64 {
    match month {
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn read(path: &str) -> Result<(Location, Vec<Hour>), String> {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    let mut location: Option<Location> = None;
    let mut hours: Vec<Hour> = Vec::new();
    let mut line = 0usize;
    for text in source.lines() {
        line += 1;
        let parts: Vec<&str> = text.split(',').collect();
        if line == 1 {
            if parts.len() < 10 || parts[0] != "LOCATION" {
                return Err(format!("{} doesn't start with an EPW LOCATION line", path));
            }
            location = Some(Location {
                city: String::from(parts[1]),
                region: String::from(parts[2]),
                id: String::from(parts[5]),
                latitude: field(&parts, 6, line)?,
                longitude: field(&parts, 7, line)?,
                zone: field(&parts, 8, line)?,
                elevation: field(&parts, 9, line)?,
            });
            continue;
        }
        if line <= 8 {
            continue;
        }
        if text.trim().is_empty() {
            continue;
        }
        let h = Hour {
            year: whole(&parts, 0, line)?,
            month: whole(&parts, 1, line)?,
            day: whole(&parts, 2, line)?,
            hour: whole(&parts, 3, line)?,
            dry_bulb: field(&parts, 6, line)?,
            global: field(&parts, 13, line)?,
            direct_normal: field(&parts, 14, line)?,
            diffuse: field(&parts, 15, line)?,
            extraterrestrial: field(&parts, 10, line)?,
            extraterrestrial_normal: field(&parts, 11, line)?,
            humidity: field(&parts, 8, line)?,
            pressure: field(&parts, 9, line)?,
            wind_direction: field(&parts, 20, line)?,
            wind_speed: field(&parts, 21, line)?,
            total_cover: field(&parts, 22, line)?,
            opaque_cover: field(&parts, 23, line)?,
        };
        // Each row must be the hour after the one before it.
        let (m, d, hr) = match hours.last() {
            None => (1, 1, 1),
            Some(p) => {
                if p.hour < 24 {
                    (p.month, p.day, p.hour + 1)
                } else if p.day < days_in(p.month) {
                    (p.month, p.day + 1, 1)
                } else {
                    (p.month + 1, 1, 1)
                }
            }
        };
        if h.month != m || h.day != d || h.hour != hr {
            return Err(format!("line {} of {} is not the hour after the line before", line, path));
        }
        hours.push(h);
    }
    if hours.len() != 8760 {
        return Err(format!("{} has {} hours, not the 8,760 of a year", path, hours.len()));
    }
    match location {
        Some(l) => Ok((l, hours)),
        None => Err(format!("{} has no LOCATION line", path)),
    }
}
