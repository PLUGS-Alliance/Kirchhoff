//! Each tool, as a call to the drawing crate, and the replay of a log. Nothing here writes: an edit gives the line for
//! the log, and a tool that writes files gives their paths and contents. `session::call` writes them.

use drawing::design::Design;
use drawing::{api, facts, kicad, view};
use json::{object, parse, text, Json};

pub fn is_edit(tool: &str) -> bool {
    api::is_edit(tool)
}

/// The log's path without `.jsonl`, for the files that go beside it.
pub fn stem(path: &str) -> &str {
    match path.strip_suffix(".jsonl") {
        Some(stem) => stem,
        None => path,
    }
}

fn board(design: &Option<Design>) -> Result<&Design, String> {
    match design {
        Some(design) => Ok(design),
        None => Err(String::from("there is no board yet. Call new_board first.")),
    }
}

/// An edit, tried on a copy: the board it makes, the line the log gets, and what the server says once the line is in
/// the log.
pub fn edit(design: &Option<Design>, tool: &str, args: &Json) -> Result<(Design, String, String), String> {
    let (next, admitted, said) = api::edit(design, tool, args)?;
    let mut line = String::new();
    object(vec![("tool", text(tool)), ("args", args.clone())]).write(&mut line);
    line.push('\n');
    let open = facts::open(&next, admitted);
    Ok((next, line, format!("Done: {}. {}", said, open)))
}

/// A call that only reads the board: what the server says, and the files it writes first, each as its path beside the
/// log and its contents.
pub fn look(design: &Option<Design>, path: &str, tool: &str, args: &Json) -> Result<(String, Vec<(String, String)>), String> {
    match tool {
        "describe" => Ok((api::describe(board(design)?), Vec::new())),
        "copper" => Ok((facts::copper(board(design)?, args)?, Vec::new())),
        "voltages" => Ok((facts::voltages(board(design)?)?, Vec::new())),
        "device" => Ok((facts::device(board(design)?, args)?, Vec::new())),
        "check" => {
            let design = board(design)?;
            match api::try_release(design, api::admitted(design)?) {
                Ok((released, sound)) => Ok((facts::released(design, &released, &sound), Vec::new())),
                Err(fault) => Err(format!("Not released. {}", fault)),
            }
        }
        "view" => {
            let design = board(design)?;
            let svg = view::draw(design, &facts::open(design, api::admitted(design)?));
            let file = format!("{}.svg", stem(path));
            Ok((format!("Drawn in {}", file), vec![(file, svg)]))
        }
        "release" => {
            let design = board(design)?;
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

/// Opens a board from its log: each line through the same API, and the distances checked once, for the board that
/// the log ends with. So a log that was changed by hand gets the same checks as an agent does.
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
