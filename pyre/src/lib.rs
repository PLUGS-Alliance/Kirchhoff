//! Regular expressions as Python 3.11's `re` module reads them, for the part of its language that the viewer and the
//! papers use: so that a pattern kept in a data file finds the same text in Python and in Rattle.
//!
//! A pattern is compiled to a small program and run by backtracking, as CPython's `sre` runs it: the first
//! alternative is tried first, a greedy repeat takes as much as it can and gives back one at a time, a lazy one as
//! little. Positions are counted in characters, as Python counts them in a `str`.
//!
//! What it reads: literals; `.`; classes such as `[^a-z0-9]` with ranges and `\d`, `\s`, `\w` and their negations;
//! groups `( )` and `(?: )`; `|`; `*`, `+`, `?`, `{n}`, `{n,}`, `{,m}`, `{n,m}` and their lazy forms; `^` and `$`,
//! with `re.M` or without; `\b` and `\B`; `\A` and `\Z`; lookahead `(?= )`, `(?! )` and fixed-width lookbehind
//! `(?<= )`, `(?<! )`. Anything else is refused when the pattern is compiled, never read another way.
//!
//! It is pure: it reads no file and starts no program.

#[cfg(test)]
mod tests;

/// Whether `re.M` is set: `^` and `$` then also match at each line's start and end.
pub const MULTILINE: u32 = 8;
/// `re.S`: `.` matches a newline too.
pub const DOTALL: u32 = 16;

#[derive(Clone)]
enum Item {
    Range(char, char),
    Digit(bool),
    Space(bool),
    Word(bool),
}

#[derive(Clone)]
struct Set {
    negate: bool,
    items: Vec<Item>,
}

#[derive(Clone)]
enum Inst {
    Char(char),
    Any,
    Set(usize),
    Split(usize, usize),
    Jump(usize),
    Save(usize),
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
    Boundary(bool),
    Look { program: usize, ahead: bool, negate: bool, width: usize },
    Match,
}

/// One part of a pattern, as it was read.
#[derive(Clone)]
enum Node {
    Char(char),
    Any,
    Set(usize),
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
    Boundary(bool),
    Group(Option<usize>, Vec<Vec<Node>>),
    Look { ahead: bool, negate: bool, body: Vec<Vec<Node>> },
    Repeat { body: Box<Node>, least: usize, most: Option<usize>, greedy: bool },
}

/// A compiled pattern.
#[derive(Clone)]
pub struct Regex {
    programs: Vec<Vec<Inst>>,
    sets: Vec<Set>,
    groups: usize,
    flags: u32,
}

/// A match: the span of the whole match and of each group, in characters of the text, and their texts.
#[derive(Clone)]
pub struct Match {
    pub start: usize,
    pub end: usize,
    spans: Vec<Option<(usize, usize)>>,
    texts: Vec<Option<String>>,
}

impl Match {
    /// `m.group(n)`: the whole match for 0; `None` for a group that took no part.
    pub fn group(&self, n: usize) -> Option<&str> {
        if n >= self.texts.len() {
            return None;
        }
        match &self.texts[n] {
            Some(text) => Some(text.as_str()),
            None => None,
        }
    }

    /// `m.group(n)`, or "" where the group took no part.
    pub fn text(&self, n: usize) -> String {
        match self.group(n) {
            Some(text) => String::from(text),
            None => String::new(),
        }
    }

    /// `m.groups()`: each group but the whole match.
    pub fn groups(&self) -> Vec<Option<String>> {
        let mut out = Vec::new();
        let mut i = 1;
        while i < self.texts.len() {
            out.push(self.texts[i].clone());
            i += 1;
        }
        out
    }

    /// `m.start(n)` and `m.end(n)`, in characters.
    pub fn span(&self, n: usize) -> Option<(usize, usize)> {
        if n >= self.spans.len() {
            return None;
        }
        self.spans[n]
    }

    /// How many groups the pattern has (`m.re.groups`).
    pub fn group_count(&self) -> usize {
        self.texts.len() - 1
    }
}

// ---- reading a pattern

struct Reader {
    chars: Vec<char>,
    at: usize,
    groups: usize,
    sets: Vec<Set>,
}

fn refuse<T>(why: &str, pattern: &[char], at: usize) -> Result<T, String> {
    Err(format!("{} at position {} of the pattern {}", why, at, piece(pattern, 0, pattern.len())))
}

impl Reader {
    fn peek(&self) -> Option<char> {
        if self.at < self.chars.len() { Some(self.chars[self.at]) } else { None }
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        if self.at + k < self.chars.len() { Some(self.chars[self.at + k]) } else { None }
    }

    fn alternatives(&mut self) -> Result<Vec<Vec<Node>>, String> {
        let mut out = Vec::new();
        out.push(self.sequence()?);
        while self.peek() == Some('|') {
            self.at += 1;
            out.push(self.sequence()?);
        }
        Ok(out)
    }

    fn sequence(&mut self) -> Result<Vec<Node>, String> {
        let mut out: Vec<Node> = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                break;
            };
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.atom()?;
            let node = self.quantified(atom)?;
            out.push(node);
        }
        Ok(out)
    }

    fn number(&mut self) -> Option<usize> {
        let mut value: usize = 0;
        let mut any = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                value = value.saturating_mul(10).saturating_add((c as usize) - ('0' as usize));
                any = true;
                self.at += 1;
            } else {
                break;
            }
        }
        if any { Some(value) } else { None }
    }

    /// `{n}`, `{n,}`, `{,m}` or `{n,m}` at the reader, or `None` (and the reader unmoved) if the brace is a literal.
    fn braces(&mut self) -> Option<(usize, Option<usize>)> {
        let back = self.at;
        self.at += 1;
        let least = self.number();
        let mut most = least;
        if self.peek() == Some(',') {
            self.at += 1;
            most = self.number();
        }
        if self.peek() != Some('}') || (least.is_none() && self.chars[self.at - 1] == '{') {
            self.at = back;
            return None;
        }
        self.at += 1;
        Some((match least {
            Some(n) => n,
            None => 0,
        }, most))
    }

    fn quantified(&mut self, atom: Node) -> Result<Node, String> {
        let start = self.at;
        let (least, most) = match self.peek() {
            Some('*') => {
                self.at += 1;
                (0, None)
            }
            Some('+') => {
                self.at += 1;
                (1, None)
            }
            Some('?') => {
                self.at += 1;
                (0, Some(1))
            }
            Some('{') => match self.braces() {
                Some(pair) => pair,
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        if let Some(top) = most {
            if top < least {
                return refuse("min repeat greater than max repeat", &self.chars, start);
            }
        }
        let mut greedy = true;
        if self.peek() == Some('?') {
            self.at += 1;
            greedy = false;
        }
        if matches!(self.peek(), Some('*') | Some('+') | Some('?')) {
            return refuse("multiple repeat", &self.chars, self.at);
        }
        match atom {
            Node::LineStart | Node::LineEnd | Node::TextStart | Node::TextEnd | Node::Boundary(_) | Node::Look { .. } => {
                return refuse("nothing to repeat", &self.chars, start);
            }
            _ => {}
        }
        let repeats = match most {
            Some(top) => top > 1,
            None => true,
        };
        if repeats && least_width(&atom, &self.sets) == 0 {
            return refuse("this reader does not repeat a part that can match nothing", &self.chars, start);
        }
        Ok(Node::Repeat { body: Box::new(atom), least, most, greedy })
    }

    fn escape_item(&mut self, c: char) -> Result<Option<Item>, String> {
        Ok(match c {
            'd' => Some(Item::Digit(true)),
            'D' => Some(Item::Digit(false)),
            's' => Some(Item::Space(true)),
            'S' => Some(Item::Space(false)),
            'w' => Some(Item::Word(true)),
            'W' => Some(Item::Word(false)),
            _ => None,
        })
    }

    fn escaped_char(&self, c: char) -> Result<char, String> {
        match c {
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            'f' => Ok('\u{c}'),
            'v' => Ok('\u{b}'),
            'a' => Ok('\u{7}'),
            _ => {
                if c.is_ascii_alphanumeric() {
                    refuse("bad escape", &self.chars, self.at)
                } else {
                    Ok(c)
                }
            }
        }
    }

    fn class(&mut self) -> Result<Node, String> {
        let start = self.at;
        self.at += 1;
        let mut set = Set { negate: false, items: Vec::new() };
        if self.peek() == Some('^') {
            set.negate = true;
            self.at += 1;
        }
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return refuse("unterminated character set", &self.chars, start);
            };
            if c == ']' && !first {
                self.at += 1;
                break;
            }
            first = false;
            // One end of a range, or a class such as \d.
            let low = if c == '\\' {
                let Some(e) = self.peek_at(1) else {
                    return refuse("bad escape (end of pattern)", &self.chars, self.at);
                };
                self.at += 2;
                if let Some(item) = self.escape_item(e)? {
                    set.items.push(item);
                    continue;
                }
                self.escaped_char(e)?
            } else {
                self.at += 1;
                c
            };
            if self.peek() == Some('-') && self.peek_at(1).is_some() && self.peek_at(1) != Some(']') {
                self.at += 1;
                let c2 = match self.peek() {
                    Some(c2) => c2,
                    None => return refuse("unterminated character set", &self.chars, start),
                };
                let high = if c2 == '\\' {
                    let Some(e) = self.peek_at(1) else {
                        return refuse("bad escape (end of pattern)", &self.chars, self.at);
                    };
                    self.at += 2;
                    if self.escape_item(e)?.is_some() {
                        return refuse("bad character range", &self.chars, self.at);
                    }
                    self.escaped_char(e)?
                } else {
                    self.at += 1;
                    c2
                };
                if high < low {
                    return refuse("bad character range", &self.chars, self.at);
                }
                set.items.push(Item::Range(low, high));
            } else {
                set.items.push(Item::Range(low, low));
            }
        }
        self.sets.push(set);
        Ok(Node::Set(self.sets.len() - 1))
    }

    fn atom(&mut self) -> Result<Node, String> {
        let start = self.at;
        let c = self.chars[self.at];
        match c {
            '(' => {
                self.at += 1;
                if self.peek() == Some('?') {
                    let kind = self.peek_at(1);
                    let (ahead, negate, skip) = match kind {
                        Some(':') => {
                            self.at += 2;
                            let body = self.alternatives()?;
                            if self.peek() != Some(')') {
                                return refuse("missing ), unterminated subpattern", &self.chars, start);
                            }
                            self.at += 1;
                            return Ok(Node::Group(None, body));
                        }
                        Some('=') => (true, false, 2),
                        Some('!') => (true, true, 2),
                        Some('<') => match self.peek_at(2) {
                            Some('=') => (false, false, 3),
                            Some('!') => (false, true, 3),
                            _ => return refuse("this reader knows no named group", &self.chars, start),
                        },
                        _ => return refuse("this reader knows no such group", &self.chars, start),
                    };
                    self.at += skip;
                    let body = self.alternatives()?;
                    if self.peek() != Some(')') {
                        return refuse("missing ), unterminated subpattern", &self.chars, start);
                    }
                    self.at += 1;
                    if !ahead && fixed_width(&body, &self.sets).is_none() {
                        return refuse("look-behind requires fixed-width pattern", &self.chars, start);
                    }
                    return Ok(Node::Look { ahead, negate, body });
                }
                self.groups += 1;
                let number = self.groups;
                let body = self.alternatives()?;
                if self.peek() != Some(')') {
                    return refuse("missing ), unterminated subpattern", &self.chars, start);
                }
                self.at += 1;
                Ok(Node::Group(Some(number), body))
            }
            ')' => refuse("unbalanced parenthesis", &self.chars, start),
            '[' => self.class(),
            '.' => {
                self.at += 1;
                Ok(Node::Any)
            }
            '^' => {
                self.at += 1;
                Ok(Node::LineStart)
            }
            '$' => {
                self.at += 1;
                Ok(Node::LineEnd)
            }
            '*' | '+' | '?' => refuse("nothing to repeat", &self.chars, start),
            '{' => {
                // A brace that reads as a repeat has nothing before it; any other is a literal.
                let back = self.at;
                if self.braces().is_some() {
                    return refuse("nothing to repeat", &self.chars, start);
                }
                self.at = back + 1;
                Ok(Node::Char('{'))
            }
            '\\' => {
                let Some(e) = self.peek_at(1) else {
                    return refuse("bad escape (end of pattern)", &self.chars, start);
                };
                self.at += 2;
                match e {
                    'b' => Ok(Node::Boundary(true)),
                    'B' => Ok(Node::Boundary(false)),
                    'A' => Ok(Node::TextStart),
                    'Z' => Ok(Node::TextEnd),
                    _ => {
                        if let Some(item) = self.escape_item(e)? {
                            self.sets.push(Set { negate: false, items: vec![item] });
                            return Ok(Node::Set(self.sets.len() - 1));
                        }
                        if e.is_ascii_digit() {
                            return refuse("this reader knows no back reference", &self.chars, start);
                        }
                        Ok(Node::Char(self.escaped_char(e)?))
                    }
                }
            }
            _ => {
                self.at += 1;
                Ok(Node::Char(c))
            }
        }
    }
}

/// The fewest characters a part can match.
fn least_width(node: &Node, sets: &[Set]) -> usize {
    match node {
        Node::Char(_) | Node::Any | Node::Set(_) => 1,
        Node::LineStart | Node::LineEnd | Node::TextStart | Node::TextEnd | Node::Boundary(_) | Node::Look { .. } => 0,
        Node::Group(_, body) => {
            let mut best: Option<usize> = None;
            for seq in body {
                let mut sum = 0;
                for part in seq {
                    sum += least_width(part, sets);
                }
                best = Some(match best {
                    Some(b) => if sum < b { sum } else { b },
                    None => sum,
                });
            }
            match best {
                Some(b) => b,
                None => 0,
            }
        }
        Node::Repeat { body, least, .. } => least_width(body, sets) * least,
    }
}

/// How many characters a part always matches, if that is fixed.
fn fixed_width(body: &[Vec<Node>], sets: &[Set]) -> Option<usize> {
    let mut width: Option<usize> = None;
    for seq in body {
        let mut sum = 0;
        for part in seq {
            sum += node_width(part, sets)?;
        }
        match width {
            Some(w) => {
                if w != sum {
                    return None;
                }
            }
            None => width = Some(sum),
        }
    }
    Some(match width {
        Some(w) => w,
        None => 0,
    })
}

fn node_width(node: &Node, sets: &[Set]) -> Option<usize> {
    match node {
        Node::Char(_) | Node::Any | Node::Set(_) => Some(1),
        Node::LineStart | Node::LineEnd | Node::TextStart | Node::TextEnd | Node::Boundary(_) | Node::Look { .. } => Some(0),
        Node::Group(_, body) => fixed_width(body, sets),
        Node::Repeat { body, least, most, .. } => {
            if *most != Some(*least) {
                return None;
            }
            Some(node_width(body, sets)? * least)
        }
    }
}

// ---- the program

struct Builder {
    programs: Vec<Vec<Inst>>,
}

impl Builder {
    fn emit(&mut self, program: usize, inst: Inst) -> usize {
        self.programs[program].push(inst);
        self.programs[program].len() - 1
    }

    fn here(&self, program: usize) -> usize {
        self.programs[program].len()
    }

    fn patch(&mut self, program: usize, at: usize, inst: Inst) {
        self.programs[program][at] = inst;
    }

    fn alternatives(&mut self, program: usize, body: &[Vec<Node>], sets: &[Set]) {
        if body.len() == 1 {
            self.sequence(program, &body[0], sets);
            return;
        }
        let mut jumps = Vec::new();
        let mut k = 0;
        while k < body.len() {
            if k + 1 < body.len() {
                let split = self.emit(program, Inst::Split(0, 0));
                self.sequence(program, &body[k], sets);
                jumps.push(self.emit(program, Inst::Jump(0)));
                let next = self.here(program);
                self.patch(program, split, Inst::Split(split + 1, next));
            } else {
                self.sequence(program, &body[k], sets);
            }
            k += 1;
        }
        let end = self.here(program);
        for at in jumps {
            self.patch(program, at, Inst::Jump(end));
        }
    }

    fn sequence(&mut self, program: usize, seq: &[Node], sets: &[Set]) {
        for node in seq {
            self.node(program, node, sets);
        }
    }

    fn node(&mut self, program: usize, node: &Node, sets: &[Set]) {
        match node {
            Node::Char(c) => {
                self.emit(program, Inst::Char(*c));
            }
            Node::Any => {
                self.emit(program, Inst::Any);
            }
            Node::Set(k) => {
                self.emit(program, Inst::Set(*k));
            }
            Node::LineStart => {
                self.emit(program, Inst::LineStart);
            }
            Node::LineEnd => {
                self.emit(program, Inst::LineEnd);
            }
            Node::TextStart => {
                self.emit(program, Inst::TextStart);
            }
            Node::TextEnd => {
                self.emit(program, Inst::TextEnd);
            }
            Node::Boundary(on) => {
                self.emit(program, Inst::Boundary(*on));
            }
            Node::Group(number, body) => {
                if let Some(n) = number {
                    self.emit(program, Inst::Save(2 * n));
                }
                self.alternatives(program, body, sets);
                if let Some(n) = number {
                    self.emit(program, Inst::Save(2 * n + 1));
                }
            }
            Node::Look { ahead, negate, body } => {
                let width = match fixed_width(body, sets) {
                    Some(w) => w,
                    None => 0,
                };
                self.programs.push(Vec::new());
                let inner = self.programs.len() - 1;
                self.alternatives(inner, body, sets);
                self.emit(inner, Inst::Match);
                self.emit(program, Inst::Look { program: inner, ahead: *ahead, negate: *negate, width });
            }
            Node::Repeat { body, least, most, greedy } => {
                let mut k = 0;
                while k < *least {
                    self.node(program, body, sets);
                    k += 1;
                }
                match most {
                    None => {
                        // L: Split(body, out); body; Jump L
                        let split = self.emit(program, Inst::Split(0, 0));
                        self.node(program, body, sets);
                        self.emit(program, Inst::Jump(split));
                        let out = self.here(program);
                        let inst = if *greedy { Inst::Split(split + 1, out) } else { Inst::Split(out, split + 1) };
                        self.patch(program, split, inst);
                    }
                    Some(top) => {
                        // Each optional copy nests in the one before: (body(body(body)?)?)?
                        let mut splits = Vec::new();
                        let mut k = *least;
                        while k < *top {
                            splits.push(self.emit(program, Inst::Split(0, 0)));
                            self.node(program, body, sets);
                            k += 1;
                        }
                        let out = self.here(program);
                        for at in splits {
                            let inst = if *greedy { Inst::Split(at + 1, out) } else { Inst::Split(out, at + 1) };
                            self.patch(program, at, inst);
                        }
                    }
                }
            }
        }
    }
}

/// `re.compile(pattern, flags)`. A pattern that this reader doesn't know is refused, with why and where.
pub fn compile(pattern: &str, flags: u32) -> Result<Regex, String> {
    let mut reader = Reader { chars: chars_of(pattern), at: 0, groups: 0, sets: Vec::new() };
    let body = reader.alternatives()?;
    if reader.at < reader.chars.len() {
        return refuse("unbalanced parenthesis", &reader.chars, reader.at);
    }
    let mut builder = Builder { programs: vec![Vec::new()] };
    builder.emit(0, Inst::Save(0));
    builder.alternatives(0, &body, &reader.sets);
    builder.emit(0, Inst::Save(1));
    builder.emit(0, Inst::Match);
    Ok(Regex { programs: builder.programs, sets: reader.sets, groups: reader.groups, flags })
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || (c >= '\u{1c}' && c <= '\u{1f}')
}

fn in_set(set: &Set, c: char) -> bool {
    let mut hit = false;
    for item in &set.items {
        let one = match item {
            Item::Range(low, high) => c >= *low && c <= *high,
            Item::Digit(on) => c.is_ascii_digit() == *on,
            Item::Space(on) => is_space(c) == *on,
            Item::Word(on) => is_word(c) == *on,
        };
        if one {
            hit = true;
            break;
        }
    }
    hit != set.negate
}

enum Frame {
    Try(usize, usize),
    Restore(usize, Option<usize>),
}

impl Regex {
    /// How many groups the pattern has.
    pub fn groups(&self) -> usize {
        self.groups
    }

    fn at_boundary(&self, text: &[char], pos: usize) -> bool {
        let before = pos > 0 && is_word(text[pos - 1]);
        let after = pos < text.len() && is_word(text[pos]);
        before != after
    }

    /// Runs one program from `start`. With `end_at`, only a match that ends there counts. Gives where the match ends.
    fn run(&self, program: usize, text: &[char], start: usize, slots: &mut Vec<Option<usize>>, end_at: Option<usize>) -> Option<usize> {
        let code = &self.programs[program];
        let multiline = self.flags & MULTILINE != 0;
        let dotall = self.flags & DOTALL != 0;
        let len = text.len();
        let mut stack: Vec<Frame> = Vec::new();
        stack.push(Frame::Try(0, start));
        while let Some(frame) = stack.pop() {
            let (mut pc, mut pos) = match frame {
                Frame::Restore(slot, old) => {
                    slots[slot] = old;
                    continue;
                }
                Frame::Try(pc, pos) => (pc, pos),
            };
            loop {
                let ok = match &code[pc] {
                    Inst::Char(c) => {
                        if pos < len && text[pos] == *c {
                            pos += 1;
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Any => {
                        if pos < len && (dotall || text[pos] != '\n') {
                            pos += 1;
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Set(k) => {
                        if pos < len && in_set(&self.sets[*k], text[pos]) {
                            pos += 1;
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Split(first, second) => {
                        stack.push(Frame::Try(*second, pos));
                        pc = *first;
                        true
                    }
                    Inst::Jump(to) => {
                        pc = *to;
                        true
                    }
                    Inst::Save(slot) => {
                        stack.push(Frame::Restore(*slot, slots[*slot]));
                        slots[*slot] = Some(pos);
                        pc += 1;
                        true
                    }
                    Inst::LineStart => {
                        if pos == 0 || (multiline && text[pos - 1] == '\n') {
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::LineEnd => {
                        let here = pos == len
                            || (pos + 1 == len && text[pos] == '\n')
                            || (multiline && text[pos] == '\n');
                        if here {
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::TextStart => {
                        if pos == 0 {
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::TextEnd => {
                        if pos == len {
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Boundary(on) => {
                        if self.at_boundary(text, pos) == *on {
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Look { program: inner, ahead, negate, width } => {
                        let mut found = false;
                        let mut inner_slots = slots.clone();
                        if *ahead {
                            found = self.run(*inner, text, pos, &mut inner_slots, None).is_some();
                        } else if pos >= *width {
                            found = self.run(*inner, text, pos - *width, &mut inner_slots, Some(pos)).is_some();
                        }
                        if found != *negate {
                            if found {
                                // A lookaround that holds keeps what its groups took, as in Python.
                                let mut s = 0;
                                while s < slots.len() {
                                    if inner_slots[s] != slots[s] {
                                        stack.push(Frame::Restore(s, slots[s]));
                                        slots[s] = inner_slots[s];
                                    }
                                    s += 1;
                                }
                            }
                            pc += 1;
                            true
                        } else {
                            false
                        }
                    }
                    Inst::Match => {
                        let fits = match end_at {
                            Some(end) => end == pos,
                            None => true,
                        };
                        if fits {
                            return Some(pos);
                        }
                        false
                    }
                };
                if !ok {
                    break;
                }
            }
        }
        None
    }

    fn found(&self, text: &[char], slots: &[Option<usize>]) -> Match {
        let mut spans = Vec::new();
        let mut texts = Vec::new();
        let mut n = 0;
        while n <= self.groups {
            match (slots[2 * n], slots[2 * n + 1]) {
                (Some(a), Some(b)) if a <= b => {
                    spans.push(Some((a, b)));
                    texts.push(Some(piece(text, a, b)));
                }
                _ => {
                    spans.push(None);
                    texts.push(None);
                }
            }
            n += 1;
        }
        Match { start: match spans[0] {
            Some((a, _)) => a,
            None => 0,
        }, end: match spans[0] {
            Some((_, b)) => b,
            None => 0,
        }, spans, texts }
    }

    /// A match that starts at `start`, as `pattern.match(text, start)` gives it; with `whole`, one that ends at the
    /// text's end too (`fullmatch`).
    pub fn match_chars(&self, text: &[char], start: usize, whole: bool) -> Option<Match> {
        let mut slots: Vec<Option<usize>> = vec![None; 2 * self.groups + 2];
        let end_at = if whole { Some(text.len()) } else { None };
        self.run(0, text, start, &mut slots, end_at)?;
        Some(self.found(text, &slots))
    }

    /// The instruction that every match must take its first character by, if there is one: the first of the main
    /// program after the ones that take no character, when it is a character or a set.
    fn first_taken(&self) -> Option<usize> {
        let code = &self.programs[0];
        let mut pc = 0;
        while pc < code.len() {
            match &code[pc] {
                Inst::Save(_) | Inst::LineStart | Inst::LineEnd | Inst::TextStart | Inst::TextEnd | Inst::Boundary(_) => pc += 1,
                Inst::Look { .. } => pc += 1,
                Inst::Char(_) | Inst::Set(_) => return Some(pc),
                _ => return None,
            }
        }
        None
    }

    /// The first match at or after `start`, as `pattern.search(text, start)`. A place whose character can't begin a
    /// match is passed over without running the pattern there; that changes how fast, never what is found.
    pub fn search_chars(&self, text: &[char], start: usize) -> Option<Match> {
        let first = self.first_taken();
        let mut at = start;
        while at <= text.len() {
            let may = match first {
                Some(pc) => at < text.len() && match &self.programs[0][pc] {
                    Inst::Char(c) => text[at] == *c,
                    Inst::Set(k) => in_set(&self.sets[*k], text[at]),
                    _ => true,
                },
                None => true,
            };
            if may {
                if let Some(m) = self.match_chars(text, at, false) {
                    return Some(m);
                }
            }
            at += 1;
        }
        None
    }

    /// `re.match(pattern, text)`.
    pub fn match_at_start(&self, text: &str) -> Option<Match> {
        let chars = chars_of(text);
        self.match_chars(&chars, 0, false)
    }

    /// `re.fullmatch(pattern, text)`.
    pub fn fullmatch(&self, text: &str) -> Option<Match> {
        let chars = chars_of(text);
        self.match_chars(&chars, 0, true)
    }

    /// `re.search(pattern, text)`.
    pub fn search(&self, text: &str) -> Option<Match> {
        let chars = chars_of(text);
        self.search_chars(&chars, 0)
    }

    /// `re.finditer(pattern, text)`: each match that doesn't overlap the one before, from the left. After an empty
    /// match the next is looked for one character on, so that an empty match is never found twice.
    pub fn find_all(&self, text: &str) -> Vec<Match> {
        let chars = chars_of(text);
        let mut out = Vec::new();
        let mut at = 0;
        while at <= chars.len() {
            let Some(m) = self.search_chars(&chars, at) else {
                break;
            };
            at = if m.end > m.start { m.end } else { m.end + 1 };
            out.push(m);
        }
        out
    }

    /// `re.sub(pattern, with, text)`, where `with` gives the text that takes each match's place.
    pub fn sub<F: FnMut(&Match) -> String>(&self, text: &str, mut with: F) -> String {
        let chars = chars_of(text);
        let mut out = String::new();
        let mut last = 0;
        for m in self.find_all(text) {
            out.push_str(&piece(&chars, last, m.start));
            out.push_str(&with(&m));
            last = m.end;
        }
        out.push_str(&piece(&chars, last, chars.len()));
        out
    }

    /// `re.split(pattern, text)`: the texts between the matches. A pattern with groups also gives what each group took
    /// between them, as Python does, with "" where a group took no part.
    pub fn split(&self, text: &str) -> Vec<String> {
        let chars = chars_of(text);
        let mut out = Vec::new();
        let mut last = 0;
        for m in self.find_all(text) {
            out.push(piece(&chars, last, m.start));
            let mut n = 1;
            while n <= self.groups {
                out.push(m.text(n));
                n += 1;
            }
            last = m.end;
        }
        out.push(piece(&chars, last, chars.len()));
        out
    }

    /// `re.findall(pattern, text)` for a pattern without groups: the text of each match.
    pub fn find_texts(&self, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for m in self.find_all(text) {
            out.push(m.text(if self.groups == 1 { 1 } else { 0 }));
        }
        out
    }
}

/// `re.escape(text)`: each character that isn't a letter, a digit or `_` gets a backslash, as Python 3.7 and later
/// escape only the characters that mean something in a pattern.
pub fn escape(text: &str) -> String {
    let special = ['(', ')', '[', ']', '{', '}', '?', '*', '+', '-', '|', '^', '$', '\\', '.', '&', '~', '#', ' ', '\t', '\n', '\r', '\u{b}', '\u{c}'];
    let mut out = String::new();
    for c in text.chars() {
        let mut k = 0;
        while k < special.len() {
            if special[k] == c {
                out.push('\\');
                break;
            }
            k += 1;
        }
        out.push(c);
    }
    out
}

/// A text as its characters, as Python indexes a `str`.
pub fn chars_of(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.chars() {
        out.push(c);
    }
    out
}

/// The characters `chars[a..b]` as a text.
pub fn piece(chars: &[char], a: usize, b: usize) -> String {
    let mut out = String::new();
    let mut k = a;
    while k < b {
        out.push(chars[k]);
        k += 1;
    }
    out
}
