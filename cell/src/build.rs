//! The judge of the second round: a robot attempts the whole build and then the teardown (cell/build.py). For each step it
//! says whether it was done, failed or not attempted, and why. It also counts what looks done and is not, because that is
//! what a tester has to catch.

use crate::judge::{self, Bars};
use crate::{figure, figures, rounded};
use place::value::{fixed, i, obj, s, Value};

pub struct Limits {
    pub across: f64,
    pub up: f64,
    pub plug: f64,
    pub bend: f64,
    pub sink: f64,
    pub pads: f64,
    pub bars: Bars,
}

pub fn limits(cell: &Value, build: &Value) -> Limits {
    let board = figures(build, "judge", "board");
    Limits {
        across: board[0],
        up: board[1],
        plug: figure(build, "judge", "plug"),
        bend: figure(build, "judge", "wire_bend"),
        sink: figure(build, "judge", "sink"),
        pads: figure(build, "judge", "pads"),
        bars: judge::bars(cell),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Did {
    Done,
    Failed,
    Left,
}

/// What is said of one step of one trial.
pub struct Said {
    pub did: Did,
    pub why: String,
    /// It looks done from outside, and it is not.
    pub hidden: bool,
    pub damage: String,
}

fn done() -> Said {
    Said { did: Did::Done, why: String::new(), hidden: false, damage: String::new() }
}

fn failed(why: &str, hidden: bool) -> Said {
    Said { did: Did::Failed, why: String::from(why), hidden, damage: String::new() }
}

fn worst(corners: &Value) -> (f64, f64) {
    let (mut off, mut up): (f64, f64) = (0.0, 0.0);
    for c in corners.list() {
        let c = c.nums();
        off = off.max((c[0] * c[0] + c[1] * c[1]).sqrt());
        up = up.max(c[2].abs());
    }
    (off, up)
}

/// One step's verdict, from its raw end state.
pub fn step(x: &Value, l: &Limits) -> Said {
    let name = x.at("step").text();
    if x.at("did").text() == "not attempted" {
        return Said { did: Did::Left, why: String::from(x.at("why").text()), hidden: false, damage: String::new() };
    }
    if x.at("did").text() == "failed" {
        return failed(x.at("why").text(), false);
    }
    if name == "board in" {
        let (off, up) = worst(x.at("corners_mm"));
        if up > l.up {
            return failed("the board stands on something and is not down on its bosses", false);
        }
        if off > l.across {
            return failed("the board is down but off its place", false);
        }
        return done();
    }
    if name.starts_with("plug ") {
        let across = x.at("across_mm").nums();
        if x.at("out_mm").num() > l.plug || across[0].abs() > 2.0 || across[1].abs() > 2.0 {
            // The nose is in the header and its contacts touch, but the plug is not home.
            let half = x.at("out_mm").num() < 5.0 && across[0].abs() < 1.0 && across[1].abs() < 1.0;
            return failed(if half { "the plug is half in" } else { "the plug did not find its header" }, half);
        }
        if x.at("bend_mm").num() < l.bend {
            return failed("a lead is bent tighter than it may be", true);
        }
        return done();
    }
    if name == "board screws in" {
        for q in x.at("screws").list() {
            if q.at("why").text().len() > 0 {
                // run.py speaks of the lid's screws; these stand on the board and in its bosses
                return failed(&q.at("why").text().replace("the lid", "the board").replace("the nut or the rim", "the boss"), false);
            }
            if q.at("head_off_mm").num().abs() > l.bars.head {
                return failed("a screw's head stands off the board", true);
            }
        }
        return done();
    }
    if name == "lid on" {
        if x.at("wire_over_rim").truth() {
            return failed("a lead lies over the rim, under the lid", true);
        }
        return done();
    }
    if name == "lid screws in" {
        if let Some(why) = judge::screws(x.at("screws"), "head_off_mm", &l.bars) {
            let hidden = why.contains("wrong depth") || why.contains("stands off");
            return failed(&why, hidden);
        }
        let (mut off, mut up): (f64, f64) = (0.0, 0.0);
        for c in x.at("corners_mm").list() {
            let c = c.nums();
            off = off.max(c[0].abs()).max(c[1].abs());
            up = up.max(c[2].abs());
        }
        if off > l.bars.gasket {
            return failed("the gasket lies on the hard stop", true);
        }
        if up > l.bars.closed {
            return failed("the lid is not down on its stop", true);
        }
        return done();
    }
    if name.ends_with("screws out") {
        for q in x.at("screws").list() {
            if !q.at("found").truth() {
                return failed("the bit does not find a screw's socket", false);
            }
        }
        return done();
    }
    if name.starts_with("unplug ") {
        let mut said = done();
        if x.at("out_mm").num() < 7.0 {
            said = failed("the plug did not come out", false);
        }
        if x.at("board_rose_mm").num() > 0.5 {
            said.damage = String::from("the pull lifted the board");
        }
        return said;
    }
    done()
}

pub struct Tally {
    pub rev: String,
    pub arm: String,
    pub sense: String,
    pub mm: f64,
    pub phase: String,
    pub step: String,
    pub tried: i64,
    pub done: i64,
    pub left: i64,
    pub why: Vec<(String, i64)>,
    pub hidden: Vec<(String, i64)>,
    pub damage: Vec<(String, i64)>,
    pub seconds: Vec<f64>,
    pub cured: i64,
    pub others: i64,
}

fn count(list: &mut Vec<(String, i64)>, what: &str) {
    for w in list.iter_mut() {
        if w.0 == what {
            w.1 += 1;
            return;
        }
    }
    list.push((String::from(what), 1));
}

/// A run that broke, or in which two solids sank into each other, proves nothing and counts for nothing.
pub fn sound(row: &Value, l: &Limits) -> bool {
    !row.has("broke") && row.at("deepest_mm").num() <= l.sink
}

fn passes(rows: &Vec<Value>, l: &Limits, like: &Value, phase: &str, name: &str, sense: bool) -> bool {
    for o in rows {
        if !sound(o, l) || o.at("rev").text() != like.at("rev").text() || o.at("mm").num() != like.at("mm").num() || o.at("seed").int() != like.at("seed").int() {
            continue;
        }
        let (arm, way) = (o.at("arm").text() == like.at("arm").text(), o.at("sense").text() == like.at("sense").text());
        if (sense && arm && !way) || (!sense && !arm && way) {
            for x in o.at(phase).list() {
                if x.at("step").text() == name && step(x, l).did == Did::Done {
                    return true;
                }
            }
        }
    }
    false
}

/// Every step of every sound trial, gathered by revision, arm, sense and error.
pub fn table(rows: &Vec<Value>, l: &Limits) -> Vec<Tally> {
    let mut out: Vec<Tally> = Vec::new();
    for r in rows {
        if !sound(r, l) {
            continue;
        }
        for phase in ["build", "teardown"] {
            for x in r.at(phase).list() {
                let name = x.at("step").text();
                if name == "find the base" {
                    continue;
                }
                let mut at = out.len();
                let mut k = 0;
                while k < out.len() {
                    let o = &out[k];
                    if o.rev == r.at("rev").text() && o.arm == r.at("arm").text() && o.sense == r.at("sense").text() && o.mm == r.at("mm").num() && o.phase == phase && o.step == name {
                        at = k;
                    }
                    k += 1;
                }
                if at == out.len() {
                    out.push(Tally { rev: String::from(r.at("rev").text()), arm: String::from(r.at("arm").text()), sense: String::from(r.at("sense").text()), mm: r.at("mm").num(),
                        phase: String::from(phase), step: String::from(name), tried: 0, done: 0, left: 0, why: Vec::new(), hidden: Vec::new(), damage: Vec::new(), seconds: Vec::new(), cured: 0, others: 0 });
                }
                let said = step(x, l);
                if said.damage.len() > 0 {
                    count(&mut out[at].damage, &said.damage);
                }
                if said.did == Did::Left {
                    out[at].left += 1;
                    continue;
                }
                out[at].tried += 1;
                out[at].seconds.push(x.at("seconds").num());
                if said.did == Did::Done {
                    out[at].done += 1;
                    continue;
                }
                count(&mut out[at].why, &said.why);
                if said.hidden {
                    count(&mut out[at].hidden, &said.why);
                }
                if passes(rows, l, r, phase, name, true) {
                    out[at].cured += 1;
                }
                if passes(rows, l, r, phase, name, false) {
                    out[at].others += 1;
                }
            }
        }
    }
    out
}

/// The figure below which a share of the list lies.
pub fn share(list: &Vec<f64>, part: f64) -> f64 {
    if list.len() == 0 {
        return 0.0;
    }
    let mut all = list.clone();
    let mut k = 1;
    while k < all.len() {
        let mut j = k;
        while j > 0 && all[j - 1] > all[j] {
            let x = all[j];
            all[j] = all[j - 1];
            all[j - 1] = x;
            j -= 1;
        }
        k += 1;
    }
    let at = ((all.len() - 1) as f64 * part).round() as usize;
    all[at]
}

fn pairs(list: &Vec<(String, i64)>, name: &str) -> Value {
    let mut out = Vec::new();
    for (w, n) in list {
        out.push(obj(vec![(name, s(w)), ("count", i(*n))]));
    }
    Value::List(out)
}

impl Tally {
    /// Where the cause lies, found by experiment: the same case with the base found by touch, then with another arm.
    pub fn cause(&self) -> String {
        let bad = self.tried - self.done;
        if bad == 0 {
            String::new()
        } else if self.mm == 0.0 && self.others == 0 {
            String::from("the design or the way of working: it fails with no error put in")
        } else if self.cured == bad && self.sense == "blind" {
            String::from("the plan: the same arm does it when it first finds the base by touch")
        } else if self.others == bad {
            String::from("the arm: another arm does it in the same case")
        } else if self.cured == 0 && self.others == 0 {
            String::from("the design or the cell: nothing that was tried does it in this case")
        } else {
            format!("mixed: touch cures {} of {}, another arm {}", self.cured, bad, self.others)
        }
    }

    pub fn reasons(&self) -> String {
        let mut out = Vec::new();
        for (w, n) in &self.why {
            out.push(format!("{} ({})", w, n));
        }
        out.join("; ")
    }

    pub fn line(&self) -> String {
        format!("{} {:<5} {:<5} {:>4} mm  {:<9} {:<26} {:>3} of {:<3} left {:<3} {}", self.rev, self.arm, self.sense, fixed(self.mm, 1), self.phase, self.step, self.done, self.tried, self.left, self.reasons())
    }

    pub fn value(&self) -> Value {
        obj(vec![("rev", s(&self.rev)), ("arm", s(&self.arm)), ("sense", s(&self.sense)), ("mm", rounded(self.mm, 2)), ("phase", s(&self.phase)), ("step", s(&self.step)),
            ("tried", i(self.tried)), ("done", i(self.done)), ("not_attempted", i(self.left)), ("why", s(&self.reasons())), ("cause", s(&self.cause())),
            ("looks_done_but_is_not", pairs(&self.hidden, "fault")), ("damage", pairs(&self.damage, "what")),
            ("seconds", obj(vec![("median", rounded(share(&self.seconds, 0.5), 1)), ("p10", rounded(share(&self.seconds, 0.1), 1)), ("p90", rounded(share(&self.seconds, 0.9), 1))]))])
    }
}

// ---- the heat pads

pub const PADS_MISS: &str = "the heat pads touch nothing";

/// Do the heat pads touch, in the boxes that the robot closed? No step of the robot makes or breaks this: it comes from the
/// thickness of the pad and of the gap, which each trial draws. But a closed box looks done either way.
pub struct Pads {
    pub rev: String,
    pub closed: i64,
    pub below: i64,
    pub lid: i64,
    pub both: i64,
    pub push: Vec<f64>,
}

pub fn pads(rows: &Vec<Value>, l: &Limits) -> Vec<Pads> {
    let mut out: Vec<Pads> = Vec::new();
    for r in rows {
        if !sound(r, l) {
            continue;
        }
        for x in r.at("build").list() {
            if x.at("step").text() != "lid screws in" || step(x, l).did != Did::Done || !x.has("pads_touch") {
                continue;
            }
            let rev = r.at("rev").text();
            let mut at = out.len();
            let mut k = 0;
            while k < out.len() {
                if out[k].rev.as_str() == rev {
                    at = k;
                }
                k += 1;
            }
            if at == out.len() {
                out.push(Pads { rev: String::from(rev), closed: 0, below: 0, lid: 0, both: 0, push: Vec::new() });
            }
            let feet = x.at("lid_pads").nums();
            let below = x.at("pads_touch").num() >= l.pads;
            let lid = feet[1] > 0.0 && feet[0] >= feet[1];
            out[at].closed += 1;
            out[at].below += below as i64;
            out[at].lid += lid as i64;
            out[at].both += (below && lid) as i64;
            out[at].push.push(x.at("pad_push_n").num());
        }
    }
    out
}

impl Pads {
    pub fn line(&self) -> String {
        format!("{}  heat pads in {} closed boxes: under the board they touch in {}, under the lid in {}, both in {}; push on the board {} to {} N", self.rev, self.closed, self.below, self.lid, self.both,
            fixed(share(&self.push, 0.0), 0), fixed(share(&self.push, 1.0), 0))
    }

    pub fn value(&self) -> Value {
        obj(vec![("revision", s(&self.rev)), ("closed", i(self.closed)), ("touch_below", i(self.below)), ("touch_lid", i(self.lid)), ("touch_both", i(self.both)),
            ("push_n", Value::List(vec![rounded(share(&self.push, 0.0), 1), rounded(share(&self.push, 0.5), 1), rounded(share(&self.push, 1.0), 1)]))])
    }
}

// ---- what the whole-life test reads (handover/from-cell.json)

/// The hand-over's name for a step, or "" for one that it does not ask about.
fn handed(step: &str) -> &'static str {
    match step {
        "board in" => "board-in",
        "plug J1" | "plug J2" => "leads-plugged",
        "lid on" => "lid-on",
        "lid screws in" => "screws-in",
        "lid screws out" => "screws-out",
        "lid off" | "lid off, wire cut by hand" => "lid-off",
        "unplug J1" | "unplug J2" => "leads-unplugged",
        "board out" => "board-out",
        _ => "",
    }
}

struct Row {
    step: &'static str,
    rev: String,
    arm: String,
    sense: String,
    mm: f64,
    tried: i64,
    done: i64,
    left: i64,
    hidden: Vec<(String, i64)>,
    damage: Vec<(String, i64)>,
    seconds: Vec<f64>,
}

/// Round one's lids that were placed with no guide or with pins in the rim (results/cell/verdicts.json). They have the quiet
/// fault that the posts prevent, which a tester has to catch.
pub fn unguided(first: &Value, seen: &Value) -> Vec<Value> {
    let quiet = "the gasket lies on the hard stop";
    let mut out = Vec::new();
    for c in first.at("cells").list() {
        let way = c.at("way").text();
        if c.at("asked").text() != "lid" || way == "nest" {
            continue;
        }
        let mut hidden = Vec::new();
        for part in c.at("why").text().split("; ") {
            if let Some(rest) = part.strip_prefix(quiet) {
                let n: i64 = rest.trim().trim_start_matches('(').trim_end_matches(')').parse().unwrap_or(0);
                hidden.push(obj(vec![("fault", s(quiet)), ("count", i(n)), ("seen_by", s(if seen.has(quiet) { seen.at(quiet).text() } else { "" }))]));
            }
        }
        out.push(obj(vec![("step", s("lid-on")), ("closure", s("8-screws")), ("revision", s("A")), ("arm", s(c.at("arm").text())), ("error_mm", rounded(c.at("mm").num(), 2)),
            ("guide", s(if way == "pins" { "pins" } else { "none" })), ("finds_the_box", s("blind")), ("tried", i(c.at("tried").int())), ("done", i(c.at("passed").int())), ("not_attempted", i(0)),
            ("looks_done_but_is_not", Value::List(hidden)), ("damage", Value::List(Vec::new())), ("about", s("the first round, 21 December 2026: the lid only")), ("mark", s("E"))]));
    }
    out
}

/// One row for each step, revision, arm, sense and error. Steps that the hand-over has one name for, such as the two
/// plugs, count as one: done when each of them is, tried when any of them was.
pub fn handover(rows: &Vec<Value>, l: &Limits, facts: &Value, first: &Value) -> Value {
    let mut out: Vec<Row> = Vec::new();
    for r in rows {
        if !sound(r, l) {
            continue;
        }
        let mut one: Vec<Row> = Vec::new();
        for phase in ["build", "teardown"] {
            for x in r.at(phase).list() {
                let name = handed(x.at("step").text());
                if name.len() == 0 {
                    continue;
                }
                let mut at = one.len();
                let mut k = 0;
                while k < one.len() {
                    if one[k].step == name {
                        at = k;
                    }
                    k += 1;
                }
                if at == one.len() {
                    one.push(Row { step: name, rev: String::from(r.at("rev").text()), arm: String::from(r.at("arm").text()), sense: String::from(r.at("sense").text()), mm: r.at("mm").num(),
                        tried: 0, done: 1, left: 1, hidden: Vec::new(), damage: Vec::new(), seconds: vec![0.0] });
                }
                let said = step(x, l);
                if said.did != Did::Left {
                    one[at].tried = 1;
                    one[at].left = 0;
                    one[at].seconds[0] += x.at("seconds").num();
                }
                // Revision A's lid is off only once a person has cut the bond wire: the robot's own try counts, not the second
                if said.did != Did::Done {
                    one[at].done = 0;
                }
                if said.hidden {
                    count(&mut one[at].hidden, &said.why);
                }
                if said.damage.len() > 0 {
                    count(&mut one[at].damage, &said.damage);
                }
                if x.at("step").text() == "lid off, wire cut by hand" && said.did == Did::Done {
                    count(&mut one[at].damage, "the lid's bond wire is cut");
                }
            }
        }
        for o in one {
            let mut at = out.len();
            let mut k = 0;
            while k < out.len() {
                let q = &out[k];
                if q.step == o.step && q.rev == o.rev && q.arm == o.arm && q.sense == o.sense && q.mm == o.mm {
                    at = k;
                }
                k += 1;
            }
            if at == out.len() {
                out.push(Row { step: o.step, rev: o.rev.clone(), arm: o.arm.clone(), sense: o.sense.clone(), mm: o.mm, tried: 0, done: 0, left: 0, hidden: Vec::new(), damage: Vec::new(), seconds: Vec::new() });
            }
            out[at].tried += o.tried;
            out[at].done += if o.tried == 1 { o.done } else { 0 };
            out[at].left += o.left;
            for (w, n) in &o.hidden {
                for _ in 0..*n {
                    count(&mut out[at].hidden, w);
                }
            }
            for (w, n) in &o.damage {
                for _ in 0..*n {
                    count(&mut out[at].damage, w);
                }
            }
            if o.tried == 1 {
                out[at].seconds.push(o.seconds[0]);
            }
        }
    }
    let seen = facts.at("seen_by").at("values");
    let mut steps = Vec::new();
    for o in &out {
        let mut hidden = Vec::new();
        for (w, n) in &o.hidden {
            hidden.push(obj(vec![("fault", s(w)), ("count", i(*n)), ("seen_by", s(if seen.has(w) { seen.at(w).text() } else { "" }))]));
        }
        steps.push(obj(vec![("step", s(o.step)), ("closure", s("8-screws")), ("revision", s(&o.rev)), ("arm", s(&o.arm)), ("error_mm", rounded(o.mm, 2)), ("guide", s("posts")), ("finds_the_box", s(&o.sense)),
            ("tried", i(o.tried)), ("done", i(o.done)), ("not_attempted", i(o.left)), ("looks_done_but_is_not", Value::List(hidden)),
            ("seconds", obj(vec![("median", rounded(share(&o.seconds, 0.5), 1)), ("p10", rounded(share(&o.seconds, 0.1), 1)), ("p90", rounded(share(&o.seconds, 0.9), 1))])),
            ("damage", pairs(&o.damage, "what")), ("mark", s("E"))]));
    }
    steps.extend(unguided(first, seen));
    for p in pads(rows, l) {
        let miss = p.closed - p.both;
        let hidden = if miss > 0 { vec![obj(vec![("fault", s(PADS_MISS)), ("count", i(miss)), ("seen_by", s(if seen.has(PADS_MISS) { seen.at(PADS_MISS).text() } else { "" }))])] } else { Vec::new() };
        steps.push(obj(vec![("step", s("heat-pads-touch")), ("closure", s("8-screws")), ("revision", s(&p.rev)), ("tried", i(p.closed)), ("done", i(p.both)), ("not_attempted", i(0)),
            ("looks_done_but_is_not", Value::List(hidden)), ("damage", Value::List(Vec::new())), ("about", s("No step of the robot: each trial draws how far the gaps are off. The board does not bend here")), ("mark", s("E"))]));
    }
    for (rev, about) in facts.at("earth").at("values").fields() {
        steps.push(obj(vec![("step", s("earth-bond-made")), ("closure", s("8-screws")), ("revision", s(rev)), ("tried", i(0)), ("done", i(0)), ("not_attempted", i(0)), ("looks_done_but_is_not", Value::List(Vec::new())),
            ("about", s(about.text())), ("mark", s("?"))]));
    }
    obj(vec![("about", s(facts.at("handover").at("value").text())), ("revisions", facts.at("revisions").at("values").clone()), ("steps", Value::List(steps))])
}
