//! What the materials check writes and prints: the lists each metal is on, what the metals are worth and what a
//! recycler could be paid, and the report of `materials.json`.

use crate::facts::Facts;
use crate::listed::{named, reached};
use crate::num::{py, round, round_sum, sum, value, Sum, F};
use crate::weigh::{Cell, Measured, Pile};
use pyjson::Value;

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    crate::board::field(value, key)
}

fn float_of(value: &Value) -> Result<f64, String> {
    crate::board::float_of(value)
}

/// Whether a list that names these minerals names one of the metal's names, as a word at the start of a mineral:
/// `any(re.match(rf'{re.escape(word)}\b', m) for m in minerals)` for some name.
fn on_list(names: &[String], minerals: &[String]) -> bool {
    for word in names {
        for mineral in minerals {
            if named(word.as_bytes(), mineral.as_bytes()) {
                return true;
            }
        }
    }
    false
}

/// `critical(market)`: each metal that is on a list, and on which, in the order of the lists.
pub fn critical(market: &Value, facts: &Facts) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut made: Vec<(String, Vec<String>)> = Vec::new();
    let lists = match field(market, "lists")?.fields() {
        Some(lists) => lists.clone(),
        None => return Err(String::from("AttributeError: 'lists' has no items")),
    };
    for (name, entry) in &lists {
        let said: Vec<String> = match field(entry, "minerals")?.items() {
            Some(items) => items.iter().map(|m| pyjson::str_of(m).to_lowercase()).collect(),
            None => Vec::new(),
        };
        for metal in &facts.metals {
            if on_list(&facts.names_of(metal), &said) {
                match made.iter_mut().find(|(have, _)| have.as_str() == metal.as_str()) {
                    Some(slot) => slot.1.push(name.clone()),
                    None => made.push((metal.clone(), vec![name.clone()])),
                }
            }
        }
    }
    Ok(made)
}

/// A value of a row of `worth`: a float that check.py computed, or a value read from market.json.
#[derive(Clone)]
enum Item {
    Computed(F),
    Read(Value),
    None,
}

impl Item {
    /// `round(v, 4) if isinstance(v, float) else v`.
    fn shown(&self) -> Value {
        match self {
            Item::Computed(x) => value(round(*x, 4)),
            Item::Read(Value::Float(x)) => Value::Float(pyjson::round_float(*x, 4)),
            Item::Read(other) => other.clone(),
            Item::None => Value::Null,
        }
    }
}

struct Paid {
    place: String,
    grams: F,
    what: Value,
    cad: F,
    date: Value,
    mark: Value,
    url: Value,
    reached: bool,
}

struct Worth {
    rows: Vec<Vec<(String, Item)>>,
    cads: Vec<F>,
    paid: Vec<Paid>,
    rate: Value,
}

/// `rate.get('rate') or rate.get('value') or rate.get('usd_per_kg')`.
fn rate_of(market: &Value) -> Result<Value, String> {
    let rate = field(field(market, "prices")?, "usd_cad")?;
    let mut last = Value::Null;
    for key in ["rate", "value", "usd_per_kg"] {
        last = match rate.get(key) {
            Some(found) => found.clone(),
            None => Value::Null,
        };
        if last.truthy() {
            return Ok(last);
        }
    }
    Ok(last)
}

/// `worth(pile, market, potted)`: what the metals are worth, and what a recycler could be paid today, in Canadian
/// dollars for one device.
fn worth(pile: &Pile, market: &Value, potted: bool, facts: &Facts) -> Result<Worth, String> {
    let rate = rate_of(market)?;
    let r = py(float_of(&rate)?);
    let totals = pile.by("stuff", &|_| true, facts)?;
    let prices = field(market, "prices")?;
    let recovery = field(market, "recovery")?;
    let mut rows = Vec::new();
    let mut cads = Vec::new();
    for metal in &facts.metals {
        let cell = match totals.iter().find(|(stuff, _)| stuff.as_str() == metal.as_str()) {
            Some((_, cell)) => cell,
            None => continue,
        };
        let price = match prices.get(metal) {
            Some(price) => price,
            None => continue,
        };
        let usd = match price.get("usd_per_kg") {
            Some(usd) => py(float_of(usd)?),
            None => continue,
        };
        let grams = cell.grams;
        let share = match recovery.get(metal) {
            Some(entry) => match entry.get("share") {
                Some(Value::Null) | None => None,
                Some(share) => Some(share.clone()),
            },
            None => None,
        };
        let cad = grams.div(py(1000.0)).mul(usd).mul(r);
        let back = match &share {
            Some(share) => Item::Computed(cad.mul(py(float_of(share)?))),
            None => Item::None,
        };
        cads.push(cad);
        rows.push(vec![
            (String::from("metal"), Item::Read(Value::Text(metal.clone()))),
            (String::from("grams"), Item::Computed(grams)),
            (String::from("cad"), Item::Computed(cad)),
            (String::from("share"), match share {
                Some(share) => Item::Read(share),
                None => Item::None,
            }),
            (String::from("cad_back"), back),
            (String::from("price_mark"), Item::Read(field(price, "mark")?.clone())),
            (String::from("date"), Item::Read(field(price, "date")?.clone())),
        ]);
    }
    let places = pile.by("place", &|_| true, facts)?;
    let scrap = match field(market, "scrap")?.items() {
        Some(items) => items.clone(),
        None => Vec::new(),
    };
    let mut paid = Vec::new();
    for (place, words) in &facts.scrap {
        let entry = match scrap.iter().find(|s| match s.get("what") {
            Some(Value::Text(what)) => what.starts_with(words.as_str()),
            _ => false,
        }) {
            Some(entry) => entry,
            None => return Err(String::from("StopIteration")),
        };
        let grams = match places.iter().find(|(have, _)| have.as_str() == place.as_str()) {
            Some((_, cell)) => cell.grams,
            None => py(0.0),
        };
        paid.push(Paid {
            place: place.clone(),
            grams,
            what: field(entry, "what")?.clone(),
            cad: grams.div(py(1000.0)).mul(py(float_of(field(entry, "usd_per_kg")?)?)).mul(r),
            date: field(entry, "date")?.clone(),
            mark: field(entry, "mark")?.clone(),
            url: field(entry, "url")?.clone(),
            reached: !potted || place.as_str() == facts.opens_anyway.as_str(),
        });
    }
    Ok(Worth { rows, cads, paid, rate })
}

/// `cell(c)`: a sum's grams, least and most, and its grams by mark, rounded to four places.
struct Shown {
    grams: F,
    least: F,
    most: F,
    marks: Vec<(String, F)>,
}

fn shown(c: &Cell) -> Shown {
    let mut marks = c.marks.clone();
    marks.sort_by(|a, b| a.0.cmp(&b.0));
    Shown {
        grams: round(c.grams, 4),
        least: round(c.grams.sub(c.off), 4),
        most: round(c.grams.add(c.off), 4),
        marks: marks.into_iter().map(|(mark, grams)| (mark, round(grams, 4))).collect(),
    }
}

fn shown_fields(s: &Shown) -> Vec<(String, Value)> {
    vec![
        (String::from("grams"), value(s.grams)),
        (String::from("least"), value(s.least)),
        (String::from("most"), value(s.most)),
        (String::from("marks"), Value::Object(s.marks.iter().map(|(mark, grams)| (mark.clone(), value(*grams))).collect())),
    ]
}

fn texts(items: &[String]) -> Value {
    Value::List(items.iter().map(|item| Value::Text(item.clone())).collect())
}

/// `report(device, pile, measured, market, count)`: what `materials.json` holds.
pub fn report(device: &Value, pile: &Pile, measured: &Measured, market: &Value, count: f64, facts: &Facts) -> Result<Value, String> {
    let lists = critical(market, facts)?;
    let total = pile.total();
    let t = total.f();
    let stuffs: Vec<(String, Shown)> = pile.by("stuff", &|_| true, facts)?.iter().map(|(k, c)| (k.clone(), shown(c))).collect();
    let mut metals: Vec<(String, Value, F, Vec<String>)> = Vec::new();
    for (stuff, s) in &stuffs {
        if !facts.metals.iter().any(|metal| metal.as_str() == stuff.as_str()) {
            continue;
        }
        let on: Vec<String> = match lists.iter().find(|(metal, _)| metal.as_str() == stuff.as_str()) {
            Some((_, on)) => on.clone(),
            None => Vec::new(),
        };
        let wanted = stuff.clone();
        let most: Vec<Value> = pile
            .by("what", &|row| row.stuff.as_str() == wanted.as_str(), facts)?
            .iter()
            .take(4)
            .map(|(what, c)| pyjson::object(vec![("what", Value::Text(what.clone())), ("grams", value(round(c.grams, 4)))]))
            .collect();
        let mut fields = shown_fields(s);
        fields.push((String::from("lists"), texts(&on)));
        fields.push((String::from("most_in"), Value::List(most)));
        metals.push((stuff.clone(), Value::Object(fields), s.grams, on));
    }
    let money = worth(pile, market, measured.potted, facts)?;
    let place_cells: Vec<(String, Shown)> = pile.by("place", &|_| true, facts)?.iter().map(|(k, c)| (k.clone(), shown(c))).collect();
    let mut places: Vec<(String, Value)> = Vec::new();
    let mut reached_places: Vec<String> = Vec::new();
    let mut reached_grams: Vec<F> = Vec::new();
    let mut streamed_grams: Vec<F> = Vec::new();
    for (place, s) in &place_cells {
        let stream = facts.stream_of(place);
        let mut fields = shown_fields(s);
        fields.push((String::from("stream"), match &stream {
            Some(text) => Value::Text(text.clone()),
            None => Value::Null,
        }));
        places.push((place.clone(), Value::Object(fields)));
        let has = match &stream {
            Some(text) => !text.is_empty(),
            None => false,
        };
        if reached(has, measured.potted, place.as_str() == facts.opens_anyway.as_str()) {
            reached_places.push(place.clone());
            reached_grams.push(s.grams);
        }
        if has {
            streamed_grams.push(s.grams);
        }
    }
    let watts = crate::board::first_figure(field(field(device, "rating")?, "power")?)?;
    let mut sure: Vec<(String, Value)> = Vec::new();
    for (mark, _) in &facts.off {
        let grams: Vec<F> = pile.rows.iter().filter(|row| row.mark.as_str() == mark.as_str()).map(|row| row.grams).collect();
        sure.push((mark.clone(), value(round(sum(&grams).f().div(t), 4))));
    }
    let mut critical_out: Vec<(String, Value)> = Vec::new();
    let named_lists = match field(market, "lists")?.fields() {
        Some(fields) => fields.clone(),
        None => Vec::new(),
    };
    for (name, entry) in &named_lists {
        let on: Vec<&(String, Value, F, Vec<String>)> = metals.iter().filter(|m| m.3.iter().any(|l| l.as_str() == name.as_str())).collect();
        let grams: Vec<F> = on.iter().map(|m| m.2).collect();
        critical_out.push((
            name.clone(),
            pyjson::object(vec![
                ("list", field(entry, "name")?.clone()),
                ("date", field(entry, "date")?.clone()),
                ("url", field(entry, "url")?.clone()),
                ("grams", round_sum(sum(&grams), 2)),
                ("metals", Value::List(on.iter().map(|m| Value::Text(m.0.clone())).collect())),
            ]),
        ));
    }
    let worth_rows: Vec<Value> = money
        .rows
        .iter()
        .map(|row| Value::Object(row.iter().map(|(key, item)| (key.clone(), item.shown())).collect()))
        .collect();
    let paid_rows: Vec<Value> = money
        .paid
        .iter()
        .map(|p| {
            Value::Object(vec![
                (String::from("place"), Value::Text(p.place.clone())),
                (String::from("grams"), Item::Computed(p.grams).shown()),
                (String::from("as"), Item::Read(p.what.clone()).shown()),
                (String::from("cad"), Item::Computed(p.cad).shown()),
                (String::from("date"), Item::Read(p.date.clone()).shown()),
                (String::from("mark"), Item::Read(p.mark.clone()).shown()),
                (String::from("url"), Item::Read(p.url.clone()).shown()),
                (String::from("reached"), Value::Bool(p.reached)),
            ])
        })
        .collect();
    let reached_cads: Vec<F> = money.paid.iter().filter(|p| p.reached).map(|p| p.cad).collect();
    let all_cads: Vec<F> = money.paid.iter().map(|p| p.cad).collect();
    let fleet = py(count);
    let result = pyjson::object(vec![
        ("device", field(device, "name")?.clone()),
        ("about", Value::Text(facts.report.clone())),
        ("mass", round_sum(total, 1)),
        ("count", pyjson::int(stuffs.len() as i128)),
        ("measured", measured.value()),
        ("places", Value::Object(places)),
        ("stuffs", Value::Object(stuffs.iter().map(|(k, s)| (k.clone(), Value::Object(shown_fields(s)))).collect())),
        ("metals", Value::Object(metals.iter().map(|m| (m.0.clone(), m.1.clone())).collect())),
        ("sure", Value::Object(sure)),
        ("critical", Value::Object(critical_out)),
        (
            "stream",
            pyjson::object(vec![
                ("share", value(round(sum(&reached_grams).f().div(t), 4))),
                ("places", texts(&reached_places)),
                ("if_it_opens", value(round(sum(&streamed_grams).f().div(t), 4))),
            ]),
        ),
        (
            "worth",
            pyjson::object(vec![
                ("rate", money.rate.clone()),
                ("metals", Value::List(worth_rows)),
                ("paid", Value::List(paid_rows)),
                ("metals_cad", round_sum(sum(&money.cads), 2)),
                ("paid_cad", round_sum(sum(&reached_cads), 2)),
                ("paid_if_it_opens_cad", round_sum(sum(&all_cads), 2)),
            ]),
        ),
        (
            "per",
            pyjson::object(vec![
                ("device", pyjson::int(1)),
                ("watts", Value::Float(watts)),
                ("grams_per_watt", Value::Object(metals.iter().map(|m| (m.0.clone(), value(round(m.2.div(py(watts)), 6)))).collect())),
            ]),
        ),
        (
            "fleet",
            pyjson::object(vec![
                ("count", Value::Float(count)),
                ("tonnes", Value::Object(metals.iter().map(|m| (m.0.clone(), value(round(m.2.mul(fleet).div(py(1e6)), 3)))).collect())),
            ]),
        ),
        (
            "rows",
            Value::List(
                pile.rows
                    .iter()
                    .map(|row| {
                        pyjson::object(vec![
                            ("place", Value::Text(row.place.clone())),
                            ("what", Value::Text(row.what.clone())),
                            ("stuff", Value::Text(row.stuff.clone())),
                            ("grams", value(round(row.grams, 6))),
                            ("mark", Value::Text(row.mark.clone())),
                            ("source", Value::Text(row.source.clone())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    Ok(result)
}

/// `result['before']`: a line on the earlier design, when silicone filled its box and nothing fills this one.
pub fn before(old: &Value, measured: &Measured) -> Result<String, String> {
    let was_potted = field(field(old, "measured")?, "potted")?.truthy();
    if was_potted && !measured.potted {
        let mass = float_of(field(old, "mass")?)?;
        let share = float_of(field(field(old, "stream")?, "share")?)?;
        Ok(format!(
            "Before this, silicone filled the box: {} kg, and {} of it had a place to go.",
            pyjson::fixed(mass / 1000.0, 1),
            pyjson::percent(share, 0)
        ))
    } else {
        Ok(String::new())
    }
}

fn number(value: &Value) -> f64 {
    match pyjson::number(value) {
        Some(n) => n.float(),
        None => 0.0,
    }
}

/// `format(text, '11')`: a text, then spaces to 11 characters.
pub fn padded(text: &str, width: usize) -> String {
    let mut out = String::from(text);
    let mut n = text.chars().count();
    while n < width {
        out.push(' ');
        n += 1;
    }
    out
}

/// `format(x, 'W.Pf')`: right-aligned to `width`.
pub fn right(text: String, width: usize) -> String {
    let mut out = String::new();
    let mut n = text.chars().count();
    while n < width {
        out.push(' ');
        n += 1;
    }
    out.push_str(&text);
    out
}

fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    match value.get(key) {
        Some(found) => found,
        None => &Value::Null,
    }
}

fn joined(value: &Value, sep: &str) -> String {
    match value.items() {
        Some(items) => items.iter().map(pyjson::str_of).collect::<Vec<String>>().join(sep),
        None => String::new(),
    }
}

/// `tell(r)`: what check.py prints.
pub fn tell(r: &Value) -> Vec<String> {
    let sure = get(r, "sure");
    let mut lines = vec![format!(
        "materials: {} g. {} of it is known, {} worked out and {} guessed",
        pyjson::fixed(number(get(r, "mass")), 0),
        pyjson::percent(number(get(sure, "K")), 0),
        pyjson::percent(number(get(sure, "E")), 0),
        pyjson::percent(number(get(sure, "?")), 0)
    )];
    if let Some(places) = get(r, "places").fields() {
        for (place, v) in places {
            let stream = match get(v, "stream") {
                Value::Text(text) if !text.is_empty() => text.clone(),
                _ => String::from("no stream"),
            };
            lines.push(format!(
                "  {} {} g ({} to {})  {}",
                padded(place, 11),
                right(pyjson::fixed(number(get(v, "grams")), 1), 8),
                pyjson::fixed(number(get(v, "least")), 0),
                pyjson::fixed(number(get(v, "most")), 0),
                stream
            ));
        }
    }
    if let Some(metals) = get(r, "metals").fields() {
        for (metal, v) in metals {
            let on = joined(get(v, "lists"), " ");
            let most: Vec<String> = match get(v, "most_in").items() {
                Some(items) => items.iter().take(3).map(|w| pyjson::str_of(get(w, "what"))).collect(),
                None => Vec::new(),
            };
            lines.push(format!(
                "  {} {} g ({} to {})  {}  most in {}",
                padded(metal, 11),
                right(pyjson::fixed(number(get(v, "grams")), 3), 9),
                pyjson::general(number(get(v, "least")), 3),
                pyjson::general(number(get(v, "most")), 3),
                if on.is_empty() { String::from("on no list") } else { on },
                most.join(", ")
            ));
        }
    }
    let stream = get(r, "stream");
    lines.push(format!(
        "  {} of the mass has a stream as it is, and {} if the box can be opened",
        pyjson::percent(number(get(stream, "share")), 0),
        pyjson::percent(number(get(stream, "if_it_opens")), 0)
    ));
    let worth = get(r, "worth");
    lines.push(format!(
        "  metals at market price: {} CAD. Scrap today: {} CAD, and {} if it opens",
        pyjson::fixed(number(get(worth, "metals_cad")), 2),
        pyjson::fixed(number(get(worth, "paid_cad")), 2),
        pyjson::fixed(number(get(worth, "paid_if_it_opens_cad")), 2)
    ));
    lines
}

/// Whether the board has the device file's parts, and if not the message check.py stops with.
pub fn same_parts(board: &[String], device: &[String]) -> Option<String> {
    if crate::listed::same(board, device) {
        return None;
    }
    let mut odd: Vec<String> = Vec::new();
    for name in board.iter().chain(device.iter()) {
        let in_board = board.iter().any(|b| b.as_str() == name.as_str());
        let in_device = device.iter().any(|d| d.as_str() == name.as_str());
        if in_board != in_device && !odd.iter().any(|o| o.as_str() == name.as_str()) {
            odd.push(name.clone());
        }
    }
    odd.sort();
    Some(format!("the board has other parts than the device file: {}", odd.join(" ")))
}

#[allow(dead_code)]
fn unused(_: Sum) {}
