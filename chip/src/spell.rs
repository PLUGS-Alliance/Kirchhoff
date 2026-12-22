//! Spells the program out: each plain stretch of it as a function of this crate, `native.rs`.
//!
//! `Chip::dash` looks at each instruction anew each time that it comes by. A function has done all of that looking already, when it was
//! written. Both do the same to the chip. The functions are made from the very list that `dash` goes through, so a stretch ends and an
//! instruction is left to `one` at the same places.
//!
//! What is spelled out holds for one image alone, and the chip compares: with any other image, or with one that something wrote to, it
//! goes back to `dash`.

use crate::decode::Kind;
use crate::quick::{Quick, What, SINK};
use crate::{Chip, FLASH};

/// The most instructions in one function.
const MOST: usize = 48;
/// So often `one` had to take a load or a store in the runs that `spell` looks at before a piece no longer tries it.
const OFTEN: u32 = 200;
/// What a jump that is taken costs on top.
const JUMPS_CYCLES: u64 = 3;

/// One function on its way to being written.
struct Page {
    text: String,
    /// The name of what each register holds, and whether that is new since the function began.
    names: Vec<String>,
    fresh: [bool; 16],
    read: [bool; 16],
    /// The same for the flags: negative, zero, carry, over.
    flags: Vec<String>,
    turned: [bool; 4],
    asked: [bool; 4],
    count: usize,
    /// How often it lets the stack grow, and with which instruction.
    pushes: u32,
    push_at: u32,
}

const FLAGS: [&str; 4] = ["negative", "zero", "carry", "over"];

impl Page {
    fn new() -> Page {
        let mut names = Vec::new();
        for k in 0..16 {
            names.push(format!("r{}", k));
        }
        let mut flags = Vec::new();
        for name in FLAGS {
            flags.push(String::from(name));
        }
        Page { text: String::new(), names, fresh: [false; 16], read: [false; 16], flags, turned: [false; 4], asked: [false; 4], count: 0, pushes: 0, push_at: 0 }
    }

    fn line(&mut self, text: &str) {
        self.text.push_str("    ");
        self.text.push_str(text);
        self.text.push('\n');
    }

    /// What a register holds now.
    fn of(&mut self, k: u8) -> String {
        let k = k as usize & 15;
        if !self.fresh[k] {
            self.read[k] = true;
        }
        self.names[k].clone()
    }

    fn flag(&mut self, k: usize) -> String {
        if !self.turned[k] {
            self.asked[k] = true;
        }
        self.flags[k].clone()
    }

    fn name(&mut self) -> String {
        self.count += 1;
        format!("x{}", self.count)
    }

    /// A register gets a new value, or keeps its old one if a condition fails.
    fn gets(&mut self, k: u8, when: &Option<String>, value: &str) {
        if k == SINK {
            return;
        }
        let name = self.name();
        let text = match when {
            Some(when) => {
                let old = self.of(k);
                format!("let {}: u32 = if {} {{ {} }} else {{ {} }};", name, when, value, old)
            }
            None => format!("let {}: u32 = {};", name, value),
        };
        self.line(&text);
        self.names[k as usize & 15] = name;
        self.fresh[k as usize & 15] = true;
    }

    fn sets(&mut self, k: usize, when: &Option<String>, value: &str) {
        let name = self.name();
        let text = match when {
            Some(when) => {
                let old = self.flag(k);
                format!("let {}: bool = if {} {{ {} }} else {{ {} }};", name, when, value, old)
            }
            None => format!("let {}: bool = {};", name, value),
        };
        self.line(&text);
        self.flags[k] = name;
        self.turned[k] = true;
    }

    fn marks(&mut self, when: &Option<String>, word: &str) {
        self.sets(0, when, &format!("{} >> 31 == 1", word));
        self.sets(1, when, &format!("{} == 0", word));
    }

    /// Whether a condition holds, in the words of `Chip::passes`.
    fn passes(&mut self, cond: u8) -> String {
        let yes = match cond >> 1 {
            0 => self.flag(1),
            1 => self.flag(2),
            2 => self.flag(0),
            3 => self.flag(3),
            4 => format!("({} && !{})", self.flag(2), self.flag(1)),
            5 => format!("({} == {})", self.flag(0), self.flag(3)),
            6 => format!("(!{} && {} == {})", self.flag(1), self.flag(0), self.flag(3)),
            _ => String::from("true"),
        };
        if cond & 1 == 1 && cond >> 1 != 7 { format!("!{}", yes) } else { yes }
    }

    /// Puts back what is new, for whoever goes on from here.
    fn back(&self) -> String {
        let mut text = String::new();
        for k in 0..15 {
            if self.fresh[k] {
                text.push_str(&format!("c.r[{}] = {}; ", k, self.names[k]));
            }
        }
        for k in 0..4 {
            if self.turned[k] {
                text.push_str(&format!("c.{} = {}; ", FLAGS[k], self.flags[k]));
            }
        }
        text
    }
}

fn swung(value: &str, shift: u8, by: u8) -> String {
    match shift {
        0 => format!("({} << {})", value, by),
        1 => format!("({} >> {})", value, by),
        2 => format!("(({} as i32 >> {}) as u32)", value, by),
        _ => format!("{}.rotate_right({})", value, by),
    }
}

/// What came of spelling out one instruction.
enum Then {
    On,
    /// The function ends, and the next one begins at a place that is known, or that is in a register.
    To(u32),
    Away(String),
}

struct Spot {
    /// The cycles from the function's start to this instruction, without its wait for the flash, and the instructions before it.
    begins: u64,
    nth: u64,
    slot: usize,
    /// The line of the flash that is open in front of it.
    line: u32,
    /// The name of the cycles that were saved before it, if there are any.
    less: Option<String>,
}

impl Spot {
    fn at(&self, cycles: u64) -> String {
        match &self.less {
            Some(less) => format!("{} - {}", cycles, less),
            None => format!("{}", cycles),
        }
    }
}

/// The end of a function, or a way out in the middle of it: puts everything back, and says where it goes on.
fn leaves(page: &Page, cycles: &str, began: &str, count: u64, line: u32, next: &str) -> String {
    format!("{}return c.over({}, {}, {}, {}, {});", page.back(), cycles, began, count, line, next)
}

fn spell_one(page: &mut Page, q: &Quick, when: &Option<String>, spot: &Spot, before: &Spot, next: u32) -> Then {
    let d = q.d;
    // A way out in front of this instruction, which `one` then takes.
    let away = |page: &Page| {
        if spot.nth == 0 { format!("return c.stay({});", spot.slot) } else { leaves(page, &spot.at(spot.begins), &before.at(before.begins), spot.nth, spot.line, &format!("{} | LEFT", spot.slot)) }
    };
    let sum = |page: &mut Page, a: String, b: String, carry: String, flags: bool| {
        if !flags {
            let value = match carry.as_str() {
                "false" => format!("{}.wrapping_add({})", a, b),
                "true" => format!("{}.wrapping_add({}).wrapping_add(1)", a, b),
                _ => format!("{}.wrapping_add({}).wrapping_add({} as u32)", a, b, carry),
            };
            page.gets(d, when, &value);
            return;
        }
        let (a_, b_, wide, word) = (page.name(), page.name(), page.name(), page.name());
        page.line(&format!("let ({}, {}): (u32, u32) = ({}, {});", a_, b_, a, b));
        page.line(&format!("let {}: u64 = {} as u64 + {} as u64 + {} as u64;", wide, a_, b_, carry));
        page.line(&format!("let {}: u32 = {} as u32;", word, wide));
        page.marks(when, &word);
        page.sets(2, when, &format!("{} >> 32 != 0", wide));
        page.sets(3, when, &format!("({} ^ {}) & ({} ^ {}) & 0x8000_0000 != 0", a_, word, b_, word));
        page.gets(d, when, &word);
    };
    let imm = format!("{:#x}", q.imm);
    match q.what {
        What::When | What::Slow | What::Pass => {}
        What::Mov => page.gets(d, when, &imm),
        What::MovS => {
            page.sets(0, when, if q.imm >> 31 == 1 { "true" } else { "false" });
            page.sets(1, when, if q.imm == 0 { "true" } else { "false" });
            page.gets(d, when, &imm);
        }
        What::MovR => {
            let m = page.of(q.m);
            page.gets(d, when, &m);
        }
        What::MovRS => {
            let m = page.of(q.m);
            page.marks(when, &m);
            page.gets(d, when, &m);
        }
        What::MovTop => {
            let old = page.of(d);
            page.gets(d, when, &format!("{} & 0xFFFF | {:#x}", old, q.imm << 16));
        }
        What::Shift => {
            let m = page.of(q.m);
            page.gets(d, when, &swung(&m, q.a, q.by));
        }
        What::ShiftS => {
            let m = page.of(q.m);
            let word = page.name();
            page.line(&format!("let {}: u32 = {};", word, swung(&m, q.a, q.by)));
            let by = if q.a == 0 { 32 - q.by } else { q.by - 1 };
            page.sets(2, when, &format!("{} >> {} & 1 == 1", m, by));
            page.marks(when, &word);
            page.gets(d, when, &word);
        }
        What::MvnR => {
            let m = page.of(q.m);
            page.gets(d, when, &format!("!{}", m));
        }
        What::AddI | What::AddIS => {
            let n = page.of(q.n);
            sum(page, n, imm, String::from("false"), q.what == What::AddIS);
        }
        What::AddR | What::AddRS => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            sum(page, n, m, String::from("false"), q.what == What::AddRS);
        }
        What::AddShift => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("{}.wrapping_add({})", n, swung(&m, q.a, q.by)));
        }
        What::SubI => {
            let n = page.of(q.n);
            page.gets(d, when, &format!("{}.wrapping_sub({})", n, imm));
        }
        What::SubIS => {
            let n = page.of(q.n);
            sum(page, n, format!("{:#x}", !q.imm), String::from("true"), true);
        }
        What::SubR => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("{}.wrapping_sub({})", n, m));
        }
        What::SubRS => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            sum(page, n, format!("!{}", m), String::from("true"), true);
        }
        What::SubShift => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("{}.wrapping_sub({})", n, swung(&m, q.a, q.by)));
        }
        What::SubShiftS => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            sum(page, n, format!("!{}", swung(&m, q.a, q.by)), String::from("true"), true);
        }
        What::RsbI => {
            let n = page.of(q.n);
            page.gets(d, when, &format!("{}u32.wrapping_sub({})", imm, n));
        }
        What::RsbIS => {
            let n = page.of(q.n);
            sum(page, format!("(!{})", n), imm, String::from("true"), true);
        }
        What::AdcI | What::AdcIS => {
            let (n, carry) = (page.of(q.n), page.flag(2));
            sum(page, n, imm, carry, q.what == What::AdcIS);
        }
        What::AdcR | What::AdcRS => {
            let (n, m, carry) = (page.of(q.n), page.of(q.m), page.flag(2));
            sum(page, n, m, carry, q.what == What::AdcRS);
        }
        What::SbcR | What::SbcRS => {
            let (n, m, carry) = (page.of(q.n), page.of(q.m), page.flag(2));
            sum(page, n, format!("!{}", m), carry, q.what == What::SbcRS);
        }
        What::SbcShift => {
            let (n, m, carry) = (page.of(q.n), page.of(q.m), page.flag(2));
            sum(page, n, format!("!{}", swung(&m, q.a, q.by)), carry, false);
        }
        What::AndI | What::BicI | What::OrrI => {
            let n = page.of(q.n);
            let value = match q.what {
                What::AndI => format!("{} & {}", n, imm),
                What::BicI => format!("{} & {:#x}", n, !q.imm),
                _ => format!("{} | {}", n, imm),
            };
            page.gets(d, when, &value);
        }
        What::AndR | What::OrrR | What::EorR | What::AndRS | What::OrrRS | What::EorRS => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            let sign = match q.what {
                What::AndR | What::AndRS => "&",
                What::OrrR | What::OrrRS => "|",
                _ => "^",
            };
            let word = page.name();
            page.line(&format!("let {}: u32 = {} {} {};", word, n, sign, m));
            if q.what == What::AndRS || q.what == What::OrrRS || q.what == What::EorRS {
                page.marks(when, &word);
            }
            page.gets(d, when, &word);
        }
        What::OrrShift => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("{} | {}", n, swung(&m, q.a, q.by)));
        }
        What::Mul => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("{}.wrapping_mul({})", n, m));
        }
        What::Mla | What::Mls => {
            let (n, m, a) = (page.of(q.n), page.of(q.m), page.of(q.a));
            page.gets(d, when, &if q.what == What::Mla { format!("{}.wrapping_mul({}).wrapping_add({})", n, m, a) } else { format!("{}.wrapping_sub({}.wrapping_mul({}))", a, n, m) });
        }
        What::Umull | What::Umlal => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            let wide = page.name();
            if q.what == What::Umull {
                page.line(&format!("let {} = ({} as u64).wrapping_mul({} as u64);", wide, n, m));
            } else {
                let (high, low) = (page.of(d), page.of(q.a));
                page.line(&format!("let {} = ({} as u64).wrapping_mul({} as u64).wrapping_add(({} as u64) << 32 | {} as u64);", wide, n, m, high, low));
            }
            page.gets(q.a, when, &format!("{} as u32", wide));
            page.gets(d, when, &format!("({} >> 32) as u32", wide));
        }
        What::Udiv => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("if {} == 0 {{ 0 }} else {{ {} / {} }}", m, n, m));
        }
        What::Clz => {
            let m = page.of(q.m);
            page.gets(d, when, &format!("{}.leading_zeros()", m));
        }
        What::Qadd | What::Qsub => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            page.gets(d, when, &format!("({} as i32).saturating_{}({} as i32) as u32", m, if q.what == What::Qadd { "add" } else { "sub" }, n));
        }
        What::Bfi => {
            let old = page.of(d);
            let value = if q.a == 1 {
                format!("{} & {:#x}", old, !q.imm)
            } else {
                let n = page.of(q.n);
                format!("{} & {:#x} | {} << {} & {:#x}", old, !q.imm, n, q.by & 31, q.imm)
            };
            page.gets(d, when, &value);
        }
        What::Ubfx => {
            let n = page.of(q.n);
            page.gets(d, when, &format!("{} >> {} & {:#x}", n, q.by & 31, q.imm));
        }
        What::Uxtb | What::Uxth => {
            let m = page.of(q.m);
            page.gets(d, when, &format!("{} & {}", m, if q.what == What::Uxtb { "0xFF" } else { "0xFFFF" }));
        }
        What::TurnLeft | What::TurnRight => {
            let (n, m) = (page.of(q.n), page.of(q.m));
            let by = page.name();
            page.line(&format!("let {}: u32 = {} & 255;", by, m));
            page.gets(d, when, &format!("if {} < 32 {{ {} {} {} }} else {{ 0 }}", by, n, if q.what == What::TurnLeft { "<<" } else { ">>" }, by));
        }
        What::Ldr | What::LdrAt | What::Ldrb | What::Ldrh => {
            let n = page.of(q.n);
            let at = if q.what == What::LdrAt {
                let m = page.of(q.m);
                format!("{}.wrapping_add({})", n, if q.by & 31 == 0 { m } else { format!("({} << {})", m, q.by & 31) })
            } else if q.imm == 0 {
                n
            } else {
                format!("{}.wrapping_add({})", n, imm)
            };
            let how = match q.what {
                What::Ldrb => "byte_in",
                What::Ldrh => "half_in",
                _ => "word_at",
            };
            let out = away(page);
            let value = page.name();
            match when {
                // A load that isn't done keeps what was there.
                Some(when) => {
                    let old = page.of(d);
                    let out = away(page);
                    page.line(&format!("let {}: u32 = if {} {{ match c.{}({}) {{ Some(word) => word, None => {{ {} }} }} }} else {{ {} }};", value, when, how, at, out, old));
                }
                None => page.line(&format!("let {}: u32 = match c.{}({}) {{ Some(word) => word, None => {{ {} }} }};", value, how, at, out)),
            }
            page.gets(d, &None, &value);
        }
        What::Str | What::StrAt | What::Strb | What::Strh => {
            let (n, value) = (page.of(q.n), page.of(d));
            let at = if q.what == What::StrAt {
                let m = page.of(q.m);
                format!("{}.wrapping_add({})", n, if q.by & 31 == 0 { m } else { format!("({} << {})", m, q.by & 31) })
            } else {
                format!("{}.wrapping_add({})", n, imm)
            };
            let how = match q.what {
                What::Strb => "keep_byte",
                What::Strh => "keep_half",
                _ => "keep_word",
            };
            let out = away(page);
            let test = match when {
                Some(when) => format!("{} && !c.{}({}, {})", when, how, at, value),
                None => format!("!c.{}({}, {})", how, at, value),
            };
            page.line(&format!("if {} {{ {} }}", test, out));
        }
        What::Ldrd => {
            let n = page.of(q.n);
            let (at, one, two) = (page.name(), page.name(), page.name());
            let out = away(page);
            page.line(&format!("let {}: u32 = {}.wrapping_add({});", at, n, imm));
            page.line(&format!("let ({}, {}) = match (c.word_at({}), c.word_at({}.wrapping_add(4))) {{ (Some(one), Some(two)) => (one, two), _ => {{ {} }} }};", one, two, at, at, out));
            page.gets(d, &None, &one);
            page.gets(q.a, &None, &two);
        }
        What::Strd => {
            let (n, one, two) = (page.of(q.n), page.of(d), page.of(q.a));
            let out = away(page);
            page.line(&format!("if !c.keep_two({}.wrapping_add({}), {}, {}) {{ {} }}", n, imm, one, two, out));
        }
        What::Push => {
            let (sp, at) = (page.of(13), page.name());
            let out = away(page);
            page.line(&format!("let {}: u32 = {}.wrapping_sub({});", at, sp, 4 * q.a as u32));
            page.line(&format!("if !c.room({}, {}) {{ {} }}", at, 4 * q.a as u32, out));
            let mut to = 0;
            for k in 0..15u8 {
                if q.imm >> k & 1 == 1 {
                    let value = page.of(k);
                    page.line(&format!("c.put_word({}.wrapping_add({}), {});", at, to, value));
                    to += 4;
                }
            }
            page.gets(13, &None, &at);
            page.line(&format!("c.deeper({});", at));
            page.pushes += 1;
            page.push_at = spot.nth as u32;
        }
        What::Pop => {
            let (sp, all) = (page.of(13), page.name());
            let out = away(page);
            let words = q.a as usize;
            page.line(&format!("let {} = match c.words_at::<{}>({}) {{ Some(words) => words, None => {{ {} }} }};", all, words, sp, out));
            let returns = q.imm >> 15 & 1 == 1;
            if returns {
                page.line(&format!("if {}[{}] >= {:#x} {{ {} }}", all, words - 1, 0xFFFF_FFE0u32, out));
            }
            page.gets(13, &None, &format!("{}.wrapping_add({})", sp, 4 * words));
            let mut from = 0;
            for k in 0..15u8 {
                if q.imm >> k & 1 == 1 {
                    page.gets(k, &None, &format!("{}[{}]", all, from));
                    from += 1;
                }
            }
            if returns {
                return Then::Away(format!("({}[{}].wrapping_sub({:#x}) >> 1)", all, words - 1, FLASH));
            }
        }
        What::Jump => return Then::To(q.imm),
        What::Call => {
            page.gets(14, &None, &format!("{:#x}", (FLASH + 2 * next) | 1));
            return Then::To(q.imm);
        }
        What::Leave => {
            let to = page.of(q.m);
            let out = away(page);
            page.line(&format!("if {} >= {:#x} {{ {} }}", to, 0xFFFF_FFE0u32, out));
            return Then::Away(format!("({}.wrapping_sub({:#x}) >> 1)", to, FLASH));
        }
        What::Zero | What::NotZero => {}
    }
    Then::On
}

impl Chip {
    /// The program, spelled out: the source of `native.rs`, for the flash's waits of now.
    ///
    /// `taken` says how often `one` had to take each instruction in some runs, and then how often a stretch was made ready there. A load or a
    /// store that is plain in itself, but goes to a part's register, ends its piece, so that a piece begins right after it. Only what those
    /// runs came by is spelled out. Behind a call that never returns there may be numbers, and read as instructions they would even
    /// spoil the ones behind them.
    pub fn spell(&mut self, taken: &[u32]) -> String {
        let slots = self.ops.len();
        let waits = self.clocks.waits() as u64;
        let mut known = vec![false; slots];
        let mut left = Vec::new();
        let mut real = vec![false; slots];
        for start in 0..slots {
            if taken[start] == 0 && taken[slots + start] == 0 {
                continue;
            }
            if taken[start] > 0 {
                left.push(start);
            }
            let mut slot = start;
            loop {
                let (list, next) = self.plain(slot);
                real[slot] = true;
                let (Some(q), Some(next)) = (list.last(), next) else {
                    break;
                };
                let ends = match q.what {
                    What::Jump | What::Call | What::Leave | What::Zero | What::NotZero => true,
                    What::Pop => q.imm >> 15 & 1 == 1,
                    _ => false,
                };
                slot = next as usize;
                if ends || slot >= slots {
                    break;
                }
            }
        }
        let mut pages = String::new();
        let mut rows = String::new();
        let mut heads = vec![0u32; slots];
        let mut count = 0;
        let mut sets = Vec::new();
        // What no piece reaches, a jump by a table or an exception does. Its first instruction is then the first one that is left over.
        let mut covered = vec![false; slots];
        let mut over = 0;
        loop {
            let start = match left.pop() {
                Some(start) => start,
                None => {
                    while over < slots && (covered[over] || !real[over]) {
                        over += 1;
                    }
                    if over == slots {
                        break;
                    }
                    over
                }
            };
            if start < slots {
                covered[start] = true;
            }
            if start >= slots || known[start] || !real[start] {
                continue;
            }
            known[start] = true;
            let mut page = Page::new();
            let mut offsets: Vec<u64> = Vec::new();
            let mut line = start as u32 >> 2;
            let mut spot = Spot { begins: 0, nth: 0, slot: start, line, less: None };
            let mut before = Spot { begins: 0, nth: 0, slot: start, line, less: None };
            let mut end = String::new();
            let mut leaves_there = false;
            loop {
                let slot = spot.slot;
                let (list, next) = self.plain(slot);
                if slot < slots && self.ops[slot].kind == Kind::It && !sets.contains(&slot) {
                    sets.push(slot);
                }
                let Some(next) = next else {
                    break;
                };
                let Some(q) = list.last().filter(|_| taken[slot] < OFTEN) else {
                    // Not plain, or it seldom goes to RAM: `one` takes it, and what comes after it begins anew.
                    left.push(next as usize);
                    leaves_there = true;
                    break;
                };
                let when = if list.len() == 2 { Some(list[0].by) } else { None };
                let jumps = match q.what {
                    What::Jump | What::Call | What::Leave | What::Zero | What::NotZero => true,
                    What::Pop => q.imm >> 15 & 1 == 1,
                    _ => false,
                };
                // What is rare under a condition is left to `dash`.
                let odd = when.is_some() && match q.what {
                    What::Push | What::Pop | What::Ldrd | What::Strd | What::Umull | What::Umlal | What::Call | What::Leave | What::Zero | What::NotZero => true,
                    _ => false,
                };
                // Inside a piece the chip has to be able to say when each instruction began and how far down the stack was. So it ends after
                // an instruction whose cycles depend on a condition, and in front of a second one that lets the stack grow.
                let cut = spot.less.is_some() || page.pushes > 0 && q.what == What::Push;
                if odd || cut || offsets.len() >= MOST {
                    left.push(if odd { next as usize } else { slot });
                    break;
                }
                let when = match when {
                    Some(cond) => Some(page.passes(cond)),
                    None => None,
                };
                let wait = if slot as u32 >> 2 != line { waits } else { 0 };
                offsets.push(spot.begins);
                covered[slot] = true;
                line = slot as u32 >> 2;
                let after = spot.begins + wait + q.cost as u64;
                let nth = spot.nth + 1;
                let mut less = spot.less.clone();
                if jumps {
                    let (far, began) = (spot.at(after + JUMPS_CYCLES), spot.at(spot.begins));
                    let test = match (&when, q.what) {
                        (_, What::Zero) => Some(format!("{} == 0", page.of(q.n))),
                        (_, What::NotZero) => Some(format!("{} != 0", page.of(q.n))),
                        (Some(when), _) => Some(when.clone()),
                        _ => None,
                    };
                    if let Some(test) = test {
                        let out = leaves(&page, &far, &began, nth, 0, &format!("@{}@", q.imm));
                        page.line(&format!("if {} {{ {} }}", test, out));
                        left.push(q.imm as usize);
                    } else {
                        if q.what == What::Call {
                            left.push(next as usize);
                        }
                        let to = match spell_one(&mut page, q, &when, &spot, &before, next) {
                            Then::To(to) => {
                                left.push(to as usize);
                                format!("@{}@", to)
                            }
                            Then::Away(to) => to,
                            Then::On => String::from("0"),
                        };
                        end = leaves(&page, &far, &began, nth, 0, &to);
                        break;
                    }
                } else {
                    spell_one(&mut page, q, &when, &spot, &before, next);
                    if let (Some(when), true) = (&when, q.cost > 1) {
                        // It takes fewer cycles if it isn't done.
                        let name = page.name();
                        let old = match &less {
                            Some(old) => old.clone(),
                            None => String::from("0u64"),
                        };
                        page.line(&format!("let {} = {} + if {} {{ 0 }} else {{ {} }};", name, old, when, q.cost - 1));
                        less = Some(name);
                    }
                }
                before = Spot { begins: spot.begins, nth: spot.nth, slot, line: spot.line, less: spot.less.clone() };
                spot = Spot { begins: after, nth, slot: next as usize, line, less };
            }
            if offsets.is_empty() {
                continue;
            }
            if end.is_empty() {
                let next = if leaves_there { format!("{} | LEFT", spot.slot) } else { format!("@{}@", spot.slot) };
                end = leaves(&page, &spot.at(spot.begins), &before.at(before.begins), spot.nth, line, &next);
                left.push(spot.slot);
            }
            count += 1;
            heads[start] = count;
            let last = offsets[offsets.len() - 1];
            pages.push_str(&format!("\nfn at_{:x}(c: &mut Chip) -> u32 {{\n", FLASH as usize + 2 * start));
            for k in 0..15 {
                if page.read[k] {
                    pages.push_str(&format!("    let r{} = c.r[{}];\n", k, k));
                }
            }
            for k in 0..4 {
                if page.asked[k] {
                    pages.push_str(&format!("    let {} = c.{};\n", FLAGS[k], FLAGS[k]));
                }
            }
            pages.push_str(&page.text);
            pages.push_str("    ");
            pages.push_str(end.strip_prefix("return ").unwrap_or(&end).trim_end_matches(';'));
            pages.push_str("\n}\n");
            rows.push_str(&format!("    Piece {{ run: at_{:x}, begins: &{:?}, last: {}, line: {}, slot: {}, push_at: {} }},\n",
                FLASH as usize + 2 * start, offsets, last, (FLASH >> 3) + (start as u32 >> 2), start, if page.pushes == 1 { page.push_at } else { 99 }));
        }
        let mut text = String::from("//! Made by the station `spell` from the firmware's image: see `spell.rs`. Don't edit it.\n\nuse crate::piece::{Piece, KNOWN, LEFT};\nuse crate::Chip;\n\n");
        text.push_str(&format!("pub(crate) const IMAGE: u64 = {:#x};\npub(crate) const WAITS: u64 = {};\n\n", self.image(), waits));
        text.push_str(&format!("/// Where an instruction sets conditions for the next ones.\npub(crate) static SETS: [u16; {}] = {:?};\n\n", sets.len(), sets));
        text.push_str(&format!("pub(crate) static HEADS: [u16; {}] = {:?};\n\npub(crate) static PIECES: [Piece; {}] = [\n{}];\n", slots, heads, count, rows));
        // Between two of these signs stands a place that the program goes on at. If a piece begins there, its number saves looking for it.
        for (k, part) in pages.split('@').enumerate() {
            match part.parse::<usize>() {
                Ok(slot) if k % 2 == 1 => text.push_str(&if slot < slots && heads[slot] != 0 { format!("{} | KNOWN", heads[slot] - 1) } else { format!("{}", slot) }),
                _ => text.push_str(part),
            }
        }
        text
    }
}
