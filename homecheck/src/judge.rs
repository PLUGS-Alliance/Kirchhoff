//! Judges the port against GridLAB-D's answer to the same case.
//!
//! The limits are the station's, in `stations/home-gridlabd.json`, and this file holds none. They were written before
//! the first comparison was run, and the station's file says why each is what it is.
//!
//! Each finding has a stable id that the station's file lists, such as `home.temperature`.

use crate::case::{second, Change, Found};
use home::gld;
use home::run::{run, Case, Heating, Mode};
use json::{object, text, Json};

struct Row {
    t: i64,
    values: Vec<String>,
}

fn rows(found: &Found, path: &str) -> Result<Vec<Row>, String> {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return Err(format!("couldn't read {}: run GridLAB-D first", path)),
    };
    let mut all = Vec::new();
    for line in source.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        let t = second(found, parts[0])?;
        let mut values = Vec::new();
        let mut k = 1;
        while k < parts.len() {
            values.push(String::from(parts[k].trim()));
            k += 1;
        }
        all.push(Row { t, values });
    }
    Ok(all)
}

fn value(row: &Row, k: usize) -> Result<f64, String> {
    if k >= row.values.len() {
        return Err(format!("a row at {} s is short", row.t));
    }
    let s = row.values[k].as_str();
    let s = if s.starts_with('+') { &s[1..] } else { s };
    match s.parse::<f64>() {
        Ok(v) => Ok(v),
        Err(_) => Err(format!("couldn't read {} at {} s", row.values[k], row.t)),
    }
}

fn num(x: f64) -> Json {
    Json::Number(format!("{:?}", x))
}

pub fn judge(found: &Found, out: &str) -> Result<bool, String> {
    compare(found, &found.case, out, true)
}

/// Puts one planted fault into a copy of the case. The targets are the names of the case's own fields.
fn plant(case: &Case, target: &str, change: Change) -> Result<Case, String> {
    let mut f = case.clone();
    let apply = |x: f64| match change {
        Change::Times(k) => x * k,
        Change::Set(k) => k,
        Change::Add(k) => x + k,
    };
    match target {
        "house.ua" => f.house.ua = apply(f.house.ua),
        "house.ca" => f.house.ca = apply(f.house.ca),
        "house.cm" => f.house.cm = apply(f.house.cm),
        "house.hm" => f.house.hm = apply(f.house.hm),
        "house.mass_internal_gain_fraction" => {
            f.house.mass_internal_gain_fraction = apply(f.house.mass_internal_gain_fraction)
        }
        "house.mass_solar_gain_fraction" => f.house.mass_solar_gain_fraction = apply(f.house.mass_solar_gain_fraction),
        "house.solar_aperture" => f.house.solar_aperture = apply(f.house.solar_aperture),
        "sun.latitude" | "sun.longitude" | "sun.clock" | "sun.from" | "sun.direct" | "sun.diffuse" => {
            let sun = match f.sun.as_mut() {
                Some(s) => s,
                None => return Err(format!("a fault targets {}, and the case has no sun", target)),
            };
            match target {
                "sun.latitude" => sun.latitude = apply(sun.latitude),
                "sun.longitude" => sun.longitude = apply(sun.longitude),
                _ => {
                    for sky in sun.skies.iter_mut() {
                        match target {
                            "sun.clock" => sky.clock = apply(sky.clock),
                            "sun.direct" => sky.direct = apply(sky.direct),
                            "sun.diffuse" => sky.diffuse = apply(sky.diffuse),
                            _ => {
                                let v = apply(sky.from as f64);
                                if v != v.floor() {
                                    return Err(String::from("a fault leaves the sky's hours short of a whole second"));
                                }
                                sky.from = v as i64
                            }
                        }
                    }
                }
            }
        }
        "heating.capacity" => match &mut f.heating {
            Heating::Gas(w) | Heating::Resistance(w) => *w = apply(*w),
            Heating::HeatPump(p) => p.capacity = apply(p.capacity),
            Heating::None => return Err(String::from("a fault targets the heating, and the case has none")),
        },
        "heating.cop" => match &mut f.heating {
            Heating::HeatPump(p) => p.cop = apply(p.cop),
            _ => return Err(String::from("a fault targets the heat pump, and the case has none")),
        },
        "cooling.capacity" | "cooling.cop" | "cooling.latent_share" => {
            let c = match f.cooling.as_mut() {
                Some(c) => c,
                None => return Err(String::from("a fault targets the cooling, and the case has none")),
            };
            match target {
                "cooling.capacity" => c.pump.capacity = apply(c.pump.capacity),
                "cooling.cop" => c.pump.cop = apply(c.pump.cop),
                _ => match c.latent.as_mut() {
                    Some(l) => l.share = apply(l.share),
                    None => return Err(String::from("a fault targets the latent load, and the cooling has none")),
                },
            }
        }
        "fan.power" => f.fan = apply(f.fan),
        "first_device.heat_fraction" => match f.devices.get_mut(0) {
            Some(d) => d.heat_fraction = apply(d.heat_fraction),
            None => return Err(String::from("a fault targets the first device, and the house has none")),
        },
        "first_device.power" => match f.devices.get_mut(0) {
            Some(d) => d.power = apply(d.power),
            None => return Err(String::from("a fault targets the first device, and the house has none")),
        },
        "outdoor" => f.weather = f.weather.iter().map(|(t, v)| (*t, apply(*v))).collect(),
        "thermostat.deadband" => f.thermostat.deadband = apply(f.thermostat.deadband),
        "thermostat.heat_setpoint" => f.thermostat.heat_setpoint = apply(f.thermostat.heat_setpoint),
        "thermostat.cycle_time" => {
            let v = apply(f.thermostat.cycle_time as f64);
            if v != v.floor() {
                return Err(String::from("a fault leaves the cycle time short of a whole second"));
            }
            f.thermostat.cycle_time = v as i64
        }
        other => return Err(format!("no fault can target {}", other)),
    }
    Ok(f)
}

/// Small faults planted in the port's case, each of which the judge has to refuse. The score is the share caught.
pub fn planted(found: &Found, out: &str) -> Result<bool, String> {
    let mut faults: Vec<(String, Case)> = Vec::new();
    for fault in found.faults.iter() {
        let applies = match fault.when.as_deref() {
            None => true,
            Some("controlled") => found.controlled,
            Some("sun") => found.case.sun.is_some(),
            Some("heat_pump") => matches!(found.case.heating, Heating::HeatPump(_)),
            Some("cooling") => found.case.cooling.is_some(),
            Some("fan") => found.case.fan > 0.0,
            Some(_) => false,
        };
        if !applies {
            continue;
        }
        faults.push((format!("{} ({})", fault.says, fault.id), plant(&found.case, &fault.target, fault.change)?));
    }
    // A fault that leaves the port's answer as it was can't be caught, so it is counted apart, as inert.
    let clean = run(&found.case)?;
    let (mut caught, mut inert, mut missed) = (0, 0, 0);
    for (what, case) in faults.iter() {
        let faulty = run(case)?;
        let alike = |a: f64, b: f64| (a - b).abs() <= found.limits.same_energy * b.abs();
        let mut same = faulty.switches == clean.switches
            && faulty.records.len() == clean.records.len()
            && alike(faulty.heat, clean.heat)
            && alike(faulty.cool, clean.cool)
            && alike(faulty.heating_drawn, clean.heating_drawn)
            && alike(faulty.cooling_drawn, clean.cooling_drawn);
        let mut k = 0;
        while same && k < clean.records.len() {
            let (a, b) = (&faulty.records[k], &clean.records[k]);
            same = (a.air - b.air).abs() <= found.limits.same && (a.mass - b.mass).abs() <= found.limits.same;
            k += 1;
        }
        if same {
            inert += 1;
            println!("  inert here: {}", what);
            continue;
        }
        if compare(found, case, out, false)? {
            missed += 1;
            println!("  missed: {}", what);
        } else {
            caught += 1;
        }
    }
    println!("{}: the judge caught {} of {} planted faults that change the answer; {} changed nothing here", found.name, caught, caught + missed, inert);
    Ok(missed == 0)
}

fn compare(found: &Found, c: &Case, out: &str, write: bool) -> Result<bool, String> {
    let ours = run(c)?;
    let theirs = rows(found, &format!("{}/gridlabd.csv", out))?;
    if theirs.is_empty() {
        return Err(String::from("GridLAB-D wrote no rows"));
    }
    let mut findings: Vec<(&str, String)> = Vec::new();

    // The parameters, from GridLAB-D's first row.
    let first = &theirs[0];
    let pairs = [
        ("UA", c.house.ua, gld::w_per_k(value(first, 3)?)),
        ("Ca", c.house.ca, gld::j_per_k(value(first, 4)?)),
        ("Cm", c.house.cm, gld::j_per_k(value(first, 5)?)),
        ("Hm", c.house.hm, gld::w_per_k(value(first, 6)?)),
    ];
    let mut worst_parameter = 0.0f64;
    for (name, mine, gl) in pairs.iter() {
        let off = ((*mine - *gl) / *gl).abs();
        if off > worst_parameter {
            worst_parameter = off;
        }
        if !(off <= found.limits.parameters) {
            findings.push(("home.parameters", format!("{} is {:?} here and {:?} in GridLAB-D", name, mine, gl)));
        }
    }

    // The temperatures at each record.
    let limit = if found.controlled { found.limits.controlled } else { found.limits.floating };
    let mut worst_air = 0.0f64;
    let mut worst_mass = 0.0f64;
    let mut worst_at = 0i64;
    // The heat from the sun through the windows, W, at each record: how far apart at worst, and its peak in GridLAB-D.
    let sunny = c.sun.is_some();
    let mut worst_solar = 0.0f64;
    let mut worst_solar_at = 0i64;
    let mut peak_solar = 0.0f64;
    let mut matched = 0usize;
    let mut k = 0usize;
    for row in theirs.iter() {
        while k < ours.records.len() && ours.records[k].t < row.t {
            k += 1;
        }
        if k >= ours.records.len() || ours.records[k].t != row.t {
            if row.t < c.seconds {
                findings.push(("home.records", format!("GridLAB-D has a record at {} s and the port has none", row.t)));
            }
            continue;
        }
        let r = &ours.records[k];
        let air = (r.air - gld::celsius(value(row, 0)?)).abs();
        let mass = (r.mass - gld::celsius(value(row, 1)?)).abs();
        if !(air <= worst_air) {
            worst_air = air;
            worst_at = row.t;
        }
        if !(mass <= worst_mass) {
            worst_mass = mass;
        }
        if sunny {
            let theirs = gld::watts(value(row, 10)?);
            if theirs > peak_solar {
                peak_solar = theirs;
            }
            let off = (r.solar - theirs).abs();
            if !(off <= worst_solar) {
                worst_solar = off;
                worst_solar_at = row.t;
            }
        }
        matched += 1;
    }
    if !(worst_air <= limit) || !(worst_mass <= limit) {
        findings.push((
            "home.temperature",
            format!(
                "the air is {:.3e} K and the mass {:.3e} K from GridLAB-D at worst, at {} s, and {:.0e} K is allowed",
                worst_air, worst_mass, worst_at, limit
            ),
        ));
    }
    if sunny && !(worst_solar <= found.limits.solar * peak_solar) {
        findings.push((
            "home.solar",
            format!(
                "the sun's heat through the windows is {:.3e} W from GridLAB-D's at worst, at {} s, and {:.0e} of its peak, {:.1} W, is allowed",
                worst_solar, worst_solar_at, found.limits.solar, peak_solar
            ),
        ));
    }
    if matched + 1 < theirs.len() {
        findings.push(("home.records", format!("only {} of GridLAB-D's {} records were matched", matched, theirs.len())));
    }

    // The thermostat's changes of mode, and the heat and energy of the heating and cooling.
    let modes = rows(found, &format!("{}/modes.csv", out))?;
    let mut their_switches: Vec<(i64, Mode)> = Vec::new();
    let mut before = String::new();
    for row in modes.iter() {
        let mode = row.values.get(0).cloned().unwrap_or_default();
        if !before.is_empty() && mode != before && row.t > 0 {
            their_switches.push((row.t, match mode.as_str() {
                "OFF" => Mode::Off,
                "HEAT" => Mode::Heat,
                "COOL" => Mode::Cool,
                other => return Err(format!("GridLAB-D's thermostat went to {} at {} s, which the port has no mode for", other, row.t)),
            }));
        }
        before = mode;
    }
    let our_switches: Vec<(i64, Mode)> = ours.switches.iter().filter(|s| s.0 > 0).cloned().collect();
    let mut worst_switch = 0i64;
    if our_switches.len() != their_switches.len() {
        findings.push((
            "home.switch_count",
            format!("the thermostat switched {} times here and {} times in GridLAB-D", our_switches.len(), their_switches.len()),
        ));
    } else {
        let mut j = 0;
        while j < our_switches.len() {
            let (a, to_a) = our_switches[j];
            let (b, to_b) = their_switches[j];
            let gap = if a > b { a - b } else { b - a };
            if gap > worst_switch {
                worst_switch = gap;
            }
            if to_a != to_b {
                findings.push(("home.switch_direction", format!("switch {} goes to {:?} here and to {:?} in GridLAB-D", j + 1, to_a, to_b)));
            }
            j += 1;
        }
        if worst_switch > found.limits.switch {
            findings.push(("home.switch_time", format!("a switch is {} s from GridLAB-D's, and {} s is allowed", worst_switch, found.limits.switch)));
        }
    }
    // GridLAB-D's heat and energy: its system's heat into the air and its draw, each held from the second it changed
    // until the next change (gains.csv).
    let gains = rows(found, &format!("{}/gains.csv", out))?;
    let (mut their_heat, mut their_cool, mut their_hvac) = (0.0, 0.0, 0.0);
    let (mut their_heating_drawn, mut their_cooling_drawn) = (0.0, 0.0);
    let mut k = 0;
    while k < gains.len() {
        let from = gains[k].t;
        let to = if k + 1 < gains.len() { gains[k + 1].t } else { c.seconds };
        let span = (to.min(c.seconds) - from.max(0)) as f64;
        if span > 0.0 {
            let q = gld::watts(value(&gains[k], 0)?);
            let draw = value(&gains[k], 1)? * 1.0e3;
            if q > 0.0 {
                their_heat += q * span;
                their_heating_drawn += draw * span;
            } else {
                their_cool -= q * span;
                their_cooling_drawn += draw * span;
            }
            their_hvac += draw * span;
        }
        k += 1;
    }
    let part = |mine: f64, theirs: f64| if theirs > 0.0 { ((mine - theirs) / theirs).abs() } else { mine.abs() };
    if !(part(ours.heat, their_heat) <= found.limits.heat) {
        findings.push((
            "home.heat",
            format!("the heating gave {:.1} MJ here and {:.1} MJ in GridLAB-D", ours.heat / 1.0e6, their_heat / 1.0e6),
        ));
    }
    if !(part(ours.cool, their_cool) <= found.limits.cool) {
        findings.push((
            "home.cool",
            format!("the cooling took {:.1} MJ here and {:.1} MJ in GridLAB-D", ours.cool / 1.0e6, their_cool / 1.0e6),
        ));
    }
    // What the machines drew while heating and while cooling, each against its own total, so that a heat pump that
    // runs an hour in July is checked as closely as one that runs all January.
    if !(part(ours.heating_drawn, their_heating_drawn) <= found.limits.hvac) {
        findings.push((
            "home.heating_drawn",
            format!("the heating and its fan drew {:.3} MJ here and {:.3} MJ in GridLAB-D", ours.heating_drawn / 1.0e6, their_heating_drawn / 1.0e6),
        ));
    }
    if !(part(ours.cooling_drawn, their_cooling_drawn) <= found.limits.hvac) {
        findings.push((
            "home.cooling_drawn",
            format!("the cooling and its fan drew {:.3} MJ here and {:.3} MJ in GridLAB-D", ours.cooling_drawn / 1.0e6, their_cooling_drawn / 1.0e6),
        ));
    }

    let pass = findings.is_empty();
    if !write {
        return Ok(pass);
    }
    let mut said = Vec::new();
    for (id, f) in findings.iter() {
        said.push(object(vec![("id", text(id)), ("says", text(f))]));
    }
    let mut rests = Vec::new();
    for f in found.files.iter() {
        rests.push(text(f));
    }
    let verdict = object(vec![
        ("case", text(&found.name)),
        ("pass", Json::Bool(pass)),
        ("worst_parameter_part", num(worst_parameter)),
        ("worst_air_k", num(worst_air)),
        ("worst_mass_k", num(worst_mass)),
        ("worst_solar_w", num(worst_solar)),
        ("gridlabd_peak_solar_w", num(peak_solar)),
        ("records_matched", num(matched as f64)),
        ("switches", num(our_switches.len() as f64)),
        ("gridlabd_switches", num(their_switches.len() as f64)),
        ("worst_switch_s", num(worst_switch as f64)),
        ("heat_mj", num(ours.heat / 1.0e6)),
        ("gridlabd_heat_mj", num(their_heat / 1.0e6)),
        ("cool_mj", num(ours.cool / 1.0e6)),
        ("gridlabd_cool_mj", num(their_cool / 1.0e6)),
        ("hvac_mj", num(ours.hvac / 1.0e6)),
        ("gridlabd_hvac_mj", num(their_hvac / 1.0e6)),
        ("heating_drawn_mj", num(ours.heating_drawn / 1.0e6)),
        ("gridlabd_heating_drawn_mj", num(their_heating_drawn / 1.0e6)),
        ("cooling_drawn_mj", num(ours.cooling_drawn / 1.0e6)),
        ("gridlabd_cooling_drawn_mj", num(their_cooling_drawn / 1.0e6)),
        ("limits", object(vec![
            ("parameters_part", num(found.limits.parameters)),
            ("temperature_k", num(limit)),
            ("switch_s", num(found.limits.switch as f64)),
            ("heat_part", num(found.limits.heat)),
            ("solar_part_of_peak", num(found.limits.solar)),
            ("cool_part", num(found.limits.cool)),
            ("hvac_energy_part", num(found.limits.hvac)),
        ])),
        ("findings", Json::List(said)),
        ("rests_on", Json::List(rests)),
    ]);
    let mut written = String::new();
    verdict.write(&mut written);
    written.push('\n');
    let path = format!("{}/verdict.json", out);
    if std::fs::write(&path, written.as_str()).is_err() {
        return Err(format!("couldn't write {}", path));
    }
    println!(
        "{}: {}. Parameters {:.1e} apart; air {:.2e} K and mass {:.2e} K at worst over {} records; {} switches against GridLAB-D's {}, {} s apart at worst; heat {:.2} MJ against {:.2} MJ",
        found.name,
        if pass { "pass" } else { "FAIL" },
        worst_parameter,
        worst_air,
        worst_mass,
        matched,
        our_switches.len(),
        their_switches.len(),
        worst_switch,
        ours.heat / 1.0e6,
        their_heat / 1.0e6
    );
    if sunny {
        println!("  the sun's heat: {:.2e} W apart at worst, against GridLAB-D's peak of {:.1} W", worst_solar, peak_solar);
    }
    if ours.cool > 0.0 || their_cool > 0.0 || ours.hvac > 0.0 || their_hvac > 0.0 {
        println!(
            "  cooling {:.2} MJ against {:.2} MJ; heating, cooling and fan drew {:.2} MJ against {:.2} MJ",
            ours.cool / 1.0e6,
            their_cool / 1.0e6,
            ours.hvac / 1.0e6,
            their_hvac / 1.0e6
        );
    }
    for (id, f) in findings.iter() {
        println!("  {}: {}", id, f);
    }
    Ok(pass)
}
