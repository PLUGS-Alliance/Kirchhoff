//! `runview_cli RUN_FOLDER [--check] [--commit TEXT]`: one run's result page.
//! `runview_cli run RUN_FOLDER [--quick] [--fresh]`: run the Bench for that request, then make its page.
//!
//! Making a page reads RUN_FOLDER/request.json, the files it names (paths from the repository's root), RUN_FOLDER/made.json
//! if a run made some of them, runview/runview.json and the page's own files; it writes RUN_FOLDER/result.json and
//! RUN_FOLDER/result.html. With `--check` it writes nothing and exits with 1 if either file is not what the inputs make
//! now. The root is `$KIRCHHOFF_ROOT`, or the folder at or above the working folder that holds `runview/runview.json`.
//!
//! `run` builds what runview.json's `run.build` names, then starts the steps of the core's plan (src/plan.rs): the
//! twin through every station (//fullrun:carry), the results kept (//fullrun:keep), and the island station on each
//! profile's worst island. Each step's output goes to RUN_FOLDER/logs/. It writes RUN_FOLDER/made.json, which names the
//! commit, the key, the steps and the file each role now comes from, and then makes the page. A run whose made.json
//! has this tree's key, as quick or as full, is not run again unless `--fresh`.
//!
//! This is the adapter: it reads files through the standard library and starts programs through //run, so no proof
//! covers it. The decisions are the core's (src/), and the page's guard is page_safe's, proved.

use pyjson::Value;
use runview::util::{at, items, text};
use runview::Input;

fn fail(what: &str) -> ! {
    eprintln!("runview: {}", what);
    std::process::exit(2);
}

fn here() -> String {
    match std::env::var("BUILD_WORKING_DIRECTORY") {
        Ok(d) if !d.is_empty() => d,
        _ => match std::env::current_dir() {
            Ok(d) => match d.to_str() {
                Some(s) => String::from(s),
                None => String::from("."),
            },
            Err(_) => String::from("."),
        },
    }
}

fn root() -> String {
    if let Ok(r) = std::env::var("KIRCHHOFF_ROOT") {
        if !r.is_empty() {
            return r;
        }
    }
    let mut dir = here();
    loop {
        if std::fs::metadata(&format!("{}/runview/runview.json", dir)).is_ok() {
            return dir;
        }
        match dir.rfind('/') {
            Some(0) | None => fail("no runview/runview.json at or above this folder; set KIRCHHOFF_ROOT"),
            Some(i) => dir = String::from(&dir[..i]),
        }
    }
}

fn absolute(path: &str) -> String {
    if path.starts_with('/') {
        String::from(path)
    } else {
        format!("{}/{}", here(), path)
    }
}

fn read(root: &str, path: &str) -> Result<Vec<u8>, String> {
    let full = if path.starts_with('/') { String::from(path) } else { format!("{}/{}", root, path) };
    match std::fs::read(&full) {
        Ok(b) => Ok(b),
        Err(e) => Err(format!("couldn't read {}: {}", path, e)),
    }
}

fn input(root: &str, role: &str, path: &str) -> Result<Input, String> {
    let bytes = read(root, path)?;
    let sum = sha256::hex(&bytes);
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Input { role: String::from(role), path: String::from(path), sha256: sum, text: text }),
        Err(_) => Err(format!("{} is not UTF-8", path)),
    }
}

fn base64(bytes: &[u8]) -> String {
    let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let w = (b0 << 16) | (b1 << 8) | b2;
        out.push(table[((w >> 18) & 63) as usize] as char);
        out.push(table[((w >> 12) & 63) as usize] as char);
        out.push(if i + 1 < bytes.len() { table[((w >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i + 2 < bytes.len() { table[(w & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

/// A run folder as a path from the root, so that the stamp names no folder of this machine.
fn from_root(root: &str, folder: &str) -> String {
    let full = absolute(folder);
    let prefix = format!("{}/", root);
    match full.strip_prefix(&prefix) {
        Some(rest) => String::from(rest.trim_end_matches('/')),
        None => fail(&format!("{} is not inside the repository at {}", folder, root)),
    }
}

const USAGE: &str = "usage: runview_cli RUN_FOLDER [--check] [--commit TEXT] | runview_cli run RUN_FOLDER [--quick] [--fresh]";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && args[1] == "run" {
        let mut folder = String::new();
        let mut quick = false;
        let mut fresh = false;
        for a in &args[2..] {
            if a == "--quick" {
                quick = true;
            } else if a == "--fresh" {
                fresh = true;
            } else if folder.is_empty() && !a.starts_with("--") {
                folder = a.clone();
            } else {
                fail(USAGE);
            }
        }
        if folder.is_empty() {
            fail(USAGE);
        }
        let root = root();
        let run = from_root(&root, &folder);
        rerun(&root, &run, quick, fresh);
        make(&root, &run, false, "");
        return;
    }
    let mut folder = String::new();
    let mut check = false;
    let mut commit = String::new();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--check" {
            check = true;
        } else if a == "--commit" && i + 1 < args.len() {
            i += 1;
            commit = args[i].clone();
        } else if folder.is_empty() && !a.starts_with("--") {
            folder = args[i].clone();
        } else {
            fail(USAGE);
        }
        i += 1;
    }
    if folder.is_empty() {
        fail(USAGE);
    }
    let root = root();
    let run = from_root(&root, &folder);
    make(&root, &run, check, &commit);
}

/// Makes RUN/result.json and RUN/result.html, or with `check` says whether they are what the inputs make now.
fn make(root: &str, run: &str, check: bool, commit: &str) {
    let root = String::from(root);
    let run = String::from(run);
    let commit = String::from(commit);

    let facts_bytes = match read(&root, "runview/runview.json") {
        Ok(b) => b,
        Err(e) => fail(&e),
    };
    let facts_value = match pyjson::loads(&String::from_utf8_lossy(&facts_bytes)) {
        Ok(v) => v,
        Err(e) => fail(&format!("runview/runview.json: {}", e.text())),
    };
    let facts = match runview::bundle::Facts::read(&facts_value) {
        Ok(f) => f,
        Err(e) => fail(&e),
    };

    let mut inputs: Vec<Input> = Vec::new();
    let request_path = format!("{}/request.json", run);
    let request = match input(&root, "request", &request_path) {
        Ok(i) => i,
        Err(e) => fail(&e),
    };
    let request_value: Value = match pyjson::loads(&request.text) {
        Ok(v) => v,
        Err(e) => fail(&format!("{}: {}", request_path, e.text())),
    };
    inputs.push(request);
    let mut missing: Vec<String> = Vec::new();
    // A run that made some of the files (`runview run`) names them in made.json; each stands in for the one asked.
    let made_path = format!("{}/made.json", run);
    let made_value: Option<Value> = match input(&root, "rerun", &made_path) {
        Ok(m) => match pyjson::loads(&m.text) {
            Ok(v) => {
                inputs.push(m);
                Some(v)
            }
            Err(e) => fail(&format!("{}: {}", made_path, e.text())),
        },
        Err(_) => None,
    };
    for (role, path) in runview::plan::files(&request_value, made_value.as_ref()) {
        match input(&root, &role, &path) {
            Ok(i) => inputs.push(i),
            Err(e) => missing.push(e),
        }
    }
    let weights = text(request_value.get("weights"));
    if !weights.is_empty() {
        match input(&root, "weights", &weights) {
            Ok(i) => inputs.push(i),
            Err(e) => missing.push(e),
        }
    }
    for m in &missing {
        eprintln!("runview: {}", m);
    }

    let bundle = match runview::compose(&inputs, &facts, &commit) {
        Ok(b) => b,
        Err(e) => fail(&e),
    };
    let json = pyjson::dumps(&bundle);

    let page_file = |key: &str| -> Vec<u8> {
        let path = text(at(&facts_value, &["page", key]));
        match read(&root, &path) {
            Ok(b) => b,
            Err(e) => fail(&e),
        }
    };
    let template = String::from_utf8_lossy(&page_file("template")).into_owned();
    let style = String::from_utf8_lossy(&page_file("style")).into_owned();
    let code = String::from_utf8_lossy(&page_file("code")).into_owned();
    let font = base64(&page_file("font"));
    let title = format!("{}: {}", text(request_value.get("id")), text(at(&bundle, &["run", "device"])));
    let parts = runview::page::Parts { template: &template, style: &style, code: &code, font_base64: &font, title: &title };
    let page = match runview::page::fill(&parts, &json) {
        Ok(p) => p,
        Err(e) => fail(&e),
    };

    let out_json = format!("{}/{}/result.json", root, run);
    let out_page = format!("{}/{}/result.html", root, run);
    if check {
        let same_json = std::fs::read(&out_json).map(|b| b == json.as_bytes()).unwrap_or(false);
        let same_page = std::fs::read(&out_page).map(|b| b == page.as_bytes()).unwrap_or(false);
        if same_json && same_page {
            println!("{}: result.json and result.html are what the inputs make", run);
            return;
        }
        println!("{}: {} is not what the inputs make", run, if same_json { "result.html" } else { "result.json" });
        std::process::exit(1);
    }
    if let Err(e) = std::fs::write(&out_json, json.as_bytes()) {
        fail(&format!("couldn't write {}: {}", out_json, e));
    }
    if let Err(e) = std::fs::write(&out_page, page.as_bytes()) {
        fail(&format!("couldn't write {}: {}", out_page, e));
    }
    println!(
        "{}: score {} (A {}, Q {}), {} stations, {} findings, {} inputs; wrote result.json ({} bytes) and result.html ({} bytes)",
        run,
        num_text(at(&bundle, &["score", "score"])),
        num_text(at(&bundle, &["score", "A"])),
        num_text(at(&bundle, &["score", "Q"])),
        items(bundle.get("stations")).len(),
        num_text(bundle.get("findings")),
        inputs.len(),
        json.len(),
        page.len()
    );
}

fn num_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Float(x)) => pyjson::float_repr(*x),
        Some(Value::Int(t)) => t.clone(),
        _ => String::from("none"),
    }
}

/// What `git` prints, or "" if it fails.
fn git(root: &str, args: &[&str]) -> String {
    match run::run("git", args, Some(root), None) {
        Ok(out) if out.succeeded() => String::from(String::from_utf8_lossy(&out.stdout).trim()),
        _ => String::new(),
    }
}

/// The paths a run's stations do not read: the runs themselves, and runview/, which only makes the page.
const NOT_READ: [&str; 2] = [":(exclude)runs", ":(exclude)runview"];

/// Whether everything the stations read is committed.
fn clean(root: &str) -> bool {
    let mut args = vec!["status", "--porcelain", "--", "."];
    args.extend_from_slice(&NOT_READ);
    match run::run("git", &args, Some(root), None) {
        Ok(out) => out.succeeded() && out.stdout.iter().all(|b| b.is_ascii_whitespace()),
        Err(_) => false,
    }
}

/// Whether everything the stations read is the same at HEAD as at `commit`, and committed.
fn same_tree(root: &str, commit: &str) -> bool {
    if commit.is_empty() || !clean(root) {
        return false;
    }
    let mut args = vec!["diff", "--quiet", commit, "HEAD", "--", "."];
    args.extend_from_slice(&NOT_READ);
    match run::run("git", &args, Some(root), None) {
        Ok(out) => out.succeeded(),
        Err(_) => false,
    }
}

fn write_file(root: &str, path: &str, bytes: &[u8]) {
    let full = format!("{}/{}", root, path);
    if let Some(i) = full.rfind('/') {
        if let Err(e) = std::fs::create_dir_all(&full[..i]) {
            fail(&format!("couldn't make the folder of {}: {}", path, e));
        }
    }
    if let Err(e) = std::fs::write(&full, bytes) {
        fail(&format!("couldn't write {}: {}", path, e));
    }
}

fn seconds_text(s: f64) -> Value {
    Value::Float(((s * 10.0).round()) / 10.0)
}

/// made.json: what the run did and the file each role now comes from.
fn made_json(commit: &str, clean: bool, quick: bool, done: bool, said: &str, steps: &[Value], made: &[(String, String)]) -> Value {
    let mut files = Vec::new();
    for (role, path) in made {
        files.push((role.clone(), Value::Text(path.clone())));
    }
    Value::Object(vec![
        (String::from("about"), Value::Text(String::from("What `runview_cli run` did for this run: the commit it ran on, whether everything the stations read was committed (`clean`), quick or full, whether every step ended, each step with its exit code, seconds and commit (a step done by an earlier run on the same tree keeps its own), carry's last word, and the file each role came from. See runview/README.md."))),
        (String::from("commit"), Value::Text(String::from(commit))),
        (String::from("clean"), Value::Bool(clean)),
        (String::from("quick"), Value::Bool(quick)),
        (String::from("done"), Value::Bool(done)),
        (String::from("said"), Value::Text(String::from(said))),
        (String::from("steps"), Value::List(steps.to_vec())),
        (String::from("files"), Value::Object(files)),
    ])
}

/// Runs the Bench for RUN's request, starting after the steps an earlier run already did on the same tree.
fn rerun(root: &str, run: &str, quick: bool, fresh: bool) {
    let facts = match read(root, "runview/runview.json").map(|b| pyjson::loads(&String::from_utf8_lossy(&b)).ok()) {
        Ok(Some(v)) => v,
        _ => fail("couldn't read runview/runview.json"),
    };
    let Some(run_facts) = facts.get("run") else { fail("runview/runview.json has no `run`") };
    let request = match read(root, &format!("{}/request.json", run)).map(|b| pyjson::loads(&String::from_utf8_lossy(&b)).ok()) {
        Ok(Some(v)) => v,
        _ => fail(&format!("couldn't read {}/request.json", run)),
    };
    let plan = match runview::plan::plan(&request, run_facts, root, run, quick) {
        Ok(p) => p,
        Err(e) => fail(&e),
    };
    let commit = git(root, &["rev-parse", "--short=12", "HEAD"]);
    let is_clean = clean(root);
    if !is_clean {
        println!("{}: the tree has changes not committed, so a later run will not start after this one's steps", run);
    }
    // What an earlier run on this tree already did.
    let earlier: Option<Value> = match read(root, &format!("{}/made.json", run)) {
        Ok(bytes) => pyjson::loads(&String::from_utf8_lossy(&bytes)).ok(),
        Err(_) => None,
    };
    let mut from = 0;
    let mut steps: Vec<Value> = Vec::new();
    let mut said = String::new();
    if let (false, Some(m)) = (fresh, earlier.as_ref()) {
        from = runview::plan::done_steps(m, &plan, root, same_tree(root, &text(m.get("commit"))), quick);
        if from > 0 {
            let starts = plan.steps.iter().take(from).filter(|s| matches!(s, runview::plan::Step::Start { .. })).count();
            let before = text(m.get("commit"));
            for s in items(m.get("steps")).iter().take(starts) {
                let mut kept: Vec<(String, Value)> = Vec::new();
                for (k, v) in pyjson_fields(s) {
                    kept.push((k, v));
                }
                if s.get("commit").is_none() {
                    kept.push((String::from("commit"), Value::Text(before.clone())));
                }
                steps.push(Value::Object(kept));
            }
            said = text(m.get("said"));
        }
    }
    if from == plan.steps.len() {
        println!("{}: made.json already holds every step on this tree ({}); making the page only. --fresh runs them again.", run, commit);
        return;
    }
    if from > 0 {
        println!("{}: {} steps already done on this tree; starting after them. --fresh runs them again.", run, steps.len());
    }

    // Build what the run starts. A binary older than its source would run old code on this tree.
    let bazel = match std::env::var("BAZEL") {
        Ok(b) if !b.is_empty() => b,
        _ => String::from("bazel"),
    };
    let home = std::env::var("HOME").unwrap_or_default();
    let mut build: Vec<String> = vec![String::from("build")];
    for f in items(at(run_facts, &["build", "flags"])) {
        build.push(text(Some(f)).replace("{HOME}", &home));
    }
    for t in items(at(run_facts, &["build", "targets"])) {
        build.push(text(Some(t)));
    }
    println!("{}: building {} targets", run, items(at(run_facts, &["build", "targets"])).len());
    let build_refs: Vec<&str> = build.iter().map(|s| s.as_str()).collect();
    match run::run(&bazel, &build_refs, Some(root), None) {
        Ok(out) if out.succeeded() => {}
        Ok(out) => fail(&format!("the build failed:\n{}", String::from_utf8_lossy(&out.stderr))),
        Err(e) => fail(&format!("couldn't start {} (set BAZEL to Bazel's path): {}", bazel, e)),
    }

    // Each folder that a step still to run fills starts empty: carry wants an empty folder, and nothing of an earlier
    // run may stay in this one's results.
    for folder in runview::plan::clears(&plan, from) {
        let _ = std::fs::remove_dir_all(format!("{}/{}", root, folder));
    }
    let _ = std::fs::remove_file(format!("{}/{}/made.json", root, run));

    for step in plan.steps.iter().skip(from) {
        match step {
            runview::plan::Step::Copy { from: source, to } => match read(root, source) {
                Ok(bytes) => write_file(root, to, &bytes),
                Err(e) => fail(&e),
            },
            runview::plan::Step::Start { name, program, args, said: log, fails_are_verdicts, .. } => {
                println!("{}: {} ...", run, name);
                let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                let began = std::time::Instant::now();
                let out = match run::run(program, &arg_refs, Some(root), None) {
                    Ok(o) => o,
                    Err(e) => fail(&format!("couldn't start {}: {}", program, e)),
                };
                let took = began.elapsed().as_secs_f64();
                let mut printed = out.stdout.clone();
                printed.extend_from_slice(&out.stderr);
                // A program prints its run's folders as it was given them; the log names them from the root.
                let printed = String::from_utf8_lossy(&printed).replace(&format!("{}/", root), "");
                write_file(root, log, printed.as_bytes());
                let code: i64 = match out.status {
                    run::Status::Exited(c) => c as i64,
                    run::Status::Killed(s) => 128 + s as i64,
                };
                if name == "carry" {
                    // carry's last word is its headline: the trip time, ` trip: `, and the verdict, as `FAIL in trip, hydro-quebec`.
                    if let Some(line) = printed.lines().filter(|l| l.contains(" trip: ")).last() {
                        said = String::from(line.trim());
                    }
                }
                steps.push(Value::Object(vec![
                    (String::from("name"), Value::Text(name.clone())),
                    (String::from("code"), Value::Int(format!("{}", code))),
                    (String::from("seconds"), seconds_text(took)),
                    (String::from("commit"), Value::Text(commit.clone())),
                    (String::from("args"), Value::List(runview::plan::shown_args(args, root).into_iter().map(Value::Text).collect())),
                ]));
                println!("{}: {} ended with {} after {:.0} s; its words are in {}", run, name, code, took, log);
                let ok = code == 0 || (code == 1 && *fails_are_verdicts);
                if !ok {
                    let m = made_json(&commit, is_clean, quick, false, &said, &steps, &plan.made);
                    write_file(root, &format!("{}/made.json", run), pyjson::dumps(&m).as_bytes());
                    fail(&format!("{} failed with {}; see {}", name, code, log));
                }
                let m = made_json(&commit, is_clean, quick, false, &said, &steps, &plan.made);
                write_file(root, &format!("{}/made.json", run), pyjson::dumps(&m).as_bytes());
            }
        }
    }
    let m = made_json(&commit, is_clean, quick, true, &said, &steps, &plan.made);
    write_file(root, &format!("{}/made.json", run), pyjson::dumps(&m).as_bytes());
    println!("{}: the run is done at {}: {}", run, commit, said);
}

fn pyjson_fields(v: &Value) -> Vec<(String, Value)> {
    match v {
        Value::Object(f) => f.clone(),
        _ => Vec::new(),
    }
}
