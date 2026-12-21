//! The refusals' tries (once tests/refusals.py's), read from tries/refusals/ and made against a server: the server's
//! own session in process (`Held`, for the tests) or the built server over its pipe (pipe/main.rs). Each step means
//! what README.md's table of steps says.

use drawing_server::dispatch::{replay, stem};
use drawing_server::{protocol, Session};
use json::{parse, Json};

/// Something that answers tool calls as the server does.
pub trait Server {
    /// What it says to one call, and whether it refused. A refusal's text starts "Refused: ".
    fn call(&mut self, tool: &str, args: &Json) -> (String, bool);
    /// Whether a file with this ending was written beside the log.
    fn wrote(&self, ending: &str) -> bool;
}

/// The checks made so far. While `checking` is false the calls are only made, as the pipe's first pass does.
pub struct Checks {
    pub checking: bool,
    pub print: bool,
    pub passed: usize,
    pub lines: Vec<String>,
}

impl Checks {
    pub fn new(checking: bool, print: bool) -> Checks {
        Checks { checking, print, passed: 0, lines: Vec::new() }
    }

    /// refusals.py's `check`: a failure ends the run with its name and what was seen.
    pub fn check(&mut self, name: &str, good: bool, detail: &str) {
        if !self.checking {
            return;
        }
        if !good {
            panic!("FAIL {}: {}", name, detail);
        }
        self.passed += 1;
        let line = format!("ok   {}", name);
        if self.print {
            println!("{}", line);
        }
        self.lines.push(line);
    }

    /// A call that has to be taken, as refusals.py's `server.call` raises when it isn't.
    pub fn taken(&self, tool: &str, answer: (String, bool)) -> String {
        let (said, refused) = answer;
        if self.checking && refused {
            panic!("FAIL {} was refused: {}", tool, said);
        }
        said
    }
}

pub fn parsed(text: &str) -> Json {
    match parse(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault),
    }
}

pub fn get<'a>(value: &'a Json, key: &str) -> &'a Json {
    match value.get(key) {
        Some(found) => found,
        None => panic!("{} is missing", key),
    }
}

pub fn text_of(value: &Json) -> &str {
    match value {
        Json::Text(text) => text.as_str(),
        _ => panic!("not a text"),
    }
}

pub fn list_of(value: &Json) -> &Vec<Json> {
    match value {
        Json::List(items) => items,
        _ => panic!("not a list"),
    }
}

pub fn fields_of(value: &Json) -> &Vec<(String, Json)> {
    match value {
        Json::Object(fields) => fields,
        _ => panic!("not an object"),
    }
}

pub fn empty() -> Json {
    Json::Object(Vec::new())
}

/// `dict(a, **b)`: a's fields with b's values, and b's new fields after them.
pub fn updated(a: &Json, b: &Json) -> Json {
    let mut fields = fields_of(a).clone();
    for (key, value) in fields_of(b) {
        let mut found = false;
        for field in fields.iter_mut() {
            if field.0 == *key {
                field.1 = value.clone();
                found = true;
            }
        }
        if !found {
            fields.push((key.clone(), value.clone()));
        }
    }
    Json::Object(fields)
}

/// A list of calls, `[[tool, args], ...]`.
pub fn calls_of(value: &Json) -> Vec<(String, Json)> {
    let mut out = Vec::new();
    for call in list_of(value) {
        let pair = list_of(call);
        out.push((String::from(text_of(&pair[0])), pair[1].clone()));
    }
    out
}

/// The example's calls.
pub fn example() -> Vec<(String, Json)> {
    calls_of(&parsed(tries_data::example()))
}

/// A named list's call with each `{"$": KEY}` replaced by KEY's value.
fn filled(value: &Json, given: &Json) -> Json {
    match value {
        Json::Object(fields) => {
            if fields.len() == 1 && fields[0].0 == "$" {
                return get(given, text_of(&fields[0].1)).clone();
            }
            let mut out = Vec::new();
            for (key, item) in fields {
                out.push((key.clone(), filled(item, given)));
            }
            Json::Object(out)
        }
        Json::List(items) => {
            let mut out = Vec::new();
            for item in items {
                out.push(filled(item, given));
            }
            Json::List(out)
        }
        other => other.clone(),
    }
}

/// One file's sessions: each its log's name and its steps, and the named lists they call.
pub struct Tries {
    pub boards: Json,
    pub sessions: Vec<(String, Vec<Json>)>,
}

pub fn tries(text: &str) -> Tries {
    let all = parsed(text);
    let boards = match all.get("boards") {
        Some(boards) => boards.clone(),
        None => empty(),
    };
    let mut sessions = Vec::new();
    for session in list_of(get(&all, "sessions")) {
        sessions.push((String::from(text_of(get(session, "log"))), list_of(get(session, "steps")).clone()));
    }
    Tries { boards, sessions }
}

/// Makes every call of a named list. Each has to be taken.
pub fn calls<S: Server>(server: &mut S, boards: &Json, name: &str, change: Option<&Json>, example: &[(String, Json)], c: &Checks) {
    if name == "example" {
        for (tool, args) in example {
            c.taken(tool, server.call(tool, args));
        }
        return;
    }
    let board = get(boards, name);
    let defaults = match board.get("defaults") {
        Some(defaults) => defaults.clone(),
        None => empty(),
    };
    let given = match change {
        Some(change) => updated(&defaults, change),
        None => defaults,
    };
    for (tool, args) in calls_of(get(board, "calls")) {
        c.taken(&tool, server.call(&tool, &filled(&args, &given)));
    }
}

/// refusals.py's `refused`: the call has to be refused with these words, and the board has to stay as it was.
fn refused<S: Server>(server: &mut S, c: &mut Checks, title: &str, words: &str, tool: &str, args: &Json) {
    let before = c.taken("describe", server.call("describe", &empty()));
    let (said, no) = server.call(tool, args);
    if no {
        c.check(title, said.contains(words), &format!("refused, but with: {}", said));
    } else {
        c.check(title, false, &format!("accepted: {}", said));
    }
    let after = c.taken("describe", server.call("describe", &empty()));
    c.check(&format!("{}: nothing changed", title), after == before, "");
}

/// `least` and `most` of a line `NET: least to most V, proved ...`.
fn range_of(said: &str, net: &str, proved: &str) -> Option<(String, String)> {
    let head = format!("{}: ", net);
    let tail = format!(" V, {}", proved);
    for line in said.lines() {
        if let Some(rest) = line.strip_prefix(head.as_str()) {
            if let Some((least, more)) = rest.split_once(" to ") {
                if let Some((most, _)) = more.split_once(tail.as_str()) {
                    if !least.contains(' ') && !most.contains(' ') && least.len() > 0 && most.len() > 0 {
                        return Some((String::from(least), String::from(most)));
                    }
                }
            }
        }
    }
    None
}

/// More checks on one answer.
fn more(said: &str, checks: &Vec<Json>, c: &mut Checks) {
    for one in checks {
        let title = text_of(get(one, "try"));
        if let Some(has) = one.get("has") {
            c.check(title, said.contains(text_of(has)), said);
            continue;
        }
        // A net between resistors, against its worst corner worked out here: peak * low / (low + 2 * high), exactly.
        if !c.checking {
            continue;
        }
        let num = |key: &str| crate::number::of(get(one, key)).micro as i128;
        let (peak, low, high, wider) = (num("peak"), num("low"), num("high"), num("wider"));
        let (least, most) = match range_of(said, text_of(get(one, "net")), text_of(get(one, "proved"))) {
            Some((least, most)) => (crate::number::read(&least).micro as i128, crate::number::read(&most).micro as i128),
            None => panic!("FAIL {}: no range in {}", title, said),
        };
        let below = low + 2 * high;
        let good = peak * low <= most * below && most * 1_000_000 * below <= wider * peak * low && least == -most;
        c.check(title, good, said);
    }
}

/// Makes one session's steps.
pub fn session<S: Server>(server: &mut S, steps: &Vec<Json>, boards: &Json, example: &[(String, Json)], c: &mut Checks) {
    for s in steps {
        if let Some(name) = s.get("calls") {
            calls(server, boards, text_of(name), s.get("with"), example, c);
            continue;
        }
        if let Some(ending) = s.get("unwritten") {
            let wrote = server.wrote(text_of(ending));
            c.check(text_of(get(s, "try")), !wrote, "");
            continue;
        }
        let tool = text_of(get(s, "call"));
        let args = match s.get("args") {
            Some(args) => args.clone(),
            None => empty(),
        };
        if let Some(words) = s.get("refused") {
            refused(server, c, text_of(get(s, "try")), text_of(words), tool, &args);
        } else if let Some(words) = s.get("says") {
            let said = c.taken(tool, server.call(tool, &args));
            c.check(text_of(get(s, "try")), said.contains(text_of(words)), "");
        } else if let Some(words) = s.get("answers") {
            let (said, _) = server.call(tool, &args);
            c.check(text_of(get(s, "try")), said.contains(text_of(words)), &said);
        } else {
            let said = c.taken(tool, server.call(tool, &args));
            if let Some(title) = s.get("try") {
                c.check(text_of(title), true, "");
            }
            if let Some(checks) = s.get("checks") {
                more(&said, list_of(checks), c);
            }
        }
    }
}

/// The server's session in process, with its log and files held in memory, as a server: each answer is the one the
/// server gives over its pipe (`protocol::said`).
pub struct Held {
    pub session: Session,
}

pub fn held(path: &str) -> Held {
    Held { session: drawing_server::held(path) }
}

impl Server for Held {
    fn call(&mut self, tool: &str, args: &Json) -> (String, bool) {
        protocol::said(&mut self.session, tool, args)
    }

    fn wrote(&self, ending: &str) -> bool {
        let path = format!("{}{}", stem(&self.session.path), ending);
        self.session.written.iter().any(|written| *written == path)
    }
}

/// Makes every session of one of tries/refusals/'s files in process.
pub fn in_process(text: &str, example: &[(String, Json)], c: &mut Checks) {
    let tries = tries(text);
    for (log, steps) in &tries.sessions {
        let mut server = held(&format!("{}.jsonl", log));
        session(&mut server, steps, &tries.boards, example, c);
    }
}

/// The log's line with this tool changed by hand: the first such line, with `set`'s values in its arguments.
pub fn changed_by_hand(lines: &[String], tool: &str, set: &Json) -> Vec<String> {
    let mut out = Vec::new();
    let mut done = false;
    for line in lines {
        let entry = parsed(line.trim_end());
        if !done && text_of(get(&entry, "tool")) == tool {
            done = true;
            let args = updated(get(&entry, "args"), set);
            let mut written = String::new();
            json::object(vec![("tool", Json::Text(String::from(tool))), ("args", args)]).write(&mut written);
            out.push(written);
        } else {
            out.push(String::from(line.trim_end()));
        }
    }
    out
}

/// What one line of text that isn't a request stands for: a line of 4-server.json's `texts`, with a `repeat` made
/// whole.
pub fn bad_text(line: &Json) -> String {
    match line {
        Json::Text(bad) => bad.clone(),
        repeat => text_of(get(repeat, "repeat")).repeat(crate::number::of(get(repeat, "times")).micro as usize / 1_000_000),
    }
}

/// The calls of 4-server.json's `refused`: each its tool, its arguments and the words it has to be refused with.
pub fn refused_tries(refused: &Json) -> Vec<(String, Json, String)> {
    let mut out = Vec::new();
    for one in list_of(get(refused, "tries")) {
        let args = match one.get("args") {
            Some(args) => args.clone(),
            None => empty(),
        };
        out.push((String::from(text_of(get(one, "call"))), args, String::from(text_of(get(one, "refused")))));
    }
    out
}

/// Whether every one of these answers is a refusal with its words. Else the first that isn't.
pub fn all_refused(tries: &[(String, Json, String)], answers: &[(String, bool)]) -> Result<(), String> {
    for (k, (tool, _, words)) in tries.iter().enumerate() {
        let (said, refused) = &answers[k];
        if !*refused || !said.contains(words.as_str()) {
            return Err(format!("{}: {}", tool, said));
        }
    }
    Ok(())
}

/// The board a log opens as, as `describe` gives it, or why it doesn't open.
fn opened(log: &str) -> String {
    match replay(log) {
        Ok(Some(design)) => drawing::api::describe(&design),
        Ok(None) => String::from("no board"),
        Err(fault) => fault,
    }
}

/// 4-server.json, in process, as the server's own session and protocol see it: the log opens as the same board, a log
/// with mains moved by hand doesn't open, refused calls add nothing to the log, and text that isn't a request gets an
/// error, or nothing, and leaves the server answering.
pub fn server_in_process(text: &str, example: &[(String, Json)], c: &mut Checks) {
    let all = parsed(text);
    let logs = get(&all, "logs");
    let mut server = held(&format!("{}.jsonl", text_of(get(logs, "log"))));
    calls(&mut server, &empty(), text_of(get(logs, "calls")), None, example, c);
    let whole = c.taken("describe", server.call("describe", &empty()));
    c.check(text_of(get(logs, "same")), opened(&server.session.log.concat()) == whole, "");
    let moved = get(logs, "moved");
    let lines = changed_by_hand(&server.session.log, text_of(get(moved, "tool")), get(moved, "set"));
    let mut text = lines.join("\n");
    text.push('\n');
    // The server stops with status 1 when its log doesn't open.
    let (status, said) = match replay(&text) {
        Ok(_) => (0, String::from("it opened")),
        Err(fault) => (1, fault),
    };
    let wanted = crate::number::of(get(moved, "status")).micro / crate::number::MM;
    c.check(text_of(get(moved, "try")), status == wanted, &said);

    // Refused calls, and then the log: the lines it had, and the board they make.
    let refused = get(&all, "refused");
    let mut server = held(&format!("{}.jsonl", text_of(get(refused, "log"))));
    calls(&mut server, &empty(), text_of(get(refused, "calls")), None, example, c);
    let before = c.taken("describe", server.call("describe", &empty()));
    let logged = server.session.log.clone();
    let tries = refused_tries(refused);
    let mut answers = Vec::new();
    for (tool, args, _) in &tries {
        answers.push(server.call(tool, args));
    }
    let each = all_refused(&tries, &answers);
    c.check(text_of(get(refused, "each")), each.is_ok(), &format!("{:?}", each));
    c.check(text_of(get(refused, "unlogged")), server.session.log == logged, &server.session.log.concat());
    c.check(text_of(get(refused, "same")), opened(&server.session.log.concat()) == before, "");

    // Text that isn't a request, through the server's own reading of a line.
    let texts = get(&all, "texts");
    let mut session = drawing_server::held(&format!("{}.jsonl", text_of(get(texts, "log"))));
    let mut quiet = true;
    let opening = [
        r#"{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}"#,
        r#"{"jsonrpc": "2.0", "method": "notifications/initialized"}"#,
    ];
    for (k, line) in opening.iter().enumerate() {
        let out = protocol::respond(&mut session, line);
        quiet = quiet && out.is_some() == (k == 0);
    }
    for line in list_of(get(texts, "lines")) {
        let bad = bad_text(line);
        let out = protocol::respond(&mut session, &format!("{}\n", bad));
        if list_of(get(texts, "silent")).iter().any(|s| text_of(s) == bad) {
            quiet = quiet && out.is_none();
            continue;
        }
        let first: String = bad.chars().take(12).collect();
        let shown = match &out {
            Some(shown) => shown.clone(),
            None => String::from("nothing"),
        };
        let error = match &out {
            Some(line) => matches!(parse(line), Ok(answer) if answer.get("error").is_some()),
            None => false,
        };
        c.check(&format!("bad text {}", pyjson::repr_text(&first)), error, &shown);
    }
    let pong = match protocol::respond(&mut session, r#"{"jsonrpc": "2.0", "id": 2, "method": "ping", "params": {}}"#) {
        Some(line) => parsed(&line),
        None => Json::Null,
    };
    let good = matches!(pong.get("id"), Some(Json::Number(id)) if id == "2")
        && matches!(pong.get("result"), Some(Json::Object(fields)) if fields.is_empty());
    c.check(text_of(get(texts, "then")), good && quiet, "");
}
