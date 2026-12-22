//! Counts on the text of a program, in Rust, Rattle or C. It reads words and marks, not the language's grammar.
//!
//! Left out before anything is counted: comments, blank lines, items under `#[cfg(test)]`, the contracts of a proved
//! file (`requires`, `ensures`, `invariant`, `decreases` and their braces) and `macro_rules!` definitions, since none
//! of them runs on the chip.

use pyjson::Value;

use crate::Reading;

#[derive(Clone, PartialEq)]
enum Kind {
    Word,
    /// A number, a text or a character.
    Fixed,
    Mark,
}

#[derive(Clone)]
struct Token {
    kind: Kind,
    text: String,
    line: usize,
}

/// What a text came to.
#[derive(Clone)]
pub struct Counts {
    pub lines: usize,
    pub functions: usize,
    pub longest: usize,
    pub longest_name: String,
    pub branches: usize,
    pub nesting: usize,
    pub states: usize,
    pub statics: usize,
}

const PAIRS: [&str; 12] = ["&&", "||", "=>", "->", "::", "==", "!=", "<=", ">=", "<<", ">>", ".."];

fn wordy(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokens(text: &str, c_like: bool) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut found: Vec<Token> = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let at = |i: usize| -> char { if i < chars.len() { chars[i] } else { '\0' } };
    while i < chars.len() {
        let c = chars[i];
        if c == '\n' {
            line += 1;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            // Rust's block comments nest; C's don't.
            let mut deep = 1;
            i += 2;
            while i < chars.len() && deep > 0 {
                if at(i) == '*' && at(i + 1) == '/' {
                    deep -= 1;
                    i += 2;
                } else if !c_like && at(i) == '/' && at(i + 1) == '*' {
                    deep += 1;
                    i += 2;
                } else {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if c == '#' && c_like {
            // A line for the preprocessor counts as a line, and its words don't.
            found.push(Token { kind: Kind::Mark, text: String::from("#"), line });
            while i < chars.len() && chars[i] != '\n' {
                if chars[i] == '\\' && at(i + 1) == '\n' {
                    line += 1;
                    i += 1;
                }
                i += 1;
            }
        } else if c == '"' || (c == '\'' && (at(i + 1) == '\\' || at(i + 2) == '\'')) {
            found.push(Token { kind: Kind::Fixed, text: String::new(), line });
            i += 1;
            while i < chars.len() && chars[i] != c {
                if chars[i] == '\\' {
                    i += 1;
                }
                if at(i) == '\n' {
                    line += 1;
                }
                i += 1;
            }
            i += 1;
        } else if c == '\'' {
            // A lifetime or a label.
            i += 1;
            while i < chars.len() && wordy(chars[i]) {
                i += 1;
            }
        } else if wordy(c) {
            let start = i;
            while i < chars.len() && wordy(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let raw = !c_like && (word == "r" || word == "br") && (at(i) == '"' || (at(i) == '#' && (at(i + 1) == '"' || at(i + 1) == '#')));
            if raw {
                let mut hashes = 0;
                while at(i) == '#' {
                    hashes += 1;
                    i += 1;
                }
                found.push(Token { kind: Kind::Fixed, text: String::new(), line });
                i += 1;
                while i < chars.len() {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    if chars[i] == '"' && (0..hashes).all(|k| at(i + 1 + k) == '#') {
                        break;
                    }
                    i += 1;
                }
                i += 1 + hashes;
            } else {
                let kind = if c.is_ascii_digit() { Kind::Fixed } else { Kind::Word };
                found.push(Token { kind, text: word, line });
            }
        } else {
            let mut pair = String::new();
            pair.push(c);
            pair.push(at(i + 1));
            if PAIRS.contains(&pair.as_str()) {
                found.push(Token { kind: Kind::Mark, text: pair, line });
                i += 2;
            } else {
                found.push(Token { kind: Kind::Mark, text: String::from(c), line });
                i += 1;
            }
        }
    }
    found
}

fn is(all: &Vec<Token>, i: usize, text: &str) -> bool {
    i < all.len() && all[i].kind != Kind::Fixed && all[i].text.as_str() == text
}

/// The place after the group that opens at `i`.
fn past(all: &Vec<Token>, i: usize) -> usize {
    let mut deep = 0;
    let mut i = i;
    while i < all.len() {
        if all[i].kind == Kind::Mark {
            match all[i].text.as_str() {
                "{" | "(" | "[" => deep += 1,
                "}" | ")" | "]" => {
                    deep -= 1;
                    if deep <= 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    i
}

/// Takes out attributes, tests, contracts and macro definitions. An attribute's own lines stay as lines.
fn program(all: Vec<Token>) -> (Vec<Token>, Vec<usize>) {
    let mut kept: Vec<Token> = Vec::new();
    let mut lines = Vec::new();
    let mut i = 0;
    while i < all.len() {
        if is(&all, i, "#") && (is(&all, i + 1, "[") || (is(&all, i + 1, "!") && is(&all, i + 2, "["))) {
            let open = if is(&all, i + 1, "[") { i + 1 } else { i + 2 };
            let end = past(&all, open);
            let test = is(&all, open + 1, "cfg") && is(&all, open + 3, "test") && is(&all, open + 4, ")");
            if test && open == i + 1 {
                // The item that follows: up to its `;`, or the end of its braces.
                let mut at = end;
                while at < all.len() && !is(&all, at, ";") && !is(&all, at, "{") {
                    at = if is(&all, at, "(") || is(&all, at, "[") { past(&all, at) } else { at + 1 };
                }
                i = if is(&all, at, "{") { past(&all, at) } else { at + 1 };
                continue;
            }
            for token in &all[i..end] {
                lines.push(token.line);
            }
            i = end;
            continue;
        }
        if is(&all, i, "macro_rules") && is(&all, i + 1, "!") {
            i = past(&all, i + 3);
            continue;
        }
        let contract = ["requires", "ensures", "invariant", "decreases"].iter().any(|word| is(&all, i, word));
        if contract && (is(&all, i + 1, "{") || (i + 1 < all.len() && all[i + 1].kind == Kind::Word && is(&all, i + 2, "{"))) {
            i = past(&all, if is(&all, i + 1, "{") { i + 1 } else { i + 2 });
            continue;
        }
        lines.push(all[i].line);
        kept.push(all[i].clone());
        i += 1;
    }
    lines.sort();
    lines.dedup();
    (kept, lines)
}

/// Whether `&&` or `||` after this token joins two conditions, and isn't a reference or a closure.
fn operand(before: &Token) -> bool {
    match before.kind {
        Kind::Fixed => true,
        Kind::Word => !["return", "move", "in", "if", "while", "match", "else", "let", "mut", "ref", "as"].contains(&before.text.as_str()),
        Kind::Mark => before.text.as_str() == ")" || before.text.as_str() == "]",
    }
}

/// Counts one text. `c_like` reads it as C, else as Rust.
pub fn count(text: &str, c_like: bool) -> Counts {
    let (all, lines) = program(tokens(text, c_like));
    let mut counts = Counts {
        lines: lines.len(),
        functions: 0,
        longest: 0,
        longest_name: String::new(),
        branches: 0,
        nesting: 0,
        states: 0,
        statics: 0,
    };
    // The braces that are open, and whether each belongs to an if, else, match or loop.
    let mut open: Vec<bool> = Vec::new();
    let mut control = false;
    let mut round = 0i64;
    let mut waits = 0i64;
    let mut implies = false;
    let mut i = 0;
    while i < all.len() {
        let before = if i > 0 { Some(&all[i - 1]) } else { None };
        let joins = before.map_or(false, operand);
        if all[i].kind == Kind::Word {
            let word = all[i].text.as_str();
            match word {
                "if" | "while" | "for" | "loop" | "match" | "else" | "switch" | "do" => {
                    let not_code = word == "for" && (implies || is(&all, i + 1, "<"));
                    let rust_only = word == "loop" || word == "match";
                    let c_only = word == "switch" || word == "do";
                    if !not_code && !(rust_only && c_like) && !(c_only && !c_like) {
                        control = true;
                        waits = round;
                        if word == "if" || word == "while" || word == "for" {
                            counts.branches += 1;
                        }
                        // The way out of a `let ... else`.
                        if word == "else" && !c_like && !before.map_or(false, |b| b.text.as_str() == "}") {
                            counts.branches += 1;
                        }
                        // Each arm but one, below, is a way that the program can go.
                        if word == "match" {
                            let arms = arms(&all, i);
                            counts.branches += arms.saturating_sub(1);
                        }
                    }
                }
                "case" if c_like => counts.branches += 1,
                "impl" if !c_like => implies = true,
                "enum" => counts.states += variants(&all, i),
                "static" if !c_like || open.is_empty() => {
                    if !c_like || !is_function(&all, i) {
                        counts.statics += 1;
                    }
                }
                "fn" if !c_like && i + 1 < all.len() && all[i + 1].kind == Kind::Word => {
                    let mut at = i + 2;
                    while at < all.len() && !is(&all, at, "{") && !is(&all, at, ";") {
                        at = if is(&all, at, "(") || is(&all, at, "[") { past(&all, at) } else { at + 1 };
                    }
                    if is(&all, at, "{") {
                        body(&mut counts, &all, i, at, &all[i + 1].text);
                    }
                }
                _ => {}
            }
        } else if all[i].kind == Kind::Mark {
            match all[i].text.as_str() {
                "(" | "[" => round += 1,
                ")" | "]" => round -= 1,
                "&&" | "||" if joins => counts.branches += 1,
                "?" if joins => counts.branches += 1,
                // The end of an arm's guard: a brace after it is the arm's own.
                "=>" => control = false,
                ";" => {
                    if round <= waits {
                        control = false;
                    }
                    implies = false;
                }
                "{" => {
                    if c_like && open.is_empty() && i > 1 && is(&all, i - 1, ")") {
                        let (start, name) = heading(&all, i);
                        body(&mut counts, &all, start, i, &name);
                    }
                    let mine = control && round <= waits;
                    if mine {
                        control = false;
                    }
                    implies = false;
                    open.push(mine);
                    let deep = open.iter().filter(|o| **o).count();
                    if deep > counts.nesting {
                        counts.nesting = deep;
                    }
                }
                "}" => {
                    open.pop();
                }
                _ => {}
            }
        }
        i += 1;
    }
    counts
}

/// The arms of the `match` at `i`: each `=>` directly in its braces.
fn arms(all: &Vec<Token>, i: usize) -> usize {
    let mut at = i + 1;
    while at < all.len() && !is(all, at, "{") {
        at = if is(all, at, "(") || is(all, at, "[") { past(all, at) } else { at + 1 };
    }
    let end = past(all, at);
    let mut arms = 0;
    at += 1;
    while at + 1 < end {
        if is(all, at, "=>") {
            arms += 1;
        }
        at = if is(all, at, "{") || is(all, at, "(") || is(all, at, "[") { past(all, at) } else { at + 1 };
    }
    arms
}

/// The variants of the `enum` at `i`.
fn variants(all: &Vec<Token>, i: usize) -> usize {
    let mut at = i + 1;
    while at < all.len() && !is(all, at, "{") {
        if is(all, at, ";") || is(all, at, "(") {
            return 0;
        }
        at += 1;
    }
    let end = past(all, at);
    let mut found = 0;
    let mut fresh = true;
    at += 1;
    while at + 1 < end {
        if is(all, at, ",") {
            fresh = true;
        } else if fresh {
            found += 1;
            fresh = false;
        }
        at = if is(all, at, "{") || is(all, at, "(") || is(all, at, "[") { past(all, at) } else { at + 1 };
    }
    found
}

/// Whether what C calls `static` here is a function: a `(` comes before any `=`, `;` or `[`.
fn is_function(all: &Vec<Token>, i: usize) -> bool {
    let mut at = i + 1;
    while at < all.len() {
        if is(all, at, "(") {
            return true;
        }
        if is(all, at, "=") || is(all, at, ";") || is(all, at, "[") {
            return false;
        }
        at += 1;
    }
    false
}

/// Where the heading of the C function whose body opens at `i` starts, and its name.
fn heading(all: &Vec<Token>, i: usize) -> (usize, String) {
    let mut deep = 0;
    let mut at = i - 1;
    loop {
        if is(all, at, ")") {
            deep += 1;
        } else if is(all, at, "(") {
            deep -= 1;
        }
        if deep == 0 || at == 0 {
            break;
        }
        at -= 1;
    }
    let name = if at > 0 { all[at - 1].text.clone() } else { String::from("?") };
    while at > 0 && !is(all, at - 1, ";") && !is(all, at - 1, "}") && !is(all, at - 1, "#") {
        at -= 1;
    }
    (at, name)
}

/// Takes in a function from its heading at `start` to the end of the body that opens at `open`.
fn body(counts: &mut Counts, all: &Vec<Token>, start: usize, open: usize, name: &str) {
    counts.functions += 1;
    let end = past(all, open);
    let mut lines = 0;
    let mut last = 0;
    for token in &all[start..end] {
        if token.line != last {
            lines += 1;
            last = token.line;
        }
    }
    if lines > counts.longest {
        counts.longest = lines;
        counts.longest_name = String::from(name);
    }
}

/// Whether this file is read as C, by its ending; `None` for an ending that isn't known.
pub fn c_like(path: &str) -> Option<bool> {
    let ending = path.rsplit('.').next().unwrap_or("");
    match ending {
        "rs" | "rt" => Some(false),
        "c" | "h" | "cc" | "cpp" | "hpp" | "ino" => Some(true),
        _ => None,
    }
}

/// Every measure of a program made of these files. `measured` is a run of it on the chip's model, such as
/// results/micro-inverter/firmware.json, for the three that text can't give.
pub fn measure(files: &Vec<(String, Counts)>, measured: Option<&Value>) -> Vec<Reading> {
    let mut sum = Counts { lines: 0, functions: 0, longest: 0, longest_name: String::new(), branches: 0, nesting: 0, states: 0, statics: 0 };
    let mut deepest = String::new();
    for (path, one) in files {
        sum.lines += one.lines;
        sum.functions += one.functions;
        sum.branches += one.branches;
        sum.states += one.states;
        sum.statics += one.statics;
        if one.longest > sum.longest {
            sum.longest = one.longest;
            sum.longest_name = format!("{} in {}", one.longest_name, path);
        }
        if one.nesting > sum.nesting {
            sum.nesting = one.nesting;
            deepest = path.clone();
        }
    }
    let mut all = Vec::new();
    all.push(Reading::counted("lines", sum.lines as f64));
    all.push(Reading::counted("functions", sum.functions as f64));
    let mut longest = Reading::counted("longest_function", sum.longest as f64);
    longest.how = format!("counted: {}", sum.longest_name);
    all.push(longest);
    all.push(Reading::counted("branches", sum.branches as f64));
    let mut nesting = Reading::counted("nesting", sum.nesting as f64);
    nesting.how = format!("counted: in {}", deepest);
    all.push(nesting);
    all.push(Reading::counted("states", sum.states as f64));
    all.push(Reading::counted("statics", sum.statics as f64));
    let Some(run) = measured else {
        let why = "it takes a run of the compiled program, and none was given (--measured)";
        all.push(Reading::unknown("program_bytes", why));
        all.push(Reading::unknown("longest_step_us", why));
        all.push(Reading::unknown("stack_used", why));
        return all;
    };
    match amount(run.get("flash_bytes")) {
        Some(bytes) => {
            let mut reading = Reading::counted("program_bytes", bytes);
            reading.how = String::from("the size of the built program, from the run given");
            all.push(reading);
        }
        None => all.push(Reading::unknown("program_bytes", "the run given has no flash_bytes")),
    }
    match amount(run.get("longest_tick_us")) {
        Some(longest) => all.push(Reading {
            name: "longest_step_us",
            value: Some(longest),
            low: Some(longest),
            high: None,
            mark: "E",
            how: format!(
                "the longest of {} control steps seen on the chip's model, not a proved worst case",
                run.get("ticks").map_or(String::from("some"), pyjson::str_of)
            ),
        }),
        None => all.push(Reading::unknown("longest_step_us", "the run given has no longest_tick_us")),
    }
    let mut most: Option<(f64, String)> = None;
    if let Some(stacks) = run.get("stacks").and_then(|s| s.items()) {
        for stack in stacks {
            let (Some(used), Some(size)) = (amount(stack.get("used")), amount(stack.get("size"))) else {
                continue;
            };
            let share = if size > 0.0 { used / size } else { 0.0 };
            if most.as_ref().map_or(true, |(other, _)| share > *other) {
                let of = stack.get("of").map_or(String::from("?"), pyjson::str_of);
                most = Some((share, format!("the deepest seen in the run given, {} of {} bytes in the stack of {}; not a proved worst case", used, size, of)));
            }
        }
    }
    match most {
        Some((share, how)) => all.push(Reading { name: "stack_used", value: Some(share), low: Some(share), high: None, mark: "E", how }),
        None => all.push(Reading::unknown("stack_used", "the run given has no stacks")),
    }
    all
}

fn amount(value: Option<&Value>) -> Option<f64> {
    value.and_then(|v| pyjson::number(v)).map(|n| n.float())
}
