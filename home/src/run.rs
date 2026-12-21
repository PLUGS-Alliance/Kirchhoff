//! A house through a stretch of time: its devices, its heating, its cooling and its thermostat, moment by moment.
//!
//! The run keeps GridLAB-D's clock, so that the two can be compared second by second. Time moves in whole seconds from
//! one moment to the next, and a moment is any of these: a record is due, the weather changes, the thermostat's
//! wait after a switch ends, or the air reaches the temperature at which the thermostat acts next. That last one is
//! rounded up to the whole second, as GridLAB-D does (`house_e::sync`). At each moment the run does what GridLAB-D's
//! house does, in its order: carry the temperatures forward (`presync`), let the thermostat act on them
//! (`sync_thermostat`), then set the heating or cooling and the gains (`update_system`), and work out the course to
//! the next moment and the temperature to watch for (`update_model`, `update_Tevent`).
//!
//! Ported: heating by gas, resistance or heat pump, cooling by an air conditioner with its latent load, a one-speed
//! fan, the thermostat's three modes, and the sun through the windows (`sun.rs`). Not yet: auxiliary heat, a two-speed
//! fan, demand response, voltage other than nominal, and schedules.

use crate::etp::{after, course, reaches, split, Course};
use crate::house::Etp;
use crate::hvac::{Cooler, Pump};
use crate::sun::{series, Sun};

/// The heating.
#[derive(Clone)]
pub enum Heating {
    None,
    /// A furnace that gives this many watts of heat to the air while it runs, whatever the weather.
    Gas(f64),
    /// Elements that give this many watts of heat, and draw as many.
    Resistance(f64),
    /// A heat pump, whose heat and draw change with the outdoor temperature.
    HeatPump(Pump),
}

/// What the heating and cooling are doing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Off,
    Heat,
    Cool,
}

/// The thermostat. With `full` false it never acts, and the house floats.
#[derive(Clone, Copy)]
pub struct Thermostat {
    pub full: bool,
    /// °C.
    pub heat_setpoint: f64,
    /// °C. Only a house with cooling cools; the setpoint still bounds the heating's, as GridLAB-D's thermostat has it.
    pub cool_setpoint: f64,
    /// The whole band, K: the heating starts below its setpoint by half of it and stops above by half, and the cooling
    /// the other way round.
    pub deadband: f64,
    /// Seconds after a switch before the thermostat may switch again.
    pub cycle_time: i64,
    /// For this many seconds after a switch, the thermostat counts its last mode as off when it keeps the heating's
    /// and the cooling's temperatures apart (GridLAB-D's `last_mode_timer`).
    pub last_mode_timer: i64,
    /// In a house with no cooling, the temperature, °C, that GridLAB-D's house watches for as too hot.
    pub warn_high: f64,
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
    pub cooling: Option<Cooler>,
    /// A fan that runs while the heating or the cooling does, W, all of which ends as heat in the air. 0 for none.
    pub fan: f64,
    pub thermostat: Thermostat,
    pub devices: Vec<Device>,
    /// The outdoor temperature, °C, from each second given until the next.
    pub weather: Vec<(i64, f64)>,
    /// The outdoor humidity, a fraction, from each second given until the next. Only a case that cools needs it.
    pub humidity: Vec<(i64, f64)>,
    /// The sky, hour by hour, and where the house is under it, or None for a house that the sun doesn't reach.
    pub sun: Option<Sun>,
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
    /// Heat from the heating or the cooling, and its fan, into the air, W: below 0 while it cools.
    pub system: f64,
    /// Heat from the devices, W.
    pub internal: f64,
    /// Heat from the sun through the windows, W.
    pub solar: f64,
    pub mode: Mode,
}

/// What came of a run.
pub struct Outcome {
    pub records: Vec<Record>,
    /// Each second at which the thermostat changed its mode, and the mode it changed to.
    pub switches: Vec<(i64, Mode)>,
    /// Heat that the heating and its fan gave the air over the run, J.
    pub heat: f64,
    /// Heat that the cooling took from the air over the run, net of its fan, J.
    pub cool: f64,
    /// Energy that the heating, the cooling and the fan drew, J; and of it, what they drew while heating and while
    /// cooling.
    pub hvac: f64,
    pub heating_drawn: f64,
    pub cooling_drawn: f64,
    /// Energy that they and the devices drew, J.
    pub drawn: f64,
}

/// A series of values, each from its second until the next, read forward as time moves on.
struct Cursor<'a> {
    series: &'a Vec<(i64, f64)>,
    at: usize,
}

impl<'a> Cursor<'a> {
    fn new(series: &'a Vec<(i64, f64)>, what: &str) -> Result<Cursor<'a>, String> {
        let mut k = 1;
        while k < series.len() {
            if series[k].0 <= series[k - 1].0 {
                return Err(format!("the {} doesn't run forward in time at {} s", what, series[k].0));
            }
            k += 1;
        }
        Ok(Cursor { series, at: 0 })
    }

    /// The value at second t, which is never before the last one asked for.
    fn value(&mut self, t: i64) -> Option<f64> {
        while self.at + 1 < self.series.len() && self.series[self.at + 1].0 <= t {
            self.at += 1;
        }
        match self.series.get(self.at) {
            Some((from, v)) if *from <= t => Some(*v),
            _ => None,
        }
    }

    /// The first second after t at which the value changes, or i64::MAX.
    fn next(&self, t: i64) -> i64 {
        let mut k = self.at;
        while k < self.series.len() {
            if self.series[k].0 > t {
                return self.series[k].0;
            }
            k += 1;
        }
        i64::MAX
    }
}

/// Runs the house from second 0 to `case.seconds`.
pub fn run(case: &Case) -> Result<Outcome, String> {
    if case.every <= 0 || case.seconds <= 0 {
        return Err(String::from("a run needs a length and a time between records"));
    }
    if case.cooling.is_some() && case.humidity.is_empty() {
        return Err(String::from("a house that cools needs the outdoor humidity"));
    }
    let house = &case.house;
    let stat = case.thermostat;
    let band = stat.deadband;
    let cools = case.cooling.is_some();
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

    let mut t: i64 = 0;
    let mut before: i64 = 0;
    let mut air = case.air;
    let mut mass = case.mass;
    let mut mode = Mode::Off;
    let mut last_mode = Mode::Off;
    // GridLAB-D starts the last switch at the epoch, so the first wait has long passed.
    let mut last_switch: i64 = i64::MIN / 4;
    // The air's rate of change from the last moment, K/s. The thermostat allows half a second of it.
    let mut rate_before = 0.0;
    // The temperature the house watches for next, as `house_e::update_Tevent` keeps it.
    let mut watch: Option<f64> = None;
    let mut records: Vec<Record> = Vec::new();
    let mut switches: Vec<(i64, Mode)> = Vec::new();
    let (mut heat, mut cool, mut hvac, mut drawn) = (0.0, 0.0, 0.0, 0.0);
    let (mut heating_drawn, mut cooling_drawn) = (0.0, 0.0);
    let mut weather = Cursor::new(&case.weather, "outdoor temperature")?;
    let mut humidity = Cursor::new(&case.humidity, "outdoor humidity")?;
    let light: Vec<(i64, f64)> = match &case.sun {
        Some(s) => series(s),
        None => Vec::new(),
    };
    let mut sun = Cursor::new(&light, "sky")?;
    loop {
        // The thermostat's four temperatures, then its act on the temperatures carried to this moment.
        let mut heat_on = stat.heat_setpoint - band / 2.0;
        let mut heat_off = stat.heat_setpoint + band / 2.0;
        let mut cool_on = stat.cool_setpoint + band / 2.0;
        let mut cool_off = stat.cool_setpoint - band / 2.0;
        let mut wait_ends = i64::MAX;
        if stat.full {
            if t < last_switch + stat.cycle_time {
                wait_ends = last_switch + stat.cycle_time;
            } else {
                // The heating's and the cooling's temperatures are kept apart, the last mode's way first.
                if before < last_switch + stat.last_mode_timer {
                    last_mode = Mode::Off;
                }
                if last_mode == Mode::Heat {
                    if cool_off < heat_off {
                        cool_off = heat_off;
                    }
                    if cool_on < cool_off + band {
                        cool_on = cool_off + band;
                    }
                } else {
                    if cool_off < heat_off {
                        heat_off = cool_off;
                    }
                    if heat_off < heat_on - band {
                        heat_off = heat_on - band;
                    }
                }
                if cools && cool_off < heat_off {
                    return Err(format!("the thermostat's bands overlap at {} s", t));
                }
                let slack = rate_before / 2.0;
                let was = mode;
                match mode {
                    Mode::Heat => {
                        if air > heat_off - slack {
                            mode = Mode::Off;
                        }
                    }
                    Mode::Cool => {
                        if air < cool_off - slack {
                            mode = Mode::Off;
                        }
                    }
                    Mode::Off => {
                        if cools && air > cool_on - slack {
                            mode = Mode::Cool;
                            last_mode = Mode::Cool;
                        } else if air < heat_on - slack {
                            mode = Mode::Heat;
                            last_mode = Mode::Heat;
                        }
                    }
                }
                if mode != was {
                    last_switch = t;
                    switches.push((t, mode));
                }
            }
        }
        // The heating or cooling and the gains, and the course to the next moment.
        let tout = match weather.value(t) {
            Some(v) => v,
            None => return Err(format!("no outdoor temperature at {} s", t)),
        };
        let solar = if light.is_empty() {
            0.0
        } else {
            match sun.value(t) {
                Some(v) => house.solar_aperture * v,
                None => return Err(format!("no sun at {} s", t)),
            }
        };
        let (system, power) = match mode {
            Mode::Off => (0.0, 0.0),
            Mode::Heat => match &case.heating {
                Heating::None => (0.0, 0.0),
                Heating::Gas(w) => (*w + case.fan, case.fan),
                Heating::Resistance(w) => (*w + case.fan, *w + case.fan),
                Heating::HeatPump(p) => (p.capacity_at(tout) + case.fan, p.draws_at(tout) + case.fan),
            },
            Mode::Cool => match &case.cooling {
                None => (0.0, 0.0),
                Some(c) => {
                    let capacity = c.pump.capacity_at(tout);
                    let sensible = match c.latent {
                        Some(l) => match humidity.value(t) {
                            Some(h) => l.sensible(capacity, h),
                            None => return Err(format!("no outdoor humidity at {} s", t)),
                        },
                        None => capacity,
                    };
                    (-sensible + case.fan, c.pump.draws_at(tout) + case.fan)
                }
            },
        };
        let (qa, qm) = split(house, system, internal, solar);
        let now: Course = course(house, air, mass, tout, qa, qm);
        rate_before = now.dta;
        if stat.full {
            match mode {
                Mode::Heat => {
                    if now.dta > 0.0 {
                        watch = Some(heat_off);
                    }
                }
                Mode::Cool => watch = Some(cool_off),
                Mode::Off => {
                    if now.dta < 0.0 {
                        watch = Some(heat_on);
                    } else if now.dta > 0.0 {
                        watch = Some(if cools { cool_on } else { stat.warn_high });
                    } else {
                        watch = Some(air);
                    }
                }
            }
        }
        if t % case.every == 0 {
            records.push(Record { t, air, mass, outdoor: tout, system, internal, solar, mode });
        }
        if t >= case.seconds {
            break;
        }
        let mut next = (t / case.every + 1) * case.every;
        for w in [weather.next(t), humidity.next(t), sun.next(t), wait_ends].iter() {
            if *w < next {
                next = *w;
            }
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
        if system > 0.0 {
            heat += system * span;
            heating_drawn += power * span;
        } else {
            cool -= system * span;
            cooling_drawn += power * span;
        }
        hvac += power * span;
        drawn += (drawn_by_devices + power) * span;
        let (a, m) = after(&now, span);
        air = a;
        mass = m;
        before = t;
        t = next;
    }
    Ok(Outcome { records, switches, heat, cool, hvac, heating_drawn, cooling_drawn, drawn })
}
