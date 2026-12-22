//! The Bench's stages in Rattle: 1 to 5, the device's life (the crate `lifecycle`), and 6 to 10, the device in place
//! (the crate `place`). It took the place of `stages/run.py` and the stages' Python, retired on 21 December 2026, and
//! writes the same files.
//!
//! `stages [--device DEVICE.json] [--results FOLDER] [--quick] [--only N ...] [--seed 7] [--out FOLDER] [--root .]`
//! `stages --only N --prompt [--device ...] [--seed 7] [--root .]`: the task of stage N (2 to 5) as a model is asked it
//! `stages --only N --ask MODEL [--device ...] [--seed 7] [--root .]`: asks the model once and keeps its answer (`ask.rs`)
//!
//! The device's class decides the rest: its class file (classes/CLASS.json) names the worlds, the places, the pools, the
//! fact files and the results folders, and the Specification port finds the class's pin and limits. With no `--device` it
//! is the pinned class's own device. `--results` is the folder of the device's kept run; a device that is not its
//! class's own has to say it, so that no stage reads another device's figures. A stage that the class has no world,
//! place or pool for could not run, and says which is missing.
//!
//! Each stage draws from the Draw port (the crate `draw`, xoshiro256** seeded by SplitMix64), and writes `NN-name/` in
//! the folder of `--out` (the class's `results.stages`): one JSON-lines file for each part, `predictions.json` with its
//! hash, and `summary.json`. The exit code is 0 when no stage fails.
//!
//! This is the adapter around the library `place`: it reads the command line, and it starts `git` through `//run` for a
//! file pinned in another of PLUGS's repositories (stage 10's yields), which the library checks by its sha256. `run`
//! calls the C library, so this binary is unproved; the library is proved safe.

#![targets("x86_64-linux")]

mod ask;

use place::common::{self, Context, Setup, Stage};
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
    eprintln!("usage: stages [--device DEVICE.json] [--results FOLDER] [--quick] [--only N ...] [--seed 7] [--out FOLDER] [--root .]");
    eprintln!("       stages --only N (--prompt | --ask MODEL) [--device DEVICE.json] [--results FOLDER] [--seed 7] [--root .]");
    std::process::exit(2);
}

fn stop(why: String) -> ! {
    eprintln!("stages: {}", why);
    std::process::exit(2);
}

/// A path that was given, from the root if it is under it, as the stamps and the class files write paths.
fn from_root(root: &str, path: &str) -> String {
    let given = whole(path);
    match given.strip_prefix(&format!("{}/", whole(root))) {
        Some(rest) => String::from(rest),
        None => given,
    }
}

/// What the run is of: the device and its class, and where the Specification port keeps the class's pin and limits.
fn setup(root: &str, device: Option<String>, results: Option<String>) -> Result<Setup, String> {
    let class = classes::open(root, device.as_deref())?;
    let own = class.need("device");
    let design = match device {
        Some(path) => from_root(root, &path),
        None => own.clone()?,
    };
    let results = match results {
        Some(path) => from_root(root, &path),
        None => match own {
            Ok(own) if own == design => class.need("results.device")?,
            _ => return Err(format!("{} is not the {} class's own device, so --results has to name the folder of its run", design, class.name)),
        },
    };
    let pin = match spec_pinned::pin_path(root, Some(&class.name)) {
        Ok(pin) => pin,
        Err(why) => return Err(why.0),
    };
    let limits = spec_pinned::limits_path(&class.name);
    if !exists(&classes::place(root, &limits)) {
        return Err(format!("no limits file for the {} class at {}", class.name, limits));
    }
    // The profile the stages read their rules under, the Specification's default, which the stamp names. Without the
    // Specification the stages that need its rules can't run (`rules`), and the stamp says why there is no profile.
    let profile = match spec_pinned::load(root, Some(&class.name), false) {
        Ok(spec) => match spec.profile(None) {
            Ok((name, _)) => name,
            Err(why) => format!("none: {}", why.0),
        },
        Err(why) => format!("none: {}", why.0),
    };
    Ok(Setup { class, design, results, pin, limits, profile })
}

/// What each stage takes from its class's file, by the stage's number: the world or the place first.
fn needs(n: i64) -> &'static [&'static str] {
    match n {
        1 => &["worlds.design", "results.bench", "results.faults"],
        2 => &["worlds.supply", "pools.supply", "files.family", "files.kinds", "files.pins", "files.catalogue", "results.bench", "results.stages"],
        3 => &["worlds.assembly", "pools.assembly", "results.stages"],
        4 => &["worlds.test", "pools.test", "results.stages"],
        5 => &["worlds.teardown", "pools.teardown", "results.stages"],
        6 => &["places.house", "pools.house"],
        7 => &["places.neighbourhood", "pools.neighbourhood"],
        8 => &["places.city", "pools.city"],
        9 => &["places.province", "pools.province"],
        _ => &["places.country", "pools.country"],
    }
}

/// The ten stages by name, in order.
const NAMES: [&str; 10] = ["design", "supply", "assembly", "test", "teardown", "house", "neighbourhood", "city", "province", "country"];

/// A stage that this class can't run: its summary, with what the class lacks. Its number and name are all there is to
/// say of it, since its title is in the world that is missing.
fn lacking(ctx: &Context, n: i64, why: String) -> Value {
    let name = String::from(NAMES[(n - 1) as usize]);
    let stage = Stage { n, title: name.clone(), name, physical: String::new(), rev: String::new() };
    common::summary(ctx, &stage, "could not run", Value::Null, &[], vec![("why", s(&why))])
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
    let mut device: Option<String> = None;
    let mut results: Option<String> = None;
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
        } else if arg == "--device" && k + 1 < args.len() {
            k += 1;
            device = Some(args[k].clone());
        } else if arg == "--results" && k + 1 < args.len() {
            k += 1;
            results = Some(args[k].clone());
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
    let of = match setup(&root, device, results) {
        Ok(of) => of,
        Err(why) => stop(why),
    };
    let out = match out {
        Some(path) => path,
        None => match of.class.need("results.stages") {
            Ok(folder) => format!("{}/{}", root, folder),
            Err(why) => stop(format!("{}, so --out has to name a folder", why)),
        },
    };
    let mut ctx = common::Context::new(&root, &out, quick, seed, &of);
    ctx.rules = rules(&ctx);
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
        let lacks = ctx.lacks(needs(n));
        let row = match n {
            _ if lacks.is_some() => lacking(&ctx, n, lacks.clone().unwrap_or_default()),
            1 => or_not(&ctx, "design", lifecycle::s01::run(&ctx)),
            2 => or_not(&ctx, "supply", lifecycle::s02::run(&ctx)),
            3 => or_not(&ctx, "assembly", lifecycle::s03::run(&ctx)),
            4 => match limits(&ctx, &lifecycle::s04::spec_keys(&ctx)) {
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
        if let Some(why) = &lacks {
            println!("    {}", why);
        }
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
    if let Some(why) = ctx.lacks(if n >= 1 && n <= 10 { needs(n) } else { &[] }) {
        stop(why);
    }
    let (id, system, asked) = match n {
        2 => ("supply", lifecycle::s02::SYSTEM, lifecycle::s02::prompt(ctx)),
        3 => ("assembly", lifecycle::s03::SYSTEM, Ok(lifecycle::s03::prompt(ctx))),
        4 => ("test", lifecycle::s04::SYSTEM, match limits(ctx, &lifecycle::s04::spec_keys(ctx)) {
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
    let stage = Stage::from(common::world(ctx, id).at("stage"));
    match ask::ask_and_keep(ctx, &stage, &model, system, &prompt) {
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
    let stage = Stage::from(common::world(ctx, id).at("stage"));
    common::summary(ctx, &stage, "could not run", Value::Null, &[], vec![("why", s(&why))])
}

/// The place files of stages 6 to 9, in order.
const PLACES: [&str; 4] = ["house", "neighbourhood", "city", "province"];

/// The Specification's rules under its default profile, each as its figure's text, as `bench/spec.py`'s
/// `default().rules()` gave them: the device's class read through git by //spec/pinned.
fn rules(ctx: &Context) -> Result<Vec<(String, String)>, String> {
    let spec = match spec_pinned::load(&ctx.root, Some(&ctx.class.name), false) {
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

/// The Specification's limits for keys, under the default profile, as `bench/spec.py`'s `L` gave them: the device's
/// class read through git by //spec/pinned, and our reading of it as figures.
fn limits(ctx: &Context, keys: &[String]) -> Result<Vec<(String, f64)>, String> {
    let spec = match spec_pinned::load(&ctx.root, Some(&ctx.class.name), false) {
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
