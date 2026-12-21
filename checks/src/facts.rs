//! The facts of the materials check, read from `materials/check.json`, which check.py reads too. The code holds none.

use pyjson::Value;

/// Every fact of check.json.
#[derive(Clone)]
pub struct Facts {
    /// How far a figure of each mark may be off, in the file's order.
    pub off: Vec<(String, f64)>,
    pub grid: f64,
    pub units: Vec<(String, f64)>,
    /// Grams for each cubic centimetre, and the figure's mark.
    pub density: Vec<(String, f64)>,
    pub glass: f64,
    pub solder: Vec<(String, f64)>,
    pub mask: f64,
    pub joint_hole: f64,
    pub joint_pin: f64,
    pub joint_fillet: f64,
    pub round_land: String,
    pub round_share: f64,
    pub places: Vec<(String, String)>,
    pub place: String,
    /// What takes each place back; `None` for nobody.
    pub streams: Vec<(String, Option<String>)>,
    pub block_cell: f64,
    pub potted_above: f64,
    pub opens_anyway: String,
    pub metals: Vec<String>,
    pub names: Vec<(String, Vec<String>)>,
    pub scrap: Vec<(String, String)>,
    pub count: f64,
    pub report: String,
}

fn at<'a>(value: &'a Value, key: &str) -> Result<&'a Value, String> {
    match value.get(key) {
        Some(found) => Ok(found),
        None => Err(format!("check.json has no {}", key)),
    }
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    match pyjson::number(value) {
        Some(n) => Ok(n.float()),
        None => Err(format!("check.json: {} is not a number", what)),
    }
}

fn text(value: &Value, what: &str) -> Result<String, String> {
    match value {
        Value::Text(text) => Ok(text.clone()),
        _ => Err(format!("check.json: {} is not a text", what)),
    }
}

fn fields<'a>(value: &'a Value, what: &str) -> Result<&'a Vec<(String, Value)>, String> {
    match value.fields() {
        Some(fields) => Ok(fields),
        None => Err(format!("check.json: {} is not a dict", what)),
    }
}

fn numbers(value: &Value, what: &str) -> Result<Vec<(String, f64)>, String> {
    let mut out = Vec::new();
    for (name, item) in fields(value, what)? {
        out.push((name.clone(), number(item, what)?));
    }
    Ok(out)
}

fn texts(value: &Value, what: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    match value.items() {
        Some(items) => {
            for item in items {
                out.push(text(item, what)?);
            }
        }
        None => return Err(format!("check.json: {} is not a list", what)),
    }
    Ok(out)
}

impl Facts {
    pub fn read(file: &Value) -> Result<Facts, String> {
        let mut density = Vec::new();
        for (name, item) in fields(at(file, "density")?, "density")? {
            match item.items() {
                Some(pair) if !pair.is_empty() => density.push((name.clone(), number(&pair[0], "density")?)),
                _ => return Err(String::from("check.json: a density is not a list")),
            }
        }
        let mut places = Vec::new();
        for (name, item) in fields(at(file, "places")?, "places")? {
            places.push((name.clone(), text(item, "places")?));
        }
        let mut streams = Vec::new();
        for (name, item) in fields(at(file, "streams")?, "streams")? {
            streams.push((name.clone(), match item {
                Value::Null => None,
                other => Some(text(other, "streams")?),
            }));
        }
        let mut names = Vec::new();
        for (name, item) in fields(at(file, "names")?, "names")? {
            names.push((name.clone(), texts(item, "names")?));
        }
        let mut scrap = Vec::new();
        for (name, item) in fields(at(file, "scrap")?, "scrap")? {
            scrap.push((name.clone(), text(item, "scrap")?));
        }
        let joint = at(file, "joint")?;
        let round_land = at(file, "round_land")?;
        Ok(Facts {
            off: numbers(at(file, "off")?, "off")?,
            grid: number(at(file, "grid_mm")?, "grid_mm")?,
            units: numbers(at(file, "units")?, "units")?,
            density,
            glass: number(at(file, "glass")?, "glass")?,
            solder: numbers(at(file, "solder")?, "solder")?,
            mask: number(at(file, "mask_mm")?, "mask_mm")?,
            joint_hole: number(at(joint, "hole")?, "joint.hole")?,
            joint_pin: number(at(joint, "pin")?, "joint.pin")?,
            joint_fillet: number(at(joint, "fillet")?, "joint.fillet")?,
            round_land: text(at(round_land, "land")?, "round_land.land")?,
            round_share: number(at(round_land, "share")?, "round_land.share")?,
            places,
            place: text(at(file, "place")?, "place")?,
            streams,
            block_cell: number(at(file, "block_cell_mm")?, "block_cell_mm")?,
            potted_above: number(at(file, "potted_above")?, "potted_above")?,
            opens_anyway: text(at(file, "opens_anyway")?, "opens_anyway")?,
            metals: texts(at(file, "metals")?, "metals")?,
            names,
            scrap,
            count: number(at(file, "count")?, "count")?,
            report: text(at(file, "report")?, "report")?,
        })
    }

    /// How far a figure of this mark may be off: `OFF[mark]`.
    pub fn off_of(&self, mark: &str) -> Result<f64, String> {
        match self.off.iter().find(|(name, _)| name.as_str() == mark) {
            Some((_, share)) => Ok(*share),
            None => Err(pyjson::repr_text(mark)),
        }
    }

    /// Grams for each cubic centimetre of a stuff: `DENSITY[stuff][0]`.
    pub fn density_of(&self, stuff: &str) -> Result<f64, String> {
        match self.density.iter().find(|(name, _)| name.as_str() == stuff) {
            Some((_, grams)) => Ok(*grams),
            None => Err(pyjson::repr_text(stuff)),
        }
    }

    /// `STREAMS.get(place)`.
    pub fn stream_of(&self, place: &str) -> Option<String> {
        match self.streams.iter().find(|(name, _)| name.as_str() == place) {
            Some((_, stream)) => stream.clone(),
            None => None,
        }
    }

    /// The place a part of this type goes at the end.
    pub fn place_of(&self, kind: &str) -> String {
        match self.places.iter().find(|(name, _)| name.as_str() == kind) {
            Some((_, place)) => place.clone(),
            None => self.place.clone(),
        }
    }

    /// The names a list may give a metal: its own name, unless check.json says others.
    pub fn names_of(&self, metal: &str) -> Vec<String> {
        match self.names.iter().find(|(name, _)| name.as_str() == metal) {
            Some((_, names)) => names.clone(),
            None => vec![String::from(metal)],
        }
    }
}
