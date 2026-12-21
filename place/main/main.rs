//! The Bench's stages in Rattle: 1 to 5, the device's life (the crate `lifecycle`), and 6 to 10, the device in place
//! (the crate `place`). It took the place of `stages/run.py` and the stages' Python, retired on 21 December 2026, and
//! writes the same files.
//!
//! `stages [--quick] [--only N ...] [--seed 7] [--out results/stages] [--root .]`
//! `stages --only N --prompt [--seed 7] [--root .]`: the task of stage N (2 to 5) as a model is asked it
//! `stages --only N --ask MODEL [--seed 7] [--root .]`: asks the model once and keeps its answer (`ask.rs`)
//!
//! Each stage reads its facts from `places/<id>.json` and its pool from `stages/pool/`, draws from the Draw port (the
//! crate `draw`, xoshiro256** seeded by SplitMix64), and writes `results/stages/NN-name/`: one JSON-lines file for each
//! part, `predictions.json` with its hash, and `summary.json`. The exit code is 0 when no stage fails.
//!
//! This is the adapter around the library `place`: it reads the command line, and it starts `git` through `//run` for a
//! file pinned in another of PLUGS's repositories (stage 10's yields), which the library checks by its sha256. `run`
//! calls the C library, so this binary is unproved; the library is proved safe.

#![targets("x86_64-linux")]

mod ask;

use place::common::{self, Context, Stage};
use place::place::Shown;
use place::value::{self, s, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn seconds() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(_) => 0.0,
    }
}

fn usage() -> ! {
    eprintln!("usage: stages [--quick] [--only N ...] [--seed 7] [--out results/stages] [--root .]");
    eprintln!("       stages --only N (--prompt | --ask MODEL) [--seed 7] [--root .]");
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut quick = false;
    let mut only: Vec<i64> = Vec::new();
    let mut seed: u64 = 7;
    let mut root = String::from(".");
    let mut out: Option<String> = None;
    let mut prompt = false;
    let mut model: Option<String> = None;
    let mut k = 1;
    while k < args.len() {
        let arg = args[k].as_str();
        if arg == "--quick" {
            quick = true;
        } else if arg == "--only" {
            while k + 1 < args.len() && !args[k + 1].starts_with("--") {
                k += 1;
                match args[k].parse::<i64>() {
                    Ok(n) => only.push(n),
                    Err(_) => usage(),
                }
            }
        } else if arg == "--seed" && k + 1 < args.len() {
            k += 1;
            seed = match args[k].parse::<u64>() {
                Ok(n) => n,
                Err(_) => usage(),
            };
        } else if arg == "--out" && k + 1 < args.len() {
            k += 1;
            out = Some(args[k].clone());
        } else if arg == "--root" && k + 1 < args.len() {
            k += 1;
            root = args[k].clone();
        } else if arg == "--prompt" {
            prompt = true;
        } else if arg == "--ask" && k + 1 < args.len() {
            k += 1;
            model = Some(args[k].clone());
        } else {
            usage();
        }
        k += 1;
    }
    let out = match out {
        Some(path) => path,
        None => format!("{}/results/stages", root),
    };
    // Where the limits file is, the Specification port says.
    let limits_file = spec_pinned::limits_path(common::specification(&root).1.at("class").text());
    // The profile the stages read their rules under, the Specification's default, which the stamp names. Without the
    // Specification the stages that need its rules can't run (`rules`), and the stamp says why there is no profile.
    let profile = match spec_pinned::load(&root, None, false) {
        Ok(spec) => match spec.profile(None) {
            Ok((name, _)) => name,
            Err(why) => format!("none: {}", why.0),
        },
        Err(why) => format!("none: {}", why.0),
    };
    let mut ctx = common::Context::new(&root, &out, quick, seed, &limits_file, &profile);
    ctx.rules = rules(&root);
    if prompt || model.is_some() {
        if only.len() != 1 || (prompt && model.is_some()) {
            usage();
        }
        task(&ctx, only[0], model);
    }
    let mut failed = false;
    let mut rows = Vec::new();
    for n in 1..11 {
        if only.len() > 0 && !only.contains(&n) {
            continue;
        }
        let began = seconds();
        let row = match n {
            1 => or_not(&ctx, "design", lifecycle::s01::run(&ctx)),
            2 => or_not(&ctx, "supply", lifecycle::s02::run(&ctx)),
            3 => or_not(&ctx, "assembly", lifecycle::s03::run(&ctx)),
            4 => match limits(&root, &lifecycle::s04::spec_keys(&ctx)) {
                Ok(found) => or_not(&ctx, "test", lifecycle::s04::run(&ctx, &found)),
                Err(why) => could_not_run_world(&ctx, "test", why),
            },
            5 => or_not(&ctx, "teardown", lifecycle::s05::run(&ctx)),
            6..=9 if place::place::needs_rules(&ctx, PLACES[(n - 6) as usize]) && ctx.rules.is_err() => {
                could_not_run(&ctx, PLACES[(n - 6) as usize], ctx.rules.clone().err().unwrap())
            }
            6 => place::s06::run(&ctx),
            7 => place::s07::run(&ctx),
            8 => place::s08::run(&ctx),
            9 => place::s09::run(&ctx),
            _ => {
                let pin = place::s10::yields_pin(&ctx);
                match place::place::pinned(&pin, show(&root, &pin)) {
                    Ok(bytes) => match String::from_utf8(bytes) {
                        Ok(text) => place::s10::run(&ctx, &text),
                        Err(_) => could_not_run(&ctx, "country", String::from("the yields file is not UTF-8")),
                    },
                    Err(why) => could_not_run(&ctx, "country", why),
                }
            }
        };
        let took = value::round_to(seconds() - began, 1);
        let verdict = row.at("verdict").text();
        if verdict == "fail" {
            failed = true;
        }
        let score = match row.get("score") {
            Some(Value::Null) | None => String::new(),
            Some(v) => value::fixed(v.num(), 3),
        };
        println!("{:2}  {:38} {:12} {:>6}  {:6.1} s", n, row.at("title").text(), verdict, score, took);
        let mut row = row;
        row.set("seconds", value::f(took));
        rows.push(row);
    }
    // The ten summaries in one file, for the viewer, on a full run only, as stages/run.py writes it.
    let _ = std::fs::create_dir_all(&out);
    if only.len() == 0 {
        let whole = value::obj(vec![
            ("stamp", ctx.stamp.clone()), ("specification", ctx.stamp.at("specification").clone()), ("stages", Value::List(rows)),
        ]);
        let _ = std::fs::write(format!("{}/stages.json", out), whole.dumps(true, false));
    }
    std::process::exit(if failed { 1 } else { 0 });
}

/// Stage `n`'s task for a model: its prompt printed, or with `model`, asked once and kept. Only stages 2 to 5 set a
/// model a task. It does not return.
fn task(ctx: &Context, n: i64, model: Option<String>) -> ! {
    let (id, system, asked) = match n {
        2 => ("supply", lifecycle::s02::SYSTEM, lifecycle::s02::prompt(ctx)),
        3 => ("assembly", lifecycle::s03::SYSTEM, Ok(lifecycle::s03::prompt(ctx))),
        4 => ("test", lifecycle::s04::SYSTEM, match limits(&ctx.root, &lifecycle::s04::spec_keys(ctx)) {
            Ok(found) => lifecycle::s04::prompt(ctx, &found),
            Err(why) => Err(why),
        }),
        5 => ("teardown", lifecycle::s05::SYSTEM, Ok(lifecycle::s05::prompt(ctx))),
        _ => {
            eprintln!("stage {} sets a model no task: stages 2 to 5 do", n);
            std::process::exit(2);
        }
    };
    let prompt = match asked {
        Ok(text) => text,
        Err(why) => {
            eprintln!("{}", why);
            std::process::exit(1);
        }
    };
    let Some(model) = model else {
        println!("{}", prompt);
        std::process::exit(0);
    };
    let stage = Stage::from(common::world(&ctx.root, id).at("stage"));
    match ask::ask_and_keep(&ctx.root, &stage, &model, system, &prompt) {
        Ok(line) => {
            println!("{}", line);
            std::process::exit(0);
        }
        Err(why) => {
            eprintln!("{}", why);
            std::process::exit(1);
        }
    }
}

/// A stage of 1 to 5 that stopped, as a Python stage stops with `SystemExit`: its summary says why.
fn or_not(ctx: &Context, id: &str, done: Result<Value, String>) -> Value {
    match done {
        Ok(row) => row,
        Err(why) => could_not_run_world(ctx, id, why),
    }
}

fn could_not_run_world(ctx: &Context, id: &str, why: String) -> Value {
    let stage = Stage::from(common::world(&ctx.root, id).at("stage"));
    common::summary(ctx, &stage, "could not run", Value::Null, &[], vec![("why", s(&why))])
}

/// The place files of stages 6 to 9, in order.
const PLACES: [&str; 4] = ["house", "neighbourhood", "city", "province"];

/// The Specification's rules under its default profile, each as its figure's text, as `bench/spec.py`'s
/// `default().rules()` gives them: the pinned class read through git by //spec/pinned.
fn rules(root: &str) -> Result<Vec<(String, String)>, String> {
    let spec = match spec_pinned::load(root, None, false) {
        Ok(spec) => spec,
        Err(why) => return Err(why.0),
    };
    let found = match spec.rules(None) {
        Ok(found) => found,
        Err(why) => return Err(why.0),
    };
    let mut out = Vec::new();
    for (key, figure) in found {
        if let json::Json::List(items) = figure {
            if let Some(json::Json::Text(text)) = items.first() {
                out.push((key, text.clone()));
            }
        }
    }
    Ok(out)
}

/// The Specification's limits for keys, under the default profile, as `bench/spec.py`'s `L` gives them: the pinned
/// class read through git by //spec/pinned, and our reading of it as figures.
fn limits(root: &str, keys: &[String]) -> Result<Vec<(String, f64)>, String> {
    let spec = match spec_pinned::load(root, None, false) {
        Ok(spec) => spec,
        Err(why) => return Err(why.0),
    };
    let mut out = Vec::new();
    for key in keys {
        match spec.limit(key, None) {
            Ok(x) => out.push((key.clone(), x)),
            Err(why) => return Err(why.0),
        }
    }
    Ok(out)
}

/// A stage that can't run writes only its summary, with why, as `stages/run.py` does on a `SystemExit`.
fn could_not_run(ctx: &Context, id: &str, why: String) -> Value {
    let stage = Stage::from(place::place::place_file(ctx, id).at("stage"));
    common::summary(ctx, &stage, "could not run", Value::Null, &[], vec![("why", s(&why))])
}

fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
}

/// The folder that holds `path`, as `pathlib`'s `parent` gives it.
fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&trimmed[..at]),
        None => String::from("."),
    }
}

/// The root as a whole path, as Python's `Path.resolve` gives it for a plain folder.
fn whole(root: &str) -> String {
    if root.starts_with('/') {
        return String::from(root.trim_end_matches('/'));
    }
    let here = match std::env::current_dir() {
        Ok(path) => match path.to_str() {
            Some(text) => String::from(text),
            None => return String::from(root),
        },
        Err(_) => return String::from(root),
    };
    if root == "." || root.is_empty() {
        return here;
    }
    format!("{}/{}", here, root.trim_start_matches("./").trim_end_matches('/'))
}

/// Where PLUGS's models repository is: `$PLUGS_MODELS_REPOSITORY`, or a folder named `plugs-models` beside the root or
/// beside its parent, as `stages/place.py`'s `plugs_models_repository` finds it.
fn models_repository(root: &str) -> Option<String> {
    let mut places = Vec::new();
    if let Ok(named) = std::env::var("PLUGS_MODELS_REPOSITORY") {
        if !named.is_empty() {
            places.push(named);
        }
    }
    let root = whole(root);
    places.push(format!("{}/plugs-models", parent(&root)));
    places.push(format!("{}/plugs-models", parent(&parent(&root))));
    for place in places {
        if exists(&format!("{}/.git", place)) {
            return Some(place);
        }
    }
    None
}

/// A pinned file's bytes at its commit, by `git show COMMIT:PATH`. The library checks them.
fn show(root: &str, pin: &Value) -> Shown {
    let Some(repository) = models_repository(root) else {
        return Shown::NoRepository;
    };
    let at = format!("{}:{}", pin.at("commit").text(), pin.at("path").text());
    match run::run("git", &["-C", &repository, "show", &at], None, None) {
        Ok(done) => {
            if done.succeeded() {
                Shown::Bytes(done.stdout)
            } else {
                Shown::Failed
            }
        }
        Err(_) => Shown::Failed,
    }
}
