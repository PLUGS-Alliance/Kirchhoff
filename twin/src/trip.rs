//! The room for the trip: runs the search, prints the answer, and writes the runs' counts and the worst islands.

use crate::plan;
use crate::rig::{self, Case, Event};
use crate::circuit::read_case;
use crate::verdict::{deep as search, Kind, everything, everything_and, judge_all, scout, planted as plants, tally, Found, Trial, Want, GROUPS};
use crate::findings::{most, note};
use device::amount::round;
use device::Device;
use json::Json;
use std::sync::Arc;

pub fn save(out: &str, name: &str, text: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(out);
    let path = format!("{}/{}", out, name);
    match std::fs::write(&path, text) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", path)),
    }
}

pub fn opens(case: &Case) -> f64 {
    match case.event {
        Event::Opens(at) => at,
        _ => 0.0,
    }
}

/// The islands that lived longest, the longest first.
fn worst(found: &Vec<Found>) -> Vec<Found> {
    let mut all = Vec::new();
    for one in found {
        if one.trial.group < 2 || one.trial.group == 10 {
            all.push(*one);
        }
    }
    all.sort_by(|a: &Found, b: &Found| b.took.unwrap_or(9.0).total_cmp(&a.took.unwrap_or(9.0)));
    all
}

/// One island with all that it takes to run it again.
fn written(one: &Found) -> String {
    let c = &one.trial.case;
    let b = &c.build;
    let mut text = String::from("{\n");
    for (name, value) in [
        ("power", c.power), ("real", c.real), ("reactive", c.reactive), ("quality", c.quality), ("hertz", c.hertz), ("volts", c.volts),
        ("fifth", c.fifth), ("seventh", c.seventh), ("phase", c.phase), ("opens", opens(c)), ("ends", c.ends), ("weak", c.weak),
        ("line_gain", b.line_gain), ("neutral_gain", b.neutral_gain), ("current_gain", b.current_gain), ("panel_gain", b.panel_gain),
        ("coil", b.coil), ("filter_coil", b.filter_coil), ("capacitor", b.capacitor), ("clock", b.clock), ("offset", b.offset),
        ("drop", b.drop), ("line_rest", b.line_rest), ("neutral_rest", b.neutral_rest), ("risen", c.risen), ("sun", c.sun), ("lived", one.took.unwrap_or(9.0)),
    ] {
        text.push_str(&format!("  \"{}\": {},\n", name, value));
    }
    text.push_str(&format!("  \"seed\": {}\n}}", c.seed));
    text
}

/// The islands of an earlier search, if its file lies in the folder as `known-islands.json`.
fn known(out: &str, limit: f64) -> Result<Vec<Trial>, String> {
    let text = match std::fs::read_to_string(&format!("{}/known-islands.json", out)) {
        Ok(text) => text,
        Err(_) => return Ok(Vec::new()),
    };
    let mut trials = Vec::new();
    let list = json::parse(&text)?;
    let empty = Vec::new();
    let items = match &list {
        Json::List(items) => items,
        _ => &empty,
    };
    for one in items {
        trials.push(Trial { case: read_case(one)?.0, want: Want::Within(limit), group: 10 });
    }
    Ok(trials)
}

/// How many of so many islands lived longer than each of these, in milliseconds.
const MARKS: [f64; 6] = [60.0, 80.0, 100.0, 120.0, 140.0, 160.0];

/// The deep search: several hundred thousand islands, with the control code as it's compiled for this computer. It tells how
/// the long ones thin out, since the longest of a sample alone says more of the sample's size than of the inverter.
pub fn deep(device: &Device, out: &str, name: &str, kind: Kind, seeds: u64, draws: usize, starts: usize) -> Result<bool, String> {
    let plan = Arc::new(plan::read(device)?);
    let set = plan::settings(device, &plan)?;
    let limit = plan.rules.island;
    let (drawn, climbed) = search(&plan, &set, kind, seeds, draws, starts, &known(out, limit)?);
    let over = |found: &Vec<Found>, mark: f64| -> usize {
        let mut count = 0;
        for one in found {
            if one.early || one.took.unwrap_or(9.0) * 1000.0 > mark {
                count += 1;
            }
        }
        count
    };
    let missed = over(&drawn, limit * 1000.0) + over(&climbed, limit * 1000.0);
    let mut all = Vec::new();
    for found in [&drawn, &climbed] {
        for one in found {
            all.push(*one);
        }
    }
    all.sort_by(|a: &Found, b: &Found| b.took.unwrap_or(9.0).total_cmp(&a.took.unwrap_or(9.0)));
    let longest = all[0].took.unwrap_or(9.0) * 1000.0;
    println!("{}: the longest of {} islands lived {} ms, {} of them over the {} ms that the rule allows.", if missed == 0 { "PASS" } else { "FAIL" },
        all.len(), round(longest, 1), missed, round(limit * 1000.0, 0));
    let mut text = format!("{{\n  \"pass\": {},\n  \"limit_ms\": {},\n  \"longest_ms\": {},\n  \"seeds\": {},\n", missed == 0, round(limit * 1000.0, 0), round(longest, 1), seeds);
    for (name, found) in [("drawn", &drawn), ("climbed", &climbed)] {
        let mut row = Vec::new();
        for mark in MARKS {
            row.push(format!("\"over_{}\": {}", round(mark, 0), over(found, mark)));
            println!("  {:8} over {:4} ms: {:6} of {:7}, {:8} in 100,000", name, round(mark, 0), over(found, mark), found.len(), round(over(found, mark) as f64 * 1.0e5 / found.len() as f64, 1));
        }
        let each = found.len() / seeds as usize;
        let mut tops = Vec::new();
        for seed in 0..seeds as usize {
            let mut top: f64 = 0.0;
            for one in found.iter().skip(seed * each).take(each) {
                let took = one.took.unwrap_or(9.0) * 1000.0;
                if took > top {
                    top = took;
                }
            }
            tops.push(round(top, 1));
        }
        println!("  {:8} the longest of each part of {}: {}", name, each, tops.join(", "));
        text.push_str(&format!("  \"{}\": {{\"runs\": {}, {}, \"longest_of_each_part_ms\": [{}]}},\n", name, found.len(), row.join(", "), tops.join(", ")));
    }
    text.push_str("  \"over_100_ms\": ");
    let mut list = Vec::new();
    for one in &all {
        if one.took.unwrap_or(9.0) > 0.1 && list.len() < 3000 {
            list.push(written(one));
        }
    }
    save(out, "trip-deep.json", &format!("{}{}\n}}\n", text, list.len()))?;
    save(out, "long-islands.json", &format!("[\n{}\n]\n", list.join(",\n")))?;
    save(out, "worst-island.json", &format!("{}\n", written(&all[0])))?;
    save(out, "worst-island.csv", &crate::more::picture(&plan, &set, &all[0].trial.case))?;
    let found = vec![most(&["net:LG"], "longest island in the deep search", longest, limit * 1000.0, "ms")];
    note(out, name, missed == 0, &format!("the longest of {} islands lived {} ms, {} of them over the rule", all.len(), round(longest, 1), missed), &found)?;
    Ok(missed == 0)
}

pub fn room(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let set = plan::settings(device, &plan)?;
    // The chip is slow to run. The code for this computer looks first, and the chip starts from what that found.
    let first = if plan.chip.is_some() {
        scout(&Arc::new(plan::read(device)?), &set, size, if size > 4000 { 3 } else { 1 })
    } else {
        Vec::new()
    };
    let found = everything_and(&plan, &set, size, 1, &first);
    let v = judge_all(&plan, &found);
    let limit = plan.rules.island * 1000.0;
    let pass = v.faults.is_empty();
    let mut all = Vec::new();
    all.push(most(&["net:LG"], "longest island", v.longest * 1000.0, limit, "ms"));
    all.push(most(&["net:LG"], "runs on bad mains that went on for too long", 100.0 * v.bad_misses as f64 / v.bad as f64, 0.0, "%"));
    all.push(most(&["device"], "healthy mains that cut the inverter off", 100.0 * v.alarms as f64 / v.healthy as f64, plan.rules.nuisance * 100.0, "%"));
    all.push(most(&["net:LF"], "distortion of the current at full load", v.distortion * 100.0, plan.rules.distortion * 100.0, "%"));
    note(out, "trip", pass, &format!("the longest of {} islands lived {} ms", v.islands, round(v.longest * 1000.0, 1)), &all)?;
    println!(
        "{}: the longest of {} islands lived {} ms, and the rule allows {} ms.",
        if pass { "PASS" } else { "FAIL" }, v.islands, round(v.longest * 1000.0, 1), round(limit, 0)
    );
    println!("  missed islands {} of {}, missed bad mains {} of {}, false alarms {} of {}, distortion {} %",
        v.island_misses, v.islands, v.bad_misses, v.bad, v.alarms, v.healthy, round(v.distortion * 100.0, 2));
    if v.chip.ticks > 0 {
        println!("  the chip ran {} ticks, {} of them unlike the code beside it, {} late, the longest {} us",
            v.chip.ticks, v.chip.odd, v.chip.late, round(v.chip.longest * 1.0e6, 2));
    }
    for fault in &v.faults {
        println!("  fault: {}", fault);
    }
    let mut text = String::from("{\n");
    if v.chip.ticks > 0 {
        text.push_str(&format!("  \"chip\": {{\"ticks\": {}, \"odd\": {}, \"late\": {}, \"longest_us\": {}}},\n",
            v.chip.ticks, v.chip.odd, v.chip.late, round(v.chip.longest * 1.0e6, 2)));
    }
    text.push_str(&format!("  \"pass\": {},\n  \"limit_ms\": {},\n  \"longest_ms\": {},\n", pass, round(limit, 1), round(v.longest * 1000.0, 1)));
    text.push_str(&format!("  \"distortion_percent\": {},\n  \"groups\": [\n", round(v.distortion * 100.0, 2)));
    for group in 0..GROUPS.len() {
        let t = tally(&found, group);
        println!("  {:40} {:6} runs, {:4} wrong, longest {:7} ms, mean {:7} ms", GROUPS[group], t.runs, t.wrong, round(t.longest * 1000.0, 1), round(t.mean * 1000.0, 1));
        text.push_str(&format!(
            "    {{\"name\": \"{}\", \"runs\": {}, \"wrong\": {}, \"longest_ms\": {}, \"mean_ms\": {}}}{}\n",
            GROUPS[group], t.runs, t.wrong, round(t.longest * 1000.0, 1), round(t.mean * 1000.0, 1), if group + 1 < GROUPS.len() { "," } else { "" }
        ));
    }
    text.push_str("  ],\n  \"worst_islands\": [\n");
    let list = worst(&found);
    let mut k = 0;
    while k < 10 && k < list.len() {
        let c = &list[k].trial.case;
        text.push_str(&format!(
            "    {{\"lived_ms\": {}, \"power\": {}, \"load_over_power\": {}, \"reactive\": {}, \"quality\": {}, \"hertz\": {}, \"volts\": {}, \"opens_s\": {}, \"fifth\": {}, \"seventh\": {}, \"weak\": {}, \"peak_volts\": {}}}{}\n",
            round(list[k].took.unwrap_or(9.0) * 1000.0, 1), round(c.power, 4), round(c.real, 4), round(c.reactive, 4), round(c.quality, 4),
            round(c.hertz, 4), round(c.volts, 2), round(opens(c), 5), round(c.fifth, 4), round(c.seventh, 4), round(c.weak, 3), round(list[k].peak, 1),
            if k < 9 { "," } else { "" }
        ));
        k += 1;
    }
    text.push_str("  ]\n}\n");
    save(out, "trip.json", &text)?;

    save(out, "worst-island.json", &format!("{}\n", written(&list[0])))?;

    // The worst island and the standard one, traced for a picture and for ngspice.
    let mut names = Vec::new();
    names.push(("trip-worst.csv", list[0].trial.case));
    for one in &found {
        if one.trial.group == 0 && one.trial.case.power == 1.0 && one.trial.case.reactive.abs() < 1.0e-9 {
            names.push(("trip-standard.csv", one.trial.case));
            break;
        }
    }
    for (name, case) in names {
        let done = rig::run(&plan, &set, &case, true);
        let mut rows = String::from("milliseconds after the switch opened,volts,amperes,hertz\n");
        for row in &done.trace {
            let since = (row[0] - opens(&case)) * 1000.0;
            if since > -50.0 && since < 250.0 {
                rows.push_str(&format!("{},{},{},{}\n", round(since, 2), round(row[1], 1), round(row[2], 3), round(row[3], 3)));
            }
        }
        save(out, name, &rows)?;
    }
    Ok(pass)
}

/// Scores the room itself on controls with a planted fault, and on controls with none.
pub fn planted(device: &Device, out: &str) -> Result<bool, String> {
    let set = plan::settings(device, &plan::read(device)?)?;
    let (mut faulty, mut missed, mut sound, mut alarms) = (0, 0, 0, 0);
    let mut rows = String::new();
    for (name, wrong, other, clock) in plants(&set) {
        let mut plan = plan::read(device)?;
        plan.tolerance.clock = clock;
        let plan = Arc::new(plan);
        let v = judge_all(&plan, &everything(&plan, &other, 1000, 5));
        let refused = !v.faults.is_empty();
        if wrong {
            faulty += 1;
            if !refused { missed += 1; }
        } else {
            sound += 1;
            if refused { alarms += 1; }
        }
        println!("{} {:48} {}", if refused == wrong { "right" } else { "WRONG" }, name, if refused { v.faults.join("; ") } else { String::from("passed") });
        rows.push_str(&format!("    {{\"name\": \"{}\", \"faulty\": {}, \"refused\": {}, \"longest_ms\": {}, \"why\": \"{}\"}},\n", name, wrong, refused, round(v.longest * 1000.0, 1), v.faults.join("; ")));
    }
    println!("missed {} of {} planted faults, refused {} of {} sound controls", missed, faulty, alarms, sound);
    rows.pop();
    rows.pop();
    save(out, "trip-planted.json", &format!("{{\n  \"faulty\": {}, \"missed\": {}, \"sound\": {}, \"false_alarms\": {},\n  \"cases\": [\n{}\n  ]\n}}\n", faulty, missed, sound, alarms, rows))?;
    Ok(missed == 0 && alarms == 0)
}
