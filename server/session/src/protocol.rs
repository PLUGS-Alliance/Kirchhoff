//! The MCP messages: one line of JSON-RPC in, and at most one line out. The server reads and writes the lines; the
//! tests can give them here too.

use crate::session::{call, Refusal, Session};
use drawing::tools;
use json::{object, parse, text, Json};

fn reply(id: &Json, result: Json) -> Json {
    object(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("result", result)])
}

fn refuse(id: &Json, code: &str, message: &str) -> Json {
    let error = object(vec![("code", Json::Number(String::from(code))), ("message", text(message))]);
    object(vec![("jsonrpc", text("2.0")), ("id", id.clone()), ("error", error)])
}

/// What the server says to one tool call, and whether that is a refusal. A refusal's text starts "Refused: ".
pub fn said(session: &mut Session, tool: &str, args: &Json) -> (String, bool) {
    match call(session, tool, args) {
        Ok(said) => (said, false),
        Err(Refusal::Rules(fault)) => (format!("Refused: {}", fault), true),
        Err(Refusal::Disk(fault)) => (format!("Refused: {}", fault), true),
    }
}

/// Answers one message, or nothing if it is a notification.
pub fn answer(session: &mut Session, message: &Json) -> Option<Json> {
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
            let (words, failed) = said(session, &name, &args);
            let content = object(vec![("type", text("text")), ("text", Json::Text(words))]);
            reply(id, object(vec![("content", Json::List(vec![content])), ("isError", Json::Bool(failed))]))
        }
        _ => refuse(id, "-32601", "no such method"),
    })
}

/// One line of input: the line to write back, with its newline, or nothing for a notification or a blank line.
pub fn respond(session: &mut Session, line: &str) -> Option<String> {
    let line = line.trim();
    if line.len() == 0 {
        return None;
    }
    let response = match parse(line) {
        Ok(message) => answer(session, &message),
        Err(fault) => Some(refuse(&Json::Null, "-32700", &fault)),
    };
    match response {
        Some(response) => {
            let mut out = String::new();
            response.write(&mut out);
            out.push('\n');
            Some(out)
        }
        None => None,
    }
}
