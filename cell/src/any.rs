//! What each step of the build and the teardown asks of a robot, how much error it stands, and which robots can do it.
//! It reads the raw end states of cell/hands.py and cell/pair.py, and the robots' files in worlds/robots. The bars for a
//! whole step are those of the second round (`build`); a step tried by itself has a stricter one where its own end state
//! says more. A figure that no one has read is not known, and never counts as a pass.

use crate::build::{self, Did, Limits};
use crate::figure;
use place::value::{f, fixed, i, obj, round_to, s, Value};

fn on(x: &Value, key: &str) -> f64 {
    if x.has(key) { x.at(key).num() } else { 0.0 }
}

/// Whether one step, done by itself from a perfect start, came out right. None if it did; else why it failed.
pub fn alone(row: &Value, l: &Limits) -> Option<String> {
    if row.has("broke") {
        return Some(String::from("the scene broke"));
    }
    let x = row.at("note");
    let name = row.at("step").text();
    if name == "lid screws in" || name == "lid screws out" {
        // Three of the eight screws were tried, so the lid's own seat is not asked for here.
        for q in x.at("screws").list() {
            if name == "lid screws out" {
                if !q.at("found").truth() {
                    return Some(String::from("the bit does not find a screw's socket"));
                }
                continue;
            }
            if q.at("why").text().len() > 0 {
                return Some(String::from(q.at("why").text()));
            }
            if q.at("head_off_mm").num().abs() > l.bars.head {
                return Some(String::from("a screw's head stands off the lid"));
            }
        }
        return None;
    }
    let said = build::step(x, l);
    if said.did != Did::Done {
        return Some(said.why);
    }
    if name == "lid on" {
        for c in x.at("corners_mm").list() {
            let c = c.nums();
            if c[0].abs() > l.bars.gasket || c[1].abs() > l.bars.gasket {
                return Some(String::from("the lid is off its place by more than the gasket allows"));
            }
        }
    }
    if name == "find the base" {
        let n = x.at("thinks").at("shift_mm").nums();
        if n[0].abs().max(n[1].abs()) > l.bars.gasket {
            return Some(String::from("it finds the box in the wrong place"));
        }
    }
    if row.has("went_on") && !row.at("went_on").truth() {
        return Some(String::from("the work stopped there"));
    }
    None
}

pub struct PairBars {
    pub strip: f64,
    pub pull: f64,
    pub well: f64,
    pub slip: f64,
    pub opening: f64,
    pub ring: f64,
    pub nut: f64,
    pub socket: f64,
}

pub fn pair_bars(any: &Value) -> PairBars {
    PairBars {
        strip: figure(any, "pair", "strip"),
        pull: figure(any, "pair", "pull"),
        well: any.at("pair").at("terminal_screw").at("values").nums()[2],
        slip: figure(any, "judge", "slip"),
        opening: any.at("pair").at("opening").at("values").nums()[0] + any.at("pair").at("opening").at("values").nums()[1],
        ring: any.at("pair").at("ring").at("values").nums()[0],
        nut: any.at("pair").at("nut").at("values").nums()[0],
        socket: any.at("pair").at("socket").at("values").nums()[0],
    }
}

/// The same for a step that takes two hands (cell/pair.py).
pub fn pair(row: &Value, p: &PairBars) -> Option<String> {
    if row.has("broke") {
        return Some(if row.at("broke").text().contains("does not get to where it starts") { String::from("a hand does not reach its place") } else { String::from("the scene broke") });
    }
    if row.at("task").text() == "lead" {
        if on(row, "lead_in_mm") < p.strip - 1.0 || on(row, "lead_aside_mm") > p.opening {
            return Some(String::from("the lead does not go into its terminal"));
        }
        if on(row, "bit_in_mm") < p.well - 0.4 {
            return Some(String::from("the blade does not find the terminal's screw"));
        }
        if on(row, "held_in_mm") < p.strip - 1.0 {
            return Some(String::from("the lead backs out before the screw holds it"));
        }
        if on(row, "pull_n") < p.pull && on(row, "slip_mm") > p.slip {
            return Some(String::from("the lead pulls out"));
        }
        if on(row, "out_mm") < 0.5 {
            return Some(String::from("the lead does not come out again"));
        }
        return None;
    }
    // Far along the stud is not enough: a ring that passes beside it gets as far. Where they meet, the stud's end has to
    // stand inside the hole.
    let hole = match row.at("task").text() {
        "ring" => p.ring,
        "nut" => p.nut,
        _ => p.socket,
    };
    let beside = if row.has("meets_mm") {
        let m = row.at("meets_mm").nums();
        (m[1] * m[1] + m[2] * m[2]).sqrt() > hole
    } else {
        true
    };
    if beside || on(row, "on_mm") < row.at("asked_mm").num() - 1.0 {
        return Some(String::from(match row.at("task").text() {
            "ring" => "the ring does not go over the stud",
            "nut" => "the nut does not start on the stud",
            _ => "the socket does not find the nut",
        }));
    }
    None
}

/// How a step stands up to one kind of error: tried and done at each size, the largest size at which every try was done
/// with none failed at any smaller size, and the smallest size with a failure.
pub struct Stands {
    pub step: String,
    pub what: String,
    pub sizes: Vec<(f64, i64, i64)>,
    pub whys: Vec<String>,
}

/// Sizes go from good to bad: up for an error, down for a stiffness.
pub fn stands(rows: &Vec<Value>, why: &dyn Fn(&Value) -> Option<String>, key: &str) -> Vec<Stands> {
    let mut out: Vec<Stands> = Vec::new();
    for r in rows {
        let (step, what, size) = (r.at(key).text(), r.at("what").text(), r.at("size").num());
        let mut at = out.len();
        for (k, o) in out.iter().enumerate() {
            if o.step == step && o.what == what {
                at = k;
            }
        }
        if at == out.len() {
            out.push(Stands { step: String::from(step), what: String::from(what), sizes: Vec::new(), whys: Vec::new() });
        }
        let o = &mut out[at];
        let said = why(r);
        let good = if said.is_none() { 1 } else { 0 };
        if let Some(w) = said {
            if !o.whys.contains(&w) {
                o.whys.push(w);
            }
        }
        let mut seen = false;
        for z in o.sizes.iter_mut() {
            if z.0 == size {
                z.1 += 1;
                z.2 += good;
                seen = true;
            }
        }
        if !seen {
            o.sizes.push((size, 1, good));
        }
    }
    for o in out.iter_mut() {
        let down = o.what == "soft";
        o.sizes.sort_by(|a, b| if down { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
    }
    out
}

impl Stands {
    pub fn holds_to(&self) -> Option<f64> {
        let mut best = None;
        for z in &self.sizes {
            if z.2 < z.1 {
                return best;
            }
            best = Some(z.0);
        }
        best
    }

    pub fn fails_at(&self) -> Option<f64> {
        for z in &self.sizes {
            if z.2 < z.1 {
                return Some(z.0);
            }
        }
        None
    }

    pub fn tried(&self) -> i64 {
        let mut n = 0;
        for z in &self.sizes {
            n += z.1;
        }
        n
    }

    pub fn line(&self) -> String {
        let show = |x: Option<f64>| match x {
            Some(x) => fixed(x, 2),
            None => String::from("-"),
        };
        let mut each = Vec::new();
        for z in &self.sizes {
            each.push(format!("{}:{}/{}", fixed(z.0, 2), z.2, z.1));
        }
        format!("{:<16} {:<5} holds to {:>8}  first fails at {:>8}  {}  {}", self.step, self.what, show(self.holds_to()), show(self.fails_at()), each.join(" "), self.whys.join("; "))
    }

    pub fn value(&self) -> Value {
        let or_null = |x: Option<f64>| match x {
            Some(x) => f(x),
            None => Value::Null,
        };
        let mut each = Vec::new();
        for z in &self.sizes {
            each.push(obj(vec![("size", f(z.0)), ("tried", i(z.1)), ("done", i(z.2))]));
        }
        let mut whys = Vec::new();
        for w in &self.whys {
            whys.push(s(w));
        }
        obj(vec![("step", s(&self.step)), ("error", s(&self.what)), ("holds_to", or_null(self.holds_to())), ("first_fails_at", or_null(self.fails_at())), ("tries", i(self.tried())), ("each", Value::List(each)), ("why", Value::List(whys))])
    }
}

/// What one step asks of a hand, from the run with no error at all.
pub struct Need {
    pub step: String,
    pub hand: String,
    pub places: usize,
    pub low: Vec<f64>,
    pub high: Vec<f64>,
    pub push: f64,
    pub side: f64,
    pub twist: f64,
    pub bend: f64,
    pub seconds: f64,
    pub tool: String,
    pub moves: Vec<Value>,
}

/// What the program calls a tool, and what another robot has to have in its hand.
fn tool(name: &str) -> &'static str {
    match name {
        "vac" => "suction cups for the lid",
        "cup2" => "suction cups for the board",
        "drv" => "a screwdriver that holds its screw",
        "grip" => "a gripper for the plug's two sides",
        _ => "a probe",
    }
}

pub fn needs(run: &Value) -> Vec<Need> {
    let mut out = Vec::new();
    for phase in ["build", "teardown"] {
        for x in run.at(phase).list() {
            if !x.has("path") {                         // not attempted
                continue;
            }
            let mut n = Need { step: String::from(x.at("step").text()), hand: String::from(if x.has("hand") { x.at("hand").text() } else { "right" }), places: 0,
                low: vec![f64::MAX; 3], high: vec![f64::MIN; 3], push: on(x.at("felt"), "along_n"), side: on(x.at("felt"), "across_n"), twist: on(x.at("felt"), "twist_nm"), bend: on(x.at("felt"), "bend_nm"), seconds: on(x, "seconds"), tool: String::new(), moves: Vec::new() };
            // The trial's path starts with the tool before this one going away, and with the one ideal hand's own way over.
            // The step's path starts at the first place that the job names for the step's own tool, and so does its clock.
            let mut own = String::new();
            for g in x.at("path").list() {
                own = String::from(g.list()[0].text());
            }
            let mut first: Vec<f64> = Vec::new();
            if x.has("goes") {
                for g in x.at("goes").list() {
                    let g = g.list();
                    if first.is_empty() && g[0].text() == own.as_str() {
                        first = vec![g[1].num(), g[2].num(), g[3].num()];
                    }
                }
            }
            let (mut there, mut began) = (first.is_empty(), 0.0);
            for g in x.at("path").list() {
                let g = g.list();
                if g[0].text() != own.as_str() {
                    continue;
                }
                if !there {
                    let off = (0..3).map(|k| (g[k + 1].num() - first[k]).powi(2)).sum::<f64>().sqrt();
                    if off > 2.0 {
                        continue;
                    }
                    there = true;
                    began = g[4].num();
                }
                n.places += 1;
                n.tool = String::from(tool(g[0].text()));
                let mut point = g[1..].to_vec();
                point[3] = f(round_to(g[4].num() - began, 2));
                n.moves.push(Value::List(point));
                for k in 0..3 {
                    n.low[k] = n.low[k].min(g[k + 1].num());
                    n.high[k] = n.high[k].max(g[k + 1].num());
                }
            }
            // The tool that holds the lid is on the left hand of a robot with two.
            if n.step == "lid on" || n.step == "lid off" {
                n.hand = String::from("left, or the one hand");
            } else {
                n.hand = String::from("right, or the one hand");
            }
            if n.places > 0 {
                out.push(n);
            }
        }
    }
    out
}

impl Need {
    pub fn line(&self) -> String {
        let span = |k: usize| format!("{} to {}", fixed(self.low[k], 0), fixed(self.high[k], 0));
        format!("{:<16} {:>3} places, x {}, y {}, z {} mm; {} N along, {} N across, {} N m about, {} N m bending; {} s", self.step, self.places, span(0), span(1), span(2),
            fixed(self.push, 0), fixed(self.side, 0), fixed(self.twist, 2), fixed(self.bend, 1), fixed(self.seconds, 0))
    }

    pub fn value(&self) -> Value {
        let pair = |k: usize| Value::List(vec![f(round_to(self.low[k], 1)), f(round_to(self.high[k], 1))]);
        obj(vec![("step", s(&self.step)), ("hand", s(&self.hand)), ("places", i(self.places as i64)), ("x_mm", pair(0)), ("y_mm", pair(1)), ("z_mm", pair(2)), ("tool", s("points straight down")),
            ("along_n", f(self.push)), ("across_n", f(self.side)), ("twist_nm", f(self.twist)), ("bend_nm", f(self.bend)), ("seconds", f(self.seconds))])
    }
}

/// The job itself, for any robot: each step with its hands, its tool, every place in space that the hand goes to, what
/// it feels there, and how much error the step stood in simulation.
pub fn job(needs: &Vec<Need>, stands: &Vec<Stands>, pairs: &Value, two: &Vec<Stands>, left: &Value, unsaid: &Value) -> Value {
    let error = |step: &str, from: &Vec<Stands>| {
        let mut out = Vec::new();
        for x in from {
            if x.step == step {
                let or_null = |z: Option<f64>| match z {
                    Some(z) => f(z),
                    None => Value::Null,
                };
                let name = match x.what.as_str() {
                    "mm" => "place_mm",
                    "lean" => "lean_deg",
                    _ => "stiffness_n_per_m",
                };
                out.push((name, obj(vec![("holds_to", or_null(x.holds_to())), ("first_fails_at", or_null(x.fails_at())), ("runs", i(x.tried()))])));
            }
        }
        obj(out)
    };
    let mut steps = Vec::new();
    for n in needs {
        let mut row = obj(vec![("step", s(&n.step)), ("hands_at_once", i(1)), ("tool", s(&n.tool)), ("path", Value::List(n.moves.clone())),
            ("hand_feels", obj(vec![("along_n", f(n.push)), ("across_n", f(n.side)), ("twist_nm", f(n.twist)), ("bend_nm", f(n.bend))])),
            ("seconds", f(n.seconds)), ("error_it_stands", error(&n.step, stands))]);
        if unsaid.has(&n.step) {
            row.set("not_worked_out", unsaid.at(&n.step).clone());
        }
        steps.push(row);
    }
    let mut both = Vec::new();
    for x in pairs.at("tasks").list() {
        let mut row = x.clone();
        row.set("error_it_stands", error(x.at("step").text(), two));
        both.push(row);
    }
    let mut rest = Vec::new();
    for (k, v) in left.fields() {
        rest.push(obj(vec![("step", s(k)), ("why", v.clone())]));
    }
    obj(vec![
        ("about", s("What the job asks of any robot. Worked out in simulation by a hand that goes where it is told; no robot is in these figures.")),
        ("frame", s("mm from the box's outer corner as it stands on the bench: x along its long side, y along its short side, z up from the bench. A place is where the tool's tip goes. Every tool points straight down and turns with the box, unless a step says otherwise. The board's and the lid's trays and the screw stand are where the bench of one arm has them (worlds/cell.json and worlds/build.json, layout). A robot with two hands has the trays at its two sides (worlds/any.json, bench). Moving a tray or the stand moves its own places by as much, and nothing else.")),
        ("path", s("Each point of a path is [x mm, y mm, z mm, seconds from the path's start, 1 while the tool holds something, push along the tool in N, turn of the tool from the box in degrees]. A hand that goes from point to point at an even speed is never more than 0.3 mm from the trial's own path. Where the push rises, the hand goes down until the push says stop, so another robot should stop on the push and not on the place. A path begins at the first place that the step's own tool goes to. The way there is the robot's own: at least 125 mm above the bench, which clears the posts around the box.")),
        ("freedom", s("6: three of place and three of turn, at each hand")),
        ("revision_b", Value::List(steps)),
        ("revision_a_two_hands", Value::List(both)),
        ("not_tried", Value::List(rest)),
    ])
}

/// A robot's file against what the work asks, before any simulation: what holds, what fails, what is not known.
pub fn paper(robot: &Value, needs: &Vec<Need>, stands: &Vec<Stands>, lid_kg: f64) -> Vec<(String, Did, String)> {
    let mut out = Vec::new();
    let (mut push, mut twist, mut bend): (f64, f64, f64) = (0.0, 0.0, 0.0);
    for n in needs {
        push = push.max(n.push).max(n.side);
        twist = twist.max(n.twist);
        bend = bend.max(n.bend);
    }
    let mut say = |what: &str, did: Did, why: String| out.push((String::from(what), did, why));
    let hands = robot.at("hands").fields();
    let mut least = 99;
    let mut wrist = f64::MAX;
    for (_, h) in hands {
        let links = h.at("links").list();
        least = least.min(links.len());
        for (k, x) in links.iter().enumerate() {
            if k + 3 >= links.len() && x.at("torque").is_number() {
                wrist = wrist.min(x.at("torque").num());
            }
        }
    }
    say("freedom", if least >= 6 { Did::Done } else { Did::Failed }, format!("{} joints in each arm; 6 are needed to hold a tool upright, turned as asked, at any place", least));
    if needs.is_empty() || wrist == f64::MAX {
        say("wrist torque", Did::Left, String::from(if needs.is_empty() { "what the work asks of a wrist was not worked out" } else { "its file gives no torque for a wrist joint" }));
    } else {
        let work = bend.max(twist);
        say("wrist torque", if wrist >= work { Did::Done } else { Did::Failed }, format!("the weakest of its last three joints gives {} N m; the work bends the wrist by up to {} N m and turns it by up to {} N m", fixed(wrist, 1), fixed(bend, 1), fixed(twist, 1)));
    }
    let figures = robot.at("figures");
    let known = |k: &str| figures.has(k) && figures.at(k).at("value").is_number();
    let heavy = lid_kg + 1.0;
    if known("payload_kg") {
        let has = figures.at("payload_kg").at("value").num();
        say("load", if has >= heavy { Did::Done } else { Did::Failed }, format!("{} kg by its maker; the lid with its tool is {} kg", fixed(has, 1), fixed(heavy, 1)));
    } else {
        say("load", Did::Left, format!("its maker's figure was not found; the lid with its tool is {} kg", fixed(heavy, 1)));
    }
    let mut finest: Option<(f64, String)> = None;
    for x in stands {
        if x.what == "mm" {
            let to = x.holds_to().unwrap_or(0.0);
            if finest.is_none() || to < finest.as_ref().map(|q| q.0).unwrap_or(0.0) {
                finest = Some((to, x.step.clone()));
            }
        }
    }
    if let Some((to, step)) = finest {
        if known("repeatability_mm") {
            let has = figures.at("repeatability_mm").at("value").num();
            say("precision", if has <= to { Did::Done } else { Did::Failed }, format!("it comes back to a place within {} mm by its maker; the finest step, {}, stands {} mm", fixed(has, 2), step, fixed(to, 2)));
        } else {
            say("precision", Did::Left, format!("no maker's figure was found; the finest step, {}, stands {} mm", step, fixed(to, 2)));
        }
    }
    out
}

pub fn word(d: Did) -> &'static str {
    match d {
        Did::Done => "holds",
        Did::Failed => "fails",
        Did::Left => "not known",
    }
}

/// Every step of a robot's whole runs at one size of error: done of tried, what stopped it, the hardest joint's steady
/// share of its torque, and the least room. The whole job is done when no step that was tried failed and the board is
/// out of the box again at the end, and the robot never left its plan because a joint was at its end stop. Steps that no run tries (the bench's) do not count, and are not in the list.
pub fn whole(rows: &Vec<Value>, l: &Limits, off_plan: f64) -> Vec<Value> {
    let mut keys: Vec<(String, f64, f64)> = Vec::new();
    for r in rows {
        let k = (String::from(r.at("robot").text()), r.at("mm").num(), r.at("err_mm").num());
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    let mut out = Vec::new();
    for k in &keys {
        let (mut tried, mut all, mut thrown, mut strays) = (0, 0, 0, 0);
        let mut steps: Vec<(String, i64, i64, Vec<String>, f64, f64)> = Vec::new();
        for r in rows {
            if r.at("robot").text() != k.0 || r.at("mm").num() != k.1 || r.at("err_mm").num() != k.2 {
                continue;
            }
            tried += 1;
            if !build::sound(r, l) {
                thrown += 1;
                continue;
            }
            let (mut good, mut out_again) = (true, false);
            if on(r, "off_plan_mm") > off_plan {
                good = false;
                strays += 1;
            }
            for phase in ["build", "teardown"] {
                for x in r.at(phase).list() {
                    let name = x.at("step").text();
                    let said = build::step(x, l);
                    if said.did == Did::Left {
                        continue;
                    }
                    let mut at = steps.len();
                    for (j, o) in steps.iter().enumerate() {
                        if o.0 == name {
                            at = j;
                        }
                    }
                    if at == steps.len() {
                        steps.push((String::from(name), 0, 0, Vec::new(), -1.0, 9.0e3));
                    }
                    let o = &mut steps[at];
                    o.1 += 1;
                    if said.did == Did::Done {
                        o.2 += 1;
                        out_again = out_again || name == "board out";
                    } else {
                        good = false;
                        if !o.3.contains(&said.why) {
                            o.3.push(said.why.clone());
                        }
                    }
                    if x.has("steady_share") {
                        o.4 = o.4.max(x.at("steady_share").num());
                    }
                    if x.has("near_mm") {
                        for (_, v) in x.at("near_mm").fields() {
                            o.5 = o.5.min(v.num());
                        }
                    }
                }
            }
            if good && out_again {
                all += 1;
            }
        }
        let mut each = Vec::new();
        for o in &steps {
            let mut whys = Vec::new();
            for w in &o.3 {
                whys.push(s(w));
            }
            each.push(obj(vec![("step", s(&o.0)), ("tried", i(o.1)), ("done", i(o.2)), ("why", Value::List(whys)), ("steady_torque_share", if o.4 >= 0.0 { f(round_to(o.4, 2)) } else { Value::Null }), ("least_room_mm", if o.5 < 9.0e3 { f(round_to(o.5, 0)) } else { Value::Null })]));
        }
        out.push(obj(vec![("robot", s(&k.0)), ("box_off_mm", f(k.1)), ("robot_error_mm", f(k.2)), ("runs", i(tried)), ("thrown_out", i(thrown)), ("whole_job_done", i(all)), ("left_its_plan", i(strays)), ("steps", Value::List(each))]));
    }
    out
}

/// Whether a stance file says that each hand gets to every place, and along the way between them.
pub fn stance(x: &Value) -> (bool, String) {
    let all = !x.at("followed").fields().is_empty() && x.at("followed").fields().iter().all(|(_, v)| v.list()[0].int() == v.list()[1].int());
    let mut said = Vec::new();
    for (side, v) in x.at("followed").fields() {
        said.push(format!("{} hand {} of {} moves", side, v.list()[0].int(), v.list()[1].int()));
    }
    if said.is_empty() {
        said.push(String::from("no place found from which it reaches them all"));
    }
    (all && x.at("least_room").num() > 0.0, said.join(", "))
}

/// The steps that a robot did by themselves, from a place that does not serve for all of them.
pub fn some(rows: &Vec<Value>, l: &Limits) -> Vec<(String, Did, String)> {
    let mut out: Vec<(String, Did, String)> = Vec::new();
    for r in rows {
        if r.has("broke") {
            out.push((String::from("all of them"), Did::Failed, String::from("the scene broke")));
            continue;
        }
        for x in r.at("steps").list() {
            let said = build::step(x, l);
            out.push((String::from(x.at("step").text()), said.did, said.why));
        }
    }
    out
}
