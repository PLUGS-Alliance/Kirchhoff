//! The core against Python's own answers: the link of a text, `check` on a log and on edits of it, the new row, and
//! `table` on a log made for the test (golden.rs).

use crate::golden;
use crate::tokens::{dollars, messages, read_prices, used, Prices};
use crate::{check, check_report, lines, link, new_row, Asked};
use pyjson::{loads, Num};

use crate::tokens::PRICES;

fn prices() -> Prices {
    let Ok(value) = loads(PRICES) else {
        panic!("prices.json is not JSON");
    };
    let Ok(prices) = read_prices(&value) else {
        panic!("prices.json is not a price list");
    };
    prices
}

#[test]
fn a_link_is_the_first_16_hex_digits_of_sha256() {
    // hashlib.sha256(b'').hexdigest()[:16] and hashlib.sha256(b'abc').hexdigest()[:16]
    assert!(link("").as_str() == "e3b0c44298fc1c14");
    assert!(link("abc").as_str() == "ba7816bf8f01cfea");
}

#[test]
fn a_whole_log_checks() {
    let all = lines(golden::LOG);
    assert!(all.len() == 9);
    let Ok(faults) = check(&all, Some(&all[..4])) else {
        panic!("the log can't be read");
    };
    assert!(faults.is_empty());
    let (said, status) = check_report(&all, &faults);
    assert!(said.as_str() == "9 lines, none changed");
    assert!(status == 0);
}

#[test]
fn an_edit_breaks_the_next_link_and_the_commit() {
    let mut all = lines(golden::LOG);
    let committed = all.clone();
    all[2] = all[2].replace("10:07:30", "10:07:31");
    let Ok(faults) = check(&all, Some(&committed[..])) else {
        panic!("the log can't be read");
    };
    assert!(faults.len() == 2);
    assert!(faults[0].as_str() == "line 4 does not follow the line before it");
    assert!(faults[1].as_str() == "a line that was committed has changed");
    let (said, status) = check_report(&all, &faults);
    assert!(said.as_str() == "line 4 does not follow the line before it\na line that was committed has changed");
    assert!(status == 1);
}

#[test]
fn a_line_taken_out_breaks_the_chain() {
    let mut all = lines(golden::LOG);
    all.remove(0);
    let Ok(faults) = check(&all, None) else {
        panic!("the log can't be read");
    };
    assert!(faults.len() == 1);
    assert!(faults[0].as_str() == "line 1 does not follow the line before it");
}

#[test]
fn the_table_is_pythons() {
    let all = lines(golden::LOG);
    let Ok(table) = crate::table::table(&all, &prices()) else {
        panic!("the table can't be made");
    };
    assert!(table.as_str() == golden::TABLE);
}

#[test]
fn tokens_are_summed_and_priced_as_python_does() {
    // Two lines of one message (the last counts), one of another, a model whose name starts with '<', and a line
    // that is not JSON.
    let transcript = concat!(
        "{\"message\": {\"id\": \"m1\", \"model\": \"claude-opus-5-5\", \"usage\": {\"input_tokens\": 5, \"output_tokens\": 1}}}\n",
        "not json\n",
        "{\"message\": {\"id\": \"m2\", \"model\": \"claude-opus-5-5\", \"usage\": {\"input_tokens\": 1000, \"cache_creation_input_tokens\": 3000, \"cache_creation\": {\"ephemeral_1h_input_tokens\": 1000}, \"cache_read_input_tokens\": 100000, \"output_tokens\": 20000}}}\n",
        "{\"message\": {\"id\": \"m1\", \"model\": \"claude-opus-5-5\", \"usage\": {\"input_tokens\": 7, \"output_tokens\": 2}}}\n",
        "{\"message\": {\"id\": \"m3\", \"model\": \"<synthetic>\", \"usage\": {\"input_tokens\": 9}}}\n",
        "{\"type\": \"user\"}\n"
    );
    let Ok(said) = messages(transcript) else {
        panic!("the transcript can't be read");
    };
    assert!(said.len() == 4);
    let Ok(sums) = used(&[&said[..]]) else {
        panic!("the tokens can't be summed");
    };
    assert!(sums.len() == 1);
    let text = pyjson::dumps(&crate::tokens::sums_value(&sums));
    // used(...) in Python gives this, and dollars(...) 0.44.
    assert!(text.as_str() == "{\"claude-opus-5-5\": {\"input\": 1007, \"write_5m\": 2000, \"write_1h\": 1000, \"read\": 100000, \"output\": 20002}}");
    match dollars(&sums, &prices()) {
        Some(Num::Float(x)) => assert!(x == 0.44),
        _ => panic!("no dollars"),
    }
}

#[test]
fn a_new_row_is_written_as_python_writes_it() {
    let asked = Asked {
        at: None,
        now: String::from("2026-12-20T23:13:38-07:00"),
        event: String::from("finish"),
        part: String::from("p"),
        commit: Some(String::from("41d7cdf")),
        branch: Some(String::from("")),
        tokens: None,
        agents: vec![String::from("a1")],
        verdict: Some(String::from("ok — kept")),
        note: None,
        outside: Vec::new(),
        before: String::from("{}"),
    };
    let Ok((row, shown)) = new_row(&asked, &prices()) else {
        panic!("no row");
    };
    assert!(row.as_str() == "{\"at\": \"2026-12-20T23:13:38-07:00\", \"event\": \"finish\", \"part\": \"p\", \"commit\": \"41d7cdf\", \"branch\": \"\", \"agents\": [\"a1\"], \"verdict\": \"ok \\u2014 kept\", \"after\": \"44136fa355b3678a\"}");
    assert!(shown.as_str() == "{\"at\": \"2026-12-20T23:13:38-07:00\", \"event\": \"finish\", \"part\": \"p\", \"usd\": null, \"verdict\": \"ok \\u2014 kept\"}");
}
