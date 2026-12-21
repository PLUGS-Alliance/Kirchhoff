//! tests/refusals.py and tests/score.py, in process: every try they make, made against the drawing server's own
//! dispatch to `drawing::api`, from the same data files. A failure names the check, as refusals.py's does.
//!
//! Set `SERVER_TESTS_EACH=1` to print each score board's verdict too, for the comparison with Python.

use tries_data as data;
use server_tests::score::{self, Case, Tally, Wrong};
use server_tests::tries::{self, Checks};

fn checks() -> Checks {
    Checks::new(true, true)
}

/// How many checks refusals.py makes from each file: 102, 22, 28 and 2, and 8 of raw text that pipe/ makes, 162 in all.
fn made(c: &Checks, wanted: usize) {
    assert!(c.passed == wanted, "{} checks made, not {}", c.passed, wanted);
}

#[test]
fn refusals_example() {
    let mut c = checks();
    tries::in_process(data::refusals()[0], &tries::example(), &mut c);
    made(&c, 102);
}

#[test]
fn refusals_fused() {
    let mut c = checks();
    tries::in_process(data::refusals()[1], &tries::example(), &mut c);
    made(&c, 22);
}

#[test]
fn refusals_schematic() {
    let mut c = checks();
    tries::in_process(data::refusals()[2], &tries::example(), &mut c);
    made(&c, 28);
}

#[test]
fn refusals_logs() {
    let mut c = checks();
    tries::logs_in_process(data::refusals()[3], &tries::example(), &mut c);
    made(&c, 2);
}

fn each() -> bool {
    match std::env::var("SERVER_TESTS_EACH") {
        Ok(value) => value == "1",
        Err(_) => false,
    }
}

/// A set, made again: as many boards as score.py drew, and the same bytes.
fn same_as_python(title: &str, cases: &[Case]) {
    let (count, hash) = score::made(cases);
    let (wanted, wanted_hash) = score::expected(title);
    assert!(count == wanted, "{}: {} boards, not {}", title, count, wanted);
    assert!(hash == wanted_hash, "{}: the boards differ from score.py's: sha256 {}, not {}", title, hash, wanted_hash);
    println!("ok   {}: the same {} boards as score.py, sha256 {}", title, count, hash);
}

/// A set judged, held to score.py's rule: no miss, and no false alarm but the known ones.
fn judged(title: &str, cases: &[Case]) -> (Tally, Vec<Wrong>) {
    let mut wrong = Vec::new();
    let tally = score::judge(title, cases, &mut wrong, each());
    let (lines, passes) = score::table(&[(String::from(title), tally)], &wrong);
    for line in &lines {
        println!("{}", line);
    }
    assert!(passes, "{}: a miss, or a false alarm that isn't known", title);
    (tally, wrong)
}

fn limits() -> Vec<Case> {
    score::limits(&score::facts())
}

fn shapes() -> Vec<Case> {
    score::shapes()
}

fn boards() -> Vec<Case> {
    score::boards(&score::facts(), &tries::example())
}

fn nudged() -> Vec<Case> {
    score::nudged(&tries::example())
}

#[test]
fn score_limits() {
    let cases = limits();
    same_as_python("limits", &cases);
    judged("limits", &cases);
}

#[test]
fn score_shapes() {
    let cases = shapes();
    same_as_python("shapes", &cases);
    judged("shapes", &cases);
}

#[test]
fn score_boards() {
    let cases = boards();
    same_as_python("boards", &cases);
    judged("boards", &cases);
}

#[test]
fn score_nudged() {
    let cases = nudged();
    same_as_python("nudged", &cases);
    judged("nudged", &cases);
}

/// What score.py prints, line for line, from the four sets: the comparison reads this. It judges every board again,
/// so it runs only when asked: `SERVER_TESTS_TABLE=1`.
#[test]
fn score_table() {
    match std::env::var("SERVER_TESTS_TABLE") {
        Ok(value) if value == "1" => {}
        _ => return,
    }
    let mut wrong = Vec::new();
    let mut sets = Vec::new();
    let all: [(&str, Vec<Case>); 4] = [("limits", limits()), ("shapes", shapes()), ("boards", boards()), ("nudged", nudged())];
    for (title, cases) in &all {
        let tally = score::judge(title, cases, &mut wrong, each());
        sets.push((String::from(*title), tally));
    }
    let (lines, passes) = score::table(&sets, &wrong);
    for line in &lines {
        println!("{}", line);
    }
    println!("exit {}", if passes { 0 } else { 1 });
    assert!(passes);
}
