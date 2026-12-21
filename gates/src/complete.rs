//! Is the design whole? `bench/complete.py`: what an inverter of this class has to do, and for each function whether a part
//! is there, in the right place, and rated for it. A missing function marked `must` fails the design; the others lower its
//! share.
//!
//! Each function is a property of the circuit's graph: a set of nets that a kind of part reaches, a part whose ends lie in
//! such a set, a part between two of them. `README.md` says which.

use crate::amount::{fixed, general, round_to, share, si};
use crate::circuit::{net, Circuit, Net, Nets, Part};
use crate::data::{path, Limits};
use std::f64::consts::PI;

const WAY: [&str; 4] = ["coil", "choke", "fuse", "relay"];

#[derive(Clone)]
pub struct Row {
    pub function: String,
    pub must: bool,
    pub weight: f64,
    pub why: String,
    pub wrong: String,
    pub parts: Vec<String>,
}

pub struct Completeness {
    pub share: f64,
    pub functions: Vec<Row>,
}

impl Completeness {
    pub fn fails(&self) -> Vec<String> {
        let mut out = Vec::new();
        for row in &self.functions {
            if !row.wrong.is_empty() && row.must {
                out.push(row.function.clone());
            }
        }
        out
    }

    pub fn missing(&self) -> Vec<Row> {
        let mut out = Vec::new();
        for row in &self.functions {
            if !row.wrong.is_empty() {
                out.push(row.clone());
            }
        }
        out
    }
}

pub struct Rating {
    pub part: String,
    pub what: String,
    pub seen: f64,
    pub most: f64,
    pub unit: String,
}

fn part<'a>(c: &'a Circuit, name: &str) -> &'a Part {
    match c.part(name) {
        Some(found) => found,
        None => &c.parts[0],
    }
}

/// The greatest steady current: the rated power at the low line, a share of the rated voltage
/// (bench/circuit.json's `stations.stage.low_mains`, which the caller reads).
pub fn mains_current(c: &Circuit, low_line: f64) -> Result<f64, String> {
    Ok(si(path(&c.device, &["rating", "power"])?)? / (si(path(&c.device, &["rating", "voltage"])?)? * low_line))
}

/// The nets that a net reaches through the power path when these parts are open.
pub fn cut(c: &Circuit, open: &[String], start: &str) -> Result<Nets, String> {
    let mut seen = Nets::new();
    seen.add(&net(start));
    let mut queue: Vec<Net> = Vec::new();
    queue.push(net(start));
    while let Some(at) = queue.pop() {
        for p in &c.parts {
            let shunt = p.said("plain").as_deref() == Some("shunt");
            let mut listed = false;
            for name in open {
                if *name == p.name {
                    listed = true;
                }
            }
            let carries = WAY.contains(&p.kind.as_str()) || ["fet-high", "diode", "transformer", "fet-low"].contains(&p.kind.as_str());
            if listed || (!carries && !shunt) {
                continue;
            }
            let mut pairs = p.joins.clone();
            if pairs.is_empty() && shunt {
                pairs.push(p.ends()?);
            }
            for (a, b) in &pairs {
                for (one, other) in [(a, b), (b, a)] {
                    if *one == at && !seen.has(other) {
                        seen.add(other);
                        queue.push(other.clone());
                    }
                }
            }
        }
    }
    Ok(seen)
}

/// The kind that a part's own type says, or what the reference's type names stand for.
fn own(c: &Circuit, p: &Part) -> Result<Option<String>, String> {
    if let Some(kind) = c.own_kind(p)? {
        return Ok(Some(kind));
    }
    Ok(match p.type_name.as_str() {
        "film-x2" => Some(String::from("film-x2")),
        "film-x2-small" => Some(String::from("film-x2")),
        "bulk" => Some(String::from("bulk")),
        _ => None,
    })
}

fn is_own(c: &Circuit, p: &Part, kind: &str) -> Result<bool, String> {
    Ok(own(c, p)?.as_deref() == Some(kind))
}

/// A capacitor's value: its `value` if the part has one, else its `capacitance`.
fn farads(c: &Circuit, p: &Part) -> Result<f64, String> {
    if p.has("value") {
        c.figure(p, "value")
    } else {
        c.figure(p, "capacitance")
    }
}

fn first_figure(c: &Circuit, p: &Part, first: &str, second: &str) -> Result<f64, String> {
    let found = c.figure_or(p, first, 0.0)?;
    if found != 0.0 {
        return Ok(found);
    }
    c.figure_or(p, second, 0.0)
}

/// What each function is called, whether a design fails without it, its weight, and the requirement behind it:
/// `bench/functions.json`, which `bench/complete.py` reads too.
pub struct Functions {
    rows: Vec<(String, String, bool, f64, String)>,
}

impl Functions {
    pub fn from_json(file: &json::Json) -> Result<Functions, String> {
        let table = match file.get("functions") {
            Some(found) => found,
            None => return Err(String::from("functions.json has no functions")),
        };
        let mut rows = Vec::new();
        for (key, row) in crate::data::fields(table) {
            let function = match crate::data::text_at(&row, "function") {
                Some(t) => String::from(t),
                None => return Err(format!("the function '{}' has no name", key)),
            };
            let must = match row.get("must") {
                Some(json::Json::Bool(yes)) => *yes,
                _ => return Err(format!("the function '{}' does not say whether it is a must", key)),
            };
            let weight = crate::data::number_at(&row, "weight")?;
            let why = match crate::data::text_at(&row, "why") {
                Some(t) => String::from(t),
                None => return Err(format!("the function '{}' has no why", key)),
            };
            rows.push((key, function, must, weight, why));
        }
        Ok(Functions { rows })
    }
}

struct Rows<'a> {
    table: &'a Functions,
    all: Vec<Row>,
}

impl<'a> Rows<'a> {
    /// The function `key` of the table, with `{side}` and `{part}` filled in.
    fn add(&mut self, key: &str, wrong: String, mut parts: Vec<String>, side: &str, part: &str) -> Result<(), String> {
        for (name, function, must, weight, why) in &self.table.rows {
            if name.as_str() == key {
                parts.sort_unstable();
                let function = function.replace("{side}", side).replace("{part}", part);
                self.all.push(Row { function, must: *must, weight: *weight, why: why.clone(), wrong, parts });
                return Ok(());
            }
        }
        Err(format!("KeyError: '{}'", key))
    }
}

fn across(p: &Part, to_l: &Nets, to_n: &Nets) -> Result<bool, String> {
    let ends = p.end_set()?;
    Ok(ends.common(to_l) == 1 && ends.common(to_n) == 1)
}

pub fn functions<L: Limits>(c: &Circuit, limits: &L, table: &Functions, low_line: f64) -> Result<Vec<Row>, String> {
    let mut rows = Rows { table, all: Vec::new() };
    let amps = mains_current(c, low_line)?;
    let r = &c.roles;
    let (line, neutral) = (r.line.as_str(), r.neutral.as_str());
    let to_l = c.leading_to(&WAY, line);
    let to_n = c.leading_to(&WAY, neutral);
    let mains = to_l.union(&to_n);

    // A contact that opens each line, each behind an output of its own.
    let relays = c.of(&["relay"]);
    for (side, start, others) in [("line", line, &to_l), ("neutral", neutral, &to_n)] {
        let mut there = Vec::new();
        for name in &relays {
            if part(c, name).end_set()?.within(others) {
                there.push(name.clone());
            }
        }
        let left = cut(c, &there, start)?;
        let mut wrong = String::new();
        if there.is_empty() {
            wrong = format!("no relay stands in the {}", side);
        } else if left.has_name(r.link.as_str()) || left.has_name(r.link_return.as_str()) {
            wrong = format!("with {} open, the {} still reaches the bridge", there.join(" and "), side);
        } else {
            let mut weak = Vec::new();
            for name in &there {
                if first_figure(c, part(c, name), "contact_amps", "most_amps")? < limits.limit("current_headroom")? * amps {
                    weak.push(name.clone());
                }
            }
            let mut near = Vec::new();
            for name in &there {
                if c.figure_or(part(c, name), "contact_volts", 250.0)? < limits.limit("most_line_voltage")? {
                    near.push(name.clone());
                }
            }
            if !weak.is_empty() {
                wrong = format!("{} carries too little current", weak[0]);
            } else if !near.is_empty() {
                wrong = format!("{} is for a lower voltage", near[0]);
            }
        }
        rows.add("contact", wrong, there, side, "")?;
    }
    let mut coils = Nets::new();
    for name in &relays {
        let p = part(c, name);
        let coil = p.pin(r.relay_drive.as_str());
        coils.add(&if crate::circuit::truthy(&coil) { coil } else { p.pin(r.relay_coil.1.as_str()) });
    }
    let wrong = if coils.len() >= 2 {
        String::new()
    } else if !relays.is_empty() {
        String::from("both contacts move together, or there is only one")
    } else {
        String::from("there is no relay")
    };
    rows.add("two_contacts", wrong, relays.clone(), "", "")?;

    let mut fuses = Vec::new();
    for name in c.of(&["fuse"]) {
        if part(c, &name).type_name.as_str() != "chip-fuse" {
            fuses.push(name);
        }
    }
    let mut first = Vec::new();
    for name in &fuses {
        if part(c, name).end_set()?.has_name(line) {
            first.push(name.clone());
        }
    }
    let mut wrong = String::from("nothing melts when the inverter shorts the line");
    if !first.is_empty() {
        let p = part(c, &first[0]);
        let rated = c.figure_or(p, "rated", 4.0)?;
        let breaks = c.figure_or(p, "breaking", 1500.0)?;
        wrong = if rated < limits.limit("current_headroom")? * amps {
            format!("{} is rated at {} A, and the current is {} A", first[0], general(rated), fixed(amps, 2))
        } else if breaks < limits.limit("fault_current")? {
            format!("{} breaks {} A, and a home outlet can give {} A or more", first[0], general(breaks), general(limits.limit("fault_current")?))
        } else {
            String::new()
        };
    }
    rows.add("fuse", wrong, first.clone(), "", "")?;
    let mut before = Vec::new();
    for p in &c.parts {
        if !first.contains(&p.name) && p.kind.as_str() != "mains" && p.kind.as_str() != "res" && p.touches(&net(line)) {
            before.push(p.name.clone());
        }
    }
    let wrong = if !first.is_empty() && !before.is_empty() {
        format!("{} stands before it", before[0])
    } else if !first.is_empty() {
        String::new()
    } else {
        String::from("there is no fuse")
    };
    rows.add("behind_fuse", wrong, before, "", "")?;

    let mut mov = Vec::new();
    for name in c.of(&["varistor"]) {
        if across(part(c, &name), &to_l, &to_n)? {
            mov.push(name);
        }
    }
    let mut outside = Vec::new();
    for name in &mov {
        let ends = part(c, name).end_set()?;
        let line_side = cut(c, &relays, line)?.union(&cut(c, &fuses, line)?);
        if ends.common(&line_side) > 0 && ends.common(&cut(c, &relays, neutral)?) > 0 {
            outside.push(name.clone());
        }
    }
    let mut good = Vec::new();
    for name in &outside {
        let p = part(c, name);
        if c.figure_or(p, "most_volts", 150.0)? >= limits.limit("most_line_voltage")? && c.figure_or(p, "most_surge", 6000.0)? >= limits.limit("outside_surge")? {
            good.push(name.clone());
        }
    }
    let wrong = if !good.is_empty() {
        String::new()
    } else if mov.is_empty() {
        String::from("there is none")
    } else if outside.is_empty() {
        String::from("it stands behind the relays")
    } else {
        format!("{} is rated for too little voltage or surge", outside[0])
    };
    rows.add("surge", wrong, mov.clone(), "", "")?;

    let isolated = c.of(&["transformer"]);
    let wrong = if isolated.is_empty() { String::from("no transformer stands between") } else { String::new() };
    rows.add("insulation", wrong, isolated, "", "")?;
    let panel = c.panel_side();
    let bridge = mains.union(&Nets::of(&[r.link.as_str(), r.link_return.as_str(), r.bridge_return.as_str()]));
    let mut bad_y = Vec::new();
    for p in &c.parts {
        if p.kind.as_str() == "cap" && !is_own(c, p, "cap-y")? {
            let ends = p.end_set()?;
            if ends.common(&panel) > 0 && ends.common(&bridge) > 0 {
                bad_y.push(p.name.clone());
            }
        }
    }
    let mut y_all = Vec::new();
    for p in &c.parts {
        if is_own(c, p, "cap-y")? {
            y_all.push(p.name.clone());
        }
    }
    let wrong = if bad_y.is_empty() { String::new() } else { format!("{} is none", bad_y[0]) };
    rows.add("y_only", wrong, y_all, "", "")?;

    let mut x_caps = Vec::new();
    for name in c.of(&["cap"]) {
        if across(part(c, &name), &to_l, &to_n)? {
            x_caps.push(name);
        }
    }
    let mut plain = Vec::new();
    for name in &x_caps {
        if !is_own(c, part(c, name), "film-x2")? {
            plain.push(name.clone());
        }
    }
    let wrong = if plain.is_empty() { String::new() } else { format!("{} is none", plain[0]) };
    rows.add("x_only", wrong, x_caps.clone(), "", "")?;
    let mut filter = 0.0;
    for name in &x_caps {
        filter = filter + farads(c, part(c, name))?;
    }
    let mut drains = Vec::new();
    for name in c.of(&["res"]) {
        let p = part(c, &name);
        if c.figure_or(p, "ohms", 0.0)? != 0.0 && c.figure(p, "ohms")? < limits.limit("drain_most")? {
            let ends = p.end_set()?;
            if ends.common(&mains) > 0 && ends.common(&Nets::of(&[r.bridge_return.as_str(), r.link_return.as_str()])) == 0 {
                drains.push(name.clone());
            }
        }
    }
    let wrong = if !drains.is_empty() || filter < 100e-9 { String::new() } else { String::from("nothing empties its capacitors but the sensing") };
    rows.add("drain", wrong, drains, "", "")?;

    let mut chokes = Vec::new();
    for name in c.of(&["choke"]) {
        let p = part(c, &name);
        let windings = c.kinds.join_pins(p.kind.as_str())?;
        let winding = Nets::pair(&p.pin_strict(windings[0].0.as_str())?, &p.pin_strict(windings[0].1.as_str())?);
        if winding.within(&mains) && c.figure_or(p, "most_mean", 4.0)? >= amps {
            chokes.push(name.clone());
        }
    }
    let wrong = if chokes.is_empty() { String::from("there is none, or it carries too little") } else { String::new() };
    rows.add("choke", wrong, chokes, "", "")?;
    let panel_nets = Nets::of(&[r.panel.as_str(), r.panel_return.as_str()]);
    let wrong = if x_caps.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("x_filter", wrong, x_caps.clone(), "", "")?;
    let mut y_caps = Vec::new();
    for p in &c.parts {
        if is_own(c, p, "cap-y")? && p.end_set()?.common(&panel_nets) > 0 {
            y_caps.push(p.name.clone());
        }
    }
    let wrong = if y_caps.is_empty() { String::from("no capacitor of class Y joins the two sides") } else { String::new() };
    rows.add("noise_return", wrong, y_caps, "", "")?;
    let coil_list = c.of(&["coil"]);
    let wrong = if coil_list.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("coil", wrong, coil_list, "", "")?;

    for name in c.of(&["fet-low"]) {
        let p = part(c, &name);
        let drain = p.pin_strict(c.kinds.end_pins(p.kind.as_str())?.0.as_str())?;
        let mut clamps = Vec::new();
        for other in &c.parts {
            if other.name != name && other.touches(&drain) && ["diode", "tvs", "cap", "res"].contains(&other.kind.as_str()) {
                clamps.push(other.name.clone());
            }
        }
        let wrong = if clamps.is_empty() { format!("nothing takes what the leakage holds at {}", name) } else { String::new() };
        rows.add("clamp", wrong, clamps, "", name.as_str())?;
    }
    let mut bulk = Vec::new();
    for name in c.of(&["cap"]) {
        if part(c, &name).end_set()?.same(&panel_nets) {
            bulk.push(name);
        }
    }
    let mut store = 0.0;
    for name in &bulk {
        store = store + farads(c, part(c, name))?;
    }
    let volts = si(path(&c.device, &["panel", "best_voltage"])?)?;
    let watts = si(path(&c.device, &["rating", "power"])?)? / 0.93;
    let held = if 1e-9 > store { 1e-9 } else { store };
    let swing = watts / (2.0 * PI * 120.0 * held * volts);
    let wrong = if swing < limits.limit("panel_swing")? * volts {
        String::new()
    } else {
        format!("the panel swings by {} V, and more than {} costs 2 % of its energy", fixed(swing, 1), share(limits.limit("panel_swing")?, 1))
    };
    rows.add("store", wrong, bulk.clone(), "", "")?;
    let mut fast = Vec::new();
    for name in &bulk {
        if !is_own(c, part(c, name), "bulk")? {
            fast.push(name.clone());
        }
    }
    let wrong = if fast.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("fast", wrong, fast, "", "")?;
    Ok(rows.all)
}

/// The steady ratings that no deck looks at: (part, what, seen, most, unit).
pub fn ratings<L: Limits>(c: &Circuit, limits: &L, low_line: f64) -> Result<Vec<Rating>, String> {
    let mut rows = Vec::new();
    let amps = mains_current(c, low_line)?;
    let to_l = c.leading_to(&WAY, c.roles.line.as_str());
    let to_n = c.leading_to(&WAY, c.roles.neutral.as_str());
    let mains = to_l.union(&to_n);
    for p in &c.parts {
        let kind = p.kind.as_str();
        let ends = if ["coil", "relay", "fuse", "varistor", "cap", "tvs"].contains(&kind) { p.end_set()? } else { Nets::new() };
        if ["coil", "relay", "fuse"].contains(&kind) && p.type_name.as_str() != "chip-fuse" && ends.within(&mains) {
            let coil = c.figure_or(p, "most_mean", 3.8)?;
            let relay = c.figure_or(p, "contact_amps", 16.0)?;
            let fuse = c.figure_or(p, "rated", 4.0)? * 0.8;
            let most = if kind == "coil" { coil } else if kind == "relay" { relay } else { fuse };
            rows.push(Rating { part: p.name.clone(), what: String::from("steady current"), seen: amps, most, unit: String::from("A") });
        }
        if kind == "choke" {
            rows.push(Rating { part: p.name.clone(), what: String::from("steady current"), seen: amps, most: c.figure_or(p, "most_mean", 4.0)?, unit: String::from("A") });
        }
        if kind == "varistor" && ends.common(&to_l) == 1 && ends.common(&to_n) == 1 {
            rows.push(Rating { part: p.name.clone(), what: String::from("steady voltage"), seen: limits.limit("most_line_voltage")?, most: c.figure_or(p, "most_volts", 150.0)?, unit: String::from("V") });
        }
    }
    let mut cans = Vec::new();
    for name in c.of(&["cap"]) {
        let p = part(c, &name);
        if c.own_kind(p)?.as_deref() == Some("bulk") || p.type_name.as_str() == "bulk" {
            cans.push(name);
        }
    }
    if !cans.is_empty() {
        let watts = si(path(&c.device, &["rating", "power"])?)? / 0.93;
        let volts = si(path(&c.device, &["panel", "best_voltage"])?)?;
        for name in &cans {
            let seen = watts / volts / 2.0f64.sqrt() / (cans.len() as f64);
            rows.push(Rating { part: name.clone(), what: String::from("ripple current at 120 Hz"), seen, most: c.figure_or(part(c, name), "most_ripple", 2.72)?, unit: String::from("A") });
        }
    }
    Ok(rows)
}

/// The share of the functions that are there, by weight, and the ones without which the design fails.
pub fn completeness<L: Limits>(c: &Circuit, limits: &L, table: &Functions, low_line: f64) -> Result<Completeness, String> {
    let rows = functions(c, limits, table, low_line)?;
    let mut whole = 0.0;
    let mut there = 0.0;
    for row in &rows {
        whole = whole + row.weight;
    }
    for row in &rows {
        if row.wrong.is_empty() {
            there = there + row.weight;
        }
    }
    Ok(Completeness { share: round_to(there / whole, 4), functions: rows })
}
