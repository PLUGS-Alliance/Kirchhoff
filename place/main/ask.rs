//! Asking a model for one stage's task, once, and keeping its answer: what `python3 stages/sNN_name.py --ask MODEL` did
//! through `stages/bench_device.py` before the stages' Python was retired. The next run of the stages grades the kept
//! answer beside the scripted players, and says `earlier_prompt` if the stage's prompt has changed since.
//!
//! One turn, as `bench/ask.py` and //ask take it: `claude -p --model MODEL --output-format json --tools ''
//! --setting-sources '' --strict-mcp-config --system-prompt SYSTEM`, the prompt on its standard input, started in
//! `$BENCH_DESK` or in a new empty folder. `$BENCH_CLAUDE` names another program for `claude`, as for //ask, so that a
//! stand-in can answer in a test and no model is called.

use place::common::{Context, Stage};
use pyjson::Value;

/// The arguments of one turn, after the program's name: no tools, no settings, no MCP servers.
pub fn command(model: &str, system: &str) -> Vec<String> {
    let mut words = Vec::new();
    for word in ["-p", "--model", model, "--output-format", "json", "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--system-prompt", system] {
        words.push(String::from(word));
    }
    words
}

fn seconds() -> f64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_secs_f64(),
        Err(_) => 0.0,
    }
}

/// `text[a:b]` by characters, as Python slices it: a negative bound counts from the end, and bounds are clamped.
fn slice(chars: &[char], start: i64, stop: i64) -> String {
    let n = chars.len() as i64;
    let clamp = |at: i64| -> i64 {
        let at = if at < 0 { at + n } else { at };
        if at < 0 {
            0
        } else if at > n {
            n
        } else {
            at
        }
    };
    let (a, b) = (clamp(start), clamp(stop));
    let mut out = String::new();
    let mut k = a;
    while k < b {
        out.push(chars[k as usize]);
        k += 1;
    }
    out
}

/// The answer's object: the text from its first `{` to its last `}`, read as JSON, or a stand-in that says why not.
fn answer_in(text: &str) -> Value {
    let chars: Vec<char> = text.chars().collect();
    let mut start: i64 = -1;
    let mut end: i64 = -1;
    for (k, c) in chars.iter().enumerate() {
        if *c == '{' && start < 0 {
            start = k as i64;
        }
        if *c == '}' {
            end = k as i64;
        }
    }
    match pyjson::loads(&slice(&chars, start, end + 1)) {
        Ok(answer) => answer,
        Err(why) => pyjson::object(vec![("no JSON", pyjson::text(&why.text())), ("text", pyjson::text(&pyjson::text::first_chars(text, 2000)))]),
    }
}

/// `time.strftime('%Y-%m-%d %H:%M')` on the local clock.
fn asked() -> String {
    let (now, _) = clock::now();
    let offset = clock::zone::offset_at(&clock::zone::local_zone(), now);
    let iso = clock::iso::write(now, offset);
    format!("{} {}", &iso[..10], &iso[11..16])
}

/// A new empty folder for the model's program to start in, as Python's `tempfile.TemporaryDirectory` gives one.
fn empty_folder() -> Result<String, String> {
    let base = std::env::temp_dir();
    let Some(base) = base.to_str() else {
        return Err(String::from("the folder for temporary files is not UTF-8"));
    };
    let mut tries = 0;
    while tries < 100 {
        let at = format!("{}/stages-desk-{}-{}", base.trim_end_matches('/'), std::os::linux::getpid(), (seconds() * 1e6) as u64 + tries);
        if std::fs::create_dir(&at).is_ok() {
            return Ok(at);
        }
        tries += 1;
    }
    Err(format!("no new folder could be made in {}", base))
}

/// One turn with the model, as `stages/bench_device.py`'s `ask` took it: the kept record, `model`, `answer`, `usd`,
/// `seconds`, `output_tokens` and `asked`, in that order.
fn turn(model: &str, system: &str, prompt: &str) -> Result<Value, String> {
    let program = match std::env::var("BENCH_CLAUDE") {
        Ok(named) if !named.is_empty() => named,
        _ => String::from("claude"),
    };
    let words = command(model, system);
    let mut arguments: Vec<&str> = Vec::new();
    for word in &words {
        arguments.push(word);
    }
    let began = seconds();
    let (desk, made) = match std::env::var("BENCH_DESK") {
        Ok(named) if !named.is_empty() => (named, false),
        _ => (empty_folder()?, true),
    };
    let done = run::run(&program, &arguments, Some(&desk), Some(prompt.as_bytes()));
    if made {
        let _ = std::fs::remove_dir_all(&desk);
    }
    let done = done?;
    let stdout = pyjson::text::universal(&String::from_utf8_lossy(&done.stdout));
    let said = match pyjson::loads(&stdout) {
        Ok(said) => said,
        Err(_) => {
            let stderr = pyjson::text::universal(&String::from_utf8_lossy(&done.stderr));
            let shown = if stderr.is_empty() { stdout } else { stderr };
            return Err(format!("{} gave no answer: {}", model, pyjson::text::first_chars(&shown, 500)));
        }
    };
    let text = match said.get("result") {
        Some(Value::Text(text)) => text.clone(),
        _ => String::new(),
    };
    let usd = match said.get("total_cost_usd") {
        Some(v) => v.clone(),
        None => Value::Null,
    };
    let tokens = match said.get("usage") {
        Some(usage) if usage.truthy() => match usage.get("output_tokens") {
            Some(v) => v.clone(),
            None => Value::Null,
        },
        _ => Value::Null,
    };
    Ok(pyjson::object(vec![
        ("model", pyjson::text(model)),
        ("answer", answer_in(&text)),
        ("usd", usd),
        ("seconds", Value::Float(pyjson::round_float(seconds() - began, 1))),
        ("output_tokens", tokens),
        ("asked", pyjson::text(&asked())),
    ]))
}

/// Asks `model` the stage's prompt once, keeps the answer in `NN-name/answers/MODEL.json` in the class's `results.stages`
/// (where a run of the stages reads it), and says what it cost. `Err` says why nothing was kept.
pub fn ask_and_keep(ctx: &Context, stage: &Stage, model: &str, system: &str, prompt: &str) -> Result<String, String> {
    let mut kept = turn(model, system, prompt)?;
    kept.put("prompt_sha256", pyjson::text(&lifecycle::device::prompt_sha(prompt)));
    let folder = lifecycle::device::answers(ctx, stage.n, &stage.name);
    let whole = format!("{}/{}", ctx.root.trim_end_matches('/'), folder);
    if let Err(why) = std::fs::create_dir_all(&whole) {
        return Err(format!("{}: {}", folder, why));
    }
    let path = format!("{}/{}.json", folder, model);
    if let Err(why) = std::fs::write(format!("{}/{}.json", whole, model), pyjson::dumps_indent(&kept, 1)) {
        return Err(format!("{}: {}", path, why));
    }
    let usd = match kept.get("usd") {
        Some(v) if v.truthy() => match pyjson::number(v) {
            Some(n) => n.float(),
            None => 0.0,
        },
        _ => 0.0,
    };
    let took = match kept.get("seconds") {
        Some(v) => pyjson::str_of(v),
        None => String::new(),
    };
    Ok(format!("{}: US${}, {} s, kept in {}", model, pyjson::fixed(usd, 3), took, path))
}
