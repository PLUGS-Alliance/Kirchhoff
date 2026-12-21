//! `bench/test.py`'s tests of what gates/ ports (`bench/deck.py`'s `si`, `bench/score.py`'s `least_margin`), as
//! `#[test]` functions. The others of bench/test.py build a hand-in first, and are in `family/bench/`.

use gates::amount::si;
use gates::score::{least_margin, Leave};
use json::Json;

fn text(words: &str) -> Json {
    Json::Text(String::from(words))
}

#[test]
fn units() {
    let near = |words: &str, want: f64, within: f64| match si(&text(words)) {
        Ok(got) => (got - want).abs() < within,
        Err(_) => false,
    };
    let exactly = |words: &str, want: f64| match si(&text(words)) {
        Ok(got) => got == want,
        Err(_) => false,
    };
    assert!(near("-700 um", -700e-6, 1e-12) && exactly("4.7 uF", 4.7e-6) && exactly("15 ms", 0.015));
    assert!(si(&text("12 parsecs")).is_err(), "a unit that nobody knows was taken for a figure");
}

#[test]
fn noise_has_a_margin() {
    // A design that was 0.4 dB under the limit for noise had its margin told by a voltage far from its limit.
    let noise = match json::parse(concat!(
        "[{\"station\": \"noise\", \"findings\": [{\"on\": [\"net:L\"], \"what\": \"noise over the limit\", \"value\": -0.4, ",
        "\"limit\": 0.0, \"unit\": \"dB\", \"sense\": \"at most\", \"holds\": true}]}]"
    )) {
        Ok(noise) => noise,
        Err(why) => panic!("{}", why),
    };
    // What the least margin leaves out, as engine/engine.json's score.margin held it when this test was written.
    let leave = Leave {
        stations: vec![String::from("heat"), String::from("stage"), String::from("ratings")],
        words: vec![String::from("false"), String::from("healthy")],
        decibels: String::from("dB"),
    };
    match least_margin(&noise, &leave) {
        Ok(Some((share, _))) => assert!((share - 0.045).abs() < 0.001, "{}", share),
        Ok(None) => panic!("no margin"),
        Err(why) => panic!("{}", why),
    }
}
