//! Judges the port against GridLAB-D's answer to the same case.
//!
//! The limits were written before the first comparison was run, from what each check ought to give if the port is
//! faithful: the parameters are a few lines of algebra, so they agree to rounding; a floating house has an exact
//! solution, so its temperatures agree to rounding too; a house under its thermostat switches at whole seconds, and a
//! crossing that falls within rounding of a whole second may land one second apart.

use crate::case::{second, Found};
use home::gld;
use home::run::{run, Case};
use json::{object, text, Json};

/// The four parameters, as a part of GridLAB-D's.
const PARAMETERS: f64 = 1.0e-9;
/// The air and the mass at each record, K, for a house that floats.
const FLOATING: f64 = 1.0e-6;
/// The same, K, for a house under its thermostat.
const CONTROLLED: f64 = 0.01;
/// Each start and stop of the heating, seconds.
const SWITCH: i64 = 2;
/// The heat over the run, as a part of GridLAB-D's.
const HEAT: f64 = 1.0e-3;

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

/// Small faults planted in the port's case, each of which the judge has to refuse. The score is the share caught.
pub fn planted(found: &Found, out: &str) -> Result<bool, String> {
    let mut faults: Vec<(&str, Case)> = Vec::new();
    let mut f = found.case.clone();
    f.house.hm *= 1.001;
    faults.push(("the air-to-mass conductance 0.1 % high", f));
    let mut f = found.case.clone();
    f.house.ua *= 1.001;
    faults.push(("the envelope's conductance 0.1 % high", f));
    let mut f = found.case.clone();
    f.house.ca *= 0.999;
    faults.push(("the air's heat capacity 0.1 % low", f));
    let mut f = found.case.clone();
    f.house.mass_internal_gain_fraction = 0.51;
    faults.push(("51 % of the devices' heat into the mass, not 50", f));
    let mut f = found.case.clone();
    if let Some(d) = f.devices.get_mut(0) {
        d.heat_fraction -= 0.01;
    }
    faults.push(("one device gives 1 % less of its power as heat", f));
    let mut f = found.case.clone();
    f.weather = f.weather.iter().map(|(t, v)| (*t, *v + 0.01)).collect();
    faults.push(("the outdoors 0.01 K warmer", f));
    if found.controlled {
        let mut f = found.case.clone();
        f.thermostat.cycle_time += 1;
        faults.push(("the thermostat waits 121 s after a switch, not 120", f));
        let mut f = found.case.clone();
        f.thermostat.deadband *= 1.01;
        faults.push(("the thermostat's band 1 % wider", f));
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
            same = (a.air - b.air).abs() <= 1.0e-12 && (a.mass - b.mass).abs() <= 1.0e-12;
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
    let mut findings: Vec<String> = Vec::new();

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
        if !(off <= PARAMETERS) {
            findings.push(format!("{} is {:?} here and {:?} in GridLAB-D", name, mine, gl));
        }
    }

    // The temperatures at each record.
    let limit = if found.controlled { CONTROLLED } else { FLOATING };
    let mut worst_air = 0.0f64;
    let mut worst_mass = 0.0f64;
    let mut worst_at = 0i64;
    let mut matched = 0usize;
    let mut k = 0usize;
    for row in theirs.iter() {
        while k < ours.records.len() && ours.records[k].t < row.t {
            k += 1;
        }
        if k >= ours.records.len() || ours.records[k].t != row.t {
            if row.t < c.seconds {
                findings.push(format!("GridLAB-D has a record at {} s and the port has none", row.t));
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
        matched += 1;
    }
    if !(worst_air <= limit) || !(worst_mass <= limit) {
        findings.push(format!(
            "the air is {:.3e} K and the mass {:.3e} K from GridLAB-D at worst, at {} s, and {:.0e} K is allowed",
            worst_air, worst_mass, worst_at, limit
        ));
    }
    if matched + 1 < theirs.len() {
        findings.push(format!("only {} of GridLAB-D's {} records were matched", matched, theirs.len()));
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
        findings.push(format!(
            "the heating switched {} times here and {} times in GridLAB-D",
            our_switches.len(),
            their_switches.len()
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
                findings.push(format!("switch {} starts the heating in one and stops it in the other", j + 1));
            }
            j += 1;
        }
        if worst_switch > SWITCH {
            findings.push(format!("a switch is {} s from GridLAB-D's, and {} s is allowed", worst_switch, SWITCH));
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
    if !(heat_off <= HEAT) {
        findings.push(format!(
            "the heating gave {:.1} MJ here and {:.1} MJ in GridLAB-D",
            ours.heat / 1.0e6,
            their_heat / 1.0e6
        ));
    }

    let pass = findings.is_empty();
    if !write {
        return Ok(pass);
    }
    let mut said = Vec::new();
    for f in findings.iter() {
        said.push(text(f));
    }
    let verdict = object(vec![
        ("case", text(&found.name)),
        ("pass", Json::Bool(pass)),
        ("worst_parameter_part", num(worst_parameter)),
        ("worst_air_k", num(worst_air)),
        ("worst_mass_k", num(worst_mass)),
        ("records_matched", num(matched as f64)),
        ("switches", num(our_switches.len() as f64)),
        ("gridlabd_switches", num(their_switches.len() as f64)),
        ("worst_switch_s", num(worst_switch as f64)),
        ("heat_mj", num(ours.heat / 1.0e6)),
        ("gridlabd_heat_mj", num(their_heat / 1.0e6)),
        ("limits", object(vec![
            ("parameters_part", num(PARAMETERS)),
            ("temperature_k", num(limit)),
            ("switch_s", num(SWITCH as f64)),
            ("heat_part", num(HEAT)),
        ])),
        ("findings", Json::List(said)),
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
    for f in findings.iter() {
        println!("  {}", f);
    }
    Ok(pass)
}
