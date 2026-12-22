//! `measures`: neutral measures of a net list, a routed board and a program. They are for information, and nothing
//! scores them. This reads the files and prints; the counting is the `measures` crate's. See measures/README.md.

use measures::{answer, board, code, nets, predict, Reading};
use pyjson::Value;

const USAGE: &str = "usage:
  measures nets FILE [--row] [--seed N]        a net list: {\"parts\": {name: {\"type\", \"value\"?, \"pins\": {pin: net}}}}
  measures nets --table FILE.jsonl [--seed N]  one net list on each line; its other fields are passed on
  measures board LOG... [--row]                a drawing's log of edits
  measures code FILE... [--measured RUN.json] [--row]
  measures predict TABLE.jsonl --outcome FIELD --group FIELD[,FIELD] [--size parts] [--also FIELD] [--seed N] [--json]
  measures words                               checks measures.json against what the program makes
Nothing here is scored.";

fn stop(why: &str) -> ! {
    eprintln!("measures: {}", why);
    std::process::exit(1)
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

/// A path as the caller meant it: under `bazel run` the working folder is not theirs.
fn meant(path: &str) -> String {
    match variable("BUILD_WORKING_DIRECTORY") {
        Some(folder) if !path.starts_with('/') => format!("{}/{}", folder, path),
        _ => String::from(path),
    }
}

fn read(path: &str) -> String {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => stop(&format!("{} is not UTF-8", path)),
        },
        Err(why) => stop(&format!("{}: {}", path, why)),
    }
}

fn json(path: &str) -> Value {
    match pyjson::loads(&read(path)) {
        Ok(value) => value,
        Err(why) => stop(&format!("{}: {}", path, why.text())),
    }
}

/// `measures/measures.json` of this repository: from `$KIRCHHOFF_ROOT`, the workspace of `bazel run`, or the nearest
/// folder at or above the working folder that has it.
fn words() -> Value {
    let own = "measures/measures.json";
    for name in ["KIRCHHOFF_ROOT", "BUILD_WORKSPACE_DIRECTORY"] {
        if let Some(root) = variable(name) {
            return json(&format!("{}/{}", root, own));
        }
    }
    let mut up = String::from(".");
    for _ in 0..12 {
        let path = format!("{}/{}", up, own);
        if std::fs::metadata(&path).is_ok() {
            return json(&path);
        }
        up.push_str("/..");
    }
    stop("no measures/measures.json here or above. Set KIRCHHOFF_ROOT")
}

struct Asked {
    plain: Vec<String>,
    named: Vec<(String, String)>,
    row: bool,
    table: bool,
    json: bool,
}

impl Asked {
    fn read(given: &[String]) -> Asked {
        let mut asked = Asked { plain: Vec::new(), named: Vec::new(), row: false, table: false, json: false };
        let mut i = 0;
        while i < given.len() {
            match given[i].as_str() {
                "--row" => asked.row = true,
                "--table" => asked.table = true,
                "--json" => asked.json = true,
                "--seed" | "--measured" | "--outcome" | "--group" | "--size" | "--also" => {
                    if i + 1 == given.len() {
                        stop(&format!("{} needs a value", given[i]));
                    }
                    asked.named.push((given[i].clone(), given[i + 1].clone()));
                    i += 1;
                }
                other if other.starts_with("--") => stop(&format!("there is no option {}\n{}", other, USAGE)),
                _ => asked.plain.push(given[i].clone()),
            }
            i += 1;
        }
        asked
    }

    fn option(&self, name: &str) -> Option<&str> {
        for (own, value) in &self.named {
            if own.as_str() == name {
                return Some(value.as_str());
            }
        }
        None
    }

    fn seed(&self) -> u64 {
        match self.option("--seed") {
            None => 1,
            Some(text) => match text.parse::<u64>() {
                Ok(seed) => seed,
                Err(_) => stop("--seed takes a whole number"),
            },
        }
    }

    fn only(&self) -> &str {
        if self.plain.len() != 1 {
            stop(&format!("give one file\n{}", USAGE));
        }
        self.plain[0].as_str()
    }
}

fn show(words: &Value, readings: &Vec<Reading>, at: &str, source: &str) {
    let mut all = Vec::new();
    for reading in readings {
        match answer::answer(words, reading, at, source) {
            Ok(one) => all.push(one),
            Err(why) => stop(&why),
        }
    }
    println!("{}", pyjson::dumps_indent(&Value::List(all), 1));
}

fn row(id: &str, readings: &Vec<Reading>) {
    println!("{}", pyjson::dumps(&pyjson::object(vec![("id", pyjson::text(id)), ("m", answer::row(readings))])));
}

fn nets_of(asked: &Asked) {
    let path = asked.only();
    if asked.table {
        let mut number = 0;
        for line in read(&meant(path)).lines() {
            number += 1;
            if line.trim().is_empty() {
                continue;
            }
            let given = match pyjson::loads(line) {
                Ok(given) => given,
                Err(why) => stop(&format!("{}, line {}: {}", path, number, why.text())),
            };
            let list = match nets::read(&given) {
                Ok(list) => list,
                Err(why) => stop(&format!("{}, line {}: {}", path, number, why)),
            };
            let mut fields = Vec::new();
            for (key, value) in given.fields().unwrap_or(&Vec::new()) {
                if key.as_str() != "parts" && key.as_str() != "design" {
                    fields.push((key.clone(), value.clone()));
                }
            }
            fields.push((String::from("m"), answer::row(&nets::measure(&list, asked.seed()))));
            println!("{}", pyjson::dumps(&Value::Object(fields)));
        }
        return;
    }
    let list = match nets::read(&json(&meant(path))) {
        Ok(list) => list,
        Err(why) => stop(&format!("{}: {}", path, why)),
    };
    let readings = nets::measure(&list, asked.seed());
    if asked.row {
        row(path, &readings);
    } else {
        show(&words(), &readings, "the whole net list", path);
    }
}

fn boards(asked: &Asked) {
    if asked.plain.is_empty() {
        stop(&format!("give a log\n{}", USAGE));
    }
    for path in &asked.plain {
        let design = match board::replay(&read(&meant(path))) {
            Ok(design) => design,
            Err(why) => stop(&format!("{}: {}", path, why)),
        };
        let readings = board::measure(&design);
        if asked.row {
            row(path, &readings);
        } else {
            show(&words(), &readings, &format!("the whole board {}", design.name), path);
        }
    }
}

fn program(asked: &Asked) {
    if asked.plain.is_empty() {
        stop(&format!("give a file\n{}", USAGE));
    }
    let mut files = Vec::new();
    for path in &asked.plain {
        let Some(c_like) = code::c_like(path) else {
            stop(&format!("{}: the ending is not one of rs, rt, c, h, cc, cpp, hpp, ino", path));
        };
        files.push((path.clone(), code::count(&read(&meant(path)), c_like)));
    }
    if asked.row {
        for file in files {
            let path = file.0.clone();
            row(&path, &code::measure(&vec![file], None));
        }
        return;
    }
    let run = asked.option("--measured").map(|path| json(&meant(path)));
    let source = match asked.option("--measured") {
        Some(run) => format!("{}; {}", asked.plain.join(", "), run),
        None => asked.plain.join(", "),
    };
    let at = if files.len() == 1 { String::from("one file") } else { format!("{} files together", files.len()) };
    show(&words(), &code::measure(&files, run.as_ref()), &at, &source);
}

fn found(one: &Option<predict::Found>) -> Value {
    let Some(one) = one else {
        return Value::Null;
    };
    let range = match one.range {
        Some((low, high)) => Value::List(vec![answer::number(low), answer::number(high)]),
        None => Value::Null,
    };
    pyjson::object(vec![
        ("share", answer::number(one.share)),
        ("range", range),
        ("p", answer::number(one.p)),
        ("pairs", pyjson::int(one.pairs as i128)),
        ("groups", pyjson::int(one.groups as i128)),
    ])
}

fn cell(one: &Option<predict::Found>) -> String {
    let Some(one) = one else {
        return format!("{:>6} {:>13} {:>7} {:>6}", "-", "no pair", "-", "0");
    };
    let range = match one.range {
        Some((low, high)) => format!("{:.2} to {:.2}", low, high),
        None => String::from("too few"),
    };
    format!("{:>6} {:>13} {:>7} {:>6}", format!("{:.3}", one.share), range, format!("{:.4}", one.p), one.pairs)
}

fn predicts(asked: &Asked) {
    let path = asked.only();
    let Some(group) = asked.option("--group") else {
        stop("say which items to compare with each other: --group FIELD[,FIELD]");
    };
    let group: Vec<String> = group.split(',').map(String::from).collect();
    let mut outcomes = Vec::new();
    for name in ["--outcome", "--also"] {
        if let Some(outcome) = asked.option(name) {
            outcomes.push(outcome);
        }
    }
    if outcomes.is_empty() {
        stop("say what to predict: --outcome FIELD");
    }
    let mut rows = Vec::new();
    for line in read(&meant(path)).lines() {
        if !line.trim().is_empty() {
            match pyjson::loads(line) {
                Ok(row) => rows.push(row),
                Err(why) => stop(&format!("{}: {}", path, why.text())),
            }
        }
    }
    let mut made = Vec::new();
    for outcome in outcomes {
        let mut items = Vec::new();
        let mut without = 0;
        for row in &rows {
            match predict::item(row, outcome, &group) {
                Ok(Some(item)) => items.push(item),
                Ok(None) => without += 1,
                Err(why) => stop(&why),
            }
        }
        let report = match predict::predict(&items, asked.option("--size").unwrap_or("parts"), asked.seed()) {
            Ok(report) => report,
            Err(why) => stop(&format!("{}: {}", outcome, why)),
        };
        let ps: Vec<f64> = report.lines.iter().map(|l| l.all.as_ref().map_or(1.0, |f| f.p)).collect();
        let same: Vec<f64> = report.lines.iter().map(|l| l.same_size.as_ref().map_or(1.0, |f| f.p)).collect();
        let (ps, same) = (predict::holm(&ps), predict::holm(&same));
        if asked.json {
            let mut lines = Vec::new();
            let mut i = 0;
            for line in &report.lines {
                lines.push(pyjson::object(vec![
                    ("measure", pyjson::text(&line.name)),
                    ("items", pyjson::int(line.items as i128)),
                    ("all", found(&line.all)),
                    ("p_for_all_tried", answer::number(ps[i])),
                    ("same_size", found(&line.same_size)),
                    ("p_for_all_tried_same_size", answer::number(same[i])),
                ]));
                i += 1;
            }
            made.push(pyjson::object(vec![
                ("outcome", pyjson::text(outcome)),
                ("group", Value::List(group.iter().map(|g| pyjson::text(g)).collect())),
                ("size", pyjson::text(&report.size)),
                ("items", pyjson::int(report.items as i128)),
                ("without_outcome", pyjson::int(without)),
                ("above_zero", pyjson::int(report.bad as i128)),
                ("yes_or_no", Value::Bool(report.yes_no)),
                ("groups", pyjson::int(report.groups as i128)),
                ("mixed_groups", pyjson::int(report.mixed as i128)),
                ("draws", pyjson::int(predict::DRAWS as i128)),
                ("seed", pyjson::int(asked.seed() as i128)),
                ("lines", Value::List(lines)),
            ]));
            continue;
        }
        println!("{} by {}", outcome, group.join(" and "));
        println!(
            "{} items, {} {}, {} without it; {} groups, {} of them with outcomes that differ",
            report.items, report.bad, if report.yes_no { "bad" } else { "above 0" }, without, report.groups, report.mixed
        );
        println!("share: how often the worse of two items has the greater measure. 0.5 is chance");
        println!("{:<18} {:>5}  {:<35} {:>6}   {:<35} {:>6}", "", "", "every pair", "", format!("pairs within {:.0} % in {}", predict::NEAR * 100.0, report.size), "");
        println!("{:<18} {:>5}  {:>6} {:>13} {:>7} {:>6} {:>6}   {:>6} {:>13} {:>7} {:>6} {:>6}", "measure", "items", "share", "95 % range", "p", "pairs", "p all", "share", "95 % range", "p", "pairs", "p all");
        let mut i = 0;
        for line in &report.lines {
            println!("{:<18} {:>5}  {} {:>6}   {} {:>6}", line.name, line.items, cell(&line.all), format!("{:.3}", ps[i]), cell(&line.same_size), format!("{:.3}", same[i]));
            i += 1;
        }
        println!("p all: p after Holm's correction for the {} measures tried. {} draws, seed {}\n", report.lines.len(), predict::DRAWS, asked.seed());
    }
    if asked.json {
        println!("{}", pyjson::dumps_indent(&Value::List(made), 1));
    }
}

fn main() {
    let given: Vec<String> = std::env::args().collect();
    if given.len() < 2 {
        stop(USAGE);
    }
    let asked = Asked::read(&given[2..]);
    match given[1].as_str() {
        "nets" => nets_of(&asked),
        "board" => boards(&asked),
        "code" => program(&asked),
        "predict" => predicts(&asked),
        "words" => {
            let faults = answer::faults(&words());
            for fault in &faults {
                println!("FAIL: {}", fault);
            }
            if !faults.is_empty() {
                std::process::exit(1);
            }
            println!("PASS: {} measures, each with its words, none scored", answer::NETS.len() + answer::BOARD.len() + answer::CODE.len());
        }
        _ => stop(USAGE),
    }
}
