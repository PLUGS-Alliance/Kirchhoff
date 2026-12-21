//! An estimate of each part's temperature at full load, with the spread that the heat station found for the reference,
//! as bench/score.py's `heat` works it out from the loads' losses. Its figures are bench/circuit.json's `heat`.

use crate::design::Design;
use crate::facts::{number, text, Facts};
use crate::pyfmt::{fixed, round_to};
use crate::station::{finding, on, station, Num, Station};
use crate::Limits;
use json::Json;

/// One part's estimate: its temperature and its limit, in degC.
pub struct Hot {
    pub part: String,
    pub degrees: f64,
    pub limit: f64,
}

fn looked_up(table: &Json, key: &str) -> Option<f64> {
    match table.get(key) {
        Some(found) => number(found).ok(),
        None => None,
    }
}

fn listed(items: &[String], key: &str) -> bool {
    for item in items {
        if item.as_str() == key {
            return true;
        }
    }
    false
}

/// What each part loses, from the loads' figures at full load, as written.
fn lost_at(lost: &[(String, Json)], part: &str) -> Result<f64, String> {
    for (name, watts) in lost {
        if name.as_str() == part {
            return number(watts);
        }
    }
    Ok(0.0)
}

/// Each part's temperature, and the box's air.
pub fn estimate<L: Limits>(design: &Design, facts: &Facts, limits: &L, lost: &[(String, Json)]) -> Result<(Vec<Hot>, f64), String> {
    let margin = facts.number(&["heat", "margin"])?;
    let mut total = 0.0;
    for (_, watts) in lost {
        total += number(watts)?;
    }
    let total = total * margin + facts.number(&["heat", "board_watts"])?;
    let air = limits.limit("hot_air")?;
    let box_air = air + facts.number(&["heat", "box"])? * total;
    let over_box = facts.fact(&["heat", "over_box"])?;
    let ceiling = facts.fact(&["heat", "ceiling"])?;
    let by_type = facts.fact(&["heat", "by_type"])?;
    let plain = facts.fact(&["heat", "plain"])?;
    let on_sheet = facts.texts(&["heat", "on_sheet"])?;
    let otherwise = facts.number(&["heat", "otherwise"])?;
    let mark = text(crate::facts::path(&facts.family, &["builder", "names", "board_mark"])?)?;
    let cold = limits.table("cold_margin")?;
    let mut rows = Vec::new();
    for part in &design.c.parts {
        if part.name.ends_with(mark.as_str()) {
            continue;
        }
        let kind = part.kind.clone();
        let own = design.c.type_of(part)?;
        let watts = lost_at(lost, part.name.as_str())? * margin;
        if kind.as_str() == "relay" {
            // Its coil is hotter than the air round it, and the sheet's limit is for that air.
            let most = match looked_up(ceiling, "relay") {
                Some(x) => x,
                None => return Err(String::from("KeyError: 'relay'")),
            };
            rows.push(Hot { part: part.name.clone(), degrees: box_air, limit: design.figure_or(part.name.as_str(), "ceiling", most)? });
            continue;
        }
        let own_kind = match own.get("kind") {
            Some(Json::Text(k)) => Some(k.clone()),
            _ => None,
        };
        let key = match own_kind {
            Some(k) if over_box.get(k.as_str()).is_some() => k,
            _ => match by_type.get(part.type_name.as_str()) {
                Some(found) => text(found)?,
                None => kind.clone(),
            },
        };
        // For a semiconductor the spread is what comes on top of its sheet's figure. For the others it's all there is.
        let inside = if listed(&on_sheet, key.as_str()) { design.figure_or(part.name.as_str(), "inside", 0.0)? } else { 0.0 };
        let limit = match part.body.get("plain") {
            Some(Json::Text(p)) if !p.is_empty() => match looked_up(plain, p.as_str()) {
                Some(x) => x,
                None => return Err(format!("KeyError: '{}'", p)),
            },
            _ => {
                let most = match looked_up(ceiling, kind.as_str()) {
                    Some(x) => x,
                    None => facts.number(&["heat", "ceiling", "otherwise"])?,
                };
                design.figure_or(part.name.as_str(), "ceiling", most)?
            }
        };
        // A device file has the cold margin taken off already.
        let taken = if own.get("heat").is_some() {
            0.0
        } else {
            let which = if cold.get(key.as_str()).is_some() { key.as_str() } else { kind.as_str() };
            looked_up(&cold, which).unwrap_or(0.0)
        };
        let spread = match looked_up(over_box, key.as_str()) {
            Some(x) => x,
            None => otherwise,
        };
        rows.push(Hot { part: part.name.clone(), degrees: box_air + watts * (inside + spread), limit: limit - taken });
    }
    Ok((rows, box_air))
}

/// The heat station, from the loads' figures at full load, as bench/score.py adds it; `None` when the loads have none.
/// With it, the rows `[part, degrees, limit]` that the score's heat figure reads.
pub fn heat<L: Limits>(design: &Design, facts: &Facts, limits: &L, loads: &Json) -> Result<Option<(Station, Json)>, String> {
    let shares = facts.numbers(&["stations", "loads", "shares"])?;
    let full_key = match shares.last() {
        Some(last) => fixed(*last, 2),
        None => return Err(String::from("IndexError: list index out of range")),
    };
    let full = match loads.get("loads").and_then(|l| l.get(full_key.as_str())) {
        Some(found) => found,
        None => return Ok(None),
    };
    let lost = match full.get("losses") {
        Some(Json::Object(fields)) => fields.clone(),
        _ => Vec::new(),
    };
    let (rows, box_air) = estimate(design, facts, limits, &lost)?;
    let mut findings = Vec::new();
    for row in &rows {
        findings.push(finding(&on(format!("part:{}", row.part).as_str()), "temperature at 50 degC and full load, estimated", row.degrees, Num::Float(row.limit), "degC", true));
    }
    // What a resistor may lose falls by a fifth in a box this hot.
    let derated = facts.text(&["heat", "derated"])?;
    let derating = limits.limit("resistor_derating")?;
    for part in &design.c.parts {
        let plain = match part.body.get("plain") {
            Some(Json::Text(p)) => p.clone(),
            _ => String::new(),
        };
        if plain == derated && part.body.get("watts").is_some() {
            let most = round_to(design.figure(part.name.as_str(), "watts")? * derating, 3);
            findings.push(finding(&on(format!("part:{}", part.name).as_str()), "what it loses", lost_at(&lost, part.name.as_str())?, Num::Float(most), "W", true));
        }
    }
    let air = limits.limit("hot_air")?;
    let mut hot: Option<usize> = None;
    let mut k = 0;
    while k < rows.len() {
        let near = (rows[k].degrees - air) / (rows[k].limit - air);
        match hot {
            None => hot = Some(k),
            Some(best) => {
                if near > (rows[best].degrees - air) / (rows[best].limit - air) {
                    hot = Some(k);
                }
            }
        }
        k += 1;
    }
    let Some(hot) = hot else {
        return Err(String::from("ValueError: max() arg is an empty sequence"));
    };
    let says = format!(
        "about {} degC in the box; the nearest to its limit is {} at {} of {} degC",
        fixed(box_air, 0),
        rows[hot].part,
        fixed(rows[hot].degrees, 0),
        fixed(rows[hot].limit, 0)
    );
    let mut table = Vec::new();
    for row in &rows {
        table.push(Json::List(vec![json::text(row.part.as_str()), crate::station::float(row.degrees), crate::station::float(row.limit)]));
    }
    Ok(Some((station("heat", says, findings, Vec::new()), Json::List(table))))
}
