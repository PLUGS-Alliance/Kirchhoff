//! The film's scene: one file that says all that the viewer has to know of a device (`film scene`).
//!
//! The viewer holds no fact of any device. What it is called, its parts and their makers, its board, which pins the
//! program drives and what hangs on them, the box and the words on the screen all come from here, and here they come
//! from the device's own files. A device with no 3D picture still loads: the viewer draws its parts from the footprints.

use json::Json;

use crate::facts::{load, need};

fn word(j: Option<&Json>) -> String {
    match j {
        Some(Json::Text(t)) => t.clone(),
        Some(Json::Number(n)) => n.clone(),
        Some(Json::List(items)) => word(items.first()),
        _ => String::new(),
    }
}

fn fields(j: &Json) -> Vec<(String, Json)> {
    match j {
        Json::Object(all) => all.clone(),
        _ => Vec::new(),
    }
}

fn items(j: Option<&Json>) -> Vec<Json> {
    match j {
        Some(Json::List(all)) => all.clone(),
        _ => Vec::new(),
    }
}

/// What a word in braces stands for: `hero.number`, `count.parts`, `street.homes`, `U2.value`, or a path into the
/// device file such as `rating.power`.
struct Words<'a> {
    device: &'a Json,
    own: Vec<(String, String)>,
}

impl<'a> Words<'a> {
    fn find(&self, path: &str) -> Result<String, String> {
        for (name, value) in self.own.iter() {
            if name == path {
                return Ok(value.clone());
            }
        }
        let mut steps = path.split('.');
        let (first, second) = (steps.next().unwrap_or(""), steps.next().unwrap_or(""));
        let found = match self.device.get("parts").and_then(|p| p.get(first)) {
            Some(part) => word(part.get(second)),
            None => word(self.device.get(first).and_then(|p| p.get(second))),
        };
        if found.is_empty() { Err(format!("nothing is called {}", path)) } else { Ok(found) }
    }

    fn fill(&self, text: &str) -> Result<String, String> {
        let mut out = String::new();
        for (k, piece) in text.split('{').enumerate() {
            if k == 0 {
                out.push_str(piece);
                continue;
            }
            match piece.split_once('}') {
                Some((path, rest)) => {
                    out.push_str(&self.find(path)?);
                    out.push_str(rest);
                }
                None => return Err(format!("a brace is not closed in: {}", text)),
            }
        }
        Ok(out)
    }
}

fn thousands(n: i64) -> String {
    if n < 1000 { format!("{}", n) } else { format!("{},{:03}", n / 1000, n % 1000) }
}

/// The board's log, cut down to what is drawn, in the log's own order.
fn board(path: &str, own: &mut Vec<(String, String)>) -> Result<Json, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Err(format!("couldn't read {}", path)),
    };
    let (mut size, mut nets, mut prints, mut parts, mut places, mut copper) =
        (Json::Null, Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut tracks, mut vias) = (0, 0);
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let row = json::parse(line)?;
        let args = need(&row, "args")?;
        let take = |keys: &[&str]| -> Json { Json::List(keys.iter().map(|k| args.get(k).cloned().unwrap_or(Json::Null)).collect()) };
        match word(row.get("tool")).as_str() {
            "new_board" => size = take(&["width", "height"]),
            "add_net" => nets.push(take(&["name", "kind"])),
            "define_footprint" => prints.push((word(args.get("name")), args.clone())),
            "add_part" => parts.push((word(args.get("name")), args.get("footprint").cloned().unwrap_or(Json::Null))),
            "place_part" => places.push(take(&["part", "x", "y", "turn"])),
            "add_plate" => copper.push(Json::List(vec![json::text("plate"), take(&["net", "x0", "y0", "x1", "y1", "side"])])),
            "add_track" => {
                tracks += 1;
                copper.push(Json::List(vec![json::text("track"), take(&["net", "x0", "y0", "x1", "y1", "side", "width"])]))
            }
            "add_via" => {
                vias += 1;
                copper.push(Json::List(vec![json::text("via"), take(&["net", "x", "y", "size"])]))
            }
            _ => {}
        }
    }
    own.push((String::from("count.parts"), thousands(places.len() as i64)));
    own.push((String::from("count.nets"), thousands(nets.len() as i64)));
    own.push((String::from("count.tracks"), thousands(tracks)));
    own.push((String::from("count.vias"), thousands(vias)));
    Ok(json::object(vec![
        ("size", size),
        ("nets", Json::List(nets)),
        ("footprints", Json::Object(prints)),
        ("prints", Json::Object(parts)),
        ("places", Json::List(places)),
        ("copper", Json::List(copper)),
    ]))
}

pub struct Paths<'a> {
    pub film: &'a str,
    pub device: &'a str,
    pub board: &'a str,
    /// The product designer's `labels.json`, the schematic's sheets, the house and the street's run, or `-` for none.
    pub labels: &'a str,
    pub sheets: &'a str,
    pub house: &'a str,
    pub street: &'a str,
}

fn maybe(path: &str) -> Result<Json, String> {
    if path == "-" { Ok(Json::Null) } else { load(path) }
}

pub fn write(paths: &Paths, out: &str) -> Result<(), String> {
    let (film, device) = (load(paths.film)?, load(paths.device)?);
    let (labels, sheets, house, street) = (maybe(paths.labels)?, maybe(paths.sheets)?, maybe(paths.house)?, maybe(paths.street)?);
    let mut own = Vec::new();
    let board = board(paths.board, &mut own)?;
    own.push((String::from("street.homes"), match word(street.get("homes")).parse::<i64>() {
        Ok(each) => {
            let count = |key: &str| word(street.get(key)).parse::<i64>().unwrap_or(0);
            thousands(each * count("laterals") * count("transformers"))
        }
        Err(_) => String::from("The"),
    }));

    // The part that the film starts on, and the lamp: the first of their types.
    let asked = need(&film, "hero")?;
    let (kind, lamp_kind) = (word(asked.get("type")), word(asked.get("lamp")));
    let listed = fields(need(&device, "parts")?);
    let first = |kind: &str| -> Option<String> { listed.iter().find(|(_, p)| word(p.get("type")) == kind).map(|(n, _)| n.clone()) };
    let hero = match first(&kind).or(listed.first().map(|(n, _)| n.clone())) {
        Some(n) => n,
        None => return Err(String::from("the device has no parts")),
    };
    let lamp = first(&lamp_kind);

    let types = need(&device, "types")?;
    let mut parts = Vec::new();
    for (name, part) in listed.iter() {
        let kind = word(part.get("type"));
        let bought = labels.get("parts").and_then(|p| p.get(name));
        let typed = types.get(&kind);
        let from = |key: &str, other: &str| -> String {
            let said = word(bought.and_then(|b| b.get(key)));
            if said.is_empty() { word(typed.and_then(|t| t.get(other))) } else { said }
        };
        let (maker, number) = (from("maker", "maker"), from("number", "part"));
        if *name == hero {
            own.push((String::from("hero.maker"), maker.clone()));
            own.push((String::from("hero.number"), number.clone()));
        }
        // What each pin of its type does, for the program's own part.
        let mut roles = Vec::new();
        for pin in items(typed.and_then(|t| t.get("pins"))).iter() {
            roles.push((word(pin.get("name")), Json::Text(word(pin.get("role")))));
        }
        let mut row = vec![
            ("type", Json::Text(kind)),
            ("value", Json::Text(word(part.get("value")))),
            ("maker", Json::Text(maker)),
            ("number", Json::Text(number)),
            ("mark", Json::Text(word(bought.and_then(|b| b.get("mark"))))),
            ("pins", part.get("pins").cloned().unwrap_or(Json::Null)),
        ];
        if *name == hero {
            row.push(("roles", Json::Object(roles)));
        }
        parts.push((name.clone(), json::object(row)));
    }

    let words = Words { device: &device, own };
    let mut blocks = Vec::new();
    for block in items(sheets.get("blocks")).iter() {
        let mut names = Vec::new();
        for (name, _) in fields(block.get("parts").unwrap_or(&Json::Null)).iter() {
            names.push(Json::Text(name.clone()));
        }
        blocks.push(json::object(vec![
            ("name", Json::Text(word(block.get("name")))),
            ("does", Json::Text(words.fill(&word(block.get("does")))?)),
            ("parts", Json::List(names)),
        ]));
    }
    let mut levels = Vec::new();
    for level in items(film.get("levels")).iter() {
        let mut row = Vec::new();
        for (key, value) in fields(level).iter() {
            let filled = match (key.as_str(), value) {
                ("says", Json::Text(t)) | ("more", Json::Text(t)) | ("note", Json::Text(t)) => Json::Text(words.fill(t)?),
                _ => value.clone(),
            };
            row.push((key.clone(), filled));
        }
        levels.push(Json::Object(row));
    }
    let envelope = house.get("envelope");
    let figure = |key: &str| -> Json {
        match word(envelope.and_then(|e| e.get(key))).split(' ').next().and_then(|w| w.parse::<f64>().ok()) {
            Some(x) => Json::Number(format!("{}", x)),
            None => Json::Null,
        }
    };
    let mut street_row = fields(&street);
    // The viewer shows the run in which the homes join, and the load of the one with no device beside it.
    street_row.retain(|(key, _)| key != "all" && key != "about");
    for (key, run) in street_row.iter_mut() {
        if key == "none" {
            *run = json::object(vec![("load", run.get("load").cloned().unwrap_or(Json::Null))]);
        }
    }

    let scene = json::object(vec![
        ("format", json::text("kirchhoff-scene/1")),
        ("name", Json::Text(word(device.get("name")))),
        ("about", Json::Text(word(device.get("about")))),
        ("rated", Json::Text(word(device.get("rating").and_then(|r| r.get("power"))))),
        ("hero", Json::Text(hero)),
        ("lamp", match lamp {
            Some(n) => Json::Text(n),
            None => Json::Null,
        }),
        ("columns", film.get("pins").cloned().unwrap_or(Json::Null)),
        ("sky", film.get("sky").cloned().unwrap_or(Json::Null)),
        ("levels", Json::List(levels)),
        ("box", labels.get("box").cloned().unwrap_or(Json::Null)),
        ("things", labels.get("things").cloned().unwrap_or(Json::Null)),
        ("parts", Json::Object(parts)),
        ("blocks", Json::List(blocks)),
        ("board", board),
        ("house", json::object(vec![
            ("floor", figure("floor_area")),
            ("storeys", figure("storeys")),
            ("ceiling", figure("ceiling_height")),
            ("windows", figure("window_wall_ratio")),
            ("doors", figure("doors")),
        ])),
    ]);
    let save = |name: &str, j: &Json| -> Result<(), String> {
        let mut text = String::new();
        j.write(&mut text);
        let path = format!("{}/{}", out, name);
        match std::fs::write(&path, &text) {
            Ok(_) => {
                println!("{}: {} bytes", path, text.len());
                Ok(())
            }
            Err(_) => Err(format!("couldn't write {}", path)),
        }
    };
    save("scene.json", &scene)?;
    save("street.json", &Json::Object(street_row))
}
