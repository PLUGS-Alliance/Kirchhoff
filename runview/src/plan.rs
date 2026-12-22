//! `runview run`'s plan: the commands that remake a run's results, and the file each role then comes from.
//!
//! The plan is made here, from the request and runview.json's `run`; the adapter (cli/main.rs) only starts the commands
//! and writes `made.json`. Nothing here starts a program or reads a file, so it is checked and tested.

use crate::util::{fields, items, text};
use pyjson::Value;

/// One thing a run does, in order.
pub enum Step {
    /// Start a program and keep what it prints in `said` (a path from the root). A code of 1 is a verdict (a station
    /// failed) when `fails_are_verdicts`; any other code that is not 0 stops the run. `writes` is the folder it fills,
    /// emptied before it starts. Its program and arguments are absolute paths: the programs write them into their
    /// results, and keep takes out only the run's folders as it was given them.
    Start { name: String, program: String, args: Vec<String>, said: String, writes: Option<String>, fails_are_verdicts: bool },
    /// Copy a file that an earlier step made to where a later one reads it (paths from the root).
    Copy { from: String, to: String },
}

/// The steps, and the file each role comes from once they have run (paths from the repository's root).
pub struct Plan {
    pub steps: Vec<Step>,
    pub made: Vec<(String, String)>,
}

fn need(v: &Value, key: &str) -> Result<String, String> {
    let t = text(v.get(key));
    if t.is_empty() {
        return Err(format!("runview.json's `run` has no `{}`", key));
    }
    Ok(t)
}

fn at(root: &str, path: &str) -> String {
    if path.starts_with('/') {
        String::from(path)
    } else {
        format!("{}/{}", root, path)
    }
}

/// The plan for the run in `run` (its folder, from `root`). `facts` is runview.json's `run`.
pub fn plan(request: &Value, facts: &Value, root: &str, run: &str, quick: bool) -> Result<Plan, String> {
    let twin = at(root, &need(facts, "twin")?);
    let carried = format!("{}/{}", run, need(facts, "carried")?);
    let stations_out = format!("{}/{}", run, need(facts, "stations_out")?);
    let kept = format!("{}/{}", run, need(facts, "kept")?);
    let logs = format!("{}/{}", run, need(facts, "logs")?);
    let traces = format!("{}/{}", run, need(facts, "traces")?);
    let device = need(facts, "device")?;
    let firmware = need(facts, "firmware")?;
    let station = need(facts, "island_station")?;
    let island_in = need(facts, "island_in")?;
    let island_out = need(facts, "island_out")?;
    let asked_device = text(request.get("files").and_then(|f| f.get("device")));
    if asked_device.is_empty() {
        return Err(String::from("the request's `files` has no `device`"));
    }

    let mut steps = Vec::new();
    // carry: the twin through every station and profile.
    let mut args = vec![twin.clone(), at(root, &carried)];
    if quick {
        args.push(String::from("--quick"));
    }
    steps.push(Step::Start {
        name: String::from("carry"),
        program: at(root, &need(facts, "carry")?),
        args: args,
        said: format!("{}/carry.txt", logs),
        writes: Some(carried.clone()),
        fails_are_verdicts: true,
    });
    // The circuit stations, in ngspice, on the device as asked: keep reads their stations.json.
    let mut args = vec![at(root, &asked_device), at(root, &stations_out)];
    for a in items(facts.get("stations_args")) {
        args.push(text(Some(a)));
    }
    steps.push(Step::Start {
        name: String::from("stations"),
        program: at(root, &need(facts, "stations")?),
        args: args,
        said: format!("{}/stations.txt", logs),
        writes: Some(stations_out.clone()),
        fails_are_verdicts: true,
    });
    steps.push(Step::Start {
        name: String::from("keep"),
        program: at(root, &need(facts, "keep")?),
        args: vec![at(root, &carried), at(root, &stations_out), at(root, &kept)],
        said: format!("{}/keep.txt", logs),
        writes: Some(kept.clone()),
        fails_are_verdicts: false,
    });

    let mut made = Vec::new();
    for (role, file) in fields(facts.get("made")) {
        made.push((String::from(role), format!("{}/{}", kept, text(Some(file)))));
    }

    // Each profile that a trace asks for gets one run of the island station, on that profile's worst island: the file
    // carry left (`island`, in its folder), or the one a twin station writes when it is run again (`find`). A profile's
    // folder in carry holds the worst island of its last trip station, the deep ones, not of its trip; running the trip
    // again, with the same seed, finds the trip's own.
    let rerun = items(request.get("rerun_traces"));
    for r in &rerun {
        let profile = text(r.get("profile"));
        let island = text(r.get("island"));
        let find = text(r.get("find"));
        if profile.is_empty() || (island.is_empty() == find.is_empty()) {
            return Err(String::from("each of the request's `rerun_traces` needs a `profile`, and an `island` or a `find`"));
        }
        let out = format!("{}/{}", traces, profile);
        let device_as = format!("{}:{}", at(root, &format!("{}/{}", carried, device)), profile);
        let source = if find.is_empty() {
            format!("{}/{}", carried, island)
        } else {
            steps.push(Step::Start {
                name: format!("find, {}", profile),
                program: twin.clone(),
                args: vec![device_as.clone(), find.clone(), at(root, &out), at(root, &format!("{}/{}", carried, firmware))],
                said: format!("{}/find-{}.txt", logs, profile),
                writes: Some(out.clone()),
                fails_are_verdicts: true,
            });
            format!("{}/{}", out, island_out)
        };
        steps.push(Step::Copy { from: source, to: format!("{}/{}", out, island_in) });
        steps.push(Step::Start {
            name: format!("trace, {}", profile),
            program: twin.clone(),
            args: vec![
                device_as,
                station.clone(),
                at(root, &out),
                at(root, &format!("{}/{}", carried, firmware)),
            ],
            said: format!("{}/trace-{}.txt", logs, profile),
            // Its folder is emptied before the copy that comes before it (`clears`).
            writes: None,
            fails_are_verdicts: true,
        });
    }
    // Each trace the page shows comes from its profile's run, on its side: the proved code or the chip.
    let mut i = 0;
    for t in items(request.get("traces")) {
        i += 1;
        let profile = text(t.get("profile"));
        let side = text(t.get("side"));
        if !rerun.iter().any(|r| text(r.get("profile")) == profile) {
            return Err(format!("trace {} is of the profile `{}`, which no rerun trace makes", i, profile));
        }
        if side != "code" && side != "chip" {
            return Err(format!("trace {} needs a `side`, code or chip", i));
        }
        let out = format!("{}/{}", traces, profile);
        made.push((format!("trace:{}", i), format!("{}/island-trace-{}.csv", out, side)));
        made.push((format!("watch:{}", i), format!("{}/island-watch-{}.csv", out, side)));
        made.push((format!("said:{}", i), format!("{}/trace-{}.txt", logs, profile)));
    }
    Ok(Plan { steps: steps, made: made })
}

/// The folders to empty before the steps from `from` on run: each one a step fills, and each one a copy writes into.
pub fn clears(plan: &Plan, from: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for step in plan.steps.iter().skip(from) {
        let folder = match step {
            Step::Start { writes: Some(w), .. } => Some(w.clone()),
            Step::Start { .. } => None,
            Step::Copy { to, .. } => to.rfind('/').map(|i| String::from(&to[..i])),
        };
        if let Some(f) = folder {
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

fn code_of(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Int(t)) => t.parse::<i64>().ok(),
        Some(Value::Float(f)) => Some(*f as i64),
        Some(Value::Text(t)) => t.parse::<i64>().ok(),
        _ => None,
    }
}

/// How many of the plan's steps an earlier run (its `made.json`) already did, so that this run starts after them:
/// the steps it started first and ended well (0, or 1 where that is a verdict) with the same arguments, in the plan's
/// order, with the copies between them. None when the tree has changed since (`same_tree` is false: something the stations read differs from
/// the commit it ran on, or is not committed), when it was quick and this is not or the other way, or when its own tree
/// had changes not committed.
pub fn done_steps(made: &Value, plan: &Plan, root: &str, same_tree: bool, quick: bool) -> usize {
    let same_quick = match made.get("quick") {
        Some(Value::Bool(q)) => *q == quick,
        _ => false,
    };
    let clean = match made.get("clean") {
        Some(Value::Bool(c)) => *c,
        _ => !text(made.get("key")).is_empty(),
    };
    if !same_tree || !same_quick || !clean {
        return 0;
    }
    let earlier = items(made.get("steps"));
    let mut k = 0;
    let mut done = 0;
    for (i, step) in plan.steps.iter().enumerate() {
        match step {
            Step::Copy { .. } => {}
            Step::Start { name, args, fails_are_verdicts, .. } => {
                if k >= earlier.len() || text(earlier[k].get("name")) != *name {
                    return done;
                }
                // The same step with other arguments (another request, other facts) is another step. The first runs of
                // 21 December 2026 kept no arguments; their steps are matched by name.
                if let Some(Value::List(was)) = earlier[k].get("args") {
                    let now = shown_args(args, root);
                    if was.len() != now.len() || was.iter().zip(now.iter()).any(|(w, n)| text(Some(w)) != *n) {
                        return done;
                    }
                }
                let ok = match code_of(earlier[k].get("code")) {
                    Some(0) => true,
                    Some(1) => *fails_are_verdicts,
                    _ => false,
                };
                if !ok {
                    return done;
                }
                k += 1;
                done = i + 1;
            }
        }
    }
    done
}

/// A step's arguments as made.json keeps them: from the root, so no path of the machine is kept.
pub fn shown_args(args: &[String], root: &str) -> Vec<String> {
    let prefix = format!("{}/", root);
    args.iter().map(|a| a.replace(&prefix, "")).collect()
}

/// The files a page is made from: the request's, with each one a run made standing in for the one it names.
pub fn files(request: &Value, made: Option<&Value>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (role, path) in fields(request.get("files")) {
        out.push((String::from(role), text(Some(path))));
    }
    // Traces that name their own files: a run folder made before `runview run`.
    let mut i = 0;
    for t in items(request.get("traces")) {
        i += 1;
        let file = text(t.get("file"));
        if !file.is_empty() {
            out.push((format!("trace:{}", i), file));
        }
        let watch = text(t.get("watch"));
        if !watch.is_empty() {
            out.push((format!("watch:{}", i), watch));
        }
    }
    if let Some(m) = made {
        for (role, path) in fields(m.get("files")) {
            let p = text(Some(path));
            let mut found = false;
            for (r, q) in out.iter_mut() {
                if r == role {
                    *q = p.clone();
                    found = true;
                }
            }
            if !found {
                out.push((String::from(role), p));
            }
        }
    }
    out
}

/// The line the island station printed for one side, as `on the chip: the island lived 76 ms`.
pub fn said_line(printed: &str, side: &str) -> Option<String> {
    let start = format!("on the {}:", side);
    for line in printed.lines() {
        let l = line.trim();
        if l.starts_with(&start) {
            return Some(String::from(l));
        }
    }
    None
}
