//! An EPW typical year written again as a TMY3 file, the format that GridLAB-D 5.3.0's climate module reads (it can't
//! read EPW), so that GridLAB-D and the port take the same hours.
//!
//! GridLAB-D reads a TMY3 file in `climate/climate.cpp`: the first line's station, region, time zone, latitude,
//! longitude and elevation (`tmy2_reader::open`), it skips the second line, then reads one line for each hour
//! (`tmy2_reader::read_data`). Of each hour's 71 fields it reads 16: the date (1), the time (2), the light above the
//! air on level ground and square to the sun (3, 4), the global, direct and diffuse light (5, 8, 11), the total and
//! opaque sky cover (26, 29), the dry-bulb temperature (32), the humidity (38), the pressure in millibars (41), the
//! wind's direction and speed (44, 47), the rain (56) and the snow (65). It takes the light, the humidity and the
//! pressure as whole numbers, and the temperature to a tenth, cut toward zero. Each field must hold something, or its
//! reading stops at that field, so the fields it doesn't read hold 0.
//!
//! The port takes the EPW's own numbers, so this file refuses an hour whose light is not a whole number or whose
//! temperature is not a whole number of tenths: GridLAB-D would read a different number from it. The rain and snow
//! are written as 0, since the house doesn't use them.

use crate::epw::{read, Hour, Location};

/// The fields GridLAB-D reads, by their place in the line, counted from 1.
const DATE: usize = 1;
const TIME: usize = 2;
const EXTRA: usize = 3;
const EXTRA_NORMAL: usize = 4;
const GLOBAL: usize = 5;
const DIRECT: usize = 8;
const DIFFUSE: usize = 11;
const TOTAL_COVER: usize = 26;
const OPAQUE_COVER: usize = 29;
const DRY_BULB: usize = 32;
const HUMIDITY: usize = 38;
const PRESSURE: usize = 41;
const WIND_DIRECTION: usize = 44;
const WIND_SPEED: usize = 47;
const FIELDS: usize = 71;

fn whole(v: f64, what: &str, h: &Hour) -> Result<String, String> {
    if v != v.floor() {
        return Err(format!(
            "the {} at {}-{} hour {} is {}, not a whole number, and GridLAB-D would read it as one",
            what, h.month, h.day, h.hour, v
        ));
    }
    Ok(format!("{}", v as i64))
}

fn tenths(v: f64, what: &str, h: &Hour) -> Result<String, String> {
    let text = format!("{:.1}", v);
    match text.parse::<f64>() {
        Ok(back) if back == v => Ok(text),
        _ => Err(format!(
            "the {} at {}-{} hour {} is {}, not a whole number of tenths, and GridLAB-D would cut it to one",
            what, h.month, h.day, h.hour, v
        )),
    }
}

/// The text of the TMY3 file for the EPW file at `path`.
pub fn text(path: &str) -> Result<String, String> {
    let (place, hours): (Location, Vec<Hour>) = read(path)?;
    let mut out = String::new();
    out.push_str(&format!(
        "{},{},{},{},{},{},{}\n",
        place.id, place.city, place.region, place.zone, place.latitude, place.longitude, place.elevation
    ));
    let mut names: Vec<&str> = vec!["-"; FIELDS];
    names[DATE - 1] = "Date (MM/DD/YYYY)";
    names[TIME - 1] = "Time (HH:MM)";
    names[EXTRA - 1] = "ETR (W/m^2)";
    names[EXTRA_NORMAL - 1] = "ETRN (W/m^2)";
    names[GLOBAL - 1] = "GHI (W/m^2)";
    names[DIRECT - 1] = "DNI (W/m^2)";
    names[DIFFUSE - 1] = "DHI (W/m^2)";
    names[TOTAL_COVER - 1] = "TotCld (tenths)";
    names[OPAQUE_COVER - 1] = "OpqCld (tenths)";
    names[DRY_BULB - 1] = "Dry-bulb (C)";
    names[HUMIDITY - 1] = "RHum (%)";
    names[PRESSURE - 1] = "Pressure (mbar)";
    names[WIND_DIRECTION - 1] = "Wdir (degrees)";
    names[WIND_SPEED - 1] = "Wspd (m/s)";
    out.push_str(&names.join(","));
    out.push('\n');
    for h in hours.iter() {
        let mut f: Vec<String> = vec![String::from("0"); FIELDS];
        f[DATE - 1] = format!("{:02}/{:02}/{:04}", h.month, h.day, h.year);
        f[TIME - 1] = format!("{:02}:00", h.hour);
        f[EXTRA - 1] = whole(h.extraterrestrial, "light above the air", h)?;
        f[EXTRA_NORMAL - 1] = whole(h.extraterrestrial_normal, "light above the air square to the sun", h)?;
        f[GLOBAL - 1] = whole(h.global, "global light", h)?;
        f[DIRECT - 1] = whole(h.direct_normal, "direct light", h)?;
        f[DIFFUSE - 1] = whole(h.diffuse, "diffuse light", h)?;
        f[TOTAL_COVER - 1] = whole(h.total_cover, "total sky cover", h)?;
        f[OPAQUE_COVER - 1] = whole(h.opaque_cover, "opaque sky cover", h)?;
        f[DRY_BULB - 1] = tenths(h.dry_bulb, "temperature", h)?;
        f[HUMIDITY - 1] = whole(h.humidity, "humidity", h)?;
        // EPW gives pascals and TMY3 millibars, a hundred pascals; GridLAB-D's house doesn't use the pressure.
        f[PRESSURE - 1] = format!("{}", (h.pressure / 100.0).round() as i64);
        f[WIND_DIRECTION - 1] = whole(h.wind_direction, "wind's direction", h)?;
        f[WIND_SPEED - 1] = tenths(h.wind_speed, "wind's speed", h)?;
        out.push_str(&f.join(","));
        out.push('\n');
    }
    Ok(out)
}
