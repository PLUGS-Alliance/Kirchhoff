//! The engine's promises on ports held in memory: a small specification, a small engine.json, a twin that answers
//! from a table, and a store that keeps its files in a list. No file is read and no program is started.

use super::builder;
use super::config::Config;
use super::grade::{grade, kind, Ask};
use super::pinned::Pinned;
use super::ports::{Builder, Clock, Programs, Ran, Refused, Store, Tell};
use super::seal::{Sealed, Unsealed};
use super::stamp;
use json::Json;
use spec_core::Spec;

const CLASS: &str = r#"{"hard": [{"id": "H5"}], "merit": [{"id": "M4"}]}"#;
const COMMON: &str = r#"{"hard": [{"id": "C5"}]}"#;

const ENGINE: &str = r#"{
 "version": {"bench": 2},
 "design": {"device_has": ["types", "nets"]},
 "adapters": {"twin": {"program": "twin", "answer": "findings-{base}.json", "base_ends_at": "-", "keep_said": 12}},
 "score": {}, "bill": {},
 "stamp": {"graders": ["bench/*.py"], "class_graders": ["files.circuit", "worlds"], "pool_files": ".json",
  "tests": "requirements/{class}.json", "digits": 12},
 "proved": {"graders": [
  {"crate": "//engine:engine", "state": "checked", "proved": "the stamp's checks", "in": ["device", "hand-in"]},
  {"crate": "//engine:adapters", "state": "not proved", "why": "it reads files", "in": ["device", "hand-in"]}]}
}"#;

/// The class file of the toy class: what the engine runs for a design of it, and its files.
const TOY_CLASS: &str = r#"{"class": "toy",
 "stations": {"device": {"by": "twin", "run": ["first-quick", "second"]}, "hand-in": {"run": [], "completeness": "gates"},
  "list": "bench/stations.json"},
 "files": {"weights": "bench/weights.json"}, "worlds": {"design": "worlds/toy.json"}, "pool": ["pool"]}"#;

fn limits_text(class_sha: &str) -> String {
    format!(
        r#"{{"class": "toy", "of": {{"file": "specification/classes/toy.json", "sha256": "{}"}},
 "profiles": {{"first": {{"title": "First utility", "rules": {{}}}}}},
 "rules": {{"far_time": ["160 ms", "K", "the class"], "hot": ["50 degC", "K", "M4"]}},
 "bench": {{}}, "tables": {{}}, "rows": {{"far_time": "H5", "hot": "M4"}}}}"#,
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

fn toy() -> Pinned {
    let class_sha = sha256::hex(CLASS.as_bytes());
    let pin = json::parse(&pin_text(&class_sha, &sha256::hex(COMMON.as_bytes()))).unwrap();
    let limits = limits_text(&class_sha);
    let files = vec![
        (String::from("specification/classes/toy.json"), CLASS.as_bytes().to_vec()),
        (String::from("specification/common.json"), COMMON.as_bytes().to_vec()),
    ];
    let checked = spec_core::checked_line(&pin, 2);
    let spec = Spec::new(pin.clone(), limits.as_bytes(), "requirements/limits/toy.json", files, checked).unwrap();
    Pinned { spec, pin }
}

/// The world in memory: files by path, the ledger of inputs, a twin that answers from a table, a clock and a log.
struct World {
    files: Vec<(String, Vec<u8>)>,
    ledger: Vec<(String, String)>,
    /// For each station: the findings file the twin writes, if any, and what it says on standard error.
    twin: Vec<(String, Option<String>, String)>,
    now: f64,
    said: String,
    ran: Vec<String>,
}

impl World {
    fn new() -> World {
        let mut world = World { files: Vec::new(), ledger: Vec::new(), twin: Vec::new(), now: 0.0, said: String::new(), ran: Vec::new() };
        world.put("engine/engine.json", ENGINE);
        world.put("classes/toy.json", TOY_CLASS);
        world.put("worlds/toy.json", "{}");
        world.put("engine/BUILD.bazel", "rattle_library(\n    name = \"engine\",\n)\n\nrattle_library(\n    name = \"adapters\",\n    proved = False,\n)\n");
        world.put("bench/grade.py", "print('a grader')\n");
        world.put("bench/score.py", "print('another')\n");
        world.put("bench/weights.json", "{\"index\": {\"loss\": 1.0}}");
        world.put("requirements/toy.json", "{\"rows\": []}");
        world.put("pool/a/one.json", "{}");
        world.put("pool/two.json", "[]");
        world.put("pool/notes.txt", "not in the pool");
        world.put("designs/device.json", "{\"name\": \"toy device\", \"types\": {}, \"nets\": {}, \"parts\": {}}");
        world.put("designs/hand-in.json", "{\"name\": \"toy hand-in\", \"parts\": {\"Q1\": \"x\"}}");
        world
    }

    fn put(&mut self, path: &str, text: &str) {
        self.files.push((String::from(path), text.as_bytes().to_vec()));
    }

    fn find(&self, path: &str) -> Option<Vec<u8>> {
        for (name, bytes) in &self.files {
            if name.as_str() == path {
                return Some(bytes.clone());
            }
        }
        None
    }
}

impl Store for World {
    fn input(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        let Some(bytes) = self.find(path) else {
            return Err(Refused(format!("{} can't be read", path)));
        };
        let hash = sha256::hex(&bytes);
        let mut seen = false;
        for (name, _) in &self.ledger {
            if name.as_str() == path {
                seen = true;
            }
        }
        if !seen {
            self.ledger.push((String::from(path), hash));
        }
        Ok(bytes)
    }

    fn hashed(&mut self, path: &str) -> Result<Vec<u8>, Refused> {
        match self.find(path) {
            Some(bytes) => Ok(bytes),
            None => Err(Refused(format!("{} can't be read", path))),
        }
    }

    fn output(&mut self, path: &str) -> Option<Vec<u8>> {
        self.find(path)
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), Refused> {
        for (name, kept) in &mut self.files {
            if name.as_str() == path {
                *kept = bytes.to_vec();
                return Ok(());
            }
        }
        self.files.push((String::from(path), bytes.to_vec()));
        Ok(())
    }

    fn exists(&mut self, path: &str) -> bool {
        self.find(path).is_some()
    }

    fn matching(&mut self, pattern: &str) -> Result<Vec<String>, Refused> {
        let Some(at) = pattern.find('*') else {
            return Ok(if self.exists(pattern) { vec![String::from(pattern)] } else { Vec::new() });
        };
        let (before, after) = (&pattern[..at], &pattern[at + 1..]);
        let mut out = Vec::new();
        for (name, _) in &self.files {
            let rest = &name[before.len().min(name.len())..];
            if name.starts_with(before) && name.ends_with(after) && !rest.contains('/') {
                out.push(name.clone());
            }
        }
        Ok(out)
    }

    fn under(&mut self, folder: &str, ending: &str) -> Result<Vec<String>, Refused> {
        let mut out = Vec::new();
        for (name, _) in &self.files {
            if name.starts_with(&format!("{}/", folder)) && name.ends_with(ending) {
                out.push(name.clone());
            }
        }
        Ok(out)
    }

    fn ledger(&self) -> Vec<(String, String)> {
        self.ledger.clone()
    }
}

impl Programs for World {
    fn run(&mut self, program: &str, arguments: &[String], _folder: Option<&str>) -> Result<Ran, Refused> {
        self.ran.push(format!("{} {}", program, arguments.join(" ")));
        let station = arguments[1].clone();
        let out = arguments[2].clone();
        let base = String::from(station.split('-').next().unwrap());
        let mut answer = None;
        for (name, findings, said) in &self.twin {
            if name.as_str() == station.as_str() {
                answer = Some((findings.clone(), said.clone()));
            }
        }
        let (findings, said) = answer.unwrap();
        if let Some(findings) = findings {
            self.write(&format!("{}/findings-{}.json", out, base), findings.as_bytes())?;
        }
        Ok(Ran { code: 0, stdout: String::from("on standard output"), stderr: said })
    }
}

impl Clock for World {
    fn seconds(&mut self) -> f64 {
        self.now = self.now + 0.25;
        self.now
    }
}

impl Tell for World {
    fn tell(&mut self, line: &str) {
        self.said.push_str(line);
        self.said.push('\n');
    }
}

/// A builder that refuses every hand-in, as the family's builder does a hand-in that names a part it lacks.
struct Refusing;

impl Builder for Refusing {
    fn build(&mut self, _hand_in: &Json) -> Result<Result<Json, Vec<String>>, Refused> {
        Ok(Err(vec![String::from("Q9: no such part in the family")]))
    }
}

fn config(world: &mut World) -> Config {
    super::grade::config(world, "toy").unwrap()
}

fn ask(design: &str) -> Ask {
    Ask {
        design: String::from(design),
        out: String::from("out"),
        profile: None,
        reference: None,
        stations: None,
        twin: String::from("twin"),
        workers: 1,
    }
}

fn text_at(value: &Json, keys: &[&str]) -> String {
    let mut at = value;
    for key in keys {
        at = at.get(key).unwrap();
    }
    match at {
        Json::Text(said) => said.clone(),
        other => {
            let mut out = String::new();
            other.write(&mut out);
            out
        }
    }
}

fn refusal<T>(result: Result<T, Refused>) -> String {
    match result {
        Ok(_) => String::from("not refused"),
        Err(Refused(why)) => why,
    }
}

fn strings(all: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for one in all {
        out.push(String::from(*one));
    }
    out
}

#[test]
fn a_device_is_told_from_a_hand_in_by_what_it_says() {
    let mut world = World::new();
    let config = config(&mut world);
    assert!(kind(&config, &json::parse("{\"types\": {}, \"nets\": {}}").unwrap()) == "device");
    assert!(kind(&config, &json::parse("{\"types\": {}}").unwrap()) == "hand-in");
    assert!(kind(&config, &json::parse("[1, 2]").unwrap()) == "hand-in");
}

#[test]
fn a_device_grade_runs_each_station_and_says_which_did_not_run() {
    let mut world = World::new();
    world.twin.push((String::from("first-quick"), Some(String::from("{\"verdict\": \"pass\", \"says\": \"fine\", \"findings\": []}")), String::new()));
    world.twin.push((String::from("second"), None, String::from("a long complaint that ends: no findings")));
    let config = config(&mut world);
    let spec = toy();
    let result = grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/device.json")).unwrap();
    assert!(text_at(&result, &["verdict"]) == "fail");
    assert!(text_at(&result, &["passed"]) == "1");
    assert!(text_at(&result, &["not_run"]) == "[\"second\"]");
    let second = match result.get("stations") {
        Some(Json::List(all)) => all[1].clone(),
        _ => Json::Null,
    };
    // The last characters of what it said on standard error, as many as engine.json keeps.
    assert!(text_at(&second, &["says"]) == " no findings");
    assert!(text_at(&second, &["station"]) == "second");
    assert!(text_at(&result, &["profile"]) == "first");
    // It wrote the composed device beside its result, and the result itself.
    assert!(world.find("out/device.json").is_some());
    assert!(world.find("out/grade.json").is_some());
    assert!(world.ran[0].as_str() == "twin out/device.json first-quick out");
}

#[test]
fn the_stamp_names_every_input_by_its_sha256() {
    let mut world = World::new();
    world.twin.push((String::from("first-quick"), Some(String::from("{\"verdict\": \"pass\"}")), String::new()));
    world.twin.push((String::from("second"), Some(String::from("{\"verdict\": \"pass\"}")), String::new()));
    let config = config(&mut world);
    let spec = toy();
    let result = grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/device.json")).unwrap();
    assert!(text_at(&result, &["verdict"]) == "pass");
    let ledger = world.ledger.clone();
    assert!(ledger.len() >= 5);
    for (path, hash) in &ledger {
        assert!(text_at(&result, &["stamp", "inputs", path.as_str()]) == hash.as_str());
        assert!(sha256::hex(&world.find(path).unwrap()) == hash.as_str());
    }
    // The graders and the pool are hashed as sets: two Python files, the class file and
    // the world that it names, and the two JSON files under pool/.
    assert!(text_at(&result, &["stamp", "bench"]).starts_with("4 files of graders@"));
    assert!(text_at(&result, &["stamp", "pool"]).starts_with("2 files@"));
    assert!(text_at(&result, &["stamp", "id"]).len() == 12);
    assert!(text_at(&result, &["stamp", "proved", "//engine:adapters"]) == "not proved: it reads files");
}

#[test]
fn a_changed_input_changes_the_stamp() {
    let mut first = World::new();
    let mut second = World::new();
    second.put("bench/weights.json", "{\"index\": {\"loss\": 2.0}}");
    second.files.remove(4);
    let spec = toy();
    let mut ids = Vec::new();
    for world in [&mut first, &mut second] {
        world.twin.push((String::from("first-quick"), None, String::new()));
        world.twin.push((String::from("second"), None, String::new()));
        let config = config(world);
        let result = grade(world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/device.json")).unwrap();
        ids.push(text_at(&result, &["stamp", "id"]));
    }
    assert!(ids[0] != ids[1]);
}

#[test]
fn a_claim_of_proof_that_its_rule_denies_is_refused() {
    let mut world = World::new();
    world.twin.push((String::from("first-quick"), None, String::new()));
    world.twin.push((String::from("second"), None, String::new()));
    world.files.remove(0);
    world.put("engine/engine.json", &ENGINE.replace("\"state\": \"not proved\"", "\"state\": \"checked\""));
    let config = config(&mut world);
    let spec = toy();
    let why = refusal(grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/device.json")));
    assert!(why.contains("proved = False"));
    assert!(world.find("out/grade.json").is_none());
}

#[test]
fn a_hand_in_that_cannot_be_built_scores_nothing() {
    let mut world = World::new();
    let config = config(&mut world);
    let spec = toy();
    let result = grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/hand-in.json")).unwrap();
    assert!(text_at(&result, &["built"]) == "false");
    assert!(text_at(&result, &["score"]) == "0.0");
    assert!(text_at(&result, &["why"]) == "it cannot be built");
    assert!(text_at(&result, &["kind"]) == "hand-in");
    assert!(world.find("out/score.json").is_some());
    assert!(world.ran.is_empty());
}

#[test]
fn a_class_s_own_files_are_read_and_stamped() {
    let mut world = World::new();
    let first = config(&mut world);
    assert!(first.graders == strings(&["bench/*.py", "classes/toy.json", "worlds/toy.json"]));
    assert!(first.pool == strings(&["pool"]));
    assert!(refusal(super::grade::config(&mut world, "plug").map(|_| ())) == "no file for the plug class at classes/plug.json");
    world.put("classes/plug.json", TOY_CLASS);
    assert!(refusal(super::grade::config(&mut world, "plug").map(|_| ())).contains("is the file of the toy class, not plug"));
}

#[test]
fn a_class_with_no_hand_in_refuses_one_by_name() {
    let mut world = World::new();
    world.files.remove(1);
    world.put("classes/toy.json", &TOY_CLASS.replace("\"hand-in\"", "\"not-a-hand-in\""));
    let config = config(&mut world);
    let spec = toy();
    let why = refusal(grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/hand-in.json")));
    assert!(why.contains("the toy class takes no hand-in"));
}

#[test]
fn stations_of_one_class_are_not_stamped_with_another_s_limits() {
    let mut world = World::new();
    world.put("classes/plug.json", &TOY_CLASS.replace("\"toy\"", "\"plug\""));
    let config = super::grade::config(&mut world, "plug").unwrap();
    let spec = toy();
    let why = refusal(grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &ask("designs/device.json")));
    assert!(why.contains("the specification is of the toy class"));
}

#[test]
fn a_profile_that_the_specification_lacks_is_refused() {
    let mut world = World::new();
    let config = config(&mut world);
    let spec = toy();
    let mut asked = ask("designs/device.json");
    asked.profile = Some(String::from("nowhere"));
    assert!(refusal(grade(&mut world, &spec, &mut Refusing, &mut Unsolved, &config, &asked)).contains("nowhere"));
}

fn sealed(keys: &[&str], values: &[&str], read: &[(&str, &str)], named: &[(&str, &str)]) -> Result<Sealed, Unsealed> {
    let mut paths = Vec::new();
    let mut hashes = Vec::new();
    for (path, hash) in named {
        paths.push(String::from(*path));
        hashes.push(String::from(*hash));
    }
    let mut read_paths = Vec::new();
    let mut read_hashes = Vec::new();
    for (path, hash) in read {
        read_paths.push(String::from(*path));
        read_hashes.push(String::from(*hash));
    }
    Sealed::seal(Json::Null, strings(keys), strings(values), strings(&["id", "bench"]), paths, hashes, read_paths, read_hashes)
}

#[test]
fn a_stamp_without_a_field_it_must_have_is_refused() {
    assert!(matches!(sealed(&["id"], &["abc"], &[], &[]), Err(Unsealed::Incomplete)));
    assert!(matches!(sealed(&["id", "bench"], &["abc", ""], &[], &[]), Err(Unsealed::Incomplete)));
    assert!(matches!(sealed(&["bench", "id"], &["x", "abc"], &[], &[]), Ok(_)));
}

#[test]
fn a_stamp_that_leaves_out_a_file_read_is_refused() {
    let keys = ["id", "bench"];
    let values = ["abc", "x"];
    assert!(matches!(sealed(&keys, &values, &[("a.json", "11")], &[]), Err(Unsealed::Unnamed)));
    assert!(matches!(sealed(&keys, &values, &[("a.json", "11")], &[("a.json", "12")]), Err(Unsealed::Unnamed)));
    assert!(matches!(sealed(&keys, &values, &[("a.json", "11")], &[("b.json", "9"), ("a.json", "11")]), Ok(_)));
}

#[test]
fn the_stamps_seal_refuses_a_stamp_that_drops_an_input() {
    let ledger = vec![(String::from("a.json"), String::from("11"))];
    let mut fields = Vec::new();
    for key in stamp::REQUIRED {
        fields.push((String::from(key), Json::Text(String::from("x"))));
    }
    let whole = Json::Object(fields.clone());
    assert!(refusal(stamp::seal(whole, &ledger)).contains("leaves out a file"));
    fields.pop();
    assert!(refusal(stamp::seal(Json::Object(fields), &[])).contains("lacks a field"));
}

/// A solver that has no answer for any deck: no test here runs a circuit station.
struct Unsolved;

impl solver::Solver for Unsolved {
    fn solve(&mut self, decks: &[(String, String)], _workers: usize) -> Vec<solver::Told> {
        let mut out = Vec::new();
        for (name, _) in decks {
            out.push(solver::Told { name: name.clone(), answer: Err(String::from("no solver in a test")), said: String::new() });
        }
        out
    }
}

/// Unused here, but the family's builder must stay a Builder.
#[allow(dead_code)]
fn the_family_is_a_builder(family: builder::Family) -> impl Builder {
    family
}
