use pyjson::Value;

use crate::flat::{jumps, Graph};
use crate::predict::{holm, predict, Item};
use crate::{answer, board, code, nets, Reading};

fn value(readings: &Vec<Reading>, name: &str) -> f64 {
    for reading in readings {
        if reading.name == name {
            return reading.value.unwrap_or(-1.0);
        }
    }
    -2.0
}

fn read(text: &str) -> Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(why) => panic!("{}", why.text()),
    }
}

fn list(text: &str) -> nets::NetList {
    match nets::read(&read(text)) {
        Ok(list) => list,
        Err(why) => panic!("{}", why),
    }
}

/// Two-pin parts, one for each pair of nets.
fn two_pins(pairs: &Vec<(usize, usize)>) -> nets::NetList {
    let mut parts = Vec::new();
    let mut most = 0;
    for (a, b) in pairs {
        parts.push(nets::Part { name: String::new(), kind: String::from("resistor"), pins: vec![*a, *b] });
        most = most.max(a + 1).max(b + 1);
    }
    nets::NetList { parts, nets: (0..most).map(|n| format!("N{}", n)).collect() }
}

/// Three chips that all share the same three nets: K3,3.
#[test]
fn three_chips_on_three_nets_are_not_flat() {
    let pins = r#"{"1": "A", "2": "B", "3": "C"}"#;
    let text = format!(r#"{{"parts": {{"U1": {{"type": "x", "pins": {0}}}, "U2": {{"type": "x", "pins": {0}}}, "U3": {{"type": "x", "pins": {0}}}}}}}"#, pins);
    let all = nets::measure(&list(&text), 1);
    assert!(value(&all, "flat") == 0.0);
    assert!(value(&all, "jumps") == 1.0);
    let jumps = all.iter().find(|r| r.name == "jumps").unwrap();
    assert!(jumps.low == Some(1.0) && jumps.mark == "K");
    // 9 joins, 6 points, 1 piece.
    assert!(value(&all, "loops") == 4.0);
    assert!(value(&all, "kinds") == 1.0);
}

/// A part between each two of five nets: K5, with a point in the middle of every join.
#[test]
fn five_nets_each_joined_to_each_are_not_flat() {
    let mut pairs = Vec::new();
    for a in 0..5 {
        for b in 0..a {
            pairs.push((a, b));
        }
    }
    let whole = two_pins(&pairs).graph();
    assert!(!whole.flat());
    let found = jumps(&whole, 1);
    assert!(found.least == 1 && found.most == 1);
    pairs.pop();
    assert!(two_pins(&pairs).graph().flat());
}

/// Petersen's graph has no five points each near each, yet it isn't flat; two joins have to go.
#[test]
fn petersen_is_not_flat() {
    let mut pairs = Vec::new();
    for i in 0..5 {
        pairs.push((i, (i + 1) % 5));
        pairs.push((i, i + 5));
        pairs.push((i + 5, (i + 2) % 5 + 5));
    }
    let graph = two_pins(&pairs).graph();
    assert!(!graph.flat());
    let found = jumps(&graph, 1);
    assert!(found.least >= 1 && found.most == 2);
}

#[test]
fn a_ladder_and_a_chain_are_flat() {
    let mut rungs = Vec::new();
    for i in 0..12 {
        rungs.push((2 * i, 2 * i + 1));
        if i > 0 {
            rungs.push((2 * i - 2, 2 * i));
            rungs.push((2 * i - 1, 2 * i + 1));
        }
    }
    let ladder = two_pins(&rungs);
    assert!(ladder.graph().flat());
    assert!(value(&nets::measure(&ladder, 1), "loops") == 11.0);
    let chain: Vec<(usize, usize)> = (0..20).map(|i| (i, i + 1)).collect();
    let all = nets::measure(&two_pins(&chain), 1);
    assert!(value(&all, "loops") == 0.0 && value(&all, "jumps") == 0.0);
    assert!(value(&all, "cut") == 1.0);
}

/// A cube and a wheel are flat, and a grid of 5 by 5 is too: many faces, so the walk has to choose well.
#[test]
fn a_grid_is_flat_and_one_far_join_spoils_it() {
    let mut pairs = Vec::new();
    for y in 0..5 {
        for x in 0..5 {
            if x < 4 {
                pairs.push((5 * y + x, 5 * y + x + 1));
            }
            if y < 4 {
                pairs.push((5 * y + x, 5 * y + x + 5));
            }
        }
    }
    assert!(two_pins(&pairs).graph().flat());
    pairs.push((6, 18));
    assert!(!two_pins(&pairs).graph().flat());
}

/// A bridge rectifier with its capacitor and load: 6 parts on 4 nets, 12 joins, so 12 - 10 + 1 loops.
#[test]
fn the_loops_of_a_rectifier() {
    let text = r#"{"design": {"parts": {
        "D1": {"type": "diode", "value": "1N4007", "pins": {"A": "L", "K": "P"}},
        "D2": {"type": "diode", "value": "1N4007", "pins": {"A": "N", "K": "P"}},
        "D3": {"type": "diode", "value": "1N4007", "pins": {"A": "G", "K": "L"}},
        "D4": {"type": "diode", "value": "1N4007", "pins": {"A": "G", "K": "N"}},
        "C1": {"type": "capacitor", "value": "10 uF", "pins": {"1": "P", "2": "G"}},
        "R1": {"type": "resistor", "value": "1 kohm", "pins": {"1": "P", "2": "G", "3": null}}}}}"#;
    let all = nets::measure(&list(text), 1);
    assert!(value(&all, "parts") == 6.0 && value(&all, "nets") == 4.0 && value(&all, "pins") == 12.0);
    assert!(value(&all, "loops") == 3.0);
    assert!(value(&all, "kinds") == 3.0);
    assert!(value(&all, "widest_net") == 4.0 && value(&all, "pins_per_net") == 3.0);
    assert!(value(&all, "flat") == 1.0);
    // Six parts are too few for Rent's rule.
    assert!(value(&all, "rent") == -1.0);
}

/// Two knots of six nets, each net joined to each, and one net's worth of joint between them.
#[test]
fn two_knots_on_one_net_part_there() {
    let mut pairs = Vec::new();
    for knot in 0..2 {
        for a in 0..6 {
            for b in 0..a {
                pairs.push((5 * knot + a, 5 * knot + b));
            }
        }
    }
    let list = two_pins(&pairs);
    assert!(list.nets.len() == 11 && list.parts.len() == 30);
    assert!(value(&nets::measure(&list, 1), "cut") == 1.0);
}

#[test]
fn rent_answers_from_enough_parts() {
    // A square sheet of 8 by 8 nets joined to their neighbours: the nets on a block's edge grow as about its root.
    let mut pairs = Vec::new();
    for y in 0..8 {
        for x in 0..8 {
            if x < 7 {
                pairs.push((8 * y + x, 8 * y + x + 1));
            }
            if y < 7 {
                pairs.push((8 * y + x, 8 * y + x + 8));
            }
        }
    }
    let all = nets::measure(&two_pins(&pairs), 1);
    let rent = value(&all, "rent");
    assert!(rent > 0.2 && rent < 0.8);
}

/// Forty groups of six; in each the bad half has the greater `planted`, and `noise` knows nothing.
fn table(planted: bool) -> Vec<Item> {
    let mut dice = layout::Dice::new(7);
    let mut items = Vec::new();
    for group in 0..40 {
        for i in 0..6 {
            let bad = i % 2 == 1;
            let size = 20.0 + dice.below(3) as f64;
            let push = if planted && bad { 3.0 } else { 0.0 };
            items.push(Item {
                group: format!("{}", group),
                outcome: if bad { 1.0 } else { 0.0 },
                measures: vec![
                    (String::from("parts"), size),
                    (String::from("planted"), dice.below(5) as f64 + push),
                    (String::from("noise"), dice.below(1000) as f64),
                ],
            });
        }
    }
    items
}

#[test]
fn a_planted_effect_is_found_and_noise_is_not() {
    let Ok(report) = predict(&table(true), "parts", 1) else {
        panic!("no report");
    };
    assert!(report.items == 240 && report.bad == 120 && report.groups == 40 && report.mixed == 40);
    for line in &report.lines {
        let Some(all) = &line.all else {
            panic!("no pairs");
        };
        assert!(all.pairs == 360);
        let Some((low, high)) = all.range else {
            panic!("no range");
        };
        if line.name.as_str() == "planted" {
            // Of the 25 pairs of draws, 3 + a > b in 22 and 3 + a = b in 2.
            assert!((all.share - 0.92).abs() < 0.04 && all.p < 0.001 && low > 0.5);
            let Some(same) = &line.same_size else {
                panic!("no pairs of one size");
            };
            assert!(same.share > 0.8 && same.p < 0.001);
        } else {
            // One table in 20 has an interval that misses a half by chance, so this asks for no more than closeness.
            // 300 such tables, run by hand on 22 December 2026, had p under 0.05 in 3 to 6 % and an interval that held
            // the truth in 93 to 97 %.
            assert!(all.p > 0.001 && (all.share - 0.5).abs() < 0.1 && low < high);
        }
    }
    let Ok(none) = predict(&table(false), "parts", 1) else {
        panic!("no report");
    };
    assert!(none.lines.iter().all(|line| line.all.as_ref().map_or(false, |f| f.p > 0.001)));
}

/// A measure that is only size in another unit says nothing among items of one size.
#[test]
fn a_twin_of_size_adds_nothing() {
    let mut items = Vec::new();
    for group in 0..10 {
        for i in 0..6 {
            let size = if i < 3 { 20.0 } else { 40.0 };
            let bad = i >= 3 || i == 0;
            items.push(Item {
                group: format!("{}", group),
                outcome: if bad { 1.0 } else { 0.0 },
                measures: vec![(String::from("parts"), size), (String::from("pins"), 2.0 * size)],
            });
        }
    }
    let Ok(report) = predict(&items, "parts", 1) else {
        panic!("no report");
    };
    for line in &report.lines {
        assert!(line.all.as_ref().map_or(false, |f| f.share > 0.8));
        assert!(line.same_size.as_ref().map_or(false, |f| f.share == 0.5));
    }
}

#[test]
fn holm_grows_the_least_most() {
    let fixed = holm(&vec![0.01, 0.04, 0.03]);
    assert!((fixed[0] - 0.03).abs() < 1.0e-12 && (fixed[2] - 0.06).abs() < 1.0e-12 && (fixed[1] - 0.06).abs() < 1.0e-12);
}

const SNIPPET: &str = r##"//! A comment with if and match in it.
use core::fmt;

/// States
#[derive(Clone, Copy)]
pub enum State {
    Off,
    Wait(u32),
    On { since: u32 },
}

static COUNT: u32 = 0;

/* one /* inside */ another */
pub fn step(now: State, volts: &[f64], hot: bool) -> Option<State>
    ensures stays { hot ≡ true → result ≡ None }
{
    let first = volts.first()?;
    for v in volts {
        if *v > 187.0 && !hot || *v < 0.0 {
            return Some(State::Off);
        }
    }
    match now {
        State::Off if *first > 1.0 => {
            Some(State::Wait(1))
        }
        State::Wait(n) => Some(if n > 3 { State::On { since: n } } else { State::Wait(n + 1) }),
        other => Some(other),
    }
}

impl fmt::Debug for State {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let say = || "if && while";
        out.write_str(say())
    }
}

#[cfg(test)]
mod tests {
    fn never() { if true {} }
}
"##;

#[test]
fn the_counts_of_a_snippet() {
    let counts = code::count(SNIPPET, false);
    // `?`, for, if, &&, ||, the guard's if, two arms past the first, the inner if.
    assert!(counts.branches == 9);
    assert!(counts.functions == 2);
    assert!(counts.states == 3);
    assert!(counts.statics == 1);
    // for, then if.
    assert!(counts.nesting == 2);
    // use 1, derive 1, enum 5, static 1, step 16, impl 6.
    assert!(counts.lines == 30);
    assert!(counts.longest == 16 && counts.longest_name.as_str() == "step");
}

#[test]
fn the_counts_of_some_c() {
    let text = "#include <stdint.h>\nstatic int seen;\ntypedef enum { OFF, ON } mode;\nstatic int pick(int a)\n{\n  switch (a) {\n    case 1: return a > 0 ? 1 : 2;\n    case 2: break;\n    default: break;\n  }\n  while (a && seen) { a--; }\n  return 0;\n}\n";
    let counts = code::count(text, true);
    // two cases, ?, while, &&.
    assert!(counts.branches == 5);
    assert!(counts.functions == 1 && counts.longest_name.as_str() == "pick" && counts.longest == 10);
    assert!(counts.states == 2 && counts.statics == 1);
    assert!(counts.lines == 13);
}

#[test]
fn a_run_gives_what_the_text_cannot() {
    let files = vec![(String::from("a.rs"), code::count("fn a() {}\n", false))];
    let none = code::measure(&files, None);
    assert!(value(&none, "longest_step_us") == -1.0);
    let run = read(r#"{"flash_bytes": 100, "longest_tick_us": 2.5, "ticks": 7, "stacks": [{"of": "a", "used": 1, "size": 10}, {"of": "b", "used": 2, "size": 8}]}"#);
    let some = code::measure(&files, Some(&run));
    assert!(value(&some, "program_bytes") == 100.0 && value(&some, "longest_step_us") == 2.5 && value(&some, "stack_used") == 0.25);
}

const LOG: &str = r#"{"tool":"new_board","args":{"name":"t","width":20,"height":10}}
{"tool":"add_net","args":{"name":"A","kind":"low"}}
{"tool":"add_net","args":{"name":"B","kind":"low"}}
{"tool":"define_device","args":{"name":"r","source":"test","pins":[{"number":"1","role":"passive"},{"number":"2","role":"passive"}]}}
{"tool":"define_footprint","args":{"name":"f","pads":[{"pin":"1","x":-2,"y":0,"w":1,"h":1},{"pin":"2","x":2,"y":0,"w":1,"h":1,"drill":0.5}],"body":{"x0":-2.5,"y0":-1,"x1":2.5,"y1":1}}}
{"tool":"add_part","args":{"name":"R1","device":"r","footprint":"f","pins":{"1":"A","2":"B"}}}
{"tool":"add_part","args":{"name":"R2","device":"r","footprint":"f","pins":{"1":"A","2":"B"}}}
{"tool":"place_part","args":{"part":"R1","x":5,"y":2,"turn":0}}
{"tool":"place_part","args":{"part":"R2","x":5,"y":7,"turn":0}}
{"tool":"add_track","args":{"net":"A","x0":3,"y0":2,"x1":1,"y1":2,"width":0.5}}
{"tool":"add_track","args":{"net":"A","x0":1,"y0":2,"x1":1,"y1":7,"width":0.5}}
{"tool":"add_track","args":{"net":"A","x0":1,"y0":7,"x1":3,"y1":7,"width":0.3}}
{"tool":"add_plate","args":{"net":"B","x0":6,"y0":1,"x1":8,"y1":8,"side":"back"}}
{"tool":"add_via","args":{"net":"B","x":7,"y":4,"size":1,"drill":0.6}}
"#;

#[test]
fn a_small_board() {
    let design = match board::replay(LOG) {
        Ok(design) => design,
        Err(why) => panic!("{}", why),
    };
    let all = board::measure(&design);
    assert!(value(&all, "tracks") == 3.0 && value(&all, "track_mm") == 9.0);
    // The pads of A lie 5 mm apart, and the track goes round by 9 mm.
    assert!((value(&all, "track_over_tree") - 1.8).abs() < 1.0e-9);
    assert!(value(&all, "bends") == 2.0);
    assert!(value(&all, "vias") == 1.0 && value(&all, "holes") == 3.0 && value(&all, "drills") == 2.0);
    assert!(value(&all, "copper_sides") == 2.0);
    // Two bodies of 5 by 2 on 20 by 10.
    assert!((value(&all, "part_share") - 0.1).abs() < 1.0e-9);
    assert!(value(&all, "pads_per_cm2") == 2.0 && value(&all, "narrowest_mm") == 0.3);
    assert!(board::replay("{\"tool\":\"add_net\",\"args\":{}}").is_err());
}

/// Every measure that comes out is one that the words have to have, in the same order.
#[test]
fn the_names_are_the_ones_listed() {
    let nets = nets::measure(&two_pins(&vec![(0, 1), (1, 2)]), 1);
    assert!(nets.iter().map(|r| r.name).eq(answer::NETS.iter().map(|n| *n)));
    let files = vec![(String::from("a.rs"), code::count("fn a() {}\n", false))];
    assert!(code::measure(&files, None).iter().map(|r| r.name).eq(answer::CODE.iter().map(|n| *n)));
    if let Ok(design) = board::replay(LOG) {
        assert!(board::measure(&design).iter().map(|r| r.name).eq(answer::BOARD.iter().map(|n| *n)));
    }
}
