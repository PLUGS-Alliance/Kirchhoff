//! `materials/add.py`: what many devices are made of, a home, a feeder or a country, from what the check wrote for
//! one device of each kind. Each figure is a Python float here, added plainly.

use crate::report::{padded, right};
use pyjson::Value;

fn number_at(value: &Value, path: &[&str]) -> Result<f64, String> {
    let mut here = value;
    for key in path {
        here = crate::board::field(here, key)?;
    }
    crate::board::float_of(here)
}

struct Metal {
    name: String,
    grams: f64,
    least: f64,
    most: f64,
    marks: Vec<(String, f64)>,
    lists: Value,
}

/// `add(pairs)`: the sum of `count` devices of each file, and the lines add.py prints.
pub fn add(pairs: &[(f64, Value)]) -> Result<(Value, Vec<String>), String> {
    let mut devices: Vec<(String, f64)> = Vec::new();
    let mut mass = 0.0;
    let mut watts = 0.0;
    let mut paid = 0.0;
    let mut metals: Vec<Metal> = Vec::new();
    for (count, one) in pairs {
        let count = *count;
        if count < 0.0 {
            return Err(format!("{} devices cannot be", pyjson::general(count, 6)));
        }
        let name = pyjson::str_of(crate::board::field(one, "device")?);
        match devices.iter_mut().find(|(have, _)| have.as_str() == name.as_str()) {
            Some(slot) => slot.1 += count,
            None => devices.push((name, 0.0 + count)),
        }
        mass += count * number_at(one, &["mass"])?;
        watts += count * number_at(one, &["per", "watts"])?;
        paid += count * number_at(one, &["worth", "paid_cad"])?;
        let cells = match crate::board::field(one, "metals")?.fields() {
            Some(cells) => cells.clone(),
            None => Vec::new(),
        };
        for (metal, cell) in &cells {
            let at = match metals.iter().position(|m| m.name.as_str() == metal.as_str()) {
                Some(at) => at,
                None => {
                    metals.push(Metal {
                        name: metal.clone(),
                        grams: 0.0,
                        least: 0.0,
                        most: 0.0,
                        marks: Vec::new(),
                        lists: crate::board::field(cell, "lists")?.clone(),
                    });
                    metals.len() - 1
                }
            };
            let into = &mut metals[at];
            into.grams += count * number_at(cell, &["grams"])?;
            into.least += count * number_at(cell, &["least"])?;
            into.most += count * number_at(cell, &["most"])?;
            if let Some(marks) = crate::board::field(cell, "marks")?.fields() {
                for (mark, grams) in marks {
                    let more = count * crate::board::float_of(grams)?;
                    match into.marks.iter_mut().find(|(have, _)| have.as_str() == mark.as_str()) {
                        Some(slot) => slot.1 += more,
                        None => into.marks.push((mark.clone(), 0.0 + more)),
                    }
                }
            }
        }
    }
    metals.sort_by(|a, b| {
        if b.grams > a.grams {
            std::cmp::Ordering::Greater
        } else if b.grams < a.grams {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    });
    let whole = pyjson::object(vec![
        ("devices", Value::Object(devices.iter().map(|(name, count)| (name.clone(), Value::Float(*count))).collect())),
        ("mass", Value::Float(mass)),
        (
            "metals",
            Value::Object(
                metals
                    .iter()
                    .map(|m| {
                        (
                            m.name.clone(),
                            pyjson::object(vec![
                                ("grams", Value::Float(m.grams)),
                                ("least", Value::Float(m.least)),
                                ("most", Value::Float(m.most)),
                                ("marks", Value::Object(m.marks.iter().map(|(mark, g)| (mark.clone(), Value::Float(*g))).collect())),
                                ("lists", m.lists.clone()),
                            ]),
                        )
                    })
                    .collect(),
            ),
        ),
        ("watts", Value::Float(watts)),
        ("paid_cad", Value::Float(paid)),
    ]);
    let mut lines = vec![format!(
        "{}: {} kg, and {} CAD as scrap",
        devices.iter().map(|(name, count)| format!("{} x {}", pyjson::fixed_grouped(*count, 0), name)).collect::<Vec<String>>().join(", "),
        pyjson::fixed_grouped(mass / 1000.0, 1),
        pyjson::fixed_grouped(paid, 2)
    )];
    for m in &metals {
        let on = match m.lists.items() {
            Some(items) => items.iter().map(pyjson::str_of).collect::<Vec<String>>().join(" "),
            None => String::new(),
        };
        lines.push(format!(
            "  {} {} kg ({} to {})  {}",
            padded(&m.name, 11),
            right(pyjson::fixed_grouped(m.grams / 1000.0, 3), 14),
            pyjson::fixed_grouped(m.least / 1000.0, 3),
            pyjson::fixed_grouped(m.most / 1000.0, 3),
            if on.is_empty() { String::from("on no list") } else { on }
        ));
    }
    Ok((whole, lines))
}
