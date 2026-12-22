//! `scorecard RESULTS_DIR [--device FILE] [--requirements FILE] [--out FILE] [--check]`: bench/scorecard.py's command
//! line, in Rattle. The class is the one that the device file names, or the pinned one; its class file says where the
//! class's merits, scorecard facts, weights and kept results are.
//! It reads what was kept of each design, the fault sets and the requirements through the engine's Store port, writes
//! the scorecard with the engine's sealed stamp, and prints what it found. With `--check` it writes nothing: it says
//! whether the scorecard kept at OUT is the one its files make now, and exits with 1 if not, as bench/test.py's
//! `the_scorecard_is_of_this_run` did.

use adapters::{opened, root, whole_path, Disk};
use classspec::facts::{graders, Class};
use classspec::scorecard::{Asked, Card};
use classspec::value::{from_json, read, text_value};
use engine::ports::{Refused, Specification, Store};
use pyjson::Value;

fn usage(why: &str) -> ! {
    eprintln!("usage: scorecard [-h] [--device DEVICE] [--requirements REQUIREMENTS] [--out OUT] [--check] results");
    eprintln!("scorecard: error: {}", why);
    std::process::exit(2);
}

fn run(results: String, device: Option<String>, requirements: Option<String>, out: Option<String>, check: bool) -> Result<bool, Refused> {
    let root = root()?;
    let mut disk = Disk::new(&root, false);
    let (mut config, spec) = opened(&mut disk, device.as_deref(), false)?;
    // M8's draws are not made here, so the low line is not read.
    let class = Class::read(&read(&mut disk, &config.file("merits")?)?, &from_json(engine::config::need(config.score()?, &["better"])?)?, None)?.is_of(&spec.spec.class)?;
    let card = Card::read(&read(&mut disk, &config.file("scorecard")?)?, &class)?.of(&config.class)?;
    let requirements = match requirements {
        Some(path) => path,
        None => classspec::value::text(classspec::value::at(&card.files, "requirements")?)?.replace("{class}", &spec.spec.class),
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
    if check {
        let same = match disk.output(&out) {
            Some(bytes) => bytes == text.as_bytes(),
            None => false,
        };
        if same {
            println!("{} is what its files make now", out);
        } else {
            println!("{} is older than what it is made from: run the scorecard again", out);
        }
        return Ok(same);
    }
    disk.write(&out, text.as_bytes())?;
    for line in classspec::scorecard::said(&whole)? {
        println!("{}", line);
    }
    Ok(true)
}

/// The scorecard's own list of graders, from the class's scorecard facts.
fn class_stamp(card: &Card) -> Result<Value, Refused> {
    Ok(classspec::value::at(&card.raw, "stamp")?.clone())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut results = None;
    let mut device = None;
    let mut requirements = None;
    let mut out = None;
    let mut check = false;
    let mut i = 1;
    while i < args.len() {
        let word = args[i].as_str();
        if word == "--check" {
            check = true;
            i += 1;
            continue;
        }
        if word == "--requirements" || word == "--out" || word == "--device" {
            if i + 1 >= args.len() {
                usage(&format!("argument {}: expected one argument", word));
            }
            let given = whole_path(&args[i + 1]);
            if word == "--out" {
                out = Some(given);
            } else if word == "--device" {
                device = Some(given);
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
    match run(results, device, requirements, out, check) {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    }
}
