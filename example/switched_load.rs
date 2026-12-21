//! Draws the example board through the MCP server, one call at a time, as an agent would.
//!
//! It switches one 120 V, 15 A outlet with a relay. It is a test example for the tool, and not a product: nobody has
//! reviewed the circuit, and no board is to be ordered from it.
//!
//!     bazel build //server //example:switched_load
//!     bazel-bin/example/switched_load bazel-bin/server/server OUTPUT.jsonl
//!
//! The calls are `server_tests/given/example.json`, the example of record, which the server's tests make too. After them
//! it asks for `check`, `view` and `release`, and prints each answer as `TOOL: ANSWER`. The release writes the picture and
//! the KiCad files beside OUTPUT. Under `bazel test //example:switched_load_test`, OUTPUT is
//! `$TEST_TMPDIR/switched-load.jsonl`, and the test passes when every call is taken.
//!
//! It speaks to the server as tests/client.py does, through //server_tests:pipe_client: the same requests, byte for byte.
//! That client gives the server all of its input at once and reads the answers when it has ended, where client.py waited
//! for each answer. So when a call is refused, the server has had the calls after it as well. The example prints the
//! answers before it, then the refusal as client.py raised it, and ends with 1. The example of record has no refused call.
//! It took over from example/switched_load.py on 21 December 2026 (BENCH-IN-RATTLE.md).

use json::Json;
use pipe_client::{call_request, opening, start};
use std::fs;
use std::process::exit;

/// Ends as Python ended on an uncaught exception: its last line on standard error, and the code 1.
fn fail(said: &str) -> ! {
    eprintln!("{}", said);
    exit(1)
}

/// The example's calls: each line of given/example.json is a tool's name and its arguments.
fn calls() -> Vec<(String, Json)> {
    let all = match json::parse(tries_data::example()) {
        Ok(all) => all,
        Err(fault) => fail(&format!("given/example.json is not JSON: {}", fault)),
    };
    let mut out = Vec::new();
    if let Json::List(items) = &all {
        for item in items {
            match item {
                Json::List(pair) if pair.len() == 2 => match &pair[0] {
                    Json::Text(tool) => out.push((tool.clone(), pair[1].clone())),
                    _ => fail("given/example.json: a call's first item is not a tool's name"),
                },
                _ => fail("given/example.json: a call is not a tool's name and its arguments"),
            }
        }
    } else {
        fail("given/example.json is not a list of calls");
    }
    out
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    let log = match words.len() {
        3 => words[2].clone(),
        2 => match std::env::var("TEST_TMPDIR") {
            Ok(folder) => format!("{}/switched-load.jsonl", folder),
            Err(_) => {
                eprintln!("usage: switched_load SERVER OUTPUT.jsonl");
                exit(2)
            }
        },
        _ => {
            eprintln!("usage: switched_load SERVER OUTPUT.jsonl");
            exit(2)
        }
    };
    let _ = fs::remove_file(&log);
    let mut made = calls();
    for tool in &["check", "view", "release"] {
        made.push((String::from(*tool), Json::Object(Vec::new())));
    }
    let mut input = opening();
    for (k, (tool, args)) in made.iter().enumerate() {
        input.push_str(&call_request(k + 2, tool, args));
    }
    let ended = match start(&words[1], &log, &input) {
        Ok(ended) => ended,
        Err(why) => fail(&format!("RuntimeError: {}", why)),
    };
    // The first answer is initialize's; then one for each call, in order.
    for k in 0..made.len() + 1 {
        let answer = match ended.answers.get(k) {
            Some(answer) => answer,
            None => fail(&format!("RuntimeError: the server stopped with status {}", ended.status)),
        };
        let id = match answer.get("id") {
            Some(Json::Number(id)) => id.clone(),
            _ => String::new(),
        };
        if id != format!("{}", k + 1) {
            fail(&format!("AssertionError: the answer to request {} has the id {:?}", k + 1, id));
        }
        if let Some(error) = answer.get("error") {
            let message = match error.get("message") {
                Some(Json::Text(message)) => message.clone(),
                _ => String::new(),
            };
            fail(&format!("RuntimeError: {}", message));
        }
        if k == 0 {
            continue;
        }
        let result = match answer.get("result") {
            Some(result) => result,
            None => fail(&format!("KeyError: 'result', in the answer to request {}", k + 1)),
        };
        let said = match result.get("content") {
            Some(Json::List(content)) if !content.is_empty() => match content[0].get("text") {
                Some(Json::Text(said)) => said.clone(),
                _ => fail(&format!("KeyError: 'text', in the answer to request {}", k + 1)),
            },
            _ => fail(&format!("KeyError: 'content', in the answer to request {}", k + 1)),
        };
        if let Some(Json::Bool(true)) = result.get("isError") {
            fail(&format!("client.Refused: {}", said));
        }
        println!("{}: {}", made[k - 1].0, said);
    }
}
