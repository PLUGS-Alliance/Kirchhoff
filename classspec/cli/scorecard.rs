//! `scorecard RESULTS_DIR [--requirements FILE] [--out FILE]`: bench/scorecard.py's command line, in Rattle. It reads
//! what was kept of each design, the fault sets and the requirements through the engine's Store port, writes the
//! scorecard with the engine's sealed stamp, and prints what it found.

use adapters::{root, specification, whole_path, Disk};
use classspec::facts::{graders, Class, CARD, CLASS};
use classspec::scorecard::{Asked, Card};
use classspec::value::{from_json, read, text_value};
use engine::ports::{Refused, Specification, Store};
use pyjson::Value;

fn usage(why: &str) -> ! {
    eprintln!("usage: scorecard.py [-h] [--requirements REQUIREMENTS] [--out OUT] results");
    eprintln!("scorecard.py: error: {}", why);
    std::process::exit(2);
}

fn run(results: String, requirements: Option<String>, out: Option<String>) -> Result<(), Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, false);
    let mut config = engine::grade::config(&mut disk)?;
    let spec = specification(&mut disk, false)?;
    // M8's draws are not made here, so the low line is not read.
    let class = Class::read(&read(&mut disk, CLASS)?, &from_json(engine::config::need(config.score()?, &["better"])?)?, None)?;
    let card = Card::read(&read(&mut disk, CARD)?, &class)?;
    let requirements = match requirements {
        Some(path) => path,
        None => classspec::value::text(classspec::value::at(&card.files, "requirements")?)?,
    };
    let weights_key = engine::config::need_text(config.score()?, &["weights_key"])?;
    let asked = Asked { results: results.clone(), requirements, weights: config.weights.clone(), weights_key };
    let body = classspec::scorecard::card(&mut disk, &card, &asked)?;
    let kind = graders(&mut config, &class_stamp(&card)?)?;
    let profile = spec.default_profile();
    let sealed = engine::stamp::make(&mut disk, &spec, &config, &profile, &kind)?;
    let stamp = from_json(sealed.stamp())?;
    let mut whole = vec![(String::from("specification"), text_value(&spec.line())), (String::from("stamp"), stamp)];
    for pair in body {
        whole.push(pair);
    }
    let whole = Value::Object(whole);
    let out = match out {
        Some(path) => path,
        None => format!("{}/{}", results, classspec::value::text(classspec::value::at(&card.files, "out")?)?),
    };
    let mut text = pyjson::dumps_indent(&whole, 1);
    text.push('\n');
    disk.write(&out, text.as_bytes())?;
    for line in classspec::scorecard::said(&whole)? {
        println!("{}", line);
    }
    Ok(())
}

/// The scorecard's own list of graders, from bench/scorecard.json.
fn class_stamp(card: &Card) -> Result<Value, Refused> {
    Ok(classspec::value::at(&card.raw, "stamp")?.clone())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut results = None;
    let mut requirements = None;
    let mut out = None;
    let mut i = 1;
    while i < args.len() {
        let word = args[i].as_str();
        if word == "--requirements" || word == "--out" {
            if i + 1 >= args.len() {
                usage(&format!("argument {}: expected one argument", word));
            }
            let given = whole_path(&args[i + 1]);
            if word == "--out" {
                out = Some(given);
            } else {
                requirements = Some(given);
            }
            i += 2;
            continue;
        }
        if word.starts_with("--") || results.is_some() {
            usage(&format!("unrecognized arguments: {}", word));
        }
        results = Some(whole_path(word));
        i += 1;
    }
    let Some(results) = results else {
        usage("the following arguments are required: results");
    };
    if let Err(Refused(why)) = run(results, requirements, out) {
        eprintln!("refused: {}", why);
        std::process::exit(1);
    }
}
