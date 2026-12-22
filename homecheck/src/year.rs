//! One year of a house, hour by hour, for the film (`film/README.md`): the same run that the judge compares with
//! GridLAB-D, and beside it what one plug-in device would send in the same light.
//!
//! The heat pump's energy in an hour is exact: its draw is constant between a switch and the next hour of weather, so it
//! is summed over those pieces, and the sum over the year has to meet the run's own total.
//!
//! What the device sends is simplified, and the file says so: the light on its panel times the panel's best power times
//! the share that the device passes on, and no more than its rating. No heat, dirt, snow or shade is counted.

use std::f64::consts::PI;

use home::run::{run, Heating, Mode};
use home::sun::{cos_incident, solar_time};
use json::Json;

use crate::case::Found;
use crate::figure::quantity;

fn part<'a>(j: &'a Json, key: &str) -> Result<&'a Json, String> {
    match j.get(key) {
        Some(p) => Ok(p),
        None => Err(format!("{} is missing", key)),
    }
}

fn plain(j: &Json, key: &str) -> Result<f64, String> {
    if let Some(Json::List(items)) = j.get(key) {
        if let Some(Json::Text(said)) = items.first() {
            if let Some(word) = said.split(' ').next() {
                if let Ok(x) = word.parse::<f64>() {
                    return Ok(x);
                }
            }
        }
    }
    Err(format!("{} is not a figure", key))
}

fn read(path: &str) -> Result<Json, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => json::parse(&text),
        Err(_) => Err(format!("couldn't read {}", path)),
    }
}

const HOUR: i64 = 3600;
/// The same, as a real number.
const LONG: f64 = HOUR as f64;

/// `device_share` of the house stage's inputs: what of the panel's power reaches the outlet.
fn passed_on(place: &Json) -> Result<f64, String> {
    if let Some(Json::List(inputs)) = place.get("inputs") {
        for input in inputs.iter() {
            if let (Some(Json::Text(name)), Some(Json::Number(value))) = (input.get("name"), input.get("value")) {
                if name == "device_share" {
                    if let Ok(x) = value.as_str().parse::<f64>() {
                        return Ok(x);
                    }
                }
            }
        }
    }
    Err(String::from("the place has no device_share"))
}

pub fn write(found: &Found, film: &str, device: &str, place: &str, out: &str) -> Result<(), String> {
    let (film, device, place) = (read(film)?, read(device)?, read(place)?);
    let put = part(&film, "panel")?;
    let (tilt, turn, ground) = (plain(put, "tilt")? * PI / 180.0, plain(put, "east_of_south")? * PI / 180.0, plain(put, "ground")?);
    let sheet = part(&device, "panel")?;
    let best = plain(sheet, "best_voltage")? * plain(sheet, "best_current")?;
    let rated = match quantity(part(&device, "rating")?, "power", "W")? {
        Some(w) => w,
        None => return Err(String::from("rating.power is missing")),
    };
    let share = passed_on(&place)?;
    let bright = plain(part(&film, "street")?, "sun")?;

    let case = &found.case;
    let done = run(case)?;
    let hours = (case.seconds / HOUR) as usize;
    let pump = match &case.heating {
        Heating::HeatPump(p) => p,
        _ => return Err(String::from("the film's year needs a house with a heat pump")),
    };
    // The draw in each hour, J, from the pieces between the switches and the hours.
    let (mut heating, mut cooling) = (vec![0.0; hours], vec![0.0; hours]);
    let (mut at, mut mode, mut next) = (0i64, Mode::Off, 0usize);
    let mut place_in_weather = 0;
    while at < case.seconds {
        while next < done.switches.len() && done.switches[next].0 <= at {
            mode = done.switches[next].1;
            next += 1;
        }
        while place_in_weather + 1 < case.weather.len() && case.weather[place_in_weather + 1].0 <= at {
            place_in_weather += 1;
        }
        let mut until = (at / HOUR + 1) * HOUR;
        if next < done.switches.len() && done.switches[next].0 < until {
            until = done.switches[next].0;
        }
        if place_in_weather + 1 < case.weather.len() && case.weather[place_in_weather + 1].0 < until {
            until = case.weather[place_in_weather + 1].0;
        }
        let outdoor = case.weather[place_in_weather].1;
        let hour = (at / HOUR) as usize;
        let span = (until - at) as f64;
        match (mode, &case.cooling) {
            (Mode::Heat, _) => heating[hour] += (pump.draws_at(outdoor) + case.fan) * span,
            (Mode::Cool, Some(c)) => cooling[hour] += (c.pump.draws_at(outdoor) + case.fan) * span,
            _ => {}
        }
        at = until;
    }
    let total: f64 = heating.iter().sum::<f64>() + cooling.iter().sum::<f64>();
    if (total - done.hvac).abs() > done.hvac / 1.0e6 {
        return Err(format!("the hours add up to {:.1} MJ and the run says {:.1} MJ", total / 1.0e6, done.hvac / 1.0e6));
    }

    let mut devices = 0.0;
    for d in case.devices.iter() {
        devices += d.power;
    }
    let sun = match &case.sun {
        Some(s) => s,
        None => return Err(String::from("the film's year needs a house that the sun reaches")),
    };
    let mut text = String::from("hour,outdoor degC,indoor degC,heating W,cooling W,appliances W,light on the panel W/m2,device W\n");
    let (mut sky, mut sent, mut used) = (0, 0.0, 0.0);
    for hour in 0..hours {
        let from = hour as i64 * HOUR;
        while sky + 1 < sun.skies.len() && sun.skies[sky + 1].from <= from {
            sky += 1;
        }
        let s = sun.skies[sky];
        // The sun's place at the middle of the hour that the record sums up; the house's own run takes it at the end.
        let solar = solar_time(s.clock / LONG - 0.5, s.day, sun.meridian, sun.longitude);
        let level = s.direct * cos_incident(sun.latitude, 0.0, 0.0, solar, s.day) + s.diffuse;
        let light = s.direct * cos_incident(sun.latitude, tilt, turn, solar, s.day)
            + s.diffuse * (1.0 + tilt.cos()) / 2.0
            + level * ground * (1.0 - tilt.cos()) / 2.0;
        let ideal = best * light / bright * share;
        let device = if ideal > rated { rated } else { ideal };
        let records = (HOUR / case.every) as usize;
        let (mut air, mut out_air) = (0.0, 0.0);
        for k in 0..records {
            let r = done.records[hour * records + k];
            air += r.air;
            out_air += r.outdoor;
        }
        let n = records as f64;
        let (heat, cool) = (heating[hour] / LONG, cooling[hour] / LONG);
        sent += device;
        let load = heat + cool + devices;
        used += if device < load { device } else { load };
        text.push_str(&format!("{},{:.2},{:.2},{:.1},{:.1},{:.0},{:.1},{:.1}\n", hour, out_air / n, air / n, heat, cool, devices, light, device));
    }
    println!(
        "{}: {} hours; heat pump {:.1} MJ, as the run says; the device sends {:.1} kWh, of which the house uses {:.1} kWh, of {:.1} kWh that it draws",
        found.name, hours, total / 1.0e6, sent / 1000.0, used / 1000.0, done.drawn / 3.6e6
    );
    match std::fs::write(out, &text) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", out)),
    }
}
