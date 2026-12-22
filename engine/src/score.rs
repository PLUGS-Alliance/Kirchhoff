//! The score of a hand-in, after its stations are judged, as `bench/score.py`'s `score` works it out: its figures (heat,
//! loss, the least margin, price and mass), their ratios to the reference's, the index, and the score.
//!
//!     score = safety x index if no station failed and no function the device must have is missing, else 0
//!     index = exp(sum_k w_k ln r_k),  r_k = clamp((x_k / x_k_ref)^d_k, least_ratio, most_ratio)
//!
//! `safety` is 1, less the share of a safety rule that is broken and that only the list of functions judges. Until Bench
//! version 2 the share of the whole list stood there, as completeness (`outcomes/VERSION-2.md`).
//!
//! The weights, the directions, the clamp, the floor and the stations the least margin leaves out are in
//! `engine/engine.json`; the weights themselves are `bench/weights.json`. The arithmetic of the index is gates/'s
//! (`gates::score`), whose properties are proved over the reals there.

use crate::config::{need, need_number, need_text, number, texts, Config};
use crate::ports::{refused, Refused};
use crate::pyjson;
use json::Json;

fn text_of(value: Option<&Json>) -> String {
    match value {
        Some(Json::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn number_of(value: Option<&Json>) -> Result<f64, Refused> {
    match value.and_then(number) {
        Some(x) => Ok(x),
        None => refused(String::from("a finding without a number")),
    }
}

/// `least_margin`: the least headroom under a hard limit, as a share of it, and the finding it is, in words. Stations and
/// findings that `engine.json` names are left out; a finding in decibels counts as its share of the voltage.
pub fn least_margin(config: &Config, stations: &[Json]) -> Result<(f64, String), Refused> {
    let block = need(config.score()?, &["margin"])?;
    let leave_stations = texts(block.get("leave_out_stations"));
    let leave_words = texts(block.get("leave_out_words"));
    let decibels = need_text(block, &["decibels"])?;
    let mut best: Option<(f64, String)> = None;
    for station in stations {
        let name = text_of(station.get("station"));
        let mut out = false;
        for one in &leave_stations {
            if one.as_str() == name.as_str() {
                out = true;
            }
        }
        if out {
            continue;
        }
        let Some(Json::List(findings)) = station.get("findings") else {
            continue;
        };
        for f in findings {
            let what = text_of(f.get("what"));
            if text_of(f.get("sense")).as_str() != "at most" {
                continue;
            }
            let mut words = false;
            for word in &leave_words {
                if what.contains(word.as_str()) {
                    words = true;
                }
            }
            if words {
                continue;
            }
            let value = number_of(f.get("value"))?;
            let limit = number_of(f.get("limit"))?;
            let unit = text_of(f.get("unit"));
            let share = if unit.as_str() == decibels.as_str() {
                1.0 - 10f64.powf((value - limit) / 20.0)
            } else if limit != 0.0 {
                1.0 - value / limit
            } else {
                continue;
            };
            let mut on = Vec::new();
            if let Some(Json::List(places)) = f.get("on") {
                for place in places {
                    on.push(text_of(Some(place)));
                }
            }
            let said = format!(
                "{}, {}: {}: {} of {} {}",
                name,
                on.join(" "),
                what,
                pyjson::general(value),
                pyjson::general(limit),
                unit
            );
            let lower = match &best {
                None => true,
                Some((least, _)) => share < *least,
            };
            if lower {
                best = Some((share, said));
            }
        }
    }
    match best {
        Some(found) => Ok(found),
        None => refused(String::from("no finding has a margin under a hard limit, so the least margin can't be found")),
    }
}

fn first_number(text: &str) -> Result<f64, Refused> {
    let word = text.split_whitespace().next().unwrap_or("");
    match word.parse::<f64>() {
        Ok(x) => Ok(x),
        Err(_) => refused(format!("{:?} has no number first", text)),
    }
}

/// A mass in grams from `[amount, mark, source]`, read as `deck.si` reads grams and kilograms.
fn grams(figure: &Json) -> Result<f64, Refused> {
    let said = match figure {
        Json::List(items) if !items.is_empty() => text_of(items.first()),
        Json::Text(text) => text.clone(),
        _ => return refused(String::from("a mass that is no amount")),
    };
    let mut words = said.split_whitespace();
    let number = words.next().unwrap_or("");
    let unit = words.next().unwrap_or("");
    let x = match number.parse::<f64>() {
        Ok(x) => x,
        Err(_) => return refused(format!("{:?} is no amount", said)),
    };
    match unit {
        "g" => Ok(x * 1e-3 * 1000.0),
        "kg" => Ok(x * 1000.0),
        _ => refused(format!("{:?} is a mass in a unit that the bill does not read", said)),
    }
}

/// `bill`: the price and the mass of what a hand-in brings. The control board's parts are left out.
pub fn bill(config: &Config, device: &Json, catalogue: &Json, family: &Json) -> Result<(f64, f64), Refused> {
    let block = config.bill()?;
    let mut path = Vec::new();
    for key in texts(block.get("board_mark")) {
        path.push(key);
    }
    let mut mark = family;
    for key in &path {
        mark = match mark.get(key) {
            Some(found) => found,
            None => return refused(format!("the class's family file has no {}", path.join("."))),
        };
    }
    let mark = text_of(Some(mark));
    let plain = need(block, &["plain"])?;
    let times = need(block, &["times"])?;
    let wound = need_text(block, &["wound"])?;
    let winding = match need(block, &["winding"])? {
        Json::List(items) if items.len() >= 2 => (first_number(&text_of(items.first()))?, grams(&Json::Text(text_of(items.get(1))))?),
        _ => return refused(String::from("engine.json's bill.winding is not [price, mass]")),
    };
    let Some(Json::Object(parts)) = device.get("parts") else {
        return refused(String::from("the device has no parts"));
    };
    let types = device.get("types");
    let mut price = 0.0;
    let mut mass = 0.0;
    for (name, part) in parts {
        if !mark.is_empty() && name.ends_with(mark.as_str()) {
            continue;
        }
        let kind = text_of(part.get("type"));
        if let Some(Json::Text(plain_kind)) = part.get("plain") {
            let row = match plain.get(plain_kind) {
                Some(Json::List(items)) if items.len() >= 2 => items,
                _ => return refused(format!("engine.json's bill has no plain {}", plain_kind)),
            };
            let factor = match times.get(&kind).and_then(number) {
                Some(x) => x,
                None => 1.0,
            };
            price = price + first_number(&text_of(row.first()))? * factor;
            mass = mass + grams(&Json::Text(text_of(row.get(1))))?;
            continue;
        }
        let entry_name = match types.and_then(|all| all.get(&kind)) {
            Some(own) => match own.get("catalogue") {
                Some(Json::Text(name)) => name.clone(),
                _ => kind.clone(),
            },
            None => return refused(format!("{} has the type {}, which the device does not have", name, kind)),
        };
        let Some(entry) = catalogue.get(&entry_name) else {
            return refused(format!("the catalogue has no {}", entry_name));
        };
        let price_said = match entry.get("price") {
            Some(Json::List(items)) => text_of(items.first()),
            _ => return refused(format!("{} has no price", entry_name)),
        };
        price = price + first_number(&price_said)?;
        mass = mass + match entry.get("mass") {
            Some(figure) => grams(figure)?,
            None => return refused(format!("{} has no mass", entry_name)),
        };
        if text_of(entry.get("kind")).as_str() == wound.as_str() {
            price = price + winding.0;
            mass = mass + winding.1;
        }
    }
    Ok((price, mass))
}

/// The weights of the index, in their file's order.
pub fn weights(config: &Config, file: &Json) -> Result<Vec<(String, f64)>, Refused> {
    let key = need_text(config.score()?, &["weights_key"])?;
    gates::score::weights(&Json::Object(vec![(String::from("index"), match file.get(&key) {
        Some(found) => found.clone(),
        None => return refused(format!("the weights have no {}", key)),
    })]))
    .map_err(Refused)
}

/// Each figure beside the reference's, held in the clamp, and the index of them all: `against`.
pub fn against(
    config: &Config,
    figures: &[(String, f64)],
    base: &[(String, f64)],
    weights: &[(String, f64)],
) -> Result<Option<(Vec<(String, f64)>, f64)>, Refused> {
    let block = config.score()?;
    let least = need_number(block, &["least_ratio"])?;
    let most = need_number(block, &["most_ratio"])?;
    let better = need(block, &["better"])?;
    let mut ratios = Vec::new();
    for (key, _) in weights {
        let (mine, theirs) = match (gates::score::look(figures, key), gates::score::look(base, key)) {
            (Some(m), Some(t)) => (m, t),
            _ => return Ok(None),
        };
        let direction = match better.get(key) {
            Some(Json::Text(way)) if way.as_str() == "more" => 1.0,
            Some(Json::Text(way)) if way.as_str() == "less" => -1.0,
            _ => return refused(format!("engine.json does not say which way {} is better", key)),
        };
        ratios.push((key.clone(), gates::score::ratio(mine, theirs, direction, least, most)));
    }
    let index = gates::score::mean(&ratios, weights);
    Ok(Some((ratios, index)))
}
