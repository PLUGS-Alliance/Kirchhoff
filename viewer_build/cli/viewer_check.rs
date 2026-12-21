//! `viewer_check [DEVICE.json RESULTS_DIR]`: the viewer's checks without a browser, on the live files. This is
//! viewer/test.py in Rattle, which it replaced on 21 December 2026: the same checks, in the same order, with the same
//! lines. It takes the micro-inverter if it is given nothing. Each line says what was compared with what.
//!
//! The checks that read the model are in `viewer_build::checks`, the board beside the factory's files in
//! `factory.rs`, and the page's colours in `contrast.rs`. The cases that test.py made in a temporary folder (a copy
//! of the run, a changed device file, a device with a part nobody has seen, with no hints, with fewer parts, with no
//! board, with made-up findings) are made here in memory, under `SCENE`, over the live files.

mod contrast;
mod factory;

use disk::{absolute, Disk};
use factory::Said;
use pyjson::Value;
use viewer_build::{checks, model, page, py, Facts, Fault, World};

/// Where the cases made in memory stand. Nothing on the disk is read or written there.
const SCENE: &str = "/viewer-check";

/// The files that test.py copied into its copy of the run.
const COPIED: [&str; 7] = ["board.jsonl", "verdicts.txt", "trip.json", "circuit.json", "firmware.json", "worst-island.json", "findings.json"];

/// The live files, with the cases' files in memory over them.
struct Scene {
    disk: Disk,
    files: Vec<(String, Vec<u8>)>,
}

impl Scene {
    fn put(&mut self, path: &str, bytes: Vec<u8>) {
        self.files.retain(|(name, _)| name.as_str() != path);
        self.files.push((String::from(path), bytes));
    }

    fn in_scene(path: &str) -> bool {
        path == SCENE || path.starts_with(&format!("{}/", SCENE))
    }
}

impl World for Scene {
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Fault> {
        for (name, bytes) in &self.files {
            if name.as_str() == path {
                return Ok(bytes.clone());
            }
        }
        if Scene::in_scene(path) {
            return Err(format!("{} can't be read: No such file or directory (os error 2)", path));
        }
        self.disk.read(path)
    }

    fn exists(&mut self, path: &str) -> bool {
        let folder = format!("{}/", path);
        if self.files.iter().any(|(name, _)| name.as_str() == path || name.starts_with(folder.as_str())) {
            return true;
        }
        if Scene::in_scene(path) {
            return false;
        }
        self.disk.exists(path)
    }

    fn compose(&mut self, design: &Value) -> Result<Value, Fault> {
        self.disk.compose(design)
    }

    fn commit_of(&mut self, _root: &str, _paths: &[String], _dirty: &str) -> String {
        String::new()
    }
}

struct Report {
    faults: Vec<String>,
}

impl Report {
    fn check(&mut self, name: &str, bad: Vec<String>, note: &str) {
        let tail = if note.is_empty() { String::new() } else { format!(" ({})", note) };
        println!("{}  {}{}", if bad.is_empty() { "pass" } else { "FAIL" }, name, tail);
        for one in bad.iter().take(6) {
            println!("        {}", one);
        }
        if bad.len() > 6 {
            println!("        and {} more", bad.len() - 6);
        }
        if !bad.is_empty() {
            self.faults.push(String::from(name));
        }
    }

    fn skip(&mut self, name: &str, why: &str) {
        println!("----  {}: not run, as {}", name, why);
    }
}

fn count(value: Option<&Value>) -> usize {
    match value {
        Some(Value::List(items)) => items.len(),
        Some(Value::Object(fields)) => fields.len(),
        _ => 0,
    }
}

fn texts(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::List(items)) => items.iter().map(py::str_of).collect(),
        _ => Vec::new(),
    }
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::Text(t)) => t.clone(),
        _ => String::new(),
    }
}

/// `d[key]` of a dict, as a copy, or Python's fault.
fn field(value: &Value, key: &str) -> Result<Value, Fault> {
    match value.get(key) {
        Some(v) => Ok(v.clone()),
        None => Err(format!("KeyError: '{}'", key)),
    }
}

/// A device file as test.py wrote one: `json.dumps(device, indent=1)`.
fn bytes_of(value: &Value) -> Vec<u8> {
    pyjson::dumps_indent(value, 1).as_bytes().to_vec()
}

/// The first part with a resistance, as `next((r, p) for r, p in parts.items() if p.get("ohms"))`.
fn first_resistor(device: &Value) -> Option<(String, Value)> {
    if let Some(Value::Object(fields)) = device.get("parts") {
        for (reference, part) in fields {
            if part.get("ohms").map(|o| o.truthy()).unwrap_or(false) {
                return Some((reference.clone(), part.clone()));
            }
        }
    }
    None
}

/// The model of the page made from these files, with the commit "test": test.py's `read_back(build.make(...))`.
fn made<W: World>(world: &mut W, root: &str, device: &str, results: &str, sheets: Option<&str>) -> Result<Value, Fault> {
    Ok(page::make(world, root, device, results, sheets, Some("test"))?.model)
}

/// The names in a folder, or none if it isn't there.
fn names_in(folder: &str) -> Option<Vec<String>> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return None;
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        if let Some(name) = name.to_str() {
            names.push(String::from(name));
        }
    }
    Some(names)
}

fn run() -> Result<bool, String> {
    let root = match spec_pinned::root() {
        Ok(r) => r,
        Err(spec_core::Refused(why)) => return Err(why),
    };
    let words: Vec<String> = std::env::args().skip(1).collect();
    // With no device named, the pinned class's own.
    let device_at = if !words.is_empty() { absolute(&words[0]) } else { classes::place(&root, &classes::open(&root, None)?.need("device")?) };
    let results = if words.len() > 1 { absolute(&words[1]) } else { format!("{}/results/{}", root, model::stem_of(&device_at)) };
    let mut scene = Scene { disk: Disk::new(&root), files: Vec::new() };
    let device_bytes = scene.read(&device_at)?;
    let device = model::loads(&model::utf8(device_bytes.clone(), &device_at)?, &device_at)?;
    let whole = page::make(&mut scene, &root, &device_at, &results, None, Some("test"))?;
    let m = &whole.model;
    let facts = Facts::read(&model::utf8(scene.read(&format!("{}/viewer/viewer.json", root))?, "viewer.json")?)?;
    let mut r = Report { faults: Vec::new() };

    let pins: usize = match device.get("parts") {
        Some(Value::Object(parts)) => parts.iter().map(|(_, p)| count(p.get("pins"))).sum(),
        _ => 0,
    };
    let note = format!("{} parts, {} nets, {} pins", count(device.get("parts")), count(device.get("nets")), pins);
    r.check("the page has every part, net and pin of the device file", checks::whole(m, &device), &note);
    let blocks = count(m.get("sheet").and_then(|s| s.get("blocks")));
    r.check("the schematic joins what the device file joins", checks::joined(m, &device), &format!("{} blocks, followed wire by wire", blocks));
    r.check("nothing in the schematic lies on anything else", checks::collide(m, &facts.ty), "");
    r.check("the page says which parts are not on the board", checks::off_board(m, &device), &format!("{} of them", count(m.get("off"))));

    // The board beside the files that go to the factory.
    let folder = format!("{}/factory", results);
    let said = factory::factory(m, names_in(&folder), |name| match scene.read(&format!("{}/{}", folder, name)) {
        Ok(bytes) => model::utf8(bytes, name),
        Err(why) => Err(why),
    })?;
    for one in said {
        match one {
            Said::Checked(name, bad, note) => r.check(&name, bad, &note),
            Said::Skipped(name, why) => r.skip(&name, &why),
        }
    }

    let board = !matches!(m.get("board"), Some(Value::Null) | None);
    if board && count(m.get("changed")) == 0 {
        r.check("each track ends on a pad of its own net", checks::nets_of_copper(m), "");
    } else if board {
        r.skip("each track ends on a pad of its own net", &format!("the device file has changed {} parts since the board was drawn", count(m.get("changed"))));
    }
    // The device's own numbers: its file, rules.json and its limits in the specification.
    let mut of_device = Vec::new();
    for at in [device_at.clone(), format!("{}/rules.json", root), format!("{}/{}", root, facts.text(&["limits"])?)] {
        if let Ok(bytes) = scene.read(&at) {
            of_device.extend(checks::numbers(&String::from_utf8_lossy(&bytes)));
        }
    }
    of_device.sort();
    of_device.dedup();
    let bad = checks::figures(m, &of_device, |src| match scene.read(&format!("{}/{}", results, src)) {
        Ok(bytes) => String::from_utf8(bytes).ok(),
        Err(_) => None,
    });
    r.check("every figure is in the results", bad, &format!("{} figures of {} stations", count(m.get("findings")), count(m.get("stations"))));
    for (name, key, gone) in [("scorecard.json", "scores", &[][..]), ("materials.json", "materials", &["rows"][..])] {
        let at = format!("{}/{}", results, name);
        if scene.exists(&at) {
            let file = model::loads(&model::utf8(scene.read(&at)?, &at)?, name)?;
            r.check(&format!("{} on the page are those of the run", key), checks::beside(m, key, &file, gone), name);
        }
    }
    let box_at = format!("{}/papers/box.json", results);
    if scene.exists(&box_at) {
        let drawn = model::loads(&model::utf8(scene.read(&box_at)?, &box_at)?, "box.json")?;
        let shown = m.get("papers").and_then(|p| p.get("box")).cloned().unwrap_or(Value::Null);
        let bad = if py::same(&shown, &drawn) { Vec::new() } else { vec![String::from("box.json")] };
        r.check("the box on the page is the one that papers_build drew", bad, "");
    }
    r.check("no figure names a part or net that isn't there", checks::names_there(m), "");
    r.check("the page asks the network for nothing", checks::network(&whole.page)?, "");
    let style = model::utf8(scene.read(&format!("{}/viewer/style.css", root))?, "style.css")?;
    r.check("the page's text reads at 4.5 to 1 or better in both themes", contrast::contrast(&style)?, "");
    let size = whole.page.len();
    let bad = if (size as f64) < 3e6 { Vec::new() } else { vec![format!("{} bytes", size)] };
    r.check("the page is under 3 MB", bad, &format!("{} MB", pyjson::fixed(size as f64 / 1e6, 2)));
    r.check("there is no home path and no address of a person on the page", checks::private(&whole.page)?, "");

    // A copy of the run, as test.py made one: the device file and seven files of the results.
    let dev = format!("{}/{}", SCENE, model::name_of(&device_at));
    let res = format!("{}/results", SCENE);
    let out = format!("{}/page.html", SCENE);
    scene.put(&dev, device_bytes.clone());
    for name in COPIED {
        let from = format!("{}/{}", results, name);
        if scene.exists(&from) {
            let bytes = scene.read(&from)?;
            scene.put(&format!("{}/{}", res, name), bytes);
        }
    }
    let first = page::make(&mut scene, &root, &dev, &res, None, None)?;
    let second = page::make(&mut scene, &root, &dev, &res, None, None)?;
    r.check("the same inputs give the same bytes", if first.page == second.page { Vec::new() } else { vec![String::from("the two pages differ")] }, "");
    scene.put(&out, first.page.as_bytes().to_vec());
    let bad = match page::check(&mut scene, &root, &dev, &res, &out, None)? {
        None => Vec::new(),
        Some(why) => vec![format!("out of step: {}", why)],
    };
    r.check("--check passes a page that is in step", bad, "");

    let mut newer = device.clone();
    let mut parts = field(&newer, "parts")?;
    let Some((changed, mut part)) = first_resistor(&device) else {
        return Err(String::from("StopIteration: the device file has no part with a resistance"));
    };
    part.put("value", py::text("123 kohm"));
    part.put("ohms", py::text("123 kohm"));
    parts.put(&changed, part);
    newer.put("parts", parts);
    scene.put(&dev, bytes_of(&newer));
    let caught = page::check(&mut scene, &root, &dev, &res, &out, None)?.is_some();
    r.check("--check catches a changed device file", if caught { Vec::new() } else { vec![format!("{} was changed, and it said nothing", changed)] }, "");
    scene.put(&dev, device_bytes.clone());
    scene.put(&out, first.page.replacen("<h1>", "<h1> ", 1).as_bytes().to_vec());
    let caught = page::check(&mut scene, &root, &dev, &res, &out, None)?.is_some();
    r.check("--check catches a page that was changed by hand", if caught { Vec::new() } else { vec![String::from("it said nothing")] }, "");

    // Another device: a part of a type that the viewer has never seen, on a net that it has never seen.
    let nets = match device.get("nets") {
        Some(Value::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    if nets.len() < 2 {
        return Err(String::from("IndexError: the device file has fewer than two nets"));
    }
    let net_name = |k: usize| -> Value { nets[k].get("name").cloned().unwrap_or(Value::Null) };
    let mut odd_device = device.clone();
    let mut types = field(&odd_device, "types")?;
    let mut odd_pins = Vec::new();
    let mut i = 0;
    for n in ["IN", "OUT", "TEST"] {
        i += 1;
        odd_pins.push(pyjson::object(vec![("pin", py::text(&format!("{}", i))), ("name", py::text(n)), ("role", py::text("passive"))]));
    }
    types.put("odd-thing", pyjson::object(vec![("part", py::text("ODD-1")), ("maker", py::text("Nobody")), ("land", py::text("odd")), ("pins", Value::List(odd_pins))]));
    odd_device.put("types", types);
    let mut parts = field(&odd_device, "parts")?;
    parts.put(
        "ZZ9",
        pyjson::object(vec![
            ("type", py::text("odd-thing")),
            ("value", py::text("odd")),
            ("pins", pyjson::object(vec![("IN", net_name(0)), ("OUT", py::text("ODDNET")), ("TEST", Value::Null)])),
        ]),
    );
    let Some((_, mut resistor)) = first_resistor(&device) else {
        return Err(String::from("StopIteration: the device file has no part with a resistance"));
    };
    resistor.put("pins", pyjson::object(vec![("1", py::text("ODDNET")), ("2", net_name(1))]));
    parts.put("R999", resistor);
    odd_device.put("parts", parts);
    let mut more_nets = nets.clone();
    more_nets.push(pyjson::object(vec![("name", py::text("ODDNET")), ("kind", nets[0].get("kind").cloned().unwrap_or(Value::Null))]));
    odd_device.put("nets", Value::List(more_nets));
    scene.put(&dev, bytes_of(&odd_device));
    let odd = made(&mut scene, &root, &dev, &res, None)?;
    let mut bad = checks::whole(&odd, &odd_device);
    bad.extend(checks::joined(&odd, &odd_device));
    bad.extend(checks::collide(&odd, &facts.ty));
    let off = texts(odd.get("off"));
    if !(off.iter().any(|o| o.as_str() == "ZZ9") && off.iter().any(|o| o.as_str() == "R999")) {
        bad.push(String::from("they aren't in the list of parts that are not on the board"));
    }
    r.check("a part and a net that nobody has seen come through", bad, "");

    let bare = made(&mut scene, &root, &dev, &res, Some(&format!("{}/none", SCENE)))?;
    let mut bad = checks::whole(&bare, &odd_device);
    bad.extend(checks::joined(&bare, &odd_device));
    let blocks = count(bare.get("sheet").and_then(|s| s.get("blocks")));
    r.check("a device with no hints for its schematic still gets one", bad, &format!("{} blocks, placed by what they join", blocks));
    r.check("and nothing in it lies on anything else", checks::collide(&bare, &facts.ty), "");

    let mut fewer = device.clone();
    let mut parts = field(&fewer, "parts")?;
    let mut gone = Vec::new();
    if let Value::Object(fields) = &mut parts {
        let keep = if fields.len() > 12 { fields.len() - 12 } else { 0 };
        for (reference, _) in fields.iter().skip(keep) {
            gone.push(reference.clone());
        }
        fields.truncate(keep);
    }
    fewer.put("parts", parts);
    scene.put(&dev, bytes_of(&fewer));
    let small = made(&mut scene, &root, &dev, &res, None)?;
    let mut bad = checks::whole(&small, &fewer);
    bad.extend(checks::joined(&small, &fewer));
    r.check("a device with fewer parts comes through", bad, &format!("without {}", py::join(&gone, " ")));

    scene.put(&dev, device_bytes.clone());
    let empty = format!("{}/empty", SCENE);
    scene.put(&format!("{}/.keep", empty), Vec::new());
    let early = made(&mut scene, &root, &dev, &empty, None)?;
    let mut bad = checks::whole(&early, &device);
    bad.extend(checks::joined(&early, &device));
    if !matches!(early.get("board"), Some(Value::Null) | None) {
        bad.push(String::from("it has a board"));
    }
    if let Some(Value::List(stations)) = early.get("stations") {
        for s in stations {
            let verdict = text_of(s.get("verdict"));
            if verdict.as_str() != "not run" {
                bad.push(format!("{} says {}", text_of(s.get("station")), verdict));
            }
        }
    }
    if count(early.get("off")) != count(device.get("parts")) {
        bad.push(String::from("it doesn't say that no part is placed"));
    }
    r.check("a device with no board and no results comes through", bad, "");

    let fixture_at = format!("{}/viewer/fixtures/findings.json", root);
    let fixture = scene.read(&fixture_at)?;
    let made_up = model::loads(&model::utf8(fixture.clone(), &fixture_at)?, "findings.json")?;
    scene.put(&format!("{}/findings.json", res), fixture);
    let more = made(&mut scene, &root, &dev, &res, None)?;
    let mut bad = checks::shown_as_given(&more, &made_up);
    let first_figure = match more.get("findings") {
        Some(Value::List(items)) if !items.is_empty() => items[0].clone(),
        _ => Value::Null,
    };
    let share = first_figure.get("share").map(py::float_of_value).unwrap_or(f64::NAN);
    if text_of(first_figure.get("station")).as_str() != "fixture-surge" || !(share >= 1.9) {
        bad.push(String::from("the figure past its limit doesn't come first"));
    }
    r.check("findings.json is shown as the rest is (made-up figures, from fixtures/)", bad, &format!("{} stations", count(made_up.get("stations"))));

    if r.faults.is_empty() {
        println!("all of the checks pass");
    } else {
        println!("{} of the checks fail", r.faults.len());
    }
    Ok(r.faults.is_empty())
}

fn main() {
    match run() {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(why) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    }
}
