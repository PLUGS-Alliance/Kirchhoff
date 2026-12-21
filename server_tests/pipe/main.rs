//! The built drawing server, over its pipe, as tests/client.py speaks to it: every refusal try (tries/refusals/), and a
//! handful of the score sets' boards, whose verdicts have to be the same as the in-process tests give.
//!
//!     pipe SERVER [FOLDER]
//!
//! FOLDER holds the logs, and is `$TEST_TMPDIR` under `bazel test`. With `PIPE_REQUESTS=FILE`, each request is also
//! written to FILE as tests/client.py writes it (`json.dumps`, with Python's spaces and `\u` escapes), after a line
//! `=== LOG` for each server started, so the comparison can hold the two side by side.
//!
//! The requests and the server's start are `pipe_client`'s (pipe/client.rs), which gives the server all its input at
//! once and reads its answers when it ends, where client.py waits for each answer. No try's request depends on an
//! answer, so each session is made twice: once to record its requests, which are then sent to one server, and once more
//! to check each answer in order, as refusals.py checks it.

use drawing_server::dispatch::replay;
use json::Json;
use pipe_client::{call_request, initialize, opening, request, Ended};
use server_tests::score::{self, Case};
use server_tests::tries::{self, calls, changed_by_hand, empty, get, list_of, text_of, Checks, Server};
use std::fs;

struct Pipe {
    server: String,
    folder: String,
    requests: Option<String>,
}

impl Pipe {
    fn path(&self, log: &str) -> String {
        format!("{}/{}.jsonl", self.folder, log)
    }

    /// Starts the server on this log with all of this input, and waits for it to end.
    fn run(&self, log: &str, input: &str) -> Ended {
        if let Some(file) = &self.requests {
            let mut all = fs::read_to_string(file).unwrap_or_default();
            all.push_str(&format!("=== {}.jsonl\n", log));
            all.push_str(input);
            fs::write(file, all).expect("the requests' file");
        }
        match pipe_client::start(&self.server, &self.path(log), input) {
            Ok(ended) => ended,
            Err(why) => panic!("FAIL {}", why),
        }
    }

    /// A session of tool calls on a new log: initialize, then each call, as client.py makes them. Each answer is the
    /// call's text and whether it was refused, with its id checked as client.py checks it.
    fn session(&self, log: &str, made: &[(String, Json)]) -> Vec<(String, bool)> {
        let _ = fs::remove_file(self.path(log));
        self.again(log, made)
    }

    /// The same, on the log as it is: the server opens it first.
    fn again(&self, log: &str, made: &[(String, Json)]) -> Vec<(String, bool)> {
        let mut input = opening();
        for (k, (tool, args)) in made.iter().enumerate() {
            input.push_str(&call_request(k + 2, tool, args));
        }
        let ended = self.run(log, &input);
        assert!(ended.answers.len() == made.len() + 1, "FAIL {}: {} answers to {} requests", log, ended.answers.len(), made.len() + 1);
        let mut out = Vec::new();
        for (k, answer) in ended.answers.iter().enumerate() {
            let id = match answer.get("id") {
                Some(Json::Number(id)) => id.clone(),
                _ => panic!("FAIL {}: an answer with no id", log),
            };
            assert!(id == format!("{}", k + 1), "FAIL {}: answer {} has id {}", log, k + 1, id);
            if let Some(error) = answer.get("error") {
                panic!("FAIL {}: {}", log, text_of(get(error, "message")));
            }
            if k == 0 {
                continue;
            }
            let result = get(answer, "result");
            let said = text_of(get(&list_of(get(result, "content"))[0], "text"));
            let refused = matches!(result.get("isError"), Some(Json::Bool(true)));
            out.push((String::from(said), refused));
        }
        out
    }
}

/// The first pass: records each call, and answers nothing.
struct Recorder {
    made: Vec<(String, Json)>,
}

impl Server for Recorder {
    fn call(&mut self, tool: &str, args: &Json) -> (String, bool) {
        self.made.push((String::from(tool), args.clone()));
        (String::new(), false)
    }

    fn wrote(&self, _ending: &str) -> bool {
        false
    }
}

/// The second pass: the server's answers, in order.
struct Answers<'a> {
    pipe: &'a Pipe,
    log: String,
    made: Vec<(String, Json)>,
    answers: Vec<(String, bool)>,
    next: usize,
}

impl<'a> Server for Answers<'a> {
    fn call(&mut self, tool: &str, _args: &Json) -> (String, bool) {
        assert!(self.made[self.next].0 == tool, "FAIL {}: the second pass made other calls", self.log);
        self.next += 1;
        self.answers[self.next - 1].clone()
    }

    /// Whether the file is there now, at the session's end. It stands for what was there when refusals.py looked, as
    /// long as no later call was a release, which `refusals` checks.
    fn wrote(&self, ending: &str) -> bool {
        for (tool, _) in &self.made[self.next..] {
            assert!(tool != "release", "FAIL {}: a release after the check of what was written", self.log);
        }
        fs::metadata(format!("{}/{}{}", self.pipe.folder, self.log, ending)).is_ok()
    }
}

/// refusals.py's sessions from one file, over the pipe.
fn refusals(pipe: &Pipe, text: &str, example: &[(String, Json)], c: &mut Checks) {
    let tries = tries::tries(text);
    for (log, steps) in &tries.sessions {
        let mut recorder = Recorder { made: Vec::new() };
        let mut quiet = Checks::new(false, false);
        tries::session(&mut recorder, steps, &tries.boards, example, &mut quiet);
        let answers = pipe.session(log, &recorder.made);
        let mut server = Answers { pipe, log: log.clone(), made: recorder.made, answers, next: 0 };
        tries::session(&mut server, steps, &tries.boards, example, c);
        assert!(server.next == server.made.len(), "FAIL {}: calls left over", log);
    }
}

/// 4-server.json, over the pipe: the log opens as the same board, a log with mains moved by hand stops the server with
/// status 1, refused calls leave the log's bytes as they were, and text that isn't a request gets an error, or nothing,
/// and leaves the server answering.
fn server_only(pipe: &Pipe, text: &str, example: &[(String, Json)], c: &mut Checks) {
    let all = tries::parsed(text);
    let logs = get(&all, "logs");
    let log = text_of(get(logs, "log"));
    let mut made = Vec::new();
    {
        let mut recorder = Recorder { made: Vec::new() };
        calls(&mut recorder, &empty(), text_of(get(logs, "calls")), None, example, &Checks::new(false, false));
        made.extend(recorder.made);
    }
    made.push((String::from("describe"), empty()));
    let answers = pipe.session(log, &made);
    for (k, (said, refused)) in answers.iter().enumerate() {
        assert!(!refused, "FAIL {} was refused: {}", made[k].0, said);
    }
    let whole = answers[answers.len() - 1].0.clone();
    // Opened again: not removed first.
    let mut input = opening();
    input.push_str(&call_request(2, "describe", &empty()));
    let again = pipe.run(log, &input);
    let said = text_of(get(&list_of(get(get(&again.answers[1], "result"), "content"))[0], "text"));
    c.check(text_of(get(logs, "same")), said == whole, "");

    let moved = get(logs, "moved");
    let path = pipe.path(log);
    let lines: Vec<String> = fs::read_to_string(&path).expect("the log").lines().map(String::from).collect();
    let changed = changed_by_hand(&lines, text_of(get(moved, "tool")), get(moved, "set"));
    let mut text = changed.join("\n");
    text.push('\n');
    fs::write(&path, &text).expect("the log");
    // client.py stops at the first answer that doesn't come, before its notification.
    let ended = pipe.run(log, &initialize());
    let wanted = server_tests::number::of(get(moved, "status")).micro / server_tests::number::MM;
    c.check(text_of(get(moved, "try")), ended.status as i64 == wanted && ended.answers.is_empty(), &format!("status {}", ended.status));
    // The server's own replay and this crate's agree on that log.
    assert!(replay(&text).is_err(), "FAIL the moved log opens in process");

    // Refused calls, made by a server opened again on a log: the log keeps its bytes, and opens as the board it was.
    let refused = get(&all, "refused");
    let log = text_of(get(refused, "log"));
    let mut made = Vec::new();
    {
        let mut recorder = Recorder { made: Vec::new() };
        calls(&mut recorder, &empty(), text_of(get(refused, "calls")), None, example, &Checks::new(false, false));
        made.extend(recorder.made);
    }
    made.push((String::from("describe"), empty()));
    let answers = pipe.session(log, &made);
    for (k, (said, refused)) in answers.iter().enumerate() {
        assert!(!refused, "FAIL {} was refused: {}", made[k].0, said);
    }
    let before = answers[answers.len() - 1].0.clone();
    let logged = fs::read_to_string(pipe.path(log)).expect("the log");
    let tries_made = tries::refused_tries(refused);
    let made: Vec<(String, Json)> = tries_made.iter().map(|(tool, args, _)| (tool.clone(), args.clone())).collect();
    let answers = pipe.again(log, &made);
    let each = tries::all_refused(&tries_made, &answers);
    c.check(text_of(get(refused, "each")), each.is_ok(), &format!("{:?}", each));
    let now = fs::read_to_string(pipe.path(log)).expect("the log");
    c.check(text_of(get(refused, "unlogged")), now == logged, &now);
    let mut input = opening();
    input.push_str(&call_request(2, "describe", &empty()));
    let again = pipe.run(log, &input);
    let same = match again.answers.get(1) {
        Some(answer) => text_of(get(&list_of(get(get(answer, "result"), "content"))[0], "text")) == before,
        None => false,
    };
    c.check(text_of(get(refused, "same")), same, &format!("status {}", again.status));

    let texts = get(&all, "texts");
    let log = text_of(get(texts, "log"));
    let _ = fs::remove_file(pipe.path(log));
    let mut input = opening();
    let mut sent = Vec::new();
    for line in list_of(get(texts, "lines")) {
        let bad = tries::bad_text(line);
        input.push_str(&bad);
        input.push('\n');
        let silent = list_of(get(texts, "silent")).iter().any(|s| text_of(s) == bad);
        sent.push((bad, silent));
    }
    input.push_str(&request(2, "ping", empty()));
    let ended = pipe.run(log, &input);
    let mut at = 1;
    for (bad, silent) in &sent {
        if *silent {
            continue;
        }
        let first: String = bad.chars().take(12).collect();
        let answer = &ended.answers[at];
        at += 1;
        let mut shown = String::new();
        answer.write(&mut shown);
        c.check(&format!("bad text {}", pyjson::repr_text(&first)), answer.get("error").is_some(), &shown);
    }
    let pong = &ended.answers[at];
    let good = matches!(pong.get("id"), Some(Json::Number(id)) if id == "2")
        && matches!(pong.get("result"), Some(Json::Object(fields)) if fields.is_empty());
    c.check(text_of(get(texts, "then")), good && ended.answers.len() == at + 1, "");
}

/// A handful of score.py's boards: from each set its first good and first bad board, and every board whose false
/// alarm is known. Each verdict over the pipe has to be the verdict in process, and score.py's label.
fn boards(pipe: &Pipe, example: &[(String, Json)], c: &mut Checks) {
    let facts = score::facts();
    let sets: [(&str, Vec<Case>); 4] = [
        ("limits", score::limits(&facts)),
        ("shapes", score::shapes()),
        ("boards", score::boards(&facts, example)),
        ("nudged", score::nudged(example)),
    ];
    for (title, cases) in &sets {
        let first_good = cases.iter().position(|case| case.good);
        let first_bad = cases.iter().position(|case| !case.good);
        for (k, case) in cases.iter().enumerate() {
            let known = case.name.starts_with("[known]");
            if !(Some(k) == first_good || Some(k) == first_bad || known) {
                continue;
            }
            let mut made = case.edits.clone();
            made.push((case.last.clone(), empty()));
            let answers = pipe.session("board", &made);
            let mut why = None;
            for (said, refused) in &answers {
                if *refused {
                    why = Some(said.clone());
                    break;
                }
            }
            if why.is_none() {
                let said = &answers[answers.len() - 1].0;
                if case.last != "describe" && !said.contains("Every check passes") {
                    why = Some(said.clone());
                }
            }
            let here = score::verdict(case);
            c.check(&format!("pipe and process agree: {}: {}", title, case.name), why == here, &format!("{:?} and {:?}", why, here));
            c.check(&format!("labelled as recorded: {}: {}", title, case.name), why.is_none() == case.good || known, "");
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 2 {
        eprintln!("usage: pipe SERVER [FOLDER]");
        std::process::exit(2);
    }
    let folder = match arguments.get(2) {
        Some(folder) => folder.clone(),
        None => match std::env::var("TEST_TMPDIR") {
            Ok(folder) => folder,
            Err(_) => {
                eprintln!("usage: pipe SERVER [FOLDER], or set TEST_TMPDIR");
                std::process::exit(2);
            }
        },
    };
    let requests = std::env::var("PIPE_REQUESTS").ok();
    if let Some(file) = &requests {
        fs::write(file, "").expect("the requests' file");
    }
    let pipe = Pipe { server: arguments[1].clone(), folder, requests };
    let example = tries::example();
    let mut c = Checks::new(true, true);
    let files = tries_data::refusals();
    for text in &files[..3] {
        refusals(&pipe, text, &example, &mut c);
    }
    server_only(&pipe, files[3], &example, &mut c);
    println!("{} checks passed", c.passed);
    let refusal_checks = c.passed;
    boards(&pipe, &example, &mut c);
    println!("{} boards' checks passed over the pipe", c.passed - refusal_checks);
}
