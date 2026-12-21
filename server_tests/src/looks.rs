//! The server's dispatch of one call to the drawing crate, as `server/src/main.rs` has it (`Session::call`, `replay`),
//! with each file it would write returned instead.

use drawing::design::Design;
use drawing::{api, facts, kicad, view};
use json::{object, parse, text, Json};

pub fn is_edit(tool: &str) -> bool {
    api::is_edit(tool)
}

pub fn no_board() -> String {
    String::from("there is no board yet. Call new_board first.")
}

/// An edit, tried on a copy: the board it makes, the line the log gets, and what the server says.
pub fn edit(design: &Option<Design>, tool: &str, args: &Json) -> Result<(Design, String, String), String> {
    let (next, admitted, said) = api::edit(design, tool, args)?;
    let mut line = String::new();
    object(vec![("tool", text(tool)), ("args", args.clone())]).write(&mut line);
    line.push('\n');
    let open = facts::open(&next, admitted);
    Ok((next, line, format!("Done: {}. {}", said, open)))
}

/// The log's path without `.jsonl`, for the files that go beside it.
pub fn stem(path: &str) -> &str {
    match path.strip_suffix(".jsonl") {
        Some(stem) => stem,
        None => path,
    }
}

/// A call that only reads the board: what the server says, and the files it writes, each as its path and contents.
pub fn look(design: &Design, path: &str, tool: &str, args: &Json) -> Result<(String, Vec<(String, String)>), String> {
    let none = Vec::new();
    match tool {
        "describe" => Ok((api::describe(design), none)),
        "copper" => Ok((facts::copper(design, args)?, none)),
        "voltages" => Ok((facts::voltages(design)?, none)),
        "device" => Ok((facts::device(design, args)?, none)),
        "check" => match api::try_release(design, api::admitted(design)?) {
            Ok((released, sound)) => Ok((facts::released(design, &released, &sound), none)),
            Err(fault) => Err(format!("Not released. {}", fault)),
        },
        "view" => {
            let svg = view::draw(design, &facts::open(design, api::admitted(design)?));
            let file = format!("{}.svg", stem(path));
            Ok((format!("Drawn in {}", file), vec![(file, svg)]))
        }
        "release" => {
            let (released, sound) = match api::try_release(design, api::admitted(design)?) {
                Ok(both) => both,
                Err(fault) => return Err(format!("Not released, and nothing was written. {}", fault)),
            };
            let board = format!("{}.kicad_pcb", stem(path));
            let files = vec![
                (board.clone(), kicad::board(design, &released, &sound)),
                (format!("{}.kicad_dru", stem(path)), kicad::rules(design)),
                (format!("{}.kicad_pro", stem(path)), kicad::project(design)),
            ];
            Ok((format!("{}\nWritten for KiCad 10: {}", facts::released(design, &released, &sound), board), files))
        }
        _ => Err(format!("there is no tool {}", tool)),
    }
}

/// Opens a board from its log, as the server does when it starts: each line through the same API, and the distances
/// checked once at the end.
pub fn replay(log: &str) -> Result<Option<Design>, String> {
    let mut design = None;
    let mut number = 0;
    for line in log.lines() {
        number += 1;
        if line.len() == 0 {
            continue;
        }
        let entry = match parse(line) {
            Ok(entry) => entry,
            Err(fault) => return Err(format!("line {}: {}", number, fault)),
        };
        let tool = match entry.get("tool") {
            Some(Json::Text(tool)) => tool.clone(),
            _ => return Err(format!("line {}: no tool", number)),
        };
        if !api::is_edit(&tool) {
            return Err(format!("line {}: {} is no edit", number, tool));
        }
        let args = match entry.get("args") {
            Some(args) => args,
            None => return Err(format!("line {}: no args", number)),
        };
        if let Err(fault) = api::apply(&mut design, &tool, args) {
            return Err(format!("line {}: {}", number, fault));
        }
    }
    if let Some(design) = &design {
        let _ = api::admitted(design)?;
    }
    Ok(design)
}
