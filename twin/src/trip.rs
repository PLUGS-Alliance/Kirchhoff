//! The station for the trip: runs the search, prints the answer, and writes the runs' counts and the worst islands.

use crate::plan;
use crate::rig::{self, lived, starts, Case, Dice, Event};
use crate::circuit::read_case;
use crate::verdict::{deep as search, drawn, each, Kind, everything, everything_and, judge_all, scout, planted as plants, tally, Found, Trial, Want, GROUPS};
use crate::findings::{most, note};
use device::amount::round;
use device::Device;
use json::Json;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub fn save(out: &str, name: &str, text: &str) -> Result<(), String> {
    let _ = std::fs::create_dir_all(out);
    let path = format!("{}/{}", out, name);
    match std::fs::write(&path, text) {
        Ok(_) => {
            crate::kept::wrote(&path, text);
            Ok(())
        }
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
        ("drop", b.drop), ("line_rest", b.line_rest), ("neutral_rest", b.neutral_rest), ("risen", c.risen), ("sun", c.sun), ("machine", c.motor.number()),
        ("lived", one.took.unwrap_or(9.0)),
    ] {
        text.push_str(&format!("  \"{}\": {},\n", name, value));
    }
    text.push_str(&format!("  \"seed\": {}\n}}", c.seed));
    text
}

/// The islands of an earlier search, if its file lies in the folder as `known-islands.json`.
fn known(out: &str, limit: f64) -> Result<Vec<Trial>, String> {
    let text = match crate::kept::read_to_string(&format!("{}/known-islands.json", out)) {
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
    say!("{}: the longest of {} islands lived {} ms, {} of them over the {} ms that the rule allows.", if missed == 0 { "PASS" } else { "FAIL" },
        all.len(), round(longest, 1), missed, round(limit * 1000.0, 0));
    let mut text = format!("{{\n  \"pass\": {},\n  \"limit_ms\": {},\n  \"longest_ms\": {},\n  \"seeds\": {},\n", missed == 0, round(limit * 1000.0, 0), round(longest, 1), seeds);
    for (name, found) in [("drawn", &drawn), ("climbed", &climbed)] {
        let mut row = Vec::new();
        for mark in MARKS {
            row.push(format!("\"over_{}\": {}", round(mark, 0), over(found, mark)));
            say!("  {:8} over {:4} ms: {:6} of {:7}, {:8} in 100,000", name, round(mark, 0), over(found, mark), found.len(), round(over(found, mark) as f64 * 1.0e5 / found.len() as f64, 1));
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
        say!("  {:8} the longest of each part of {}: {}", name, each, tops.join(", "));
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

pub fn station(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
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
    say!(
        "{}: the longest of {} islands lived {} ms, and the rule allows {} ms.",
        if pass { "PASS" } else { "FAIL" }, v.islands, round(v.longest * 1000.0, 1), round(limit, 0)
    );
    say!("  missed islands {} of {}, missed bad mains {} of {}, false alarms {} of {}, distortion {} %",
        v.island_misses, v.islands, v.bad_misses, v.bad, v.alarms, v.healthy, round(v.distortion * 100.0, 2));
    if v.chip.ticks > 0 {
        say!("  the chip ran {} ticks, {} of them unlike the code beside it, {} late, the longest {} us",
            v.chip.ticks, v.chip.odd, v.chip.late, round(v.chip.longest * 1.0e6, 2));
    }
    for fault in &v.faults {
        say!("  fault: {}", fault);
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
        say!("  {:40} {:6} runs, {:4} wrong, longest {:7} ms, mean {:7} ms", GROUPS[group], t.runs, t.wrong, round(t.longest * 1000.0, 1), round(t.mean * 1000.0, 1));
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

/// Scores the station itself on controls with a planted fault, and on controls with none.
pub fn planted(device: &Device, out: &str) -> Result<bool, String> {
    let set = plan::settings(device, &plan::read(device)?)?;
    let (mut faulty, mut missed, mut sound, mut alarms) = (0, 0, 0, 0);
    let mut rows = String::new();
    crate::progress::judged(false);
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
        say!("{} {:48} {}", if refused == wrong { "right" } else { "WRONG" }, name, if refused { v.faults.join("; ") } else { String::from("passed") });
        rows.push_str(&format!("    {{\"name\": \"{}\", \"faulty\": {}, \"refused\": {}, \"longest_ms\": {}, \"why\": \"{}\"}},\n", name, wrong, refused, round(v.longest * 1000.0, 1), v.faults.join("; ")));
    }
    say!("missed {} of {} planted faults, refused {} of {} sound controls", missed, faulty, alarms, sound);
    rows.pop();
    rows.pop();
    save(out, "trip-planted.json", &format!("{{\n  \"faulty\": {}, \"missed\": {}, \"sound\": {}, \"false_alarms\": {},\n  \"cases\": [\n{}\n  ]\n}}\n", faulty, missed, sound, alarms, rows))?;
    Ok(missed == 0 && alarms == 0)
}

/// An event in words, for a file.
fn told(event: Event) -> String {
    match event {
        Event::None => String::from("nothing"),
        Event::Jumps(at, degrees) => format!("the angle jumps by {} degrees at {} s", round(degrees, 2), round(at, 4)),
        Event::Notches(at, deep) => format!("notches {} V deep from {} s", round(deep, 1), round(at, 4)),
        Event::Rings(at, volts, hertz) => format!("a ringing of {} V at {} Hz from {} s", round(volts, 1), round(hertz, 0), round(at, 4)),
        Event::Slides(at, rate, most) => format!("the frequency slides by {} Hz a second, {} Hz in all, from {} s", round(rate, 3), round(most, 2), round(at, 4)),
        Event::Sags(at, long, part) => format!("a sag to {} % for {} s from {} s", round(part * 100.0, 1), round(long, 3), round(at, 4)),
        _ => String::from("another event"),
    }
}

/// Whether a run of the trip station is one of its healthy ones: the five kinds of healthy mains, and the runs held as long as the
/// profile's tables ask.
fn is_healthy(group: usize) -> bool {
    group >= 5 && group < 10 || group == 12
}

/// Where a healthy group stands among the six that `healthy` counts.
fn place(group: usize) -> usize {
    if group == 12 { 5 } else { group - 5 }
}

/// The healthy runs of the trip station alone, drawn as that station draws them. They run with the control code as it is compiled
/// for this computer, and again with the chip if there is one. For each the station says which runs cut the inverter off, and how
/// rough the time of a crossing is: how much one cycle differs from the one before, on mains that nothing has happened to yet.
/// It judges nothing, and its answer is always a pass.
pub fn healthy(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let code = Arc::new(plan::read(device)?);
    let set = plan::settings(device, &code)?;
    let mut dice = Dice::new(1);
    let (mut cases, mut groups) = (Vec::new(), Vec::new());
    for trial in drawn(&code, &set, size, &mut dice) {
        if is_healthy(trial.group) {
            cases.push(trial.case);
            groups.push(trial.group);
        }
    }
    let mut paths = Vec::new();
    paths.push((String::from("code"), code.clone()));
    if firmware.len() > 0 {
        paths.push((String::from("chip"), Arc::new(plan::read_with(device, firmware)?)));
    }
    let mut runs = Vec::new();
    for (_, plan) in &paths {
        runs.push(each(plan, &set, &cases));
    }
    let mut text = String::from("{\n  \"paths\": [\n");
    let mut cut = Vec::new();
    for p in 0..paths.len() {
        let outs = &runs[p];
        let mut steps: Vec<f64> = Vec::new();
        let mut wrong = vec![0usize; 6];
        for k in 0..outs.len() {
            let start = starts(cases[k].event, cases[k].ends);
            let mut last = -1.0;
            for row in &outs[k].watched {
                if row[0] < 0.25 || row[0] >= start {
                    last = -1.0;
                    continue;
                }
                if last > 0.0 {
                    steps.push(row[2] - last);
                }
                last = row[2];
            }
            if outs[k].tripped.is_some() {
                wrong[place(groups[k])] += 1;
                if !cut.contains(&k) {
                    cut.push(k);
                }
            }
        }
        let n = if steps.is_empty() { 1.0 } else { steps.len() as f64 };
        let mut squares = 0.0;
        for one in &steps {
            squares += one * one;
        }
        let mut sizes: Vec<f64> = Vec::new();
        for one in &steps {
            sizes.push(if *one < 0.0 { -*one } else { *one });
        }
        sizes.sort_by(|a: &f64, b: &f64| a.total_cmp(b));
        let at = |part: f64| -> f64 { if sizes.is_empty() { 0.0 } else { sizes[((sizes.len() - 1) as f64 * part) as usize] } };
        let over = |most: f64| -> usize {
            let mut count = 0;
            for one in &sizes {
                if *one > most {
                    count += 1;
                }
            }
            count
        };
        let rms = (squares / n).sqrt();
        say!("{}: {} healthy runs, {} cut off ({} steady, {} slides, {} angle jumps, {} notches and ringing, {} sags, {} held as long as the tables ask)",
            paths[p].0, outs.len(), wrong[0] + wrong[1] + wrong[2] + wrong[3] + wrong[4] + wrong[5], wrong[0], wrong[1], wrong[2], wrong[3], wrong[4], wrong[5]);
        say!("  change of the cycle from one crossing to the next, before any event: {} crossings, rms {} ns, 99 % under {} ns, 99.9 % under {} ns, most {} ns, {} over 8 us, {} over 16 us",
            steps.len(), round(rms, 0), round(at(0.99), 0), round(at(0.999), 0), round(at(1.0), 0), over(8000.0), over(16000.0));
        text.push_str(&format!("    {{\"path\": \"{}\", \"runs\": {}, \"cut_off\": [{}, {}, {}, {}, {}, {}], \"crossings\": {}, \"rms_ns\": {}, \"p99_ns\": {}, \"p999_ns\": {}, \"most_ns\": {}, \"over_8_us\": {}, \"over_16_us\": {}}}{}\n",
            paths[p].0, outs.len(), wrong[0], wrong[1], wrong[2], wrong[3], wrong[4], wrong[5], steps.len(), round(rms, 0), round(at(0.99), 0), round(at(0.999), 0),
            round(at(1.0), 0), over(8000.0), over(16000.0), if p + 1 < paths.len() { "," } else { "" }));
    }
    text.push_str("  ],\n  \"cut_off\": [\n");
    let mut items = Vec::new();
    for k in &cut {
        let case = &cases[*k];
        let start = starts(case.event, case.ends);
        let mut parts = Vec::new();
        for p in 0..paths.len() {
            let o = &runs[p][*k];
            let mut rows = Vec::new();
            for row in &o.watched {
                if row[0] > start - 0.06 && row[0] < start + 1.2 && (o.tripped.is_none() || row[0] < o.tripped.unwrap_or(0.0) + 0.01) {
                    rows.push(format!("[{}, {}, {}, {}, {}, {}]", round(row[0] - start, 5), row[1], row[2], row[3], row[4], row[5]));
                }
            }
            parts.push(format!("\"{}\": {{\"cut_after_s\": {}, \"watched\": [{}]}}", paths[p].0,
                match o.tripped { Some(at) => format!("{}", round(at - start, 5)), None => String::from("null") }, rows.join(", ")));
        }
        items.push(format!("    {{\"run\": {}, \"group\": \"{}\", \"event\": \"{}\", \"seed\": {}, \"volts\": {}, \"hertz\": {}, \"power\": {}, \"weak\": {}, \"clock\": {}, {}}}",
            k, GROUPS[groups[*k]], told(case.event), case.seed, round(case.volts, 2), round(case.hertz, 4), round(case.power, 3), round(case.weak, 3),
            case.build.clock, parts.join(", ")));
    }
    text.push_str(&items.join(",\n"));
    text.push_str("\n  ]\n}\n");
    save(out, "trip-healthy.json", &text)?;
    Ok(true)
}

/// Traces some of those healthy runs, tick by tick, with the control code and with the chip: what the two pins at the mains read,
/// and what the watch over the crossings held. The runs are named by their place among the healthy runs, in `trace-runs.txt` in the
/// folder. Without that file it traces the first.
pub fn healthy_traced(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let code = Arc::new(plan::read(device)?);
    let set = plan::settings(device, &code)?;
    let mut dice = Dice::new(1);
    let mut cases = Vec::new();
    for trial in drawn(&code, &set, size, &mut dice) {
        if is_healthy(trial.group) {
            cases.push(trial.case);
        }
    }
    let mut which = Vec::new();
    if let Ok(text) = crate::kept::read_to_string(&format!("{}/trace-runs.txt", out)) {
        for word in text.split_whitespace() {
            if let Ok(k) = word.parse::<usize>() {
                if k < cases.len() {
                    which.push(k);
                }
            }
        }
    }
    if which.is_empty() {
        which.push(0);
    }
    let mut paths = Vec::new();
    paths.push((String::from("code"), code.clone()));
    if firmware.len() > 0 {
        paths.push((String::from("chip"), Arc::new(plan::read_with(device, firmware)?)));
    }
    for k in &which {
        for (name, plan) in &paths {
            let done = rig::run(plan, &set, &cases[*k], true);
            let mut rows = String::from("time,line,neutral,bridge\n");
            for row in &done.reads {
                rows.push_str(&format!("{},{},{},{}\n", round(row[0], 7), row[1], row[2], row[3]));
            }
            save(out, &format!("trace-{}-{}.csv", k, name), &rows)?;
            let mut rows = String::from("time,finer,cycle,lag,asking,grown\n");
            for row in &done.watched {
                rows.push_str(&format!("{},{},{},{},{},{}\n", round(row[0], 7), row[1], row[2], row[3], row[4], row[5]));
            }
            save(out, &format!("watch-{}-{}.csv", k, name), &rows)?;
            say!("run {} on the {}: {} ticks, cut off {}", k, name, done.reads.len(),
                match done.tripped { Some(at) => format!("at {} s", round(at, 4)), None => String::from("never") });
        }
    }
    Ok(true)
}

/// Traces an island from a file such as `worst-island.json`, named `trace-island.json` in the folder: the watch over the crossings
/// after each crossing, with the control code as it is compiled for this computer, and with the chip if there is one.
pub fn island_traced(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    let code = Arc::new(plan::read(device)?);
    let set = plan::settings(device, &code)?;
    let text = match crate::kept::read_to_string(&format!("{}/trace-island.json", out)) {
        Ok(text) => text,
        Err(_) => return Err(format!("there is no {}/trace-island.json", out)),
    };
    let (case, opens) = read_case(&json::parse(&text)?)?;
    let mut paths = Vec::new();
    paths.push((String::from("code"), code.clone()));
    if firmware.len() > 0 {
        paths.push((String::from("chip"), Arc::new(plan::read_with(device, firmware)?)));
    }
    for (name, plan) in &paths {
        let done = rig::run(plan, &set, &case, true);
        let mut rows = String::from("milliseconds after the switch opened,finer,cycle,lag,asking,grown\n");
        for row in &done.watched {
            rows.push_str(&format!("{},{},{},{},{},{}\n", round((row[0] - opens) * 1000.0, 3), row[1], row[2], row[3], row[4], row[5]));
        }
        save(out, &format!("island-watch-{}.csv", name), &rows)?;
        let mut rows = String::from("milliseconds after the switch opened,volts,amperes,hertz,speed or volts of the machine\n");
        for row in &done.trace {
            rows.push_str(&format!("{},{},{},{},{}\n", round((row[0] - opens) * 1000.0, 3), round(row[1], 2), round(row[2], 3), round(row[3], 4), round(row[8], 3)));
        }
        save(out, &format!("island-trace-{}.csv", name), &rows)?;
        say!("on the {}: the island lived {}", name, match lived(&case, &done) {
            Some(took) => format!("{} ms", round(took * 1000.0, 1)),
            None => String::from("to the end"),
        });
    }
    Ok(true)
}

/// Folds the bits of what a run gave into one number, so that two builds of the twin can be held against each other.
struct Digest {
    sum: u64,
}

impl Digest {
    fn word(&mut self, word: u64) {
        self.sum = (self.sum ^ word).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(29);
    }

    fn real(&mut self, value: f64) {
        self.word(value.to_bits());
    }

    fn time(&mut self, value: Option<f64>) {
        match value {
            Some(at) => self.real(at),
            None => self.word(0x4E4F4E45),
        }
    }

    fn reals(&mut self, values: &[f64]) {
        self.word(values.len() as u64);
        for value in values {
            self.real(*value);
        }
    }
}

/// The digest of all that came of a run: every figure of the outcome, to its last bit, and what the chip did.
pub fn digest(o: &rig::Outcome) -> u64 {
    let mut d = Digest { sum: 0xCBF29CE484222325 };
    for at in [o.tripped, o.began, o.opened, o.first_high, o.first_swell] {
        d.time(at);
    }
    for (time, which, volts) in &o.closings {
        d.real(*time);
        d.word(*which as u64);
        d.real(*volts);
    }
    d.word(match o.flaw {
        control::Flaw::Nothing => 0,
        control::Flaw::LineWelded => 1,
        control::Flaw::NeutralWelded => 2,
        control::Flaw::BothWelded => 3,
        control::Flaw::StaysOpen => 4,
    });
    d.reals(&[o.last_power, o.link_alone, o.distortion, o.sent, o.power_factor, o.amps, o.direct, o.peak, o.link_peak, o.last_volts,
        o.last_high, o.swell, o.taken, o.possible, o.panel_low]);
    d.reals(&o.high_for);
    d.reals(&o.powers);
    d.word(o.watched.len() as u64);
    for row in &o.watched {
        d.reals(row);
    }
    let c = &o.chip;
    for word in [c.ticks, c.odd, c.late, c.longest.to_bits(), c.notes as u64, c.resets as u64, c.lost as u64, c.deepest as u64] {
        d.word(word);
    }
    d.word(o.notes.len() as u64);
    for note in &o.notes {
        for byte in note.as_bytes() {
            d.word(*byte as u64);
        }
    }
    d.sum
}

/// Writes the firmware's image out as functions for the chip's model: `native.rs`, which belongs into `chip/src`. See `chip/src/spell.rs`.
pub fn spell(device: &Device, out: &str, firmware: &str) -> Result<bool, String> {
    let mut plan = plan::read_with(device, firmware)?;
    let Some(booted) = &mut plan.chip else {
        return Err(String::from("there is no firmware to spell out: name its folder"));
    };
    // Some runs show which loads and stores go to a part's register and not to memory.
    let taken = booted.chip.counts();
    let mut chip = booted.chip.clone();
    let plan = Arc::new(plan);
    let set = plan::settings(device, &plan)?;
    let mut dice = Dice::new(1);
    let trials = drawn(&plan, &set, 1000, &mut dice);
    let mut cases = Vec::new();
    for k in 0..96 {
        cases.push(trials[(2 * k + 1) * trials.len() / 192].case);
    }
    each(&plan, &set, &cases);
    let counts: Vec<u32> = taken.iter().map(|count| count.load(Ordering::Relaxed)).collect();
    let text = chip.spell(&counts);
    say!("{} functions", text.matches("\nfn at_").count());
    save(out, "native.rs", &text)?;
    Ok(true)
}

/// So many of the trip station's own runs, spread evenly over its kinds, each with the digest of all that came of it. It judges
/// the device not at all. Two builds of the twin give the same answers on these runs if `trip-bits.txt` is the same in both. With the
/// program's folder it also holds the chip's short ways against the long one, step by step, and fails if they part.
pub fn bits(device: &Device, out: &str, size: usize, runs: usize, both: bool, firmware: &str) -> Result<bool, String> {
    let mut plan = plan::read_with(device, firmware)?;
    if let Some(booted) = &mut plan.chip {
        // Not where only the time counts.
        booted.chip.probe = if both { Some(1) } else { None };
    }
    if let Some(booted) = &plan.chip {
        let (hold, all) = booted.chip.pieces();
        say!("{} of the {} functions that the program was spelled out as hold for this image", hold, all);
    }
    let plan = Arc::new(plan);
    let set = plan::settings(device, &plan)?;
    let mut dice = Dice::new(1);
    let trials = drawn(&plan, &set, size, &mut dice);
    let mut cases = Vec::new();
    let mut groups = Vec::new();
    for k in 0..runs {
        let trial = &trials[(2 * k + 1) * trials.len() / (2 * runs)];
        cases.push(trial.case);
        groups.push(trial.group);
    }
    let outs = each(&plan, &set, &cases);
    let mut apart = 0;
    if both && plan.chip.is_some() {
        // Without the probe the chip goes past the ends of the rig's steps, as it does in every run that counts.
        let bare = each(&Arc::new(plan::read_with(device, firmware)?), &set, &cases);
        for k in 0..runs {
            if digest(&outs[k]) != digest(&bare[k]) {
                apart += 1;
                say!("run {} comes out otherwise without the probe", k);
            }
        }
    }
    // The same runs again with a chip that takes no short way. Each has to come out the same to the last bit.
    if both && plan.chip.is_some() {
        let mut slow = plan::read_with(device, firmware)?;
        if let Some(booted) = &mut slow.chip {
            booted.chip.probe = Some(1);
            booted.chip.careful = true;
        }
        let again = each(&Arc::new(slow), &set, &cases);
        for k in 0..runs {
            if digest(&outs[k]) != digest(&again[k]) || outs[k].chip.mark != again[k].chip.mark {
                apart += 1;
                say!("run {} comes out otherwise on a chip that takes no short way", k);
            }
        }
    }
    let mut text = String::new();
    let (mut all, mut states) = (Digest { sum: 0 }, Digest { sum: 0 });
    let (mut ticks, mut steps) = (0, 0);
    for k in 0..runs {
        let one = digest(&outs[k]);
        steps += outs[k].chip.steps;
        all.word(one);
        states.word(outs[k].chip.mark);
        ticks += outs[k].chip.ticks;
        text.push_str(&format!("{} {} {:016x} {:016x} {} {}\n", k, groups[k], one, outs[k].chip.mark, outs[k].chip.ticks, match outs[k].tripped { Some(at) => format!("{}", at), None => String::from("-") }));
    }
    say!("{} runs, {} ticks and {} instructions on the chip, digest {:016x}, chip's states {:016x}", runs, ticks, steps, all.sum, states.sum);
    save(out, "trip-bits.txt", &text)?;
    if both && plan.chip.is_some() {
        say!("{}: {} of {} runs come out otherwise on a chip that takes no short way", if apart == 0 { "PASS" } else { "FAIL" }, apart, runs);
    }
    Ok(apart == 0)
}
