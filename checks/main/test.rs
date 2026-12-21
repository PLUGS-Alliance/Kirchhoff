//! `materials_test`: whether the materials check weighs what is there, on the live files. This is materials/test.py
//! in Rattle, which it replaced on 21 December 2026: its eight checks, on the pinned class's own device,
//! its routed board in its results folder (both named by its class file), and materials/parts.json, market.json and check.json as they are now. It prints "ok" or
//! "FAILED" and the name of each check, as test.py did, and exits with 1 if one fails.
//!
//! The same eight checks run as `#[test]`s in tests/lib.rs on copies of these files, kept as they were when the port
//! was shown equal; those keep the method. These keep the files: a part whose materials don't close, a kind of part
//! nobody weighed, or a price without a day fails here.

mod common;

use checks::board::{read_lines, replay, Board, Copper, Place};
use checks::report::report;
use checks::weigh::weigh;
use checks::Facts;
use common::{join, json_of, read_text, root};
use pyjson::Value;

/// The files the checks read.
struct Given {
    device: Value,
    board: Board,
    parts: Value,
    market: Value,
    facts: Facts,
    log: String,
}

fn read_all(root: &str) -> Result<Given, String> {
    let here = join(root, "materials");
    let facts = Facts::read(&json_of(&join(&here, "check.json"))?)?;
    let class = classes::open(root, None)?;
    let device = json_of(&join(root, &class.need("device")?))?;
    let log = join(root, &format!("{}/board.jsonl", class.need("results.device")?));
    let board = replay(&read_lines(&read_text(&log)?)?)?;
    let parts = json_of(&join(&here, "parts.json"))?;
    let market = json_of(&join(&here, "market.json"))?;
    Ok(Given { device, board, parts, market, facts, log })
}

fn sure(holds: bool, why: String) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(format!("AssertionError {}", why))
    }
}

fn number_at(items: &[Value], k: usize) -> f64 {
    match items.get(k).and_then(pyjson::number) {
        Some(n) => n.float(),
        None => f64::NAN,
    }
}

fn text_at(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn plate(x0: f64, y0: f64, x1: f64, y1: f64, side: &str) -> Result<Copper, String> {
    let text = format!(
        "{{\"net\": \"A\", \"x0\": {}, \"y0\": {}, \"x1\": {}, \"y1\": {}, \"side\": \"{}\"}}",
        pyjson::float_repr(x0),
        pyjson::float_repr(y0),
        pyjson::float_repr(x1),
        pyjson::float_repr(y1),
        side
    );
    match pyjson::loads(&text) {
        Ok(args) => Ok(Copper { kind: String::from("plate"), id: String::from("p"), args }),
        Err(fault) => Err(fault.text()),
    }
}

/// test.py's `small_board`: 10 x 10 mm with the device's first chip-1206 and what else is asked.
fn small_board(g: &Given, copper: Vec<Copper>) -> Result<Board, String> {
    let mut reference = None;
    if let Some(fields) = g.device.get("parts").and_then(|p| p.fields()) {
        for (name, part) in fields {
            if text_at(part, "type").as_str() == "chip-1206" {
                reference = Some(name.clone());
                break;
            }
        }
    }
    let Some(reference) = reference else {
        return Err(String::from("StopIteration: the device has no chip-1206"));
    };
    let Some(kind) = g.board.type_of(&reference) else {
        return Err(format!("KeyError: '{}'", reference));
    };
    Ok(Board {
        w: 10.0,
        h: 10.0,
        name: String::from("small"),
        places: vec![(reference.clone(), Place { x: 5.0, y: 5.0, turn: 0 })],
        copper,
        parts: vec![(reference, kind)],
    })
}

fn back_count(g: &Given, copper: Vec<Copper>) -> Result<usize, String> {
    Ok(checks::grid::draw(&g.device, &small_board(g, copper)?, &g.facts)?.sides.back.count())
}

fn copper_counts_once(g: &Given) -> Result<(), String> {
    let grid = g.facts.grid;
    let bare = back_count(g, vec![])?;
    let one = back_count(g, vec![plate(0.0, 0.0, 4.0, 4.0, "back")?])?;
    let two = back_count(g, vec![plate(0.0, 0.0, 4.0, 4.0, "back")?, plate(2.0, 2.0, 4.0, 4.0, "back")?])?;
    sure(bare == 0 && (one as f64 * grid * grid - 16.0).abs() < 1e-9 && two == one, format!("({}, {}, {})", bare, one, two))
}

/// Shapely's union of the same shapes gave 46.4 and 13.3 cm2 on 20 December 2026.
fn the_board_agrees_with_another_count(g: &Given) -> Result<(), String> {
    let grid = g.facts.grid;
    let drawn = checks::grid::draw(&g.device, &g.board, &g.facts)?;
    for (side, count, other) in [("front", drawn.sides.front.count(), 46.4), ("back", drawn.sides.back.count(), 13.3)] {
        let area = count as f64 * grid * grid / 100.0;
        sure((area / other - 1.0).abs() < 0.03, format!("('{}', {})", side, pyjson::float_repr(area)))?;
    }
    Ok(())
}

fn each_part_closes(g: &Given) -> Result<(), String> {
    for (kind, entry) in g.parts.fields().cloned().unwrap_or_default() {
        let materials = entry.get("materials").and_then(|m| m.fields()).cloned().unwrap_or_default();
        let mut total = 0.0;
        for (_, v) in &materials {
            let items = v.items().cloned().unwrap_or_default();
            let mg = number_at(&items, 0);
            total += mg;
            let mark = items.get(1).map(pyjson::str_of).unwrap_or_default();
            let source = items.get(2).map(|s| s.truthy()).unwrap_or(false);
            sure(mg >= 0.0 && g.facts.off_of(&mark).is_ok() && source, kind.clone())?;
        }
        let mass = entry.get("mass_mg").and_then(|m| m.items()).map(|items| number_at(items, 0)).unwrap_or(f64::NAN);
        // A place on the board with nothing fitted weighs nothing, and holds nothing.
        sure((total - mass).abs() <= 0.05 * mass, format!("('{}', {}, {})", kind, pyjson::float_repr(total), pyjson::float_repr(mass)))?;
    }
    Ok(())
}

fn each_kind_is_there(g: &Given) -> Result<(), String> {
    let mut missing = Vec::new();
    for (_, part) in g.device.get("parts").and_then(|p| p.fields()).cloned().unwrap_or_default() {
        let kind = text_at(&part, "type");
        if g.parts.get(&kind).is_none() && !missing.contains(&kind) {
            missing.push(kind);
        }
    }
    sure(missing.is_empty(), format!("parts.json lacks {}", missing.join(", ")))?;
    let mut board = replay(&read_lines(&read_text(&g.log)?)?)?;
    let Some(reference) = board.places.first().map(|(r, _)| r.clone()) else {
        return Err(String::from("StopIteration: the board places nothing"));
    };
    let kind = board.type_of(&reference).unwrap_or_default();
    for slot in board.parts.iter_mut() {
        if slot.0 == reference {
            slot.1 = String::from("nobody-knows-it");
        }
    }
    let mut device = g.device.clone();
    let same = device.get("types").and_then(|t| t.get(&kind)).cloned().unwrap_or(Value::Null);
    let mut types = device.get("types").cloned().unwrap_or(Value::Object(Vec::new()));
    types.put("nobody-knows-it", same);
    device.put("types", types);
    match weigh(&device, &board, &g.parts, &g.facts) {
        Err(fault) if fault.starts_with("ValueError") => Ok(()),
        Err(fault) => Err(fault),
        Ok(_) => Err(String::from("AssertionError a part that nobody weighed counted as nothing")),
    }
}

fn nothing_is_lost(g: &Given) -> Result<(), String> {
    let (pile, _) = weigh(&g.device, &g.board, &g.parts, &g.facts)?;
    let whole: f64 = pile.rows.iter().map(|row| row.grams.v).sum();
    for key in ["place", "stuff", "what"] {
        let cells = pile.by(key, &|_| true, &g.facts)?;
        let sum: f64 = cells.iter().map(|(_, c)| c.grams.v).sum();
        sure((sum - whole).abs() < 1e-6 * whole, String::from(key))?;
    }
    sure(pile.rows.iter().all(|row| g.facts.off_of(&row.mark).is_ok() && !row.source.is_empty()), String::from("a row without its mark or its source"))
}

fn devices_add_up(g: &Given) -> Result<(), String> {
    let (pile, measured) = weigh(&g.device, &g.board, &g.parts, &g.facts)?;
    let one = report(&g.device, &pile, &measured, &g.market, g.facts.count, &g.facts)?;
    let (whole, _) = checks::add::add(&[(3.0, one.clone())])?;
    let (twice, _) = checks::add::add(&[(1.0, one.clone()), (2.0, one.clone())])?;
    let grams = |v: &Value, metal: &str, key: &str| -> f64 {
        v.get("metals").and_then(|m| m.get(metal)).and_then(|c| c.get(key)).and_then(pyjson::number).map(|n| n.float()).unwrap_or(f64::NAN)
    };
    sure((grams(&whole, "copper", "grams") - 3.0 * grams(&one, "copper", "grams")).abs() < 1e-9, String::from("copper"))?;
    for (metal, _) in whole.get("metals").and_then(|m| m.fields()).cloned().unwrap_or_default() {
        for key in ["grams", "least", "most"] {
            sure((grams(&whole, &metal, key) - grams(&twice, &metal, key)).abs() < 1e-9, format!("{} {}", metal, key))?;
        }
    }
    sure(
        pyjson::dumps(whole.get("devices").unwrap_or(&Value::Null)) == pyjson::dumps(twice.get("devices").unwrap_or(&Value::Null)),
        String::from("devices"),
    )
}

fn a_list_is_read_as_it_is_written(g: &Given) -> Result<(), String> {
    let lists = checks::report::critical(&g.market, &g.facts)?;
    let on = |metal: &str| -> Option<Vec<String>> { lists.iter().find(|(m, _)| m.as_str() == metal).map(|(_, l)| l.clone()) };
    let copper = on("copper").map(|l| l.iter().any(|n| n == "canada")).unwrap_or(false);
    sure(copper && on("gold").is_none() && on("silver") == Some(vec![String::from("usa")]), String::from("copper on Canada's list, gold on none, silver on the USA's alone"))
}

fn prices_have_a_day_and_a_place(g: &Given) -> Result<(), String> {
    for (metal, entry) in g.market.get("prices").and_then(|p| p.fields()).cloned().unwrap_or_default() {
        let dated = entry.get("date").map(|d| d.truthy()).unwrap_or(false);
        sure(dated && text_at(&entry, "url").starts_with("https://") && g.facts.off_of(&text_at(&entry, "mark")).is_ok(), metal)?;
    }
    Ok(())
}

fn main() {
    let given = match root().and_then(|r| read_all(&r)) {
        Ok(g) => g,
        Err(why) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    };
    let checks: [(&str, fn(&Given) -> Result<(), String>); 8] = [
        ("copper counts once", copper_counts_once),
        ("the board agrees with another count", the_board_agrees_with_another_count),
        ("each part closes", each_part_closes),
        ("each kind is there", each_kind_is_there),
        ("nothing is lost", nothing_is_lost),
        ("devices add up", devices_add_up),
        ("a list is read as it is written", a_list_is_read_as_it_is_written),
        ("prices have a day and a place", prices_have_a_day_and_a_place),
    ];
    let mut bad = 0;
    for (name, check) in checks {
        match check(&given) {
            Ok(()) => println!("ok     {}", name),
            Err(why) => {
                bad += 1;
                println!("FAILED {}: {}", name, why.chars().take(300).collect::<String>());
            }
        }
    }
    if bad > 0 {
        std::process::exit(1);
    }
}
