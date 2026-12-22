//! The assembly cell's decisions: the kit as it arrives (`kit`), the ordering interface and its simulated sellers
//! (`market`, `serve`), the comparison of robot arms (`arms`), the ways to hand a used device to a recovery partner (`partner`),
//! the judge of the first round's trials (`judge`), of the second round's whole build and teardown (`build`), and of any
//! robot that is a file (`any`). Every figure is in `worlds/kit.json`, `vendors.json`, `robots.json`, `partner.json`,
//! `cell.json`, `build.json` and `any.json`, and a robot's own figures are in `worlds/robots`.

pub mod any;
pub mod arms;
pub mod build;
pub mod judge;
pub mod kit;
pub mod market;
pub mod partner;
pub mod serve;

mod tests;

use place::value::{f, s, Value};

/// A figure's number, from a row that holds it under "value".
pub fn figure(world: &Value, group: &str, name: &str) -> f64 {
    world.at(group).at(name).at("value").num()
}

/// A figure's numbers, from a row that holds them under "values".
pub fn figures(world: &Value, group: &str, name: &str) -> Vec<f64> {
    world.at(group).at(name).at("values").nums()
}

/// One finding: what was asked, what was found, the bar, and whether it holds.
pub struct Finding {
    pub what: String,
    pub found: String,
    pub bar: String,
    pub holds: bool,
}

pub fn finding(what: &str, found: String, bar: String, holds: bool) -> Finding {
    Finding { what: String::from(what), found, bar, holds }
}

pub fn finding_value(x: &Finding) -> Value {
    place::value::obj(vec![("what", s(&x.what)), ("found", s(&x.found)), ("bar", s(&x.bar)), ("holds", Value::Bool(x.holds))])
}

/// A number to so many places, as JSON.
pub fn rounded(x: f64, places: usize) -> Value {
    f(place::value::round_to(x, places))
}
