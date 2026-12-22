//! The answers as JSON, in the shapes that the Python Bench writes them.

use crate::amount::num;
use crate::complete::{Completeness, Rating, Row};
use json::{object, text, Json};

fn names(list: &[String]) -> Json {
    let mut out = Vec::new();
    for name in list {
        out.push(text(name.as_str()));
    }
    Json::List(out)
}

pub fn row(r: &Row) -> Json {
    object(vec![
        ("function", text(r.function.as_str())),
        ("must", Json::Bool(r.must)),
        ("weight", num(r.weight)),
        ("in_score", Json::Bool(r.in_score)),
        ("why", text(r.why.as_str())),
        ("wrong", text(r.wrong.as_str())),
        ("parts", names(&r.parts)),
    ])
}

pub fn rating(r: &Rating) -> Json {
    Json::List(vec![text(r.part.as_str()), text(r.what.as_str()), num(r.seen), num(r.most), text(r.unit.as_str())])
}

pub fn completeness(whole: &Completeness, ratings: &[Rating]) -> Json {
    let mut functions = Vec::new();
    for r in &whole.functions {
        functions.push(row(r));
    }
    let mut missing = Vec::new();
    for r in whole.missing() {
        missing.push(row(&r));
    }
    let mut rated = Vec::new();
    for r in ratings {
        rated.push(rating(r));
    }
    object(vec![
        ("share", num(whole.share)),
        ("safety", num(whole.safety)),
        ("missing", Json::List(missing)),
        ("fails", names(&whole.fails())),
        ("functions", Json::List(functions)),
        ("ratings", Json::List(rated)),
    ])
}

pub fn pairs(list: &[(String, f64)]) -> Json {
    let mut out = Vec::new();
    for (key, value) in list {
        out.push((key.clone(), num(*value)));
    }
    Json::Object(out)
}
