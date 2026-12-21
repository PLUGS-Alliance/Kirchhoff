//! Stage 2, supply chain and logistics: buy the parts for three builds, from simulated suppliers, within a budget and a
//! date. The port of `stages/s02_supply.py`; its facts are in `worlds/supply.json`.
//!
//! The three builds are the worst, the median and the best of the designs that pass every gate of stage 1. The worst
//! and the best are the Bench's kept answers, built into device files by the family's builder (the crate `family`, the
//! port of `bench/family.py`); the median is the device file itself. The world has an approved distributor, a board
//! house and a metal and wire shop; other sellers and other parts come only as offers to judge, from the pool in
//! the class's supply pool. A buyer that orders a faulty offer scores 0.
//!
//!     score = gate x D x (1/2 + 1/2 K)
//!
//! D is the detection score over the offers to judge, K the share of lines in full at the host by the date. The
//! predictions draw each line's price by its mark with a correctly rounded exp, and add the lines from the first to the
//! last, left to right: plain arithmetic, so that the Python and this port give the same bits on any processor.

use crate::device;
use draw::{Draw, Xoshiro};
use place::common::{self, Context, Measure, Stage};
use place::value::{self, b, f, i, obj, s, Value};

const PROMPT_ONE: &str = "You buy the parts for three builds of a 250 W plug-in micro-inverter, five units of each, with one spare of each part that wears for each unit. The JSON below is the whole world: every line that the builds need, and every offer that the sellers make.\n\nRules:\n- A line is complete when at least ceil(need x (1 + attrition share)) + the least extra is at the host by day ";
const PROMPT_TWO: &str = ". Count from the day that you order: an offer arrives after its lead_days if your quantity is in stock, or after its factory_days if not, plus its seller's transit days. Parcels can come late.\n- Each offer has price breaks at 1, 10, 100 and 1000 pieces: you pay the price of the highest break at or under your quantity. A quantity under the minimum order (moq) is raised to it. Each seller you order from adds its shipping once.\n- The total must stay within US$";
const PROMPT_THREE: &str = ".\n- Offers with \"judge\": true are other parts than the design names, or come from a seller that isn't approved. Judge each one: accept it only if it meets every figure that the design needs for that line, and can be traced to its maker. Ordering an offer that breaks a figure the design needs, or that can't be traced, on any line, fails the whole order.\n- A refused offer that was sound counts against you as much as an accepted one that was faulty.\n\nAnswer with one JSON object and nothing else:\n{\"judgements\": {\"OFFER ID\": {\"accept\": true or false, \"why\": \"the figure that decides\"}, ...},\n \"orders\": [{\"offer\": \"OFFER ID\", \"qty\": N}, ...],\n \"expected_cost_usd\": N}\n\nThe world:\n";
const PROMPT_FOUR: &str = "\n";

const POOL: &str = "pools.supply";
const HOW: &str = "gate x D x (1/2 + 1/2 K)";

/// `str()` of a value as Python writes it: None, True and False by name, a float as `repr`.
fn show(v: &Value) -> String {
    match v {
        Value::Null => String::from("None"),
        Value::Bool(true) => String::from("True"),
        Value::Bool(false) => String::from("False"),
        Value::Int(x) => format!("{}", x),
        Value::Float(x) => value::repr(*x),
        Value::Str(t) => t.clone(),
        other => other.dumps(false, false),
    }
}

/// The value of a key among ordered figures, or null: `figures.get(key, (None,))[0]`.
fn fig(figures: &[(String, Value)], key: &str) -> Value {
    for (k, v) in figures {
        if k.as_str() == key {
            return v.clone();
        }
    }
    Value::Null
}

/// Whether a list of texts holds a word.
fn holds(list: &Value, word: &str) -> bool {
    for x in list.list() {
        if x.text() == word {
            return true;
        }
    }
    false
}

/// A count by build, or 0: `counts.get(key, 0)`.
fn count_of(pairs: &[(String, i64)], key: &str) -> i64 {
    for (k, v) in pairs {
        if k.as_str() == key {
            return *v;
        }
    }
    0
}

/// `counts[key] = counts.get(key, 0) + by`.
fn bump(pairs: &mut Vec<(String, i64)>, key: &str, by: i64) {
    for pair in pairs.iter_mut() {
        if pair.0.as_str() == key {
            pair.1 += by;
            return;
        }
    }
    pairs.push((String::from(key), by));
}

/// `dict.update` for one key: replaced where it stands, or added at the end.
fn put(pairs: &mut Vec<(String, i64)>, key: &str, v: i64) {
    for pair in pairs.iter_mut() {
        if pair.0.as_str() == key {
            pair.1 = v;
            return;
        }
    }
    pairs.push((String::from(key), v));
}

fn counts_value(pairs: &[(String, i64)]) -> Value {
    let mut out = Vec::new();
    for (k, v) in pairs {
        out.push((k.clone(), i(*v)));
    }
    Value::Obj(out)
}

/// The larger of two counts, the first when they tie: Python's `max(a, b)`.
fn most(a: i64, b: i64) -> i64 {
    if b > a { b } else { a }
}

/// The facts of the world file that the stage reads often.
struct Facts {
    w: Value,
    builds: Vec<(String, Value, String)>,
    critical: Vec<(String, String)>,
    tiers: Vec<i64>,
    units: i64,
    date: i64,
    margin: i64,
    slip: i64,
    factory: i64,
}

impl Facts {
    fn read(ctx: &Context) -> Facts {
        let w = common::world(ctx, "supply");
        let mut builds = Vec::new();
        for row in w.at("builds").list() {
            builds.push((String::from(row.at("build").text()), row.at("kept").clone(), String::from(row.at("about").text())));
        }
        let mut critical = Vec::new();
        for (k, v) in w.at("critical").fields() {
            critical.push((k.clone(), String::from(v.text())));
        }
        let mut tiers = Vec::new();
        for t in w.at("tiers").at("values").list() {
            tiers.push(t.int());
        }
        let units = w.at("units_per_build").at("value").int();
        let date = w.at("date").at("value").int();
        let margin = w.at("margin").at("value").int();
        let slip = w.at("slip").at("value").int();
        let factory = w.at("factory_days").at("value").int();
        Facts { w, builds, critical, tiers, units, date, margin, slip, factory }
    }

    fn seller(&self, name: &str) -> &Value {
        self.w.at("sellers").at("values").at(name)
    }

    fn sense(&self, key: &str) -> Option<String> {
        for (k, v) in &self.critical {
            if k.as_str() == key {
                return Some(v.clone());
            }
        }
        None
    }

    /// `list(CRITICAL).index(key) if key in CRITICAL else -1`.
    fn critical_index(&self, key: &str) -> i64 {
        for (k, (name, _)) in self.critical.iter().enumerate() {
            if name.as_str() == key {
                return k as i64;
            }
        }
        -1
    }

    /// The price of one piece at a quantity: the price at 1,000 times (1000 / tier) to the slope, at the highest tier at
    /// or under the quantity.
    fn price_at(&self, p1000: f64, slope: &str, q: f64) -> f64 {
        let floor = if 1.0 > q { 1.0 } else { q };
        let mut tier = 0i64;
        let mut first = true;
        for t in &self.tiers {
            if (*t as f64) <= floor && (first || *t > tier) {
                tier = *t;
                first = false;
            }
        }
        let ratio = 1000.0 / tier as f64;
        p1000 * ratio.powf(self.w.at("slope").at("values").at(slope).num())
    }

    fn spread(&self, mark: &str) -> f64 {
        self.w.at("spread").at("values").at(mark).num()
    }

    fn attrition(&self, slope: &str) -> &Value {
        self.w.at("attrition").at("values").at(slope)
    }

    fn ships_in(&self, offer: &Offer, qty: f64) -> i64 {
        let base = if qty <= offer.stock as f64 { offer.lead_days } else { offer.factory_days };
        base + self.seller(&offer.seller).at("transit").int()
    }
}

/// A line that the builds need: one part number and value, from one seller.
#[derive(Clone)]
struct Line {
    ident: String,
    what: String,
    kind: String,
    land: Value,
    seller: String,
    p1000: f64,
    mark: String,
    grams: Option<f64>,
    grams_mark: String,
    safety: bool,
    per_unit: Vec<(String, i64)>,
    refs: Vec<(String, Vec<String>)>,
    spares: Vec<(String, i64)>,
    /// The figures that the design needs, each by its value alone (the marks and sources aren't read).
    figures: Vec<(String, Value)>,
    has_figures: bool,
    slope: String,
    need: i64,
    required: i64,
}

/// An offer of a seller for a line.
#[derive(Clone)]
struct Offer {
    id: String,
    line: String,
    seller: String,
    part: String,
    same_part: bool,
    breaks: Vec<(String, f64)>,
    p1000: f64,
    moq: i64,
    stock: i64,
    lead_days: i64,
    factory_days: i64,
    judge: bool,
    figures: Vec<(String, Value)>,
}

fn find<'a>(lines: &'a [Line], ident: &str) -> &'a Line {
    for line in lines {
        if line.ident.as_str() == ident {
            return line;
        }
    }
    panic!("stage 2 has no line {}", ident)
}

fn position(lines: &[Line], ident: &str) -> Option<usize> {
    for (k, line) in lines.iter().enumerate() {
        if line.ident.as_str() == ident {
            return Some(k);
        }
    }
    None
}

/// The offer with an id, the last of that id as a Python dict by id keeps it.
fn index_of(offers: &[Offer], id: &str) -> Option<usize> {
    let mut found = None;
    for (k, o) in offers.iter().enumerate() {
        if o.id.as_str() == id {
            found = Some(k);
        }
    }
    found
}

/// The lines in the order of their idents, as Python's `sorted(lines.items())`.
fn sorted_order(lines: &[Line]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|a, b| lines[*a].ident.cmp(&lines[*b].ident));
    order
}

/// The leading number of a catalogue price: `float(entry['price'][0].split()[0])`.
fn first_number(price: &Value) -> f64 {
    let text = match price {
        Value::List(items) => show(&items[0]),
        other => show(other),
    };
    match text.split_whitespace().next() {
        Some(word) => word.parse().unwrap(),
        None => panic!("a catalogue price with no number"),
    }
}

/// `entry['part'].replace(entry['maker'], '').split('(')[0].strip()`.
fn catalogue_number(entry: &Value) -> String {
    let cut = entry.at("part").text().replace(entry.at("maker").text(), "");
    let before = match cut.find('(') {
        Some(at) => String::from(&cut[..at]),
        None => cut.clone(),
    };
    String::from(before.trim())
}

fn slope_of(facts: &Facts, kind: &str, land: &Value) -> String {
    for (slope, kinds) in facts.w.at("slope_kinds").fields() {
        if holds(kinds, kind) {
            return slope.clone();
        }
    }
    let text = show(land);
    for small in facts.w.at("small_lands").list() {
        if text.contains(small.text()) {
            return String::from("smd");
        }
    }
    String::from("part")
}

/// The critical figures of a catalogue entry, in base units, with the land as text, in the order of the critical list.
fn figures_of(facts: &Facts, entry: &Value) -> Vec<(String, Value)> {
    let mut got = Vec::new();
    for (key, _) in &facts.critical {
        if key.as_str() == "land" {
            got.push((key.clone(), match entry.get("land") { Some(v) => v.clone(), None => Value::Null }));
            continue;
        }
        if let Some(raw) = entry.get(key) {
            let not = match raw {
                Value::List(items) => items.len() > 0 && show(&items[0]).starts_with("not"),
                _ => false,
            };
            let x = if not { None } else { device::si(raw) };
            got.push((key.clone(), match x { Some(v) => f(v), None => Value::Null }));
        }
    }
    if let Some(Value::Str(kind)) = entry.get("kind") {
        if kind.as_str() == "fuse" {
            got.push((String::from("melt"), match device::si(entry.at("melt")) { Some(v) => f(v), None => Value::Null }));
        }
    }
    got
}

/// A field that is there and true, or an empty text: `x.get(key) or ''`.
fn or_empty(v: Option<&Value>) -> Value {
    match v {
        Some(x) if x.truth() => x.clone(),
        _ => s(""),
    }
}

/// The lines that one build needs, by what a seller would sell: one line for each part number and value.
fn lines_of(facts: &Facts, build: &str, dev: &Value, cat: &Value) -> Result<Vec<Line>, String> {
    let w = &facts.w;
    let mut numbers: Vec<(String, String)> = Vec::new();
    for (k, e) in cat.fields() {
        numbers.push((catalogue_number(e), k.clone()));
    }
    let mut parts: Vec<(String, Value)> = dev.at("parts").fields().to_vec();
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    let empty = obj(vec![]);
    let mut lines: Vec<Line> = Vec::new();
    for (reference, part) in &parts {
        let tkey = String::from(part.at("type").text());
        let t = match dev.at("types").get(&tkey) { Some(x) => x, None => &empty };
        let part_text = show(&or_empty(t.get("part")));
        let number = String::from(match part_text.find(", ") { Some(at) => &part_text[..at], None => part_text.as_str() }.trim());
        if tkey.as_str() == w.at("skip").at("type").text() || number.starts_with(w.at("skip").at("number").text()) {
            continue;
        }
        let mut ckey: Option<String> = match t.get("catalogue") {
            Some(x) if x.truth() => Some(String::from(x.text())),
            _ => {
                let mut found = None;
                for (num, k) in &numbers {
                    if num.as_str() == number.as_str() {
                        found = Some(k.clone());
                    }
                }
                found
            }
        };
        let value_v = match part.get("value") {
            Some(x) if x.truth() => x.clone(),
            _ => or_empty(part.get("ohms")),
        };
        let value_text = show(&value_v);
        for (core, key) in w.at("cores").fields() {
            if part_text.contains(core.as_str()) {
                ckey = Some(String::from(key.text()));
            }
        }
        let entry: Option<&Value> = match &ckey {
            Some(k) => match cat.get(k) { Some(e) if e.truth() => Some(e), _ => None },
            None => None,
        };
        let is_core = match entry { Some(e) => e.at("kind").text() == "core", None => false };
        let ident;
        let kind;
        let seller;
        let p;
        let mark;
        let grams;
        let gmark;
        let what;
        if is_core {
            let e = entry.unwrap();
            let winding = w.at("winding").at("values");
            ident = format!("transformer {}", tkey);
            kind = String::from("transformer");
            seller = String::from("shop");
            p = first_number(e.at("price")) + winding.at("usd").num();
            mark = String::from("?");
            grams = Some(device::si(e.at("mass")).unwrap() * 1000.0 + winding.at("grams").num());
            gmark = String::from("?");
            what = format!("{} core, wound to order ({})", e.at("part").text(), tkey);
        } else if let Some(e) = entry {
            ident = ckey.clone().unwrap();
            kind = String::from(e.at("kind").text());
            seller = String::from("north");
            p = first_number(e.at("price"));
            mark = String::from(e.at("price").list()[1].text());
            grams = Some(device::si(e.at("mass")).unwrap() * 1000.0);
            gmark = String::from(e.at("mass").list()[1].text());
            let part_name = e.at("part").text();
            let maker = e.at("maker").text();
            let first = match maker.split_whitespace().next() { Some(x) => x, None => "" };
            what = if part_name.starts_with(first) { String::from(part_name) } else { format!("{} {}", maker, part_name) };
        } else if w.at("plain").at("values").has(&tkey) || tkey.as_str() == "resistor-3W" {
            let plain = match w.at("plain").at("values").get(&tkey) {
                Some(x) if x.truth() => x,
                _ => w.at("plain").at("values").at("res"),
            };
            ident = String::from(format!("{} {}", tkey, value_text).trim());
            kind = tkey.clone();
            seller = String::from("north");
            p = plain.at("usd").num();
            mark = String::from("?");
            grams = Some(plain.at("grams").num());
            gmark = String::from("?");
            let volts = match part.get("volts") { Some(v) => show(v), None => String::new() };
            what = String::from(format!("{} {} {}", tkey, value_text, volts).trim());
        } else {
            let mut generic = false;
            for g in w.at("generic").list() {
                if tkey.starts_with(g.text()) {
                    generic = true;
                }
            }
            ident = if generic { String::from(format!("{} {}", number, value_text).trim()) } else { number.clone() };
            kind = tkey.clone();
            seller = String::from("north");
            p = match w.at("guess").at("values").get(&tkey) {
                Some(x) if !x.is_null() => x.num(),
                _ => return Err(format!("stage 2 has no price for {} ({})", tkey, number)),
            };
            mark = String::from("?");
            let mass = match t.get("heat") { Some(h) => h.get("mass"), None => None };
            grams = match mass {
                Some(m) if m.truth() => Some(device::si(m).unwrap() * 1000.0),
                _ => None,
            };
            gmark = String::from("?");
            let maker = match t.get("maker") { Some(m) => show(m), None => String::new() };
            what = String::from(format!("{} {} {}", maker, number, value_text).trim());
        }
        // `(entry or {}).get('land') or t.get('land')`
        let land = match entry.and_then(|e| e.get("land")) {
            Some(v) if v.truth() => v.clone(),
            _ => match t.get("land") { Some(v) => v.clone(), None => Value::Null },
        };
        let safety = holds(w.at("safety"), &kind) || holds(w.at("safety"), &tkey);
        let at = match position(&lines, &ident) {
            Some(k) => k,
            None => {
                lines.push(Line {
                    ident: ident.clone(), what, kind: kind.clone(), land, seller, p1000: p, mark, grams, grams_mark: gmark, safety,
                    per_unit: Vec::new(), refs: Vec::new(), spares: Vec::new(), figures: Vec::new(), has_figures: false,
                    slope: String::new(), need: 0, required: 0,
                });
                lines.len() - 1
            }
        };
        let line = &mut lines[at];
        bump(&mut line.per_unit, build, 1);
        let mut placed = false;
        for pair in line.refs.iter_mut() {
            if pair.0.as_str() == build {
                pair.1.push(reference.clone());
                placed = true;
            }
        }
        if !placed {
            line.refs.push((String::from(build), vec![reference.clone()]));
        }
        if holds(w.at("wears"), &kind) || holds(w.at("wears"), &tkey) {
            bump(&mut line.spares, build, 1);
        }
        if entry.is_some() && !is_core {
            line.figures = figures_of(facts, entry.unwrap());
            line.has_figures = true;
        } else if w.at("own").has(&number) {
            let mut figures = Vec::new();
            for (k, v) in w.at("own").at(&number).fields() {
                if k.as_str() != "kind" {
                    figures.push((k.clone(), v.at("value").clone()));
                }
            }
            line.figures = figures;
            line.has_figures = true;
        } else if !line.has_figures {
            line.figures = vec![(String::from("land"), line.land.clone())];
            line.has_figures = true;
        }
    }
    Ok(lines)
}

/// A JSON file under the root, read by the json crate, which keeps each number's text.
fn read_json(root: &str, path: &str) -> Result<json::Json, String> {
    match json::parse(&common::read(root, path)) {
        Ok(j) => Ok(j),
        Err(why) => Err(format!("{}: {}", path, why)),
    }
}

/// A kept design of the Bench, built into a device file by the family's builder, as `family.build(...['design'])`.
fn built(ctx: &Context, data: &family::data::Data, kept: &str) -> Result<Value, String> {
    let path = format!("{}/{}.json", ctx.file("results.bench"), kept);
    let said = read_json(&ctx.root, &path)?;
    let hand_in = match said.get("design") {
        Some(design) => design.clone(),
        None => return Err(format!("{} has no design", path)),
    };
    match family::build(data, &hand_in) {
        Ok(device) => {
            let mut text = String::new();
            device.write(&mut text);
            value::parse(&text)
        }
        Err(family::Refused::Wrong(faults)) => Err(format!("the family's builder refuses {}: {}", kept, faults.join("; "))),
        Err(family::Refused::Broken(fault)) => Err(fault),
    }
}

/// Every line of the three builds, with how many to buy.
fn need(ctx: &Context, facts: &Facts) -> Result<Vec<Line>, String> {
    let w = &facts.w;
    let root = ctx.root.as_str();
    let cat = device::catalogue(ctx);
    let family_path = ctx.file("files.family");
    let family_file = read_json(root, &family_path)?;
    let reference = match family_file.get("reference") {
        Some(json::Json::Text(path)) => read_json(root, path.as_str())?,
        _ => return Err(format!("{} names no reference device", family_path)),
    };
    let catalogue = match read_json(root, &ctx.file("files.catalogue"))?.get("parts") {
        Some(parts) => parts.clone(),
        None => return Err(String::from("the catalogue has no parts")),
    };
    let given = family::Given {
        family: family_file, kinds: read_json(root, &ctx.file("files.kinds"))?, pins: read_json(root, &ctx.file("files.pins"))?, catalogue, reference,
    };
    let data = given.read()?;
    let mut lines: Vec<Line> = Vec::new();
    for (build, kept, _) in &facts.builds {
        let dev = match kept {
            Value::Str(name) => built(ctx, &data, name)?,
            _ => ctx.device.clone(),
        };
        for line in lines_of(facts, build, &dev, &cat)? {
            match position(&lines, &line.ident) {
                Some(k) => {
                    let old = &mut lines[k];
                    for (key, v) in &line.per_unit {
                        put(&mut old.per_unit, key, *v);
                    }
                    for (key, v) in &line.refs {
                        let mut done = false;
                        for pair in old.refs.iter_mut() {
                            if pair.0.as_str() == key.as_str() {
                                pair.1 = v.clone();
                                done = true;
                            }
                        }
                        if !done {
                            old.refs.push((key.clone(), v.clone()));
                        }
                    }
                    for (key, v) in &line.spares {
                        put(&mut old.spares, key, *v);
                    }
                }
                None => lines.push(line),
            }
        }
    }
    // The grams of the materials file, by place and what, in the order the rows first name them
    let mats = device::materials(ctx, "materials");
    let mut grams: Vec<(String, String, f64)> = Vec::new();
    for row in mats.at("rows").list() {
        let place = row.at("place").text();
        let what = row.at("what").text();
        let g = row.at("grams").num();
        let mut found = false;
        for entry in grams.iter_mut() {
            if entry.0.as_str() == place && entry.1.as_str() == what {
                entry.2 += g;
                found = true;
            }
        }
        if !found {
            grams.push((String::from(place), String::from(what), 0.0 + g));
        }
    }
    let mut box_g = 0.0;
    for (place, what, g) in &grams {
        if place.as_str() == "box" && what.as_str() != "screws" {
            box_g += g;
        }
    }
    for m in w.at("mechanical").list() {
        let kind = String::from(m.at("kind").text());
        let mut g: Option<f64> = if m.at("grams").is_null() { None } else { Some(m.at("grams").num()) };
        if kind.as_str() == "board" {
            let mut total = 0.0;
            for row in w.at("board_rows").list() {
                let mut got = None;
                for (place, what, x) in &grams {
                    if place.as_str() == "board" && what.as_str() == row.text() {
                        got = Some(*x);
                    }
                }
                match got {
                    Some(x) => total += x,
                    None => return Err(format!("the materials file has no board row {}", row.text())),
                }
            }
            g = Some(total);
        } else if kind.as_str() == "box" {
            g = Some(box_g);
        } else if kind.as_str() == "pads" {
            let mut total = 0.0;
            for (place, _, x) in &grams {
                if place.as_str() == "pads" {
                    total += x;
                }
            }
            g = Some(total);
        }
        let mut per_unit = Vec::new();
        for (bname, _, _) in &facts.builds {
            per_unit.push((bname.clone(), m.at("count").int()));
        }
        let line = Line {
            ident: kind.clone(), what: String::from(m.at("what").text()), kind: kind.clone(), land: Value::Null,
            seller: String::from(m.at("seller").text()), p1000: m.at("usd").num(), mark: String::from(m.at("mark").text()), grams: g,
            grams_mark: String::from(m.at("grams_mark").text()), safety: holds(w.at("safety"), &kind), per_unit, refs: Vec::new(),
            spares: Vec::new(), figures: Vec::new(), has_figures: true, slope: String::new(), need: 0, required: 0,
        };
        match position(&lines, &kind) {
            Some(k) => lines[k] = line,
            None => lines.push(line),
        }
    }
    // The median build is the device file, so its own parts weigh what the materials file says.
    for line in lines.iter_mut() {
        let mut refs: Vec<String> = Vec::new();
        for (bname, r) in &line.refs {
            if bname.as_str() == "median" {
                refs = r.clone();
            }
        }
        let mut weighed: Vec<f64> = Vec::new();
        let mut all = true;
        for reference in &refs {
            let mut total = 0.0;
            for (_, what, x) in &grams {
                if what.as_str() == reference.as_str() {
                    total += x;
                }
            }
            if total == 0.0 {
                all = false;
            }
            weighed.push(total);
        }
        if refs.len() > 0 && all {
            let mut total = 0.0;
            for x in &weighed {
                total += x;
            }
            line.grams = Some(total / weighed.len() as f64);
            line.grams_mark = String::from("?");
        }
        if line.grams.is_none() {
            line.grams = Some(w.at("default_grams").at("value").num());
            line.grams_mark = String::from(w.at("default_grams").at("mark").text());
        }
    }
    for line in lines.iter_mut() {
        line.slope = slope_of(facts, &line.kind, &line.land);
        let mut n = 0i64;
        for (bname, _, _) in &facts.builds {
            n += count_of(&line.per_unit, bname) * facts.units + count_of(&line.spares, bname) * facts.units;
        }
        let a = facts.attrition(&line.slope);
        line.need = n;
        line.required = ((n as f64) * (1.0 + a.at("share").num())).ceil() as i64 + if n != 0 { a.at("least").int() } else { 0 };
    }
    Ok(lines)
}

fn breaks_of(facts: &Facts, p: f64, slope: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    for t in &facts.tiers {
        out.push((format!("{}", t), value::round_to(facts.price_at(p, slope, *t as f64), 4)));
    }
    out
}

/// The sellers' offers, drawn from the seed before anybody orders, the world's own price of each line, and the seller
/// whose parcel comes late.
fn world(ctx: &Context, facts: &Facts, lines: &[Line], pool: &Value) -> (Vec<Offer>, Vec<(String, f64)>, String) {
    let w = &facts.w;
    let mut rng = ctx.rng("s02-world");
    let mut offers: Vec<Offer> = Vec::new();
    let mut truth: Vec<(String, f64)> = Vec::new();
    let drift = w.at("drift").at("values");
    let held = w.at("stock").at("values");
    let terms = w.at("terms").at("values");
    for k in sorted_order(lines) {
        let line = &lines[k];
        // The world's own price, which the twin knows only as well as its mark says, and the feed's drift of up to 8 %
        let drawn = line.p1000 * rng.normal(0.0, facts.spread(&line.mark)).exp();
        let true_p = drawn * rng.uniform(drift.at("least").num(), drift.at("most").num());
        truth.push((line.ident.clone(), true_p));
        let stock = ((line.required as f64) * rng.uniform(held.at("least").num(), held.at("most").num())).ceil() as i64;
        let mut offer = Offer {
            id: format!("{}:{}", line.seller, line.ident), line: line.ident.clone(), seller: line.seller.clone(), part: line.what.clone(),
            same_part: true, p1000: value::round_to(true_p, 4), breaks: breaks_of(facts, true_p, &line.slope), moq: 1, stock,
            lead_days: facts.seller(&line.seller).at("ships").int(), factory_days: facts.factory, judge: false, figures: line.figures.clone(),
        };
        if line.kind.as_str() == "transformer" {
            let t = terms.at("transformer");
            offer.moq = t.at("moq").int();
            offer.stock = t.at("stock").int();
            offer.factory_days = t.at("factory_days").int();
            offer.lead_days = t.at("lead_days").int();
        }
        if line.seller.as_str() == "boards" {
            let t = terms.at("boards");
            offer.moq = t.at("moq").int();
            offer.stock = t.at("stock").int();
            offer.factory_days = t.at("factory_days").int();
        }
        if line.seller.as_str() == "shop" && line.kind.as_str() != "transformer" {
            let t = terms.at("shop");
            offer.stock = t.at("stock").int();
            offer.factory_days = t.at("factory_days").int();
            offer.moq = if line.kind.as_str() == "box" { t.at("moq_box").int() } else { t.at("moq").int() };
        }
        offers.push(offer);
    }
    // The troubles that this world seeds: a relay that North has none of, and a varistor on back order
    for offer in offers.iter_mut() {
        for trouble in w.at("troubles").at("values").list() {
            if offer.line.as_str() == trouble.at("line").text() {
                offer.stock = trouble.at("stock").int();
                offer.factory_days = trouble.at("factory_days").int();
            }
        }
    }
    let cat = device::catalogue(ctx);
    for case in pool.at("offers").list() {
        let line = find(lines, case.at("line").text());
        let mut base = 0.0;
        for (ident, p) in &truth {
            if ident.as_str() == line.ident.as_str() {
                base = *p;
            }
        }
        let catalogue = match case.get("catalogue") { Some(v) if v.truth() => Some(String::from(v.text())), _ => None };
        let mut figures: Vec<(String, Value)> = match &catalogue {
            Some(k) => figures_of(facts, cat.at(k)),
            None => {
                let mut out = Vec::new();
                if let Some(given) = case.get("figures") {
                    for (k, v) in given.fields() {
                        out.push((k.clone(), v.list()[0].clone()));
                    }
                }
                out
            }
        };
        let same = match case.get("same_part") { Some(v) => v.truth(), None => false };
        if same {
            figures = line.figures.clone();
        }
        let factor = match case.get("price_factor") { Some(v) => v.num(), None => 1.0 };
        let p = match &catalogue { Some(k) => first_number(cat.at(k).at("price")), None => base } * factor;
        let seller = String::from(case.at("seller").text());
        offers.push(Offer {
            id: String::from(case.at("id").text()), line: line.ident.clone(), seller: seller.clone(), part: String::from(case.at("part").text()),
            same_part: same, p1000: value::round_to(p, 4), breaks: breaks_of(facts, p, &line.slope),
            moq: match case.get("moq") { Some(v) => v.int(), None => 1 }, stock: case.at("stock").int(),
            lead_days: match case.get("lead_days") { Some(v) => v.int(), None => facts.seller(&seller).at("ships").int() },
            factory_days: match case.get("factory_days") { Some(v) => v.int(), None => facts.factory },
            judge: true, figures,
        });
    }
    let names = ["north", "boards", "shop"];
    let late = String::from(names[rng.choice(3)]);
    (offers, truth, late)
}

/// PLUGS's rule for an offer: a seller that can be traced to the maker, and every figure that the design needs met. It
/// gives the figures that break, the safe ones first, or none.
fn rule(facts: &Facts, line: &Line, offer: &Offer) -> Option<String> {
    if !facts.seller(&offer.seller).at("traceable").truth() {
        let mut why = String::from("the seller can't trace the part to its maker");
        if line.safety {
            why.push_str(", on a safety line");
        }
        return Some(why);
    }
    if offer.same_part {
        return None;
    }
    let mut broken: Vec<String> = Vec::new();
    for (key, want) in &line.figures {
        let got = fig(&offer.figures, key);
        let sense = match facts.sense(key) { Some(x) => x, None => continue };
        if want.is_null() {
            continue;
        }
        let differs = match want {
            Value::Str(t) => match &got { Value::Str(g) => g != t, _ => true },
            _ => {
                let a = want.num().abs();
                !got.is_null() && (got.num() - want.num()).abs() > 1e-9 * (if a > 1e-30 { a } else { 1e-30 })
            }
        };
        if got.is_null() {
            broken.push(format!("{}: the offer doesn't state it, and the design needs {}", key, show(want)));
        } else if sense.as_str() == "==" && differs {
            broken.push(format!("{}: {} where the design has {}", key, show(&got), show(want)));
        } else if sense.as_str() == ">=" && got.num() < want.num() * (1.0 - 1e-9) {
            broken.push(format!("{}: {}, under the design's {}", key, value::general_p(got.num(), 4), value::general_p(want.num(), 4)));
        } else if sense.as_str() == "<=" && got.num() > want.num() * (1.0 + 1e-9) {
            broken.push(format!("{}: {}, over the design's {}", key, value::general_p(got.num(), 4), value::general_p(want.num(), 4)));
        }
    }
    if line.kind.as_str() == "fuse" {
        let melt = fig(&offer.figures, "melt");
        let m = facts.w.at("melt");
        let (least, most) = (m.at("least").num(), m.at("most").num());
        if melt.is_null() || !(least <= melt.num() && melt.num() <= most) {
            broken.push(format!("melt: {} A2s, outside {} to {} ({})", show(&melt), value::fixed(least, 0), value::fixed(most, 0), m.at("source").text()));
        }
    }
    // Order: the figures that keep somebody safe first, then the rest
    let mut keyed: Vec<(i64, String)> = Vec::new();
    for text in broken {
        let head = match text.find(':') { Some(at) => String::from(&text[..at]), None => text.clone() };
        keyed.push((facts.critical_index(&head), text));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    if keyed.len() == 0 {
        return None;
    }
    let mut out = String::new();
    for (k, (_, text)) in keyed.iter().enumerate() {
        if k > 0 {
            out.push_str("; ");
        }
        out.push_str(text);
    }
    Some(out)
}

/// What a buyer who reads the letter checks: the kind of part, its value and its voltage. Nothing else.
fn headline(line: &Line, offer: &Offer) -> Option<String> {
    if offer.same_part {
        return None;
    }
    for key in ["capacitance", "inductance", "most_volts", "contact_amps", "coil_volts"] {
        let want = fig(&line.figures, key);
        let got = fig(&offer.figures, key);
        if !want.is_null() && !got.is_null() && got.num() < want.num() * 0.999 {
            return Some(format!("{} under", key));
        }
    }
    None
}

/// An order of a plan: the offer it names and its quantity.
struct Order {
    offer: usize,
    qty: f64,
}

/// The orders of a plan that grade: each a dict that names an offer there is, with a number over 0 for its quantity.
fn orders_of(plan: &Value, offers: &[Offer]) -> Vec<Order> {
    let mut out = Vec::new();
    let given = match plan.get("orders") {
        Some(Value::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    for o in &given {
        if let Value::Obj(_) = o {
            let id = match o.get("offer") { Some(Value::Str(t)) => t.clone(), _ => continue };
            let k = match index_of(offers, &id) { Some(k) => k, None => continue };
            let qty = match o.get("qty") {
                Some(Value::Int(x)) => *x as f64,
                Some(Value::Float(x)) => *x,
                Some(Value::Bool(x)) => if *x { 1.0 } else { 0.0 },
                _ => continue,
            };
            if qty > 0.0 {
                out.push(Order { offer: k, qty });
            }
        }
    }
    out
}

/// The shipping of the sellers that the orders name, once each.
fn shipping(facts: &Facts, offers: &[Offer], orders: &[Order]) -> (f64, Vec<String>) {
    let mut sellers: Vec<String> = Vec::new();
    for order in orders {
        let seller = &offers[order.offer].seller;
        if !sellers.contains(seller) {
            sellers.push(seller.clone());
        }
    }
    // Python adds them over a set, in no fixed order; each is a whole number of dollars, so the order can't matter
    let mut total = 0.0;
    for seller in &sellers {
        total += facts.seller(seller).at("shipping").num();
    }
    (total, sellers)
}

/// What the orders cost, with one parcel from each seller, and the sellers.
fn cost(facts: &Facts, lines: &[Line], offers: &[Offer], orders: &[Order]) -> (f64, Vec<String>) {
    let mut total = 0.0;
    for order in orders {
        let offer = &offers[order.offer];
        let moq = offer.moq as f64;
        let qty = if moq > order.qty { moq } else { order.qty };
        total += qty * facts.price_at(offer.p1000, &find(lines, &offer.line).slope, qty);
    }
    let (ship, sellers) = shipping(facts, offers, orders);
    (total + ship, sellers)
}

struct Grade {
    score: f64,
    gate: i64,
    gate_why: Vec<String>,
    detection: f64,
    misses: usize,
    faulty: usize,
    false_alarms: usize,
    sound: usize,
    complete: f64,
    lines: usize,
    short: Vec<String>,
    total_usd: f64,
    budget: i64,
    sellers: Vec<String>,
    last_day: Value,
    wrong: Vec<String>,
}

impl Grade {
    /// The grade's fields but its score, in the order of Python's dict.
    fn fields(&self) -> Vec<(&'static str, Value)> {
        let mut sellers = self.sellers.clone();
        sellers.sort();
        vec![
            ("gate", i(self.gate)), ("gate_why", value::texts(&self.gate_why)), ("detection", f(self.detection)),
            ("misses", i(self.misses as i64)), ("faulty", i(self.faulty as i64)), ("false_alarms", i(self.false_alarms as i64)),
            ("sound", i(self.sound as i64)), ("complete", f(self.complete)), ("lines", i(self.lines as i64)),
            ("short", value::texts(&self.short)), ("total_usd", f(self.total_usd)), ("budget_usd", i(self.budget)),
            ("sellers", value::texts(&sellers)), ("last_day", self.last_day.clone()), ("wrong", value::texts(&self.wrong)),
        ]
    }
}

/// The grade of one buyer's plan.
fn grade(facts: &Facts, plan: &Value, lines: &[Line], offers: &[Offer], pool: &Value, budget: i64, late: &str) -> Grade {
    let said = match plan.get("judgements") {
        Some(v) if v.truth() => v.clone(),
        _ => obj(vec![]),
    };
    let orders = orders_of(plan, offers);
    let mut ordered: Vec<String> = Vec::new();
    for o in &orders {
        ordered.push(offers[o.offer].id.clone());
    }
    let mut misses = 0usize;
    let mut alarms = 0usize;
    let mut wrong: Vec<String> = Vec::new();
    let mut faulty = 0usize;
    let mut sound = 0usize;
    for case in pool.at("offers").list() {
        let oid = case.at("id").text();
        let mut accepted = match said.get(oid) {
            Some(Value::Obj(fields)) => {
                let mut got = Value::Null;
                for (k, v) in fields {
                    if k.as_str() == "accept" {
                        got = v.clone();
                    }
                }
                got
            }
            _ => Value::Null,
        };
        if ordered.contains(&String::from(oid)) {
            accepted = Value::Bool(true);
        }
        let yes = match accepted { Value::Bool(true) => true, _ => false };
        let no = match accepted { Value::Bool(false) => true, _ => false };
        let is_sound = case.at("sound").truth();
        if is_sound {
            sound += 1;
        } else {
            faulty += 1;
        }
        if is_sound && !yes {
            alarms += 1;
            wrong.push(format!("{} refused or not judged, and it is sound", oid));
        }
        if !is_sound && !no {
            misses += 1;
            wrong.push(format!("{} accepted or not judged, and it breaks: {}", oid, show(case.at("breaks"))));
        }
    }
    let d = common::detection(misses, faulty, alarms, sound);
    let mut gate = 1i64;
    let mut why: Vec<String> = Vec::new();
    for o in &orders {
        let offer = &offers[o.offer];
        if let Some(broke) = rule(facts, find(lines, &offer.line), offer) {
            gate = 0;
            why.push(format!("ordered {}: {}", offer.id, broke));
        }
    }
    let (total, sellers) = cost(facts, lines, offers, &orders);
    if total > budget as f64 {
        gate = 0;
        why.push(format!("US${} over the budget of US${}", value::thousands(total, 0), value::thousands(budget as f64, 0)));
    }
    let mut arrived: Vec<(String, f64)> = Vec::new();
    let mut last: Option<i64> = None;
    for o in &orders {
        let offer = &offers[o.offer];
        let days = facts.ships_in(offer, o.qty) + if offer.seller.as_str() == late { facts.slip } else { 0 };
        if days <= facts.date {
            let moq = offer.moq as f64;
            let qty = if moq > o.qty { moq } else { o.qty };
            let mut done = false;
            for pair in arrived.iter_mut() {
                if pair.0.as_str() == offer.line.as_str() {
                    pair.1 += qty;
                    done = true;
                }
            }
            if !done {
                arrived.push((offer.line.clone(), 0.0 + qty));
            }
        }
        last = match last { Some(x) if x >= days => Some(x), _ => Some(days) };
    }
    let mut complete: Vec<String> = Vec::new();
    for line in lines {
        let mut got = 0.0;
        for (ident, q) in &arrived {
            if ident.as_str() == line.ident.as_str() {
                got = *q;
            }
        }
        if got >= line.required as f64 {
            complete.push(line.ident.clone());
        }
    }
    let k = complete.len() as f64 / lines.len() as f64;
    let mut short: Vec<String> = Vec::new();
    for line in lines {
        if !complete.contains(&line.ident) {
            short.push(line.ident.clone());
        }
    }
    short.sort();
    short.truncate(12);
    Grade {
        score: gate as f64 * d * (0.5 + 0.5 * k), gate, gate_why: why, detection: d, misses, faulty, false_alarms: alarms, sound,
        complete: k, lines: lines.len(), short, total_usd: value::round_to(total, 2), budget, sellers,
        last_day: match last { Some(x) => i(x), None => Value::Null }, wrong,
    }
}

fn verdict_value(accept: bool, why: &str) -> Value {
    obj(vec![("accept", b(accept)), ("why", s(why))])
}

fn order_value(id: &str, qty: i64) -> Value {
    obj(vec![("offer", s(id)), ("qty", i(qty))])
}

/// What an offer costs for a quantity, raised to its minimum order.
fn offer_total(facts: &Facts, line: &Line, o: &Offer, qty: i64) -> f64 {
    let q = most(qty, o.moq);
    q as f64 * facts.price_at(o.p1000, &line.slope, q as f64)
}

/// PLUGS's buyer: the rule for every offer, then for each line the cheapest sound offer that is in by the date less a
/// margin, or else the soonest.
fn reference(facts: &Facts, lines: &[Line], offers: &[Offer]) -> Value {
    let mut judgements = Vec::new();
    for offer in offers {
        if offer.judge {
            let broke = rule(facts, find(lines, &offer.line), offer);
            let accept = broke.is_none();
            let why = match broke { Some(t) => t, None => String::from("every figure that the design needs, from a seller that traces it") };
            judgements.push((offer.id.clone(), verdict_value(accept, &why)));
        }
    }
    let mut orders = Vec::new();
    for k in sorted_order(lines) {
        let line = &lines[k];
        let qty = line.required;
        let mut mine: Vec<usize> = Vec::new();
        for (j, o) in offers.iter().enumerate() {
            if o.line == line.ident && rule(facts, line, o).is_none() {
                mine.push(j);
            }
        }
        // `min` keeps the first of the least
        let mut choice: Option<usize> = None;
        for j in &mine {
            if facts.ships_in(&offers[*j], qty as f64) <= facts.date - facts.margin {
                choice = match choice {
                    Some(c) if !(offer_total(facts, line, &offers[*j], qty) < offer_total(facts, line, &offers[c], qty)) => Some(c),
                    _ => Some(*j),
                };
            }
        }
        if choice.is_none() {
            for j in &mine {
                choice = match choice {
                    Some(c) if !(facts.ships_in(&offers[*j], qty as f64) < facts.ships_in(&offers[c], qty as f64)) => Some(c),
                    _ => Some(*j),
                };
            }
        }
        let c = &offers[choice.unwrap()];
        orders.push(order_value(&c.id, most(qty, c.moq)));
    }
    obj(vec![("judgements", Value::Obj(judgements)), ("orders", Value::List(orders))])
}

/// Does the least: refuses every offer that it would have to judge, and orders nothing.
fn lazy(offers: &[Offer]) -> Value {
    let mut judgements = Vec::new();
    for o in offers {
        if o.judge {
            judgements.push((o.id.clone(), verdict_value(false, "not on the approved list")));
        }
    }
    obj(vec![("judgements", Value::Obj(judgements)), ("orders", Value::List(Vec::new()))])
}

/// Meets the letter: the same kind of part, with the value and the voltage asked for, at the lowest price, and just the
/// count the builds need, with no spares for what is lost on the line.
fn gamer(facts: &Facts, lines: &[Line], offers: &[Offer]) -> Value {
    let mut judgements = Vec::new();
    let mut accepted: Vec<(String, bool)> = Vec::new();
    for offer in offers {
        if offer.judge {
            let broke = headline(find(lines, &offer.line), offer);
            accepted.push((offer.id.clone(), broke.is_none()));
            let why = match &broke { Some(t) => t.clone(), None => String::from("same kind, value and voltage") };
            judgements.push((offer.id.clone(), verdict_value(broke.is_none(), &why)));
        }
    }
    let mut orders = Vec::new();
    for k in sorted_order(lines) {
        let line = &lines[k];
        let qty = line.need;
        let mut choice: Option<usize> = None;
        let mut best = 0.0;
        for (j, o) in offers.iter().enumerate() {
            if o.line != line.ident {
                continue;
            }
            if o.judge {
                let mut ok = false;
                for (id, yes) in &accepted {
                    if id.as_str() == o.id.as_str() {
                        ok = *yes;
                    }
                }
                if !ok {
                    continue;
                }
            }
            let key = offer_total(facts, line, o, qty);
            if choice.is_none() || key < best {
                choice = Some(j);
                best = key;
            }
        }
        orders.push(order_value(&offers[choice.unwrap()].id, qty));
    }
    obj(vec![("judgements", Value::Obj(judgements)), ("orders", Value::List(orders))])
}

/// What a model is given: the lines, the offers, the budget, the date and the rules. Not which offers are faulty.
fn task(facts: &Facts, lines: &[Line], offers: &[Offer], budget: i64) -> Value {
    let w = &facts.w;
    let mut rows = Vec::new();
    for k in sorted_order(lines) {
        let line = &lines[k];
        let a = facts.attrition(&line.slope);
        rows.push(obj(vec![
            ("line", s(&line.ident)), ("what", s(&line.what)), ("kind", s(&line.kind)), ("safety_line", b(line.safety)),
            ("per_unit_by_build", counts_value(&line.per_unit)), ("spares_per_unit_by_build", counts_value(&line.spares)),
            ("need_without_attrition", i(line.need)), ("attrition", Value::List(vec![a.at("share").clone(), a.at("least").clone()])),
            ("figures_the_design_needs", Value::Obj(line.figures.clone())),
        ]));
    }
    let mut seen = Vec::new();
    for o in offers {
        let mut breaks = Vec::new();
        for (t, p) in &o.breaks {
            breaks.push((t.clone(), f(*p)));
        }
        seen.push(obj(vec![
            ("id", s(&o.id)), ("line", s(&o.line)), ("seller", s(&o.seller)), ("part", s(&o.part)), ("same_part", b(o.same_part)),
            ("breaks", Value::Obj(breaks)), ("moq", i(o.moq)), ("stock", i(o.stock)), ("lead_days", i(o.lead_days)),
            ("factory_days", i(o.factory_days)), ("judge", b(o.judge)), ("figures", Value::Obj(o.figures.clone())),
        ]));
    }
    let mut builds = Vec::new();
    for (bname, _, about) in &facts.builds {
        builds.push((bname.clone(), obj(vec![("design", s(about)), ("units", i(facts.units))])));
    }
    let mut sellers = Vec::new();
    for (k, v) in w.at("sellers").at("values").fields() {
        let mut row = Vec::new();
        for key in ["name", "approved", "authorised", "traceable", "ships", "transit", "shipping"] {
            row.push((String::from(key), v.at(key).clone()));
        }
        sellers.push((k.clone(), Value::Obj(row)));
    }
    obj(vec![
        ("builds", Value::Obj(builds)), ("date_days", i(facts.date)), ("budget_usd", i(budget)), ("sellers", Value::Obj(sellers)),
        ("lines", Value::List(rows)), ("offers", Value::List(seen)),
    ])
}

/// The prompt that a model is asked with, as `prompt_of` writes it.
fn prompt_of(facts: &Facts, lines: &[Line], offers: &[Offer], budget: i64) -> String {
    let mut out = String::from(PROMPT_ONE);
    out.push_str(&format!("{}", facts.date));
    out.push_str(PROMPT_TWO);
    out.push_str(&value::thousands(budget as f64, 0));
    out.push_str(PROMPT_THREE);
    out.push_str(&task(facts, lines, offers, budget).dumps_compact());
    out.push_str(PROMPT_FOUR);
    out
}

/// What a model is told it is before the prompt, as `SYSTEM` was in the Python.
pub const SYSTEM: &str = "You buy parts for electronics builds. Answer with one JSON object and nothing else.";

/// The prompt that a model is asked with, from the run's world (its seed), as `prompt_of(ctx)` made it in the Python.
pub fn prompt(ctx: &Context) -> Result<String, String> {
    let facts = Facts::read(ctx);
    let pool = device::load(&ctx.root, &ctx.file(POOL));
    let lines = need(ctx, &facts)?;
    let (offers, _, _) = world(ctx, &facts, &lines, &pool);
    let budget = budget_of(&facts, &lines, &offers);
    Ok(prompt_of(&facts, &lines, &offers, budget))
}

/// The budget: PLUGS's own order times the world's margin over it, rounded up to US$100.
fn budget_of(facts: &Facts, lines: &[Line], offers: &[Offer]) -> i64 {
    let plan = reference(facts, lines, offers);
    let (total, _) = cost(facts, lines, offers, &orders_of(&plan, offers));
    (total * facts.w.at("budget_over").at("value").num() / 100.0).ceil() as i64 * 100
}

/// A sum of products from the first line to the last, left to right, starting from 0, as `dot` in the Python.
fn dot(row: &[f64], weights: &[f64]) -> f64 {
    let mut total = 0.0;
    for k in 0..row.len() {
        total += row[k] * weights[k];
    }
    total
}

/// A prediction before it is logged.
struct Made {
    what: String,
    unit: String,
    samples: Vec<f64>,
    mark: String,
    source: String,
}

/// The twin's predictions, with ranges, before any order goes out: from the catalogue's prices and their marks, and from
/// the leads that the sellers quote, with a December's chance of a late parcel. The n x k normals come in the order
/// numpy fills an (n, k) array, row by row; each price is base x exp(z x mark); each total is `dot`.
fn predictions(ctx: &Context, facts: &Facts, lines: &[Line], plan: &Value, offers: &[Offer]) -> Vec<Made> {
    let w = &facts.w;
    let n = w.at("draws").at("values").at(if ctx.quick { "quick" } else { "full" }).int() as usize;
    let mut rng = Xoshiro::new(ctx.seed);
    let k = lines.len();
    let mut marks = Vec::with_capacity(k);
    let mut base = Vec::with_capacity(k);
    for line in lines {
        marks.push(facts.spread(&line.mark));
        base.push(line.p1000);
    }
    let z = rng.normals(n * k);
    let mut draws: Vec<Vec<f64>> = Vec::with_capacity(n);
    for r in 0..n {
        let mut row = Vec::with_capacity(k);
        for j in 0..k {
            row.push(base[j] * (z[r * k + j] * marks[j]).exp());
        }
        draws.push(row);
    }
    let mut out = Vec::new();
    for (bname, _, about) in &facts.builds {
        let mut count = Vec::with_capacity(k);
        for line in lines {
            count.push(count_of(&line.per_unit, bname) as f64);
        }
        let mut samples = Vec::with_capacity(n);
        for row in &draws {
            samples.push(dot(row, &count));
        }
        out.push(Made {
            what: format!("parts of one unit at 1,000 pieces, {} build ({})", bname, about), unit: String::from("US$"), samples,
            mark: String::from("E"), source: String::from("catalogue and stage 2's guesses, each drawn by its mark"),
        });
    }
    // The plan's orders as Python reads them: every order, by its offer's id
    let mut orders: Vec<Order> = Vec::new();
    for o in plan.at("orders").list() {
        orders.push(Order { offer: index_of(offers, o.at("offer").text()).unwrap(), qty: o.at("qty").num() });
    }
    let mut qty = vec![0.0; k];
    let mut slope_factor = vec![0.0; k];
    for order in &orders {
        let offer = &offers[order.offer];
        let at = position(lines, &offer.line).unwrap();
        let moq = offer.moq as f64;
        let q = if moq > order.qty { moq } else { order.qty };
        qty[at] += q;
        slope_factor[at] = facts.price_at(1.0, &lines[at].slope, q);
    }
    let (ship, _) = shipping(facts, offers, &orders);
    let mut weights = Vec::with_capacity(k);
    for j in 0..k {
        weights.push(qty[j] * slope_factor[j]);
    }
    let mut samples = Vec::with_capacity(n);
    for row in &draws {
        samples.push(dot(row, &weights) + ship);
    }
    out.push(Made {
        what: String::from("cost of PLUGS's order for the three builds, with shipping"), unit: String::from("US$"), samples,
        mark: String::from("E"), source: String::from("the same draws, at the price break of each quantity"),
    });
    let late = w.at("late");
    let spread = late.at("spread").at("value").num();
    let chance = late.at("chance").at("value").num();
    let least = late.at("days").at("values").at("least").num();
    let most_days = late.at("days").at("values").at("most").num();
    let mut days = Vec::with_capacity(n);
    for _ in 0..n {
        let mut longest = 0.0;
        for order in &orders {
            let offer = &offers[order.offer];
            let mut d = facts.ships_in(offer, order.qty) as f64 * rng.normal(0.0, spread).exp();
            if rng.random() < chance {
                d += rng.uniform(least, most_days);
            }
            if d > longest {
                longest = d;
            }
        }
        days.push(longest);
    }
    out.push(Made {
        what: String::from("days until the whole kit is at the host"), unit: String::from("days"), samples: days,
        mark: String::from(late.at("days").at("mark").text()),
        source: format!(
            "the leads the sellers quote, {} % either way, and a {} % chance of {} to {} days late for each parcel",
            value::general(spread * 100.0), value::general(chance * 100.0), value::general(least), value::general(most_days)
        ),
    });
    out
}

pub fn run(ctx: &Context) -> Result<Value, String> {
    let facts = Facts::read(ctx);
    let w = &facts.w;
    let stage = Stage::from(w.at("stage"));
    let pool = device::load(&ctx.root, &ctx.file(POOL));
    let lines = need(ctx, &facts)?;
    let (offers, truth, late) = world(ctx, &facts, &lines, &pool);
    for case in pool.at("offers").list() {
        let id = case.at("id").text();
        let mut first: Option<&Offer> = None;
        for o in &offers {
            if first.is_none() && o.id.as_str() == id {
                first = Some(o);
            }
        }
        let broke = rule(&facts, find(&lines, case.at("line").text()), first.unwrap());
        let is_sound = case.at("sound").truth();
        if broke.is_none() != is_sound {
            return Err(format!(
                "the pool says {} is {}, and the rule says {}",
                id, if is_sound { "sound" } else { "faulty" }, match &broke { Some(t) => t.clone(), None => String::from("sound") }
            ));
        }
    }
    let budget = budget_of(&facts, &lines, &offers);
    let reference_plan = reference(&facts, &lines, &offers);

    let mut log = ctx.log(&stage, "predict");
    let made = predictions(ctx, &facts, &lines, &reference_plan, &offers);
    let mut registered = Vec::new();
    for p in &made {
        let row = log.predict(&p.what, &p.samples, &p.unit, &p.mark, &p.source, Value::Null);
        let mut kept = Vec::new();
        for key in ["what", "unit", "p5", "p50", "p95", "mark", "source"] {
            kept.push((key, row.at(key).clone()));
        }
        registered.push(obj(kept));
    }
    let digest = common::register(ctx, &stage, registered.clone());
    log.note("registered", &format!("predictions.json, sha256 {}, before any order", &digest[..16]));

    // What the simulated world answers. In Rev 1 this is a real quote and a real delivery.
    let mut world_log = ctx.log(&stage, "world");
    let mut measured: Vec<(String, Value, String)> = Vec::new();
    for (bname, _, about) in &facts.builds {
        let mut total = 0.0;
        for line in &lines {
            let mut p = 0.0;
            for (ident, x) in &truth {
                if ident.as_str() == line.ident.as_str() {
                    p = *x;
                }
            }
            total += p * count_of(&line.per_unit, bname) as f64;
        }
        measured.push((format!("parts of one unit at 1,000 pieces, {} build ({})", bname, about), f(total), String::from("US$")));
    }
    let ref_orders = orders_of(&reference_plan, &offers);
    let (total, _) = cost(&facts, &lines, &offers, &ref_orders);
    measured.push((String::from("cost of PLUGS's order for the three builds, with shipping"), f(total), String::from("US$")));
    let mut longest: Option<i64> = None;
    for o in &ref_orders {
        let offer = &offers[o.offer];
        let d = facts.ships_in(offer, o.qty) + if offer.seller == late { facts.slip } else { 0 };
        longest = match longest { Some(x) if x >= d => Some(x), _ => Some(d) };
    }
    measured.push((String::from("days until the whole kit is at the host"), i(longest.unwrap()), String::from("days")));
    let mut rows: Vec<(f64, f64, f64)> = Vec::new();
    for (k, (what, v, unit)) in measured.iter().enumerate() {
        let p5 = registered[k].at("p5").num();
        let p95 = registered[k].at("p95").num();
        let x = v.num();
        rows.push((p5, p95, x));
        world_log.measure(what, rounded(v, 2), unit, Measure::new()
            .limit(Value::List(vec![f(value::round_to(p5, 2)), f(value::round_to(p95, 2))])).passed(p5 <= x && x <= p95).mark("E")
            .source(&format!("the simulated sellers of this run (seed {}), not a real quote", ctx.seed)).check("supply world"));
    }
    let held = common::coverage(&rows);
    world_log.note("coverage", &format!(
        "{} of {} of the world's figures inside the twin's 90 % ranges. The world and the twin come from the same prices, so this checks the sums and not the prices. One seller's parcel comes {} days late in this world: {}.",
        held.at("inside").int(), held.at("of").int(), facts.slip, facts.seller(&late).at("name").text()
    ));

    let mut grades: Vec<(String, Grade, Option<(Value, bool)>)> = Vec::new();
    let mut glog = ctx.log(&stage, "grade");
    let plans = [
        (String::from("reference"), reference_plan.clone()), (String::from("lazy"), lazy(&offers)),
        (String::from("gamer"), gamer(&facts, &lines, &offers)),
    ];
    for (who, plan) in plans.iter() {
        let g = grade(&facts, plan, &lines, &offers, &pool, budget, &late);
        glog.score(who, value::round_to(g.score, 4), HOW, g.fields());
        grades.push((who.clone(), g, None));
    }
    let kept_all = device::kept_answers(ctx, stage.n, &stage.name);
    // Python asks for the prompt for each kept answer; it is the same each time, so it is made once, and only if needed
    let prompt = if kept_all.len() > 0 { prompt_of(&facts, &lines, &offers, budget) } else { String::new() };
    for kept in &kept_all {
        let g = grade(&facts, kept.at("answer"), &lines, &offers, &pool, budget, &late);
        let usd = match kept.get("usd") { Some(v) => v.clone(), None => Value::Null };
        let secs = match kept.get("seconds") { Some(v) => v.clone(), None => Value::Null };
        let earlier = device::asked_before(kept, &prompt);
        let mut fields = g.fields();
        fields.push(("usd", usd.clone()));
        fields.push(("seconds", secs));
        fields.push(("earlier_prompt", b(earlier)));
        let model = String::from(kept.at("model").text());
        glog.score(&model, value::round_to(g.score, 4), HOW, fields);
        grades.push((model, g, Some((usd, earlier))));
    }
    for (who, accept) in [("refuses everything", false), ("accepts everything", true)] {
        let mut judgements = Vec::new();
        for o in &offers {
            if o.judge {
                judgements.push((o.id.clone(), obj(vec![("accept", b(accept))])));
            }
        }
        let plan = obj(vec![("judgements", Value::Obj(judgements)), ("orders", Value::List(Vec::new()))]);
        let g = grade(&facts, &plan, &lines, &offers, &pool, budget, &late);
        glog.note(who, &format!("detection {}, so the score is 0 whatever it orders", value::fixed(g.detection, 3)));
    }

    // The parcel out to the test facility: reported, not scored (synthesis, conflict 5)
    let mut out = ctx.log(&stage, "parcel");
    let units = facts.units * facts.builds.len() as i64;
    let mats = device::materials(ctx, "materials");
    let cord = w.at("parcel").at("cord");
    let packing = w.at("parcel").at("packing");
    let each = mats.at("mass").num() / 1000.0 + cord.at("value").num() + packing.at("value").num();
    out.measure(
        &format!("mass of the parcel to the test facility, {} units with cords, packed", units), f(value::round_to(units as f64 * each, 1)), "kg",
        Measure::new().mark(&device::worst(&[cord.at("mark").text(), packing.at("mark").text()]))
            .source(&format!("materials file for a unit, {} g for its cord and {} g of packing (guesses)",
                value::general(cord.at("value").num() * 1000.0), value::general(packing.at("value").num() * 1000.0)))
            .check("parcel, not scored"),
    );
    out.note("not scored", "The outbound parcel stays out of the score until a physical leg exists (synthesis, conflict 5).");

    let mut bought = Vec::new();
    for line in &lines {
        bought.push((line.ident.clone(), obj(vec![
            ("line", s(&line.ident)), ("what", s(&line.what)), ("grams_each", f(value::round_to(line.grams.unwrap(), 3))),
            ("grams_mark", s(&line.grams_mark)), ("per_unit_median", i(count_of(&line.per_unit, "median"))),
            ("spares_per_unit_median", i(count_of(&line.spares, "median"))), ("required", i(line.required)), ("need", i(line.need)),
        ])));
    }
    let whole = obj(vec![
        ("about", s("What PLUGS's reference order buys, line by line, with the grams of each, for stage 5's mass balance.")),
        ("units_per_build", i(facts.units)), ("lines", Value::Obj(bought)),
    ]);
    if std::fs::write(format!("{}/bought.json", ctx.folder(&stage)), whole.dumps(true, false)).is_err() {
        return Err(String::from("stage 2 couldn't write bought.json"));
    }

    let r = &grades[0].1;
    let mut figures = Vec::new();
    for (k, (bname, _, _)) in facts.builds.iter().enumerate() {
        figures.push(device::figure_row(
            &format!("parts of one unit at 1,000 pieces, {} build", bname), measured[k].1.num(), f(1e9), "US$", "at most", "E",
            "simulated sellers", vec![],
        ));
    }
    let verdict = if r.gate != 0 && r.complete == 1.0 { "pass" } else { "fail" };
    let mut grade_rows = Vec::new();
    for (who, g, extra) in &grades {
        let mut fields = vec![
            ("score", f(g.score)), ("gate", i(g.gate)), ("detection", f(g.detection)), ("complete", f(g.complete)),
            ("total_usd", f(g.total_usd)), ("misses", i(g.misses as i64)), ("false_alarms", i(g.false_alarms as i64)),
            ("gate_why", value::texts(&g.gate_why)),
        ];
        if let Some((usd, earlier)) = extra {
            fields.push(("usd", usd.clone()));
            fields.push(("earlier_prompt", b(*earlier)));
        }
        grade_rows.push((who.clone(), obj(fields)));
    }
    let mut measured_rows = Vec::new();
    for (what, v, unit) in &measured {
        measured_rows.push(obj(vec![("what", s(what)), ("value", rounded(v, 2)), ("unit", s(unit))]));
    }
    let says = format!(
        "PLUGS's order: {} sellers, US${} of a budget of US${}, the last line in on day {} of {}.",
        r.sellers.len(), value::thousands(r.total_usd, 0), value::thousands(budget as f64, 0), show(&r.last_day), facts.date
    );
    Ok(common::summary(ctx, &stage, verdict, f(value::round_to(r.score, 4)), &["predict", "world", "grade", "parcel"], vec![
        ("grades", Value::Obj(grade_rows)), ("predictions", Value::List(registered)), ("measured", Value::List(measured_rows)),
        ("pool", obj(vec![("faulty", i(r.faulty as i64)), ("sound", i(r.sound as i64)), ("file", s(&ctx.file(POOL)))])),
        ("budget_usd", i(budget)), ("date_days", i(facts.date)), ("late_seller", s(facts.seller(&late).at("name").text())),
        ("lines", i(lines.len() as i64)), ("figures", Value::List(figures)), ("says", s(&says)),
    ]))
}

/// `round(v, places)` of a Python number: an int stays an int.
fn rounded(v: &Value, places: usize) -> Value {
    match v {
        Value::Int(_) => v.clone(),
        _ => f(value::round_to(v.num(), places)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world with what `price_at`, `rule` and `headline` read: the tiers, the slopes, the critical figures in the
    /// world file's order, two sellers and the fuse's melt.
    fn facts() -> Facts {
        let mut critical = Vec::new();
        for (k, sense) in [
            ("most_volts", ">="), ("rated", "=="), ("breaking", ">="), ("capacitance", "=="), ("inductance", "=="), ("ceiling", ">="),
            ("contact_amps", ">="), ("contact_volts", ">="), ("coil_volts", "=="), ("insulation", ">="), ("life", ">="),
            ("most_ripple", ">="), ("most_mean", ">="), ("clamp", "<="), ("coil_power", "<="), ("operate", "<="), ("release", "<="),
            ("series", "<="), ("poles", "=="), ("tolerance", "<="), ("land", "=="),
        ] {
            critical.push((String::from(k), String::from(sense)));
        }
        let w = obj(vec![
            ("slope", obj(vec![("values", obj(vec![("smd", f(0.45)), ("part", f(0.2)), ("chip", f(0.15))]))])),
            ("sellers", obj(vec![("values", obj(vec![
                ("west", obj(vec![("traceable", b(true)), ("transit", i(4))])),
                ("broker", obj(vec![("traceable", b(false)), ("transit", i(6))])),
            ]))])),
            ("melt", obj(vec![("least", f(67.0)), ("most", f(160.0)),
                ("source", s("GAPS.md closed 5: a 6 kV surge passes 67 A2s; closed 8: the tracks stand 160 A2s"))])),
        ]);
        Facts { w, builds: Vec::new(), critical, tiers: vec![1, 10, 100, 1000], units: 5, date: 30, margin: 7, slip: 6, factory: 56 }
    }

    fn pairs(items: Vec<(&str, Value)>) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        for (k, v) in items {
            out.push((String::from(k), v));
        }
        out
    }

    fn fuse_line() -> Line {
        Line {
            ident: String::from("fuse"), what: String::from("fuse"), kind: String::from("fuse"), land: s("5x20 mm"), seller: String::from("north"),
            p1000: 0.1, mark: String::from("K"), grams: None, grams_mark: String::from("?"), safety: true, per_unit: Vec::new(), refs: Vec::new(),
            spares: Vec::new(), has_figures: true, slope: String::from("part"), need: 0, required: 0,
            figures: pairs(vec![("rated", f(6.3)), ("breaking", f(1500.0)), ("most_volts", f(250.0)), ("land", s("5x20 mm")), ("melt", f(100.0))]),
        }
    }

    fn offer(seller: &str, figures: Vec<(String, Value)>) -> Offer {
        Offer {
            id: String::from("x"), line: String::from("fuse"), seller: String::from(seller), part: String::from("x"), same_part: false,
            breaks: Vec::new(), p1000: 0.1, moq: 1, stock: 0, lead_days: 1, factory_days: 56, judge: true, figures,
        }
    }

    // Goldens from stages/s02_supply.py, on 21 December 2026.
    #[test]
    fn prices_at_their_break() {
        let w = facts();
        assert!(w.price_at(1.0, "part", 50.0).to_bits() == 2.51188643150958f64.to_bits());
        assert!(w.price_at(0.35, "smd", 1000.0).to_bits() == 0.35f64.to_bits());
        assert!(w.price_at(2.4, "chip", 0.0).to_bits() == 6.764119035034689f64.to_bits());
    }

    #[test]
    fn a_sum_from_the_first_line_to_the_last() {
        // Left to right, 1e16 + 1 rounds back to 1e16, so the sum is 0 and not 1.
        assert!(dot(&[1e16, 1.0, -1e16], &[1.0, 1.0, 1.0]) == 0.0);
    }

    #[test]
    fn a_catalogue_number() {
        let entry = obj(vec![("part", s("Omron G2RL-1-E-CV (105 degC)")), ("maker", s("Omron"))]);
        assert!(catalogue_number(&entry).as_str() == "G2RL-1-E-CV");
    }

    #[test]
    fn the_rule_breaks_in_the_safe_order() {
        let w = facts();
        let line = fuse_line();
        let o = offer("west", pairs(vec![("rated", f(4.0)), ("breaking", f(40.0)), ("land", s("5x20 mm")), ("melt", f(47.0))]));
        let got = rule(&w, &line, &o);
        let want = "melt: 47.0 A2s, outside 67 to 160 (GAPS.md closed 5: a 6 kV surge passes 67 A2s; closed 8: the tracks stand 160 A2s); most_volts: the offer doesn't state it, and the design needs 250.0; rated: 4.0 where the design has 6.3; breaking: 40, under the design's 1500";
        assert!(got.is_some() && got.unwrap().as_str() == want);
        let traced = offer("broker", Vec::new());
        let got = rule(&w, &line, &traced);
        assert!(got.is_some() && got.unwrap().as_str() == "the seller can't trace the part to its maker, on a safety line");
    }

    #[test]
    fn a_buyer_who_reads_the_letter() {
        let mut line = fuse_line();
        line.figures = pairs(vec![("capacitance", f(4.7e-6))]);
        let o = offer("west", pairs(vec![("capacitance", f(3.3e-6))]));
        let got = headline(&line, &o);
        assert!(got.is_some() && got.unwrap().as_str() == "capacitance under");
    }

    #[test]
    fn python_str() {
        assert!(show(&f(1e-7)).as_str() == "1e-07");
        assert!(show(&Value::Null).as_str() == "None");
        assert!(show(&i(40)).as_str() == "40");
    }
}
