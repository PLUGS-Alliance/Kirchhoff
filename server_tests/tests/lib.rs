//! The drawing server's tests, in process: every try that tests/refusals.py and tests/score.py made before they were
//! retired, made against the drawing server's own dispatch to `drawing::api`, from the data files in tries/ and given/.
//! A failure names the check.
//!
//! Set `SERVER_TESTS_EACH=1` to print each score board's verdict too.

use tries_data as data;
use json::Json;
use server_tests::label;
use server_tests::score::{self, Case, Tally, Wrong};
use server_tests::tries::{self, list_of, parsed, text_of, Checks};

fn checks() -> Checks {
    Checks::new(true, true)
}

/// How many checks each file makes, as refusals.py made them: 102, 22, 28 and 13, 165 in all.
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
fn refusals_server() {
    let mut c = checks();
    tries::server_in_process(data::refusals()[3], &tries::example(), &mut c);
    made(&c, 13);
}

/// A battery's nets have to be battery nets, and a fuse has to feed each of them. A refused call makes two checks.
#[test]
fn refusals_battery() {
    let mut c = checks();
    tries::in_process(data::battery(), &tries::example(), &mut c);
    made(&c, 19);
}

fn each() -> bool {
    match std::env::var("SERVER_TESTS_EACH") {
        Ok(value) => value == "1",
        Err(_) => false,
    }
}

/// A set, made again from the recorded draws: as many boards as score.py drew, and the same bytes. The sha256 is the
/// one score.py's boards had when they were recorded; now it checks that the data and the making haven't changed.
fn same_as_python(title: &str, cases: &[Case]) {
    let (count, hash) = score::made(cases);
    let (wanted, wanted_hash) = score::expected(title);
    assert!(count == wanted, "{}: {} boards, not {}", title, count, wanted);
    assert!(hash == wanted_hash, "{}: the boards differ from the recorded ones: sha256 {}, not {}", title, hash, wanted_hash);
    println!("ok   {}: the same {} boards as recorded, sha256 {}", title, count, hash);
}

/// A set judged, held to the score's rule: no miss, and no false alarm but the known ones.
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

/// The whole table, line for line as score.py printed it, from the four sets. It judges every board again, so it runs
/// only when asked: `SERVER_TESTS_TABLE=1`.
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

fn flag(value: &Json) -> bool {
    match value {
        Json::Bool(b) => *b,
        _ => panic!("not true or false"),
    }
}

/// Each of the 2,000 random pairs score.py drew, labelled again here by its own geometry (`label::shape_label`): within
/// 0.5 mm of its limit, as score.py drew every pair; good or bad as score.py labelled it; and its false alarm known, or
/// not, as score.py marked it.
#[test]
fn labels_shapes() {
    let f = score::facts();
    let mut count = 0;
    for text in data::shapes() {
        for row in list_of(&parsed(text)) {
            let items = list_of(row);
            let (window, good, known) = label::shape_label(&f, row);
            let name = format!("{} {} and {} {}", text_of(&items[0]), text_of(&list_of(&items[3])[0]), text_of(&items[1]), text_of(&list_of(&items[4])[0]));
            assert!(window, "FAIL pair {}: {} is not within 0.5 mm of its limit", count, name);
            assert!(good == flag(&items[5]), "FAIL pair {}: {} is labelled {}, and works out {}", count, name, flag(&items[5]), good);
            assert!(known == flag(&items[7]), "FAIL pair {}: {} is marked known {}, and works out {}", count, name, flag(&items[7]), known);
            count += 1;
        }
    }
    assert!(count == 2000, "{} pairs, not 2000", count);
    println!("ok   labels: each of score.py's {} random pairs, worked out again", count);
}

/// Each of the 600 nudged boards, labelled again here by score.py's `keeps` in Rattle (`label::keeps`).
#[test]
fn labels_nudged() {
    let f = score::facts();
    let cases = score::nudged(&tries::example());
    for case in &cases {
        let good = label::keeps(&f, &case.edits);
        assert!(good == case.good, "FAIL nudged {}: labelled {}, and keeps says {}", case.name, case.good, good);
    }
    assert!(cases.len() == 600, "{} boards, not 600", cases.len());
    println!("ok   labels: each of score.py's {} nudged boards, worked out again by keeps", cases.len());
}

/// The boards made by hand in tries/score/keeps.json, for the two parts of `label::keeps` that no nudged board turns
/// on: no plate may be left over, and how long a joint has to be. Each is labelled again by `keeps`, and the server's
/// verdict has to agree: no miss and no false alarm.
#[test]
fn labels_by_hand() {
    let f = score::facts();
    let cases = score::by_hand(&tries::example());
    for case in &cases {
        let good = label::keeps(&f, &case.edits);
        assert!(good == case.good, "FAIL by hand {}: labelled {}, and keeps says {}", case.name, case.good, good);
        let why = score::verdict(case);
        match &why {
            Some(why) => assert!(!case.good, "FAIL by hand {}: a false alarm: {}", case.name, why),
            None => assert!(case.good, "FAIL by hand {}: a miss", case.name),
        }
        println!("ok   labels: by hand: {}: {}", case.name, if case.good { "good" } else { "bad" });
    }
    assert!(cases.len() == 6, "{} boards, not 6", cases.len());
}
