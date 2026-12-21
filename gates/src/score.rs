//! The score of a hand-in, as `bench/score.py` gives it, and the class specification's index against the best so far, as
//! `bench/classspec.py` gives it.
//!
//!     score = completeness × index        if every gate holds, else 0
//!     index = exp(Σ w_k · ln r_k),         r_k = clamp((figure_k / reference_k)^d_k, 1/3, 3)
//!
//! with the weights `w_k` from `bench/weights.json` (they sum to 1) and `d_k` = +1 where more is better and −1 where less is.
//! The index is the weighted geometric mean of the ratios. `README.md` says where this aggregate comes from, and
//! `specs/Score.antt` states and proves its properties over the real numbers, and `src/gate.rt` proves the decision.

use crate::amount::{general, round_to};
use crate::data::{fields, number};
use json::Json;

/// Which way each figure of merit is better: +1 if more is better, −1 if less is. A figure's meaning, as `score.py`'s `better`.
pub fn direction(key: &str) -> Result<f64, String> {
    match key {
        "loss" => Ok(-1.0),
        "margin" => Ok(1.0),
        "heat" => Ok(1.0),
        "price" => Ok(-1.0),
        "mass" => Ok(-1.0),
        _ => Err(format!("no direction is known for the figure '{}'", key)),
    }
}

/// The ratios are held between these, so that no one figure can carry a design.
pub const LEAST_RATIO: f64 = 1.0 / 3.0;
pub const MOST_RATIO: f64 = 3.0;

/// The weights of the index, in the order the file gives them: `bench/weights.json`'s `index`.
pub fn weights(file: &Json) -> Result<Vec<(String, f64)>, String> {
    let index = match file.get("index") {
        Some(found) => found,
        None => return Err(String::from("weights.json has no index")),
    };
    let mut out = Vec::new();
    for (key, said) in fields(index) {
        out.push((key, number(&said)?));
    }
    Ok(out)
}

pub fn look(figures: &[(String, f64)], key: &str) -> Option<f64> {
    for (name, value) in figures {
        if name.as_str() == key {
            return Some(*value);
        }
    }
    None
}

/// Python's `min(a, b)` and `max(a, b)`: the first unless the second is less, or more.
fn py_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// One figure beside another, above 1 where it is better, held in [least, most].
pub fn ratio(figure: f64, base: f64, direction: f64, least: f64, most: f64) -> f64 {
    let plain = figure / base;
    let turned = if direction < 0.0 { 1.0 / plain } else { plain };
    py_min(most, py_max(least, turned))
}

/// Each figure beside the reference's, and the index of them all. `None` if a weighted figure is missing.
pub fn against(figures: &[(String, f64)], base: &[(String, f64)], weights: &[(String, f64)]) -> Result<Option<(Vec<(String, f64)>, f64)>, String> {
    let mut ratios = Vec::new();
    for (key, _) in weights {
        let (mine, theirs) = match (look(figures, key), look(base, key)) {
            (Some(m), Some(t)) => (m, t),
            _ => return Ok(None),
        };
        ratios.push((key.clone(), ratio(mine, theirs, direction(key)?, LEAST_RATIO, MOST_RATIO)));
    }
    Ok(Some((ratios.clone(), mean(&ratios, weights))))
}

/// The weighted geometric mean: exp of the weighted sum of the logarithms, summed in the weights' order.
pub fn mean(ratios: &[(String, f64)], weights: &[(String, f64)]) -> f64 {
    let mut total = 0.0;
    for (key, weight) in weights {
        if let Some(r) = look(ratios, key) {
            total = total + *weight * r.ln();
        }
    }
    total.exp()
}

/// The score: completeness × index, rounded to four places as the Bench keeps it, if the gate holds; else 0.
pub fn score(passed: bool, completeness: f64, index: f64) -> f64 {
    crate::gate::decide(passed, round_to(completeness * index, 4))
}

/// A kept score's gate: no station failed, no function that the device must have is missing, and every figure was there.
pub struct Gate {
    pub failed_stations: Vec<String>,
    pub missing_musts: Vec<String>,
}

impl Gate {
    pub fn of_result(result: &Json) -> Gate {
        let mut failed_stations = Vec::new();
        if let Some(Json::List(stations)) = result.get("stations") {
            for station in stations {
                if crate::data::text_at(station, "verdict") == Some("fail") {
                    if let Some(name) = crate::data::text_at(station, "station") {
                        failed_stations.push(String::from(name));
                    }
                }
            }
        }
        let mut missing_musts = Vec::new();
        if let Some(Json::List(musts)) = result.get("missing_musts") {
            for must in musts {
                if let Some(name) = crate::data::text(must) {
                    missing_musts.push(String::from(name));
                }
            }
        } else if let Some(Json::List(missing)) = result.get("missing") {
            for row in missing {
                if let Some(Json::Bool(true)) = row.get("must") {
                    if let Some(name) = crate::data::text_at(row, "function") {
                        missing_musts.push(String::from(name));
                    }
                }
            }
        }
        Gate { failed_stations, missing_musts }
    }

    pub fn holds(&self) -> bool {
        self.failed_stations.is_empty() && self.missing_musts.is_empty()
    }
}

/// The figures of a kept score, or of a file that is the figures alone.
pub fn figures_of(file: &Json) -> Result<Vec<(String, f64)>, String> {
    let figures = match file.get("figures") {
        Some(found) => found,
        None => file,
    };
    let mut out = Vec::new();
    for (key, said) in fields(figures) {
        if let Ok(value) = number(&said) {
            out.push((key, value));
        }
    }
    Ok(out)
}

/// The least headroom under a hard limit, as a share of it, and where it is: `score.py`'s `least_margin`. A count has no share.
pub fn least_margin(stations: &Json) -> Result<Option<(f64, String)>, String> {
    let mut best: Option<(f64, String)> = None;
    let list = match stations {
        Json::List(all) => all.clone(),
        _ => Vec::new(),
    };
    for station in &list {
        let name = crate::data::text_at(station, "station").unwrap_or("");
        // A kept score holds only each station's broken and nearest findings, and Python stops there too.
        let found = match station.get("findings") {
            Some(Json::List(all)) => all.clone(),
            _ => return Err(String::from("KeyError: 'findings'")),
        };
        for f in &found {
            let what = crate::data::text_at(f, "what").unwrap_or("");
            if crate::data::text_at(f, "sense") != Some("at most") || name == "heat" || name == "stage" || name == "ratings" || what.contains("false") || what.contains("healthy") {
                continue;
            }
            let value = match f.get("value") {
                Some(v) => number(v)?,
                None => return Err(String::from("a finding with no value")),
            };
            let limit = match f.get("limit") {
                Some(v) => number(v)?,
                None => return Err(String::from("a finding with no limit")),
            };
            let unit = crate::data::text_at(f, "unit").unwrap_or("");
            let share = if unit == "dB" {
                1.0 - 10.0f64.powf((value - limit) / 20.0)
            } else if limit != 0.0 {
                1.0 - value / limit
            } else {
                continue;
            };
            let take = match &best {
                Some((least, _)) => share < *least,
                None => true,
            };
            if take {
                let mut on = Vec::new();
                if let Some(Json::List(places)) = f.get("on") {
                    for place in places {
                        if let Some(t) = crate::data::text(place) {
                            on.push(String::from(t));
                        }
                    }
                }
                let says = format!("{}, {}: {}: {} of {} {}", name, on.join(" "), what, general(value), general(limit), unit);
                best = Some((share, says));
            }
        }
    }
    Ok(best)
}

/// For each figure, the best value that any ranked design has reached, and which design: `classspec.py`'s `best_so_far`.
pub fn best_so_far(kept: &[(String, Json)]) -> Result<Vec<(String, f64, String)>, String> {
    let mut best: Vec<(String, f64, String)> = Vec::new();
    for key in ["loss", "margin", "heat", "price", "mass"] {
        let sense = direction(key)?;
        for (name, result) in kept {
            if !crate::data::is_true(result, "ranked") {
                continue;
            }
            let value = match look(&figures_of(result)?, key) {
                Some(v) => v,
                None => continue,
            };
            let mut place = None;
            for at in 0..best.len() {
                if best[at].0.as_str() == key {
                    place = Some(at);
                }
            }
            match place {
                None => best.push((String::from(key), value, name.clone())),
                Some(at) => {
                    if (value - best[at].1) * sense > 0.0 {
                        best[at] = (String::from(key), value, name.clone());
                    }
                }
            }
        }
    }
    Ok(best)
}

/// Each figure beside the best so far, held in [1/3, 1], and their weighted geometric mean: `classspec.py`'s `against_best`.
pub fn against_best(figures: &[(String, f64)], best: &[(String, f64, String)], weights: &[(String, f64)]) -> Result<(Vec<(String, f64)>, Option<f64>), String> {
    let mut ratios = Vec::new();
    for (key, _) in weights {
        let mine = look(figures, key);
        let mut theirs = None;
        for (name, value, _) in best {
            if name == key {
                theirs = Some(*value);
            }
        }
        if let (Some(m), Some(t)) = (mine, theirs) {
            ratios.push((key.clone(), ratio(m, t, direction(key)?, LEAST_RATIO, 1.0)));
        }
    }
    if ratios.len() < weights.len() {
        return Ok((ratios, None));
    }
    let index = mean(&ratios, weights);
    Ok((ratios, Some(index)))
}

#[test]
fn the_reference_scores_one() {
    let weights = vec![(String::from("loss"), 0.35), (String::from("margin"), 0.2), (String::from("heat"), 0.15), (String::from("price"), 0.15), (String::from("mass"), 0.15)];
    let figures = vec![(String::from("loss"), 0.0736), (String::from("margin"), 0.11004), (String::from("heat"), 0.01771), (String::from("price"), 50.518), (String::from("mass"), 397.28)];
    let found = against(&figures, &figures, &weights);
    assert!(matches!(found, Ok(Some(_))));
    if let Ok(Some((_, index))) = found {
        assert!(index == 1.0);
        assert!(score(true, 1.0, index) == 1.0);
        assert!(score(false, 1.0, index) == 0.0);
    }
}

#[test]
fn a_clamped_ratio_stays_in_its_bounds() {
    assert!(ratio(10.0, 1.0, 1.0, LEAST_RATIO, MOST_RATIO) == 3.0);
    assert!(ratio(10.0, 1.0, -1.0, LEAST_RATIO, MOST_RATIO) == 1.0 / 3.0);
    assert!(ratio(2.0, 1.0, -1.0, LEAST_RATIO, MOST_RATIO) == 0.5);
}
