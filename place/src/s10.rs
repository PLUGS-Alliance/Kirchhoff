//! Stage 10, the country: what the fleet is made of when it is thrown away, and what it makes while it runs. The port of
//! `stages/s10_country.py`; its facts are in `places/country.json`.

use crate::common::{self, Context, Stage};
use crate::csv;
use crate::place::{self, Inputs, Sorted};
use crate::value::{b, f, fixed, general, obj, py_str, round_to, s, texts, Value};
use draw::Draw;

struct Country {
    file: Value,
    stage: Stage,
    tol: f64,
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    let size = if b.abs() > 1e-9 { b.abs() } else { 1e-9 };
    (a - b).abs() <= tol * size
}

fn grams(v: &Value) -> f64 {
    v.at("grams").num()
}

/// Every break in a materials file: (gate, words). An empty list is a file the country can multiply.
fn check_file(m: &Value, tol: f64) -> Vec<(String, String)> {
    let mut broken = Vec::new();
    let mass = m.at("mass").num();
    let mut rows = 0.0;
    for r in m.at("rows").list() {
        rows += grams(r);
    }
    let mut places = 0.0;
    for (_, v) in m.at("places").fields() {
        places += grams(v);
    }
    let mut stuffs = 0.0;
    for (_, v) in m.at("stuffs").fields() {
        stuffs += grams(v);
    }
    for (name, total) in [("rows", rows), ("places", places), ("substances", stuffs)] {
        if !near(total, mass, tol) {
            broken.push((String::from("mass"), format!("the {} add up to {} g, not the mass of {} g", name, fixed(total, 1), general(mass))));
        }
    }
    for group in ["metals", "places", "stuffs"] {
        for (name, v) in m.at(group).fields() {
            if v.has("least") {
                let (least, g, most) = (v.at("least").num(), grams(v), v.at("most").num());
                if !(least <= g && g <= most) {
                    broken.push((String::from("range"), format!("{}: least {}, grams {}, most {} are out of order", name, general(least), general(g), general(most))));
                }
            }
        }
    }
    let stream = m.at("stream");
    let mut with_stream = 0.0;
    for (_, v) in m.at("places").fields() {
        let has = match v.get("stream") {
            Some(x) => x.truth(),
            None => false,
        };
        if has {
            with_stream += grams(v);
        }
    }
    let streamed = with_stream / mass;
    let share = stream.at("share").num();
    let opens = stream.at("if_it_opens").num();
    if !(0.0 <= share && share <= opens && opens <= 1.0) || !near(opens, streamed, tol) {
        broken.push((String::from("stream"), format!("the share with a stream, {}, is not a share of the {} whose places have a stream", general(share), fixed(streamed, 4))));
    }
    let metals = m.at("metals");
    for (name, lst) in m.at("critical").fields() {
        let mut missing = Vec::new();
        let mut total = 0.0;
        for x in lst.at("metals").list() {
            match metals.get(x.text()) {
                Some(v) => total += grams(v),
                None => missing.push(String::from(x.text())),
            }
        }
        if missing.len() > 0 {
            broken.push((String::from("list"), format!("{} names {}, which the file does not hold", name, missing.join(", "))));
        }
        if !near(total, grams(lst), tol) {
            broken.push((String::from("list"), format!("{} says {} g; its metals add up to {} g", name, general(grams(lst)), fixed(total, 2))));
        }
    }
    let per = m.at("per");
    let watts = per.at("watts").num();
    for (name, g) in per.at("grams_per_watt").fields() {
        if let Some(v) = metals.get(name) {
            let had = grams(v);
            if (g.num() * watts - had).abs() > tol * had + 0.5e-6 * watts {
                broken.push((String::from("per watt"), format!("{}: {} g a watt times {} W is not its {} g", name, general(g.num()), general(watts), general(had))));
            }
        }
    }
    broken
}

fn times(v: &mut Value, key: &str, k: f64) {
    let old = v.at(key).num();
    v.set(key, f(old * k));
}

/// A materials file with one change planted in it, as `planted` in the Python.
fn planted(ctx: &Context, base: &Value, change: &Value) -> Value {
    let mut m = base.clone();
    if let Some(file) = change.get("file") {
        return common::load(&ctx.root, file.text());
    }
    if let Some(rt) = change.get("row_times") {
        let i = rt.list()[0].int() as usize;
        let k = rt.list()[1].num();
        if let Value::List(rows) = m.get_mut("rows") {
            times(&mut rows[i], "grams", k);
        }
    }
    if let Some(set) = change.get("set") {
        let a = set.list()[0].text();
        let bkey = set.list()[1].text();
        m.get_mut(a).set(bkey, set.list()[2].clone());
    }
    if let Some(sw) = change.get("swap_least_most") {
        let v = m.get_mut("metals").get_mut(sw.text());
        let least = v.at("least").clone();
        let most = v.at("most").clone();
        v.set("least", most);
        v.set("most", least);
    }
    if let Some(lp) = change.get("list_plus") {
        let name = lp.list()[0].text();
        let g = lp.list()[1].num();
        let lst = m.get_mut("critical").get_mut(name);
        let now = lst.at("grams").num();
        lst.set("grams", f(now + g));
    }
    if let Some(la) = change.get("list_add") {
        let name = la.list()[0].text();
        let metal = la.list()[1].clone();
        if let Value::List(items) = m.get_mut("critical").get_mut(name).get_mut("metals") {
            items.push(metal);
        }
    }
    if let Some(pw) = change.get("per_watt_times") {
        let name = pw.list()[0].text();
        let k = pw.list()[1].num();
        times(m.get_mut("per").get_mut("grams_per_watt"), name, k);
    }
    if let Some(r) = change.get("reverse_rows") {
        if r.truth() {
            if let Value::List(rows) = m.get_mut("rows") {
                rows.reverse();
            }
        }
    }
    if let Some(sc) = change.get("scale") {
        let k = sc.num();
        times(&mut m, "mass", k);
        if let Value::List(rows) = m.get_mut("rows") {
            for r in rows.iter_mut() {
                times(r, "grams", k);
            }
        }
        for group in ["metals", "places", "stuffs"] {
            if let Value::Obj(items) = m.get_mut(group) {
                for pair in items.iter_mut() {
                    for key in ["grams", "least", "most"] {
                        if pair.1.has(key) {
                            times(&mut pair.1, key, k);
                        }
                    }
                }
            }
        }
        if let Value::Obj(items) = m.get_mut("critical") {
            for pair in items.iter_mut() {
                times(&mut pair.1, "grams", k);
            }
        }
        let watts = m.at("per").at("watts").num();
        let mut fresh = Vec::new();
        for (name, _) in m.at("per").at("grams_per_watt").fields() {
            let g = m.at("metals").at(name).at("grams").num();
            fresh.push((name.clone(), round_to(g / watts, 6)));
        }
        let gpw = m.get_mut("per").get_mut("grams_per_watt");
        for (name, v) in fresh {
            gpw.set(&name, f(v));
        }
    }
    m
}

fn mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(a.len());
    for k in 0..a.len() {
        out.push(a[k] * b[k]);
    }
    out
}

/// The pin of the yields file in PLUGS's models repository, as the class's country file holds it.
pub fn yields_pin(ctx: &Context) -> Value {
    place::place_file(ctx, "country").at("yields").clone()
}

/// The stage, given the yields file's text (`yields_pin`, read by the adapter and checked by `place::pinned`).
pub fn run(ctx: &Context, text: &str) -> Value {
    let file = place::place_file(ctx, "country");
    let stage = Stage::from(file.at("stage"));
    let country = Country { tol: file.at("tolerance").at("value").num(), stage, file };
    let st = &country.stage;
    let materials = ctx.named(country.file.at("materials").text());
    let mat = common::load(&ctx.root, &materials);
    let sure = mat.at("sure");
    let fill = vec![
        ("mass", py_str(mat.at("mass"))),
        ("K", fixed(sure.at("K").num() * 100.0, 1)),
        ("E", fixed(sure.at("E").num() * 100.0, 1)),
        ("?", fixed(sure.at("?").num() * 100.0, 1)),
    ];
    let inputs = Inputs::load(ctx, &country.file, &fill);
    let n = place::draws(ctx, 4000, 600);
    inputs.log(&mut ctx.log(st, "inputs"));
    let mut preds = Vec::new();
    let mut log = ctx.log(st, "country");
    let mut rng = ctx.rng("country");

    let mut gates = ctx.log(st, "gates");
    let broken = check_file(&mat, country.tol);
    let mut words = Vec::new();
    for (_, w) in &broken {
        words.push(w.clone());
    }
    let why = if words.len() > 0 { words.join("; ") } else { String::from("rows, places and substances add up to the mass; every range in order; every list adds up") };
    gates.write("verdict", "the materials file adds up before the country multiplies it", vec![
        ("case", s("materials.json")), ("passed", b(broken.len() == 0)), ("why", s(&why)), ("check", s("design check")),
        ("limit_source", s("arithmetic")), ("limit_mark", s("K")),
    ]);

    let sold = inputs.draw("sold", &mut rng, n);
    let life = inputs.draw("life", &mut rng, n);
    let reach = inputs.draw("reach", &mut rng, n);
    let src = "the twin: grams from materials.json, times the units retired a year, which in a steady fleet are the units sold a year";
    place::predict(&mut log, &mut preds, "units retired a year, once the fleet is steady", &sold, "units", "?", "equal to the units sold a year", Value::Null);
    place::predict(&mut log, &mut preds, "units in use, once the fleet is steady", &mul(&sold, &life), "units", "?", "units sold a year times the life", Value::Null);

    let mut total = vec![0.0; n];
    for (name, v) in mat.at("places").fields() {
        let g = place::split(&mut rng, v.at("least").num(), grams(v), v.at("most").num(), n, Some(0.0), None, false);
        let mut t = Vec::with_capacity(n);
        for k in 0..n {
            t.push(g[k] * sold[k] / 1e6);
            total[k] += t[k];
        }
        let to = match v.get("stream") {
            Some(Value::Str(x)) if x.len() > 0 => x.clone(),
            _ => String::from("no stream"),
        };
        place::predict(&mut log, &mut preds, &format!("e-waste a year: the {}, to {}", name, to), &t, "t", "E", src, s(name));
    }
    place::predict(&mut log, &mut preds, "e-waste a year: the whole unit", &total, "t", "E", src, Value::Null);
    let share = mat.at("stream").at("share").num();
    let mut reaching = Vec::with_capacity(n);
    let mut against = Vec::with_capacity(n);
    for k in 0..n {
        reaching.push(total[k] * share * reach[k]);
        against.push(100.0 * total[k] * 1000.0 / inputs.get("ewaste"));
    }
    place::predict(&mut log, &mut preds, "e-waste a year: with a stream and reaching a recycler", &reaching, "t", "?", src, Value::Null);
    place::predict(&mut log, &mut preds, "e-waste a year: against Canada's e-waste of 2022", &against, "%", "?",
                   &format!("{}; Canada's figure is second-hand", src), Value::Null);

    let metals = mat.at("metals");
    let canada = mat.at("critical").at("canada");
    let mut kg_list = vec![0.0; n];
    for metal in canada.at("metals").list() {
        let v = metals.at(metal.text());
        if grams(v) <= 0.0 {
            continue;
        }
        let (least, most) = (v.at("least").num(), v.at("most").num());
        let g = if most > least { place::split(&mut rng, least, grams(v), most, n, Some(0.0), None, false) } else { vec![grams(v); n] };
        let mut kg = Vec::with_capacity(n);
        for k in 0..n {
            kg.push(g[k] * sold[k] / 1000.0);
            kg_list[k] += kg[k];
        }
        let mut mark = String::from("E");
        if let Some(marks) = v.get("marks") {
            if marks.fields().len() > 0 {
                let mut best = &marks.fields()[0];
                for pair in marks.fields() {
                    if pair.1.num() > best.1.num() {
                        best = pair;
                    }
                }
                mark = best.0.clone();
            }
        }
        if !place::MARKS.contains(&mark.as_str()) {
            mark = String::from("E");
        }
        place::predict(&mut log, &mut preds, &format!("{} a year, on Canada's critical minerals list", metal.text()), &kg, "kg", &mark, src, s(metal.text()));
    }
    place::predict(&mut log, &mut preds, "all of Canada's critical minerals in the units retired a year", &kg_list, "kg", "E", src, Value::Null);
    for (metal, v) in metals.fields() {
        let mut listed = false;
        if let Some(lists) = v.get("lists") {
            for l in lists.list() {
                if l.text() == "canada" {
                    listed = true;
                }
            }
        }
        if listed || grams(v) <= 0.0 {
            continue;
        }
        let mut kg = Vec::with_capacity(n);
        for k in 0..n {
            kg.push(grams(v) * sold[k] / 1000.0);
        }
        place::predict(&mut log, &mut preds, &format!("{} a year, on no Canadian list", metal), &kg, "kg", "E", src, s(metal));
    }

    // Energy: kWh a year for each kW of panel (M3), times the panel of each unit in use, beside Canada's generation.
    let (ds, cs) = (inputs.get("device_share"), inputs.get("calculator_share"));
    let mut m3 = Vec::new();
    let mut cities = Vec::new();
    for row in csv::rows(&text) {
        let kwh: f64 = csv::get(&row, "kwh_800").parse().unwrap();
        let per_kw = kwh / 0.96;
        m3.push(per_kw * ds / cs);
        cities.push((String::from(csv::get(&row, "name")), f(round_to(per_kw * ds / cs, 1))));
    }
    let mut city_fields = Vec::new();
    for (k, v) in &cities {
        city_fields.push((k.as_str(), v.clone()));
    }
    log.write("predict", "merit M3: kWh a year for each kW of panel, by city", vec![
        ("unit", s("kWh/kW")), ("mark", s("E")), ("source", s("yields.csv, 800 W kit, upright south, times 0.932 / 0.96")),
        ("cities", obj(city_fields)), ("p5", f(place::p(&m3, 5))), ("p50", f(place::p(&m3, 50))), ("p95", f(place::p(&m3, 95))),
    ]);
    preds.push(obj(vec![("what", s("merit M3: kWh a year for each kW of panel, by city")), ("p50", f(place::p(&m3, 50)))]));
    let panel_kw = inputs.get("panel_kw");
    let mut unit_kwh = Vec::with_capacity(n);
    for _ in 0..n {
        let pick = rng.choice(m3.len());
        unit_kwh.push(m3[pick] * panel_kw);
    }
    place::predict(&mut log, &mut preds, "one unit: kWh a year, in a city drawn from the 20", &unit_kwh, "kWh", "E", "yields.csv; clipping at 250 W left out", Value::Null);
    let mut twh = Vec::with_capacity(n);
    for k in 0..n {
        twh.push(unit_kwh[k] * sold[k] * life[k] / 1e9);
    }
    place::predict(&mut log, &mut preds, "the fleet in use: TWh a year", &twh, "TWh", "?", "units in use times one unit's year", Value::Null);
    let generation = inputs.draw("generation", &mut rng, n);
    let mut part = Vec::with_capacity(n);
    for k in 0..n {
        part.push(100.0 * twh[k] / generation[k]);
    }
    place::predict(&mut log, &mut preds, "the fleet in use: against Canada's generation", &part, "%", "?",
                   "Statistics Canada 25-10-0015-01, as the stages paper cites it", Value::Null);
    let digest = common::register(ctx, st, preds);

    // The pool: materials files, sound and broken.
    let (pool, path) = place::load_pool(ctx, st);
    let mut sorting = Vec::new();
    for case in pool.at("cases").list() {
        let found = check_file(&planted(ctx, &mat, case.at("change")), country.tol);
        let mut ws = Vec::new();
        for (_, w) in &found {
            ws.push(w.clone());
        }
        sorting.push(Sorted {
            case: String::from(case.at("case").text()), faulty: case.at("faulty").truth(), refused: found.len() > 0,
            why: if found.len() > 0 { ws.join("; ") } else { String::from("the file adds up") },
            check: String::from("design check"), shares: None, detail: None,
        });
    }
    let sorted = place::sort_pool(&mut ctx.log(st, "pool"), &sorting, &format!("{}: materials files, each refused when it does not add up", path));

    let mut models = ctx.log(st, "models");
    let copper = metals.at("copper").at("grams").num();
    let tonnes = mat.at("fleet").at("tonnes").at("copper").num();
    models.write("compare", "the file's own fleet of a million units: tonnes of copper", vec![
        ("ours", f(round_to(copper * 1e6 / 1e6, 3))), ("theirs", mat.at("fleet").at("tonnes").at("copper").clone()), ("unit", s("t")),
        ("tolerance", f(0.001)), ("agree", b((copper - tonnes).abs() <= 0.001)), ("other", s(&format!("{}, fleet", materials))),
    ]);
    models.write("note", "the rooftop systems", vec![("text", s("Hardwired rooftop systems, not built to the Specification, carry their own inverters and are retired on their own clock. Their materials are not in this twin; a rooftop materials file would join here as a second fleet."))]);
    let summary = vec![
        ("materials_file", obj(vec![("passed", b(broken.len() == 0)), ("breaks", texts(&words))])),
        ("pool", sorted.clone()), ("inputs", inputs.marks_value()), ("inputs_line", s(&inputs.line())),
        ("predictions_sha256", s(&digest)), ("why_not_yet", country.file.at("why_not_yet").clone()),
        ("check", s("design check of the materials file; the check against national records, as they appear")),
        ("counterpart", s("national records of waste, minerals and generation (Rev 3)")),
        ("place_file", s(&place::file_line(ctx, "country"))),
    ];
    common::summary(ctx, st, if broken.len() == 0 { "pass" } else { "fail" }, sorted.at("score").clone(),
                    &["inputs", "country", "gates", "models", "pool"], summary)
}
