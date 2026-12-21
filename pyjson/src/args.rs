//! A command line read as Python 3.11's `argparse` reads it, for the shapes that the Bench's tools use: positionals
//! that take one word or one at most (`nargs='?'`), with or without a list of choices; options that take one word,
//! two, any number (`nargs='*'`) or none (`store_true`); `--name=value`; a name shortened to any unique prefix; `--`;
//! and `-h`. Its messages are `argparse`'s. The texts of usage and help are the caller's, since `argparse` writes
//! them from the program's name and the width of the terminal.

/// How many words an argument takes.
#[derive(Clone, Copy, PartialEq)]
pub enum Count {
    One,
    Optional,
    Star,
    Two,
    Flag,
}

/// A value's type, which `argparse` checks as it reads it.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Int,
    Float,
}

pub struct Positional {
    pub name: &'static str,
    pub count: Count,
    pub choices: &'static [&'static str],
    pub kind: Kind,
}

pub struct Optional {
    pub name: &'static str,
    pub count: Count,
    pub required: bool,
    pub kind: Kind,
}

/// What was given: one entry for each positional and each option, in their order; `None` if it was not given.
pub struct Given {
    pub positionals: Vec<Option<String>>,
    pub options: Vec<Option<Vec<String>>>,
}

impl Given {
    pub fn positional(&self, i: usize) -> Option<&str> {
        match &self.positionals[i] {
            Some(word) => Some(word.as_str()),
            None => None,
        }
    }

    pub fn option(&self, i: usize) -> Option<&Vec<String>> {
        match &self.options[i] {
            Some(words) => Some(words),
            None => None,
        }
    }

    /// The one word of an option that takes one.
    pub fn word(&self, i: usize) -> Option<&str> {
        match &self.options[i] {
            Some(words) if !words.is_empty() => Some(words[0].as_str()),
            _ => None,
        }
    }
}

/// The end of reading: what was given, a request for help, or `argparse`'s message (after `prog: error: `).
pub enum Read {
    Given(Given),
    Help,
    Wrong(String),
}

/// `int(word)` as Python reads it: blanks around, a sign, digits with single underscores between them.
pub fn python_int(word: &str) -> Option<i128> {
    let text = crate::text::strip(word);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, match text.strip_prefix('+') {
            Some(rest) => rest,
            None => text,
        }),
    };
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes[0] == b'_' || bytes[bytes.len() - 1] == b'_' {
        return None;
    }
    let mut value: i128 = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'_' {
            if bytes[i - 1] == b'_' {
                return None;
            }
        } else if byte.is_ascii_digit() {
            value = value.checked_mul(10)?.checked_add((byte - b'0') as i128)?;
        } else {
            return None;
        }
        i += 1;
    }
    Some(if negative { -value } else { value })
}

/// `float(word)` as Python reads it: blanks around, `inf`, `nan`, or a decimal number with single underscores
/// between digits.
pub fn python_float(word: &str) -> Option<f64> {
    let text = crate::text::strip(word);
    let lower = text.to_ascii_lowercase();
    let unsigned = match lower.strip_prefix('-') {
        Some(rest) => rest,
        None => match lower.strip_prefix('+') {
            Some(rest) => rest,
            None => lower.as_str(),
        },
    };
    let negative = lower.starts_with('-');
    if unsigned == "inf" || unsigned == "infinity" {
        return Some(if negative { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    if unsigned == "nan" {
        return Some(f64::NAN);
    }
    let bytes = text.as_bytes();
    let mut plain = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'_' {
            let before = i > 0 && bytes[i - 1].is_ascii_digit();
            let after = i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
            if !before || !after {
                return None;
            }
        } else if byte.is_ascii_digit() || byte == b'.' || byte == b'e' || byte == b'E' || byte == b'+' || byte == b'-' {
            plain.push(byte as char);
        } else {
            return None;
        }
        i += 1;
    }
    match plain.parse::<f64>() {
        Ok(x) => Some(x),
        Err(_) => None,
    }
}

fn checked(kind: Kind, name: &str, word: &str) -> Result<(), String> {
    match kind {
        Kind::Text => Ok(()),
        Kind::Int => match python_int(word) {
            Some(_) => Ok(()),
            None => Err(format!("argument {}: invalid int value: {}", name, crate::text::repr_text(word))),
        },
        Kind::Float => match python_float(word) {
            Some(_) => Ok(()),
            None => Err(format!("argument {}: invalid float value: {}", name, crate::text::repr_text(word))),
        },
    }
}

/// Whether a word is a negative number, which `argparse` takes as a positional: `^-\d+$|^-\d*\.\d+$`.
fn negative_number(word: &str) -> bool {
    let Some(rest) = word.strip_prefix('-') else {
        return false;
    };
    let (whole, part) = match rest.find('.') {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    let digits = |text: &str| -> bool {
        for byte in text.as_bytes() {
            if !byte.is_ascii_digit() {
                return false;
            }
        }
        true
    };
    match part {
        None => !whole.is_empty() && digits(whole),
        Some(part) => !part.is_empty() && digits(whole) && digits(part),
    }
}

/// What a word is: an option (its index, and a value after `=`), an unknown option, or a positional.
enum Word {
    Option(usize, Option<String>),
    Help,
    Unknown,
    Plain,
    Rest,
}

fn classify(options: &[Optional], word: &str) -> Result<Word, String> {
    if word == "--" {
        return Ok(Word::Rest);
    }
    if !word.starts_with('-') || word.len() == 1 {
        return Ok(Word::Plain);
    }
    if word == "-h" || word == "--help" {
        return Ok(Word::Help);
    }
    let mut i = 0;
    while i < options.len() {
        if options[i].name == word {
            return Ok(Word::Option(i, None));
        }
        i += 1;
    }
    let (name, value) = match word.find('=') {
        Some(at) => (&word[..at], Some(String::from(&word[at + 1..]))),
        None => (word, None),
    };
    if value.is_some() {
        let mut i = 0;
        while i < options.len() {
            if options[i].name == name {
                return Ok(Word::Option(i, value));
            }
            i += 1;
        }
    }
    if name.starts_with("--") {
        let mut found: Vec<usize> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        if "--help".starts_with(name) {
            names.push("--help");
        }
        let mut i = 0;
        while i < options.len() {
            if options[i].name.starts_with(name) {
                found.push(i);
                names.push(options[i].name);
            }
            i += 1;
        }
        if names.len() > 1 {
            return Err(format!("ambiguous option: {} could match {}", word, names.join(", ")));
        }
        if found.len() == 1 {
            return Ok(Word::Option(found[0], value));
        }
        if names.len() == 1 {
            return Ok(Word::Help);
        }
    }
    if negative_number(word) {
        return Ok(Word::Plain);
    }
    if word.contains(' ') {
        return Ok(Word::Plain);
    }
    Ok(Word::Unknown)
}

/// Reads `words` (without the program's name) against the positionals and options, as `argparse` does.
pub fn read(positionals: &[Positional], options: &[Optional], words: &[String]) -> Read {
    // First every word is classified, as `argparse` does before it consumes any.
    let mut kinds: Vec<Word> = Vec::new();
    let mut rest = false;
    for word in words {
        if rest {
            kinds.push(Word::Plain);
            continue;
        }
        match classify(options, word) {
            Ok(Word::Rest) => {
                rest = true;
                kinds.push(Word::Rest);
            }
            Ok(kind) => kinds.push(kind),
            Err(message) => return Read::Wrong(message),
        }
    }
    let mut given = Given { positionals: Vec::new(), options: Vec::new() };
    for _ in positionals {
        given.positionals.push(None);
    }
    for _ in options {
        given.options.push(None);
    }
    let mut seen_positional = vec![false; positionals.len()];
    let mut next_positional = 0;
    let mut extras: Vec<String> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match &kinds[at] {
            Word::Help => return Read::Help,
            Word::Rest => {
                at += 1;
            }
            Word::Unknown => {
                extras.push(words[at].clone());
                at += 1;
            }
            Word::Option(index, value) => {
                let option = &options[*index];
                at += 1;
                let mut taken: Vec<String> = Vec::new();
                match value {
                    Some(value) => {
                        if option.count == Count::Flag {
                            return Read::Wrong(format!("argument {}: ignored explicit argument {}", option.name, crate::text::repr_text(value)));
                        }
                        if option.count == Count::Two {
                            return Read::Wrong(format!("argument {}: expected 2 arguments", option.name));
                        }
                        taken.push(value.clone());
                    }
                    None => {
                        let want = match option.count {
                            Count::Flag => 0,
                            Count::One | Count::Optional => 1,
                            Count::Two => 2,
                            Count::Star => usize::MAX,
                        };
                        while taken.len() < want && at < words.len() {
                            match &kinds[at] {
                                Word::Plain => {
                                    taken.push(words[at].clone());
                                    at += 1;
                                }
                                // `argparse` lets a value come after `--`, and drops the `--`.
                                Word::Rest => at += 1,
                                _ => break,
                            }
                        }
                        if option.count == Count::One && taken.is_empty() {
                            return Read::Wrong(format!("argument {}: expected one argument", option.name));
                        }
                        if option.count == Count::Two && taken.len() < 2 {
                            return Read::Wrong(format!("argument {}: expected 2 arguments", option.name));
                        }
                    }
                }
                for word in &taken {
                    if let Err(message) = checked(option.kind, option.name, word) {
                        return Read::Wrong(message);
                    }
                }
                given.options[*index] = Some(taken);
            }
            Word::Plain => {
                // A run of positional words: the positionals left take as many as they can, in order, and one
                // that takes one at most may take none, so a run that ends early leaves it empty for good.
                let mut run_end = at;
                while run_end < words.len() {
                    match &kinds[run_end] {
                        Word::Plain => run_end += 1,
                        Word::Rest => run_end += 1,
                        _ => break,
                    }
                }
                let mut plain: Vec<String> = Vec::new();
                let mut k = at;
                while k < run_end {
                    if let Word::Plain = &kinds[k] {
                        plain.push(words[k].clone());
                    }
                    k += 1;
                }
                // How many positionals this run can fill: those needing one word each, while words last.
                let mut used = 0;
                let mut j = next_positional;
                let mut matched = next_positional;
                while j < positionals.len() {
                    match positionals[j].count {
                        Count::Optional => {
                            matched = j + 1;
                            if used < plain.len() {
                                used += 1;
                            }
                        }
                        _ => {
                            if used < plain.len() {
                                used += 1;
                                matched = j + 1;
                            } else {
                                break;
                            }
                        }
                    }
                    j += 1;
                }
                let mut taken = 0;
                let mut j = next_positional;
                while j < matched {
                    let positional = &positionals[j];
                    let word = if taken < plain.len() && (positional.count != Count::Optional || taken < used) {
                        let word = plain[taken].clone();
                        taken += 1;
                        Some(word)
                    } else {
                        None
                    };
                    if let Some(word) = &word {
                        if !positional.choices.is_empty() && !positional.choices.contains(&word.as_str()) {
                            let mut listed: Vec<String> = Vec::new();
                            for choice in positional.choices {
                                listed.push(crate::text::repr_text(choice));
                            }
                            return Read::Wrong(format!(
                                "argument {}: invalid choice: {} (choose from {})",
                                positional.name,
                                crate::text::repr_text(word),
                                listed.join(", ")
                            ));
                        }
                        if let Err(message) = checked(positional.kind, positional.name, word) {
                            return Read::Wrong(message);
                        }
                    }
                    given.positionals[j] = word;
                    seen_positional[j] = true;
                    j += 1;
                }
                next_positional = matched;
                while taken < plain.len() {
                    extras.push(plain[taken].clone());
                    taken += 1;
                }
                at = run_end;
            }
        }
    }
    // A positional that takes one at most and was never reached is empty.
    let mut missing: Vec<String> = Vec::new();
    let mut j = 0;
    while j < positionals.len() {
        if !seen_positional[j] && positionals[j].count == Count::One {
            missing.push(String::from(positionals[j].name));
        }
        j += 1;
    }
    let mut i = 0;
    while i < options.len() {
        if options[i].required && given.options[i].is_none() {
            missing.push(String::from(options[i].name));
        }
        i += 1;
    }
    if !missing.is_empty() {
        return Read::Wrong(format!("the following arguments are required: {}", missing.join(", ")));
    }
    if !extras.is_empty() {
        return Read::Wrong(format!("unrecognized arguments: {}", extras.join(" ")));
    }
    Read::Given(given)
}

/// The usage line as `argparse` writes it, wrapped as its `HelpFormatter` wraps it: at `$COLUMNS` less 2, or 78. The
/// parts are the options' and the positionals' usage texts, such as `[--note NOTE]` and `log`.
pub fn usage(prog: &str, options: &[&str], positionals: &[&str]) -> String {
    let width: usize = match std::env::var("COLUMNS") {
        Ok(text) => match text.trim().parse::<usize>() {
            Ok(columns) if columns > 0 => columns,
            _ => 80,
        },
        Err(_) => 80,
    };
    let text_width = if width > 2 { width - 2 } else { 0 };
    let prefix = "usage: ";
    let mut all: Vec<&str> = Vec::new();
    for part in options {
        all.push(part);
    }
    for part in positionals {
        all.push(part);
    }
    let whole = if all.is_empty() { String::from(prog) } else { format!("{} {}", prog, all.join(" ")) };
    if prefix.len() + whole.chars().count() <= text_width {
        return format!("{}{}", prefix, whole);
    }
    let lines_of = |parts: &[&str], indent: &str, first: bool| -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line: Vec<&str> = Vec::new();
        let indent_length = indent.chars().count();
        let mut line_length = if first { prefix.len() - 1 } else { indent_length - 1 };
        for part in parts {
            if line_length + 1 + part.chars().count() > text_width && !line.is_empty() {
                lines.push(format!("{}{}", indent, line.join(" ")));
                line = Vec::new();
                line_length = indent_length - 1;
            }
            line.push(part);
            line_length += part.chars().count() + 1;
        }
        if !line.is_empty() {
            lines.push(format!("{}{}", indent, line.join(" ")));
        }
        if first && !lines.is_empty() {
            lines[0] = String::from(&lines[0][indent.len()..]);
        }
        lines
    };
    let mut lines: Vec<String> = Vec::new();
    let mut with_prog: Vec<&str> = vec![prog];
    if 4 * (prefix.len() + prog.chars().count()) <= 3 * text_width {
        let indent = " ".repeat(prefix.len() + prog.chars().count() + 1);
        if !options.is_empty() {
            for part in options {
                with_prog.push(part);
            }
            lines.extend(lines_of(&with_prog, &indent, true));
            lines.extend(lines_of(positionals, &indent, false));
        } else if !positionals.is_empty() {
            for part in positionals {
                with_prog.push(part);
            }
            lines.extend(lines_of(&with_prog, &indent, true));
        } else {
            lines.push(String::from(prog));
        }
    } else {
        let indent = " ".repeat(prefix.len());
        let mut parts: Vec<&str> = Vec::new();
        for part in options {
            parts.push(part);
        }
        for part in positionals {
            parts.push(part);
        }
        lines.extend(lines_of(&parts, &indent, false));
        if lines.len() > 1 {
            let mut split: Vec<String> = Vec::new();
            split.extend(lines_of(options, &indent, false));
            split.extend(lines_of(positionals, &indent, false));
            lines = split;
        }
        lines.insert(0, String::from(prog));
    }
    format!("{}{}", prefix, lines.join("\n"))
}

/// The program's name as `argparse` takes it: the last part of the path it was started by.
pub fn prog(argument0: &str) -> String {
    match argument0.rfind('/') {
        Some(at) => String::from(&argument0[at + 1..]),
        None => String::from(argument0),
    }
}
