//! Golden tests of the viewer's builder, which need no Python, no git and no file outside this folder.
//!
//! `given/` is a small world cut from the micro-inverter: 25 of its parts and a part of a type nobody has seen, the nets
//! they join, a board log with some of the real copper and a connect, a nested edit, a part that is gone and two
//! removes, the real verdicts.txt, the made-up findings.json of viewer/fixtures/, stand-ins for the scorecard and the
//! materials, the real papers, and copies of bench/stations.json, the table of twin/README.md, viewer.json and the
//! schematic's hints. `golden/` is what viewer/model.py made of it, in four cases, as the page holds it (compact,
//! sorted, cut into 30 kB pieces), and the sums of the files it read. README.md says how they were made. A change to
//! the live data files doesn't break these tests; a change to the method does.
//!
//! The checks of viewer/test.py that read the model (viewer_build/src/checks.rs) run on each case too.

use pyjson::Value;
use viewer_build::{checks, model, page, py, Facts, Fault, Inputs, World};

/// The given world, in memory, under /w.
struct Memory {
    files: Vec<(String, Vec<u8>)>,
}

impl World for Memory {
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Fault> {
        for (name, bytes) in &self.files {
            if name.as_str() == path {
                return Ok(bytes.clone());
            }
        }
        Err(format!("{} isn't there", path))
    }

    fn exists(&mut self, path: &str) -> bool {
        let folder = format!("{}/", path);
        self.files.iter().any(|(name, _)| name.as_str() == path || name.starts_with(folder.as_str()))
    }

    fn compose(&mut self, _design: &Value) -> Result<Value, Fault> {
        Err(String::from("the given device holds its rules, so nothing here composes"))
    }

    fn commit_of(&mut self, _root: &str, _paths: &[String], _dirty: &str) -> String {
        String::from("test")
    }
}

const DEVICE: &str = "/w/micro-inverter.json";
const RESULTS: &str = "/w/results";
const SHEETS: &str = "/w/viewer/sheets";

fn world(loose: bool) -> Memory {
    let mut files: Vec<(&str, &str)> = vec![
        (DEVICE, include_str!("given/micro-inverter.json")),
        ("/w/results/board.jsonl", include_str!("given/results/board.jsonl")),
        ("/w/results/verdicts.txt", include_str!("given/results/verdicts.txt")),
        ("/w/results/findings.json", include_str!("given/results/findings.json")),
        ("/w/results/scorecard.json", include_str!("given/results/scorecard.json")),
        ("/w/results/materials.json", include_str!("given/results/materials.json")),
        ("/w/results/papers/box.json", include_str!("given/results/papers/box.json")),
        ("/w/results/papers/box.svg", include_str!("given/results/papers/box.svg")),
        ("/w/results/papers/label.svg", include_str!("given/results/papers/label.svg")),
        ("/w/viewer/viewer.json", include_str!("given/viewer/viewer.json")),
        ("/w/viewer/sheets/micro-inverter.json", include_str!("given/viewer/sheets/micro-inverter.json")),
        ("/w/empty/.keep", ""),
    ];
    if !loose {
        files.push(("/w/bench/stations.json", include_str!("given/bench/stations.json")));
        files.push(("/w/twin/README.md", include_str!("given/twin/README.md")));
    }
    let mut out = Vec::new();
    for (name, text) in files {
        out.push((String::from(name), text.as_bytes().to_vec()));
    }
    Memory { files: out }
}

fn sure<T>(said: Result<T, Fault>) -> T {
    match said {
        Ok(value) => value,
        Err(why) => panic!("{}", why),
    }
}

fn facts() -> Facts {
    sure(Facts::read(include_str!("given/viewer/viewer.json")))
}

/// The model of a case, and the sums of what it read, one "name sum" a line in the order of the names.
fn build(loose: bool, results: &str, sheets: &str) -> (Value, String) {
    let mut w = world(loose);
    let mut inputs = Inputs::new("/w");
    let made = sure(model::build(&facts(), &mut w, &mut inputs, DEVICE, results, sheets, "/w"));
    let mut rows: Vec<&(String, String)> = inputs.sums.iter().collect();
    rows.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut sums = String::new();
    for (k, v) in rows {
        sums.push_str(&format!("{} {}\n", k, v));
    }
    (made, sums)
}

fn data(made: &Value) -> String {
    let mut out = String::new();
    py::dumps_page(made, &mut out);
    out
}

/// Where two texts part, for the message of a failed test.
fn first_difference(a: &str, b: &str) -> String {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut i = 0;
    while i < x.len() && i < y.len() && x[i] == y[i] {
        i += 1;
    }
    let from = if i > 60 { i - 60 } else { 0 };
    let piece = |t: &[char]| -> String { t[from..(i + 60).min(t.len())].iter().collect() };
    format!("at character {}: ours ...{}... and Python's ...{}...", i, piece(&x), piece(&y))
}

fn same_as_python(made: &Value, sums: &str, golden: &[&str], golden_sums: &str) {
    let ours = data(made);
    let theirs: String = golden.concat();
    assert!(ours == theirs, "the model differs from Python's {}", first_difference(&ours, &theirs));
    assert!(sums == golden_sums, "the sums differ from Python's:\n{}\nand\n{}", sums, golden_sums);
}

fn device() -> Value {
    sure(model::loads(include_str!("given/micro-inverter.json"), "the given device"))
}

fn none(name: &str, faults: Vec<String>) {
    assert!(faults.is_empty(), "{}: {}", name, faults.join("; "));
}

/// The checks of viewer/test.py that need only the model and the device.
fn checked(made: &Value) {
    let device = device();
    let f = facts();
    none("the page has every part, net and pin of the device file", checks::whole(made, &device));
    none("the schematic joins what the device file joins", checks::joined(made, &device));
    none("nothing in the schematic lies on anything else", checks::collide(made, &f.ty));
    none("the page says which parts are not on the board", checks::off_board(made, &device));
}

#[test]
fn the_whole_world_is_python_s() {
    let (made, sums) = build(false, RESULTS, SHEETS);
    same_as_python(
        &made,
        &sums,
        &[include_str!("golden/whole.0.json"), include_str!("golden/whole.1.json"), include_str!("golden/whole.2.json"), include_str!("golden/whole.3.json")],
        include_str!("golden/whole.sums"),
    );
    checked(&made);
    let of_device = checks::numbers(include_str!("given/micro-inverter.json"));
    let mut w = world(false);
    none(
        "every figure is in the results",
        checks::figures(&made, &of_device, |src| match w.read(&format!("{}/{}", RESULTS, src)) {
            Ok(bytes) => String::from_utf8(bytes).ok(),
            Err(_) => None,
        }),
    );
    let given = sure(model::loads(include_str!("given/results/findings.json"), "findings.json"));
    none("findings.json is shown as the rest is", checks::shown_as_given(&made, &given));
    let first = match made.get("findings") {
        Some(Value::List(items)) if !items.is_empty() => items[0].clone(),
        _ => Value::Null,
    };
    assert!(py::same(first.get("station").unwrap_or(&Value::Null), &py::text("fixture-surge")), "the figure past its limit doesn't come first");
    // The made-up findings name Q3, which the small world left out, and X99, which no device has, to show that the
    // check sees them.
    let named = checks::names_there(&made);
    assert!(
        named == vec![String::from("Voltage in a surge: part:Q3"), String::from("Voltage at a part that the device doesn't have: part:X99")],
        "no figure names a part or net that isn't there: {}",
        named.join("; ")
    );
    let scores = sure(model::loads(include_str!("given/results/scorecard.json"), "scorecard.json"));
    none("scores on the page are those of the run", checks::beside(&made, "scores", &scores, &[]));
    let materials = sure(model::loads(include_str!("given/results/materials.json"), "materials.json"));
    none("materials on the page are those of the run", checks::beside(&made, "materials", &materials, &["rows"]));
    let papers = made.get("papers").and_then(|p| p.get("box")).cloned().unwrap_or(Value::Null);
    let drawn = sure(model::loads(include_str!("given/results/papers/box.json"), "box.json"));
    assert!(py::same(&papers, &drawn), "the box on the page is not the one that papers/build.py drew");
}

#[test]
fn a_device_with_no_board_and_no_results_is_python_s() {
    let (made, sums) = build(false, "/w/empty", SHEETS);
    same_as_python(&made, &sums, &[include_str!("golden/early.0.json"), include_str!("golden/early.1.json")], include_str!("golden/early.sums"));
    checked(&made);
    assert!(matches!(made.get("board"), Some(Value::Null)), "it has a board");
}

#[test]
fn a_device_with_no_hints_is_python_s() {
    let (made, sums) = build(false, RESULTS, "/w/nothing");
    same_as_python(
        &made,
        &sums,
        &[include_str!("golden/bare.0.json"), include_str!("golden/bare.1.json"), include_str!("golden/bare.2.json"), include_str!("golden/bare.3.json")],
        include_str!("golden/bare.sums"),
    );
    checked(&made);
}

#[test]
fn a_root_without_the_twin_s_table_or_the_stations_kinds_is_python_s() {
    let (made, sums) = build(true, RESULTS, SHEETS);
    same_as_python(
        &made,
        &sums,
        &[include_str!("golden/loose.0.json"), include_str!("golden/loose.1.json"), include_str!("golden/loose.2.json"), include_str!("golden/loose.3.json")],
        include_str!("golden/loose.sums"),
    );
    checked(&made);
}

/// The page around the model, with stand-ins for the viewer's own files: the same inputs give the same bytes, and
/// `check` passes a page in step and catches a changed device file, a page changed by hand and a change to the
/// builder's own code.
#[test]
fn the_page_and_its_check() {
    let mut w = world(false);
    let own = [
        ("viewer_build/src/facts.rs", "f"),
        ("viewer_build/src/lib.rs", "l"),
        ("viewer_build/src/model.rs", "m"),
        ("viewer_build/src/page.rs", "p"),
        ("viewer_build/src/py.rs", "y"),
        ("viewer_build/src/sheet.rs", "s"),
        ("viewer_build/src/symbols.rs", "o"),
        ("viewer/page.html", "<title>{{title}}</title><p>{{rating}}<style>{{style}}</style><script type=\"application/json\" id=\"model\">{{data}}</script><script>{{solid}}{{scores}}{{app}}</script><ul>{{blocks}}</ul>\n"),
        ("viewer/style.css", "@font-face{src:url(data:font/woff2;base64,{{font}})}"),
        ("viewer/app.js", "app()"),
        ("viewer/solid.js", "solid()"),
        ("viewer/scores.js", "scores()"),
        ("viewer/font.woff2", "\u{0}\u{1}font"),
    ];
    for (name, text) in own {
        w.files.push((format!("/w/{}", name), text.as_bytes().to_vec()));
    }
    let one = sure(page::make(&mut w, "/w", DEVICE, RESULTS, None, None));
    let two = sure(page::make(&mut w, "/w", DEVICE, RESULTS, None, None));
    assert!(one.page == two.page, "the same inputs give other bytes");
    assert!(one.page.contains("<title>Micro-inverter 250</title>"), "the title");
    assert!(!one.page.contains("<thing>"), "a value reaches the page unescaped");
    none("the page asks the network for nothing", sure(checks::network(&one.page)));
    none("there is no home path and no address of a person on the page", sure(checks::private(&one.page)));
    w.files.push((String::from("/w/page.html"), one.page.as_bytes().to_vec()));
    assert!(sure(page::check(&mut w, "/w", DEVICE, RESULTS, "/w/page.html", None)).is_none(), "--check fails a page in step");
    let by_hand = one.page.replacen("<title>", "<title> ", 1);
    w.files.retain(|f| f.0.as_str() != "/w/page.html");
    w.files.push((String::from("/w/page.html"), by_hand.as_bytes().to_vec()));
    assert!(sure(page::check(&mut w, "/w", DEVICE, RESULTS, "/w/page.html", None)).is_some(), "--check misses a page changed by hand");
    w.files.retain(|f| f.0.as_str() != "/w/page.html");
    w.files.push((String::from("/w/page.html"), one.page.as_bytes().to_vec()));
    let changed = String::from(include_str!("given/micro-inverter.json")).replacen("\"value\":\"", "\"value\":\"9", 1);
    w.files.retain(|f| f.0.as_str() != DEVICE);
    w.files.push((String::from(DEVICE), changed.as_bytes().to_vec()));
    // The stamp keys each sum by the file's path from the root, so a changed device file changes the stamp.
    let said = sure(page::check(&mut w, "/w", DEVICE, RESULTS, "/w/page.html", None));
    assert!(matches!(&said, Some(why) if why.contains("was made from other inputs")), "--check misses a changed device file");
    // A change to the builder's own code puts the page out of step too.
    w.files.retain(|f| f.0.as_str() != DEVICE);
    w.files.push((String::from(DEVICE), include_str!("given/micro-inverter.json").as_bytes().to_vec()));
    assert!(sure(page::check(&mut w, "/w", DEVICE, RESULTS, "/w/page.html", None)).is_none(), "--check fails the page again in step");
    w.files.retain(|f| f.0.as_str() != "/w/viewer_build/src/model.rs");
    w.files.push((String::from("/w/viewer_build/src/model.rs"), String::from("m2").as_bytes().to_vec()));
    let said = sure(page::check(&mut w, "/w", DEVICE, RESULTS, "/w/page.html", None));
    assert!(matches!(&said, Some(why) if why.contains("was made from other inputs")), "--check misses a change to the builder");
}
