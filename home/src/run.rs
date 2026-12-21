//! A house through a stretch of time: its devices, its heating and its thermostat, moment by moment.
//!
//! The run keeps GridLAB-D's clock, so that the two can be compared second by second. Time moves in whole seconds from
//! one moment to the next, and a moment is any of these: a record is due, the weather changes, the thermostat's
//! wait after a switch ends, or the air reaches the temperature at which the thermostat acts next. That last one is
//! rounded up to the whole second, as GridLAB-D does (`house_e::sync`). At each moment the run does what GridLAB-D's
//! house does, in its order: carry the temperatures forward (`presync`), let the thermostat act on them
//! (`sync_thermostat`), then set the heating and the gains, and work out the course to the next moment (`sync`).
//!
//! Only heating is ported yet, by gas or by resistance, without a fan, and only in degrees: no cooling, heat pump,
//! auxiliary heat, solar gain, humidity, voltage or schedule.

use crate::etp::{after, course, reaches, split, Course};
use crate::house::Etp;

/// The heating.
#[derive(Clone, Copy, PartialEq)]
pub enum Heating {
    None,
    /// A furnace that gives this many watts of heat to the air while it runs, whatever the weather.
    Gas(f64),
    /// Elements that give this many watts of heat, and draw as many.
    Resistance(f64),
}

/// The thermostat. With `full` false it never acts, and the house floats.
#[derive(Clone, Copy)]
pub struct Thermostat {
    pub full: bool,
    /// °C.
    pub heat_setpoint: f64,
    /// The whole band, K: the heating starts below the setpoint by half of it, and stops above by half.
    pub deadband: f64,
    /// Seconds after a switch before the thermostat may switch again.
    pub cycle_time: i64,
}

/// One device in the house: what it draws, W, and how much of that ends as heat in the house.
#[derive(Clone)]
pub struct Device {
    pub name: String,
    pub power: f64,
    pub heat_fraction: f64,
}

/// What a run needs.
#[derive(Clone)]
pub struct Case {
    pub house: Etp,
    pub heating: Heating,
    pub thermostat: Thermostat,
    pub devices: Vec<Device>,
    /// The outdoor temperature, °C, from each second given until the next.
    pub weather: Vec<(i64, f64)>,
    /// The air and the mass at the start, °C.
    pub air: f64,
    pub mass: f64,
    pub seconds: i64,
    /// A record every so many seconds.
    pub every: i64,
    /// How closely, in seconds, the time at which the air reaches the thermostat's next temperature is found.
    pub within: f64,
}

/// The house at one record.
#[derive(Clone, Copy)]
pub struct Record {
    pub t: i64,
    pub air: f64,
    pub mass: f64,
    pub outdoor: f64,
    /// Heat from the heating into the air, W.
    pub heating: f64,
    /// Heat from the devices, W.
    pub internal: f64,
    pub on: bool,
}

/// What came of a run.
pub struct Outcome {
    pub records: Vec<Record>,
    /// Each second at which the heating started (true) or stopped (false).
    pub switches: Vec<(i64, bool)>,
    /// Heat from the heating over the run, J.
    pub heat: f64,
    /// Energy that the heating and the devices drew, J.
    pub drawn: f64,
}

fn outdoor(weather: &Vec<(i64, f64)>, t: i64) -> Result<f64, String> {
    let mut found: Option<f64> = None;
    for (from, value) in weather.iter() {
        if *from <= t {
            found = Some(*value);
        }
    }
    match found {
        Some(v) => Ok(v),
        None => Err(format!("no outdoor temperature at {} s", t)),
    }
}

fn next_weather(weather: &Vec<(i64, f64)>, t: i64) -> i64 {
    let mut next = i64::MAX;
    for (from, _) in weather.iter() {
        if *from > t && *from < next {
            next = *from;
        }
    }
    next
}

/// Runs the house from second 0 to `case.seconds`.
pub fn run(case: &Case) -> Result<Outcome, String> {
    if case.every <= 0 || case.seconds <= 0 {
        return Err(String::from("a run needs a length and a time between records"));
    }
    let house = &case.house;
    let stat = case.thermostat;
    let heat_on = stat.heat_setpoint - stat.deadband / 2.0;
    let heat_off = stat.heat_setpoint + stat.deadband / 2.0;
    let internal: f64 = {
        let mut sum = 0.0;
        for d in case.devices.iter() {
            sum += d.power * d.heat_fraction;
        }
        sum
    };
    let drawn_by_devices: f64 = {
        let mut sum = 0.0;
        for d in case.devices.iter() {
            sum += d.power;
        }
        sum
    };
    let (capacity, draws) = match case.heating {
        Heating::None => (0.0, false),
        Heating::Gas(w) => (w, false),
        Heating::Resistance(w) => (w, true),
    };

    let mut t: i64 = 0;
    let mut air = case.air;
    let mut mass = case.mass;
    let mut on = false;
    // GridLAB-D starts the last switch at the epoch, so the first wait has long passed.
    let mut last_switch: i64 = i64::MIN / 4;
    // The air's rate of change from the last moment, K/s. The thermostat allows half a second of it.
    let mut rate_before = 0.0;
    // The temperature the house watches for next, as `house_e::update_Tevent` keeps it.
    let mut watch: Option<f64> = None;
    let mut records: Vec<Record> = Vec::new();
    let mut switches: Vec<(i64, bool)> = Vec::new();
    let mut heat = 0.0;
    let mut drawn = 0.0;
    loop {
        // The thermostat acts on the temperatures carried to this moment.
        let mut wait_ends = i64::MAX;
        if stat.full {
            if t < last_switch + stat.cycle_time {
                wait_ends = last_switch + stat.cycle_time;
            } else {
                let slack = rate_before / 2.0;
                if on && air > heat_off - slack {
                    on = false;
                    last_switch = t;
                    switches.push((t, false));
                } else if !on && air < heat_on - slack {
                    on = true;
                    last_switch = t;
                    switches.push((t, true));
                }
            }
        }
        // The heating and the gains, and the course to the next moment.
        let tout = outdoor(&case.weather, t)?;
        let heating = if on { capacity } else { 0.0 };
        let (qa, qm) = split(house, heating, internal, 0.0);
        let now: Course = course(house, air, mass, tout, qa, qm);
        rate_before = now.dta;
        if stat.full {
            if on {
                if now.dta > 0.0 {
                    watch = Some(heat_off);
                }
            } else if now.dta < 0.0 {
                watch = Some(heat_on);
            } else if now.dta > 0.0 {
                // With no cooling, GridLAB-D watches for its warning at 95 °F.
                watch = Some((95.0 - 32.0) * 5.0 / 9.0);
            } else {
                watch = Some(air);
            }
        }
        if t % case.every == 0 {
            records.push(Record { t, air, mass, outdoor: tout, heating, internal, on });
        }
        if t >= case.seconds {
            break;
        }
        let mut next = (t / case.every + 1) * case.every;
        let w = next_weather(&case.weather, t);
        if w < next {
            next = w;
        }
        if wait_ends < next {
            next = wait_ends;
        }
        if let Some(target) = watch {
            if let Some(dt) = reaches(&now, target, case.within) {
                let event = if dt < 1.0 { t + 1 } else { t + dt.ceil() as i64 };
                if event < next {
                    next = event;
                }
            }
        }
        if next > case.seconds {
            next = case.seconds;
        }
        let span = (next - t) as f64;
        heat += heating * span;
        drawn += (drawn_by_devices + if draws { heating } else { 0.0 }) * span;
        let (a, m) = after(&now, span);
        air = a;
        mass = m;
        t = next;
    }
    Ok(Outcome { records, switches, heat, drawn })
}
