//! Golden tests of the materials check, which need no Python.
//!
//! `given/` holds a copy of the files the check reads, as they were when the port was shown equal to check.py on
//! 21 December 2026: the device, its routed board, parts.json, market.json and check.json, the large ones in pieces
//! (see `joined`). `golden/expected.json` holds what check.py and add.py made of them then: the sha256 of each file
//! written and of the lines printed, the exit, and the last line of a fault. A change to the live files doesn't break
//! these tests.
//!
//! The first eight tests are `materials/test.py`'s, each checking what its twin checks.

use checks::board::{read_lines, replay, Board, Copper, Place};
use checks::report::{before, report, same_parts, tell};
use checks::weigh::weigh;
use checks::Facts;
use pyjson::Value;

/// A file kept in pieces, joined again. Rattle can't yet prove a function that holds a string of much more than
/// 48 kB, so the golden script cut each larger file into pieces of at most 30 kB.
macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn parsed(text: &str) -> Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault.text()),
    }
}

fn device() -> Value {
    parsed(&joined!(
        include_str!("given/micro-inverter.json.part1"),
        include_str!("given/micro-inverter.json.part2"),
        include_str!("given/micro-inverter.json.part3"),
        include_str!("given/micro-inverter.json.part4")
    ))
}

fn board_text() -> String {
    joined!(
        include_str!("given/board.jsonl.part1"),
        include_str!("given/board.jsonl.part2"),
        include_str!("given/board.jsonl.part3"),
        include_str!("given/board.jsonl.part4"),
        include_str!("given/board.jsonl.part5"),
        include_str!("given/board.jsonl.part6"),
        include_str!("given/board.jsonl.part7"),
        include_str!("given/board.jsonl.part8")
    )
}

fn board_of(text: &str) -> Board {
    match read_lines(text).and_then(|edits| replay(&edits)) {
        Ok(board) => board,
        Err(fault) => panic!("{}", fault),
    }
}

fn board() -> Board {
    board_of(&board_text())
}

fn parts() -> Value {
    parsed(&joined!(include_str!("given/parts.json.part1"), include_str!("given/parts.json.part2"), include_str!("given/parts.json.part3")))
}

fn market() -> Value {
    parsed(include_str!("given/market.json"))
}

fn facts() -> Facts {
    match Facts::read(&parsed(include_str!("given/check.json"))) {
        Ok(facts) => facts,
        Err(fault) => panic!("{}", fault),
    }
}

fn expected() -> Value {
    parsed(include_str!("golden/expected.json"))
}

fn sha(text: &str) -> String {
    sha256::hex(text.as_bytes())
}

fn text_at(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

/// `d[a][b]... = value`.
fn set(value: &mut Value, path: &[&str], to: Value) {
    if path.len() == 1 {
        value.put(path[0], to);
        return;
    }
    let mut inner = match value.get(path[0]) {
        Some(inner) => inner.clone(),
        None => panic!("no {}", path[0]),
    };
    set(&mut inner, &path[1..], to);
    value.put(path[0], inner);
}

/// `del d[a][b]...`.
fn remove(value: &mut Value, path: &[&str]) {
    if path.len() == 1 {
        if let Value::Object(fields) = value {
            fields.retain(|(name, _)| name.as_str() != path[0]);
        }
        return;
    }
    let mut inner = match value.get(path[0]) {
        Some(inner) => inner.clone(),
        None => panic!("no {}", path[0]),
    };
    remove(&mut inner, &path[1..]);
    value.put(path[0], inner);
}

/// A figure's first item changed, as `d[...][0] = text`.
fn figure(value: &mut Value, path: &[&str], text: &str) {
    let mut here = value.clone();
    for key in path {
        here = match here.get(key) {
            Some(next) => next.clone(),
            None => panic!("no {}", key),
        };
    }
    let mut items = match here {
        Value::List(items) => items,
        _ => panic!("not a figure"),
    };
    items[0] = Value::Text(String::from(text));
    set(value, path, Value::List(items));
}

fn texts(items: &[&str]) -> Value {
    Value::List(items.iter().map(|item| Value::Text(String::from(*item))).collect())
}

/// The first resistor of type chip-1206, as test.py's `small_board` takes it.
fn first_chip(device: &Value) -> String {
    match device.get("parts").and_then(|parts| parts.fields()) {
        Some(fields) => {
            for (name, part) in fields {
                if let Some(Value::Text(kind)) = part.get("type") {
                    if kind.as_str() == "chip-1206" {
                        return name.clone();
                    }
                }
            }
            panic!("no chip-1206")
        }
        None => panic!("no parts"),
    }
}

/// The small board of the golden cases: one resistor, two plates that overlap, a track, two vias and one taken away.
fn small_text(reference: &str, turn: &str) -> String {
    let lines = [
        String::from("{\"tool\": \"new_board\", \"args\": {\"name\": \"small\", \"width\": 10, \"height\": 10}}"),
        format!("{{\"tool\": \"add_part\", \"args\": {{\"name\": \"{}\", \"device\": \"chip-1206\", \"pins\": {{\"1\": \"A\", \"2\": \"B\"}}}}}}", reference),
        format!("{{\"tool\": \"place_part\", \"args\": {{\"part\": \"{}\", \"x\": 5, \"y\": 5.25, \"turn\": {}}}}}", reference, turn),
        String::from("{\"tool\": \"add_plate\", \"args\": {\"net\": \"A\", \"x0\": 4, \"y0\": 4, \"x1\": 0, \"y1\": 0, \"side\": \"back\"}}"),
        String::from("{\"tool\": \"add_plate\", \"args\": {\"net\": \"A\", \"x0\": 2, \"y0\": 2, \"x1\": 4, \"y1\": 4, \"side\": \"back\"}}"),
        String::from("{\"tool\": \"add_track\", \"args\": {\"net\": \"A\", \"x0\": 1, \"y0\": 8, \"x1\": 9.05, \"y1\": 2.3, \"width\": 0.45, \"side\": \"front\"}}"),
        String::from("{\"tool\": \"add_via\", \"args\": {\"net\": \"A\", \"x\": 7.5, \"y\": 7.5, \"size\": 1.2, \"drill\": 0.6}}"),
        String::from("{\"tool\": \"add_via\", \"args\": {\"net\": \"A\", \"x\": 2.5, \"y\": 7.5, \"size\": 1.0, \"drill\": 0.5}}"),
        String::from("{\"tool\": \"remove\", \"args\": {\"id\": \"via8\"}}"),
    ];
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

/// The device and the board of a golden case, as variants.py makes them.
fn case(name: &str) -> (Value, Board) {
    let mut d = device();
    let whole = board();
    if name == "potted" || name == "potted-before" {
        figure(&mut d, &["box", "potting"], "0.6 W/(m K)");
    }
    if name == "no-case" {
        remove(&mut d, &["case"]);
    }
    if name == "no-lid-no-floor" {
        remove(&mut d, &["box", "blocks", "lid"]);
        remove(&mut d, &["box", "blocks", "floor"]);
    }
    if name == "lid-under-gap" || name == "lid-drop-negative" {
        figure(&mut d, &["box", "above"], "0.5 mm");
        figure(&mut d, &["box", "blocks", "gap"], if name == "lid-under-gap" { "12 mm" } else { "2.9 mm" });
    }
    if name == "more-parts" {
        let first = match d.get("parts").and_then(|parts| parts.fields()) {
            Some(fields) => fields[0].1.clone(),
            None => panic!("no parts"),
        };
        set(&mut d, &["parts", "R999"], first);
    }
    if name.starts_with("small") {
        let reference = first_chip(&d);
        let part = match d.get("parts").and_then(|parts| parts.get(&reference)) {
            Some(part) => part.clone(),
            None => panic!("no part"),
        };
        set(&mut d, &["parts"], Value::Object(vec![(reference.clone(), part)]));
        set(&mut d, &["box", "blocks", "parts"], texts(&[&reference]));
        set(&mut d, &["box", "blocks", "floor"], texts(&[]));
        set(&mut d, &["box", "blocks", "lid"], texts(&[&reference]));
        if name == "small-potted" {
            set(&mut d, &["box", "potting"], texts(&["1 W/(m K)", "K", "x"]));
        }
        let turn = match name {
            "small-turn180" => "180",
            "small-turn270" => "270",
            "small-turn-90" => "-90",
            "small-turn450" => "450",
            _ => "90",
        };
        return (d, board_of(&small_text(&reference, turn)));
    }
    (d, whole)
}

/// What check.py writes and prints for a case, or the last line of its fault.
fn run(name: &str, args: &Value) -> Result<(String, String), String> {
    let facts = facts();
    let (d, b) = case(name);
    let words: Vec<String> = match args.items() {
        Some(items) => items.iter().map(pyjson::str_of).collect(),
        None => Vec::new(),
    };
    let mut count = facts.count;
    let mut old = false;
    let mut i = 0;
    while i < words.len() {
        if words[i] == "--count" {
            count = pyjson::args::python_float(&words[i + 1]).unwrap_or(0.0);
        }
        if words[i] == "--before" {
            old = words[i + 1].ends_with("materials-filled.json");
            if !old && !words[i + 1].ends_with("materials.json") {
                panic!("an earlier file this test doesn't have");
            }
        }
        i += 2;
    }
    let in_board: Vec<String> = b.parts.iter().map(|(name, _)| name.clone()).collect();
    let in_device: Vec<String> = match d.get("parts").and_then(|parts| parts.fields()) {
        Some(fields) => fields.iter().map(|(name, _)| name.clone()).collect(),
        None => Vec::new(),
    };
    if let Some(why) = same_parts(&in_board, &in_device) {
        return Err(why);
    }
    let (pile, measured) = weigh(&d, &b, &parts(), &facts)?;
    let mut result = report(&d, &pile, &measured, &market(), count, &facts)?;
    if words.iter().any(|w| w == "--before") {
        // before-same reads the kept materials.json, which was made with the box open: as in filled.json with
        // potted false, which gives the empty line.
        let earlier = if old {
            parsed(include_str!("given/filled.json"))
        } else {
            parsed("{\"mass\": 1, \"measured\": {\"potted\": false}, \"stream\": {\"share\": 1}}")
        };
        result.put("before", Value::Text(before(&earlier, &measured)?));
    }
    let printed: String = tell(&result).iter().map(|line| format!("{}\n", line)).collect();
    Ok((format!("{}\n", pyjson::dumps_indent(&result, 1)), printed))
}

fn base_report() -> Value {
    let facts = facts();
    let (d, b) = case("base");
    let (pile, measured) = match weigh(&d, &b, &parts(), &facts) {
        Ok(weighed) => weighed,
        Err(fault) => panic!("{}", fault),
    };
    match report(&d, &pile, &measured, &market(), facts.count, &facts) {
        Ok(result) => result,
        Err(fault) => panic!("{}", fault),
    }
}

// ---- materials/test.py ----

fn plate(x0: f64, y0: f64, x1: f64, y1: f64, side: &str) -> Copper {
    let args = parsed(&format!(
        "{{\"net\": \"A\", \"x0\": {}, \"y0\": {}, \"x1\": {}, \"y1\": {}, \"side\": \"{}\"}}",
        pyjson::float_repr(x0),
        pyjson::float_repr(y0),
        pyjson::float_repr(x1),
        pyjson::float_repr(y1),
        side
    ));
    Copper { kind: String::from("plate"), id: String::from("p"), args }
}

/// test.py's `small_board`: 10 x 10 mm with one resistor and what else is asked.
fn small_board(copper: Vec<Copper>) -> Board {
    let d = device();
    let reference = first_chip(&d);
    let kind = match board().type_of(&reference) {
        Some(kind) => kind,
        None => panic!("the board has no {}", reference),
    };
    Board {
        w: 10.0,
        h: 10.0,
        name: String::from("small"),
        places: vec![(reference.clone(), Place { x: 5.0, y: 5.0, turn: 0 })],
        copper,
        parts: vec![(reference, kind)],
    }
}

fn back_count(copper: Vec<Copper>) -> usize {
    match checks::grid::draw(&device(), &small_board(copper), &facts()) {
        Ok(drawn) => drawn.sides.back.count(),
        Err(fault) => panic!("{}", fault),
    }
}

#[test]
fn copper_counts_once() {
    let grid = facts().grid;
    let bare = back_count(vec![]);
    let one = back_count(vec![plate(0.0, 0.0, 4.0, 4.0, "back")]);
    let two = back_count(vec![plate(0.0, 0.0, 4.0, 4.0, "back"), plate(2.0, 2.0, 4.0, 4.0, "back")]);
    assert!(bare == 0 && (one as f64 * grid * grid - 16.0).abs() < 1e-9 && two == one, "{} {} {}", bare, one, two);
}

#[test]
fn the_board_agrees_with_another_count() {
    // Shapely's union of the same shapes gave 46.4 and 13.3 cm2 on 20 December 2026.
    let grid = facts().grid;
    let drawn = match checks::grid::draw(&device(), &board(), &facts()) {
        Ok(drawn) => drawn,
        Err(fault) => panic!("{}", fault),
    };
    for (count, other) in [(drawn.sides.front.count(), 46.4), (drawn.sides.back.count(), 13.3)] {
        let area = count as f64 * grid * grid / 100.0;
        assert!((area / other - 1.0).abs() < 0.03, "{} against {}", area, other);
    }
}

#[test]
fn each_part_closes() {
    let facts = facts();
    let table = parts();
    for (kind, entry) in table.fields().unwrap_or(&Vec::new()) {
        let materials = entry.get("materials").and_then(|m| m.fields()).cloned().unwrap_or_default();
        let mut total = 0.0;
        for (_, v) in &materials {
            let items = v.items().cloned().unwrap_or_default();
            let mg = pyjson::number(&items[0]).map(|n| n.float()).unwrap_or(-1.0);
            total += mg;
            assert!(mg >= 0.0 && facts.off_of(&pyjson::str_of(&items[1])).is_ok() && items[2].truthy(), "{}", kind);
        }
        let mass = entry.get("mass_mg").and_then(|m| m.items()).map(|items| pyjson::number(&items[0]).map(|n| n.float()).unwrap_or(0.0)).unwrap_or(0.0);
        // A place on the board with nothing fitted weighs nothing, and holds nothing.
        assert!((total - mass).abs() <= 0.05 * mass, "{} {} {}", kind, total, mass);
    }
}

#[test]
fn each_kind_is_there() {
    let d = device();
    let table = parts();
    for (name, part) in d.get("parts").and_then(|p| p.fields()).cloned().unwrap_or_default() {
        let kind = pyjson::str_of(part.get("type").unwrap_or(&Value::Null));
        assert!(table.get(&kind).is_some(), "{} is a {}, which parts.json lacks", name, kind);
    }
    let mut b = board();
    let reference = b.places[0].0.clone();
    let kind = b.type_of(&reference).unwrap_or_default();
    for slot in b.parts.iter_mut() {
        if slot.0 == reference {
            slot.1 = String::from("nobody-knows-it");
        }
    }
    let mut d = d;
    let same = d.get("types").and_then(|t| t.get(&kind)).cloned().unwrap_or(Value::Null);
    set(&mut d, &["types", "nobody-knows-it"], same);
    match weigh(&d, &b, &table, &facts()) {
        Err(fault) => assert!(fault.starts_with("ValueError"), "{}", fault),
        Ok(_) => panic!("a part that nobody weighed counted as nothing"),
    }
}

#[test]
fn nothing_is_lost() {
    let facts = facts();
    let (d, b) = case("base");
    let (pile, _) = match weigh(&d, &b, &parts(), &facts) {
        Ok(weighed) => weighed,
        Err(fault) => panic!("{}", fault),
    };
    let whole: f64 = pile.rows.iter().map(|row| row.grams.v).sum();
    for key in ["place", "stuff", "what"] {
        let cells = match pile.by(key, &|_| true, &facts) {
            Ok(cells) => cells,
            Err(fault) => panic!("{}", fault),
        };
        let sum: f64 = cells.iter().map(|(_, c)| c.grams.v).sum();
        assert!((sum - whole).abs() < 1e-6 * whole, "{}", key);
    }
    assert!(pile.rows.iter().all(|row| facts.off_of(&row.mark).is_ok() && !row.source.is_empty()));
}

#[test]
fn devices_add_up() {
    let one = base_report();
    let whole = checks::add::add(&[(3.0, one.clone())]).map(|w| w.0);
    let twice = checks::add::add(&[(1.0, one.clone()), (2.0, one.clone())]).map(|w| w.0);
    let (whole, twice) = match (whole, twice) {
        (Ok(a), Ok(b)) => (a, b),
        _ => panic!("add refused"),
    };
    let grams = |v: &Value, metal: &str, key: &str| -> f64 {
        v.get("metals").and_then(|m| m.get(metal)).and_then(|c| c.get(key)).and_then(pyjson::number).map(|n| n.float()).unwrap_or(f64::NAN)
    };
    assert!((grams(&whole, "copper", "grams") - 3.0 * grams(&one, "copper", "grams")).abs() < 1e-9);
    for (metal, _) in whole.get("metals").and_then(|m| m.fields()).cloned().unwrap_or_default() {
        for key in ["grams", "least", "most"] {
            assert!((grams(&whole, &metal, key) - grams(&twice, &metal, key)).abs() < 1e-9, "{} {}", metal, key);
        }
    }
    assert!(pyjson::dumps(whole.get("devices").unwrap_or(&Value::Null)) == pyjson::dumps(twice.get("devices").unwrap_or(&Value::Null)));
}

#[test]
fn a_list_is_read_as_it_is_written() {
    let lists = match checks::report::critical(&market(), &facts()) {
        Ok(lists) => lists,
        Err(fault) => panic!("{}", fault),
    };
    let on = |metal: &str| -> Option<Vec<String>> { lists.iter().find(|(m, _)| m.as_str() == metal).map(|(_, l)| l.clone()) };
    assert!(on("copper").map(|l| l.iter().any(|n| n == "canada")).unwrap_or(false));
    assert!(on("gold").is_none());
    assert!(on("silver") == Some(vec![String::from("usa")]));
}

#[test]
fn prices_have_a_day_and_a_place() {
    let facts = facts();
    for (metal, entry) in market().get("prices").and_then(|p| p.fields()).cloned().unwrap_or_default() {
        assert!(
            entry.get("date").map(|d| d.truthy()).unwrap_or(false)
                && text_at(&entry, "url").starts_with("https://")
                && facts.off_of(&text_at(&entry, "mark")).is_ok(),
            "{}",
            metal
        );
    }
}

// ---- equal to check.py and add.py ----

#[test]
fn each_case_is_pythons() {
    let golden = expected();
    let cases = golden.get("cases").and_then(|c| c.fields()).cloned().unwrap_or_default();
    let mut wrong: Vec<String> = Vec::new();
    for (name, want) in &cases {
        let args = want.get("args").cloned().unwrap_or(Value::List(Vec::new()));
        match run(name, &args) {
            Ok((file, printed)) => {
                if Some(sha(&file)) != want.get("json").and_then(|j| j.as_text().map(String::from)) {
                    wrong.push(format!("{}: materials.json is not the Python's", name));
                }
                if sha(&printed) != text_at(want, "printed") {
                    wrong.push(format!("{}: prints {}", name, printed));
                }
            }
            Err(fault) => {
                if fault != text_at(want, "error") {
                    wrong.push(format!("{}: {} where Python says {}", name, fault, text_at(want, "error")));
                }
            }
        }
    }
    for line in &wrong {
        eprintln!("{}", line);
    }
    assert!(wrong.is_empty() && cases.len() == 17);
}

#[test]
fn each_sum_is_pythons() {
    let golden = expected();
    let mut wrong: Vec<String> = Vec::new();
    let report_of = |name: &str| -> Value {
        match run(name, &Value::List(Vec::new())) {
            Ok((file, _)) => parsed(&file),
            Err(fault) => panic!("{}", fault),
        }
    };
    let adds = golden.get("add").and_then(|a| a.fields()).cloned().unwrap_or_default();
    for (name, want) in &adds {
        let mut pairs = Vec::new();
        for word in want.get("files").and_then(|f| f.items()).cloned().unwrap_or_default() {
            let word = pyjson::str_of(&word);
            let at = word.find('=').unwrap_or(0);
            let count = pyjson::args::python_float(&word[..at]).unwrap_or(f64::NAN);
            let file = &word[at + 1..];
            pairs.push((count, report_of(&file[..file.len() - 5])));
        }
        match checks::add::add(&pairs) {
            Ok((whole, lines)) => {
                if sha(&format!("{}\n", pyjson::dumps_indent(&whole, 1))) != text_at(want, "json") {
                    wrong.push(format!("{}: the sum is not the Python's", name));
                }
                let printed: String = lines.iter().map(|line| format!("{}\n", line)).collect();
                if sha(&printed) != text_at(want, "printed") {
                    wrong.push(format!("{}: prints {}", name, printed));
                }
            }
            Err(fault) => wrong.push(format!("{}: {}", name, fault)),
        }
    }
    for line in &wrong {
        eprintln!("{}", line);
    }
    assert!(wrong.is_empty() && adds.len() == 3);
}

#[test]
fn a_word_is_read_as_re_reads_it() {
    // `re.match(re.escape(word) + r'\b', name)` in Python 3.13, as check.py reads a list's minerals; `named` is the
    // proved check (src/listed.rt) that the port uses instead. The last four rows hold a letter past ASCII, which both
    // read as a letter.
    let cases = [
        ("copper", "copper", true),
        ("copper", "copper ore", true),
        ("copper", "coppers", false),
        ("copper", "copper_x", false),
        ("copper", "copper-zinc", true),
        ("copper", "cop", false),
        ("copper", "", false),
        ("", "copper", true),
        ("", " copper", false),
        ("", "", false),
        ("rare earth (", "rare earth (x", true),
        ("rare earth (", "rare earth ( x", false),
        ("pgm", "pgm1", false),
        ("pgm", "pgm.", true),
        ("tin", "tinstone", false),
        ("tin", "tin, ore", true),
        ("x.", "x.y", true),
        ("x.", "x. y", false),
        ("u", "u9", false),
        ("lithium", "lithium", true),
        ("li", "lithium", false),
        ("nickel", "nickel\n", true),
        ("silver", "Silver", false),
        ("a+b", "a+b+c", true),
        ("a+b", "a+bc", false),
        ("tin", "tin\u{e9}", false),
        ("tin", "tin \u{e9}", true),
        ("\u{e9}", "\u{e9}a", false),
        ("\u{e9}", "\u{e9} a", true),
    ];
    for (word, name, want) in cases {
        assert!(checks::listed::named(word.as_bytes(), name.as_bytes()) == want, "{:?} in {:?}", word, name);
    }
}
