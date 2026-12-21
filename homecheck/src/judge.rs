//! Judges the port against GridLAB-D's answer to the same case.
//!
//! The limits are the station's, in `stations/home-gridlabd.json`, and this file holds none. They were written before
//! the first comparison was run, and the station's file says why each is what it is.
//!
//! Each finding has a stable id that the station's file lists, such as `home.temperature`.

use crate::case::{second, Change, Found};
use home::gld;
use home::run::{run, Case};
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
        if fault.controlled_only && !found.controlled {
            continue;
        }
        if fault.sun_only && found.case.sun.is_none() {
            continue;
        }
        faults.push((format!("{} ({})", fault.says, fault.id), plant(&found.case, &fault.target, fault.change)?));
    }
    // A fault that leaves the port's answer as it was can't be caught, so it is counted apart, as inert.
    let clean = run(&found.case)?;
    let (mut caught, mut inert, mut missed) = (0, 0, 0);
    for (what, case) in faults.iter() {
        let faulty = run(case)?;
        let mut same = faulty.switches == clean.switches && faulty.records.len() == clean.records.len();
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

    // The heating's starts and stops, and its heat.
    let modes = rows(found, &format!("{}/modes.csv", out))?;
    let mut their_switches: Vec<(i64, bool)> = Vec::new();
    let mut before = String::new();
    for row in modes.iter() {
        let mode = row.values.get(0).cloned().unwrap_or_default();
        if !before.is_empty() && mode != before && row.t > 0 {
            their_switches.push((row.t, mode != "OFF"));
        }
        before = mode;
    }
    let our_switches: Vec<(i64, bool)> = ours.switches.iter().filter(|s| s.0 > 0).cloned().collect();
    let mut worst_switch = 0i64;
    if our_switches.len() != their_switches.len() {
        findings.push((
            "home.switch_count",
            format!("the heating switched {} times here and {} times in GridLAB-D", our_switches.len(), their_switches.len()),
        ));
    } else {
        let mut j = 0;
        while j < our_switches.len() {
            let (a, on_a) = our_switches[j];
            let (b, on_b) = their_switches[j];
            let gap = if a > b { a - b } else { b - a };
            if gap > worst_switch {
                worst_switch = gap;
            }
            if on_a != on_b {
                findings.push(("home.switch_direction", format!("switch {} starts the heating in one and stops it in the other", j + 1)));
            }
            j += 1;
        }
        if worst_switch > found.limits.switch {
            findings.push(("home.switch_time", format!("a switch is {} s from GridLAB-D's, and {} s is allowed", worst_switch, found.limits.switch)));
        }
    }
    let capacity = match c.heating {
        home::run::Heating::None => 0.0,
        home::run::Heating::Gas(w) => w,
        home::run::Heating::Resistance(w) => w,
    };
    // GridLAB-D's heat: its capacity over the seconds between its switches.
    let mut their_heat = 0.0;
    let mut on_since: Option<i64> = if modes.first().map(|r| r.values.get(0).map(|v| v != "OFF").unwrap_or(false)).unwrap_or(false) {
        Some(0)
    } else {
        None
    };
    for (t, on) in their_switches.iter() {
        if *on {
            on_since = Some(*t);
        } else if let Some(s) = on_since {
            their_heat += capacity * (*t - s) as f64;
            on_since = None;
        }
    }
    if let Some(s) = on_since {
        their_heat += capacity * (c.seconds - s) as f64;
    }
    let heat_off = if their_heat > 0.0 { ((ours.heat - their_heat) / their_heat).abs() } else { ours.heat.abs() };
    if !(heat_off <= found.limits.heat) {
        findings.push((
            "home.heat",
            format!("the heating gave {:.1} MJ here and {:.1} MJ in GridLAB-D", ours.heat / 1.0e6, their_heat / 1.0e6),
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
        ("limits", object(vec![
            ("parameters_part", num(found.limits.parameters)),
            ("temperature_k", num(limit)),
            ("switch_s", num(found.limits.switch as f64)),
            ("heat_part", num(found.limits.heat)),
            ("solar_part_of_peak", num(found.limits.solar)),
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
    for (id, f) in findings.iter() {
        println!("  {}: {}", id, f);
    }
    Ok(pass)
}
