//! The core's #[test] functions: the held ratio, the best so far, the draws of M8, the drained stage and the fill of a
//! requirement's text. Each number below is what Python gave for the same input.

use crate::builds::{drained, scale};
use crate::hold::hold;
use crate::stations::{cell, leading};
use crate::value::parse;
use draw::{Draw, Xoshiro};
use json::Json;

#[test]
fn hold_keeps_a_ratio_between_its_bounds() {
    let third = 1.0 / 3.0;
    assert!(hold(third, 1.0, 0.5) == 0.5);
    assert!(hold(third, 1.0, 2.0) == 1.0);
    assert!(hold(third, 1.0, 0.1) == third);
    assert!(hold(third, 1.0, f64::NAN) == third);
    assert!(hold(third, 1.0, f64::INFINITY) == 1.0);
}

#[test]
fn draws_are_python_s() {
    // stages/draw.py: Draw(7, 'builds').gauss(1, 0.05), .gauss(1, 0.04), .gauss(1, 0.01), .uniform(0.9, 1.058)
    let mut dice = Xoshiro::salted(7, "builds");
    let first = dice.normal(1.0, 0.05);
    let second = dice.normal(1.0, 0.04);
    let third = dice.normal(1.0, 0.01);
    let fourth = dice.uniform(0.9, 1.058);
    let all = format!("{} {} {} {}", pyjson::float_repr(first), pyjson::float_repr(second), pyjson::float_repr(third), pyjson::float_repr(fourth));
    assert!(all.as_str() == "0.9946925278811443 1.0909534136396022 0.9909764926813226 0.9991034799001213");
}

#[test]
fn a_figure_is_scaled_in_its_own_form() {
    let mut device = match json::parse(r#"{"stage": {"magnetising": ["120 uH", "E", "sheet"]}, "panel": {"best_voltage": "31 V"}}"#) {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault),
    };
    if let Err(fault) = scale(&mut device, &[String::from("stage"), String::from("magnetising")], 1.0123456789, "H") {
        panic!("{}", fault);
    }
    if let Err(fault) = scale(&mut device, &[String::from("panel"), String::from("best_voltage")], 0.97, "V") {
        panic!("{}", fault);
    }
    let mut written = String::new();
    device.write(&mut written);
    assert!(written.as_str() == r#"{"stage":{"magnetising":["0.000121481 H","E","sheet"]},"panel":{"best_voltage":"30.07 V"}}"#);
}

#[test]
fn the_stage_drains_as_python_says() {
    let device = match json::parse(
        r#"{"panel": {"best_voltage": "31 V"}, "rating": {"power": "300 W", "voltage": "120 V"},
           "stage": {"magnetising": "40 uH", "share": "0.95", "phases": "2", "switching": "100 kHz", "secondary": "6", "primary": "1"}}"#,
    ) {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault),
    };
    let (on, off) = match drained(&device, 0.9) {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault),
    };
    let both = format!("{} {}", pyjson::float_repr(on), pyjson::float_repr(off));
    assert!(both.as_str() == "1.6213699675807567 1.9744962591969741");
}

#[test]
fn a_cell_and_a_leading_number() {
    let said = match parse(r#"["a | b\nc", null, 0, "  -12.5 V", ["3.3 kohm", "K", "x"]]"#, "a test") {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault.0),
    };
    let items = match said {
        pyjson::Value::List(items) => items,
        _ => panic!("not a list"),
    };
    assert!(cell(&items[0]).as_str() == "a / b c");
    assert!(cell(&items[1]).as_str() == "");
    assert!(cell(&items[2]).as_str() == "");
    assert!(leading(&items[3]) == Some(-12.5));
    assert!(leading(&items[4]) == Some(3.3));
}

#[test]
fn a_json_value_crosses_both_ways() {
    let said = match parse(r#"{"a": 1, "b": 1.0, "c": [true, null, "é"]}"#, "a test") {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault.0),
    };
    let there = match crate::value::to_json(&said) {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault.0),
    };
    let back = match crate::value::from_json(&there) {
        Ok(found) => found,
        Err(fault) => panic!("{}", fault.0),
    };
    assert!(pyjson::dumps(&back) == pyjson::dumps(&said));
    let _ = Json::Null;
}
