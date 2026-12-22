//! The Bench's engine as an MCP server over standard input and output: `bench/mcp.py`'s five tools, in Rattle.
//!
//!     bazel run //engine:mcp
//!
//! - `specification`: the revision graded against, whether its files were checked, and the profiles.
//! - `limits`: every limit of one profile, with the row of the class it comes from.
//! - `stations`: the test stations, each with its rig and the standard's test, and the design checks.
//! - `compose`: the design with the profile's limits in it, written where the caller says, as the twin reads it.
//! - `grade`: one design through the engine, and its stamped result.
//!
//! None of them changes the specification, the stations or a design file: `grade` and `compose` write only where they
//! are told. It speaks JSON-RPC 2.0, one message a line, as the board's server in server/ does; it is a binary of its
//! own because that server is a session over one board's log, and is proved safe, while this one starts programs
//! through //run, which no proof covers.

use adapters::{opened, opened_class, root, solver, whole_path, Disk};
use engine::config::{self, Config};
use engine::grade::{grade, station_list, Ask};
use engine::pinned::Pinned;
use engine::ports::{Refused, Specification};
use engine::pyjson;
use json::{object, parse, text, Json};
use spec_core::Specification as Limits;
use std::io::{self, BufRead, Write};

const NAME: &str = "kirchhoff-bench";
const VERSION: &str = "0.1.0";

const TOOLS: &str = r#"[
 {"name": "specification", "description": "The Specification revision that the Bench grades against, how its files were checked, and its profiles.",
  "inputSchema": {"type": "object", "properties": {"class": {"type": "string", "description": "a class of device, such as micro-inverter; the pinned one when left out"}}}},
 {"name": "limits", "description": "Every limit of one profile, in SI units and as written, with the row of the class it comes from.",
  "inputSchema": {"type": "object", "properties": {"profile": {"type": "string", "description": "a profile name; the default when left out"}, "class": {"type": "string", "description": "a class of device; the pinned one when left out"}}}},
 {"name": "stations", "description": "The test stations (each with the rig it copies and the standard's test) and the design checks.",
  "inputSchema": {"type": "object", "properties": {"kind": {"type": "string", "enum": ["test station", "design check"]}, "class": {"type": "string", "description": "a class of device; the pinned one when left out"}}}},
 {"name": "compose", "description": "Write a design file with the profile's limits in it, as the twin reads it. Returns the path.",
  "inputSchema": {"type": "object", "required": ["design", "out"], "properties": {"design": {"type": "string"}, "out": {"type": "string"}, "profile": {"type": "string"}}}},
 {"name": "grade", "description": "Grade one design (a hand-in or a whole device file) against the pinned specification under one profile. Writes OUT/grade.json and returns the stamped result.",
  "inputSchema": {"type": "object", "required": ["design", "out"], "properties": {
   "design": {"type": "string", "description": "path of a hand-in or a device file"}, "out": {"type": "string", "description": "a folder for the result"},
   "profile": {"type": "string"}, "reference": {"type": "string", "description": "a reference score.json, for a hand-in"},
   "stations": {"type": "array", "items": {"type": "string"}, "description": "the twin's stations, for a device file"}}}}
]"#;

/// What `grade` gives back of a result.
const KEEP: [&str; 17] = [
    "name", "kind", "verdict", "score", "ranked", "completeness", "index", "failed", "failed_stations", "not_run",
    "missing_musts", "figures", "profile", "specification", "checked", "stamp", "seconds",
];

enum Failed {
    Refused(String),
    NoTool(String),
    Other(String),
}

fn arg_text(args: &Json, key: &str) -> Option<String> {
    match args.get(key) {
        Some(Json::Text(said)) => Some(said.clone()),
        _ => None,
    }
}

fn need_arg(args: &Json, key: &str) -> Result<String, Failed> {
    match arg_text(args, key) {
        Some(said) => Ok(said),
        None => Err(Failed::Other(format!("KeyError: '{}'", key))),
    }
}

fn refused(why: Refused) -> Failed {
    Failed::Refused(why.0)
}

struct Server {
    root: String,
}

impl Server {
    fn start() -> Result<Server, Refused> {
        let root = root()?;
        // The pinned class has to load, or the server does not start.
        opened(&mut Disk::new(&root, false), None, false)?;
        Ok(Server { root })
    }

    /// The facts and the specification of the class that the call names, or of the pinned one.
    fn class(&self, args: &Json) -> Result<(Config, Pinned), Failed> {
        let mut disk = Disk::new(&self.root, false);
        match arg_text(args, "class") {
            Some(class) => opened_class(&mut disk, &class, false),
            None => opened(&mut disk, None, false),
        }
        .map_err(refused)
    }

    fn call(&mut self, name: &str, args: &Json) -> Result<Json, Failed> {
        match name {
            "specification" => {
                let (_, spec) = self.class(args)?;
                let mut profiles = Vec::new();
                for profile in spec.profiles() {
                    let said = spec.profile_said(profile).map_err(refused)?;
                    profiles.push((profile.clone(), match said.get("title") {
                        Some(title) => title.clone(),
                        None => Json::Null,
                    }));
                }
                Ok(object(vec![
                    ("specification", Json::Text(spec.line())),
                    ("checked", Json::Text(spec.checked())),
                    ("limits", Json::Text(spec.limits_name())),
                    ("default", Json::Text(spec.default_profile())),
                    ("profiles", Json::Object(profiles)),
                ]))
            }
            "limits" => {
                let (_, spec) = self.class(args)?;
                let asked = arg_text(args, "profile");
                let profile = spec.profile_name(asked.as_deref()).map_err(refused)?;
                let mut rows = spec.rules(Some(&profile)).map_err(refused)?;
                for (key, figure) in spec.bench_figures() {
                    pyjson::set(&mut rows, &key, figure);
                }
                // sorted(rows.items()), by key as Python orders texts.
                let mut order: Vec<usize> = Vec::new();
                let mut i = 0;
                while i < rows.len() {
                    order.push(i);
                    i += 1;
                }
                let mut i = 1;
                while i < order.len() {
                    let mut j = i;
                    while j > 0 && rows[order[j - 1]].0.as_bytes() > rows[order[j]].0.as_bytes() {
                        order.swap(j - 1, j);
                        j -= 1;
                    }
                    i += 1;
                }
                let mut limits = Vec::new();
                for at in order {
                    let (key, figure) = &rows[at];
                    let si = match spec_core::amount(figure) {
                        Ok(x) => x,
                        Err(why) => return Err(Failed::Other(format!("ValueError: {}", why))),
                    };
                    let item = |k: usize| -> Json {
                        match figure {
                            Json::List(items) => match items.get(k) {
                                Some(value) => value.clone(),
                                None => Json::Null,
                            },
                            _ => Json::Null,
                        }
                    };
                    limits.push((key.clone(), object(vec![
                        ("si", pyjson::float(si)),
                        ("as_written", item(0)),
                        ("mark", item(1)),
                        ("source", item(2)),
                        ("row", match spec.row(key) {
                            Some(row) => row.clone(),
                            None => Json::Null,
                        }),
                    ])));
                }
                Ok(object(vec![("profile", Json::Text(profile)), ("limits", Json::Object(limits))]))
            }
            "stations" => {
                let (config, _) = self.class(args)?;
                let mut disk = Disk::new(&self.root, false);
                let all = station_list(&mut disk, &config).map_err(refused)?;
                let wanted = arg_text(args, "kind");
                let mut out = Vec::new();
                for station in all {
                    let keep = match &wanted {
                        Some(kind) if !kind.is_empty() => match station.get("kind") {
                            Some(Json::Text(its)) => its.as_str() == kind.as_str(),
                            _ => false,
                        },
                        _ => true,
                    };
                    if keep {
                        out.push(station);
                    }
                }
                Ok(Json::List(out))
            }
            "compose" => {
                let design = whole_path(&need_arg(args, "design")?);
                let out = whole_path(&need_arg(args, "out")?);
                let profile = arg_text(args, "profile");
                let mut disk = Disk::new(&self.root, false);
                let (_, spec) = opened(&mut disk, Some(&design), false).map_err(refused)?;
                let read = engine::grade::parse(&mut disk, &design).map_err(refused)?;
                let composed = spec.compose(&read, profile.as_deref()).map_err(refused)?;
                let mut written = spec_core::python::dumps(&composed);
                written.push('\n');
                engine::ports::Store::write(&mut disk, &out, written.as_bytes()).map_err(refused)?;
                Ok(object(vec![("path", Json::Text(spec_pinned::python_path(&out)))]))
            }
            "grade" => {
                let design = whole_path(&need_arg(args, "design")?);
                let out = whole_path(&need_arg(args, "out")?);
                let mut stations = None;
                if let Some(Json::List(items)) = args.get("stations") {
                    let mut names = Vec::new();
                    for item in items {
                        if let Json::Text(name) = item {
                            names.push(name.clone());
                        }
                    }
                    stations = Some(names);
                }
                let mut disk = Disk::new(&self.root, false);
                // Each grade reads its own inputs, so its stamp names them: the specification is loaded again.
                let (config, spec) = opened(&mut disk, Some(&design), false).map_err(refused)?;
                let twin = disk.place(&config::need_text(config.adapter("twin").map_err(refused)?, &["program"]).map_err(refused)?);
                let mut builder = engine::builder::Family::read(&mut disk, &config).map_err(refused)?;
                let ask = Ask {
                    design,
                    out: out.clone(),
                    profile: arg_text(args, "profile"),
                    reference: arg_text(args, "reference").map(|path| whole_path(&path)),
                    stations,
                    twin,
                    workers: 8,
                };
                let mut ngspice = solver(&disk, &config, &out).map_err(refused)?;
                let result = grade(&mut disk, &spec, &mut builder, &mut ngspice, &config, &ask).map_err(refused)?;
                let mut kept = Vec::new();
                for key in KEEP {
                    if let Some(value) = result.get(key) {
                        kept.push((String::from(key), value.clone()));
                    }
                }
                Ok(object(vec![
                    ("result", Json::Object(kept)),
                    ("written", Json::Text(spec_pinned::python_path(&format!("{}/grade.json", out)))),
                    ("log", Json::Text(pyjson::last_chars(&disk.said, 4000))),
                ]))
            }
            _ => Err(Failed::NoTool(format!("'{}'", name))),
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

fn said(text_of: String, failed: bool) -> Json {
    let content = object(vec![("type", text("text")), ("text", Json::Text(text_of))]);
    object(vec![("content", Json::List(vec![content])), ("isError", Json::Bool(failed))])
}

/// Answers one message, or nothing if it is a notification.
fn answer(server: &mut Server, message: &Json) -> Option<Json> {
    let method = match message.get("method") {
        Some(Json::Text(method)) => method.clone(),
        _ => String::new(),
    };
    let id = match message.get("id") {
        Some(id) => id.clone(),
        None => Json::Null,
    };
    let params = match message.get("params") {
        Some(params) => params.clone(),
        None => Json::Object(Vec::new()),
    };
    let result = match method.as_str() {
        "initialize" => {
            let version = match params.get("protocolVersion") {
                Some(Json::Text(version)) => version.clone(),
                _ => String::from("2025-06-18"),
            };
            object(vec![
                ("protocolVersion", Json::Text(version)),
                ("capabilities", object(vec![("tools", object(Vec::new()))])),
                ("serverInfo", object(vec![("name", text(NAME)), ("version", text(VERSION))])),
            ])
        }
        "tools/list" => match parse(TOOLS) {
            Ok(list) => object(vec![("tools", list)]),
            Err(fault) => return Some(refuse(&id, "-32603", &fault)),
        },
        "tools/call" => {
            let name = match params.get("name") {
                Some(Json::Text(name)) => name.clone(),
                _ => String::new(),
            };
            let args = match params.get("arguments") {
                Some(args) => args.clone(),
                None => Json::Object(Vec::new()),
            };
            match server.call(&name, &args) {
                Ok(got) => said(pyjson::dumps(&got, Some(1), false, false), false),
                Err(Failed::Refused(why)) => said(format!("refused: {}", why), true),
                Err(Failed::NoTool(why)) => return Some(refuse(&id, "-32602", &format!("no tool {}", why))),
                Err(Failed::Other(why)) => said(why, true),
            }
        }
        "ping" => object(Vec::new()),
        _ => {
            message.get("id")?;
            return Some(refuse(&id, "-32601", &format!("no method {}", method)));
        }
    };
    Some(reply(&id, result))
}

fn main() {
    let mut server = match Server::start() {
        Ok(server) => server,
        Err(Refused(why)) => {
            eprintln!("refused: {}", why);
            std::process::exit(1);
        }
    };
    let input = io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        match input.lock().read_line(&mut line) {
            Ok(0) => return,
            Ok(_) => {}
            Err(_) => {
                eprintln!("couldn't read the input");
                std::process::exit(1);
            }
        }
        if line.trim().is_empty() {
            continue;
        }
        let response = match parse(line.trim()) {
            Ok(message) => answer(&mut server, &message),
            Err(fault) => Some(refuse(&Json::Null, "-32700", &fault)),
        };
        if let Some(response) = response {
            let written = pyjson::dumps(&response, None, false, false);
            let mut output = io::stdout();
            if output.write_all(written.as_bytes()).is_err() || output.write_all(b"\n").is_err() || output.flush().is_err() {
                eprintln!("couldn't write the output");
                std::process::exit(1);
            }
        }
    }
}
