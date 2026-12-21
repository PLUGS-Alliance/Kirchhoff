//! The client's side of the drawing server's pipe, as tests/client.py speaks it: each request byte for byte as client.py
//! writes it, and the built server started on one log with all of its input. The pipe test (`pipe/main.rs`) and the
//! example (`//example:switched_load`) speak to the server through it.
//!
//! The `run` crate gives a program all its input at once and collects its output whole, where client.py waits for each
//! answer. So a caller sends every request of a session together, and reads the answers when the server has ended.

use json::{parse, Json};

/// Python's `json.dumps` with its defaults: `", "` and `": "`, and every character outside ASCII's printable ones
/// escaped. A number is written as its text, which in these files is already what Python's `repr` writes.
pub fn py_dumps(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Number(text) => out.push_str(text),
        Json::Text(text) => py_text(text, out),
        Json::List(items) => {
            out.push('[');
            for (k, item) in items.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                py_dumps(item, out);
            }
            out.push(']');
        }
        Json::Object(fields) => {
            out.push('{');
            for (k, (name, item)) in fields.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                py_text(name, out);
                out.push_str(": ");
                py_dumps(item, out);
            }
            out.push('}');
        }
    }
}

fn py_text(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
        }
    }
    out.push('"');
}

fn obj(fields: Vec<(&str, Json)>) -> Json {
    json::object(fields)
}

fn txt(text: &str) -> Json {
    Json::Text(String::from(text))
}

fn number(n: usize) -> Json {
    Json::Number(format!("{}", n))
}

/// One request, as client.py writes it, with its line's end.
pub fn request(id: usize, method: &str, params: Json) -> String {
    let mut line = String::new();
    py_dumps(&obj(vec![("jsonrpc", txt("2.0")), ("id", number(id)), ("method", txt(method)), ("params", params)]), &mut line);
    line.push('\n');
    line
}

/// client.py's first request.
pub fn initialize() -> String {
    let about = obj(vec![
        ("protocolVersion", txt("2025-06-18")),
        ("capabilities", obj(Vec::new())),
        ("clientInfo", obj(vec![("name", txt("tests")), ("version", txt("0"))])),
    ]);
    request(1, "initialize", about)
}

/// What client.py sends first: `initialize` as request 1, and then, once that is answered, the notification.
pub fn opening() -> String {
    let mut text = initialize();
    py_dumps(&obj(vec![("jsonrpc", txt("2.0")), ("method", txt("notifications/initialized"))]), &mut text);
    text.push('\n');
    text
}

/// A tool's call, as client.py's `Server.call` asks it.
pub fn call_request(id: usize, tool: &str, args: &Json) -> String {
    request(id, "tools/call", obj(vec![("name", txt(tool)), ("arguments", args.clone())]))
}

/// How one server ended: its status, and each line it wrote, read as JSON.
pub struct Ended {
    pub status: i32,
    pub answers: Vec<Json>,
}

/// Starts the server on this log with all of this input, and waits for it to end. The error says what went wrong.
pub fn start(server: &str, log: &str, input: &str) -> Result<Ended, String> {
    let done = match run::run(server, &[log], None, Some(input.as_bytes())) {
        Ok(done) => done,
        Err(fault) => return Err(format!("the server didn't start: {}", fault)),
    };
    let status = match done.status {
        run::Status::Exited(code) => code as i32,
        run::Status::Killed(signal) => return Err(format!("the server was killed by signal {}", signal)),
    };
    let text = match String::from_utf8(done.stdout) {
        Ok(text) => text,
        Err(_) => return Err(String::from("the server wrote text that isn't UTF-8")),
    };
    let mut answers = Vec::new();
    for line in text.lines() {
        match parse(line) {
            Ok(answer) => answers.push(answer),
            Err(fault) => return Err(format!("the server wrote a line that isn't JSON: {}: {}", fault, line)),
        }
    }
    Ok(Ended { status, answers })
}
