//! `bench/test.py`'s tests that build a hand-in or derive a device first, as `#[test]` functions: what went wrong in
//! the harness before, kept from going wrong again. Each checks what its Python twin checks, on the Rattle ports:
//! family/ builds and derives, gates/ judges completeness and the control board, faults/ plants a change,
//! circuit_stations/ writes a deck and engine/ rewrites a device for the twin's rig.
//!
//! `given/` holds copies of the live files bench/test.py reads, as they were on 21 December 2026 (the larger ones in
//! pieces of 30 kB, see `joined`): bench/reference.json, bench/last-night.json, bench/family.json, bench/kinds.json,
//! family/pins.json, bench/catalogue/parts.json, devices/micro-inverter.json, bench/functions.json, bench/board.json,
//! bench/circuit.json, bench/faults/faults.json, engine/engine.json, results/faults/set-1..3.json, and
//! gates/tests/limits.json (the default profile's limits, which matched `bench/spec.py limits` that day).
//!
//! `units` and `noise_has_a_margin` are in gates/bench/; `a_planted_number_keeps_its_source` in faults/tests/; the
//! scorecard's three in classspec/bench/.

use circuit_stations::deck::{write, Run};
use circuit_stations::design::Design;
use family::{build, derive, Given, Refused};
use gates::circuit::{Circuit, Kinds};
use gates::complete::{completeness, Functions};
use gates::roles::Roles;
use gates::small::{small, BoardFacts};
use gates::stations::Station;
use json::Json;

/// A file kept in pieces, joined again. Rattle can't yet prove a function that holds a string of much more than
/// 48 kB, so the copies of the larger files are in pieces of at most 30 kB.
macro_rules! joined {
    ($($piece:expr),+) => {{
        let mut whole = String::new();
        $(whole.push_str($piece);)+
        whole
    }};
}

fn parsed(text: &str) -> Json {
    match json::parse(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault),
    }
}

fn written(value: &Json) -> String {
    let mut out = String::new();
    value.write(&mut out);
    out
}

fn device() -> Json {
    parsed(&joined!(
        include_str!("given/micro-inverter.json.part1"),
        include_str!("given/micro-inverter.json.part2"),
        include_str!("given/micro-inverter.json.part3"),
        include_str!("given/micro-inverter.json.part4")
    ))
}

fn reference() -> Json {
    parsed(include_str!("given/reference.json"))
}

fn given() -> Given {
    let catalogue = parsed(&joined!(
        include_str!("given/catalogue.json.part1"),
        include_str!("given/catalogue.json.part2"),
        include_str!("given/catalogue.json.part3"),
        include_str!("given/catalogue.json.part4"),
        include_str!("given/catalogue.json.part5")
    ));
    Given {
        family: parsed(include_str!("given/family.json")),
        kinds: parsed(include_str!("given/kinds.json")),
        pins: parsed(include_str!("given/pins.json")),
        catalogue: match catalogue.get("parts") {
            Some(parts) => parts.clone(),
            None => panic!("the catalogue has no parts"),
        },
        reference: device(),
    }
}

/// `family.build(hand_in)`.
fn built(hand_in: &Json) -> Json {
    let given = given();
    let data = match given.read() {
        Ok(data) => data,
        Err(fault) => panic!("{}", fault),
    };
    match build(&data, hand_in) {
        Ok(device) => device,
        Err(Refused::Wrong(faults)) => panic!("refused: {}", faults.join("; ")),
        Err(Refused::Broken(fault)) => panic!("{}", fault),
    }
}

/// `family.derive(device)`.
fn derived(device: &Json) -> Json {
    let given = given();
    let data = match given.read() {
        Ok(data) => data,
        Err(fault) => panic!("{}", fault),
    };
    match derive(device, &data) {
        Ok(device) => device,
        Err(fault) => panic!("{}", fault),
    }
}

fn kinds() -> Kinds {
    match Kinds::from_json(&parsed(include_str!("given/kinds.json"))) {
        Ok(kinds) => kinds,
        Err(fault) => panic!("{}", fault),
    }
}

/// Which net, pin and type plays which part, from the given copies of bench/family.json and bench/circuit.json.
fn roles() -> Roles {
    match Roles::from_json(&parsed(include_str!("given/family.json")), &parsed(include_str!("given/circuit.json"))) {
        Ok(roles) => roles,
        Err(fault) => panic!("{}", fault),
    }
}

fn circuit(device: &Json) -> Circuit {
    match Circuit::new(device, &kinds(), &roles()) {
        Ok(circuit) => circuit,
        Err(fault) => panic!("{}", fault),
    }
}

/// `small.small(Circuit(device), ...)`: the control board's rules.
fn board_rules(device: &Json) -> Station {
    let facts = match BoardFacts::from_json(&parsed(include_str!("given/board.json"))) {
        Ok(facts) => facts,
        Err(fault) => panic!("{}", fault),
    };
    let limits = match gates::data::Given::from_json(&parsed(include_str!("given/limits.json"))) {
        Ok(limits) => limits,
        Err(fault) => panic!("{}", fault),
    };
    match small(&circuit(device), &facts, &limits) {
        Ok(station) => station,
        Err(fault) => panic!("{}", fault),
    }
}

/// `complete.completeness(Circuit(device))`: the share, and the functions a design fails without.
fn whole(device: &Json) -> (f64, Vec<String>) {
    let limits = match gates::data::Given::from_json(&parsed(include_str!("given/limits.json"))) {
        Ok(limits) => limits,
        Err(fault) => panic!("{}", fault),
    };
    let table = match Functions::from_json(&parsed(include_str!("given/functions.json"))) {
        Ok(table) => table,
        Err(fault) => panic!("{}", fault),
    };
    // The low line, as the given copy of bench/circuit.json holds it.
    let low_line = match gates::data::path(&parsed(include_str!("given/circuit.json")), &["stations", "stage", "low_mains"]).and_then(gates::data::number) {
        Ok(x) => x,
        Err(fault) => panic!("{}", fault),
    };
    match completeness(&circuit(device), &limits, &table, Some(low_line)) {
        Ok(found) => (found.share, found.fails()),
        Err(fault) => panic!("{}", fault),
    }
}

/// `faults.apply(device, edits)`, through faults/, which works on Python-exact JSON.
fn applied(device: &Json, edits: &str) -> Json {
    let facts = match pyjson::loads(include_str!("given/faults.json")) {
        Ok(file) => match faults::Facts::read(&file) {
            Ok(facts) => facts,
            Err(fault) => panic!("{}", fault),
        },
        Err(fault) => panic!("{}", fault.text()),
    };
    let (device, edits) = match (pyjson::loads(&written(device)), pyjson::loads(edits)) {
        (Ok(device), Ok(edits)) => (device, edits),
        _ => panic!("no JSON"),
    };
    match faults::apply(&device, &edits, &facts.edits) {
        Ok(changed) => parsed(&pyjson::dumps(&changed)),
        Err(fault) => panic!("{}", fault.text()),
    }
}

// ---- small helpers for objects ----

fn at<'a>(value: &'a Json, keys: &[&str]) -> &'a Json {
    let mut here = value;
    for key in keys {
        here = match here.get(key) {
            Some(next) => next,
            None => panic!("no {}", key),
        };
    }
    here
}

fn fields(value: &Json) -> Vec<(String, Json)> {
    match value {
        Json::Object(fields) => fields.clone(),
        _ => Vec::new(),
    }
}

fn text(value: &Json) -> String {
    match value {
        Json::Text(text) => text.clone(),
        _ => String::new(),
    }
}

/// `d[a][b]... = to`: a key already there keeps its place, a new one goes last.
fn set(value: &mut Json, keys: &[&str], to: Json) {
    if let Json::Object(fields) = value {
        let at = fields.iter().position(|(name, _)| name.as_str() == keys[0]);
        if keys.len() == 1 {
            match at {
                Some(at) => fields[at].1 = to,
                None => fields.push((String::from(keys[0]), to)),
            }
            return;
        }
        match at {
            Some(at) => set(&mut fields[at].1, &keys[1..], to),
            None => panic!("no {}", keys[0]),
        }
    }
}

fn names(value: &Json) -> Vec<String> {
    fields(value).into_iter().map(|(name, _)| name).collect()
}

// ---- bench/test.py ----

#[test]
fn the_reference_is_whole() {
    let (share, fails) = whole(&built(&reference()));
    assert!(share == 1.0 && fails.is_empty(), "{} {:?}", share, fails);
}

#[test]
fn last_night_lacks_its_relays() {
    let (_, fails) = whole(&built(&parsed(include_str!("given/last-night.json"))));
    assert!(fails.iter().any(|name| name.contains("contact")), "{:?}", fails);
}

#[test]
fn names_dont_matter() {
    // A hand-in may use a name that the control board uses too. The twin reads a dot in a name as a path.
    let hand_in = reference();
    let theirs = names(at(&hand_in, &["parts"]));
    let first = names(at(&built(&hand_in), &["parts"]));
    let board: Vec<String> = first
        .iter()
        .filter(|name| !theirs.contains(name))
        .map(|name| if name.ends_with("_B") { String::from(&name[..name.len() - 2]) } else { name.clone() })
        .collect();
    let mine: Vec<&String> = theirs.iter().filter(|name| name.starts_with('R')).collect();
    let others: Vec<&String> = board.iter().filter(|name| name.starts_with('R')).collect();
    let taken: Vec<(String, String)> = mine.iter().zip(others.iter()).map(|(a, b)| ((*a).clone(), (*b).clone())).collect();
    let renamed = Json::Object(
        fields(at(&hand_in, &["parts"]))
            .into_iter()
            .map(|(name, part)| match taken.iter().find(|(from, _)| *from == name) {
                Some((_, to)) => (to.clone(), part),
                None => (name, part),
            })
            .collect(),
    );
    let mut other = hand_in.clone();
    set(&mut other, &["parts"], renamed);
    let again = names(at(&built(&other), &["parts"]));
    assert!(!taken.is_empty() && again.len() == first.len() && !again.iter().any(|name| name.contains('.')), "{:?}", again);
}

#[test]
fn a_fuse_in_each_line() {
    // The trip station knows the neutral's relay by the terminal's net, so a fuse before it has to go.
    let mut hand_in = reference();
    let fuse = at(&hand_in, &["parts", "F1", "type"]).clone();
    set(&mut hand_in, &["parts", "F9"], parsed(&format!("{{\"type\": {}, \"pins\": {{\"1\": \"N\", \"2\": \"NG\"}}}}", written(&fuse))));
    for part in ["K2", "RV1"] {
        let pins: Vec<(String, Json)> = fields(at(&hand_in, &["parts", part, "pins"]))
            .into_iter()
            .map(|(pin, net)| if text(&net) == "N" { (pin, Json::Text(String::from("NG"))) } else { (pin, net) })
            .collect();
        set(&mut hand_in, &["parts", part, "pins"], Json::Object(pins));
    }
    let (one, two) = (at(&hand_in, &["parts", "K1", "pins", "C1"]).clone(), at(&hand_in, &["parts", "K1", "pins", "C2"]).clone());
    set(&mut hand_in, &["parts", "K1", "pins", "C1"], two);
    set(&mut hand_in, &["parts", "K1", "pins", "C2"], one);
    set(&mut hand_in, &["sense", "neutral"], Json::Text(String::from("NG")));
    let engine = parsed(include_str!("given/engine.json"));
    let told = match engine::stations::told_to_the_twin(&built(&hand_in), at(&engine, &["adapters", "trip"]), &kinds(), &roles()) {
        Ok(told) => told,
        Err(engine::ports::Refused(why)) => panic!("{}", why),
    };
    assert!(
        text(at(&told, &["parts", "K1", "pins", "C1"])) == "L"
            && text(at(&told, &["parts", "K2", "pins", "C1"])) == "N"
            && at(&told, &["parts"]).get("F9").is_none()
    );
}

#[test]
fn the_control_board_holds() {
    let device = device();
    let got = board_rules(&device);
    assert!(got.passes(), "{}", got.says);
    for edit in [
        "{\"op\": \"remove\", \"part\": \"R9\"}",
        "{\"op\": \"remove\", \"part\": \"D9\"}",
        "{\"op\": \"value\", \"part\": \"R22\", \"value\": \"200 mohm\"}",
    ] {
        let broken = board_rules(&applied(&device, &format!("[{}]", edit)));
        assert!(!broken.passes(), "{}", edit);
    }
}

/// The coil's rule judges the transistor's voltage and not a part (Bench version 2): 50 V, for this one.
#[test]
fn a_relays_coil_may_be_let_go_in_more_than_one_way() {
    let device = device();
    let without = "{\"op\": \"remove\", \"part\": \"D9\"}";
    let part = |name: &str, kind: &str, value: &str, a: &str, b: &str| {
        format!("{{\"op\": \"add\", \"part\": \"{}\", \"type\": \"{}\", \"value\": \"{}\", \"pins\": {{\"1\": \"{}\", \"2\": \"{}\"}}}}", name, kind, value, a, b)
    };
    let resistor = part("R90", "chip-0603", "68 ohm", "M12", "SN0");
    // A resistor and a capacitor: 27 V.
    let snubber = format!("[{}, {}, {}]", without, resistor, part("C90", "mlcc-25V", "10 uF", "SN0", "KD1"));
    let got = board_rules(&applied(&device, &snubber));
    assert!(got.passes(), "{}", got.says);
    // The same with too small a capacitor: 136 V. And a diode the wrong way round takes nothing.
    let small_one = format!("[{}, {}, {}]", without, resistor, part("C90", "mlcc-25V", "100 nF", "SN0", "KD1"));
    assert!(!board_rules(&applied(&device, &small_one)).passes());
    let backwards = "[{\"op\": \"pin\", \"part\": \"D9\", \"pin\": \"A\", \"net\": \"M12\"}, {\"op\": \"pin\", \"part\": \"D9\", \"pin\": \"K\", \"net\": \"KD1\"}]";
    assert!(!board_rules(&applied(&device, backwards)).passes());
}

#[test]
fn two_switches_may_share_a_place() {
    // A model put two switches beside each other at each place of the bridge, to keep them cool, and the harness
    // refused to build it.
    let hand_in = reference();
    let mut twice = hand_in.clone();
    for (name, part) in fields(at(&hand_in, &["parts"])) {
        if text(at(&part, &["type"])).starts_with("fet-high") {
            set(&mut twice, &["parts", &format!("{}X", name)], part.clone());
        }
    }
    let figure = |device: &Json| match gates::amount::si(at(device, &["filter", "bridge_resistance"])) {
        Ok(ohms) => ohms,
        Err(fault) => panic!("{}", fault),
    };
    let (one, two) = (figure(&built(&hand_in)), figure(&built(&twice)));
    assert!((one / two - 2.0).abs() < 0.01, "{} {}", one, two);
    // The circuit stations draw it too: on 22 December 2026 they counted its eight switches, and refused it as a bridge of
    // another shape. A bridge with a place missing is still refused.
    assert!(drawn(&built(&twice)).is_ok());
    let mut three = built(&hand_in);
    let one_of_them = fields(at(&three, &["parts"])).into_iter().find(|(_, part)| text(at(part, &["type"])).starts_with("fet-high")).map(|(name, _)| name);
    match one_of_them {
        Some(name) => set(&mut three, &["parts", name.as_str(), "type"], Json::Text(String::from("diode-clamp"))),
        None => panic!("the reference has no switch in its bridge"),
    }
    assert!(drawn(&three).is_err());
}

/// The circuit stations' deck of a device, or why they refuse it.
fn drawn(device: &Json) -> Result<(), String> {
    let facts = circuit_stations::facts::Facts::new(
        parsed(include_str!("given/circuit.json")),
        parsed(include_str!("given/family.json")),
        &parsed(include_str!("given/kinds.json")),
        parsed(include_str!("given/board.json")),
    )?;
    let design = Design::new(device, &facts)?;
    write(&design, &facts, &Run::new(&facts, 1.0 / 120.0)?, "a run").map(|_| ())
}

#[test]
fn the_faults_that_got_through_once() {
    // Every planted fault that the stations missed in three sets, and every sound change of them. No simulation: the
    // rules of the control board alone.
    let device = device();
    let mut seen = 0;
    for (name, file) in [
        ("set-1.json", include_str!("given/set-1.json")),
        ("set-2.json", include_str!("given/set-2.json")),
        ("set-3.json", include_str!("given/set-3.json")),
    ] {
        let kept = parsed(file);
        let missed: Vec<String> = match kept.get("missed") {
            Some(Json::List(ids)) => ids.iter().map(written).collect(),
            _ => Vec::new(),
        };
        let rows = match kept.get("rows") {
            Some(Json::List(rows)) => rows.clone(),
            _ => Vec::new(),
        };
        for row in rows {
            let sound = matches!(row.get("sound"), Some(Json::Bool(true)));
            if !sound && !missed.contains(&written(at(&row, &["id"]))) {
                continue;
            }
            seen += 1;
            let got = board_rules(&derived(&applied(&device, &written(at(&row, &["edits"])))));
            let broken: Vec<String> = got.findings.iter().filter(|f| !f.holds).map(|f| f.what.clone()).collect();
            assert!(broken.is_empty() == sound, "{} {} {:?}", name, written(at(&row, &["id"])), broken);
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_part_on_the_controls_ground_is_in_the_deck() {
    // C39 moved from HRET to GNDM, which a tie joins. The noise deck left it out, and refused a sound design.
    let facts = match circuit_stations::facts::Facts::new(
        parsed(include_str!("given/circuit.json")),
        parsed(include_str!("given/family.json")),
        &parsed(include_str!("given/kinds.json")),
        parsed(include_str!("given/board.json")),
    ) {
        Ok(facts) => facts,
        Err(fault) => panic!("{}", fault),
    };
    let device = device();
    let mut moved = device.clone();
    set(&mut moved, &["parts", "C39", "pins", "2"], Json::Text(String::from("GNDM")));
    let rows = |device: &Json| -> Vec<String> {
        let design = match Design::new(&derived(device), &facts) {
            Ok(design) => design,
            Err(fault) => panic!("{}", fault),
        };
        let mut run = match Run::new(&facts, 1.0 / 120.0) {
            Ok(run) => run,
            Err(fault) => panic!("{}", fault),
        };
        run.whole = false;
        let deck = match write(&design, &facts, &run, "a run") {
            Ok(deck) => deck,
            Err(fault) => panic!("{}", fault),
        };
        deck.text(2e-6, 0.01).split('\n').filter(|row| row.to_lowercase().contains("c39")).map(String::from).collect()
    };
    let (before, after) = (rows(&device), rows(&moved));
    assert!(before == after && !before.is_empty(), "{:?} {:?}", before, after);
}
