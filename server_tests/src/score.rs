//! The four score sets of tests/score.py (retired), made again from tries/score/ and judged by the session in process.
//!
//! Each board is made as score.py makes it, and every set's boards, written as score.py's `json.dumps` writes them,
//! have the sha256 that tries/score/sets.json gives (`made`). Then each is judged as score.py's `verdict` judges it,
//! and the sets are scored, printed and held to score.py's rule (`table`).

use crate::formula::{score, Share};
use crate::number::{add, int, mm, neg, number, of, read, same, sub, twice, write, Num, MM};
use crate::tries::{calls_of, empty, fields_of, get, held, list_of, parsed, text_of, updated, Server};
use json::Json;

pub struct Case {
    pub name: String,
    pub good: bool,
    pub edits: Vec<(String, Json)>,
    pub last: String,
}

fn obj(fields: Vec<(&str, Json)>) -> Json {
    json::object(fields)
}

fn txt(text: &str) -> Json {
    Json::Text(String::from(text))
}

fn flag(value: &Json) -> bool {
    match value {
        Json::Bool(b) => *b,
        _ => panic!("not true or false"),
    }
}

fn whole(value: &Json) -> i64 {
    let n = of(value);
    if n.float || n.micro % MM != 0 {
        panic!("not a whole number");
    }
    n.micro / MM
}

/// score.py's facts, from score.json.
pub struct Facts {
    pub kinds: Vec<String>,
    pub all: Json,
}

pub fn facts() -> Facts {
    let all = parsed(tries_data::score());
    let mut kinds = Vec::new();
    for kind in list_of(get(&all, "kinds")) {
        kinds.push(String::from(text_of(kind)));
    }
    Facts { kinds, all }
}

impl Facts {
    /// `apart(a, b)`, in nanometres.
    pub fn apart(&self, a: &str, b: &str) -> i64 {
        let table = get(&self.all, "apart");
        match get(table, a).get(b) {
            Some(value) => of(value).micro,
            None => of(get(get(table, b), a)).micro,
        }
    }

    pub fn edge(&self, a: &str) -> i64 {
        of(get(get(&self.all, "edges"), a)).micro
    }

    /// The change to the example that a board of the boards set has, by its name.
    fn change(&self, name: &str, good: bool) -> Json {
        for row in list_of(get(&self.all, if good { "good" } else { "bad" })) {
            let pair = list_of(row);
            if text_of(&pair[0]) == name {
                return pair[1].clone();
            }
        }
        panic!("no change {}", name);
    }
}

fn through(a: &str, b: &str) -> bool {
    (a == "low") != (b == "low")
}

/// score.py's `mm`: nanometres as `1.000000`.
fn mm_text(nm: i64) -> String {
    format!("{}.{:06}", nm / MM, nm % MM)
}

/// A shape's edit and its arguments in nanometres, as score.py's `plate`, `track` and `via` have them.
fn shape(kind: &str, at: &[i64]) -> (&'static str, Vec<(&'static str, i64)>) {
    match kind {
        "plate" => ("add_plate", vec![("x0", at[0]), ("y0", at[1]), ("x1", at[2]), ("y1", at[3])]),
        "via" => ("add_via", vec![("x", at[0]), ("y", at[1]), ("size", at[2]), ("drill", at[2] / 2 - 100_000)]),
        _ => ("add_track", vec![("x0", at[0]), ("y0", at[1]), ("x1", at[2]), ("y1", at[3]), ("width", at[4])]),
    }
}

/// score.py's `put`.
fn put(item: &(&'static str, Vec<(&'static str, i64)>), net: &str, side: &str) -> (String, Json) {
    let mut fields = Vec::new();
    for (key, nm) in &item.1 {
        fields.push((String::from(*key), number(mm(*nm))));
    }
    fields.push((String::from("net"), txt(net)));
    if item.0 != "add_via" {
        fields.push((String::from("side"), txt(side)));
    }
    (String::from(item.0), Json::Object(fields))
}

fn new_board(name: &str) -> (String, Json) {
    (String::from("new_board"), obj(vec![("name", txt(name)), ("width", number(int(100))), ("height", number(int(100)))]))
}

fn add_net(name: &str, kind: &str) -> (String, Json) {
    (String::from("add_net"), obj(vec![("name", txt(name)), ("kind", txt(kind))]))
}

/// score.py's `pair`.
fn pair(a: &str, b: &str, one: &(&'static str, Vec<(&'static str, i64)>), two: &(&'static str, Vec<(&'static str, i64)>), side: &str) -> Vec<(String, Json)> {
    vec![new_board("pair"), add_net("A", a), add_net("B", b), put(one, "A", "front"), put(two, "B", side)]
}

fn plate(x0: i64, y0: i64, x1: i64, y1: i64) -> (&'static str, Vec<(&'static str, i64)>) {
    shape("plate", &[x0, y0, x1, y1])
}

/// The limits set: drawn from score.json alone.
pub fn limits(f: &Facts) -> Vec<Case> {
    let mut out = Vec::new();
    let describe = String::from("describe");
    for i in 0..f.kinds.len() {
        for j in i..f.kinds.len() {
            let (a, b) = (f.kinds[i].as_str(), f.kinds[j].as_str());
            let least = f.apart(a, b);
            let one = plate(40 * MM, 40 * MM, 45 * MM, 50 * MM);
            for side in ["front", "back"] {
                for less in [0, 1] {
                    let two = plate(45 * MM + least - less, 40 * MM, 60 * MM, 50 * MM);
                    let good = less == 0 || (side == "back" && !through(a, b));
                    out.push(Case {
                        name: format!("{} and {}, {}, {} mm", a, b, side, mm_text(least - less)),
                        good,
                        edits: pair(a, b, &one, &two, side),
                        last: describe.clone(),
                    });
                }
            }
            if !through(a, b) {
                out.push(Case {
                    name: format!("{} across {} on the other face", a, b),
                    good: true,
                    edits: pair(a, b, &one, &one, "back"),
                    last: describe.clone(),
                });
            }
        }
    }
    for a in &f.kinds {
        let e = f.edge(a);
        for less in [0, 1] {
            let places = [
                ("left", [e - less, 40 * MM, 50 * MM, 50 * MM]),
                ("top", [40 * MM, e - less, 50 * MM, 50 * MM]),
                ("right", [40 * MM, 40 * MM, 100 * MM - e + less, 50 * MM]),
                ("bottom", [40 * MM, 40 * MM, 50 * MM, 100 * MM - e + less]),
            ];
            for (name, at) in places {
                out.push(Case {
                    name: format!("{} {} mm from the {} edge", a, mm_text(e - less), name),
                    good: less == 0,
                    edits: vec![new_board("edge"), add_net("A", a), put(&shape("plate", &at), "A", "front")],
                    last: describe.clone(),
                });
            }
        }
    }
    out
}

fn ints(value: &Json) -> Vec<i64> {
    let mut out = Vec::new();
    for item in list_of(value) {
        out.push(whole(item));
    }
    out
}

/// The shapes set: what score.py drew, from tries/score/shapes-N.json.
pub fn shapes() -> Vec<Case> {
    let mut out = Vec::new();
    for text in tries_data::shapes() {
        for row in list_of(&parsed(text)) {
            let row = list_of(row);
            let (a, b, side) = (text_of(&row[0]), text_of(&row[1]), text_of(&row[2]));
            let (one, two) = (list_of(&row[3]), list_of(&row[4]));
            let (kind_one, kind_two) = (text_of(&one[0]), text_of(&two[0]));
            let first = shape(kind_one, &ints(&Json::List(one[1..].to_vec())));
            let second = shape(kind_two, &ints(&Json::List(two[1..].to_vec())));
            let known = if flag(&row[7]) { "[known] " } else { "" };
            out.push(Case {
                name: format!("{}{} {} and {} {}, {}, {} mm from the limit", known, a, kind_one, b, kind_two, side, text_of(&row[6])),
                good: flag(&row[5]),
                edits: pair(a, b, &first, &second, side),
                last: String::from("describe"),
            });
        }
    }
    out
}

/// score.py's `recorded`: the example, each part with a footprint of its own that already has its turn.
pub fn recorded(example: &[(String, Json)]) -> Vec<(String, Json)> {
    let mut prints: Vec<(String, Json)> = Vec::new();
    let mut turns: Vec<(String, i64)> = Vec::new();
    for (tool, args) in example {
        if tool == "define_footprint" {
            prints.push((String::from(text_of(get(args, "name"))), get(args, "pads").clone()));
        }
        if tool == "place_part" {
            let turn = match args.get("turn") {
                Some(turn) => whole(turn),
                None => 0,
            };
            turns.push((String::from(text_of(get(args, "part"))), turn / 90));
        }
    }
    let mut out = Vec::new();
    for (tool, args) in example {
        if tool == "define_footprint" {
            continue;
        }
        let mut args = args.clone();
        if tool == "add_part" {
            let name = String::from(text_of(get(&args, "name")));
            let footprint = text_of(get(&args, "footprint"));
            let mut pads = Vec::new();
            let mut found = None;
            for (print, its) in &prints {
                if print == footprint {
                    found = Some(its);
                }
            }
            let mut turn = 0;
            for (part, t) in &turns {
                if *part == name {
                    turn = *t;
                }
            }
            for pad in list_of(found.expect("a footprint")) {
                let mut pad = pad.clone();
                for _ in 0..turn {
                    // pad.update(x=pad["y"], y=-pad["x"], w=pad["h"], h=pad["w"])
                    let x = of(get(&pad, "x"));
                    let new = obj(vec![("x", get(&pad, "y").clone()), ("y", number(neg(x))), ("w", get(&pad, "h").clone()), ("h", get(&pad, "w").clone())]);
                    pad = updated(&pad, &new);
                }
                pads.push(pad);
            }
            let own = format!("of-{}", name);
            args = updated(&args, &obj(vec![("footprint", txt(&own))]));
            out.push((String::from("define_footprint"), obj(vec![("name", txt(&own)), ("pads", Json::List(pads))])));
        }
        if tool == "place_part" {
            let mut kept = Vec::new();
            for (key, value) in fields_of(&args) {
                if key != "turn" {
                    kept.push((key.clone(), value.clone()));
                }
            }
            args = Json::Object(kept);
        }
        out.push((tool.clone(), args));
    }
    out
}

fn matches(args: &Json, which: &Json) -> bool {
    for (key, value) in fields_of(which) {
        match args.get(key) {
            Some(found) => {
                if !same(found, value) {
                    return false;
                }
            }
            None => return false,
        }
    }
    true
}

/// score.py's `having`, `without`, `pin`, `more` and `bare`, as score.json writes them.
pub fn changed(edits: &[(String, Json)], how: &Json) -> Vec<(String, Json)> {
    if let Some(having) = how.get("having") {
        let having = list_of(having);
        let (tool, which, new) = (text_of(&having[0]), &having[1], &having[2]);
        let hits = edits.iter().filter(|(t, a)| t == tool && matches(a, which)).count();
        assert!(hits == 1, "having {} matches {} edits", tool, hits);
        return edits.iter().map(|(t, a)| if t == tool && matches(a, which) { (t.clone(), updated(a, new)) } else { (t.clone(), a.clone()) }).collect();
    }
    if let Some(without) = how.get("without") {
        let without = list_of(without);
        let (tool, which) = (text_of(&without[0]), &without[1]);
        let kept: Vec<(String, Json)> = edits.iter().filter(|(t, a)| !(t == tool && matches(a, which))).cloned().collect();
        assert!(kept.len() + 1 == edits.len(), "without {} leaves {} of {}", tool, kept.len(), edits.len());
        return kept;
    }
    if let Some(pin) = how.get("pin") {
        let pin = list_of(pin);
        let (device, numbered, new) = (text_of(&pin[0]), text_of(&pin[1]), &pin[2]);
        let mut out = Vec::new();
        for (tool, args) in edits {
            if tool == "define_device" && text_of(get(args, "name")) == device {
                let mut pins = Vec::new();
                let mut found = false;
                for p in list_of(get(args, "pins")) {
                    if text_of(get(p, "number")) == numbered {
                        found = true;
                        pins.push(updated(p, new));
                    } else {
                        pins.push(p.clone());
                    }
                }
                assert!(found, "no pin {} of {}", numbered, device);
                out.push((tool.clone(), updated(args, &obj(vec![("pins", Json::List(pins))]))));
            } else {
                out.push((tool.clone(), args.clone()));
            }
        }
        return out;
    }
    if let Some(more) = how.get("more") {
        let mut out = edits.to_vec();
        out.extend(calls_of(more));
        return out;
    }
    if let Some(bare) = how.get("bare") {
        let device = text_of(bare);
        let mut out = Vec::new();
        for (tool, args) in edits {
            if tool == "define_device" && text_of(get(args, "name")) == device {
                let mut kept = Vec::new();
                for (key, value) in fields_of(args) {
                    if key == "sides" {
                        continue;
                    }
                    if key == "pins" {
                        let mut pins = Vec::new();
                        for p in list_of(value) {
                            let fields: Vec<(String, Json)> = fields_of(p).iter().filter(|(k, _)| k != "side").cloned().collect();
                            pins.push(Json::Object(fields));
                        }
                        kept.push((key.clone(), Json::List(pins)));
                    } else {
                        kept.push((key.clone(), value.clone()));
                    }
                }
                out.push((tool.clone(), Json::Object(kept)));
            } else {
                out.push((tool.clone(), args.clone()));
            }
        }
        return out;
    }
    edits.to_vec()
}

/// score.py's `moved`: the board across its diagonal, mirrored, and moved on a board larger by as much.
pub fn moved(edits: &[(String, Json)], flip: bool, mirror: bool, dx: Num, dy: Num) -> Vec<(String, Json)> {
    let mut wide = None;
    for (tool, args) in edits {
        if tool == "new_board" && wide.is_none() {
            wide = Some(of(get(args, "width")));
        }
    }
    let wide = wide.expect("a board");
    let point = |x: Num, y: Num, origin: bool| -> (Num, Num) {
        let x = if mirror { sub(if origin { wide } else { int(0) }, x) } else { x };
        let (x, y) = if flip { (y, x) } else { (x, y) };
        if origin { (add(x, dx), add(y, dy)) } else { (x, y) }
    };
    let mut out = Vec::new();
    for (tool, args) in edits {
        let mut args = args.clone();
        if tool == "new_board" {
            let (w, h) = if flip { (of(get(&args, "height")), of(get(&args, "width"))) } else { (of(get(&args, "width")), of(get(&args, "height"))) };
            args = updated(&args, &obj(vec![("width", number(add(w, twice(dx)))), ("height", number(add(h, twice(dy))))]));
        } else if tool == "add_plate" || tool == "add_track" {
            let (mut x0, mut y0) = point(of(get(&args, "x0")), of(get(&args, "y0")), true);
            let (mut x1, mut y1) = point(of(get(&args, "x1")), of(get(&args, "y1")), true);
            if tool == "add_plate" {
                if x1.micro < x0.micro {
                    std::mem::swap(&mut x0, &mut x1);
                }
                if y1.micro < y0.micro {
                    std::mem::swap(&mut y0, &mut y1);
                }
            }
            args = updated(&args, &obj(vec![("x0", number(x0)), ("y0", number(y0)), ("x1", number(x1)), ("y1", number(y1))]));
        } else if tool == "place_part" {
            let (x, y) = point(of(get(&args, "x")), of(get(&args, "y")), true);
            args = updated(&args, &obj(vec![("x", number(x)), ("y", number(y))]));
        } else if tool == "define_footprint" {
            let mut pads = Vec::new();
            for pad in list_of(get(&args, "pads")) {
                let (x, y) = point(of(get(pad, "x")), of(get(pad, "y")), false);
                let mut new = vec![("x", number(x)), ("y", number(y))];
                if flip {
                    new.push(("w", get(pad, "h").clone()));
                    new.push(("h", get(pad, "w").clone()));
                }
                pads.push(updated(pad, &obj(new)));
            }
            args = updated(&args, &obj(vec![("pads", Json::List(pads))]));
        }
        out.push((tool.clone(), args));
    }
    out
}

/// The boards set: the example with each change, as drawn and then turned, mirrored, moved and shuffled as score.py drew it.
pub fn boards(f: &Facts, example: &[(String, Json)]) -> Vec<Case> {
    let base = recorded(example);
    let mut out = Vec::new();
    for row in list_of(&parsed(tries_data::boards())) {
        let row = list_of(row);
        let (name, good, flip, mirror) = (text_of(&row[0]), flag(&row[1]), flag(&row[2]), flag(&row[3]));
        let (dx_text, dy_text) = match (&row[4], &row[5]) {
            (Json::Number(dx), Json::Number(dy)) => (dx.clone(), dy.clone()),
            _ => panic!("dx and dy are numbers"),
        };
        let board = moved(&changed(&base, &f.change(name, good)), flip, mirror, read(&dx_text), read(&dy_text));
        let (edits, at) = match &row[6] {
            Json::Null => (board, String::from("as drawn")),
            order => {
                let mut shuffled = Vec::new();
                for i in ints(order) {
                    shuffled.push(board[i as usize].clone());
                }
                let at = format!("{}{}moved {}, {}", if flip { "across, " } else { "" }, if mirror { "mirrored, " } else { "" }, dx_text, dy_text);
                (shuffled, at)
            }
        };
        out.push(Case { name: format!("{}, {}", name, at), good, edits, last: String::from("check") });
    }
    out
}

/// The example with edges of its plates moved: each change is [the edit's place, the side, its new value].
fn plates_moved(base: &[(String, Json)], changes: &Json) -> Vec<(String, Json)> {
    let mut edits = base.to_vec();
    for change in list_of(changes) {
        let change = list_of(change);
        let at = whole(&change[0]) as usize;
        let side = text_of(&change[1]);
        assert!(edits[at].0 == "add_plate");
        edits[at].1 = updated(&edits[at].1, &obj(vec![(side, change[2].clone())]));
    }
    edits
}

/// The nudged set: the example with some edges of its mains plates moved, as score.py drew them.
pub fn nudged(example: &[(String, Json)]) -> Vec<Case> {
    let base = recorded(example);
    let mut out = Vec::new();
    for text in tries_data::nudged() {
        for row in list_of(&parsed(text)) {
            let row = list_of(row);
            let edits = plates_moved(&base, &row[2]);
            out.push(Case { name: String::from(text_of(&row[0])), good: flag(&row[1]), edits, last: String::from("check") });
        }
    }
    out
}

/// The boards made by hand for the labelling geometry (tries/score/keeps.json): the example as the nudged boards start
/// from it, with edges of its plates moved and edits added at the end.
pub fn by_hand(example: &[(String, Json)]) -> Vec<Case> {
    let base = recorded(example);
    let mut out = Vec::new();
    for row in list_of(get(&parsed(tries_data::keeps()), "boards")) {
        let row = list_of(row);
        let mut edits = plates_moved(&base, &row[2]);
        for edit in list_of(&row[3]) {
            let edit = list_of(edit);
            edits.push((String::from(text_of(&edit[0])), edit[1].clone()));
        }
        out.push(Case { name: String::from(text_of(&row[0])), good: flag(&row[1]), edits, last: String::from("check") });
    }
    out
}

/// One board as tests/score.py's `json.dumps([name, good, edits, last], separators=(",", ":"))` writes it.
pub fn canonical(case: &Case, out: &mut String) {
    out.push('[');
    txt(&case.name).write(out);
    out.push_str(if case.good { ",true,[" } else { ",false,[" });
    let mut first = true;
    for (tool, args) in &case.edits {
        if !first {
            out.push(',');
        }
        first = false;
        out.push('[');
        txt(tool).write(out);
        out.push(',');
        args.write(out);
        out.push(']');
    }
    out.push_str("],");
    txt(&case.last).write(out);
    out.push_str("]\n");
}

/// How many boards a set has, and the sha256 of them all, to hold against tries/score/sets.json.
pub fn made(cases: &[Case]) -> (usize, String) {
    let mut text = String::new();
    for case in cases {
        canonical(case, &mut text);
    }
    (cases.len(), sha256::hex(text.as_bytes()))
}

/// What sets.json says of a set.
pub fn expected(title: &str) -> (usize, String) {
    let sets = parsed(tries_data::sets());
    let set = get(get(&sets, "sets"), title);
    (whole(get(set, "boards")) as usize, String::from(text_of(get(set, "sha256"))))
}

/// score.py's `verdict`: None if the server takes every edit and passes the last call, and its reason otherwise.
pub fn verdict(case: &Case) -> Option<String> {
    let mut server = held("board.jsonl");
    for (tool, args) in &case.edits {
        let (said, refused) = server.call(tool, args);
        if refused {
            return Some(said);
        }
    }
    let (said, refused) = server.call(&case.last, &empty());
    if refused {
        return Some(said);
    }
    if case.last == "describe" || said.contains("Every check passes") {
        None
    } else {
        Some(said)
    }
}

/// good, bad, misses, false alarms.
#[derive(Clone, Copy)]
pub struct Tally {
    pub good: u32,
    pub bad: u32,
    pub misses: u32,
    pub alarms: u32,
}

pub struct Wrong {
    pub title: String,
    pub kind: &'static str,
    pub name: String,
    pub why: String,
}

/// Judges a set, as score.py's main loop does. With `each`, prints every board's verdict.
pub fn judge(title: &str, cases: &[Case], wrong: &mut Vec<Wrong>, each: bool) -> Tally {
    let mut tally = Tally { good: 0, bad: 0, misses: 0, alarms: 0 };
    for case in cases {
        let why = verdict(case);
        if case.good {
            tally.good += 1;
        } else {
            tally.bad += 1;
        }
        if each {
            let said = match &why {
                Some(why) => why.replace('\n', " "),
                None => String::from("taken"),
            };
            println!("board\t{}\t{}\t{}\t{}", title, if case.good { "good" } else { "bad" }, case.name, said);
        }
        match why {
            Some(why) if case.good => {
                tally.alarms += 1;
                wrong.push(Wrong { title: String::from(title), kind: "false alarm", name: case.name.clone(), why });
            }
            None if !case.good => {
                tally.misses += 1;
                wrong.push(Wrong { title: String::from(title), kind: "miss", name: case.name.clone(), why: String::from("accepted") });
            }
            _ => {}
        }
    }
    tally
}

/// `f"{text:n}"` for a text: padded on the right.
fn left(text: &str, n: usize) -> String {
    let mut out = String::from(text);
    while out.chars().count() < n {
        out.push(' ');
    }
    out
}

/// `f"{value:>n}"`: padded on the left.
fn right(text: &str, n: usize) -> String {
    let mut out = String::new();
    let count = text.chars().count();
    let mut k = count;
    while k < n {
        out.push(' ');
        k += 1;
    }
    out.push_str(text);
    out
}

/// `float(score)` printed as `f"{x:.3f}"`: the float nearest the share, then Python's format.
fn shown(share: &Share) -> String {
    pyjson::fixed((share.top as f64) / (share.bottom as f64), 3)
}

/// score.py's `score`, which can't fail on a set's counts: each is under 2^32.
fn score_of(t: &Tally) -> Share {
    match score(t.good as u64, t.bad as u64, t.misses as u64, t.alarms as u64) {
        Some(share) => share,
        None => panic!("a set too large to score"),
    }
}

/// What score.py prints of the sets, and whether it passes: no miss and no false alarm but the known ones, and a
/// lazy checker scores 0 on each set.
pub fn table(sets: &[(String, Tally)], wrong: &[Wrong]) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut taken = 0;
    for w in wrong {
        if taken == 40 {
            break;
        }
        taken += 1;
        let why: String = w.why.replace('\n', " ").chars().take(150).collect();
        lines.push(format!("{}  {}: {}: {}", left(w.kind, 11), w.title, w.name, why));
    }
    lines.push(format!("{}{}{}{}{}{}", left("", 8), right("good", 6), right("bad", 6), right("misses", 8), right("false alarms", 14), right("score", 8)));
    let mut passes = true;
    let mut lowest: Option<Share> = None;
    for (title, t) in sets {
        let s = score_of(t);
        lines.push(format!(
            "{}{}{}{}{}{}",
            left(title, 8),
            right(&format!("{}", t.good), 6),
            right(&format!("{}", t.bad), 6),
            right(&format!("{}", t.misses), 8),
            right(&format!("{}", t.alarms), 14),
            right(&shown(&s), 8)
        ));
        // What the two lazy checkers would get on these same boards.
        let refuser = score_of(&Tally { misses: 0, alarms: t.good, ..*t });
        let accepter = score_of(&Tally { misses: t.bad, alarms: 0, ..*t });
        if refuser.top > 0 || accepter.top > 0 {
            lines.push(String::from("FAIL a checker that gives every board the same answer scores above 0"));
            return (lines, false);
        }
        lowest = match lowest {
            Some(low) if (low.top as u128) * (s.bottom as u128) <= (s.top as u128) * (low.bottom as u128) => Some(low),
            _ => Some(s),
        };
    }
    lines.push(String::from("To refuse every board scores 0 on each set, and so does to accept every board."));
    if let Some(low) = lowest {
        lines.push(format!("Score: {}, the lowest of the four", shown(&low)));
    }
    for w in wrong {
        if !(w.kind == "false alarm" && w.name.starts_with("[known]")) {
            passes = false;
        }
    }
    (lines, passes)
}
