//! What a class's program does with each net of its chip, put together from the files that hold it.
//!
//! The gates already read most of it: which net orders which switch (`files.board`, `orders`), which net the chip reads the
//! lines and the link on (`files.board`, `reads`), and where it reads the current and the heat (`files.family`, `sense`). The
//! class file names the rest. The twin reads one file and no other, so the composer writes the whole into the device file.

use crate::{refused, Refused};
use json::Json;

fn fields<'a>(value: Option<&'a Json>) -> &'a [(String, Json)] {
    match value {
        Some(Json::Object(fields)) => fields.as_slice(),
        _ => &[],
    }
}

fn word(value: Option<&Json>) -> Option<&str> {
    match value {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// The class file's own names under a key, with these beside them. A name that both give is refused, for it would then have
/// two homes.
fn joined(said: &Json, key: &str, more: Vec<(&str, Json)>) -> Result<Json, Refused> {
    let mut out: Vec<(String, Json)> = fields(said.get(key)).to_vec();
    for (name, value) in more {
        if out.iter().any(|(has, _)| has.as_str() == name) {
            return refused(format!("the class file's program.{} names `{}`, and so do the class's own files. One of them has to go", key, name));
        }
        out.push((String::from(name), value));
    }
    Ok(Json::Object(out))
}

/// Every place of a list filled, as JSON, or None while one is empty: the twin then says which list is missing.
fn whole(places: &[Option<String>]) -> Option<Json> {
    let mut out = Vec::new();
    for place in places {
        out.push(Json::Text(place.clone()?));
    }
    Some(Json::List(out))
}

/// The program's block for the device file: the class file's own, and what the board and the family files say.
pub fn program(said: &Json, board: Option<&Json>, family: Option<&Json>) -> Result<Json, Refused> {
    let role = |name: &str| word(family.and_then(|f| f.get("roles")).and_then(|r| r.get(name)));
    let side = |name: &str| if Some(name) == role("line") { Some(0) } else if Some(name) == role("neutral") { Some(1) } else { None };

    let mut switches = vec![None; 2];
    let mut legs = vec![None; 4];
    let mut relays = vec![None; 2];
    for (net, order) in fields(board.and_then(|b| b.get("orders"))) {
        let Json::List(order) = order else {
            continue;
        };
        let place = match (word(order.first()), order.get(1)) {
            (Some("phase"), Some(Json::Number(which))) => match which.as_str() {
                "0" => Some(&mut switches[0]),
                "1" => Some(&mut switches[1]),
                _ => None,
            },
            (Some("high"), Some(Json::Text(to))) => side(to).map(|at| &mut legs[2 * at]),
            (Some("low"), Some(Json::Text(to))) => side(to).map(|at| &mut legs[2 * at + 1]),
            (Some("relay"), Some(Json::Text(to))) => side(to).map(|at| &mut relays[at]),
            _ => None,
        };
        match place {
            Some(place) if place.is_none() => *place = Some(net.clone()),
            Some(_) => return refused(format!("the class's board file gives the order of {} to two nets", net)),
            None => return refused(format!("the class's board file gives the net {} an order that the composer doesn't know", net)),
        }
    }
    let mut drives = Vec::new();
    for (name, places) in [("switches", &switches), ("legs", &legs), ("relays", &relays)] {
        if let Some(list) = whole(places) {
            drives.push((name, list));
        }
    }

    let mut reads = Vec::new();
    for (net, what) in fields(board.and_then(|b| b.get("reads"))) {
        let Json::List(what) = what else {
            continue;
        };
        for name in ["line", "neutral", "link"] {
            if role(name).is_some() && word(what.get(1)) == role(name) {
                reads.push((name, Json::Text(net.clone())));
            }
        }
    }
    for name in ["current", "heat"] {
        if let Some(net) = word(family.and_then(|f| f.get("sense")).and_then(|s| s.get(name))) {
            reads.push((name, Json::Text(String::from(net))));
        }
    }

    let (drives, reads) = (joined(said, "drives", drives)?, joined(said, "reads", reads)?);
    let mut out = Vec::new();
    for (key, value) in fields(Some(said)) {
        if key.as_str() != "drives" && key.as_str() != "reads" {
            out.push((key.clone(), value.clone()));
        }
    }
    out.push((String::from("drives"), drives));
    out.push((String::from("reads"), reads));
    Ok(Json::Object(out))
}
