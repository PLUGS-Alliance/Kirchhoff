//! Sent whole, or opened first: what each way asks of the hands here, what it puts on the road and what stays here as a
//! clean stream. The steps and the grams are stage 5's own (`teardown.jsonl`); the ways are in `worlds/partner.json`.

use crate::figures;
use place::value::Value;

/// One step of stage 5's teardown.
pub struct Step {
    pub n: i64,
    pub what: String,
    pub seconds: f64,
}

/// The steps, and the grams of each stream, from stage 5's rows.
pub fn steps(rows: &Vec<Value>) -> (Vec<Step>, Vec<(String, f64)>) {
    let mut out = Vec::new();
    let mut streams = Vec::new();
    for r in rows {
        let what = r.at("what").text();
        if let Some(rest) = what.strip_prefix("step ") {
            if let Some((n, said)) = rest.split_once(": ") {
                if let Ok(n) = n.parse::<i64>() {
                    out.push(Step { n, what: String::from(said), seconds: r.at("value").num() });
                }
            }
        }
        if let Some(stream) = what.strip_prefix("grams to ") {
            streams.push((String::from(stream), r.at("value").num()));
        }
    }
    (out, streams)
}

pub struct Way {
    pub id: String,
    pub name: String,
    pub hands_s: f64,
    pub wait_s: f64,
    pub sent_g: f64,
    pub kept_g: f64,
    /// The streams that stay here.
    pub kept: Vec<String>,
}

/// Each way's hands, wait and grams. The wait is told apart: many devices wait at once.
pub fn ways(world: &Value, steps: &Vec<Step>, streams: &Vec<(String, f64)>) -> Result<Vec<Way>, String> {
    let mut all = 0.0;
    for (_, g) in streams {
        all += *g;
    }
    let wait = world.at("wait_step").text();
    let mut out = Vec::new();
    for w in world.at("ways").list() {
        let (mut hands, mut waited, mut kept) = (0.0, 0.0, 0.0);
        let mut names = Vec::new();
        for step in steps {
            if step.n <= w.at("last_step_here").int() {
                if step.what.starts_with(wait) {
                    waited += step.seconds;
                } else {
                    hands += step.seconds;
                }
            }
        }
        for k in w.at("kept").list() {
            let mut found = false;
            for (name, g) in streams {
                if name.as_str() == k.text() {
                    kept += *g;
                    names.push(name.clone());
                    found = true;
                }
            }
            if !found {
                return Err(format!("stage 5 has no stream called {}", k.text()));
            }
        }
        out.push(Way { id: String::from(w.at("id").text()), name: String::from(w.at("name").text()), hands_s: hands, wait_s: waited, sent_g: all - kept, kept_g: kept, kept: names });
    }
    Ok(out)
}

/// What a way saves against sending it whole, in CAD a device: freight not paid and scrap sold here, less the hands. The first
/// is the worst case, with each figure at its unkind end, and the second the best.
pub fn saves(world: &Value, whole: &Way, way: &Way, streams: &Vec<(String, f64)>) -> (f64, f64) {
    let grams = |name: &str| -> f64 {
        let mut g = 0.0;
        for (n, x) in streams {
            if n.contains(name) && way.kept.contains(n) {
                g += *x;
            }
        }
        g / 1000.0
    };
    let (freight, metal, cable, hands) = (figures(world, "money", "freight"), figures(world, "money", "aluminium"), figures(world, "money", "cable"), figures(world, "money", "hands"));
    let hours = (way.hands_s - whole.hands_s) / 3600.0;
    let lighter = (whole.sent_g - way.sent_g) / 1000.0;
    let at = |k: usize, h: usize| lighter * freight[k] + grams("aluminium extrusion") * metal[k] + grams("cable") * cable[k] - hours * hands[h];
    (at(0, 1), at(1, 0))
}

/// How many of the pack's fields are full, there in part, and empty.
pub fn pack(world: &Value) -> (i64, i64, i64) {
    let (mut full, mut part, mut empty) = (0, 0, 0);
    for f in world.at("pack").list() {
        match f.at("state").text() {
            "full" => full += 1,
            "part" => part += 1,
            _ => empty += 1,
        }
    }
    (full, part, empty)
}
