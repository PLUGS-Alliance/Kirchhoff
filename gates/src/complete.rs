//! Is the design whole? `bench/complete.py`: what an inverter of this class has to do, and for each function whether a part
//! is there, in the right place, and rated for it. A missing function marked `must` fails the design. The share of the
//! functions that are there is information: since Bench version 2 it does not move the score (`outcomes/VERSION-2.md`).
//! What does is `safety`: 1, less the share of each missing row that the file marks `in_score`, a safety rule that no
//! station judges.
//!
//! `bench/functions.json`, or another class's own file, says which functions are asked for. The code runs those and no others,
//! and refuses one that it doesn't have.
//!
//! Each function is a property of the circuit's graph: a set of nets that a kind of part reaches, a part whose ends lie in
//! such a set, a part between two of them. `README.md` says which.

use crate::amount::{fixed, general, round_to, share, si};
use crate::circuit::{net, Circuit, Net, Nets, Part};
use crate::data::{path, Limits};
use std::f64::consts::PI;

#[derive(Clone)]
pub struct Row {
    pub function: String,
    pub must: bool,
    pub weight: f64,
    /// Whether its absence lowers the score: a safety rule that only this list judges.
    pub in_score: bool,
    pub why: String,
    pub wrong: String,
    pub parts: Vec<String>,
}

pub struct Completeness {
    pub share: f64,
    /// What the index is multiplied by: 1, less the share of the whole weight that each missing `in_score` row has.
    pub safety: f64,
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
/// (bench/circuit.json's `stations.stage.low_mains`, which the caller reads). A class with no low line in its facts feeds
/// nothing at a fixed power, and then it is the rated current.
pub fn mains_current(c: &Circuit, low_line: Option<f64>) -> Result<f64, String> {
    let Some(low_line) = low_line else {
        return match path(&c.device, &["rating", "current"]) {
            Ok(current) => si(current),
            Err(_) => Err(String::from("the class's circuit facts have no stations.stage.low_mains, and the device has no rating.current")),
        };
    };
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
            let carries = c.roles.path.contains(&p.kind) || ["fet-high", "diode", "transformer", "fet-low"].contains(&p.kind.as_str());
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

/// The kind that a part's own type says, or what the reference's type names stand for (bench/family.json's
/// `reference_types.stand_for`).
fn own(c: &Circuit, p: &Part) -> Result<Option<String>, String> {
    if let Some(kind) = c.own_kind(p)? {
        return Ok(Some(kind));
    }
    Ok(c.roles.stands_for(p.type_name.as_str()))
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

/// How often in a second the power to the mains comes and goes: twice for each cycle.
fn pulses(c: &Circuit) -> Result<f64, String> {
    Ok(2.0 * si(path(&c.device, &["rating", "frequency"])?)?)
}

/// What a relay's contact carries: its own figure, the class's for its kind, or the most that its type states.
fn contact_amps(c: &Circuit, p: &Part) -> Result<f64, String> {
    match c.figure_of(p, "contact_amps") {
        Ok(amps) => Ok(amps),
        Err(_) => c.figure(p, "most_amps"),
    }
}

/// One row of the table: its key, what it is called, whether a design fails without it, its weight, whether the score
/// counts it, and the requirement behind it.
struct Asked {
    key: String,
    function: String,
    must: bool,
    weight: f64,
    in_score: bool,
    why: String,
}

/// What each function is called, whether a design fails without it, its weight, and the requirement behind it:
/// `bench/functions.json`, which `bench/complete.py` reads too.
pub struct Functions {
    rows: Vec<Asked>,
    /// The sides that need a contact of their own, from the function `contact`: `line`, `neutral` or both.
    sides: Vec<String>,
}

/// Every check that the code has, with the names that it asks the class's files for besides the line, the neutral and the
/// path.
const CHECKS: [(&str, &[&str]); 17] = [
    ("contact", &["roles.beyond.nets", "roles.beyond.called"]),
    ("two_contacts", &["roles.drive_pins", "pins.relay", "reference_types.relay_coil"]),
    ("fuse", &[]),
    ("behind_fuse", &[]),
    ("surge", &[]),
    ("insulation", &[]),
    ("y_only", &["roles.panel", "roles.panel_return", "roles.link", "roles.link_return", "roles.bridge_return"]),
    ("x_only", &[]),
    ("drain", &["roles.link_return", "roles.bridge_return"]),
    ("choke", &[]),
    ("x_filter", &[]),
    ("noise_return", &["roles.panel", "roles.panel_return"]),
    ("coil", &[]),
    ("clamp", &[]),
    ("store", &["roles.panel", "roles.panel_return"]),
    ("fast", &["roles.panel", "roles.panel_return"]),
    ("weld_told", &["roles.beyond.nets"]),
];

impl Functions {
    pub fn from_json(file: &json::Json) -> Result<Functions, String> {
        let table = match file.get("functions") {
            Some(found) => found,
            None => return Err(String::from("functions.json has no functions")),
        };
        let mut rows = Vec::new();
        let mut sides = vec![String::from("line"), String::from("neutral")];
        for (key, row) in crate::data::fields(table) {
            if !CHECKS.iter().any(|(name, _)| *name == key.as_str()) {
                let mut names = Vec::new();
                for (name, _) in CHECKS {
                    names.push(name);
                }
                return Err(format!("the gates have no check '{}'. They have {}", key, names.join(", ")));
            }
            if let (true, Some(given)) = (key.as_str() == "contact", row.get("sides")) {
                sides.clear();
                for side in crate::data::items(given) {
                    match crate::data::text(&side) {
                        Some(side) if side == "line" || side == "neutral" => sides.push(String::from(side)),
                        _ => return Err(String::from("the function 'contact' has a side that is neither line nor neutral")),
                    }
                }
                if sides.is_empty() {
                    return Err(String::from("the function 'contact' names no side"));
                }
            }
            let function = match crate::data::text_at(&row, "function") {
                Some(t) => String::from(t),
                None => return Err(format!("the function '{}' has no name", key)),
            };
            let must = match row.get("must") {
                Some(json::Json::Bool(yes)) => *yes,
                _ => return Err(format!("the function '{}' does not say whether it is a must", key)),
            };
            let weight = crate::data::number_at(&row, "weight")?;
            let in_score = match row.get("in_score") {
                Some(json::Json::Bool(yes)) => *yes,
                None => false,
                _ => return Err(format!("the function '{}' has an in_score that is neither true nor false", key)),
            };
            let why = match crate::data::text_at(&row, "why") {
                Some(t) => String::from(t),
                None => return Err(format!("the function '{}' has no why", key)),
            };
            rows.push(Asked { key, function, must, weight, in_score, why });
        }
        if rows.is_empty() {
            return Err(String::from("functions.json asks for no function, so there is nothing to be whole"));
        }
        Ok(Functions { rows, sides })
    }

    /// Whether the class asks for a check.
    fn asks(&self, key: &str) -> bool {
        self.rows.iter().any(|row| row.key.as_str() == key)
    }
}

struct Rows<'a> {
    table: &'a Functions,
    all: Vec<Row>,
}

impl<'a> Rows<'a> {
    /// The function `key` of the table, with `{side}` and `{part}` filled in.
    fn add(&mut self, key: &str, wrong: String, mut parts: Vec<String>, side: &str, part: &str) -> Result<(), String> {
        for asked in &self.table.rows {
            if asked.key.as_str() == key {
                parts.sort_unstable();
                let function = asked.function.replace("{side}", side).replace("{part}", part);
                self.all.push(Row { function, must: asked.must, weight: asked.weight, in_score: asked.in_score, why: asked.why.clone(), wrong, parts });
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

pub fn functions<L: Limits>(c: &Circuit, limits: &L, table: &Functions, low_line: Option<f64>) -> Result<Vec<Row>, String> {
    let mut rows = Rows { table, all: Vec::new() };
    let r = &c.roles;
    r.needs("of every class", &["roles.line", "roles.neutral", "roles.path"])?;
    for (key, asks) in CHECKS {
        if table.asks(key) {
            r.needs(key, asks)?;
        }
    }
    let amps = mains_current(c, low_line)?;
    let (line, neutral) = (r.line.as_str(), r.neutral.as_str());
    let way = r.path_kinds();
    let to_l = c.leading_to(&way, line);
    let to_n = c.leading_to(&way, neutral);
    let mains = to_l.union(&to_n);

    // A contact that opens each line, each behind an output of its own.
    let relays = c.of(&["relay"]);
    for (side, start, others) in [("line", line, &to_l), ("neutral", neutral, &to_n)] {
        if !table.asks("contact") || !table.sides.iter().any(|named| named.as_str() == side) {
            continue;
        }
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
        } else if r.beyond.iter().any(|far| left.has_name(far.as_str())) {
            wrong = format!("with {} open, the {} still reaches {}", there.join(" and "), side, r.beyond_called);
        } else {
            let mut weak = Vec::new();
            for name in &there {
                if first_figure(c, part(c, name), "contact_amps", "most_amps")? < limits.limit("current_headroom")? * amps {
                    weak.push(name.clone());
                }
            }
            let mut near = Vec::new();
            for name in &there {
                if c.figure_of(part(c, name), "contact_volts")? < limits.limit("most_line_voltage")? {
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
    if table.asks("two_contacts") {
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
    }

    let mut fuses = Vec::new();
    for name in c.of(&["fuse"]) {
        let p = part(c, &name);
        if !c.kinds.leaves_out(p.kind.as_str(), p.type_name.as_str()) {
            fuses.push(name);
        }
    }
    let mut first = Vec::new();
    for name in &fuses {
        if part(c, name).end_set()?.has_name(line) {
            first.push(name.clone());
        }
    }
    if table.asks("fuse") {
    let mut wrong = String::from("nothing melts when the inverter shorts the line");
    if !first.is_empty() {
        let p = part(c, &first[0]);
        let rated = c.figure_of(p, "rated")?;
        let breaks = c.figure_of(p, "breaking")?;
        wrong = if rated < limits.limit("current_headroom")? * amps {
            format!("{} is rated at {} A, and the current is {} A", first[0], general(rated), fixed(amps, 2))
        } else if breaks < limits.limit("fault_current")? {
            format!("{} breaks {} A, and a home outlet can give {} A or more", first[0], general(breaks), general(limits.limit("fault_current")?))
        } else {
            String::new()
        };
    }
    rows.add("fuse", wrong, first.clone(), "", "")?;
    }
    if table.asks("behind_fuse") {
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
    }

    if table.asks("surge") {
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
        if c.figure_of(p, "most_volts")? >= limits.limit("most_line_voltage")? && c.figure_of(p, "most_surge")? >= limits.limit("outside_surge")? {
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
    }

    if table.asks("insulation") {
    let isolated = c.of(&["transformer"]);
    let wrong = if isolated.is_empty() { String::from("no transformer stands between") } else { String::new() };
    rows.add("insulation", wrong, isolated, "", "")?;
    }
    if table.asks("y_only") {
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
    }

    let mut x_caps = Vec::new();
    for name in c.of(&["cap"]) {
        if across(part(c, &name), &to_l, &to_n)? {
            x_caps.push(name);
        }
    }
    if table.asks("x_only") {
    let mut plain = Vec::new();
    for name in &x_caps {
        if !is_own(c, part(c, name), "film-x2")? {
            plain.push(name.clone());
        }
    }
    let wrong = if plain.is_empty() { String::new() } else { format!("{} is none", plain[0]) };
    rows.add("x_only", wrong, x_caps.clone(), "", "")?;
    }
    if table.asks("drain") {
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
    }

    if table.asks("choke") {
    let mut chokes = Vec::new();
    for name in c.of(&["choke"]) {
        let p = part(c, &name);
        let windings = c.kinds.join_pins(p.kind.as_str())?;
        let winding = Nets::pair(&p.pin_strict(windings[0].0.as_str())?, &p.pin_strict(windings[0].1.as_str())?);
        if winding.within(&mains) && c.figure_of(p, "most_mean")? >= amps {
            chokes.push(name.clone());
        }
    }
    let wrong = if chokes.is_empty() { String::from("there is none, or it carries too little") } else { String::new() };
    rows.add("choke", wrong, chokes, "", "")?;
    }
    let panel_nets = Nets::of(&[r.panel.as_str(), r.panel_return.as_str()]);
    if table.asks("x_filter") {
    let wrong = if x_caps.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("x_filter", wrong, x_caps.clone(), "", "")?;
    }
    if table.asks("noise_return") {
    let mut y_caps = Vec::new();
    for p in &c.parts {
        if is_own(c, p, "cap-y")? && p.end_set()?.common(&panel_nets) > 0 {
            y_caps.push(p.name.clone());
        }
    }
    let wrong = if y_caps.is_empty() { String::from("no capacitor of class Y joins the two sides") } else { String::new() };
    rows.add("noise_return", wrong, y_caps, "", "")?;
    }
    if table.asks("coil") {
    let coil_list = c.of(&["coil"]);
    let wrong = if coil_list.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("coil", wrong, coil_list, "", "")?;
    }

    if table.asks("clamp") {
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
    }
    let mut bulk = Vec::new();
    for name in c.of(&["cap"]) {
        if part(c, &name).end_set()?.same(&panel_nets) {
            bulk.push(name);
        }
    }
    if table.asks("store") {
    let mut store = 0.0;
    for name in &bulk {
        store = store + farads(c, part(c, name))?;
    }
    let volts = si(path(&c.device, &["panel", "best_voltage"])?)?;
    let watts = si(path(&c.device, &["rating", "power"])?)? / 0.93;
    let held = if 1e-9 > store { 1e-9 } else { store };
    let swing = watts / (2.0 * PI * pulses(c)? * held * volts);
    let wrong = if swing < limits.limit("panel_swing")? * volts {
        String::new()
    } else {
        format!("the panel swings by {} V, and more than {} costs 2 % of its energy", fixed(swing, 1), share(limits.limit("panel_swing")?, 1))
    };
    rows.add("store", wrong, bulk.clone(), "", "")?;
    }
    if table.asks("fast") {
    let mut fast = Vec::new();
    for name in &bulk {
        if !is_own(c, part(c, name), "bulk")? {
            fast.push(name.clone());
        }
    }
    let wrong = if fast.is_empty() { String::from("there is none") } else { String::new() };
    rows.add("fast", wrong, fast, "", "")?;
    }
    // A welded contact leaves the load live, and only a part that is joined to the load's own net can tell.
    if table.asks("weld_told") {
        let mut tells = Vec::new();
        for p in &c.parts {
            if p.kind.as_str() != "relay" && p.kind.as_str() != "outlet" && r.beyond.iter().any(|far| p.touches(&net(far.as_str()))) {
                tells.push(p.name.clone());
            }
        }
        let wrong = if tells.is_empty() { format!("no part is joined to {}", r.beyond.join(" or ")) } else { String::new() };
        rows.add("weld_told", wrong, tells, "", "")?;
    }
    Ok(rows.all)
}

/// The steady ratings that no deck looks at: (part, what, seen, most, unit).
pub fn ratings<L: Limits>(c: &Circuit, limits: &L, low_line: Option<f64>) -> Result<Vec<Rating>, String> {
    let mut rows = Vec::new();
    let amps = mains_current(c, low_line)?;
    let way = c.roles.path_kinds();
    let to_l = c.leading_to(&way, c.roles.line.as_str());
    let to_n = c.leading_to(&way, c.roles.neutral.as_str());
    let mains = to_l.union(&to_n);
    for p in &c.parts {
        let kind = p.kind.as_str();
        let ends = if ["coil", "relay", "fuse", "varistor", "cap", "tvs"].contains(&kind) { p.end_set()? } else { Nets::new() };
        if ["coil", "relay", "fuse"].contains(&kind) && !c.kinds.leaves_out(kind, p.type_name.as_str()) && ends.within(&mains) {
            let most = if kind == "coil" {
                c.figure_of(p, "most_mean")?
            } else if kind == "relay" {
                contact_amps(c, p)?
            } else {
                c.figure_of(p, "rated")? * 0.8
            };
            rows.push(Rating { part: p.name.clone(), what: String::from("steady current"), seen: amps, most, unit: String::from("A") });
        }
        if kind == "choke" {
            rows.push(Rating { part: p.name.clone(), what: String::from("steady current"), seen: amps, most: c.figure_of(p, "most_mean")?, unit: String::from("A") });
        }
        if kind == "varistor" && ends.common(&to_l) == 1 && ends.common(&to_n) == 1 {
            rows.push(Rating { part: p.name.clone(), what: String::from("steady voltage"), seen: limits.limit("most_line_voltage")?, most: c.figure_of(p, "most_volts")?, unit: String::from("V") });
        }
    }
    let mut cans = Vec::new();
    for name in c.of(&["cap"]) {
        let p = part(c, &name);
        if c.own_kind(p)?.as_deref() == Some("bulk") || c.roles.stands_for(p.type_name.as_str()).as_deref() == Some("bulk") {
            cans.push(name);
        }
    }
    if !cans.is_empty() {
        let watts = si(path(&c.device, &["rating", "power"])?)? / 0.93;
        let volts = si(path(&c.device, &["panel", "best_voltage"])?)?;
        for name in &cans {
            let seen = watts / volts / 2.0f64.sqrt() / (cans.len() as f64);
            rows.push(Rating { part: name.clone(), what: format!("ripple current at {} Hz", general(pulses(c)?)), seen, most: c.figure_of(part(c, name), "most_ripple")?, unit: String::from("A") });
        }
    }
    Ok(rows)
}

/// The share of the functions that are there, by weight, the ones without which the design fails, and what the safety
/// rules in the list leave of the score.
pub fn completeness<L: Limits>(c: &Circuit, limits: &L, table: &Functions, low_line: Option<f64>) -> Result<Completeness, String> {
    let rows = functions(c, limits, table, low_line)?;
    let mut whole = 0.0;
    let mut there = 0.0;
    for row in &rows {
        whole = whole + row.weight;
    }
    let mut kept = 0.0;
    for row in &rows {
        if row.wrong.is_empty() {
            there = there + row.weight;
        }
        if row.wrong.is_empty() || !row.in_score {
            kept = kept + row.weight;
        }
    }
    Ok(Completeness { share: round_to(there / whole, 4), safety: round_to(kept / whole, 4), functions: rows })
}
