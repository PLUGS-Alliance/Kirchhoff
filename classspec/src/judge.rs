//! bench/classspec.py's `judge`: for each kept design, the Specification as a gate, each of the class's figures of
//! merit beside PLUGS's reference and beside the best so far, and M8. The core reads what it is given and returns the
//! `class_spec` block of each design; the caller reads the files, stamps and writes them (cli/classspec.rs).

use crate::best::{against_best, best_of, best_so_far, ratio_of};
use crate::facts::{Class, Weights};
use crate::value::{at, got, object, rounded, text, text_value};
use engine::ports::{refused, Refused};
use pyjson::Value;

/// One of the class's figures of merit, from PLUGS's class file, with how a hand-in meets it.
pub struct Merit {
    pub id: String,
    pub name: String,
    pub figure: Option<String>,
    pub how: String,
}

/// The class's merits, in the class file's order, each with how a hand-in meets it. A merit that the facts don't
/// cover is refused.
pub fn merit_rows(class_document: &Value, class: &Class) -> Result<Vec<Merit>, Refused> {
    let mut out = Vec::new();
    for row in crate::value::items(at(class_document, "merit")?)? {
        let id = text(at(row, "id")?)?;
        let Some(meets) = class.meets(&id) else {
            return refused(format!("the class has a merit {}, and the class's merits file does not say how a hand-in meets it", id));
        };
        out.push(Merit {
            id: id.clone(),
            name: text(at(row, "name")?)?,
            figure: meets.figure.clone(),
            how: meets.how.replace("{draws}", &format!("{}", class.plan.draws)),
        });
    }
    Ok(out)
}

/// What one design comes to: its `class_spec` block and the line of the table.
pub struct Judged {
    pub name: String,
    pub class_spec: Value,
    pub score: Value,
    pub index: Value,
    pub index_best: Option<f64>,
    pub share: Option<f64>,
}

/// The `class_spec` block of each kept design, given the kept designs in sorted order and M8's share for each.
pub fn judge(kept: &[(String, Value)], shares: &[Option<f64>], class: &Class, weights: &Weights, merits: &[Merit], line: &str) -> Result<Vec<Judged>, Refused> {
    let best = best_so_far(kept, class)?;
    let mut out = Vec::new();
    let mut i = 0;
    while i < kept.len() {
        let (name, result) = (&kept[i].0, &kept[i].1);
        let share = shares[i];
        let empty = Value::Object(Vec::new());
        let figures = match result.get("figures") {
            Some(found) => found.clone(),
            None => empty.clone(),
        };
        let ranked = got(result, "ranked").truthy();
        let (ratios, index_best) = if ranked { against_best(&figures, &best, weights, class)? } else { (Vec::new(), None) };
        let mut rows = Vec::new();
        for merit in merits {
            let mut row = vec![
                (String::from("id"), text_value(&merit.id)),
                (String::from("name"), text_value(&merit.name)),
                (String::from("how"), text_value(&merit.how)),
            ];
            match &merit.figure {
                Some(key) if key.as_str() == class.builds_figure.as_str() => {
                    put(&mut row, "value", match share {
                        None => Value::Null,
                        Some(x) => rounded(x * 100.0, class.plan.percent_digits),
                    });
                    put(&mut row, "unit", text_value("%"));
                    put(&mut row, "weight", weights.builds.clone());
                    put(&mut row, "graded", Value::Bool(false));
                }
                Some(key) => {
                    let Some(weight) = weights.of(key) else {
                        return refused(format!("the class's weights file has no weight for {}", key));
                    };
                    let ratios_kept = match result.get("ratios") {
                        Some(found) => found.clone(),
                        None => empty.clone(),
                    };
                    put(&mut row, "key", text_value(key));
                    put(&mut row, "value", got(&figures, key));
                    put(&mut row, "weight", weight.clone());
                    put(&mut row, "graded", Value::Bool(true));
                    put(&mut row, "vs_reference", got(&ratios_kept, key));
                    put(&mut row, "vs_best", match ratio_of(&ratios, key) {
                        None => Value::Null,
                        Some(x) => rounded(x, class.digits),
                    });
                    put(&mut row, "best", match best_of(&best, key) {
                        None => Value::Null,
                        Some(top) => object(vec![("value", top.value.clone()), ("design", text_value(&top.design))]),
                    });
                }
                None => {
                    put(&mut row, "graded", Value::Bool(false));
                    put(&mut row, "weight", pyjson::int(0));
                }
            }
            rows.push(Value::Object(row));
        }
        let mut failed = Vec::new();
        if let Some(Value::List(stations)) = result.get("stations") {
            for got_one in stations {
                if let Some(Value::Text(verdict)) = got_one.get("verdict") {
                    if verdict.as_str() == "fail" {
                        failed.push(at(got_one, "station")?.clone());
                    }
                }
            }
        }
        let musts = match result.get("missing_musts") {
            Some(found) => found.clone(),
            None => {
                let mut musts = Vec::new();
                if let Some(missing) = result.get("missing") {
                    for row in crate::value::items(missing)? {
                        if got(row, "must").truthy() {
                            musts.push(at(row, "function")?.clone());
                        }
                    }
                }
                Value::List(musts)
            }
        };
        let design = match result.get("design") {
            Some(Value::Null) | None => empty.clone(),
            Some(found) => found.clone(),
        };
        let parts = match design.get("parts") {
            Some(found) => crate::value::len(found)?,
            None => 0,
        };
        let mut spreads = Vec::new();
        for spread in &class.spreads {
            spreads.push((spread.key.clone(), spread.why.clone()));
        }
        let block = object(vec![
            ("specification", text_value(line)),
            ("gate", object(vec![
                ("passed", Value::Bool(ranked)),
                ("failed", Value::List(failed)),
                ("missing_musts", musts),
                ("rule", class.gate_rule.clone()),
            ])),
            ("merits", Value::List(rows)),
            ("shared_core", class.shared_core.clone()),
            ("core", object(vec![
                ("parts", pyjson::int(parts as i128)),
                ("price_usd", got(&figures, "price")),
                ("mass_g", got(&figures, "mass")),
                ("least_margin", got(result, "least_margin")),
                ("builds_that_pass", match share {
                    None => Value::Null,
                    Some(x) => rounded(x, class.plan.share_digits),
                }),
            ])),
            ("index_reference", got(result, "index")),
            ("index_best", match index_best {
                None => Value::Null,
                Some(x) => rounded(x, class.digits),
            }),
            ("spreads", Value::Object(spreads)),
            ("note", class.note.clone()),
        ]);
        out.push(Judged { name: name.clone(), class_spec: block, score: got(result, "score"), index: got(result, "index"), index_best, share });
        i += 1;
    }
    Ok(out)
}

fn put(row: &mut Vec<(String, Value)>, key: &str, value: Value) {
    pyjson::put(row, key, value);
}

/// The kept result with its new `class_spec`, `specification` and `stamp`, in the places Python's dict keeps them.
pub fn stamped(result: &Value, judged: &Judged, line: &str, stamp: &Value) -> Value {
    let mut whole = result.clone();
    whole.put("class_spec", judged.class_spec.clone());
    whole.put("specification", text_value(line));
    whole.put("stamp", stamp.clone());
    whole
}

/// `f'{x:.3f}'`, or nothing for `None`.
fn three(value: &Value) -> String {
    match pyjson::number(value) {
        Some(n) => pyjson::fixed(n.float(), 3),
        None => String::new(),
    }
}

fn pad_left(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut n = text.chars().count();
    while n < width {
        out.push(' ');
        n += 1;
    }
    out.push_str(text);
    out
}

fn pad_right(text: &str, width: usize) -> String {
    let mut out = String::from(text);
    let mut n = text.chars().count();
    while n < width {
        out.push(' ');
        n += 1;
    }
    out
}

/// What bench/classspec.py prints: the specification, the stamp and one line for each design.
pub fn table(stamp: &Value, line: &str, judged: &[Judged]) -> Result<Vec<String>, Refused> {
    let mut out = Vec::new();
    out.push(format!("graded against: {}", line));
    out.push(format!(
        "stamp {}: tests {}, bench {}, pool {}, weights {}",
        pyjson::str_of(at(stamp, "id")?),
        pyjson::str_of(at(stamp, "tests")?),
        pyjson::str_of(at(stamp, "bench")?),
        pyjson::str_of(at(stamp, "pool")?),
        pyjson::str_of(at(stamp, "weights")?)
    ));
    out.push(String::new());
    out.push(format!("{} {} {} {} {}", pad_right("design", 22), pad_left("score", 6), pad_left("vs ref", 7), pad_left("vs best", 8), pad_left("M8 builds", 10)));
    for one in judged {
        let best = match one.index_best {
            Some(x) => pyjson::fixed(x, 3),
            None => String::new(),
        };
        let share = match one.share {
            Some(x) => pyjson::percent(x, 1),
            None => String::new(),
        };
        out.push(format!(
            "{} {} {} {} {}",
            pad_right(&one.name, 22),
            pad_left(&three(&one.score), 6),
            pad_left(&three(&one.index), 7),
            pad_left(&best, 8),
            pad_left(&share, 10)
        ));
    }
    Ok(out)
}
