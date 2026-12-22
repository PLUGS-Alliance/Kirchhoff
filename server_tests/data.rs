//! The tries and the example, as the build holds them: a crate of its own, whose root is beside given/ and tries/,
//! since `include_str!` reads only inside the folder of the crate's root. Rattle can't yet prove a function that holds
//! a string of much more than 48 kB, so each file is at most 30 kB and has a function of its own.

fn example_text() -> &'static str {
    include_str!("given/example.json")
}

fn refusals_1() -> &'static str {
    include_str!("tries/refusals/1-example.json")
}

fn refusals_2() -> &'static str {
    include_str!("tries/refusals/2-fused.json")
}

fn refusals_3() -> &'static str {
    include_str!("tries/refusals/3-schematic.json")
}

fn refusals_4() -> &'static str {
    include_str!("tries/refusals/4-server.json")
}

fn battery_text() -> &'static str {
    include_str!("tries/refusals/5-battery.json")
}

fn score_text() -> &'static str {
    include_str!("tries/score/score.json")
}

fn sets_text() -> &'static str {
    include_str!("tries/score/sets.json")
}

fn boards_text() -> &'static str {
    include_str!("tries/score/boards.json")
}

fn shapes_1() -> &'static str {
    include_str!("tries/score/shapes-1.json")
}

fn shapes_2() -> &'static str {
    include_str!("tries/score/shapes-2.json")
}

fn shapes_3() -> &'static str {
    include_str!("tries/score/shapes-3.json")
}

fn shapes_4() -> &'static str {
    include_str!("tries/score/shapes-4.json")
}

fn shapes_5() -> &'static str {
    include_str!("tries/score/shapes-5.json")
}

fn shapes_6() -> &'static str {
    include_str!("tries/score/shapes-6.json")
}

fn shapes_7() -> &'static str {
    include_str!("tries/score/shapes-7.json")
}

fn shapes_8() -> &'static str {
    include_str!("tries/score/shapes-8.json")
}

fn shapes_9() -> &'static str {
    include_str!("tries/score/shapes-9.json")
}

fn shapes_10() -> &'static str {
    include_str!("tries/score/shapes-10.json")
}

fn nudged_1() -> &'static str {
    include_str!("tries/score/nudged-1.json")
}

fn nudged_2() -> &'static str {
    include_str!("tries/score/nudged-2.json")
}

fn keeps_text() -> &'static str {
    include_str!("tries/score/keeps.json")
}

/// The example's calls, as example/switched_load.py made them on 21 December 2026: the example of record, which
/// //example:switched_load draws.
pub fn example() -> &'static str {
    example_text()
}

/// The refusals' files, in order: 1-example, 2-fused, 3-schematic and 4-server.
pub fn refusals() -> [&'static str; 4] {
    [refusals_1(), refusals_2(), refusals_3(), refusals_4()]
}

/// The refusals of a battery's board, 5-battery.json. They came after the port, so refusals.py never had them.
pub fn battery() -> &'static str {
    battery_text()
}

/// score.json, the facts that the score sets are judged by.
pub fn score() -> &'static str {
    score_text()
}

/// sets.json, how many boards each set has and their sha256.
pub fn sets() -> &'static str {
    sets_text()
}

/// boards.json.
pub fn boards() -> &'static str {
    boards_text()
}

/// The shapes' files, in order.
pub fn shapes() -> [&'static str; 10] {
    [shapes_1(), shapes_2(), shapes_3(), shapes_4(), shapes_5(), shapes_6(), shapes_7(), shapes_8(), shapes_9(), shapes_10()]
}

/// The nudged boards' files, in order.
pub fn nudged() -> [&'static str; 2] {
    [nudged_1(), nudged_2()]
}

/// keeps.json, the boards made by hand for the labelling geometry.
pub fn keeps() -> &'static str {
    keeps_text()
}
