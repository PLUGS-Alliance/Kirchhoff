//! Stage 4. Not ported yet.
use place::common::{self, Context};
use place::value::Value;

/// The Specification's keys that the stations' limits read, in the order of `worlds/test.json`.
pub fn spec_keys(ctx: &Context) -> Vec<String> {
    let world = common::world(&ctx.root, "test");
    let mut out = Vec::new();
    for (_, station) in world.at("stations").fields() {
        if let Some(from) = station.get("limit_from") {
            out.push(String::from(from.at("key").text()));
        }
    }
    out
}

pub fn run(ctx: &Context, limits: &[(String, f64)]) -> Result<Value, String> {
    let _ = (ctx, limits);
    Err(String::from("stage 4 is not ported to Rattle yet"))
}
