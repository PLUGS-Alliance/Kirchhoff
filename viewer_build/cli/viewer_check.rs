//! `viewer_check [DEVICE.json RESULTS_DIR]`: the checks of viewer/test.py that read the page's model, in Rattle, on
//! the live files. It takes the micro-inverter if it is given nothing. Each line says what was compared with what.

use disk::{absolute, Disk};
use pyjson::Value;
use viewer_build::{checks, model, page, Facts, World};

fn check(name: &str, bad: Vec<String>, note: &str, faults: &mut Vec<String>) {
    let tail = if note.is_empty() { String::new() } else { format!(" ({})", note) };
    println!("{}  {}{}", if bad.is_empty() { "pass" } else { "FAIL" }, name, tail);
    for one in bad.iter().take(6) {
        println!("        {}", one);
    }
    if bad.len() > 6 {
        println!("        and {} more", bad.len() - 6);
    }
    if !bad.is_empty() {
        faults.push(String::from(name));
    }
}

fn count(value: Option<&Value>) -> usize {
    match value {
        Some(Value::List(items)) => items.len(),
        Some(Value::Object(fields)) => fields.len(),
        _ => 0,
    }
}

fn run() -> Result<bool, String> {
    let root = match spec_pinned::root() {
        Ok(r) => r,
        Err(spec_core::Refused(why)) => return Err(why),
    };
    let words: Vec<String> = std::env::args().skip(1).collect();
    let device_at = if !words.is_empty() { absolute(&words[0]) } else { format!("{}/devices/micro-inverter.json", root) };
    let results = if words.len() > 1 { absolute(&words[1]) } else { format!("{}/results/{}", root, model::stem_of(&device_at)) };
    let mut disk = Disk::new(&root);
    let device = model::loads(&model::utf8(disk.read(&device_at)?, &device_at)?, &device_at)?;
    let made = page::make(&mut disk, &root, &device_at, &results, None, Some("test"))?;
    let m = &made.model;
    let facts = Facts::read(&model::utf8(disk.read(&format!("{}/viewer/viewer.json", root))?, "viewer.json")?)?;
    let mut faults = Vec::new();
    let pins: usize = match device.get("parts") {
        Some(Value::Object(parts)) => parts.iter().map(|(_, p)| count(p.get("pins"))).sum(),
        _ => 0,
    };
    let note = format!("{} parts, {} nets, {} pins", count(device.get("parts")), count(device.get("nets")), pins);
    check("the page has every part, net and pin of the device file", checks::whole(m, &device), &note, &mut faults);
    let blocks = count(m.get("sheet").and_then(|s| s.get("blocks")));
    check("the schematic joins what the device file joins", checks::joined(m, &device), &format!("{} blocks, followed wire by wire", blocks), &mut faults);
    check("nothing in the schematic lies on anything else", checks::collide(m, &facts.ty), "", &mut faults);
    check("the page says which parts are not on the board", checks::off_board(m, &device), &format!("{} of them", count(m.get("off"))), &mut faults);
    let board = !matches!(m.get("board"), Some(Value::Null) | None);
    if board && count(m.get("changed")) == 0 {
        check("each track ends on a pad of its own net", checks::nets_of_copper(m), "", &mut faults);
    } else if board {
        println!("----  each track ends on a pad of its own net: not run, as the device file has changed {} parts since the board was drawn", count(m.get("changed")));
    }
    // The device's own numbers: its file, rules.json and its limits in the specification.
    let mut of_device = Vec::new();
    for at in [device_at.clone(), format!("{}/rules.json", root), format!("{}/{}", root, facts.text(&["limits"])?)] {
        if let Ok(bytes) = disk.read(&at) {
            of_device.extend(checks::numbers(&String::from_utf8_lossy(&bytes)));
        }
    }
    of_device.sort();
    of_device.dedup();
    let bad = checks::figures(m, &of_device, |src| match disk.read(&format!("{}/{}", results, src)) {
        Ok(bytes) => String::from_utf8(bytes).ok(),
        Err(_) => None,
    });
    check("every figure is in the results", bad, &format!("{} figures of {} stations", count(m.get("findings")), count(m.get("stations"))), &mut faults);
    for (name, key, gone) in [("scorecard.json", "scores", &[][..]), ("materials.json", "materials", &["rows"][..])] {
        let at = format!("{}/{}", results, name);
        if disk.exists(&at) {
            let file = model::loads(&model::utf8(disk.read(&at)?, &at)?, name)?;
            check(&format!("{} on the page are those of the run", key), checks::beside(m, key, &file, gone), name, &mut faults);
        }
    }
    let box_at = format!("{}/papers/box.json", results);
    if disk.exists(&box_at) {
        let drawn = model::loads(&model::utf8(disk.read(&box_at)?, &box_at)?, "box.json")?;
        let shown = m.get("papers").and_then(|p| p.get("box")).cloned().unwrap_or(Value::Null);
        let bad = if viewer_build::py::same(&shown, &drawn) { Vec::new() } else { vec![String::from("box.json")] };
        check("the box on the page is the one that papers/build.py drew", bad, "", &mut faults);
    }
    check("no figure names a part or net that isn't there", checks::names_there(m), "", &mut faults);
    check("the page asks the network for nothing", checks::network(&made.page)?, "", &mut faults);
    let size = made.page.len();
    let bad = if (size as f64) < 3e6 { Vec::new() } else { vec![format!("{} bytes", size)] };
    check("the page is under 3 MB", bad, &format!("{} MB", pyjson::fixed(size as f64 / 1e6, 2)), &mut faults);
    check("there is no home path and no address of a person on the page", checks::private(&made.page)?, "", &mut faults);
    if faults.is_empty() {
        println!("all of the checks pass");
    } else {
        println!("{} of the checks fail", faults.len());
    }
    Ok(faults.is_empty())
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
