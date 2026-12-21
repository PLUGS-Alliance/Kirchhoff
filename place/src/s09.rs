//! Stage 9, the province: a fleet's trip settings against a province's events and its rules. The port of
//! `stages/s09_province.py`; its facts are in `places/province.json`.
//!
//! Each unit trips when the frequency or the voltage stays beyond one of its profile's thresholds for longer than that
//! threshold's time. A fleet's units share a profile, each with its own small error in the threshold. An event is drawn
//! as a shape: a fall to a nadir, a hold and a recovery, or a sag that clears and recovers.

use crate::common::{self, Context, Stage};
use crate::place::{self, Inputs, Sorted};
use crate::value::{b, f, fixed, general, i, obj, repr, round_to, s, texts, Value};
use draw::{Draw, Xoshiro};

struct Province {
    file: Value,
    share: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    FLow,
    FHigh,
    VLow,
    VHigh,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::FLow => "f_low",
            Kind::FHigh => "f_high",
            Kind::VLow => "v_low",
            Kind::VHigh => "v_high",
        }
    }

    fn is_low(self) -> bool {
        self == Kind::FLow || self == Kind::VLow
    }
}

/// One draw of an event's shape: for a fall (f_low) the nadir, the fall, the hold and the recovery; for a rise (f_high)
/// the peak, the rise, the hold and the way back; for a sag (v_low) the depth, the time to clear and the recovery.
#[derive(Clone, Copy)]
struct Event {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

const INF: f64 = f64::INFINITY;

/// Seconds the event stays continuously beyond theta: under it for a low, over it for a high.
fn time_beyond(kind: Kind, theta: f64, ev: &Event) -> f64 {
    match kind {
        Kind::FLow => {
            let (nadir, fall, hold, rec) = (ev.a, ev.b, ev.c, ev.d);
            if theta > nadir {
                let t_in = fall * (60.0 - theta) / (60.0 - nadir);
                let t_out = if theta < 59.8 { fall + hold + rec * (theta - nadir) / (59.8 - nadir) } else { INF };
                t_out - t_in
            } else {
                0.0
            }
        }
        Kind::FHigh => {
            let (peak, rise, hold, back) = (ev.a, ev.b, ev.c, ev.d);
            if theta < peak {
                let t_in = rise * (theta - 60.0) / (peak - 60.0);
                let t_out = if theta > 60.2 { rise + hold + back * (peak - theta) / (peak - 60.2) } else { INF };
                t_out - t_in
            } else {
                0.0
            }
        }
        Kind::VLow => {
            let (depth, clear, rec) = (ev.a, ev.b, ev.d);
            if theta > depth {
                if theta < 92.0 { clear + rec * (theta - depth) / (92.0 - depth) } else { INF }
            } else {
                0.0
            }
        }
        Kind::VHigh => panic!("no shape for a voltage rise"),
    }
}

/// A profile's stages for one kind of event: (threshold, seconds), a null time read as never.
fn stages_of(file: &Value, profile: &str, kind: Kind) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for pair in file.at("profiles").at(profile).at(kind.word()).list() {
        let p = pair.list();
        let seconds = if p[1].is_null() { INF } else { p[1].num() };
        out.push((p[0].num(), seconds));
    }
    out
}

/// For each draw of the event, the share of `units` units that trip: any stage held beyond its time.
fn share_tripped(file: &Value, rng: &mut Xoshiro, profile: &str, kind: Kind, ev: &[Event], sigma: &[f64], units: usize) -> Vec<f64> {
    let n = ev.len();
    let mut tripped = vec![false; n * units];
    for (theta, seconds) in stages_of(file, profile, kind) {
        for k in 0..n {
            for j in 0..units {
                let own = theta + rng.standard_normal() * sigma[k];
                if time_beyond(kind, own, &ev[k]) >= seconds {
                    tripped[k * units + j] = true;
                }
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        out.push(place::share(&tripped[k * units..(k + 1) * units]));
    }
    out
}

fn kind_of(event: &Value) -> Kind {
    let level = event.at("level").num();
    if event.at("kind").text() == "frequency" {
        if level < 60.0 { Kind::FLow } else { Kind::FHigh }
    } else if level < 100.0 {
        Kind::VLow
    } else {
        Kind::VHigh
    }
}

/// The share of units that trip in a level held for a time.
fn rect_trips(file: &Value, rng: &mut Xoshiro, profile: &str, event: &Value, sigma_f: f64, sigma_v: f64, units: usize) -> f64 {
    let kind = kind_of(event);
    let sigma = if event.at("kind").text() == "frequency" { sigma_f } else { sigma_v };
    let level = event.at("level").num();
    let held = event.at("for").num();
    let mut tripped = vec![false; units];
    for (theta, seconds) in stages_of(file, profile, kind) {
        for j in 0..units {
            let own = theta + rng.standard_normal() * sigma;
            let beyond = if kind.is_low() { own > level } else { own < level };
            if beyond && held >= seconds {
                tripped[j] = true;
            }
        }
    }
    place::share(&tripped)
}

fn must_ride(file: &Value, province: &str, event: &Value) -> bool {
    let level = event.at("level").num();
    let held = event.at("for").num();
    for band in file.at("ride").at(province).at(event.at("kind").text()).list() {
        let x = band.list();
        let seconds = if x[2].is_null() { INF } else { x[2].num() };
        if x[0].num() <= level && level <= x[1].num() && held <= seconds {
            return true;
        }
    }
    false
}

fn must_trip(file: &Value, province: &str, event: &Value) -> bool {
    let kind = kind_of(event);
    let level = event.at("level").num();
    let held = event.at("for").num();
    let utility = file.at("utility").at(province).text();
    for (theta, seconds) in stages_of(file, utility, kind) {
        let beyond = if kind.is_low() { level < theta } else { level > theta };
        if beyond && held > seconds {
            return true;
        }
    }
    false
}

fn judge_case(pr: &Province, rng: &mut Xoshiro, profile: &str, province: &str, event: &Value, sigma_f: f64, sigma_v: f64) -> (Vec<String>, f64) {
    let file = &pr.file;
    let share = rect_trips(file, rng, profile, event, sigma_f, sigma_v, 2000);
    let mut broken = Vec::new();
    if must_ride(file, province, event) && share > pr.share {
        broken.push(format!("{} % of the fleet trips where {} asks it to stay on (H7)", fixed(share * 100.0, 0), province));
    }
    if must_trip(file, province, event) && 1.0 - share > pr.share {
        broken.push(format!("{} % of the fleet stays on past {}'s longest time (H5, H6)", fixed((1.0 - share) * 100.0, 0),
                            file.at("utility").at(province).text()));
    }
    (broken, share)
}

/// An event in plain words, as a salt and in a verdict: 'frequency at 59.3 for 30 s'.
fn event_words(event: &Value) -> String {
    format!("{} at {} for {} s", event.at("kind").text(), general(event.at("level").num()), general(event.at("for").num()))
}

fn shapes(a: &[f64], b: &[f64], c: &[f64], d: &[f64]) -> Vec<Event> {
    let mut out = Vec::with_capacity(a.len());
    for k in 0..a.len() {
        out.push(Event { a: a[k], b: b[k], c: c[k], d: d[k] });
    }
    out
}

fn find(shares: &[(String, String, Vec<f64>)], name: &str, profile: &str) -> Vec<f64> {
    for (a, p, v) in shares {
        if a.as_str() == name && p.as_str() == profile {
            return v.clone();
        }
    }
    panic!("no share for {} and {}", name, profile)
}

pub fn run(ctx: &Context) -> Value {
    let file = place::place_file(ctx, "province");
    let stage = Stage::from(file.at("stage"));
    let st = &stage;
    let pr = Province { share: file.at("share").at("value").num(), file: file.clone() };
    let inputs = Inputs::load(ctx, &file, &[]);
    let n = place::draws(ctx, 1000, 200);
    let units = if ctx.quick { 200 } else { 400 };
    inputs.log(&mut ctx.log(st, "inputs"));
    let mut preds = Vec::new();
    let mut log = ctx.log(st, "fleet");
    let mut rng = ctx.rng("province");
    let sigma_f = inputs.draw("sigma_f", &mut rng, n);
    let sigma_v = inputs.draw("sigma_v", &mut rng, n);
    // The draws in the order the Python's dict of events makes them.
    let mut events: Vec<(&str, Kind, Vec<Event>)> = Vec::new();
    let a = inputs.draw("dip_nadir", &mut rng, n);
    let bb = inputs.draw("fall", &mut rng, n);
    let c = inputs.draw("hold", &mut rng, n);
    let d = inputs.draw("recover", &mut rng, n);
    events.push(("a dip to 59.3 Hz", Kind::FLow, shapes(&a, &bb, &c, &d)));
    let a = inputs.draw("deep_nadir", &mut rng, n);
    let bb = inputs.draw("fall", &mut rng, n);
    let c = inputs.draw("hold", &mut rng, n);
    let d = inputs.draw("recover", &mut rng, n);
    events.push(("a dip to 58.9 Hz", Kind::FLow, shapes(&a, &bb, &c, &d)));
    let a = inputs.draw("rise_peak", &mut rng, n);
    let fall = inputs.draw("fall", &mut rng, n);
    let mut bb = Vec::with_capacity(n);
    for x in &fall {
        bb.push(*x / 3.0);
    }
    let c = inputs.draw("rise_hold", &mut rng, n);
    let d = inputs.draw("rise_back", &mut rng, n);
    events.push(("a fast rise to 61.3 Hz", Kind::FHigh, shapes(&a, &bb, &c, &d)));
    let a = inputs.draw("sag_depth", &mut rng, n);
    let bb = inputs.draw("sag_clear", &mut rng, n);
    let d = inputs.draw("sag_recover", &mut rng, n);
    events.push(("a voltage sag with a slow recovery", Kind::VLow, shapes(&a, &bb, &vec![0.0; n], &d)));

    let src = "the twin: each unit's threshold is the profile's, plus its own error; the events are synthetic (?)";
    let profiles = ["BC Hydro, fixed", "BC Hydro, adjustable", "Hydro-Québec", "FortisAlberta", "Hydro One", "IEEE Cat II", "IEEE Cat III"];
    let mut shares: Vec<(String, String, Vec<f64>)> = Vec::new();
    for (name, kind, ev) in &events {
        let sigma = if *kind == Kind::FLow || *kind == Kind::FHigh { &sigma_f } else { &sigma_v };
        for profile in profiles {
            let got = share_tripped(&file, &mut ctx.rng(&format!("{}-{}", name, profile)), profile, *kind, ev, sigma, units);
            let mut pct = Vec::with_capacity(n);
            for x in &got {
                pct.push(*x * 100.0);
            }
            place::predict(&mut log, &mut preds, &format!("{}: the share of a fleet on {} settings that trips at once", name, profile), &pct,
                           "% of the fleet", "?", src, s(profile));
            shares.push((String::from(*name), String::from(profile), got));
        }
    }

    // The device's fleet beside Alberta's peak, if it kept BC Hydro's fixed profile there.
    let fleet_units = inputs.draw("fleet_units", &mut rng, n);
    let dp = inputs.get("device_power");
    let sun = inputs.draw("sun", &mut rng, n);
    let fixed_share = find(&shares, "a dip to 58.9 Hz", "BC Hydro, fixed");
    let fortis = find(&shares, "a dip to 58.9 Hz", "FortisAlberta");
    let peak = inputs.get("alberta_peak");
    let mut lost = Vec::with_capacity(n);
    let mut of_peak = Vec::with_capacity(n);
    let mut fortis_lost = Vec::with_capacity(n);
    for k in 0..n {
        let mw = fleet_units[k] * dp * sun[k] / 1e6;
        lost.push(fixed_share[k] * mw);
        of_peak.push(100.0 * lost[k] / peak);
        fortis_lost.push(fortis[k] * mw);
    }
    place::predict(&mut log, &mut preds, "a dip to 58.9 Hz in Alberta: this device's fleet, on BC Hydro's fixed profile, tripping at once", &lost, "MW", "?",
                   &format!("{}; the fleet size is a guess", src), s("Alberta"));
    place::predict(&mut log, &mut preds, "a dip to 58.9 Hz in Alberta: that loss against Alberta's peak of about 12 GW", &of_peak, "% of the peak", "?", src, s("Alberta"));
    place::predict(&mut log, &mut preds, "a dip to 58.9 Hz in Alberta: the same fleet on FortisAlberta's profile, tripping at once", &fortis_lost, "MW", "?", src, s("Alberta"));
    let digest = common::register(ctx, st, preds);

    // Essay 4 in numbers: identical thresholds trip all or none; spread thresholds cap the share.
    let mut essay = ctx.log(st, "models");
    let mut r = ctx.rng("essay");
    let count = 13000usize;
    let mut under = 0usize;
    for k in 0..count {
        let threshold = 50.2 + (k as f64 + 0.5) * 1.3 / count as f64;
        if threshold <= 50.3 {
            under += 1;
        }
    }
    let capped = under as f64 / count as f64;
    let mut hits = 0usize;
    for _ in 0..200000 {
        if r.uniform(50.2, 51.5) <= 50.3 {
            hits += 1;
        }
    }
    essay.write("compare", "thresholds spread evenly over 50.2 to 51.5 Hz: the share tripped at 50.3 Hz", vec![
        ("ours", f(round_to(capped, 6))), ("theirs", f(round_to(1.0 / 13.0, 6))), ("unit", s("share")), ("tolerance", s("at most 1/13")),
        ("agree", b(capped <= 1.0 / 13.0 + 1e-12)), ("random_draws", f(round_to(hits as f64 / 200000.0, 4))),
        ("other", s("essay 4, spread_share_le, proved in Lean 4 (plugs-models branch proofs-tail-dependence)")),
    ]);
    for theta in [50.2, 50.4] {
        let mut below = 0usize;
        for _ in 0..200000 {
            let z = r.standard_normal();
            if theta + z * 0.0 < 50.3 {
                below += 1;
            }
        }
        let share = below as f64 / 200000.0;
        let theirs = if theta < 50.3 { 1.0 } else { 0.0 };
        essay.write("compare", &format!("identical thresholds at {} Hz: the share tripped at 50.3 Hz", repr(theta)), vec![
            ("ours", f(share)), ("theirs", f(theirs)), ("unit", s("share")), ("tolerance", i(0)), ("agree", b(share == theirs)),
            ("other", s("essay 4, identical_all_or_none, proved in Lean 4")),
        ]);
    }
    let mut sweep = Vec::new();
    let sigma_mid = inputs.get("sigma_f");
    for k in 0..21 {
        let nadir = (5890 + k) as f64 / 100.0;
        let ev = [Event { a: nadir, b: 5.0, c: 5.0, d: 60.0 }];
        let one = share_tripped(&file, &mut r, "BC Hydro, fixed", Kind::FLow, &ev, &[sigma_mid], 20000)[0];
        let mut band = (59.0 - nadir) / 0.5;
        band = if band < 0.0 { 0.0 } else if band > 1.0 { 1.0 } else { band };
        sweep.push(obj(vec![("nadir_hz", f(nadir)), ("one_profile", f(round_to(one, 3))), ("spread_58_5_to_59", f(round_to(band, 3)))]));
    }
    essay.write("note", "this device's fleet against a fleet spread over 58.5 to 59.0 Hz, by the dip's lowest frequency", vec![
        ("rows", Value::List(sweep)),
        ("text", s("One profile and a small error: the share goes from none to all within about 0.02 Hz of 59 Hz. Spread over 58.5 to 59.0 Hz, the share is the part of the band the dip has crossed, 20 % at 58.9 Hz.")),
    ]);

    // The device's verdict: its own profile in its own province, then the same profile elsewhere (H7, H8).
    let mut gates = ctx.log(st, "gates");
    let (sf, sv) = (inputs.get("sigma_f"), inputs.get("sigma_v"));
    let mut own_ok = true;
    for check in file.at("device_checks").list() {
        let province = check.at("province").text();
        let event = check.at("event");
        let (broken, share) = judge_case(&pr, &mut ctx.rng(&format!("own-{}", event_words(event))), "BC Hydro, fixed", province, event, sf, sv);
        own_ok = own_ok && broken.len() == 0;
        let source = file.at("ride_source").at(province).list();
        let why = if broken.len() > 0 { broken.join("; ") } else { String::from("rides through what it must, trips where it must") };
        gates.write("verdict", &format!("BC Hydro's fixed profile in British Columbia, {}", event_words(event)), vec![
            ("case", s(province)), ("passed", b(broken.len() == 0)), ("why", s(&why)), ("share_tripped", f(share)),
            ("check", s("design check")), ("limit_source", source[0].clone()), ("limit_mark", source[1].clone()),
        ]);
    }
    let mut elsewhere = Vec::new();
    for province in file.at("elsewhere").at("provinces").list() {
        let province = province.text();
        let mut bad = Vec::new();
        for event in file.at("elsewhere").at("events").list() {
            let (broken, _) = judge_case(&pr, &mut ctx.rng(&format!("else-{}-{}", province, event_words(event))), "BC Hydro, fixed", province, event, sf, sv);
            if broken.len() > 0 {
                bad.push(format!("{}: {}", event_words(event), broken[0]));
            }
        }
        let source = file.at("ride_source").at(province).list();
        let why = if bad.len() > 0 { bad.join("; ") } else { String::from("rides through") };
        gates.write("verdict", &format!("BC Hydro's fixed profile, if it were sold in {}", province), vec![
            ("case", s(province)), ("passed", b(bad.len() == 0)), ("why", s(&why)), ("check", s("design check")),
            ("limit_source", source[0].clone()), ("limit_mark", source[1].clone()),
            ("note", s("H8 asks a model to carry a profile for each province it is sold in")),
        ]);
        if bad.len() > 0 {
            elsewhere.push(obj(vec![("province", s(province)), ("breaks", texts(&bad))]));
        }
    }

    // The pool.
    let (pool, path) = place::load_pool(ctx, st);
    let mut sorting = Vec::new();
    for (index, case) in pool.at("cases").list().iter().enumerate() {
        let (broken, share) = judge_case(&pr, &mut ctx.rng(&format!("pool-{}", index)), case.at("profile").text(), case.at("province").text(),
                                         case.at("event"), sf, sv);
        sorting.push(Sorted {
            case: String::from(case.at("case").text()), faulty: case.at("faulty").truth(), refused: broken.len() > 0,
            why: if broken.len() > 0 { broken.join("; ") } else { String::from("rides through what it must, trips where it must") },
            check: String::from("design check"), shares: None, detail: Some(obj(vec![("share_tripped", f(share))])),
        });
    }
    let sorted = place::sort_pool(&mut ctx.log(st, "pool"), &sorting,
                                  &format!("{}: fleets in provinces, each refused when it trips where it must stay on or stays on where it must trip", path));
    let summary = vec![
        ("device", obj(vec![("profile", s("BC Hydro, fixed")), ("own_province_passed", b(own_ok)), ("needs_a_profile_in", Value::List(elsewhere))])),
        ("pool", sorted.clone()), ("inputs", inputs.marks_value()), ("inputs_line", s(&inputs.line())), ("predictions_sha256", s(&digest)),
        ("why_not_yet", file.at("why_not_yet").clone()), ("check", s("design check of each profile; the check for the crowd")),
        ("counterpart", s("a system operator's records of real events (Rev 3)")), ("place_file", s(&place::file_line(ctx, "province"))),
        ("finding", s("This device's BC Hydro fixed profile trips the whole fleet at once in a dip under 59.0 Hz. Alberta and Québec ask units to stay on there. It needs a profile for each province it is sold in (H8).")),
    ];
    common::summary(ctx, st, if own_ok { "pass" } else { "fail" }, sorted.at("score").clone(), &["inputs", "fleet", "gates", "models", "pool"], summary)
}
