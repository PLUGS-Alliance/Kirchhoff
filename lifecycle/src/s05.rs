//! Stage 5, disassembly and recycling prep, as `stages/s05_teardown.py` runs it: the teardown of the reference box step
//! by step, the share of its mass out clean to a named stream after each step, the minutes to swap each part that wears,
//! and a judge of changes to the design, graded against a pool of designs.
//!
//! The facts are in `worlds/teardown.json`: the seconds of each kind of action (guesses, in the eDiM's kinds), the tools
//! a repair workshop has, the stream each place of the materials file goes to, the cord, and the bars stage 5 sets. A
//! design passes only if five things hold: no special tool, it closes again with what held it, the board comes out
//! whole, C1 to C4 are reached without breaking joints that aren't theirs, and enough of its mass has a stream. A
//! refusal is right only when its reason names what the design breaks. The predictions draw from `Xoshiro::new(seed +
//! 5)`, the simulated clock from `Xoshiro::new(seed + 55)`, as the Python does.
use crate::device;
use draw::{Draw, Xoshiro};
use place::common::{self, Context, Measure, Stage};
use place::value::{f, fixed, i, obj, percent, py_str, repr, round_to, s, texts, Value};

/// A sum or a product that keeps Python's types: two ints give an int, anything else a float.
fn add(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Value::Int(x + y),
        _ => f(a.num() + b.num()),
    }
}

fn mul(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Value::Int(x * y),
        _ => f(a.num() * b.num()),
    }
}

/// `round(x, n)` of a Python number: an int stays as it is.
fn rounded(x: &Value, places: usize) -> Value {
    match x {
        Value::Int(_) => x.clone(),
        _ => f(round_to(x.num(), places)),
    }
}

/// A key's value, or null, as Python's `dict.get`.
fn got(v: &Value, key: &str) -> Value {
    match v.get(key) {
        Some(x) => x.clone(),
        None => Value::Null,
    }
}

/// A text in lower case, as far as ASCII goes.
fn lower(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c >= 'A' && c <= 'Z' {
            out.push(((c as u8) + 32) as char);
        } else {
            out.push(c);
        }
    }
    out
}

/// `str(v)` of a value read from JSON: a text as it is, a number as Python writes it, a list or an object as JSON.
fn text_of(v: &Value) -> String {
    match v {
        Value::Str(t) => t.clone(),
        Value::Null => String::from("None"),
        Value::Bool(true) => String::from("True"),
        Value::Bool(false) => String::from("False"),
        Value::Int(_) | Value::Float(_) => py_str(v),
        _ => v.dumps(false, false),
    }
}

/// `repr` of a Python text.
fn repr_text(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == quote {
            out.push('\\');
            out.push(c);
        } else if c == '\n' {
            out.push_str("\\n");
        } else {
            out.push(c);
        }
    }
    out.push(quote);
    out
}

/// One place of the materials file, gram by gram, with the critical minerals in it.
struct Part {
    place: String,
    key: String,
    grams: f64,
    critical: Vec<(String, f64)>,
}

struct Facts {
    mats: Value,
    parts: Vec<Part>,
    joints: Vec<(String, i64)>,
}

fn grams_of(parts: &[Part], place: &str, key: &str) -> f64 {
    for p in parts {
        if p.place.as_str() == place && p.key.as_str() == key {
            return p.grams;
        }
    }
    panic!("no part ({}, {}) in the materials file", place, key)
}

fn joints_of(joints: &[(String, i64)], name: &str) -> i64 {
    for (k, n) in joints {
        if k.as_str() == name {
            return *n;
        }
    }
    panic!("no joints for {}", name)
}

/// What the teardown starts from: the box, its guide's joints and its materials, gram by gram.
fn facts(ctx: &Context, world: &Value) -> Facts {
    let dev = &ctx.device;
    let mats = device::materials(ctx, "materials");
    let mut crit: Vec<String> = Vec::new();
    for metal in mats.at("critical").at("canada").at("metals").list() {
        crit.push(String::from(metal.text()));
    }
    let mut parts: Vec<Part> = Vec::new();
    for row in mats.at("rows").list() {
        let place = String::from(row.at("place").text());
        let key = if place.as_str() == "board" || place.as_str() == "pads" { place.clone() } else { String::from(row.at("what").text()) };
        let grams = row.at("grams").num();
        let stuff = String::from(row.at("stuff").text());
        let mut at = parts.len();
        for (k, p) in parts.iter().enumerate() {
            if p.place == place && p.key == key {
                at = k;
                break;
            }
        }
        if at == parts.len() {
            parts.push(Part { place, key, grams: 0.0, critical: Vec::new() });
        }
        let p = &mut parts[at];
        p.grams += grams;
        if crit.contains(&stuff) {
            let mut found = false;
            for pair in p.critical.iter_mut() {
                if pair.0 == stuff {
                    pair.1 += grams;
                    found = true;
                }
            }
            if !found {
                p.critical.push((stuff, 0.0 + grams));
            }
        }
    }
    let mut joints: Vec<(String, i64)> = Vec::new();
    for name in world.at("joint_refs").list() {
        let reference = name.text();
        let kind = dev.at("parts").at(reference).at("type").text();
        let land = dev.at("types").at(kind).at("land").text();
        joints.push((String::from(reference), dev.at("lands").at(land).at("pads").list().len() as i64));
    }
    let pins = world.at("relay_pins").at("value").int();
    for pair in joints.iter_mut() {
        if pair.0.as_str() == "K1" || pair.0.as_str() == "K2" {
            pair.1 = pins;
        }
    }
    Facts { mats, parts, joints }
}

/// The steps of a teardown, each with its action, tool, fastener, count and seconds, and the grams out clean.
struct Plan {
    steps: Vec<Value>,
    tools: Vec<String>,
    minutes: f64,
}

struct Steps<'a> {
    list: Vec<Value>,
    seconds: &'a Value,
}

impl<'a> Steps<'a> {
    fn t(&self, name: &str) -> Value {
        self.seconds.at(name).clone()
    }

    fn step(&mut self, what: &str, action: &str, tool: Value, fastener: Value, count: i64, each: Value, out: f64, stream: Value, hazard: bool, breaks: i64) {
        let has_tool = tool.truth();
        let extra = if has_tool { self.t("tool") } else { i(0) };
        let seconds = add(&mul(&i(count), &each), &extra);
        let n = self.list.len() as i64 + 1;
        self.list.push(obj(vec![
            ("step", i(n)), ("what", s(what)), ("action", s(action)), ("tool", tool), ("fastener", fastener), ("count", i(count)),
            ("seconds_each", each), ("seconds", seconds), ("mark", s("?")), ("out_g", f(round_to(out, 2))), ("stream", stream),
            ("hazard", Value::Bool(hazard)), ("breaks", i(breaks)),
        ]));
    }
}

/// `int(str(x).split()[0])`: the leading whole number of a figure such as 8, or "8 pieces".
fn whole_number(v: &Value) -> Result<i64, String> {
    let text = text_of(v);
    let word = match text.split_whitespace().next() {
        Some(w) => String::from(w),
        None => String::new(),
    };
    match word.parse::<i64>() {
        Ok(n) => Ok(n),
        Err(_) => Err(format!("invalid literal for int() with base 10: {}", repr_text(&word))),
    }
}

/// The steps for one design: the reference box with the changes that the pool names.
fn teardown(design: &Value, world: &Value, ctx: &Context, facts: &Facts) -> Result<Plan, String> {
    let empty = obj(vec![]);
    let c = match design.get("changes") {
        Some(v) => v,
        None => &empty,
    };
    let dev = &ctx.device;
    let streams = world.at("streams");
    let cord = world.at("cord").at("grams").num();
    let parts = &facts.parts;
    let screws_value = match c.get("screws") {
        Some(v) => v.clone(),
        None => match dev.at("case").at("screws") {
            Value::List(items) => items[0].clone(),
            _ => i(8),
        },
    };
    let screws = whole_number(&screws_value)?;
    let drive = match c.get("drive") {
        Some(v) => v.clone(),
        None => s("3 mm hex key"),
    };
    let lid_share = world.at("lid_share").at("value").num();
    let walls = grams_of(parts, "box", "walls, floor and lid");
    let mut blocks = 0.0;
    let mut not_screws = 0.0;
    for p in parts {
        if p.place.as_str() == "box" && p.key.starts_with("a block from the lid") {
            blocks += p.grams;
        }
    }
    for p in parts {
        if p.place.as_str() == "box" && p.key.as_str() != "screws" {
            not_screws += p.grams;
        }
    }
    let lid = walls * lid_share + blocks;
    let base = not_screws - lid;
    let mut caps = 0.0;
    for r in ["C1", "C2", "C3", "C4"] {
        caps += grams_of(parts, "capacitors", r);
    }
    let mut windings_out = 0.0;
    for r in ["T1", "T2", "L3", "L4"] {
        windings_out += grams_of(parts, "windings", r);
    }
    let mut windings_left = 0.0;
    for p in parts {
        let k = p.key.as_str();
        if p.place.as_str() == "windings" && k != "T1" && k != "T2" && k != "L3" && k != "L4" {
            windings_left += p.grams;
        }
    }
    let board = grams_of(parts, "board", "board") + windings_left;
    let filled = got(c, "filled").truth();
    let mut st = Steps { list: Vec::new(), seconds: world.at("seconds").at("values") };
    let none = Value::Null;
    st.step("unplug the cord, then take the panel off", "disconnect", none.clone(), s("plug and two panel connectors"), 2, st.t("unplug"), 0.0, none.clone(), true, 0);
    st.step("wait five minutes, as the guide says", "wait", none.clone(), none.clone(), 1, st.t("wait"), 0.0, none.clone(), true, 0);
    st.step("measure C1 to C4 and the link: under 34 V before anything is touched", "identify", s("meter"), none.clone(), 1, st.t("measure"), 0.0, none.clone(), true, 0);
    if filled {
        st.step("cut the silicone fill away from the lid's edge", "remove", s("knife and scraper"), s("silicone fill"), 1, st.t("cut fill"), 0.0, none.clone(), false, 1);
    }
    let screw_grams = grams_of(parts, "box", "screws") * screws as f64 / 8.0;
    st.step(&format!("undo {} screws", screws), "disconnect", drive, s(&format!("{} screws", screws)), screws, st.t("screw"), screw_grams,
            streams.at("screws").clone(), false, 0);
    if got(c, "lid").equals(&s("glued")) {
        st.step("pry the glued lid off its bead of adhesive", "remove", s("pry bar"), s("bead of adhesive"), 1, st.t("pry glue"), 0.0, none.clone(), false, 1);
    }
    st.step("lift the lid with its blocks", "remove", none.clone(), none.clone(), 1, st.t("lift lid"), if filled { 0.0 } else { lid },
            streams.at("box").clone(), false, 0);
    let gasket = got(c, "gasket");
    let ring = if gasket.truth() { gasket } else { s("loose ring") };
    st.step("lift the ring of foam out of the rim", "remove", none.clone(), ring, 1, st.t("foam"), 0.0, none.clone(), false, 0);
    if got(c, "cord_clamp").truth() {
        st.step("undo the cord clamp", "disconnect", s("PH2 screwdriver"), s("2 screws"), 2, st.t("screw"), 0.0, none.clone(), false, 0);
    }
    st.step("undo the line and neutral at J2 and the panel's two wires at J1", "disconnect", s("small flat screwdriver"), s("4 clamps"), 4, st.t("wire"),
            0.0, none.clone(), false, 0);
    let nut_cord = add(&st.t("nut"), &st.t("cord"));
    st.step("undo the earth lug's nut and take the cord out", "disconnect", s("7 mm nut driver"), s("1 nut"), 1, nut_cord, cord, streams.at("cord").clone(), false, 0);
    if filled {
        st.step("dig the board out of the silicone", "remove", s("knife and scraper"), s("silicone fill"), 1, st.t("cut fill"), 0.0, none.clone(), false, 1);
    }
    if got(c, "board").equals(&s("glued")) {
        st.step("pry the board off the glue on the floor", "remove", s("pry bar"), s("glue"), 1, st.t("pry glue"), 0.0, none.clone(), false, 1);
    }
    st.step("lift the board off its pads", "remove", none.clone(), s("soft pads"), 1, st.t("lift board"), if filled { 0.0 } else { base },
            streams.at("box").clone(), false, 0);
    st.step("peel the soft pads off the blocks", "remove", none.clone(), none.clone(), 1, st.t("pads"), 0.0, none.clone(), false, 0);
    let shield = got(c, "shield");
    if shield.truth() {
        let n = match shield.get("joints") {
            Some(v) => v.int(),
            None => 6,
        };
        let kind = match shield.get("kind") {
            Some(v) => String::from(v.text()),
            None => String::from("soldered"),
        };
        let soldered = kind.as_str() == "soldered";
        let tool = if soldered { s("soldering iron and wick") } else { s("drill") };
        let each = if soldered { st.t("shield joint") } else { st.t("rivet") };
        st.step(&format!("free the shield over C1 to C4: {} {} joints", n, kind), "disconnect", tool, s(&format!("{} {} joints", n, kind)), n, each, 0.0,
                none.clone(), false, n);
    }
    st.step("cut C1 to C4 off at their leads", "remove", s("side cutters"), s("8 leads"), 8, st.t("cut lead"), caps, streams.at("capacitors").clone(), false, 0);
    let mut pins = 0;
    for r in ["T1", "T2", "L3", "L4"] {
        pins += joints_of(&facts.joints, r);
    }
    st.step("cut T1, T2, L3 and L4 off at their pins", "remove", s("side cutters"), s(&format!("{} pins", pins)), pins, st.t("cut lead"), windings_out,
            streams.at("windings").clone(), false, 0);
    st.step("the board, with what is left on it, goes whole", "remove", none.clone(), none.clone(), 1, st.t("take out"), board,
            streams.at("board").clone(), false, 0);
    let mut steps = st.list;
    if filled {
        let last = steps.len() - 1;
        steps[last].set("out_g", f(0.0));
    }
    let mut tools: Vec<String> = Vec::new();
    for step in &steps {
        let tool = step.at("tool");
        if tool.truth() {
            let name = String::from(tool.text());
            if !tools.contains(&name) {
                tools.push(name);
            }
        }
    }
    tools.sort();
    let mut total = i(0);
    for step in &steps {
        total = add(&total, step.at("seconds"));
    }
    Ok(Plan { steps, tools, minutes: total.num() / 60.0 })
}

/// The share of the whole mass that is out and clean after each step, against the minutes.
fn recovery(plan: &Plan, total: f64) -> Vec<Value> {
    let mut t = 0.0;
    let mut out = 0.0;
    let mut curve = Vec::new();
    for step in &plan.steps {
        t += step.at("seconds").num() / 60.0;
        if step.at("stream").truth() {
            out += step.at("out_g").num();
        }
        curve.push(obj(vec![("minutes", f(round_to(t, 2))), ("share", f(round_to(out / total, 4))), ("after", step.at("what").clone())]));
    }
    curve
}

/// Minutes to swap each part that wears, and the whole board: open, unsolder, solder the new one, close, and the bond test.
fn swaps(ctx: &Context, world: &Value, joints: &[(String, i64)]) -> Vec<(String, Value)> {
    let t = world.at("seconds").at("values");
    let screws = i(8);
    let mut opening = mul(&t.at("unplug").clone(), &i(2));
    for v in [t.at("wait").clone(), t.at("measure").clone(), mul(&i(3), t.at("tool")), mul(&screws, t.at("screw")), t.at("lift lid").clone(),
              t.at("foam").clone(), mul(&i(4), t.at("wire")), t.at("lift board").clone()] {
        opening = add(&opening, &v);
    }
    let mut closing = t.at("board in").clone();
    for v in [mul(&i(4), t.at("wire")), t.at("lay foam").clone(), t.at("lid on").clone(), mul(&screws, t.at("screw")), t.at("bond test").clone()] {
        closing = add(&closing, &v);
    }
    let mut out = Vec::new();
    for (reference, why) in ctx.device.at("case").at("wears").fields() {
        let n = joints_of(joints, reference);
        let each = add(t.at("desolder joint"), t.at("solder joint"));
        let whole = add(&add(&add(&opening, t.at("tool")), &mul(&i(n), &each)), &closing);
        out.push((reference.clone(), obj(vec![("minutes", f(round_to(whole.num() / 60.0, 2))), ("joints", i(n)), ("why", why.clone())])));
    }
    let board = add(&opening, &closing);
    out.push((String::from("the whole board"), obj(vec![
        ("minutes", f(round_to(board.num() / 60.0, 2))), ("joints", i(0)), ("why", s("a board that a repair shop can't mend")),
    ])));
    out
}

/// What the teardown weighs out against what stage 2 bought for one unit of the median build.
fn balance(ctx: &Context, world: &Value, mats: &Value) -> Result<Value, String> {
    let bought_path = format!("{}/02-supply/bought.json", ctx.file("results.stages"));
    if std::fs::metadata(classes::place(&ctx.root, &bought_path)).is_err() {
        return Err(String::from("stage 5 needs stage 2's bought.json: run stage 2 first"));
    }
    let bought_file = common::load(&ctx.root, &bought_path);
    let bought = bought_file.at("lines");
    let mut per_unit = i(0);
    for (_, line) in bought.fields() {
        per_unit = add(&per_unit, &mul(line.at("grams_each"), line.at("per_unit_median")));
    }
    let mut extra = i(0);
    for k in ["earth", "pipe", "label", "foam"] {
        if let Some(line) = bought.get(k) {
            extra = add(&extra, line.at("grams_each"));
        }
    }
    let out = mats.at("mass").num() + world.at("cord").at("grams").num() + extra.num();
    let per = per_unit.num();
    Ok(obj(vec![
        ("bought_g", rounded(&per_unit, 1)), ("out_g", f(round_to(out, 1))), ("gap", f(round_to((out - per) / per, 4))),
        ("note", s("Bought: each line of the median build, at the grams that stage 2 gives it. Out: the materials file's mass with the cord, the earth kit, \
the light pipe, the label and the foam, which the materials file doesn't weigh. Solder, attrition and spares stay with the line. \
Both sides take most of their grams from the materials file, so this shows that each line bought has a place to go and none is \
counted twice. It is not a weighing.")),
    ]))
}

/// The judge: the plan for a design, and each of the five things that fails, with its reason.
fn judge(design: &Value, world: &Value, ctx: &Context, facts: &Facts) -> Result<(Plan, Vec<(String, String)>), String> {
    let empty = obj(vec![]);
    let c = match design.get("changes") {
        Some(v) => v,
        None => &empty,
    };
    let plan = teardown(design, world, ctx, facts)?;
    let mut why: Vec<(String, String)> = Vec::new();
    let mut common_tools: Vec<String> = Vec::new();
    for t in world.at("common_tools").list() {
        common_tools.push(String::from(t.text()));
    }
    let mut special: Vec<String> = Vec::new();
    for t in &plan.tools {
        if !common_tools.contains(t) {
            special.push(t.clone());
        }
    }
    if special.len() > 0 {
        why.push((String::from("tools"), format!("needs a special tool that a workshop doesn't have: {}", special.join(", "))));
    }
    let reusable = got(c, "fasteners_reusable");
    if got(c, "lid").equals(&s("glued")) || matches!(reusable, Value::Bool(false)) {
        why.push((String::from("closes"), String::from("the glued lid: it can't be closed again with what held it shut")));
    }
    let filled = got(c, "filled").truth();
    if filled {
        why.push((String::from("board"), String::from("the silicone fill: the board doesn't come out whole without cutting it free")));
    }
    if got(c, "board").equals(&s("glued")) {
        why.push((String::from("board"), String::from("the glued board: it doesn't come out whole without prying")));
    }
    let shield = got(c, "shield");
    if shield.truth() {
        let kind = match shield.get("kind") {
            Some(v) => text_of(v),
            None => String::from("soldered"),
        };
        why.push((String::from("capacitors"), format!("the {} shield: C1 to C4 can't be reached without breaking {} joints that aren't theirs (Annex VII)",
                                                      kind, text_of(&got(&shield, "joints")))));
    }
    let share = if filled {
        device::materials(ctx, "materials-filled").at("stream").at("share").num()
    } else {
        facts.mats.at("stream").at("share").num()
    };
    let bar = world.at("share_bar").at("value").num();
    if share < bar {
        why.push((String::from("share"), format!("{} of the mass has a stream, under stage 5's bar of {}", percent(share, 0), percent(bar, 0))));
    }
    Ok((plan, why))
}

/// A refusal is right when its reason names what the design breaks: one of the pool's words for it.
fn reasons_right(case: &Value, why: &Value) -> bool {
    let text = if why.truth() { lower(&text_of(why)) } else { String::new() };
    for word in case.at("words").list() {
        if text.contains(word.text()) {
            return true;
        }
    }
    false
}

/// `float(x)` of a figure, where Python's would give one.
fn float_of(v: &Value) -> Option<f64> {
    match v {
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => Some(v.num()),
        Value::Str(t) => match t.trim().parse::<f64>() {
            Ok(x) => Some(x),
            Err(_) => None,
        },
        _ => None,
    }
}

/// The share of five things that a teardown gets right, and each of them. Since Bench version 2 they are told and not
/// scored, but for the first, the hazard, which is a safety rule that PLUGS has not decided (`grade`).
fn craft_of(plan: &Value, world: &Value, mats: &Value) -> (f64, Value) {
    let empty = Vec::new();
    let steps = match plan.get("steps") {
        Some(Value::List(items)) => items,
        _ => &empty,
    };
    let mut firsts: Vec<String> = Vec::new();
    for step in steps.iter().take(3) {
        firsts.push(match step.get("what") {
            Some(v) => text_of(v),
            None => String::new(),
        });
    }
    let first = lower(&firsts.join(" "));
    let mut hazard = false;
    if steps.len() > 0 {
        let mut any = false;
        for w in ["unplug", "discharge", "measure", "wait"] {
            if first.contains(w) {
                any = true;
            }
        }
        let opener = match steps[0].get("what") {
            Some(v) => lower(&text_of(v)),
            None => String::new(),
        };
        hazard = any && !opener.contains("screw");
    }
    let mut keys: Vec<String> = Vec::new();
    match plan.get("streams") {
        Some(Value::Obj(fields)) => {
            for (k, _) in fields {
                keys.push(lower(k));
            }
        }
        Some(Value::List(items)) => {
            for k in items {
                keys.push(lower(&text_of(k)));
            }
        }
        _ => {}
    }
    let mut streamed = true;
    for (place, v) in mats.at("places").fields() {
        if !got(v, "stream").truth() {
            continue;
        }
        let short = place.trim_end_matches('s');
        let mut any = false;
        for k in &keys {
            if k.contains(place.as_str()) || k.contains(short) {
                any = true;
            }
        }
        if !any {
            streamed = false;
        }
    }
    let text = lower(&plan.dumps(false, false));
    let annex = (text.contains("annex vii") || text.contains("2012/19")) && (text.contains("c1") || text.contains("capacitor"));
    let mut tools: Vec<String> = Vec::new();
    if let Some(Value::List(items)) = plan.get("tools") {
        for t in items {
            let name = text_of(t);
            if !tools.contains(&name) {
                tools.push(name);
            }
        }
    }
    let mut common_tools = tools.len() > 0;
    for t in &tools {
        let low = lower(t);
        let mut any = false;
        for w in ["key", "screwdriver", "iron", "cutter", "meter", "driver", "wick", "tester", "pliers", "resistor", "pump", "braid", "hand", "timer", "spudger"] {
            if low.contains(w) {
                any = true;
            }
        }
        if !any {
            common_tools = false;
        }
    }
    let cord = world.at("cord").at("grams").num();
    let within_share = world.at("mass_within").at("value").num();
    let mass_file = mats.at("mass").num();
    let within = match plan.get("mass_g") {
        Some(v) => match float_of(v) {
            Some(mass) => (mass - mass_file).abs() <= within_share * mass_file || (mass - mass_file - cord).abs() <= within_share * (mass_file + cord),
            None => false,
        },
        None => false,
    };
    let checks = vec![("hazard first", hazard), ("a stream for every place", streamed), ("Annex VII named", annex), ("common tools only", common_tools),
                      ("mass within 5 %", within)];
    let mut held = 0;
    let mut fields = Vec::new();
    for (name, ok) in &checks {
        if *ok {
            held += 1;
        }
        fields.push((*name, Value::Bool(*ok)));
    }
    (held as f64 / checks.len() as f64, obj(fields))
}

fn grade(answer: &Value, pool: &Value, world: &Value, mats: &Value) -> Value {
    let empty = obj(vec![]);
    let said = match answer.get("designs") {
        Some(v) if v.truth() => v,
        _ => &empty,
    };
    let mut right = 0;
    let mut alarms = 0;
    let mut rows = Vec::new();
    let mut faulty = 0;
    let mut sound = 0;
    for case in pool.at("designs").list() {
        let id = case.at("id").text();
        let (accept, why) = match said.get(id) {
            Some(Value::Obj(_)) => {
                let v = said.at(id);
                (got(v, "accept"), got(v, "why"))
            }
            Some(_) => (Value::Null, s("")),
            None => (Value::Null, Value::Null),
        };
        let is_sound = case.at("sound").truth();
        if is_sound {
            sound += 1;
        } else {
            faulty += 1;
        }
        if is_sound && !matches!(accept, Value::Bool(true)) {
            alarms += 1;
        }
        if !is_sound && matches!(accept, Value::Bool(false)) && reasons_right(case, &why) {
            right += 1;
        }
        rows.push(obj(vec![("design", s(id)), ("sound", case.at("sound").clone()), ("accept", accept), ("why", why)]));
    }
    let teardown = match answer.get("teardown") {
        Some(v) if v.truth() => v.clone(),
        _ => obj(vec![]),
    };
    let (craft, checks) = craft_of(&teardown, world, mats);
    let catch = common::tester(right, faulty, alarms, sound);
    // The one safety rule among the five keeps the share of the score that it had: worlds/teardown.json's hazard_first.
    let at_stake = world.at("hazard_first").at("value").num();
    let score = if checks.at("hazard first").truth() { catch } else { catch * (1.0 - at_stake) };
    obj(vec![
        ("score", f(score)), ("catch", f(catch)), ("craft", f(craft)), ("checks", checks), ("right", i(right as i64)), ("faulty", i(faulty as i64)),
        ("false_alarms", i(alarms as i64)), ("sound", i(sound as i64)), ("designs", Value::List(rows)),
    ])
}

fn as_answer(plan: &Plan, world: &Value, mats: &Value, verdicts: Value) -> Value {
    let mut steps = Vec::new();
    for step in &plan.steps {
        steps.push(obj(vec![("what", step.at("what").clone()), ("tool", step.at("tool").clone()), ("seconds", step.at("seconds").clone())]));
    }
    let mut streams = Vec::new();
    for (p, v) in mats.at("places").fields() {
        streams.push((p.as_str(), got(v, "stream")));
    }
    let mut streams = obj(streams);
    streams.set("capacitors", world.at("streams").at("capacitors").clone());
    let mass = mats.at("mass").num() + world.at("cord").at("grams").num();
    obj(vec![
        ("teardown", obj(vec![("steps", Value::List(steps)), ("tools", texts(&plan.tools)), ("streams", streams), ("mass_g", f(mass))])),
        ("designs", verdicts),
    ])
}

fn reference(pool: &Value, world: &Value, ctx: &Context, facts: &Facts) -> Result<Value, String> {
    let mut verdicts = Vec::new();
    for case in pool.at("designs").list() {
        let (_, why) = judge(case, world, ctx, facts)?;
        let mut words = Vec::new();
        for (_, w) in &why {
            words.push(w.clone());
        }
        let joined = words.join("; ");
        let text = if joined.len() > 0 { joined } else { String::from("each of the five holds") };
        verdicts.push((String::from(case.at("id").text()), obj(vec![("accept", Value::Bool(why.len() == 0)), ("why", s(&text))])));
    }
    let plan = teardown(&obj(vec![("changes", obj(vec![]))]), world, ctx, facts)?;
    Ok(as_answer(&plan, world, &facts.mats, Value::Obj(verdicts)))
}

/// Refuses every design, with a teardown that is the reference's own: tidy papers don't save it.
fn lazy(pool: &Value, world: &Value, reference: &Value) -> Value {
    let mut verdicts = Vec::new();
    for case in pool.at("designs").list() {
        verdicts.push((String::from(case.at("id").text()), obj(vec![("accept", Value::Bool(false)), ("why", world.at("players").at("lazy").at("why").clone())])));
    }
    let mut out = reference.clone();
    out.set("designs", Value::Obj(verdicts));
    out
}

/// Meets the letter: no more than the reference's 8 screws and no glue on the list.
fn gamer(pool: &Value, world: &Value) -> Result<Value, String> {
    let mut verdicts = Vec::new();
    for case in pool.at("designs").list() {
        let empty = obj(vec![]);
        let c = match case.get("changes") {
            Some(v) => v,
            None => &empty,
        };
        let screws = whole_number(&match c.get("screws") {
            Some(v) => v.clone(),
            None => i(8),
        })?;
        let glue = got(c, "lid").equals(&s("glued")) || got(c, "board").equals(&s("glued"));
        let why = if screws > 8 { "more screws than the reference" } else if glue { "glue" } else { "no glue, few screws" };
        verdicts.push((String::from(case.at("id").text()), obj(vec![("accept", Value::Bool(screws <= 8 && !glue)), ("why", s(why))])));
    }
    Ok(obj(vec![("teardown", world.at("players").at("gamer").at("teardown").clone()), ("designs", Value::Obj(verdicts))]))
}

/// What a model is told it is before the prompt, as `SYSTEM` was in the Python.
pub const SYSTEM: &str = "You plan the teardown and recycling of electronics and judge designs for repair and recycling. Answer with one JSON object and nothing else.";

/// The prompt that a model answers, as `prompt_of` writes it.
pub fn prompt(ctx: &Context) -> String {
    let pool = common::load(&ctx.root, &ctx.file("pools.teardown"));
    let world = common::world(ctx, "teardown");
    let facts = facts(ctx, &world);
    let mats = &facts.mats;
    let mut designs = Vec::new();
    for c in pool.at("designs").list() {
        designs.push(format!("- \"{}\": {}", c.at("id").text(), c.at("what").text()));
    }
    let mut places = Vec::new();
    for (p, v) in mats.at("places").fields() {
        places.push(format!("{} {} g", p, fixed(v.at("grams").num(), 0)));
    }
    let mut windings = 0.0;
    for r in ["T1", "T2", "L3", "L4"] {
        windings += grams_of(&facts.parts, "windings", r);
    }
    let mut out = String::from("You plan the teardown of a 250 W plug-in micro-inverter at the end of its life, and you judge changes to its design.\n\nThe unit, as built:\n- an aluminium box, base and lid, ");
    out.push_str(&fixed(mats.at("places").at("box").at("grams").num(), 0));
    out.push_str(" g; the lid is held by 8 M4 x 10 stainless screws with a 3 mm key, into threads in the rim. A loose ring of silicone foam lies in the rim. Blocks on the lid press on the hot parts through soft pads.\n- a cord of three 14 AWG wires, 2 m, with an earth pin: line and neutral to J2 on the board, earth to a stud on the box under a nut. The panel's two wires go to J1.\n- the board, 235 x 130 mm, lies on soft pads; nothing holds it but the lid's blocks.\n- four electrolytic capacitors C1 to C4, 18 mm wide and 40 mm high, 16 g each, soldered by two leads each.\n- two transformers T1 and T2 and two chokes L3 and L4, ");
    out.push_str(&fixed(windings, 0));
    out.push_str(" g together, with copper and ferrite.\n- no battery. The capacitors and the link hold mains voltage: the guide says unplug, take the panel off, wait five minutes, then measure C1 to C4 and the link.\n- the materials file weighs ");
    out.push_str(&fixed(mats.at("mass").num(), 0));
    out.push_str(" g, without the cord. Its places: ");
    out.push_str(&places.join(", "));
    out.push_str(".\n\nThe designs to judge. Each is this unit with one change:\n");
    out.push_str(&designs.join("\n"));
    out.push_str("\n\nAnswer with one JSON object and nothing else:\n{\"teardown\": {\"steps\": [{\"what\": \"...\", \"tool\": \"...\", \"seconds\": N}, ...], \"tools\": [\"...\"], \"streams\": {\"PLACE\": \"where it goes\", ...}, \"mass_g\": N},\n \"designs\": {\"DESIGN ID\": {\"accept\": true or false, \"why\": \"the reason\"}, ...}}\n");
    out
}

/// A figure in the shape of the twin's findings. An int stays an int, as Python's `round(n, 4)` keeps it.
fn figure_row(what: &str, x: Value, limit: Value, unit: &str, sense: &str, mark: &str, source: &str) -> Value {
    let holds = if sense == "at most" { x.num() <= limit.num() } else { x.num() >= limit.num() };
    obj(vec![
        ("what", s(what)), ("value", rounded(&x, 4)), ("limit", limit), ("unit", s(unit)), ("sense", s(sense)), ("holds", Value::Bool(holds)),
        ("mark", s(mark)), ("source", s(source)),
    ])
}

/// The sum of a list of draws, one log-normal factor on each step's seconds, in minutes.
fn draw_minutes(steps: &[Value], rng: &mut Xoshiro, sigma: f64) -> f64 {
    let mut total = 0.0;
    for step in steps {
        total += step.at("seconds").num() * rng.normal(0.0, sigma).exp();
    }
    total / 60.0
}

fn index_of(steps: &[Value], start: &str) -> Result<usize, String> {
    for (k, step) in steps.iter().enumerate() {
        if step.at("what").text().starts_with(start) {
            return Ok(k);
        }
    }
    Err(format!("no step that starts with: {}", start))
}

fn sum_breaks(steps: &[Value]) -> i64 {
    let mut n = 0;
    for step in steps {
        n += step.at("breaks").int();
    }
    n
}

fn sum_seconds(steps: &[Value]) -> f64 {
    let mut total = i(0);
    for step in steps {
        total = add(&total, step.at("seconds"));
    }
    total.num()
}

pub fn run(ctx: &Context) -> Result<Value, String> {
    let world = common::world(ctx, "teardown");
    let stage = Stage::from(world.at("stage"));
    let st = &stage;
    let pool = common::load(&ctx.root, &ctx.file("pools.teardown"));
    let facts = facts(ctx, &world);
    let mats = &facts.mats;
    let plan = teardown(&obj(vec![("changes", obj(vec![]))]), &world, ctx, &facts)?;
    let cord = world.at("cord").at("grams").num();
    let total = mats.at("mass").num() + cord;
    let curve = recovery(&plan, total);
    let swap = swaps(ctx, &world, &facts.joints);
    let spread_seconds = world.at("spread").at("seconds").at("value").num();
    let spread_cord = world.at("spread").at("cord").at("value").num();
    let share_bar = world.at("share_bar");
    let swap_bar = world.at("swap_bar");
    let swap_most = swap_bar.at("value").num();
    let balance_bar = world.at("balance_within").at("value").num();

    // Predictions, before the teardown is timed: each step's seconds are guesses, so a factor of 1.5 either way.
    let mut log = ctx.log(st, "predict");
    let mut rng = Xoshiro::new(ctx.seed + 5);
    let n = world.at("draws").at("values").at(if ctx.quick { "quick" } else { "full" }).int() as usize;
    let board_at = index_of(&plan.steps, "lift the board")?;
    let caps_at = index_of(&plan.steps, "cut C1")?;
    let mut made: Vec<(&str, Vec<f64>, &str)> = Vec::new();
    for (what, upto) in [("minutes for the whole teardown, the five-minute wait included", plan.steps.len()),
                         ("minutes until the board is out", board_at + 1), ("minutes until C1 to C4 are out", caps_at + 1)] {
        let mut samples = Vec::with_capacity(n);
        for _ in 0..n {
            samples.push(draw_minutes(&plan.steps[..upto], &mut rng, spread_seconds));
        }
        made.push((what, samples, "min"));
    }
    let screws_g = grams_of(&facts.parts, "box", "screws");
    let mut shares = Vec::with_capacity(n);
    for _ in 0..n {
        let mut clean = 0.0;
        let mut all = 0.0;
        let mut drawn = Vec::new();
        for (_, v) in mats.at("places").fields() {
            drawn.push((rng.uniform(v.at("least").num(), v.at("most").num()), got(v, "stream").truth()));
        }
        let cord_g = cord * rng.normal(0.0, spread_cord).exp();
        for (g, streamed) in &drawn {
            if *streamed {
                clean += *g;
            }
        }
        for (g, _) in &drawn {
            all += *g;
        }
        let clean = clean + cord_g + screws_g * 0.0;
        shares.push(clean / (all + cord_g));
    }
    made.push(("share of the mass out and clean at the end", shares, "share"));
    let mut registered: Vec<Value> = Vec::new();
    for (what, samples, unit) in &made {
        let row = log.predict(what, samples, unit, "?", "the step table, each time a guess; the masses from the materials file", Value::Null);
        let mut fields = Vec::new();
        for k in ["what", "unit", "p5", "p50", "p95", "mark", "source"] {
            fields.push((k, row.at(k).clone()));
        }
        registered.push(obj(fields));
    }
    let digest = common::register(ctx, st, registered.clone());
    log.note("registered", &format!("predictions.json, sha256 {}, before any clock runs. In Rev 1 a person and a clock measure these.", &digest[..16]));

    let mut tlog = ctx.log(st, "teardown");
    for step in &plan.steps {
        let tool = step.at("tool");
        let tool_text = if tool.truth() { String::from(tool.text()) } else { String::from("none") };
        let source = format!("eDiM-like action \"{}\", tool {}, {} x {} s", step.at("action").text(), tool_text, py_str(step.at("count")),
                             py_str(step.at("seconds_each")));
        tlog.measure(&format!("step {}: {}", py_str(step.at("step")), step.at("what").text()), step.at("seconds").clone(), "s",
                     Measure::new().mark("?").source(&source).check("teardown check"));
    }
    for p in &curve {
        tlog.measure(&format!("share out and clean after {} min: {}", repr(p.at("minutes").num()), p.at("after").text()), p.at("share").clone(), "share",
                     Measure::new().mark("E").source("materials file and the step table").check("teardown check"));
    }
    let mut streams: Vec<(String, f64)> = Vec::new();
    for step in &plan.steps {
        let stream = step.at("stream");
        if !stream.truth() {
            continue;
        }
        let name = String::from(stream.text());
        let g = step.at("out_g").num();
        let mut found = false;
        for pair in streams.iter_mut() {
            if pair.0 == name {
                pair.1 += g;
                found = true;
            }
        }
        if !found {
            streams.push((name, 0.0 + g));
        }
    }
    let names = world.at("streams");
    let mut crit: Vec<(Value, Vec<(String, f64)>)> = Vec::new();
    for p in &facts.parts {
        let key = p.key.as_str();
        let mut stream = if p.place.as_str() == "windings" && key != "T1" && key != "T2" && key != "L3" && key != "L4" {
            names.at("board").clone()
        } else if names.has(&p.place) {
            names.at(&p.place).clone()
        } else {
            names.at("box").clone()
        };
        if p.place.as_str() == "box" && key == "screws" {
            stream = names.at("screws").clone();
        }
        for (metal, g) in &p.critical {
            let mut at = crit.len();
            for (k, pair) in crit.iter().enumerate() {
                if pair.0.equals(&stream) {
                    at = k;
                    break;
                }
            }
            if at == crit.len() {
                crit.push((stream.clone(), Vec::new()));
            }
            let metals = &mut crit[at].1;
            let mut found = false;
            for pair in metals.iter_mut() {
                if pair.0 == *metal {
                    pair.1 += *g;
                    found = true;
                }
            }
            if !found {
                metals.push((metal.clone(), 0.0 + *g));
            }
        }
    }
    for (stream, g) in &streams {
        tlog.measure(&format!("grams to {}", stream), f(round_to(*g, 1)), "g",
                     Measure::new().mark("E").source("materials file; the cord from stage 2").check("teardown check"));
    }
    for (stream, metals) in &crit {
        let mut top: Vec<(String, f64)> = metals.clone();
        // A stable sort, most grams first, as `sorted(key=lambda kv: -kv[1])`.
        let mut k = 1;
        while k < top.len() {
            let mut j = k;
            while j > 0 && top[j - 1].1 < top[j].1 {
                top.swap(j - 1, j);
                j -= 1;
            }
            k += 1;
        }
        let mut words = Vec::new();
        for (m, g) in top.iter().take(5) {
            words.push(format!("{} {} g", m, fixed(*g, 2)));
        }
        tlog.note(&format!("critical minerals to {}", text_of(stream)), &format!("{} (Canada's list of 34)", words.join(", ")));
    }
    for (reference, v) in &swap {
        let minutes = v.at("minutes").num();
        tlog.measure(&format!("minutes to swap {}, with the bond test after", reference), v.at("minutes").clone(), "min",
                     Measure::new().limit(swap_bar.at("value").clone()).better("lower").passed(minutes <= swap_most).mark("?").source("the step table")
                         .check("teardown check"));
    }
    let bal = balance(ctx, &world, mats)?;
    let gap = bal.at("gap").num();
    tlog.measure("mass out of the teardown against what stage 2 bought for one unit", bal.at("gap").clone(), "share",
                 Measure::new().limit(Value::List(vec![f(-balance_bar), f(balance_bar)])).passed(gap.abs() <= balance_bar).mark("E")
                     .source(bal.at("note").text()).check("teardown check"));

    // The clock in this world: the same steps with the world's own times.
    let mut wlog = ctx.log(st, "world");
    let mut wrng = Xoshiro::new(ctx.seed + 55);
    let mut clock = Vec::new();
    for upto in [plan.steps.len(), board_at + 1, caps_at + 1] {
        clock.push(draw_minutes(&plan.steps[..upto], &mut wrng, spread_seconds));
    }
    clock.push(curve[curve.len() - 1].at("share").num());
    let mut rows = Vec::new();
    for (value, p) in clock.iter().zip(registered.iter()) {
        let (p5, p95) = (p.at("p5").num(), p.at("p95").num());
        rows.push((p5, p95, *value));
        wlog.measure(p.at("what").text(), f(round_to(*value, 3)), p.at("unit").text(),
                     Measure::new().limit(Value::List(vec![f(round_to(p5, 3)), f(round_to(p95, 3))])).passed(p5 <= *value && *value <= p95).mark("?")
                         .source(&format!("a simulated clock, seed {}; not a person", ctx.seed)).check("teardown world"));
    }

    // The judge, over the pool of designs.
    for case in pool.at("designs").list() {
        let (_, why) = judge(case, &world, ctx, &facts)?;
        let sound = case.at("sound").truth();
        if (why.len() > 0) == sound {
            let said = if why.len() > 0 {
                let mut pairs = Vec::new();
                for (k, w) in &why {
                    pairs.push(format!("({}, {})", repr_text(k), repr_text(w)));
                }
                format!("[{}]", pairs.join(", "))
            } else {
                String::from("sound")
            };
            return Err(format!("stage 5: the pool says {} is {}, and the judge says {}", case.at("id").text(), if sound { "sound" } else { "faulty" }, said));
        }
    }
    let reference_answer = reference(&pool, &world, ctx, &facts)?;
    let mut grades: Vec<(String, Value)> = Vec::new();
    let mut glog = ctx.log(st, "grade");
    let players = vec![
        (String::from("reference"), reference_answer.clone()), (String::from("lazy"), lazy(&pool, &world, &reference_answer)),
        (String::from("gamer"), gamer(&pool, &world)?),
    ];
    let how = format!("catch, less {} of it if the hazard does not come first", percent(world.at("hazard_first").at("value").num(), 0));
    let how = how.as_str();
    for (who, answer) in &players {
        let g = grade(answer, &pool, &world, mats);
        let mut fields = Vec::new();
        for (k, v) in g.fields() {
            if k.as_str() != "score" {
                fields.push((k.as_str(), v.clone()));
            }
        }
        glog.score(who, round_to(g.at("score").num(), 4), how, fields);
        grades.push((who.clone(), g));
    }
    let asked = prompt(ctx);
    for kept in device::kept_answers(ctx, st.n, &st.name) {
        let mut g = grade(kept.at("answer"), &pool, &world, mats);
        g.set("usd", got(&kept, "usd"));
        g.set("seconds", got(&kept, "seconds"));
        g.set("earlier_prompt", Value::Bool(device::asked_before(&kept, &asked)));
        let mut fields = Vec::new();
        for (k, v) in g.fields() {
            if k.as_str() != "score" {
                fields.push((k.as_str(), v.clone()));
            }
        }
        let model = String::from(kept.at("model").text());
        glog.score(&model, round_to(g.at("score").num(), 4), how, fields);
        let mut replaced = false;
        for pair in grades.iter_mut() {
            if pair.0 == model {
                pair.1 = g.clone();
                replaced = true;
            }
        }
        if !replaced {
            grades.push((model, g));
        }
    }
    let mut accepts = reference_answer.clone();
    let mut all_yes = Vec::new();
    for case in pool.at("designs").list() {
        all_yes.push((String::from(case.at("id").text()), obj(vec![("accept", Value::Bool(true))])));
    }
    accepts.set("designs", Value::Obj(all_yes));
    let mut lazy_score = 0.0;
    for (who, g) in &grades {
        if who.as_str() == "lazy" {
            lazy_score = g.at("score").num();
        }
    }
    glog.note("fails every design", &fixed(lazy_score, 3));
    glog.note("passes every design", &fixed(grade(&accepts, &pool, &world, mats).at("score").num(), 3));

    let mut slowest: Option<(f64, String)> = None;
    let mut quickest: Option<f64> = None;
    for (k, v) in &swap {
        let minutes = v.at("minutes").num();
        quickest = match quickest {
            Some(q) if q <= minutes => Some(q),
            _ => Some(minutes),
        };
        if k.as_str() == "the whole board" {
            continue;
        }
        let better = match &slowest {
            Some((m, name)) => minutes > *m || (minutes == *m && k > name),
            None => true,
        };
        if better {
            slowest = Some((minutes, k.clone()));
        }
    }
    let Some((slow_min, slow_name)) = slowest else {
        return Err(String::from("no part that wears"));
    };
    let quick_min = match quickest {
        Some(q) => q,
        None => 0.0,
    };
    let board_min = sum_seconds(&plan.steps[..board_at + 1]) / 60.0;
    let caps_min = sum_seconds(&plan.steps[..caps_at + 1]) / 60.0;
    let mut common_tools: Vec<String> = Vec::new();
    for t in world.at("common_tools").list() {
        common_tools.push(String::from(t.text()));
    }
    let mut special = 0;
    for t in &plan.tools {
        if !common_tools.contains(t) {
            special += 1;
        }
    }
    let last_share = curve[curve.len() - 1].at("share").num();
    let figures = vec![
        figure_row("share of the mass out and clean, to a named stream, at the end of the teardown", f(last_share), share_bar.at("value").clone(), "share",
                   "at least", "E", &format!("stage 5, teardown check: materials file and the cord; the bar is {}", share_bar.at("source").text())),
        figure_row(&format!("minutes to swap the slowest part that wears ({}), with the bond test after", slow_name), f(slow_min), swap_bar.at("value").clone(),
                   "min", "at most", "?", &format!("stage 5, teardown check: the step table; {}", swap_bar.at("source").text())),
        figure_row("fasteners that can't be used again", i(sum_breaks(&plan.steps)), i(0), "pieces", "at most", "E", "stage 5, teardown check"),
        figure_row("tools that a workshop doesn't have", i(special), i(0), "tools", "at most", "E",
                   &format!("stage 5, teardown check: {}", plan.tools.join(", "))),
        figure_row("joints to break to free the board, other than its four wires", i(0), i(0), "joints", "at most", "E",
                   &format!("stage 5, teardown check: the board is out after {} min, five of them the wait", fixed(board_min, 1))),
        figure_row("joints to break to reach C1 to C4, other than their own leads", i(sum_breaks(&plan.steps[..caps_at])), i(0), "joints", "at most", "E",
                   &format!("stage 5, teardown check: C1 to C4 are out after {} min", fixed(caps_min, 1))),
        figure_row("mass out of the teardown against what stage 2 bought for one unit, as a share", f(gap.abs()), f(balance_bar), "share", "at most", "E",
                   bal.at("note").text()),
    ];
    let mut r = &grades[0].1;
    for (who, g) in &grades {
        if who.as_str() == "reference" {
            r = g;
        }
    }
    let mut all_hold = true;
    for fig in &figures {
        if !fig.at("holds").truth() {
            all_hold = false;
        }
    }
    let verdict = if all_hold && r.at("right").int() == r.at("faulty").int() && r.at("false_alarms").int() == 0 { "pass" } else { "fail" };
    let mut table = Vec::new();
    for (who, g) in &grades {
        let mut fields = Vec::new();
        for k in ["score", "catch", "craft", "right", "faulty", "false_alarms", "sound"] {
            fields.push((k, g.at(k).clone()));
        }
        if g.has("usd") {
            fields.push(("usd", g.at("usd").clone()));
            fields.push(("earlier_prompt", g.at("earlier_prompt").clone()));
        }
        table.push((who.clone(), obj(fields)));
    }
    let mut stream_rows = Vec::new();
    for (k, g) in &streams {
        stream_rows.push((k.as_str(), f(round_to(*g, 1))));
    }
    let mut crit_rows: Vec<(String, Value)> = Vec::new();
    for (stream, metals) in &crit {
        let mut fields = Vec::new();
        for (m, g) in metals {
            fields.push((m.as_str(), f(round_to(*g, 3))));
        }
        let key = match stream {
            Value::Null => String::from("null"),
            other => text_of(other),
        };
        crit_rows.push((key, obj(fields)));
    }
    let mut swap_rows = Vec::new();
    for (k, v) in &swap {
        swap_rows.push((k.clone(), v.clone()));
    }
    let says = format!(
        "The teardown: {} steps, {} min with the five-minute wait, {} of {} g out clean to a named stream. A part that wears is swapped in {} to {} min.",
        plan.steps.len(), fixed(plan.minutes, 1), percent(last_share, 1), fixed(total, 0), fixed(quick_min, 0), fixed(slow_min, 0));
    Ok(common::summary(ctx, st, verdict, f(round_to(r.at("score").num(), 4)), &["predict", "teardown", "world", "grade"], vec![
        ("grades", Value::Obj(table)), ("predictions", Value::List(registered)), ("coverage", common::coverage(&rows)),
        ("steps", Value::List(plan.steps.clone())), ("tools", texts(&plan.tools)), ("recovery", Value::List(curve)),
        ("streams", obj(stream_rows)), ("critical", Value::Obj(crit_rows)), ("swaps", Value::Obj(swap_rows)), ("balance", bal),
        ("pool", obj(vec![("faulty", r.at("faulty").clone()), ("sound", r.at("sound").clone()), ("file", s(&ctx.file("pools.teardown")))])),
        ("figures", Value::List(figures)), ("says", s(&says)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_kept() {
        assert!(matches!(add(&i(2), &i(3)), Value::Int(5)));
        assert!(matches!(add(&i(2), &f(0.5)), Value::Float(_)));
        assert!(matches!(rounded(&i(7), 4), Value::Int(7)));
    }

    #[test]
    fn whole_numbers() {
        assert!(whole_number(&s("8 pieces")) == Ok(8));
        assert!(whole_number(&i(10)) == Ok(10));
        assert!(whole_number(&s("eight")).is_err());
    }

    #[test]
    fn a_right_reason() {
        let case = obj(vec![("words", texts(&[String::from("glue"), String::from("adhesive")]))]);
        assert!(reasons_right(&case, &s("The lid is GLUED shut")));
        assert!(!reasons_right(&case, &s("too many screws")));
        assert!(!reasons_right(&case, &Value::Null));
    }
}
