//! Stage 7, the neighbourhood: one street of homes on one distribution transformer, at midday and on a winter evening.
//! The port of `stages/s07_neighbourhood.py`; its facts are in `places/neighbourhood.json`.
//!
//! The street is solved by the linear method of PLUGS's feeder model (plugs-models models/feeder): each leg of the
//! split-phase secondary carries the homes' net power, and the voltage at the far customer rises by the sum of R P + X Q
//! over the transformer, the secondary and the far customer's drop, divided by the voltage held at the transformer. A
//! power-flow solver such as OpenDSS would replace this with the full nonlinear solution; see the README's Solver port.

use crate::arr;
use crate::common::{self, Context, Stage};
use crate::place::{self, Inputs, Sorted};
use crate::value::{b, f, fixed, obj, round_to, s, texts, Value};
use draw::{Draw, Xoshiro};

const KFT: f64 = 304.8;

/// The figures of a street, each one a draw, and the homes' own figures, `homes` to a draw.
struct Street {
    n: usize,
    homes_most: usize,
    held_volts: Vec<f64>,
    held_evening: Vec<f64>,
    xfmr_kva: Vec<f64>,
    pct_z: Vec<f64>,
    xfmr_xr: Vec<f64>,
    sec_r: Vec<f64>,
    sec_x: Vec<f64>,
    sec_length: Vec<f64>,
    neutral_ratio: Vec<f64>,
    drop_r: Vec<f64>,
    drop_x: Vec<f64>,
    drop_length: Vec<f64>,
    customers: Vec<f64>,
    sun: Vec<f64>,
    midday_load: Vec<f64>,
    evening_load: Vec<f64>,
    load_pf: Vec<f64>,
    roof_share: Vec<f64>,
    roof_derate: Vec<f64>,
    homes: Vec<i64>,
    /// (n, homes_most), row by row.
    spread: Vec<f64>,
    /// (n, homes_most, 2): true where a home's unit k is on leg a.
    leg: Vec<bool>,
    has_roof: Vec<bool>,
    roof_kw: Vec<f64>,
}

/// What one solve of a street gives, for each draw.
struct Solved {
    v_far: Vec<f64>,
    units_rise: Vec<f64>,
    loading: Vec<f64>,
    reverse: Vec<f64>,
    roof_kw: Vec<f64>,
}

enum UnitW {
    Each,
    Same(f64),
    Drawn(Vec<f64>),
}

/// A figure of the street for each draw: the stage's own input, or a pool case's number or P10/P50/P90.
fn figure(inputs: &Inputs, name: &str, rng: &mut Xoshiro, n: usize, over: &Value) -> Vec<f64> {
    if let Some(v) = over.get(name) {
        if let Value::List(x) = v {
            let (low, high) = inputs.cuts(name);
            return place::split(rng, x[0].num(), x[1].num(), x[2].num(), n, low, high, false);
        }
        return vec![v.num(); n];
    }
    inputs.draw(name, rng, n)
}

fn homes_of(customers: &[f64], most: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(customers.len());
    for c in customers {
        let mut h = (*c + 0.5).floor();
        if h < 1.0 {
            h = 1.0;
        }
        if h > most as f64 {
            h = most as f64;
        }
        out.push(h as i64);
    }
    out
}

/// Every random figure of the street, drawn once, so that each adoption and each snapshot shares them.
fn draw_street(inputs: &Inputs, rng: &mut Xoshiro, n: usize, over: &Value, most: usize) -> Street {
    let fig = |name: &str, rng: &mut Xoshiro| figure(inputs, name, rng, n, over);
    let held_volts = fig("held_volts", rng);
    let held_evening = fig("held_evening", rng);
    let xfmr_kva = fig("xfmr_kva", rng);
    let pct_z = fig("pct_z", rng);
    let xfmr_xr = fig("xfmr_xr", rng);
    let sec_r = fig("sec_r", rng);
    let sec_x = fig("sec_x", rng);
    let sec_length = fig("sec_length", rng);
    let neutral_ratio = fig("neutral_ratio", rng);
    let drop_r = fig("drop_r", rng);
    let drop_x = fig("drop_x", rng);
    let drop_length = fig("drop_length", rng);
    let customers = fig("customers", rng);
    let sun = fig("sun", rng);
    let midday_load = fig("midday_load", rng);
    let evening_load = fig("evening_load", rng);
    let load_pf = fig("load_pf", rng);
    let roof_share = fig("roof_share", rng);
    let roof_derate = fig("roof_derate", rng);
    let homes = homes_of(&customers, most);
    let mut columns = Vec::new();
    for _ in 0..most {
        columns.push(figure(inputs, "home_spread", rng, n, over));
    }
    let mut spread = vec![0.0; n * most];
    for i in 0..n {
        for h in 0..most {
            spread[i * most + h] = columns[h][i];
        }
    }
    let odds = inputs.get("leg_odds");
    let mut leg = vec![false; n * most * 2];
    for k in 0..n * most * 2 {
        leg[k] = rng.random() < odds;
    }
    let mut has_roof = vec![false; n * most];
    for i in 0..n {
        for h in 0..most {
            has_roof[i * most + h] = rng.random() < roof_share[i];
        }
    }
    let mut roof_columns = Vec::new();
    for _ in 0..most {
        roof_columns.push(figure(inputs, "rooftop", rng, n, over));
    }
    let mut roof_kw = vec![0.0; n * most];
    for i in 0..n {
        for h in 0..most {
            roof_kw[i * most + h] = roof_columns[h][i];
        }
    }
    Street {
        n, homes_most: most, held_volts, held_evening, xfmr_kva, pct_z, xfmr_xr, sec_r, sec_x, sec_length, neutral_ratio, drop_r,
        drop_x, drop_length, customers, sun, midday_load, evening_load, load_pf, roof_share, roof_derate, homes, spread, leg, has_roof,
        roof_kw,
    }
}

/// The feeder model's point run: odd kits from the far end on leg b, even on leg a.
fn alternate(number: f64, count: f64) -> bool {
    arr::py_mod(count - number, 2.0) != 1.0
}

/// The far customer's voltage, the units' own rise and the transformer's loading, for each draw.
fn street(st: &Street, inputs: &Inputs, share: f64, units: usize, unit_w: &UnitW, roof: bool, evening: bool, legs_alternate: bool) -> Solved {
    let (n, most) = (st.n, st.homes_most);
    let (dp, pdc, ds) = (inputs.get("device_power"), inputs.get("panel_dc"), inputs.get("device_share"));
    let mut out = Solved { v_far: Vec::new(), units_rise: Vec::new(), loading: Vec::new(), reverse: Vec::new(), roof_kw: Vec::new() };
    let mut pa = vec![0.0; most];
    let mut pb = vec![0.0; most];
    let mut qa = vec![0.0; most];
    let mut ua = vec![0.0; most];
    let mut ub = vec![0.0; most];
    let mut roof_w = vec![0.0; most];
    let mut both = vec![0.0; most];
    for i in 0..n {
        let homes = st.homes[i];
        let hf = homes as f64;
        let count = (share * hf + 0.5).floor();
        let w = match unit_w {
            UnitW::Each => place::minimum(dp, pdc * ds * st.sun[i]),
            UnitW::Same(x) => *x,
            UnitW::Drawn(x) => x[i],
        };
        let volts = if evening { st.held_evening[i] } else { st.held_volts[i] };
        let pf = st.load_pf[i];
        let tan = (1.0 - pf * pf).sqrt() / pf;
        for h in 0..most {
            let wh = (h + 1) as i64;
            let here = wh <= homes;
            let far = wh == homes;
            let number = ((wh as f64) * count / hf).floor();
            let before = (((wh - 1) as f64) * count / hf).floor();
            let fitted = here && number > before;
            let mut a = 0.0;
            let mut bb = 0.0;
            if !evening {
                for k in 0..units {
                    let first = far && k == 0;
                    let on_a = if legs_alternate { alternate(number, count) || first } else { st.leg[(i * most + h) * 2 + k] || first };
                    a += if fitted && on_a { w } else { 0.0 };
                    bb += if fitted && !on_a { w } else { 0.0 };
                }
            }
            let rw = if roof && !evening && here && st.has_roof[i * most + h] {
                st.roof_kw[i * most + h] * 1000.0 * st.sun[i] * st.roof_derate[i]
            } else {
                0.0
            };
            let load = if !here {
                0.0
            } else if evening {
                st.evening_load[i] * 1000.0 * st.spread[i * most + h]
            } else {
                st.midday_load[i] * st.spread[i * most + h]
            };
            ua[h] = a;
            ub[h] = bb;
            roof_w[h] = rw;
            pa[h] = a + rw / 2.0 - load / 2.0;
            pb[h] = bb + rw / 2.0 - load / 2.0;
            qa[h] = -load / 2.0 * tan;
        }
        let z_base = 57600.0 / (st.xfmr_kva[i] * 1000.0);
        let root = (1.0 + st.xfmr_xr[i] * st.xfmr_xr[i]).sqrt();
        let r_leg = st.pct_z[i] / 100.0 * z_base / root / 2.0;
        let x_leg = st.pct_z[i] / 100.0 * z_base * st.xfmr_xr[i] / root / 2.0;
        let (sec_r, sec_x) = (st.sec_r[i] / KFT, st.sec_x[i] / KFT);
        let (drop_r, drop_x) = (st.drop_r[i] / KFT, st.drop_x[i] / KFT);
        let (ratio, drop) = (st.neutral_ratio[i], st.drop_length[i]);
        let rise = |pa: &[f64], pb: &[f64], qa: &[f64]| -> f64 {
            let xfmr = (r_leg * arr::pairwise(pa) + x_leg * arr::pairwise(qa)) / volts;
            let mut sec_terms = vec![0.0; most];
            let mut drop_terms = vec![0.0; most];
            for h in 0..most {
                let wh = (h + 1) as i64;
                let dist = if wh <= homes { (wh as f64) / hf * st.sec_length[i] } else { 0.0 };
                sec_terms[h] = dist * (sec_r * pa[h] + sec_r * ratio * (pa[h] - pb[h]) + sec_x * qa[h]);
                let far_drop = if wh == homes { drop } else { 0.0 };
                drop_terms[h] = far_drop * (drop_r * pa[h] + drop_r * ratio * (pa[h] - pb[h]) + drop_x * qa[h]);
            }
            let sec = arr::pairwise(&sec_terms) / volts;
            let drp = arr::pairwise(&drop_terms) / volts;
            xfmr + sec + drp
        };
        out.v_far.push(volts + rise(&pa, &pb, &qa));
        out.units_rise.push(rise(&ua, &ub, &vec![0.0; most]));
        let kva = st.xfmr_kva[i] * 1000.0;
        let q_sum = arr::pairwise(&qa);
        let (sum_a, sum_b) = (arr::pairwise(&pa), arr::pairwise(&pb));
        let leg_a = (sum_a * sum_a + q_sum * q_sum).sqrt();
        let leg_b = (sum_b * sum_b + q_sum * q_sum).sqrt();
        for h in 0..most {
            both[h] = pa[h] + pb[h];
        }
        let export = arr::pairwise(&both);
        out.loading.push(place::maximum(leg_a, leg_b) / (kva / 2.0));
        out.reverse.push(place::maximum(export, 0.0) / kva);
        out.roof_kw.push(arr::pairwise(&roof_w) / 1000.0);
    }
    out
}

/// The feeder model's port-check case, each figure at its P50.
fn feeder_point(inputs: &Inputs, c: &Value, share: f64, most: usize) -> f64 {
    let one = |key: &str| vec![c.at(key).num()];
    let st = Street {
        n: 1, homes_most: most, held_volts: one("held_volts"), held_evening: one("held_volts"), xfmr_kva: one("xfmr_kva"),
        pct_z: one("pct_z"), xfmr_xr: one("xfmr_xr"), sec_r: one("sec_r"), sec_x: one("sec_x"), sec_length: one("sec_length"),
        neutral_ratio: one("neutral_ratio"), drop_r: one("drop_r"), drop_x: one("drop_x"), drop_length: one("drop_length"),
        customers: one("customers"), sun: one("sun"), midday_load: one("midday_load"), evening_load: vec![0.0], load_pf: one("load_pf"),
        roof_share: vec![0.0], roof_derate: vec![0.0], homes: vec![c.at("homes").int()], spread: vec![1.0; most],
        leg: vec![true; most * 2], has_roof: vec![false; most], roof_kw: vec![0.0; most],
    };
    street(&st, inputs, share, 1, &UnitW::Same(inputs.get("kit_800") * 0.95), false, false, true).v_far[0]
}

fn mean_over(x: &[f64], limit: f64) -> f64 {
    let mut flags = Vec::with_capacity(x.len());
    for v in x {
        flags.push(*v > limit);
    }
    place::share(&flags)
}

fn scaled(x: &[f64], k: f64) -> Vec<f64> {
    let mut out = Vec::with_capacity(x.len());
    for v in x {
        out.push(*v * k);
    }
    out
}

pub fn run(ctx: &Context) -> Value {
    let file = place::place_file(ctx, "neighbourhood");
    let stage = Stage::from(file.at("stage"));
    let st = &stage;
    let most = file.at("homes").int() as usize;
    let limit_share = file.at("share").at("value").num();
    let inputs = Inputs::load(ctx, &file, &[]);
    let n = place::draws(ctx, 4000, 600);
    inputs.log(&mut ctx.log(st, "inputs"));
    let mut preds = Vec::new();
    let mut nb = ctx.log(st, "street");
    let src = "the twin: the feeder model's linear method, with 250 W units and rooftop systems";
    let nothing = obj(vec![]);

    let street_drawn = draw_street(&inputs, &mut ctx.rng("street"), n, &nothing, most);
    let sd = &street_drawn;
    let none = street(sd, &inputs, 0.0, 1, &UnitW::Each, true, false, false);
    let evening = street(sd, &inputs, 0.0, 1, &UnitW::Each, true, true, false);
    let (top, normal_top, bottom) = (inputs.get("range_a_top"), inputs.get("normal_top"), inputs.get("range_a_bottom"));
    let mut every: Option<Solved> = None;
    for share_v in file.at("adoption").list() {
        let share = share_v.num();
        let r = street(sd, &inputs, share, 1, &UnitW::Each, true, false, false);
        let pct = (share * 100.0) as i64;
        let case = format!("{} %", pct);
        place::predict(&mut nb, &mut preds, &format!("midday: the far customer, {} % of homes with a unit", pct), &r.v_far, "V", "E", src, s(&case));
        let over = mean_over(&r.v_far, top);
        let what = format!("midday: the far customer over 126 V, {} % of homes with a unit", pct);
        nb.write("predict", &what, vec![
            ("case", s(&case)), ("unit", s("chance")), ("mark", s("E")), ("source", s(src)), ("probability", f(over)),
            ("over_125", f(mean_over(&r.v_far, normal_top))),
        ]);
        preds.push(obj(vec![("what", s(&what)), ("probability", f(over))]));
        place::predict(&mut nb, &mut preds, &format!("midday: power back through the transformer, {} % of homes with a unit", pct),
                       &scaled(&r.reverse, 100.0), "% of kVA", "E", src, s(&case));
        if share == 1.0 {
            every = Some(r);
        }
    }
    let one_each = match every {
        Some(r) => r,
        None => panic!("no run with a unit in every home"),
    };
    let two = street(sd, &inputs, 1.0, 2, &UnitW::Each, true, false, false);
    place::predict(&mut nb, &mut preds, "midday: the far customer, two units in every home", &two.v_far, "V", "E", src, s("two a home"));
    place::predict(&mut nb, &mut preds, "midday: the units' own rise at the far customer, one in every home", &one_each.units_rise, "V", "E", src, Value::Null);
    place::predict(&mut nb, &mut preds, "midday: the units' own rise at the far customer, two in every home", &two.units_rise, "V", "E", src, Value::Null);
    place::predict(&mut nb, &mut preds, "midday: rooftop systems on the street", &none.roof_kw, "kW", "?", "the twin, from the rooftop guesses", Value::Null);
    let bare = street(sd, &inputs, 0.0, 1, &UnitW::Each, false, false, false);
    let mut roof_rise = Vec::with_capacity(n);
    for k in 0..n {
        roof_rise.push(none.v_far[k] - bare.v_far[k]);
    }
    place::predict(&mut nb, &mut preds, "midday: the rooftop systems' own rise at the far customer", &roof_rise, "V", "E", src, Value::Null);
    place::predict(&mut nb, &mut preds, "winter evening: the far customer", &evening.v_far, "V", "E", src, Value::Null);
    place::predict(&mut nb, &mut preds, "winter evening: the transformer, the more loaded leg", &scaled(&evening.loading, 100.0), "% of nameplate", "E", src, Value::Null);
    let mut low_flags = Vec::with_capacity(n);
    for v in &evening.v_far {
        low_flags.push(*v < bottom);
    }
    let low = place::share(&low_flags);
    nb.write("predict", "winter evening: the far customer under 114 V", vec![
        ("unit", s("chance")), ("mark", s("E")), ("source", s(src)), ("probability", f(low)),
    ]);
    preds.push(obj(vec![("what", s("winter evening: the far customer under 114 V")), ("probability", f(low))]));

    // Hosting capacity: units in every home before the far customer passes 126 V, or the transformer its nameplate.
    let (dp, pdc, ds, plate) = (inputs.get("device_power"), inputs.get("panel_dc"), inputs.get("device_share"), inputs.get("nameplate"));
    let mut hosting = Vec::with_capacity(n);
    let mut hosted_kw = Vec::with_capacity(n);
    let mut by_volts_first = Vec::with_capacity(n);
    for k in 0..n {
        let headroom = top - none.v_far[k];
        let per = one_each.units_rise[k];
        let by_volts = if per > 0.0 { place::maximum(headroom, 0.0) / per } else { f64::INFINITY };
        let unit = place::minimum(dp, pdc * ds * sd.sun[k]);
        let kva = sd.xfmr_kva[k] * 1000.0;
        let mut terms = vec![0.0; most];
        for h in 0..most {
            let mask = if ((h + 1) as i64) <= sd.homes[k] { 1.0 } else { 0.0 };
            terms[h] = sd.midday_load[k] * sd.spread[k * most + h] * mask;
        }
        let load = arr::pairwise(&terms);
        let homes = sd.homes[k] as f64;
        let by_heat = place::maximum(kva * plate + load - none.roof_kw[k] * 1000.0, 0.0) / (unit * homes);
        let h = place::minimum(by_volts, by_heat);
        hosting.push(h);
        hosted_kw.push(h * unit * homes / 1000.0);
        by_volts_first.push(by_volts <= by_heat);
    }
    place::predict(&mut nb, &mut preds, "hosting capacity: units in every home", &hosting, "units a home", "E", src_with(src).as_str(), Value::Null);
    place::predict(&mut nb, &mut preds, "hosting capacity: unit power on the transformer", &hosted_kw, "kW", "E", src, Value::Null);
    nb.note("what limits the hosting capacity", &format!(
        "the voltage in {} % of draws, the transformer in the rest. The rise is taken as linear in the units, with each home's units on legs drawn at even odds.",
        fixed(place::share(&by_volts_first) * 100.0, 0)));
    let digest = common::register(ctx, st, preds);

    // The device: one unit, then two, in every home of the default street. Paired: count only what the units change.
    let mut judged = ctx.log(st, "gates");
    let gate_words = file.at("gates");
    let paired = file.at("paired");
    let mut verdicts: Vec<(usize, String, bool)> = Vec::new();
    for (units, r) in [(1usize, &one_each), (2usize, &two)] {
        let mut high = Vec::with_capacity(n);
        let mut loading = Vec::with_capacity(n);
        for k in 0..n {
            high.push(r.v_far[k] > top && none.v_far[k] <= top);
            loading.push(r.loading[k] > plate && none.loading[k] <= plate);
        }
        for (name, broken) in [("high", &high), ("loading", &loading)] {
            let g = gate_words.at(name);
            let share = place::share(broken);
            verdicts.push((units, String::from(name), share <= limit_share));
            place::judge(&mut judged, &format!("{} in every home: {}", if units == 1 { "one unit" } else { "two units" }, paired.at(name).text()),
                         f(share), f(limit_share), "share of days", "lower", g.at("source").text(), g.at("mark").text(), "the check",
                         s(&format!("{} a home", units)), Value::Null);
        }
    }
    let mut failed = Vec::new();
    let mut two_failed = Vec::new();
    for (units, name, ok) in &verdicts {
        if !*ok {
            if *units == 1 {
                failed.push(name.clone());
            } else {
                two_failed.push(name.clone());
            }
        }
    }

    // The comparison with PLUGS's feeder model.
    let mut models = ctx.log(st, "models");
    let mut agree = Vec::new();
    let case = file.at("feeder_point_case");
    for pt in file.at("feeder_point").list() {
        let share = pt.at("share").num();
        let theirs = pt.at("theirs").num();
        let ours = feeder_point(&inputs, case, share, most);
        let ok = (ours - theirs).abs() <= 0.01;
        agree.push(ok);
        models.write("compare", &format!("the far customer at the P50s, {} % of 8 homes with an 800 W kit", (share * 100.0) as i64), vec![
            ("ours", f(round_to(ours, 3))), ("theirs", pt.at("theirs").clone()), ("unit", s("V")), ("tolerance", f(0.01)), ("agree", b(ok)),
            ("other", file.at("feeder_point_source").clone()),
        ]);
    }
    let runs_n = place::draws(ctx, 4000, 600);
    let mut feeder_rng = ctx.rng("feeder");
    let over_runs = obj(vec![("customers", Value::List(vec![f(6.0), f(8.0), f(12.0)])), ("roof_share", f(0.0))]);
    let mut fs = draw_street(&inputs, &mut feeder_rng, runs_n, &over_runs, most);
    fs.homes = homes_of(&fs.customers, most);
    let kit_800 = inputs.get("kit_800");
    let mut runs_every: Option<Solved> = None;
    for theirs in file.at("feeder_runs").list() {
        let share = theirs.at("share").num();
        let r = street(&fs, &inputs, share, 1, &UnitW::Drawn(scaled(&fs.sun, kit_800)), false, false, false);
        let pct = (share * 100.0) as i64;
        let mut ours = Vec::new();
        for q in [10, 50, 90] {
            ours.push(round_to(place::p(&r.v_far, q), 2));
        }
        let v_far = theirs.at("v_far").nums();
        let ok = (ours[1] - v_far[1]).abs() <= 0.15;
        agree.push(ok);
        let mut ours_v = Vec::new();
        for x in &ours {
            ours_v.push(f(*x));
        }
        models.write("compare", &format!("the far customer, P10 / P50 / P90, {} % of homes with an 800 W kit", pct), vec![
            ("ours", Value::List(ours_v)), ("theirs", theirs.at("v_far").clone()), ("unit", s("V")), ("tolerance", s("0.15 V at P50")),
            ("agree", b(ok)), ("other", file.at("feeder_runs_source").clone()),
        ]);
        let over = mean_over(&r.v_far, normal_top);
        let ok = (over - theirs.at("over_125").num()).abs() <= 0.015;
        agree.push(ok);
        models.write("compare", &format!("the share of runs over 125 V, {} % of homes with an 800 W kit", pct), vec![
            ("ours", f(round_to(over, 4))), ("theirs", theirs.at("over_125").clone()), ("unit", s("share")), ("tolerance", f(0.015)),
            ("agree", b(ok)), ("other", file.at("feeder_runs_source").clone()),
        ]);
        if theirs.at("rise").truth() {
            let mut ours = Vec::new();
            for q in [10, 50, 90] {
                ours.push(f(round_to(place::p(&r.units_rise, q), 2)));
            }
            let rise = theirs.at("rise").nums();
            let ok = (ours[1].num() - rise[1]).abs() <= 0.10;
            agree.push(ok);
            models.write("compare", "the kits' own rise, P10 / P50 / P90, every home with an 800 W kit", vec![
                ("ours", Value::List(ours)), ("theirs", theirs.at("rise").clone()), ("unit", s("V")), ("tolerance", s("0.10 V at P50")),
                ("agree", b(ok)), ("other", file.at("feeder_runs_source").clone()),
            ]);
        }
        if share == 1.0 {
            runs_every = Some(r);
        }
    }
    let runs_every = match runs_every {
        Some(r) => r,
        None => panic!("no feeder run with a kit in every home"),
    };
    let ratio = place::p(&one_each.units_rise, 50) / place::maximum(place::p(&runs_every.units_rise, 50), 1e-9);
    models.note("this device against the feeder model's 800 W kit", &format!(
        "a 250 W unit in every home adds {} times the rise of an 800 W kit in every home, at the median; the rise is linear in the watts, and 250 / (800 x 0.95) is {}.",
        fixed(ratio, 2), fixed(250.0 / 760.0, 2)));
    models.note("the island: the next step", "Many units islanded on one transformer, when its primary opens, needs the twin's Rust rig with several inverters on one bus and the transformer as a source that can open (GAPS 12). That rig is being changed by another piece of work. The next step: run 4, 8 and 16 units with a matched load, and read how long the island lasts against the 2 s of IEEE 1547 and the 160 ms of BC Hydro DGTIR.");

    // The pool.
    let (pool, path) = place::load_pool(ctx, st);
    let mut sorting = Vec::new();
    let pool_n = place::draws(ctx, 2000, 400);
    for (index, case) in pool.at("cases").list().iter().enumerate() {
        let set = case.at("set");
        let units = match set.get("units") {
            Some(v) => v.num() as usize,
            None => 1,
        };
        let adoption = match set.get("adoption") {
            Some(v) => v.num(),
            None => 1.0,
        };
        let cs = draw_street(&inputs, &mut ctx.rng(&format!("pool-{}", index)), pool_n, set, most);
        let mid = street(&cs, &inputs, adoption, units, &UnitW::Each, true, false, false);
        let eve = street(&cs, &inputs, 0.0, 1, &UnitW::Each, true, true, false);
        let mut high = Vec::with_capacity(pool_n);
        let mut low = Vec::with_capacity(pool_n);
        let mut loading = Vec::with_capacity(pool_n);
        for k in 0..pool_n {
            high.push(mid.v_far[k] > top);
            low.push(eve.v_far[k] < bottom);
            loading.push(mid.loading[k] > plate || eve.loading[k] > plate);
        }
        let mut broken = Vec::new();
        let mut shares = Vec::new();
        for (name, flags) in [("high", &high), ("low", &low), ("loading", &loading)] {
            let share = place::share(flags);
            if share > limit_share {
                broken.push(String::from(gate_words.at(name).at("words").text()));
            }
            shares.push((name, f(round_to(share, 4))));
        }
        sorting.push(Sorted {
            case: String::from(case.at("case").text()), faulty: case.at("faulty").truth(), refused: broken.len() > 0,
            why: if broken.len() > 0 { format!("breaks the gate: {}", broken.join("; ")) } else { String::from("every gate holds") },
            check: String::from("the check"), shares: Some(obj(shares)), detail: None,
        });
    }
    let sorted = place::sort_pool(&mut ctx.log(st, "pool"), &sorting,
                                  &format!("{}: streets, each refused when its far customer or its transformer breaks a limit", path));
    let mut agreed = 0;
    for a in &agree {
        if *a {
            agreed += 1;
        }
    }
    let summary = vec![
        ("device", obj(vec![
            ("street", s("the default suburb: 50 kVA, 6 to 12 homes, rooftop systems on 0 to 30 % of homes")),
            ("gates_failed", texts(&failed)), ("two_a_home_failed", texts(&two_failed)),
        ])),
        ("pool", sorted.clone()), ("inputs", inputs.marks_value()), ("inputs_line", s(&inputs.line())),
        ("models_agree", s(&format!("{} of {} comparisons with plugs-models feeder", agreed, agree.len()))),
        ("predictions_sha256", s(&digest)), ("why_not_yet", file.at("why_not_yet").clone()),
        ("check", s("the check: predict now, measure at Rev 2")), ("counterpart", s("a street on one transformer with a wire owner (Rev 2)")),
        ("next_step", s("the island of many units on one transformer, in the twin's Rust rig (GAPS 12)")),
        ("place_file", s(&place::file_line(ctx, "neighbourhood"))),
    ];
    common::summary(ctx, st, if failed.len() == 0 { "pass" } else { "fail" }, sorted.at("score").clone(),
                    &["inputs", "street", "gates", "models", "pool"], summary)
}

fn src_with(src: &str) -> String {
    format!("{}; linear in the units", src)
}
