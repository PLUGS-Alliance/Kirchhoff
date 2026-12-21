//! `runview run`'s plan: the commands that remake a run's results, and the file each role then comes from.
//!
//! The plan is made here, from the request and runview.json's `run`; the adapter (cli/main.rs) only starts the commands
//! and writes `made.json`. Nothing here starts a program or reads a file, so it is checked and tested.

use crate::util::{fields, items, text};
use pyjson::Value;

/// One thing a run does, in order.
pub enum Step {
    /// Start a program and keep what it prints in `said`. A code of 1 is a verdict (a station failed) when
    /// `fails_are_verdicts`; any other code that is not 0 stops the run.
    Start { name: String, program: String, args: Vec<String>, said: String, fails_are_verdicts: bool },
    /// Copy a file that an earlier step made to where a later one reads it.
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

/// The plan for the run in `run` (its folder, from the root). `facts` is runview.json's `run`.
pub fn plan(request: &Value, facts: &Value, run: &str, quick: bool) -> Result<Plan, String> {
    let twin = need(facts, "twin")?;
    let carry = need(facts, "carry")?;
    let keep = need(facts, "keep")?;
    let bench = need(facts, "bench")?;
    let carried = format!("{}/{}", run, need(facts, "carried")?);
    let kept = format!("{}/{}", run, need(facts, "kept")?);
    let logs = format!("{}/{}", run, need(facts, "logs")?);
    let traces = format!("{}/{}", run, need(facts, "traces")?);
    let device = need(facts, "device")?;
    let firmware = need(facts, "firmware")?;
    let station = need(facts, "island_station")?;
    let island_in = need(facts, "island_in")?;

    let mut steps = Vec::new();
    let mut args = vec![twin.clone(), carried.clone()];
    if quick {
        args.push(String::from("--quick"));
    }
    steps.push(Step::Start {
        name: String::from("carry"),
        program: carry,
        args: args,
        said: format!("{}/carry.txt", logs),
        fails_are_verdicts: true,
    });
    steps.push(Step::Start {
        name: String::from("keep"),
        program: keep,
        args: vec![carried.clone(), bench, kept.clone()],
        said: format!("{}/keep.txt", logs),
        fails_are_verdicts: false,
    });

    let mut made = Vec::new();
    for (role, file) in fields(facts.get("made")) {
        made.push((String::from(role), format!("{}/{}", kept, text(Some(file)))));
    }

    // Each profile that a trace asks for gets one run of the island station, on that profile's worst island.
    let rerun = items(request.get("rerun_traces"));
    for r in &rerun {
        let profile = text(r.get("profile"));
        let island = text(r.get("island"));
        if profile.is_empty() || island.is_empty() {
            return Err(String::from("each of the request's `rerun_traces` needs a `profile` and an `island`"));
        }
        let out = format!("{}/{}", traces, profile);
        steps.push(Step::Copy { from: format!("{}/{}", carried, island), to: format!("{}/{}", out, island_in) });
        steps.push(Step::Start {
            name: format!("trace, {}", profile),
            program: twin.clone(),
            args: vec![
                format!("{}/{}:{}", carried, device, profile),
                station.clone(),
                out.clone(),
                format!("{}/{}", carried, firmware),
            ],
            said: format!("{}/trace-{}.txt", logs, profile),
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

/// Whether an earlier run's `made.json` can stand for this one: it finished, at the same key, as quick or as full.
/// An empty key (the tree has changes not committed) never matches, so such a run always runs again.
pub fn reusable(made: &Value, key: &str, quick: bool) -> bool {
    if key.is_empty() {
        return false;
    }
    let done = matches!(made.get("done"), Some(Value::Bool(true)));
    let same_quick = match made.get("quick") {
        Some(Value::Bool(q)) => *q == quick,
        _ => false,
    };
    done && same_quick && text(made.get("key")) == key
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
