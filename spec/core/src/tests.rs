//! The core's promises, on a small specification made here. No file and no Python is read.

use super::*;

const CLASS: &str = r#"{"hard": [{"id": "H5"}, {"id": "H9"}], "merit": [{"id": "M4"}, "not a row"],
 "settings_by_utility": {"read": "prose", "voltage": [{"when": "high", "Util A": "0.16 s", "Util B, fixed": "2 s"}]}}"#;
const COMMON: &str = r#"{"hard": [{"id": "C5"}]}"#;

fn limits_text(class_sha: &str) -> String {
    format!(
        r#"{{"class": "toy", "of": {{"file": "specification/classes/toy.json", "sha256": "{}"}},
 "profiles": {{
  "first": {{"title": "First utility", "column": "Util A", "rules": {{}}}},
  "second": {{"title": "Second utility", "column": "Util B", "rules": {{"far_time": ["2 s", "K", "second's own"], "extra": ["5 %", "E", "only the second"]}}}}
 }},
 "rules": {{"far_time": ["160 ms", "K", "the class, Table 2"], "hot": ["50 degC", "K", "M4 as written"]}},
 "bench": {{"drain": ["250 kohm", "E", "ours, a test"]}},
 "tables": {{"line": {{"values": [[150000.0, 66.0]]}}}},
 "rows": {{"far_time": "H5", "hot": "M4", "extra": "H9", "drain": "ours: a test", "line": "method: a line"}}}}"#,
        class_sha
    )
}

fn pin_text(class_sha: &str, common_sha: &str) -> String {
    format!(
        r#"{{"name": "Toy specification", "class": "toy", "rev": "class rev 0", "repository": "Someone/plugs",
 "commit": "abc1234", "files": {{"specification/classes/toy.json": "{}", "specification/common.json": "{}"}}}}"#,
        class_sha, common_sha
    )
}

fn toy() -> Spec {
    let class_sha = sha256::hex(CLASS.as_bytes());
    let pin = json::parse(&pin_text(&class_sha, &sha256::hex(COMMON.as_bytes()))).unwrap();
    let limits = limits_text(&class_sha);
    let files = vec![
        (String::from("specification/classes/toy.json"), CLASS.as_bytes().to_vec()),
        (String::from("specification/common.json"), COMMON.as_bytes().to_vec()),
    ];
    let checked = checked_line(&pin, 2);
    Spec::new(pin, limits.as_bytes(), "requirements/limits/toy.json", files, checked).unwrap()
}

fn refusal<T>(result: Result<T, Refused>) -> String {
    match result {
        Ok(_) => String::from("not refused"),
        Err(Refused(why)) => why,
    }
}

#[test]
fn a_limit_is_the_files_value_under_the_profile() {
    let spec = toy();
    assert!(spec.limit("far_time", None).unwrap() == 160.0 * 1e-3);
    assert!(spec.limit("far_time", Some("first")).unwrap() == 160.0 * 1e-3);
    // The profile's own rule is over the class's.
    assert!(spec.limit("far_time", Some("second")).unwrap() == 2.0);
    assert!(spec.limit("extra", Some("second")).unwrap() == 0.05);
    // The Bench's own figures come after the rules.
    assert!(spec.limit("drain", Some("second")).unwrap() == 250000.0);
    assert!(spec.limit("hot", None).unwrap() == 50.0);
}

#[test]
fn a_missing_key_is_refused_never_defaulted() {
    let spec = toy();
    assert!(refusal(spec.limit("cold", None)) == "the toy class has no limit 'cold'");
    // A profile's own rule is not the other profiles'.
    assert!(refusal(spec.limit("extra", Some("first"))) == "the toy class has no limit 'extra'");
    assert!(refusal(spec.table("missing")) == "the toy class has no table 'missing'");
}

#[test]
fn an_unknown_profile_is_refused() {
    let spec = toy();
    assert!(refusal(spec.limit("far_time", Some("third"))) == "no profile 'third' in the toy class; there are first, second");
    assert!(refusal(spec.compose(&json::parse("{}").unwrap(), Some("third"))).starts_with("no profile 'third'"));
}

#[test]
fn a_profiles_rules_keep_the_class_order_and_add_its_own_at_the_end() {
    let spec = toy();
    let rules = spec.rules(Some("second")).unwrap();
    let mut keys = Vec::new();
    for (key, _) in &rules {
        keys.push(key.clone());
    }
    assert!(keys == vec![String::from("far_time"), String::from("hot"), String::from("extra")]);
}

#[test]
fn a_design_with_its_own_rules_is_refused() {
    let spec = toy();
    let design = json::parse(r#"{"name": "d", "rules": {}}"#).unwrap();
    assert!(refusal(spec.compose(&design, None)).starts_with("the design file holds its own rules."));
}

#[test]
fn compose_writes_the_classs_rig_into_a_design_that_names_none() {
    let mut spec = toy();
    let bare = json::parse(r#"{"name": "d"}"#).unwrap();
    assert!(spec.compose(&bare, None).unwrap().get("rig").is_none());
    spec.carried.push((String::from("rig"), Json::Text(String::from("switched-load"))));
    let rig = |design: &Json| match spec.compose(design, None).unwrap().get("rig") {
        Some(Json::Text(rig)) => rig.clone(),
        _ => String::new(),
    };
    assert!(rig(&bare) == "switched-load");
    // A design whose power path isn't its class's names its own.
    assert!(rig(&json::parse(r#"{"name": "d", "rig": "flyback-bridge"}"#).unwrap()) == "flyback-bridge");
}

#[test]
fn the_program_is_put_together_from_the_files_that_hold_it() {
    let read = |text: &str| json::parse(text).unwrap();
    let said = read(r#"{"build": "b.json", "chip": "U1", "drives": {"stop": "OFF"}, "reads": {"panel": "P"}}"#);
    // The nets have other names than any device's here, and stand in another order.
    let board = read(r#"{"orders": {"about": "x", "g4": ["low", "B"], "g1": ["high", "A"], "s2": ["phase", 1], "s1": ["phase", 0],
        "g2": ["low", "A"], "g3": ["high", "B"], "k2": ["relay", "B"], "k1": ["relay", "A"]},
        "reads": {"about": "x", "ra": ["the line", "A"], "rb": ["neutral", "B"], "rc": ["the link", "C"]}}"#);
    let family = read(r#"{"roles": {"line": "A", "neutral": "B", "link": "C"}, "sense": {"current": "i", "heat": "t"}}"#);
    let made = crate::program::program(&said, Some(&board), Some(&family)).unwrap();
    assert!(python::dumps(&made) == python::dumps(&read(r#"{"build": "b.json", "chip": "U1",
        "drives": {"stop": "OFF", "switches": ["s1", "s2"], "legs": ["g1", "g2", "g3", "g4"], "relays": ["k1", "k2"]},
        "reads": {"panel": "P", "line": "ra", "neutral": "rb", "link": "rc", "current": "i", "heat": "t"}}"#)));
    // Without the files the class's own names stand alone, and the twin says what is missing.
    let alone = crate::program::program(&said, None, None).unwrap();
    assert!(alone.get("drives").unwrap().get("legs").is_none());
    // A name in both places, two nets for one order, and an order that isn't known are refused.
    let twice = read(r#"{"drives": {"relays": ["k1", "k2"]}, "reads": {}}"#);
    assert!(refusal(crate::program::program(&twice, Some(&board), Some(&family))).contains("program.drives names `relays`"));
    let two = read(r#"{"orders": {"a": ["phase", 0], "b": ["phase", 0]}}"#);
    assert!(refusal(crate::program::program(&said, Some(&two), Some(&family))).contains("to two nets"));
    let strange = read(r#"{"orders": {"a": ["phase", 7]}}"#);
    assert!(refusal(crate::program::program(&said, Some(&strange), Some(&family))).contains("an order that the composer doesn't know"));
}

#[test]
fn compose_adds_the_rules_and_each_carried_profiles_rules() {
    let spec = toy();
    let design = json::parse(
        r#"{"name": "d", "profiles": {"order": ["first", "second", "gone"], "first": {"trip": 1}, "second": {"trip": 2}, "gone": {"trip": 3}}}"#,
    )
    .unwrap();
    let out = spec.compose(&design, Some("second")).unwrap();
    let rules = out.get("rules").unwrap();
    assert!(python::str_of(rules.get("far_time").unwrap()) == "['2 s', 'K', \"second's own\"]");
    let carried = out.get("profiles").unwrap();
    assert!(python::dumps(carried.get("first").unwrap().get("rules").unwrap()) == "{}");
    assert!(carried.get("second").unwrap().get("rules").unwrap().get("extra").is_some());
    assert!(carried.get("gone").unwrap().get("rules").is_none());
    let against = out.get("graded_against").unwrap();
    assert!(python::str_of(against.get("profile").unwrap()) == "second");
    assert!(
        python::str_of(against.get("specification").unwrap())
            == "Toy specification, toy class rev 0, Someone/plugs@abc1234"
    );
    assert!(python::str_of(against.get("checked").unwrap()) == "checked: 2 files at Someone/plugs@abc1234, each by sha256");
    // The design itself is not changed.
    assert!(design.get("rules").is_none());
}

#[test]
fn a_design_of_another_class_is_refused() {
    let spec = toy();
    let same = json::parse(r#"{"name": "d", "class": "toy"}"#).unwrap();
    assert!(spec.compose(&same, None).unwrap().get("rules").is_some());
    let other = json::parse(r#"{"name": "d", "class": "smart-plug"}"#).unwrap();
    assert!(refusal(spec.compose(&other, None)) == "the design is of the smart-plug class, and this is the specification of the toy class");
}

#[test]
fn limits_of_another_class_are_refused() {
    let pin = json::parse(&pin_text("aa", "bb")).unwrap();
    let limits = json::parse(r#"{"class": "smart-plug", "of": {"file": "specification/classes/toy.json", "sha256": "aa"}}"#).unwrap();
    assert!(refusal(limits_agree(&pin, &limits, "l.json")) == "l.json is of the smart-plug class, and the pin names the toy class");
}

#[test]
fn a_file_with_another_sha256_is_refused() {
    let class_sha = sha256::hex(CLASS.as_bytes());
    let pin = json::parse(&pin_text(&class_sha, &sha256::hex(COMMON.as_bytes()))).unwrap();
    assert!(verify(&pin, "specification/classes/toy.json", &class_sha, CLASS.as_bytes()).is_ok());
    let changed = format!("{} ", CLASS);
    let why = refusal(verify(&pin, "specification/classes/toy.json", &class_sha, changed.as_bytes()));
    let want = format!(
        "specification/classes/toy.json at abc1234 has sha256 {}, and the pin says {}",
        python::first_chars(&sha256::hex(changed.as_bytes()), 12),
        python::first_chars(&class_sha, 12)
    );
    assert!(why == want);
}

#[test]
fn limits_read_from_another_file_are_refused() {
    let class_sha = sha256::hex(CLASS.as_bytes());
    let pin = json::parse(&pin_text(&class_sha, &sha256::hex(COMMON.as_bytes()))).unwrap();
    let limits = json::parse(&limits_text(&class_sha)).unwrap();
    assert!(limits_agree(&pin, &limits, "requirements/limits/toy.json").is_ok());
    let other = json::parse(&limits_text("0123456789abcdef")).unwrap();
    assert!(
        refusal(limits_agree(&pin, &other, "requirements/limits/toy.json"))
            == "requirements/limits/toy.json was read from specification/classes/toy.json with sha256 0123456789ab, and the pin names other files"
    );
    let none = json::parse("{}").unwrap();
    assert!(
        refusal(limits_agree(&pin, &none, "x.json")) == "x.json was read from None with sha256 None, and the pin names other files"
    );
}

#[test]
fn check_finds_no_problem_in_a_sound_specification() {
    let spec = toy();
    assert!(spec.problems().unwrap().is_empty());
}

#[test]
fn check_finds_each_kind_of_problem() {
    let class_sha = sha256::hex(CLASS.as_bytes());
    let pin = json::parse(&pin_text(&class_sha, &sha256::hex(COMMON.as_bytes()))).unwrap();
    let limits = format!(
        r#"{{"of": {{"file": "specification/classes/toy.json", "sha256": "{}"}},
 "profiles": {{"first": {{"column": "Util Q", "rules": {{"bad": ["fast", "K", "x"]}}}}}},
 "rules": {{"far_time": ["160 ms", "K", "x"], "unrowed": ["1 s", "K", "x"]}},
 "rows": {{"far_time": "H5 and H77", "bad": "Z"}}}}"#,
        class_sha
    );
    let files = vec![(String::from("specification/classes/toy.json"), CLASS.as_bytes().to_vec())];
    let spec = Spec::new(pin, limits.as_bytes(), "requirements/limits/toy.json", files, String::new()).unwrap();
    let problems = spec.problems().unwrap();
    let want = vec![
        "far_time names row H77, which the class does not have",
        "bad names row Z, which the class does not have",
        "unrowed names no row of the class, and is not marked ours or method",
        "first: bad: 'fast' is no amount",
        "profile first reads column 'Util Q', which settings_by_utility does not have",
    ];
    assert!(problems.len() == want.len());
    let mut i = 0;
    while i < want.len() {
        assert!(problems[i] == want[i]);
        i += 1;
    }
}

#[test]
fn the_limits_table_is_laid_out_as_python_lays_it_out() {
    let spec = toy();
    let (lines, stopped) = spec.limits_lines(Some("second")).unwrap();
    assert!(stopped.is_none());
    assert!(lines.len() == 4);
    assert!(lines[0] == "extra                    0.05                  5 %  H9         only the second");
    assert!(lines[1] == "far_time                 2                     2 s  H5         second's own");
    assert!(lines[2] == "hot                      50                50 degC  M4         M4 as written");
    assert!(lines[3] == "drain                    250000           250 kohm  ours: a test ours, a test");
}

#[test]
fn the_profiles_are_listed_in_order_with_the_default() {
    let spec = toy();
    let lines = spec.profiles_lines();
    assert!(lines[0] == "first            First utility  (default)  0 rules of its own");
    assert!(lines[1] == "second           Second utility  2 rules of its own");
}

#[test]
fn row_ids_are_found_as_python_finds_them() {
    assert!(row_ids("H5, H6") == vec![String::from("H5"), String::from("H6")]);
    assert!(row_ids("ABC12x M3") == vec![String::from("ABC12"), String::from("M3")]);
    assert!(row_ids("H").is_empty());
}
