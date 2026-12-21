//! The papers' own tests: the pieces where Rattle has to give Python's bytes.

use crate::*;

#[test]
fn format_is_python_s_for_the_papers_specs() {
    assert!(format(&Value::Float(0.5234), ".0%").ok() == Some(String::from("52%")));
    assert!(format(&Value::Float(1749.7), ".0f").ok() == Some(String::from("1750")));
    assert!(format(&Value::Float(2.25), ".1f").ok() == Some(String::from("2.2")));
    assert!(format(&py::text("3827ee10bd6f05c2c8eca37e"), ".16").ok() == Some(String::from("3827ee10bd6f05c2")));
    assert!(format(&py::text("x"), ".1f").is_err());
}

#[test]
fn fill_walks_a_path_and_formats() {
    let given = pyjson::object(vec![
        ("device", pyjson::object(vec![("rating", pyjson::object(vec![("power", Value::List(vec![py::text("250 W"), py::text("K")]))]))])),
        ("n", py::int(8)),
        ("x", Value::Float(0.1)),
    ]);
    assert!(fill("{device.rating.power.0}, {n} and {x} and {x:.0%}", &given).ok() == Some(String::from("250 W, 8 and 0.1 and 10%")));
    assert!(fill("{nothing}", &given).is_err());
}

#[test]
fn html_escape_takes_quotes_too() {
    assert!(escape("<a href=\"x\">'&'</a>") == "&lt;a href=&quot;x&quot;&gt;&#x27;&amp;&#x27;&lt;/a&gt;");
}

#[test]
fn amounts_and_figures() {
    assert!(amount(&py::text("200 um")).ok() == Some(0.2));
    assert!(amount(&py::text("3mm")).ok() == Some(3.0));
    assert!(amount(&Value::List(vec![py::text("2 m"), py::text("K")])).ok() == Some(2000.0));
    assert!(amount(&py::text("2 kg")).is_err());
    assert!(figure(&Value::List(vec![py::text("8 pieces")])).ok() == Some(8.0));
    assert!(figure(&Value::List(vec![py::text("-1.5 V")])).ok() == Some(-1.5));
}

#[test]
fn screws_at_the_corners_and_along_the_sides() {
    let at = holes(273.0, 168.0, 12.0, 8);
    assert!(at.len() == 8);
    assert!(at[0] == (6.0, 6.0));
    assert!(at[3] == (267.0, 6.0));
    assert!(at[7] == (267.0, 162.0));
}
