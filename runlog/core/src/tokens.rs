//! Tokens from Claude Code's transcripts, and their dollars at list price.
//!
//! A transcript is a file of JSON lines. A line whose `message` has a `usage` and an `id` records what one message
//! of a model used. One message can have several lines, and the last one counts. The tokens of each model are
//! summed: input, cache writes for 5 minutes and for an hour, cache reads, and output (`runs/log.py`'s `used`).

use crate::{fault, Fault};
use pyjson::{number, value_of, Num, Value};
use std::collections::BTreeMap;

/// The five sums, in the order the log writes them.
pub const COLUMNS: [&str; 5] = ["input", "write_5m", "write_1h", "read", "output"];

/// Each model's five sums, in the order the models first appear.
pub type Sums = Vec<(String, [Num; 5])>;

/// One line of a transcript that records a message's use.
#[derive(Clone)]
pub struct Said {
    /// The message's id, as a key: the text itself for a text (as every transcript has), else its JSON.
    pub key: String,
    pub model: Value,
    pub usage: Value,
}

/// Whether a line can't hold a message's use, so that reading it can be skipped: it opens an object, so Python reads
/// it as a dict with no `.get` fault, and it has neither `usage` nor an escape that could spell it.
fn passes_by(line: &str) -> bool {
    let trimmed = line.trim_start_matches(|c: char| c == ' ' || c == '\t' || c == '\n' || c == '\r');
    trimmed.starts_with('{') && !line.contains("usage") && !line.contains("\\u006") && !line.contains("\\u007")
}

/// The messages' uses in one transcript's text, in order (`for line in open(file, errors='replace')`).
pub fn messages(text: &str) -> Result<Vec<Said>, Fault> {
    let mut found = Vec::new();
    for line in pyjson::text::file_lines(text) {
        if passes_by(&line) {
            continue;
        }
        let Ok(value) = pyjson::loads(&line) else {
            continue;
        };
        if value.fields().is_none() {
            return fault("AttributeError", format!("'{}' object has no attribute 'get'", value.type_name()));
        }
        let Some(said) = value.get("message") else {
            continue;
        };
        if said.fields().is_none() {
            continue;
        }
        let usage = match said.get("usage") {
            Some(usage) if usage.truthy() => usage.clone(),
            _ => continue,
        };
        let id = match said.get("id") {
            Some(id) if id.truthy() => id,
            _ => continue,
        };
        let key = match id {
            Value::Text(text) => text.clone(),
            Value::List(_) | Value::Object(_) => return fault("TypeError", format!("unhashable type: '{}'", id.type_name())),
            other => format!("\u{0}{}", pyjson::dumps(other)),
        };
        let model = match said.get("model") {
            Some(model) => model.clone(),
            None => pyjson::text("?"),
        };
        found.push(Said { key, model, usage });
    }
    Ok(found)
}

/// `value or 0`, where the value must then be a number.
fn or_zero(value: Option<&Value>) -> Result<Num, Fault> {
    match value {
        None => Ok(Num::Int(0)),
        Some(value) if !value.truthy() => Ok(Num::Int(0)),
        Some(value) => match number(value) {
            Some(n) => Ok(n),
            None => fault("TypeError", format!("unsupported operand type(s) for +=: 'int' and '{}'", value.type_name())),
        },
    }
}

/// `used(files)`: each model's sums over the messages of the transcripts given, read in order. A message seen again
/// keeps its first place and takes its last use. A model whose name starts with `<` is not counted.
pub fn used(transcripts: &[&[Said]]) -> Result<Sums, Fault> {
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen: Vec<Said> = Vec::new();
    for transcript in transcripts {
        for said in transcript.iter() {
            match places.get(&said.key) {
                Some(place) => seen[*place] = said.clone(),
                None => {
                    places.insert(said.key.clone(), seen.len());
                    seen.push(said.clone());
                }
            }
        }
    }
    let mut sums: Sums = Vec::new();
    for said in &seen {
        let model = match &said.model {
            Value::Text(text) => text.clone(),
            other => return fault("AttributeError", format!("'{}' object has no attribute 'startswith'", other.type_name())),
        };
        if model.starts_with('<') {
            continue;
        }
        let mut place = sums.len();
        let mut i = 0;
        while i < sums.len() {
            if sums[i].0 == model {
                place = i;
            }
            i += 1;
        }
        if place == sums.len() {
            sums.push((model, [Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0)]));
        }
        let usage = &said.usage;
        if usage.fields().is_none() {
            return fault("AttributeError", format!("'{}' object has no attribute 'get'", usage.type_name()));
        }
        let writes = match usage.get("cache_creation") {
            Some(writes) if writes.truthy() => match writes {
                Value::Object(_) => Some(writes),
                other => return fault("AttributeError", format!("'{}' object has no attribute 'get'", other.type_name())),
            },
            _ => None,
        };
        let hour = match writes {
            Some(writes) => or_zero(writes.get("ephemeral_1h_input_tokens"))?,
            None => Num::Int(0),
        };
        let sum = &mut sums[place].1;
        sum[0] = sum[0].add(or_zero(usage.get("input_tokens"))?);
        sum[2] = sum[2].add(hour);
        sum[1] = sum[1].add(or_zero(usage.get("cache_creation_input_tokens"))?.sub(hour));
        sum[3] = sum[3].add(or_zero(usage.get("cache_read_input_tokens"))?);
        sum[4] = sum[4].add(or_zero(usage.get("output_tokens"))?);
    }
    Ok(sums)
}

/// The sums as the log writes them: `{"MODEL": {"input": N, ...}}`.
pub fn sums_value(sums: &Sums) -> Value {
    let mut fields = Vec::new();
    for (model, sum) in sums {
        let mut each = Vec::new();
        let mut k = 0;
        while k < 5 {
            each.push((String::from(COLUMNS[k]), value_of(sum[k])));
            k += 1;
        }
        pyjson::put(&mut fields, model, Value::Object(each));
    }
    Value::Object(fields)
}

/// Sums read back from a row of the log: `{"MODEL": {"input": N, ...}}`, every column needed.
pub fn sums_of(value: &Value) -> Result<Sums, Fault> {
    let Some(fields) = value.fields() else {
        return fault("AttributeError", format!("'{}' object has no attribute 'items'", value.type_name()));
    };
    let mut sums = Vec::new();
    for (model, each) in fields {
        let mut sum = [Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0)];
        let mut k = 0;
        while k < 5 {
            let Some(found) = each.get(COLUMNS[k]) else {
                return fault("KeyError", format!("'{}'", COLUMNS[k]));
            };
            let Some(n) = number(found) else {
                return fault("TypeError", format!("unsupported operand type(s) for -: '{}' and 'int'", found.type_name()));
            };
            sum[k] = n;
            k += 1;
        }
        sums.push((model.clone(), sum));
    }
    Ok(sums)
}

/// The list prices, from `prices.json` beside this file, read when the crate is built.
pub const PRICES: &str = include_str!("prices.json");

/// List prices, from a file: each model's name, and its five prices in US$ for a million tokens.
pub struct Prices {
    pub rows: Vec<(String, [Num; 5])>,
}

/// Reads the prices file: `{"prices": [{"model": NAME, "usd": [five numbers], ...}, ...]}`.
pub fn read_prices(value: &Value) -> Result<Prices, String> {
    let Some(Value::List(items)) = value.get("prices") else {
        return Err(String::from("the prices file has no list 'prices'"));
    };
    let mut rows = Vec::new();
    for item in items {
        let Some(Value::Text(model)) = item.get("model") else {
            return Err(String::from("a price has no 'model'"));
        };
        let Some(Value::List(usd)) = item.get("usd") else {
            return Err(format!("the price of {} has no list 'usd'", model));
        };
        if usd.len() != 5 {
            return Err(format!("the price of {} has {} figures, not 5", model, usd.len()));
        }
        let mut five = [Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0), Num::Int(0)];
        let mut k = 0;
        while k < 5 {
            match number(&usd[k]) {
                Some(n) => five[k] = n,
                None => return Err(format!("a price of {} is not a number", model)),
            }
            k += 1;
        }
        rows.push((model.clone(), five));
    }
    Ok(Prices { rows })
}

/// `sum(items)`, from the int 0, adding left to right as Python 3.11's `sum` does.
pub fn python_sum(items: &[Num]) -> Num {
    let mut total = Num::Int(0);
    for item in items {
        total = total.add(*item);
    }
    total
}

/// `dollars(sums)`: the tokens at list price, rounded to cents; `None` if a model has no price. A model takes the
/// first price whose name its own starts with.
pub fn dollars(sums: &Sums, prices: &Prices) -> Option<Num> {
    let mut total = Num::Int(0);
    for (model, sum) in sums {
        let mut price: Option<&[Num; 5]> = None;
        for (name, five) in &prices.rows {
            if model.starts_with(name.as_str()) {
                price = Some(five);
                break;
            }
        }
        let price = price?;
        let mut products = Vec::new();
        let mut k = 0;
        while k < 5 {
            products.push(sum[k].mul(price[k]));
            k += 1;
        }
        total = total.add(python_sum(&products).div(Num::Float(1e6)));
    }
    Some(match total {
        Num::Int(i) => Num::Int(i),
        Num::Float(x) => Num::Float(pyjson::round_float(x, 2)),
    })
}

/// `dollars(sums)` as the log writes it.
pub fn dollars_value(sums: &Sums, prices: &Prices) -> Result<Value, Fault> {
    Ok(match dollars(sums, prices) {
        Some(n) => value_of(n),
        None => Value::Null,
    })
}
