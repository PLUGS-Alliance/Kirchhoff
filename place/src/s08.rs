//! Stage 8, the city: a substation's worth of homes, with the units as a crowd. The port of `stages/s08_city.py`; its
//! facts are in `places/city.json`.
//!
//! One unit's return after an outage is a rule: wait, then ramp to full. A fleet of units that all see the same outage
//! end at the same second returns as the sum of their curves: the convolution of the seconds at which they start with
//! one unit's curve. Each fleet is drawn as many times as the stage has draws.

use crate::common::{self, Context, Stage};
use crate::place::{self, Inputs, Sorted};
use crate::value::{b, f, fixed, general, obj, round_to, s, Value};
use draw::{Draw, Xoshiro};

#[derive(Clone, Copy)]
struct Declared {
    wait: f64,
    spread: f64,
    ramp: f64,
    unit_step: f64,
}

/// One unit's output, a share of its rating, each second after its first power: linear to full, or a step.
fn shape(ramp: f64, horizon: usize) -> Vec<f64> {
    let mut out = Vec::with_capacity(horizon);
    for j in 0..horizon {
        if ramp <= 0.0 {
            out.push(1.0);
        } else {
            let x = ((j + 1) as f64) / ramp;
            out.push(if 1.0 <= x { 1.0 } else { x });
        }
    }
    out
}

/// The share of the fleet's rating that is back each second, the greatest 1 s step, and the second at which 95 % is
/// back, for each draw of the fleet's count. Units that start in the same second take their greatest steps together, so
/// the step above the ramp's own slope adds up over them: an upper bound.
fn fleet(rng: &mut Xoshiro, count: &[i64], d: Declared, horizon: usize, keep: &[usize]) -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
    let n = count.len();
    let mut kept = Vec::new();
    let mut step = vec![0.0; n];
    let mut t95 = vec![f64::INFINITY; n];
    let unit = shape(d.ramp, horizon);
    let slope = if d.ramp > 0.0 { 1.0 / d.ramp } else { 1.0 };
    let above = place::maximum(0.0, d.unit_step / 100.0 - slope);
    for k in 0..n {
        let c = count[k] as usize;
        let mut bins = vec![0i64; horizon];
        for _ in 0..c {
            let start = if d.spread > 0.0 { 0.0 + d.wait + rng.uniform(0.0, d.spread) } else { 0.0 + d.wait + 0.0 };
            let mut second = start as i64;
            if second > (horizon - 1) as i64 {
                second = (horizon - 1) as i64;
            }
            bins[second as usize] += 1;
        }
        let mut agg = vec![0.0; horizon];
        let mut most = 0i64;
        for at in 0..horizon {
            if bins[at] > most {
                most = bins[at];
            }
            if bins[at] == 0 {
                continue;
            }
            let many = bins[at] as f64;
            for t in at..horizon {
                agg[t] += many * unit[t - at];
            }
        }
        let size = if c > 1 { c as f64 } else { 1.0 };
        for t in 0..horizon {
            agg[t] = agg[t] / size;
        }
        let mut biggest = agg[0] - 0.0;
        for t in 1..horizon {
            let rise = agg[t] - agg[t - 1];
            if rise > biggest {
                biggest = rise;
            }
        }
        step[k] = biggest + above * (most as f64) / size;
        for t in 0..horizon {
            if agg[t] >= 0.95 {
                t95[k] = (t + 1) as f64;
                break;
            }
        }
        let mut row = Vec::new();
        for at in keep {
            row.push(agg[*at]);
        }
        kept.push(row);
    }
    (kept, step, t95)
}

fn times(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(a.len());
    for k in 0..a.len() {
        out.push(a[k] * b[k]);
    }
    out
}

fn share_over(steps: &[f64], limit: f64) -> f64 {
    let mut flags = Vec::with_capacity(steps.len());
    for x in steps {
        flags.push(*x * 100.0 > limit);
    }
    place::share(&flags)
}

fn at_least(steps: &mut Vec<f64>, floor: &[f64]) {
    for k in 0..steps.len() {
        steps[k] = place::maximum(steps[k], floor[k]);
    }
}

pub fn run(ctx: &Context) -> Value {
    let file = place::place_file(ctx, "city");
    let stage = Stage::from(file.at("stage"));
    let st = &stage;
    let horizon = file.at("horizon").int() as usize;
    let limit_share = file.at("share").at("value").num();
    let inputs = Inputs::load(ctx, &file, &[]);
    let n = place::draws(ctx, 1000, 200);
    inputs.log(&mut ctx.log(st, "inputs"));
    let mut preds = Vec::new();
    let mut city = ctx.log(st, "substation");
    let mut rng = ctx.rng("city");
    let homes = inputs.draw("homes", &mut rng, n);
    let adoption = inputs.draw("adoption", &mut rng, n);
    let mut units = Vec::with_capacity(n);
    for k in 0..n {
        let u = (homes[k] * adoption[k] + 0.5).floor();
        units.push(if 1.0 >= u { 1 } else { u as i64 });
    }
    let sun = inputs.draw("sun", &mut rng, n);
    let (dp, pdc, ds) = (inputs.get("device_power"), inputs.get("panel_dc"), inputs.get("device_share"));
    let home_kw = inputs.draw("home_kw", &mut rng, n);
    let pickup = inputs.draw("pickup", &mut rng, n);
    let tau_min = inputs.draw("pickup_tau", &mut rng, n);
    let roof_share = inputs.draw("roof_share", &mut rng, n);
    let rooftop = inputs.draw("rooftop", &mut rng, n);
    let ramped = inputs.draw("roof_ramped", &mut rng, n);
    let unit_step = inputs.draw("unit_step", &mut rng, n);
    let mut rating_mw = Vec::with_capacity(n);
    let mut out_mw = Vec::with_capacity(n);
    let mut load_mw = Vec::with_capacity(n);
    let mut roof_mw = Vec::with_capacity(n);
    let mut floor = Vec::with_capacity(n);
    for k in 0..n {
        let unit_w = place::minimum(dp, pdc * ds * sun[k]);
        rating_mw.push(units[k] as f64 * dp / 1e6);
        out_mw.push(units[k] as f64 * unit_w / 1e6);
        load_mw.push(homes[k] * home_kw[k] / 1000.0);
        let roofs = (homes[k] * roof_share[k]).floor();
        roof_mw.push(roofs * rooftop[k] * 0.85 * sun[k] / 1000.0);
        floor.push(unit_step[k] / 100.0);
    }

    let ramp_device = inputs.get("t95_twin") / 0.95;
    let wait_twin = inputs.get("wait_twin");
    let figure = |v: &Value| -> f64 {
        match v {
            Value::Str(t) if t.as_str() == "wait_twin" => wait_twin,
            Value::Str(t) if t.as_str() == "device" => ramp_device,
            _ => v.num(),
        }
    };
    let mut fleets: Vec<(String, String, Declared)> = Vec::new();
    for fl in file.at("fleets").list() {
        fleets.push((String::from(fl.at("key").text()), String::from(fl.at("words").text()), Declared {
            wait: figure(fl.at("wait")), spread: figure(fl.at("spread")), ramp: figure(fl.at("ramp")), unit_step: figure(fl.at("unit_step")),
        }));
    }
    let src = "the twin: a fleet of identical units, each with its declared wait and ramp";
    let mut first = Vec::new();
    let mut at600 = Vec::new();
    for (key, words, decl) in &fleets {
        let (kept, mut step, t95) = fleet(&mut ctx.rng(&format!("fleet-{}", key)), &units, *decl, horizon, &[0, 599]);
        if key.as_str() == "A" {
            at_least(&mut step, &floor);
            for row in &kept {
                first.push(row[0]);
                at600.push(row[1]);
            }
        }
        let mut pct = Vec::with_capacity(n);
        let mut back = Vec::with_capacity(n);
        for k in 0..n {
            pct.push(step[k] * 100.0);
            back.push(if t95[k].is_finite() { t95[k] } else { horizon as f64 });
        }
        place::predict(&mut city, &mut preds, &format!("after an outage, fleet {} ({}): its greatest 1 s step", key, words), &pct, "% of the fleet", "E", src, s(key));
        place::predict(&mut city, &mut preds, &format!("after an outage, fleet {} ({}): its greatest 1 s step", key, words), &times(&step, &rating_mw), "MW", "E", src, s(key));
        place::predict(&mut city, &mut preds, &format!("after an outage, fleet {}: seconds until 95 % of the fleet is back", key), &back, "s", "E", src, s(key));
    }

    let mut roof_step = Vec::with_capacity(n);
    let mut net = Vec::with_capacity(n);
    let mut taken = Vec::with_capacity(n);
    let mut taken_share = Vec::with_capacity(n);
    let mut dip_share = Vec::with_capacity(n);
    for k in 0..n {
        roof_step.push((1.0 - ramped[k]) * roof_mw[k]);
        let tau = tau_min[k] * 60.0;
        let load1 = load_mw[k] * (1.0 + (pickup[k] - 1.0) * (-1.0 / tau).exp_nearest());
        let load600 = load_mw[k] * (1.0 + (pickup[k] - 1.0) * (-600.0 / tau).exp_nearest());
        let roof1 = roof_mw[k] * (ramped[k] * place::minimum(1.0, 0.0 / 300.0) + (1.0 - ramped[k]) * 0.0);
        net.push(load1 - first[k] * out_mw[k] - roof1);
        taken.push(at600[k] * out_mw[k]);
        taken_share.push(100.0 * at600[k] * out_mw[k] / load600);
        dip_share.push(100.0 * out_mw[k] / load_mw[k]);
    }
    place::predict(&mut city, &mut preds, "after an outage, the rooftop systems: their step at 300 s", &roof_step, "MW", "?",
                   "the twin, from the rooftop guesses; not built to the Specification", s("rooftop"));
    place::predict(&mut city, &mut preds, "after an outage: the substation's load in the first second", &net, "MW", "?", src, Value::Null);
    place::predict(&mut city, &mut preds, "after an outage: what the units take off the substation's load by 600 s", &taken, "MW", "E", src, Value::Null);
    place::predict(&mut city, &mut preds, "after an outage: the units' share of the substation's load at 600 s", &taken_share, "%", "?", src, Value::Null);
    place::predict(&mut city, &mut preds, "a dip that trips every unit: the step in the substation's load", &out_mw, "MW", "E",
                   "the twin: every unit stops within 0.16 s (stage 9 asks what share trips)", s("dip"));
    place::predict(&mut city, &mut preds, "a dip that trips every unit: that step against the substation's load", &dip_share, "%", "?", "the twin", s("dip"));
    place::predict(&mut city, &mut preds, "a dip that trips every unit: seconds until 95 % of their power is back",
                   &vec![wait_twin + inputs.get("t95_twin"); n], "s", "E", "the twin: verdicts.txt, wait and sun", s("dip"));

    let latency = inputs.draw("latency", &mut rng, n);
    city.write("predict", "a price step: this device", vec![
        ("unit", s("MW")), ("mark", s("K")), ("source", s("devices/micro-inverter.json: no radio and no command input")),
        ("p5", f(0.0)), ("p50", f(0.0)), ("p95", f(0.0)), ("case", s("price")),
    ]);
    preds.push(obj(vec![("what", s("a price step: this device")), ("p50", f(0.0))]));
    let mut linked = Vec::with_capacity(n);
    let mut ramped_cmd = Vec::with_capacity(n);
    for k in 0..n {
        linked.push(place::minimum(1.0, 1.0 / place::maximum(latency[k], 1.0)) * out_mw[k]);
        ramped_cmd.push(out_mw[k] / 300.0);
    }
    place::predict(&mut city, &mut preds, "a price step: linked units with no ramp on command, acting over their latency, their greatest 1 s step", &linked, "MW", "?",
                   "a fleet that is not this device: linked, with H2 not met", s("price"));
    place::predict(&mut city, &mut preds, "a price step: linked units with a 300 s ramp on command (H2), their greatest 1 s step", &ramped_cmd, "MW", "?",
                   "a fleet that is not this device: linked, with H2 met", s("price"));
    let digest = common::register(ctx, st, preds);

    // The device's verdicts: its declaration, then the crowd at the substation and on one transformer.
    let mut gates = ctx.log(st, "gates");
    let mut passed = Vec::new();
    let said = file.at("declaration_sources");
    let src_of = |key: &str| -> (String, String) {
        let pair = said.at(key).list();
        (String::from(pair[0].text()), String::from(pair[1].text()))
    };
    let (w_src, w_mark) = src_of("wait");
    let row = place::judge(&mut gates, "the wait before the unit feeds the wires (H10)", f(wait_twin), f(inputs.get("wait_rule")), "s", "higher",
                           &w_src, &w_mark, "design check", s("declaration"), Value::Null);
    passed.push(row.at("passed").truth());
    let (r_src, r_mark) = src_of("ramp");
    let row = place::judge(&mut gates, "the ramp from zero to full, a straight line through the twin's 95 % (H1)", f(round_to(ramp_device, 1)),
                           f(inputs.get("ramp_rule")), "s", "higher", &r_src, &r_mark, "design check", s("declaration"), Value::Null);
    passed.push(row.at("passed").truth());
    let (st_src, st_mark) = src_of("step");
    let row = place::judge(&mut gates, "the unit's greatest 1 s rise after a start (H1)", f(inputs.hi("unit_step")), f(inputs.get("step_rule")),
                           "% of rating", "lower", &st_src, &st_mark, "design check", s("declaration"), Value::Null);
    passed.push(row.at("passed").truth());
    let street_units = inputs.draw("street_units", &mut rng, n);
    let mut street = Vec::with_capacity(n);
    for k in 0..n {
        let u = (street_units[k] + 0.5).floor();
        street.push(if 2.0 >= u { 2 } else { u as i64 });
    }
    let mut decl = fleets[0].2;
    for (key, _, d) in &fleets {
        if key.as_str() == "A" {
            decl = *d;
        }
    }
    let (_, mut step_street, _) = fleet(&mut ctx.rng("street-A"), &street, decl, horizon, &[]);
    at_least(&mut step_street, &floor);
    let (_, mut step_sub, _) = fleet(&mut ctx.rng("sub-A"), &units, decl, horizon, &[]);
    at_least(&mut step_sub, &floor);
    let crowd_rule = inputs.get("crowd_rule");
    let (c_src, c_mark) = src_of("crowd");
    for (place_words, steps) in [("a substation", &step_sub), ("one transformer", &step_street)] {
        let share = share_over(steps, crowd_rule);
        let row = place::judge(&mut gates, &format!("the crowd at {}: days on which the fleet steps by more than {} % in 1 s", place_words, general(crowd_rule)), f(share),
                               f(limit_share), "share of days", "lower", &c_src, &c_mark, "the check", s("crowd"), Value::Null);
        passed.push(row.at("passed").truth());
    }

    // The pool.
    let (pool, path) = place::load_pool(ctx, st);
    let mut sorting = Vec::new();
    let (wait_rule, ramp_rule, step_rule) = (inputs.get("wait_rule"), inputs.get("ramp_rule"), inputs.get("step_rule"));
    let first_200: Vec<i64> = units[..if n < 200 { n } else { 200 }].to_vec();
    for (index, case) in pool.at("cases").list().iter().enumerate() {
        let dv = case.at("declares");
        let d = Declared { wait: dv.at("wait").num(), spread: dv.at("spread").num(), ramp: dv.at("ramp").num(), unit_step: dv.at("unit_step").num() };
        let mut broken = Vec::new();
        if d.wait < wait_rule {
            broken.push(format!("waits {} s, under {} s (H10)", general(d.wait), general(wait_rule)));
        }
        if d.ramp <= 0.0 {
            let mut words = String::from("steps to full, with no ramp (H1)");
            if d.spread > 0.0 {
                words.push_str(": a random delay does not pass");
            }
            broken.push(words);
        } else if d.ramp < ramp_rule {
            broken.push(format!("ramps to full in {} s, under {} s (H1)", general(d.ramp), general(ramp_rule)));
        }
        if d.unit_step > step_rule {
            broken.push(format!("a unit rises {} % in 1 s, over {} % (H1)", general(d.unit_step), general(step_rule)));
        }
        let mut crowd = Vec::new();
        for (where_, count) in [("substation", &first_200), ("transformer", &street)] {
            let (_, mut steps, _) = fleet(&mut ctx.rng(&format!("pool-{}-{}", index, where_)), count, d, horizon, &[]);
            if d.spread == 0.0 && d.ramp > 0.0 {
                for k in 0..steps.len() {
                    steps[k] = place::maximum(steps[k], d.unit_step / 100.0);
                }
            }
            let share = round_to(share_over(&steps, crowd_rule + 1e-9), 4);
            if share > limit_share {
                broken.push(format!("the crowd on {} steps by more than {} % in 1 s on {} % of days", where_, general(crowd_rule), fixed(share * 100.0, 0)));
            }
            crowd.push((where_, f(share)));
        }
        sorting.push(Sorted {
            case: String::from(case.at("case").text()), faulty: case.at("faulty").truth(), refused: broken.len() > 0,
            why: if broken.len() > 0 { broken.join("; ") } else { String::from("every rule holds") },
            check: String::from("design check and the check"), shares: Some(obj(crowd)), detail: None,
        });
    }
    let sorted = place::sort_pool(&mut ctx.log(st, "pool"), &sorting,
                                  &format!("{}: fleets, each refused when its declaration or its crowd breaks H1 or H10", path));

    let mut notes = ctx.log(st, "models");
    notes.note("identical waits against spread waits", &format!(
        "Fleet A's units are identical, so the fleet moves as one unit: its greatest 1 s step is one unit's, {} to {} % of the fleet. With identical waits and a step (C) the fleet comes back in one second. Spreading the waits (D) turns that step into a staircase that a substation reads as a ramp, but on one transformer of 8 units each step is an eighth of the street. A ramp (A, B) makes the spread of the waits matter little.",
        fixed(inputs.lo("unit_step"), 2), fixed(inputs.hi("unit_step"), 2)));
    notes.note("the Specification's own figure", &format!(
        "100 units of 800 VA on one street are 80 kVA at once without a ramp, about 0.27 kVA a second with one (spec feeder_loop). For 100 of this device: 25 kW at once, or {} kW a second on its ramp.",
        fixed(100.0 * 250.0 / ramp_device / 1000.0, 3)));
    let mut all = true;
    for p in &passed {
        all = all && *p;
    }
    let summary = vec![
        ("pool", sorted.clone()), ("inputs", inputs.marks_value()), ("inputs_line", s(&inputs.line())), ("predictions_sha256", s(&digest)),
        ("why_not_yet", file.at("why_not_yet").clone()), ("check", s("the check for the crowd; a design check of each declaration")),
        ("counterpart", s("a wire owner's substation data around real outages (Rev 3)")),
        ("device", obj(vec![("declaration_and_crowd_passed", b(all))])), ("place_file", s(&place::file_line(ctx, "city"))),
    ];
    common::summary(ctx, st, if all { "pass" } else { "fail" }, sorted.at("score").clone(), &["inputs", "substation", "gates", "models", "pool"], summary)
}
