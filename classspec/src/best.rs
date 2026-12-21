//! The index against the best so far, as bench/classspec.py computes it in binary64. `specs/Best.antt` states it over
//! the real numbers and proves what it promises: a failed gate gives 0, each ratio lies in [1/3, 1], a design best on
//! every figure has 1, and the index never falls when a figure improves.
//!
//!     ratio_k = hold(least, most, (figure_k / best_k)^d_k)       d_k = +1 where more is better, -1 where less is
//!     index   = exp(Σ w_k · ln ratio_k)                           over the index's weights, in their order
//!
//! `hold` (src/hold.rt) is proved to give a value between the bounds. The logarithm and the exponential are the
//! nearest floats to the true values (Rattle's `ln_nearest` and `exp_nearest`), which is what the C library's `log`
//! and `exp` give Python on nearly every input.

use crate::facts::{Class, Weights};
use crate::hold::hold;
use crate::value::{float, number};
use engine::ports::{refused, Refused};
use pyjson::{Num, Value};

/// The best value that any ranked design has reached on one figure, and which design.
pub struct Best {
    pub key: String,
    pub value: Value,
    pub design: String,
}

/// For each figure, the best value that any ranked design has reached, and which design: the first to reach it, in
/// the order the designs are given.
pub fn best_so_far(kept: &[(String, Value)], class: &Class) -> Result<Vec<Best>, Refused> {
    let mut best: Vec<Best> = Vec::new();
    for (name, result) in kept {
        if !crate::value::got(result, "ranked").truthy() {
            continue;
        }
        let figures = crate::value::at(result, "figures")?;
        for (key, sense) in &class.better {
            let value = crate::value::got(figures, key);
            if let Value::Null = value {
                continue;
            }
            let mut i = 0;
            let mut held = None;
            while i < best.len() {
                if best[i].key.as_str() == key.as_str() {
                    held = Some(i);
                }
                i += 1;
            }
            match held {
                None => best.push(Best { key: key.clone(), value, design: name.clone() }),
                Some(i) => {
                    let gain = number(&value)?.sub(number(&best[i].value)?).mul(Num::Int(*sense));
                    if gain.float() > 0.0 {
                        best[i] = Best { key: key.clone(), value, design: name.clone() };
                    }
                }
            }
        }
    }
    Ok(best)
}

pub fn best_of<'a>(best: &'a [Best], key: &str) -> Option<&'a Best> {
    for one in best {
        if one.key.as_str() == key {
            return Some(one);
        }
    }
    None
}

/// `x ** d` for d = +1 or -1: Python calls `pow`, which gives `x` and the nearest float to `1 / x`.
fn turned(x: f64, sense: i128) -> f64 {
    if sense > 0 {
        x
    } else {
        1.0 / x
    }
}

/// Each figure's ratio to the best so far, held in [least, most], and the index when every weighted figure has one.
pub fn against_best(figures: &Value, best: &[Best], weights: &Weights, class: &Class) -> Result<(Vec<(String, f64)>, Option<f64>), Refused> {
    if !(class.least <= class.most) {
        return refused(String::from("the bounds of the ratio against the best are the wrong way round"));
    }
    let mut ratios = Vec::new();
    for (key, _) in &weights.index {
        let (Some(value), Some(top)) = (figures.get(key), best_of(best, key)) else {
            continue;
        };
        let Some(sense) = class.sense(key) else {
            return refused(format!("bench/classspec.json does not say which way {} is better", key));
        };
        let x = number(value)?.div(number(&top.value)?).float();
        ratios.push((key.clone(), hold(class.least, class.most, turned(x, sense))));
    }
    if ratios.len() < weights.index.len() {
        return Ok((ratios, None));
    }
    let mut total = 0.0;
    let mut i = 0;
    while i < weights.index.len() {
        total = total + float(&weights.index[i].1)? * ratios[i].1.ln_nearest();
        i += 1;
    }
    Ok((ratios, Some(total.exp_nearest())))
}

pub fn ratio_of(ratios: &[(String, f64)], key: &str) -> Option<f64> {
    for (name, x) in ratios {
        if name.as_str() == key {
            return Some(*x);
        }
    }
    None
}
