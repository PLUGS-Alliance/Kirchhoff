//! An MCP server for one board, over standard input and output.
//!
//! Start it with the board's log file: `kirchhoff FILE.jsonl`. Every accepted edit is one line of that log,
//! and opening the file replays the lines through the same API. So a log that was changed by hand
//! gets the same checks as an agent does.

mod api;
mod design;
mod facts;
mod json;
mod kicad;
mod schematic;
mod tools;
mod units;
mod view;

use crate::design::Design;
use crate::json::{object, parse, text, Json};
use std::fs;
use std::io::{self, BufRead, Write};

struct Session {
    path: String,
    design: Option<Design>,
}

/// The log's path without `.jsonl`, for the files that go beside it.
fn stem(path: &str) -> &str {
    match path.strip_suffix(".jsonl") {
        Some(stem) => stem,
        None => path,
    }
}

fn replay(log: &str) -> Result<Option<Design>, String> {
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
    // The distances are checked once, for the board that the log ends with.
    if let Some(design) = &design {
        let _ = api::admitted(design)?;
    }
    Ok(design)
}

fn append(path: &str, line: &str) -> io::Result<()> {
    let mut file = fs::OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    file.sync_all()
}

impl Session {
    fn write(&self, ending: &str, contents: &str) -> Result<String, String> {
        let path = format!("{}{}", stem(&self.path), ending);
        match fs::write(&path, contents) {
            Ok(()) => Ok(path),
            Err(_) => Err(format!("couldn't write {}", path)),
        }
    }

    fn board(&self) -> Result<&Design, String> {
        match &self.design {
            Some(design) => Ok(design),
            None => Err(String::from("there is no board yet. Call new_board first.")),
        }
    }

    fn call(&mut self, tool: &str, args: &Json) -> Result<String, String> {
        if api::is_edit(tool) {
            let (next, admitted, said) = api::edit(&self.design, tool, args)?;
            let mut line = String::new();
            object(vec![("tool", text(tool)), ("args", args.clone())]).write(&mut line);
            line.push('\n');
            // The log comes first, so that what we hold is never ahead of it.
            if append(&self.path, &line).is_err() {
                return Err(format!("couldn't write {}, so nothing changed", self.path));
            }
            self.design = Some(next);
            return Ok(format!("Done: {}. {}", said, facts::open(self.board()?, admitted)));
        }
        match tool {
            "describe" => Ok(api::describe(self.board()?)),
            "copper" => facts::copper(self.board()?, args),
            "voltages" => facts::voltages(self.board()?),
            "device" => facts::device(self.board()?, args),
            "check" => {
                let design = self.board()?;
                match api::try_release(design, api::admitted(design)?) {
                    Ok((released, sound)) => Ok(facts::released(design, &released, &sound)),
                    Err(fault) => Err(format!("Not released. {}", fault)),
                }
            }
            "view" => {
                let design = self.board()?;
                let path = self.write(".svg", &view::draw(design, &facts::open(design, api::admitted(design)?)))?;
                Ok(format!("Drawn in {}", path))
            }
            "release" => {
                let design = self.board()?;
                let (released, sound) = match api::try_release(design, api::admitted(design)?) {
                    Ok(both) => both,
                    Err(fault) => return Err(format!("Not released, and nothing was written. {}", fault)),
                };
                let board = self.write(".kicad_pcb", &kicad::board(design, &released, &sound))?;
                self.write(".kicad_dru", &kicad::rules())?;
                self.write(".kicad_pro", &kicad::project(design))?;
                Ok(format!("{}\nWritten for KiCad 10: {}", facts::released(design, &released, &sound), board))
            }
            _ => Err(format!("there is no tool {}", tool)),
        }
    }
}

fn reply(id: &Json, result: Json) -> Json {
    object(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("result", result)])
}

fn refuse(id: &Json, code: &str, message: &str) -> Json {
    let error = object(vec![("code", Json::Number(String::from(code))), ("message", text(message))]);
    object(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("error", error)])
}

/// Answers one message, or nothing if it is a notification.
fn answer(session: &mut Session, message: &Json) -> Option<Json> {
    let id = message.get("id")?;
    let method = match message.get("method") {
        Some(Json::Text(method)) => method.as_str(),
        _ => return Some(refuse(id, "-32600", "no method")),
    };
    let params = match message.get("params") {
        Some(params) => params.clone(),
        None => Json::Object(Vec::new()),
    };
    Some(match method {
        "initialize" => {
            let version = match params.get("protocolVersion") {
                Some(Json::Text(version)) => version.clone(),
                _ => String::from("2025-06-18"),
            };
            let server = object(vec![("name", text("kirchhoff")), ("version", text("0.1.0"))]);
            let tools = object(vec![("tools", object(Vec::new()))]);
            reply(id, object(vec![
                ("protocolVersion", Json::Text(version)),
                ("capabilities", tools),
                ("serverInfo", server),
                ("instructions", text(tools::INSTRUCTIONS)),
            ]))
        }
        "ping" => reply(id, object(Vec::new())),
        "tools/list" => match parse(tools::TOOLS) {
            Ok(list) => reply(id, object(vec![("tools", list)])),
            Err(fault) => refuse(id, "-32603", &fault),
        },
        "tools/call" => {
            let name = match params.get("name") {
                Some(Json::Text(name)) => name.clone(),
                _ => return Some(refuse(id, "-32602", "no tool named")),
            };
            let args = match params.get("arguments") {
                Some(args) => args.clone(),
                None => Json::Object(Vec::new()),
            };
            let (said, failed) = match session.call(&name, &args) {
                Ok(said) => (said, false),
                Err(fault) => (format!("Refused: {}", fault), true),
            };
            let content = object(vec![("type", text("text")), ("text", Json::Text(said))]);
            reply(id, object(vec![("content", Json::List(vec![content])), ("isError", Json::Bool(failed))]))
        }
        _ => refuse(id, "-32601", "no such method"),
    })
}

fn run(path: String) -> Result<(), String> {
    let log = match fs::read_to_string(&path) {
        Ok(log) => log,
        Err(fault) => {
            if fault.kind() == io::ErrorKind::NotFound {
                String::new()
            } else {
                return Err(format!("couldn't read {}", path));
            }
        }
    };
    let design = match replay(&log) {
        Ok(design) => design,
        Err(fault) => return Err(format!("{}: {}", path, fault)),
    };
    let mut session = Session { path, design };
    let input = io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        match input.lock().read_line(&mut line) {
            Ok(0) => return Ok(()),
            Ok(_) => {}
            Err(_) => return Err(String::from("couldn't read the input")),
        }
        if line.trim().len() == 0 {
            continue;
        }
        let response = match parse(line.trim()) {
            Ok(message) => answer(&mut session, &message),
            Err(fault) => Some(refuse(&Json::Null, "-32700", &fault)),
        };
        if let Some(response) = response {
            let mut out = String::new();
            response.write(&mut out);
            out.push('\n');
            let mut output = io::stdout();
            if output.write_all(out.as_bytes()).is_err() || output.flush().is_err() {
                return Err(String::from("couldn't write the output"));
            }
        }
    }
}

fn main() {
    let mut args = std::env::args();
    let _ = args.next();
    let path = match args.next() {
        Some(path) => path,
        None => {
            eprintln!("usage: kirchhoff FILE.jsonl");
            std::process::exit(2);
        }
    };
    if let Err(fault) = run(path) {
        eprintln!("kirchhoff: {}", fault);
        std::process::exit(1);
    }
}
