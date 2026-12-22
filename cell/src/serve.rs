//! The ordering interface as tools of the Model Context Protocol: one line of JSON-RPC in, at most one line out. The log
//! keeps every accepted call that changed the market, and opening it replays them.

use crate::market::{changes, Market};
use place::value::{b, i, obj, parse, s, Value};

pub const INSTRUCTIONS: &str = "A simulated market for one kit of parts. Ask for each item in the state it must arrive in. Nothing here reaches a real seller, and no money moves. Order: catalogue, quote, order (it needs the name of the person who approved the total, and a ceiling), advance (days pass only when you say so), status, receive, and replace for what came wrong.";

/// The tools, as `tools/list` gives them.
pub fn tools() -> Value {
    let tool = |name: &str, about: &str, fields: Vec<(&str, &str, &str)>, need: Vec<&str>| -> Value {
        let mut props = Vec::new();
        for (key, kind, what) in fields {
            props.push((key, obj(vec![("type", s(kind)), ("description", s(what))])));
        }
        let mut must = Vec::new();
        for n in need {
            must.push(s(n));
        }
        obj(vec![("name", s(name)), ("description", s(about)),
            ("inputSchema", obj(vec![("type", s("object")), ("properties", obj(props)), ("required", Value::List(must))]))])
    };
    Value::List(vec![
        tool("catalogue", "What is offered: each item in each state it can arrive in, its seller, the least count and the days.", vec![("item", "string", "only this item")], vec![]),
        tool("quote", "Prices and days for a list of lines. It holds for 7 days.", vec![("lines", "array", "a list of {item, state, count}"), ("need_by_day", "integer", "the day that the kit has to be complete")], vec!["lines"]),
        tool("order", "Places a simulated order on a quote.", vec![("quote", "string", "the quote's id"), ("approved_by", "string", "the person who said yes to this total"), ("ceiling_cents", "integer", "the most that this person allowed, in US cents")], vec!["quote", "approved_by", "ceiling_cents"]),
        tool("status", "Where each parcel is, and any delay that its seller knows of.", vec![("order", "string", "the order's id")], vec!["order"]),
        tool("advance", "Lets days pass.", vec![("days", "integer", "from 1 to 365")], vec!["days"]),
        tool("receive", "Opens the parcels that have arrived, and says what came beside what was ordered.", vec![("order", "string", "the order's id")], vec!["order"]),
        tool("replace", "Has a seller make good what came short or in the wrong state.", vec![("order", "string", "the order's id"), ("item", "string", "the item")], vec!["order", "item"]),
    ])
}

/// Replays a log into a fresh market. A line that the market refuses is a log that was changed by hand.
pub fn replay(market: &mut Market, log: &str) -> Result<usize, String> {
    let mut n = 0;
    for line in log.lines() {
        if line.trim().len() == 0 {
            continue;
        }
        n += 1;
        let row = parse(line)?;
        if let Err(e) = market.call(row.at("tool").text(), row.at("args")) {
            return Err(format!("line {} of the log is refused: {}", n, e));
        }
    }
    Ok(n)
}

/// One call: what to say, whether it is a refusal, and the line that the log gains.
pub fn said(market: &mut Market, tool: &str, args: &Value) -> (String, bool, Option<String>) {
    match market.call(tool, args) {
        Ok(v) => {
            let line = if changes(tool) {
                Some(format!("{}\n", obj(vec![("tool", s(tool)), ("args", args.clone())]).dumps(false, false)))
            } else {
                None
            };
            (v.dumps(true, false), false, line)
        }
        Err(e) => (format!("Refused: {}", e), true, None),
    }
}

/// Answers one message: the line to write back, if any, and the line that the log gains, if any.
pub fn respond(market: &mut Market, line: &str) -> (Option<String>, Option<String>) {
    if line.trim().len() == 0 {
        return (None, None);
    }
    let error = |id: Value, code: i64, text: &str| -> Option<String> {
        Some(format!("{}\n", obj(vec![("jsonrpc", s("2.0")), ("id", id), ("error", obj(vec![("code", i(code)), ("message", s(text))]))]).dumps(false, false)))
    };
    let message = match parse(line.trim()) {
        Ok(v) => v,
        Err(e) => return (error(Value::Null, -32700, &e), None),
    };
    let id = match message.get("id") {
        Some(id) => id.clone(),
        None => return (None, None),
    };
    let none = obj(Vec::new());
    let params = match message.get("params") {
        Some(p) => p.clone(),
        None => none.clone(),
    };
    let method = match message.get("method") {
        Some(Value::Str(m)) => m.clone(),
        _ => return (error(id, -32600, "no method"), None),
    };
    let mut kept = None;
    let result = match method.as_str() {
        "initialize" => {
            let version = match params.get("protocolVersion") {
                Some(Value::Str(v)) => v.clone(),
                _ => String::from("2025-06-18"),
            };
            obj(vec![("protocolVersion", s(&version)), ("capabilities", obj(vec![("tools", none)])),
                ("serverInfo", obj(vec![("name", s("kit-market")), ("version", s("0.1.0"))])), ("instructions", s(INSTRUCTIONS))])
        }
        "ping" => none,
        "tools/list" => obj(vec![("tools", tools())]),
        "tools/call" => {
            let name = match params.get("name") {
                Some(Value::Str(n)) => n.clone(),
                _ => return (error(id, -32602, "no tool named"), None),
            };
            let args = match params.get("arguments") {
                Some(a) => a.clone(),
                None => none,
            };
            let (words, refused, line) = said(market, &name, &args);
            kept = line;
            obj(vec![("content", Value::List(vec![obj(vec![("type", s("text")), ("text", s(&words))])])), ("isError", b(refused))])
        }
        _ => return (error(id, -32601, "no such method"), None),
    };
    (Some(format!("{}\n", obj(vec![("jsonrpc", s("2.0")), ("id", id), ("result", result)]).dumps(false, false))), kept)
}
