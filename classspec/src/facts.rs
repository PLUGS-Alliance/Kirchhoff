//! The facts that the three programs read, which bench/classspec.py and bench/scorecard.py read too: how a hand-in
//! meets each merit, the bounds of the ratio against the best so far, M8's draws (bench/classspec.json), how the
//! scorecard shows each figure (bench/scorecard.json), and which way each figure is better, a fact of the score that is
//! written once in engine/engine.json (`score.better`). No figure, row id or station name is written in the code.

use crate::value::{at, float, has, items, number, path, text, texts};
use engine::config::{Config, Grader};
use engine::ports::{refused, Refused};
use pyjson::Value;

pub const CLASS: &str = "bench/classspec.json";
pub const CARD: &str = "bench/scorecard.json";

/// How a hand-in meets one of the class's merits: the figure that grades it, if any, and how.
pub struct Meets {
    pub id: String,
    pub figure: Option<String>,
    pub how: String,
}

/// One uncertain figure of M8's draws: where it is in a built device, its spread, its unit, and what its draw is
/// divided by.
pub struct Drawn {
    pub spread: String,
    pub at: Vec<String>,
    pub unit: String,
    /// Whether the draw is divided by the low line.
    pub over_low_line: bool,
}

/// How far a figure can sit from what the design says: one standard deviation (a normal draw of mean 1), or the
/// range of a uniform draw.
pub struct Spread {
    pub key: String,
    pub sigma: Option<f64>,
    pub range: Option<(f64, f64)>,
    pub why: Value,
}

pub struct Plan {
    pub draws: usize,
    pub seed: u64,
    pub salt: String,
    pub figures: Vec<Drawn>,
    /// bench/circuit.json's low line, where the caller read it: only M8's draws need it.
    pub low_line: Option<f64>,
    pub fill_and_empty: String,
    pub on: String,
    pub share_digits: i64,
    pub percent_digits: i64,
}

/// bench/classspec.json, with engine/engine.json's `score.better`.
pub struct Class {
    /// The class whose merits these are, such as `micro-inverter`, if the file says it.
    pub of: Option<String>,
    pub merits: Vec<Meets>,
    pub builds_figure: String,
    pub builds_weight: Vec<String>,
    /// Each figure and which way it is better: +1 for more, -1 for less.
    pub better: Vec<(String, i128)>,
    pub better_words: Vec<(String, String)>,
    pub least: f64,
    pub most: f64,
    pub digits: i64,
    pub shared_core: Value,
    pub gate_rule: Value,
    pub note: Value,
    pub plan: Plan,
    pub spreads: Vec<Spread>,
    pub stamp: Value,
}

fn whole(value: &Value) -> Result<i64, Refused> {
    match number(value)? {
        pyjson::Num::Int(i) if i >= 0 && i <= 1_000_000_000 => Ok(i as i64),
        _ => refused(String::from("a count in the facts is not a whole number")),
    }
}

/// Where the score's facts are, and the key of `better` in them.
pub const SCORE: &str = "engine/engine.json";

impl Class {
    /// Refused if these are another class's merits. Every class numbers its merits M1, M2 and so on, so an id alone
    /// does not say whose merit it is.
    pub fn is_of(self, graded: &str) -> Result<Class, Refused> {
        if let Some(of) = &self.of {
            if of.as_str() != graded {
                return refused(format!("{} says how a hand-in meets the merits of the {} class, and this is the {} class", CLASS, of, graded));
            }
        }
        Ok(self)
    }

    /// `raw` is bench/classspec.json; `senses` is engine/engine.json's `score.better`; `low_line` is bench/circuit.json's
    /// `stations.stage.low_mains`, the share of the rated voltage that the hand formulas take as the line, for a caller
    /// that makes M8's draws.
    pub fn read(raw: &Value, senses: &Value, low_line: Option<f64>) -> Result<Class, Refused> {
        let mut merits = Vec::new();
        for (id, row) in crate::value::fields(at(raw, "merits")?)? {
            let figure = match at(row, "figure")? {
                Value::Null => None,
                other => Some(text(other)?),
            };
            merits.push(Meets { id: id.clone(), figure, how: text(at(row, "how")?)? });
        }
        let mut better = Vec::new();
        let mut better_words = Vec::new();
        for (key, word) in crate::value::fields(senses)? {
            let word = text(word)?;
            let sense = match word.as_str() {
                "more" => 1,
                "less" => -1,
                _ => return refused(format!("{}: {} is better {}, which is neither more nor less", SCORE, key, word)),
            };
            better.push((key.clone(), sense));
            better_words.push((key.clone(), word));
        }
        let bounds = at(raw, "against_best")?;
        let builds = at(raw, "builds")?;
        let mut figures = Vec::new();
        for figure in items(at(builds, "figures")?)? {
            figures.push(Drawn {
                spread: text(at(figure, "spread")?)?,
                at: texts(at(figure, "at")?)?,
                unit: text(at(figure, "unit")?)?,
                over_low_line: has(figure, "over_low_line") && at(figure, "over_low_line")?.truthy(),
            });
        }
        let limits = at(builds, "limits")?;
        let digits = at(builds, "digits")?;
        let plan = Plan {
            draws: whole(at(builds, "draws")?)? as usize,
            seed: whole(at(builds, "seed")?)? as u64,
            salt: text(at(builds, "salt")?)?,
            figures,
            low_line,
            fill_and_empty: text(at(limits, "fill_and_empty")?)?,
            on: text(at(limits, "on")?)?,
            share_digits: whole(at(digits, "share")?)?,
            percent_digits: whole(at(digits, "percent")?)?,
        };
        let mut spreads = Vec::new();
        for (key, one) in crate::value::fields(at(raw, "spreads")?)? {
            let sigma = if has(one, "sigma") { Some(float(at(one, "sigma")?)?) } else { None };
            let range = if sigma.is_none() {
                let both = items(at(one, "range")?)?;
                if both.len() != 2 {
                    return refused(format!("{}: the range of {} is not two numbers", CLASS, key));
                }
                Some((float(&both[0])?, float(&both[1])?))
            } else {
                None
            };
            spreads.push(Spread { key: key.clone(), sigma, range, why: at(one, "why")?.clone() });
        }
        for figure in &plan.figures {
            let mut known = false;
            for spread in &spreads {
                if spread.key.as_str() == figure.spread.as_str() {
                    known = true;
                }
            }
            if !known {
                return refused(format!("{}: M8 draws {}, and there is no such spread", CLASS, figure.spread));
            }
        }
        Ok(Class {
            of: match raw.get("class") {
                Some(Value::Text(of)) => Some(of.clone()),
                _ => None,
            },
            merits,
            builds_figure: text(at(raw, "builds_figure")?)?,
            builds_weight: texts(at(raw, "builds_weight")?)?,
            better,
            better_words,
            least: float(at(bounds, "least")?)?,
            most: float(at(bounds, "most")?)?,
            digits: whole(at(bounds, "digits")?)?,
            shared_core: at(raw, "shared_core")?.clone(),
            gate_rule: at(raw, "gate_rule")?.clone(),
            note: at(raw, "note")?.clone(),
            plan,
            spreads,
            stamp: at(raw, "stamp")?.clone(),
        })
    }

    /// How a hand-in meets one merit, by the merit's id.
    pub fn meets(&self, id: &str) -> Option<&Meets> {
        for one in &self.merits {
            if one.id.as_str() == id {
                return Some(one);
            }
        }
        None
    }

    /// Which way a figure is better, if the facts say.
    pub fn sense(&self, key: &str) -> Option<i128> {
        for (name, sense) in &self.better {
            if name.as_str() == key {
                return Some(*sense);
            }
        }
        None
    }

    pub fn spread(&self, key: &str) -> Option<&Spread> {
        for one in &self.spreads {
            if one.key.as_str() == key {
                return Some(one);
            }
        }
        None
    }
}

/// The engine's stamp, told which graders this run rests on and how far each is proved: those that engine.json lists
/// (their states read from there) and the program's own (from its facts file).
pub fn graders(config: &mut Config, stamp: &Value) -> Result<String, Refused> {
    let kind = text(at(stamp, "kind")?)?;
    let mut chosen = Vec::new();
    for name in texts(at(stamp, "from_engine")?)? {
        let mut found = false;
        for grader in &config.proved {
            if grader.crate_name.as_str() == name.as_str() {
                let mut one = grader.clone();
                one.kinds = vec![kind.clone()];
                chosen.push(one);
                found = true;
            }
        }
        if !found {
            return refused(format!("engine/engine.json says nothing of {}", name));
        }
    }
    for own in items(at(stamp, "own")?)? {
        chosen.push(Grader {
            crate_name: text(at(own, "crate")?)?,
            state: text(at(own, "state")?)?,
            proved: match own.get("proved") {
                Some(said) => text(said)?,
                None => String::new(),
            },
            why: match own.get("why") {
                Some(said) => text(said)?,
                None => String::new(),
            },
            kinds: vec![kind.clone()],
        });
    }
    config.proved = chosen;
    Ok(kind)
}

/// bench/weights.json: the index's weights in order, as written, and M8's weight.
pub struct Weights {
    pub index: Vec<(String, Value)>,
    pub builds: Value,
}

impl Weights {
    /// `raw` is the weights file and `key` the table in it that the score weighs by: engine/engine.json's
    /// `score.weights` and `score.weights_key`.
    pub fn read(raw: &Value, key: &str, class: &Class) -> Result<Weights, Refused> {
        let mut index = Vec::new();
        for (key, weight) in crate::value::fields(at(raw, key)?)? {
            number(weight)?;
            index.push((key.clone(), weight.clone()));
        }
        Ok(Weights { index, builds: path(raw, &class.builds_weight)?.clone() })
    }

    pub fn of(&self, key: &str) -> Option<&Value> {
        for (name, weight) in &self.index {
            if name.as_str() == key {
                return Some(weight);
            }
        }
        None
    }
}
