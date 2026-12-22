//! `cell kit ROOT RESULTS OUT` checks the kit as it arrives, and what the drawing says about putting it together.
//! `cell apart [ROOT]` checks that revision B's device file differs from A's only where the kit's facts say so.
//! `cell arms ROOT RESULTS OUT` compares the robot arms.
//! `cell judge ROOT OUT FILE...` judges the trials that run.py wrote.
//! `cell build ROOT OUT FILE...` judges the whole builds and teardowns that build.py wrote, step by step.
//! `cell any ROOT` says what each step asks of any robot, how much error it stands, and what each robot in worlds/robots did.
//! `cell ask ROOT LOG SEED TOOL ARGS` makes one call of the ordering interface, on a log.
//! `cell buy ROOT OUT UNITS` prices each revision's kit, and meets the simulated troubles 1,000 times over.
//! `cell teardown ROOT OUT` compares sending a used device whole with opening it first.
//! `cell market ROOT LOG SEED` serves the ordering interface over standard input and output.

use cell_core::{any, arms, build, figure, finding_value, judge, kit, market, partner, rounded, serve, Finding};
use place::value::{i, obj, parse, s, Value};
use std::io::{self, BufRead, Write};

fn read(path: &str) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(_) => Err(format!("couldn't read {}", path)),
    }
}

fn facts(root: &str, name: &str) -> Result<Value, String> {
    parse(&read(&format!("{}/worlds/{}.json", root, name))?)
}

fn save(out: &str, name: &str, v: &Value) -> Result<(), String> {
    let _ = std::fs::create_dir_all(out);
    let path = format!("{}/{}", out, name);
    match std::fs::write(&path, format!("{}\n", v.dumps(true, false))) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write {}", path)),
    }
}

fn say(title: &str, all: &Vec<Finding>) -> bool {
    let mut good = true;
    println!("{}", title);
    for x in all {
        good = good && x.holds;
        println!("  {} {}: {} ({})", if x.holds { "holds" } else { "FAILS" }, x.what, if x.found.len() == 0 { "none" } else { x.found.as_str() }, x.bar);
    }
    good
}

fn kit_command(root: &str, results: &str, out: &str) -> Result<bool, String> {
    let (k, v, c) = (facts(root, "kit")?, facts(root, "vendors")?, facts(root, "cell")?);
    let solids = parse(&read(&format!("{}/product/cell-solids.json", results))?)?;
    let mut good = true;
    let mut fields = Vec::new();
    for rev in ["A", "B"] {
        let csv = read(&format!("{}{}/product/mechanical.csv", results, if rev == "B" { "-b" } else { "" }))?;       // revision B's own bill
        let all = kit::accounts(&k, &v, &csv, rev);
        good = say(&format!("revision {}, its accounts", rev), &all) && good;
        let l = kit::load(&k, rev);
        println!("  revision {}: {} lines, {} loose pieces, {} kinds of step, {} from straight above, {} with two hands, up to {} degrees of freedom", rev, l.lines, l.loose, l.steps, l.from_above, l.two_hands, l.most_dof);
        let mut rows = Vec::new();
        for x in &all {
            rows.push(finding_value(x));
        }
        fields.push((rev, obj(vec![("accounts", Value::List(rows)), ("lines", i(l.lines)), ("loose_pieces", i(l.loose)), ("steps", i(l.steps)),
            ("from_above", i(l.from_above)), ("two_hands", i(l.two_hands)), ("most_dof", i(l.most_dof))])));
    }
    let all = kit::drawing(&k, &c, &solids);
    let _ = say("the drawing of revision A", &all);
    let mut rows = Vec::new();
    for x in &all {
        rows.push(finding_value(x));
    }
    fields.push(("drawing", Value::List(rows)));
    save(out, "kit.json", &obj(fields))?;
    Ok(good)
}

fn apart_command(root: &str) -> Result<bool, String> {
    let k = facts(root, "kit")?;
    let a = parse(&read(&format!("{}/{}", root, k.at("devices").at("first").text()))?)?;
    let b = parse(&read(&format!("{}/{}", root, k.at("devices").at("second").text()))?)?;
    Ok(say("revision B's device file beside A's", &kit::same_circuit(&k, &a, &b)))
}

fn arms_command(root: &str, results: &str, out: &str) -> Result<bool, String> {
    let (r, c) = (facts(root, "robots")?, facts(root, "cell")?);
    let solids = parse(&read(&format!("{}/product/cell-solids.json", results))?)?;
    let need = arms::need(&c, &solids);
    println!("the lid and its screws ask for {} degrees of freedom, {} mm of reach, {} kg, {} mm, {} N m", need.dof, place::value::fixed(need.reach_mm, 0),
        place::value::fixed(need.payload_kg, 2), place::value::fixed(need.repeat_mm, 2), place::value::fixed(need.wrist_nm, 1));
    let mut rows = Vec::new();
    for a in r.at("arms").list() {
        let said = arms::compare(a, &need);
        println!("  {:<26} {} DoF  {}", said.name, a.at("dof").int(), said.verdict());
        let mut notes = Vec::new();
        for n in &said.notes {
            notes.push(s(n));
        }
        rows.push(obj(vec![("arm", s(&said.id)), ("verdict", s(&said.verdict())), ("notes", Value::List(notes))]));
    }
    save(out, "arms.json", &obj(vec![
        ("need", obj(vec![("dof", i(need.dof)), ("reach_mm", rounded(need.reach_mm, 0)), ("payload_kg", rounded(need.payload_kg, 3)), ("repeat_mm", rounded(need.repeat_mm, 2)), ("wrist_nm", rounded(need.wrist_nm, 2))])),
        ("arms", Value::List(rows))]))?;
    Ok(true)
}

fn judge_command(root: &str, out: &str, files: &[String]) -> Result<bool, String> {
    let bars = judge::bars(&facts(root, "cell")?);
    let mut rows = Vec::new();
    for path in files {
        let file = parse(&read(path)?)?;
        for r in file.at("rows").list() {
            rows.push(r.clone());
        }
    }
    let table = judge::table(&rows, &bars);
    let mut cells = Vec::new();
    for c in &table {
        println!("{}", c.line());
        if c.passed < c.tried {
            println!("         cause: {}", c.cause());
        }
        cells.push(obj(vec![("arm", s(&c.arm)), ("asked", s(&c.asked)), ("way", s(&c.way)), ("mm", rounded(c.mm, 2)), ("tried", i(c.tried)), ("passed", i(c.passed)),
            ("why", s(&c.reasons())), ("cause", s(&c.cause()))]));
    }
    save(out, "verdicts.json", &obj(vec![("trials", i(rows.len() as i64)), ("cells", Value::List(cells))]))?;
    Ok(true)
}

fn build_command(root: &str, out: &str, files: &[String]) -> Result<bool, String> {
    let l = build::limits(&facts(root, "cell")?, &facts(root, "build")?);
    let mut rows = Vec::new();
    for path in files {
        let file = parse(&read(path)?)?;
        for r in file.at("rows").list() {
            rows.push(r.clone());
        }
    }
    let mut thrown = 0;
    for r in &rows {
        if !build::sound(r, &l) {
            thrown += 1;
            println!("thrown out: {} {} {} {} mm seed {}: {}", r.at("rev").text(), r.at("arm").text(), r.at("sense").text(), place::value::fixed(r.at("mm").num(), 1), r.at("seed").int(),
                if r.has("broke") { r.at("broke").text() } else { "two solids sank into each other" });
        }
    }
    let table = build::table(&rows, &l);
    let mut cells = Vec::new();
    for c in &table {
        println!("{}", c.line());
        if c.done < c.tried {
            println!("         cause: {}", c.cause());
        }
        cells.push(c.value());
    }
    let first = parse(&read(&format!("{}/results/cell/verdicts.json", root))?)?;
    save(out, "from-cell.json", &build::handover(&rows, &l, &facts(root, "build")?, &first))?;
    let mut pads = Vec::new();
    for p in &build::pads(&rows, &l) {
        println!("{}", p.line());
        pads.push(p.value());
    }
    save(out, "build-verdicts.json", &obj(vec![("trials", i(rows.len() as i64)), ("thrown_out", i(thrown)), ("steps", Value::List(cells)), ("heat_pads", Value::List(pads))]))?;
    Ok(true)
}

/// The rows of a raw file, or of the lines that a run still going has written. A row tried again counts once, as it came last.
fn raw(path: &str, keys: &[&str]) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        for line in text.lines() {
            if let Ok(v) = parse(line) {
                let mut id = String::new();
                for k in keys {
                    id.push_str(&v.at(k).dumps_compact());
                    id.push('|');
                }
                let mut at = ids.len();
                for (n, old) in ids.iter().enumerate() {
                    if *old == id {
                        at = n;
                    }
                }
                if at == ids.len() {
                    ids.push(id);
                    rows.push(v);
                } else {
                    rows[at] = v;
                }
            }
        }
    }
    rows
}

fn any_command(root: &str) -> Result<bool, String> {
    let world = facts(root, "any")?;
    let l = build::limits(&facts(root, "cell")?, &facts(root, "build")?);
    let bars = any::pair_bars(&world);
    let dir = format!("{}/results/cell/any", root);
    let needs = any::needs(&parse(&read(&format!("{}/needs-raw-B-perfect.json", dir))?)?);
    println!("what each step asks of a hand (revision B)");
    let mut asked = Vec::new();
    for n in &needs {
        println!("  {}", n.line());
        asked.push(n.value());
    }
    println!("how much error each step stands");
    let mut all = Vec::new();
    let mut each = Vec::new();
    for what in ["mm", "lean", "soft"] {
        let rows = raw(&format!("{}/sweep-{}-B-perfect.jsonl", dir, what), &["step", "size", "seed"]);
        for x in any::stands(&rows, &|r: &Value| any::alone(r, &l), "step") {
            println!("  {}", x.line());
            each.push(x.value());
            all.push(x);
        }
    }
    println!("the same for the steps of revision A that take two hands at once");
    let rows = raw(&format!("{}/pair-perfect.jsonl", dir), &["task", "what", "size", "seed"]);
    let mut two = Vec::new();
    let pair_stands = any::stands(&rows, &|r: &Value| any::pair(r, &bars), "task");
    for x in &pair_stands {
        println!("  {}", x.line());
        two.push(x.value());
    }
    let places = parse(&read(&format!("{}/pair-places.json", dir))?)?;
    save(&dir, "job.json", &any::job(&needs, &all, &places, &pair_stands, facts(root, "build")?.at("left").at("B"), world.at("not_worked_out")))?;
    let mut robots = Vec::new();
    for id in world.at("robots").at("values").list() {
        let id = id.text();
        let robot = parse(&read(&format!("{}/worlds/robots/{}.json", root, id))?)?;
        println!("{}", robot.at("name").text());
        let mut fields = vec![("id", s(id)), ("name", s(robot.at("name").text()))];
        let mut sums = Vec::new();
        let sayings = if robot.at("kind").text() == "no robot" { Vec::new() } else { any::paper(&robot, &needs, &all, figure(&world, "judge", "lid_kg")) };
        for (what, did, why) in sayings {
            println!("  {:<12} {:<9} {}", what, any::word(did), why);
            sums.push(obj(vec![("asked", s(&what)), ("verdict", s(any::word(did))), ("why", s(&why))]));
        }
        fields.push(("on_paper", Value::List(sums)));
        if let Ok(text) = std::fs::read_to_string(format!("{}/stand-B-{}.json", dir, id)) {
            let place = parse(&text)?;
            if place.has("followed") {
                let (good, why) = any::stance(&place);
                println!("  {:<12} {:<9} {}; least room {} rad", "reach", if good { "holds" } else { "fails" }, why, place::value::fixed(place.at("least_room").num(), 2));
                fields.push(("one_place", obj(vec![("reaches_all", Value::Bool(good)), ("why", s(&why)), ("least_room_rad", place.at("least_room").clone())])));
            }
        }
        let mut parts = Vec::new();
        for (part, what) in [("vac+cup2", "the board and the lid"), ("drv", "the plugs and the screws")] {
            if let Ok(text) = std::fs::read_to_string(format!("{}/stand-B-{}-{}.json", dir, id, part)) {
                let (good, why) = any::stance(&parse(&text)?);
                println!("  from a place for {} only: {}, {}", what, if good { "holds" } else { "fails" }, why);
                parts.push(obj(vec![("for", s(what)), ("reaches_all", Value::Bool(good)), ("why", s(&why))]));
            }
        }
        fields.push(("places_for_some", Value::List(parts)));
        let mut few = Vec::new();
        for (step, did, why) in any::some(&raw(&format!("{}/some-B-{}.jsonl", dir, id), &["tools", "err_mm", "seed"]), &l) {
            println!("    {:<16} {} {}", step, any::word(did), why);
            few.push(obj(vec![("step", s(&step)), ("verdict", s(any::word(did))), ("why", s(&why))]));
        }
        fields.push(("some_steps", Value::List(few)));
        let runs = raw(&format!("{}/run-B-{}.jsonl", dir, id), &["mm", "err_mm", "seed"]);
        let cells = any::whole(&runs, &l, figure(&world, "judge", "off_plan"));
        for c in &cells {
            println!("  box off {} mm, its own error {} mm: the whole job {} of {}", place::value::fixed(c.at("box_off_mm").num(), 1), place::value::fixed(c.at("robot_error_mm").num(), 2), c.at("whole_job_done").int(), c.at("runs").int());
            if c.at("left_its_plan").int() > 0 {
                println!("    in {} of them a joint was at its end stop and the hand left its plan", c.at("left_its_plan").int());
            }
            for x in c.at("steps").list() {
                let mut why = String::new();
                for w in x.at("why").list() {
                    why.push_str("; ");
                    why.push_str(w.text());
                }
                let share = match x.at("steady_torque_share") {
                    Value::Null => String::from("joint torque not recorded"),
                    v => format!("{} % of a joint's torque", place::value::fixed(v.num() * 100.0, 0)),
                };
                println!("    {:<16} {} of {}, {}{}", x.at("step").text(), x.at("done").int(), x.at("tried").int(), share, why);
            }
        }
        fields.push(("whole_job", Value::List(cells)));
        let pairs = raw(&format!("{}/pair-{}.jsonl", dir, id), &["task", "what", "size", "seed"]);
        let mut held = Vec::new();
        if id != "perfect" {
            for x in any::stands(&pairs, &|r: &Value| any::pair(r, &bars), "task") {
                println!("  two hands: {}", x.line());
                held.push(x.value());
            }
        }
        fields.push(("two_hands", Value::List(held)));
        robots.push(obj(fields));
    }
    save(&dir, "verdicts.json", &obj(vec![("steps_ask", Value::List(asked)), ("steps_stand", Value::List(each)), ("two_hand_steps_stand", Value::List(two)), ("robots", Value::List(robots))]))?;
    Ok(true)
}

fn append(path: &str, line: &str) -> Result<(), String> {
    let mut file = match std::fs::OpenOptions::new().create(true).append(true).open(path) {
        Ok(f) => f,
        Err(_) => return Err(format!("couldn't open {}", path)),
    };
    if file.write_all(line.as_bytes()).is_ok() { Ok(()) } else { Err(format!("couldn't write {}", path)) }
}

fn open(root: &str, log: &str, seed: &str) -> Result<market::Market, String> {
    let seed = match seed.parse::<u64>() {
        Ok(n) => n,
        Err(_) => return Err(String::from("the seed is a whole number")),
    };
    let mut m = market::Market::new(facts(root, "vendors")?, facts(root, "supply")?, seed);
    if let Ok(text) = std::fs::read_to_string(log) {
        serve::replay(&mut m, &text)?;
    }
    Ok(m)
}

fn ask_command(root: &str, log: &str, seed: &str, tool: &str, args: &str) -> Result<bool, String> {
    let mut m = open(root, log, seed)?;
    let (words, refused, line) = serve::said(&mut m, tool, &parse(args)?);
    println!("{}", words);
    if let Some(line) = line {
        append(log, &line)?;
    }
    Ok(!refused)
}

/// Each revision for so many units: what the quote says, and what a thousand draws of the troubles make of it.
fn buy_command(root: &str, out: &str, units: &str) -> Result<bool, String> {
    let units = match units.parse::<i64>() {
        Ok(n) if n > 0 => n,
        _ => return Err(String::from("the units are a whole number")),
    };
    let (k, v, supply) = (facts(root, "kit")?, facts(root, "vendors")?, facts(root, "supply")?);
    let mut rows = Vec::new();
    for rev in ["A", "B"] {
        let lines = kit::order_lines(&k, &v, rev, units);
        let mut first = market::Market::new(v.clone(), supply.clone(), 0);
        let quote = first.call("quote", &lines)?;
        let quote = quote.at("answer");
        let (cents, day) = (quote.at("total_cents").int(), quote.at("complete_day").int());
        let (mut late, mut wrong) = (0, 0);
        let mut days = Vec::new();
        let draws = 1000;
        for seed in 0..draws {
            let mut m = market::Market::new(v.clone(), supply.clone(), seed as u64);
            m.call("quote", &lines)?;
            m.call("order", &obj(vec![("quote", s("Q1")), ("approved_by", s("a simulated person")), ("ceiling_cents", i(cents))]))?;
            let mut last = 0;
            for p in &m.orders[0].parcels {
                if p.arrives > last {
                    last = p.arrives;
                }
            }
            m.call("advance", &obj(vec![("days", i(last))]))?;
            let got = m.call("receive", &obj(vec![("order", s("O1"))]))?;
            if last > day {
                late += 1;
            }
            if !got.at("answer").at("all_as_ordered").truth() {
                wrong += 1;
            }
            days.push(last as f64);
        }
        let days = place::common::sorted(&days);
        let (half, most) = (days[draws / 2] as i64, days[draws * 9 / 10] as i64);
        println!("revision {}, {} units: {} in all, {} a unit, promised complete on day {}; in {} draws half were complete by day {} and nine in ten by day {}; {} came late, {} came with something short, wrong or unrecorded", rev, units,
            market::money(cents), market::money(cents / units), day, draws, half, most, late, wrong);
        rows.push(obj(vec![("revision", s(rev)), ("units", i(units)), ("quote", quote.clone()), ("cents_a_unit", i(cents / units)), ("draws", i(draws as i64)), ("half_by_day", i(half)), ("nine_in_ten_by_day", i(most)), ("late", i(late)), ("something_wrong", i(wrong))]));
    }
    save(out, "buy.json", &obj(vec![("about", s("Simulated sellers and guessed prices: no seller was asked, and nothing was ordered.")), ("rows", Value::List(rows))]))?;
    Ok(true)
}

fn teardown_command(root: &str, out: &str) -> Result<bool, String> {
    let w = facts(root, "partner")?;
    let mut rows = Vec::new();
    for line in read(&format!("{}/results/stages/05-teardown/teardown.jsonl", root))?.lines() {
        rows.push(parse(line)?);
    }
    let (steps, streams) = partner::steps(&rows);
    let ways = partner::ways(&w, &steps, &streams)?;
    let mut said = Vec::new();
    for x in &ways {
        let (low, high) = partner::saves(&w, &ways[0], x, &streams);
        let fixed = place::value::fixed;
        println!("{:<20} {} s of hands and {} s of waiting here; {} g sent, {} g kept as clean streams; saves CAD {} to {} a device against sending it whole", x.name,
            fixed(x.hands_s, 0), fixed(x.wait_s, 0), fixed(x.sent_g, 0), fixed(x.kept_g, 0), fixed(low, 2), fixed(high, 2));
        said.push(obj(vec![("way", s(&x.id)), ("hands_s", rounded(x.hands_s, 0)), ("wait_s", rounded(x.wait_s, 0)), ("sent_g", rounded(x.sent_g, 1)), ("kept_g", rounded(x.kept_g, 1)), ("saves_cad", Value::List(vec![rounded(low, 2), rounded(high, 2)]))]));
    }
    let (full, part, empty) = partner::pack(&w);
    println!("the recovery pack: {} fields full, {} in part, {} empty", full, part, empty);
    save(out, "teardown.json", &obj(vec![("about", s("Stage 5's guessed times and guessed prices. No partner was asked.")), ("ways", Value::List(said)), ("pack", Value::List(vec![i(full), i(part), i(empty)]))]))?;
    Ok(true)
}

fn market_command(root: &str, log: &str, seed: &str) -> Result<bool, String> {
    let mut m = open(root, log, seed)?;
    let input = io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        match input.lock().read_line(&mut line) {
            Ok(0) => return Ok(true),
            Ok(_) => {}
            Err(_) => return Err(String::from("couldn't read the input")),
        }
        let (answer, kept) = serve::respond(&mut m, &line);
        // The log first: a caller never hears of an order that the log does not hold.
        if let Some(kept) = kept {
            append(log, &kept)?;
        }
        if let Some(answer) = answer {
            let mut output = io::stdout();
            if output.write_all(answer.as_bytes()).is_err() || output.flush().is_err() {
                return Err(String::from("couldn't write the output"));
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let done = if a.len() == 5 && a[1] == "kit" {
        kit_command(&a[2], &a[3], &a[4])
    } else if a.len() == 3 && a[1] == "apart" {
        apart_command(&a[2])
    } else if a.len() == 5 && a[1] == "arms" {
        arms_command(&a[2], &a[3], &a[4])
    } else if a.len() >= 5 && a[1] == "judge" {
        judge_command(&a[2], &a[3], &a[4..])
    } else if a.len() >= 5 && a[1] == "build" {
        build_command(&a[2], &a[3], &a[4..])
    } else if a.len() == 3 && a[1] == "any" {
        any_command(&a[2])
    } else if a.len() == 7 && a[1] == "ask" {
        ask_command(&a[2], &a[3], &a[4], &a[5], &a[6])
    } else if a.len() == 4 && a[1] == "teardown" {
        teardown_command(&a[2], &a[3])
    } else if a.len() == 5 && a[1] == "buy" {
        buy_command(&a[2], &a[3], &a[4])
    } else if a.len() == 5 && a[1] == "market" {
        market_command(&a[2], &a[3], &a[4])
    } else {
        Err(String::from("usage: cell kit ROOT RESULTS OUT | apart ROOT | arms ROOT RESULTS OUT | judge ROOT OUT FILE... | build ROOT OUT FILE... | ask ROOT LOG SEED TOOL ARGS | buy ROOT OUT UNITS | teardown ROOT OUT | market ROOT LOG SEED"))
    };
    match done {
        Ok(true) => std::process::exit(0),
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("cell: {}", e);
            std::process::exit(2);
        }
    }
}
