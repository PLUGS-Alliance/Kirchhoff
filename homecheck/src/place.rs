//! A house from its file, `places/houses/<id>.json`, and the appliances its file names, `catalogue/parts/<id>.json`.
//!
//! A house file may name another under `like`. Each figure it doesn't give comes from that one, and so on up the chain.
//! GridLAB-D's own defaults are such a file, `places/houses/gridlabd-default.json`. The heating comes whole from the
//! first file in the chain that has it, and so do the cooling, the fan and the appliances. A heat pump's and an air
//! conditioner's curves come from a part's file of kind `hvac-curves`, which they name. A figure that no file in the chain gives is an
//! error: nothing here falls back to a number of its own.

use crate::figure::{amount, figure, quantity, resistance, size, temperature, text};
use home::house::Properties;
use home::hvac::{Cooler, Curve, Latent, Pump};
use home::run::{Device, Heating, Thermostat};
use json::Json;

/// A house as its files give it.
pub struct House {
    pub properties: Properties,
    pub heating: Heating,
    pub cooling: Option<Cooler>,
    /// The fan's power, W, or 0 for none.
    pub fan: f64,
    /// The file of the curves that the heat pump and the air conditioner run by, if they do.
    pub curves: Option<String>,
    pub thermostat: Thermostat,
    pub devices: Vec<Device>,
    /// The files it rests on, from the house's own to the last it is like.
    pub files: Vec<String>,
}

/// The longest chain of `like` that a house may have, so that a loop is refused and not followed for ever.
const CHAIN: usize = 16;

pub fn load(root: &str, path: &str) -> Result<Json, String> {
    let full = format!("{}{}", root, path);
    let source = match std::fs::read_to_string(&full) {
        Ok(s) => s,
        Err(_) => return Err(format!("couldn't read {}", full)),
    };
    match json::parse(&source) {
        Ok(j) => Ok(j),
        Err(e) => Err(format!("{}: {}", path, e)),
    }
}

fn section<'a>(j: &'a Json, name: &str) -> Option<&'a Json> {
    j.get(name)
}

/// The first file in the chain whose `part` has `key`.
fn first<'a>(chain: &'a [Json], part: &str, key: &str) -> Option<&'a Json> {
    for j in chain.iter() {
        if let Some(s) = section(j, part) {
            if s.get(key).is_some() {
                return Some(s);
            }
        }
    }
    None
}

fn need(found: Option<f64>, part: &str, key: &str, path: &str) -> Result<f64, String> {
    match found {
        Some(v) => Ok(v),
        None => Err(format!("no file in {}'s chain gives {}.{}", path, part, key)),
    }
}

/// A figure made as `like` is, from the first file in the chain that has it.
fn get(chain: &[Json], part: &str, key: &str, like: &str, path: &str) -> Result<f64, String> {
    match first(chain, part, key) {
        Some(s) => need(quantity(s, key, like)?, part, key, path),
        None => need(None, part, key, path),
    }
}

fn get_resistance(chain: &[Json], key: &str, path: &str) -> Result<f64, String> {
    match first(chain, "envelope", key) {
        Some(s) => need(resistance(s, key)?, "envelope", key, path),
        None => need(None, "envelope", key, path),
    }
}

fn get_temperature(chain: &[Json], part: &str, key: &str, path: &str) -> Result<f64, String> {
    match first(chain, part, key) {
        Some(s) => need(temperature(s, key)?, part, key, path),
        None => need(None, part, key, path),
    }
}

/// The house at `path`, from the repository's root, `root`, which ends in a slash or is empty.
pub fn house(root: &str, path: &str) -> Result<House, String> {
    let mut chain: Vec<Json> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    let mut next = Some(String::from(path));
    while let Some(p) = next {
        if chain.len() >= CHAIN {
            return Err(format!("{}'s chain of like is longer than {}", path, CHAIN));
        }
        let j = load(root, &p)?;
        match text(&j, "kind")? {
            Some(k) if k == "house" => {}
            _ => return Err(format!("{} is not of kind house", p)),
        }
        next = text(&j, "like")?;
        files.push(p);
        chain.push(j);
    }
    let e = "envelope";
    let p = Properties {
        floor_area: get(&chain, e, "floor_area", "m2", path)?,
        stories: get(&chain, e, "storeys", "", path)?,
        ceiling_height: get(&chain, e, "ceiling_height", "m", path)?,
        aspect_ratio: get(&chain, e, "aspect_ratio", "", path)?,
        window_wall_ratio: get(&chain, e, "window_wall_ratio", "", path)?,
        doors: get(&chain, e, "doors", "", path)?,
        door_width: get(&chain, e, "door_width", "m", path)?,
        door_height: get(&chain, e, "door_height", "m", path)?,
        interior_exterior_wall_ratio: get(&chain, e, "interior_exterior_wall_ratio", "", path)?,
        exterior_wall_fraction: get(&chain, e, "exterior_wall_fraction", "", path)?,
        exterior_ceiling_fraction: get(&chain, e, "exterior_ceiling_fraction", "", path)?,
        exterior_floor_fraction: get(&chain, e, "exterior_floor_fraction", "", path)?,
        rsi_roof: get_resistance(&chain, "roof", path)?,
        rsi_wall: get_resistance(&chain, "wall", path)?,
        rsi_floor: get_resistance(&chain, "floor", path)?,
        rsi_window: get_resistance(&chain, "window", path)?,
        rsi_door: get_resistance(&chain, "door", path)?,
        air_changes: get(&chain, e, "air_changes", "/s", path)?,
        mass_per_floor_area: get(&chain, e, "mass_per_floor_area", "J/(K m2)", path)?,
        surface_coefficient: get(&chain, e, "surface_coefficient", "W/(m2 K)", path)?,
        glazing_shgc: get(&chain, e, "glazing_shgc", "", path)?,
        window_transmission: get(&chain, e, "window_transmission", "", path)?,
        mass_internal_gain_fraction: get(&chain, e, "mass_internal_gain_fraction", "", path)?,
        mass_solar_gain_fraction: get(&chain, e, "mass_solar_gain_fraction", "", path)?,
        air_density: get(&chain, "air", "density", "kg/m3", path)?,
        air_specific_heat: get(&chain, "air", "specific_heat", "J/(kg K)", path)?,
    };

    let mut curves: Option<String> = None;
    let heating = match chain.iter().find_map(|j| j.get("heating")) {
        None => return Err(format!("no file in {}'s chain gives heating", path)),
        Some(h) => match text(h, "kind")?.as_deref() {
            Some("none") => Heating::None,
            Some("gas") => Heating::Gas(need(quantity(h, "capacity", "W")?, "heating", "capacity", path)?),
            Some("resistance") => Heating::Resistance(need(quantity(h, "capacity", "W")?, "heating", "capacity", path)?),
            Some("heat_pump") => {
                let (pump, file) = machine(root, h, "heating", path)?;
                curves = Some(file);
                Heating::HeatPump(pump)
            }
            Some(other) => return Err(format!("no heating of kind {}", other)),
            None => return Err(format!("{}'s heating has no kind", path)),
        },
    };
    let cooling = match chain.iter().find_map(|j| j.get("cooling")) {
        None => None,
        Some(c) => match text(c, "kind")?.as_deref() {
            Some("none") => None,
            Some("electric") => {
                let (pump, file) = machine(root, c, "cooling", path)?;
                if let Some(other) = &curves {
                    if *other != file {
                        return Err(format!("{}'s heating and cooling name different curves", path));
                    }
                }
                let j = load(root, &file)?;
                let latent = match c.get("latent_share") {
                    None => None,
                    Some(_) => {
                        let l = match j.get("latent") {
                            Some(l) => l,
                            None => return Err(format!("{} has no latent", file)),
                        };
                        Some(Latent {
                            base: need(quantity(l, "base", "")?, "latent", "base", &file)?,
                            share: need(quantity(c, "latent_share", "")?, "cooling", "latent_share", path)?,
                            center: need(quantity(l, "center", "")?, "latent", "center", &file)?,
                            slope: need(quantity(l, "slope", "")?, "latent", "slope", &file)?,
                        })
                    }
                };
                curves = Some(file);
                Some(Cooler { pump, latent })
            }
            Some(other) => return Err(format!("no cooling of kind {}", other)),
            None => return Err(format!("{}'s cooling has no kind", path)),
        },
    };
    let fan = match chain.iter().find_map(|j| j.get("fan")) {
        None => 0.0,
        Some(f) => need(quantity(f, "power", "W")?, "fan", "power", path)?,
    };
    if let Some(c) = &curves {
        files.push(c.clone());
    }

    let cycle = get(&chain, "thermostat", "cycle_time", "s", path)?;
    if cycle < 0.0 || cycle != cycle.floor() {
        return Err(format!("{}'s thermostat cycle_time is not a whole number of seconds", path));
    }
    let timer = get(&chain, "thermostat", "last_mode_timer", "s", path)?;
    if timer < 0.0 || timer != timer.floor() {
        return Err(format!("{}'s thermostat last_mode_timer is not a whole number of seconds", path));
    }
    let thermostat = Thermostat {
        full: true,
        heat_setpoint: get_temperature(&chain, "thermostat", "heat_setpoint", path)?,
        cool_setpoint: get_temperature(&chain, "thermostat", "cool_setpoint", path)?,
        deadband: get(&chain, "thermostat", "deadband", "K", path)?,
        cycle_time: cycle as i64,
        last_mode_timer: timer as i64,
        warn_high: get_temperature(&chain, "thermostat", "warn_high", path)?,
    };

    let mut devices = Vec::new();
    if let Some(Json::List(items)) = chain.iter().find_map(|j| j.get("appliances")) {
        for item in items.iter() {
            let part = match item {
                Json::Text(t) => t.clone(),
                _ => return Err(format!("{}'s appliances are not a list of files", path)),
            };
            let j = load(root, &part)?;
            match text(&j, "kind")? {
                Some(k) if k == "appliance" => {}
                _ => return Err(format!("{} is not of kind appliance", part)),
            }
            let name = match text(&j, "name")? {
                Some(n) => n,
                None => return Err(format!("{} has no name", part)),
            };
            devices.push(Device {
                name,
                power: need(quantity(&j, "power", "W")?, "appliance", "power", &part)?,
                heat_fraction: need(quantity(&j, "heat_fraction", "")?, "appliance", "heat_fraction", &part)?,
            });
            files.push(part);
        }
    }
    Ok(House { properties: p, heating, cooling, fan, curves, thermostat, devices, files })
}

/// A heat pump's or an air conditioner's rating, from its section of the house file, and its curves, from the part's
/// file the section names under `curves`, whose `<part>_capacity` and `<part>_cop` it takes.
fn machine(root: &str, s: &Json, part: &str, path: &str) -> Result<(Pump, String), String> {
    let file = match text(s, "curves")? {
        Some(f) => f,
        None => return Err(format!("{}'s {} names no curves", path, part)),
    };
    let j = load(root, &file)?;
    match text(&j, "kind")? {
        Some(k) if k == "hvac-curves" => {}
        _ => return Err(format!("{} is not of kind hvac-curves", file)),
    }
    let pump = Pump {
        capacity: need(quantity(s, "capacity", "W")?, part, "capacity", path)?,
        cop: need(quantity(s, "cop", "")?, part, "cop", path)?,
        capacity_curve: curve(&j, &format!("{}_capacity", part), &file)?,
        cop_curve: curve(&j, &format!("{}_cop", part), &file)?,
    };
    Ok((pump, file))
}

/// A curve from a part's file: its scale of temperature, the coefficients from the constant up, the limits within
/// which its temperature is held, if any, and whether it divides the rated figure.
fn curve(j: &Json, key: &str, file: &str) -> Result<Curve, String> {
    let c = match j.get(key) {
        Some(c) => c,
        None => return Err(format!("{} has no {}", file, key)),
    };
    let scale = match text(c, "unit")? {
        Some(u) => u,
        None => return Err(format!("{}'s {} has no unit", file, key)),
    };
    let zero = amount(&format!("0 {}", scale))?;
    if !zero.temperature {
        return Err(format!("{}'s {} is not a curve in a temperature", file, key));
    }
    let (step, _) = size(&scale)?;
    for k in ["mark", "source"].iter() {
        if text(c, k)?.is_none() {
            return Err(format!("{}'s {} has no {}", file, key, k));
        }
    }
    let mut coefficients = Vec::new();
    match c.get("coefficients") {
        Some(Json::List(items)) => {
            for item in items.iter() {
                match item {
                    Json::Number(t) => match t.parse::<f64>() {
                        Ok(v) => coefficients.push(v),
                        Err(_) => return Err(format!("{}'s {} has a coefficient {}", file, key, t)),
                    },
                    _ => return Err(format!("{}'s {} has a coefficient that is not a number", file, key)),
                }
            }
        }
        _ => return Err(format!("{}'s {} has no coefficients", file, key)),
    }
    if coefficients.is_empty() {
        return Err(format!("{}'s {} has no coefficients", file, key));
    }
    let bound = |name: &str| -> Result<Option<f64>, String> {
        match c.get(name) {
            None => Ok(None),
            Some(Json::Number(t)) => match t.parse::<f64>() {
                Ok(v) => Ok(Some(v)),
                Err(_) => Err(format!("{}'s {}.{} is not a number", file, key, name)),
            },
            Some(_) => Err(format!("{}'s {}.{} is not a number", file, key, name)),
        }
    };
    let divides = match c.get("divides") {
        Some(Json::Bool(b)) => *b,
        None => false,
        Some(_) => return Err(format!("{}'s {}.divides is not true or false", file, key)),
    };
    Ok(Curve { coefficients, zero: zero.value, step, low: bound("low")?, high: bound("high")?, divides })
}

/// Whether each figure in `keys`, written `part.key`, is the same in the house's chain as in `reference`'s, for a
/// program that fixes those figures whatever its model says. Gives the first that differs.
pub fn differs(root: &str, house: &str, reference: &str, keys: &[String]) -> Result<Option<String>, String> {
    let mut a: Vec<Json> = Vec::new();
    let mut next = Some(String::from(house));
    while let Some(p) = next {
        if a.len() >= CHAIN {
            return Err(format!("{}'s chain of like is longer than {}", house, CHAIN));
        }
        let j = load(root, &p)?;
        next = text(&j, "like")?;
        a.push(j);
    }
    let b = vec![load(root, reference)?];
    for k in keys.iter() {
        let bits: Vec<&str> = k.split('.').collect();
        if bits.len() != 2 {
            return Err(format!("{} is not part.key", k));
        }
        let mine = match first(&a, bits[0], bits[1]) {
            Some(s) => figure(s, bits[1])?,
            None => None,
        };
        let theirs = match first(&b, bits[0], bits[1]) {
            Some(s) => figure(s, bits[1])?,
            None => None,
        };
        match (mine, theirs) {
            (Some(x), Some(y)) => {
                if x.amount.value != y.amount.value || x.amount.dims != y.amount.dims {
                    return Ok(Some(k.clone()));
                }
            }
            _ => return Err(format!("{} is missing from {} or {}", k, house, reference)),
        }
    }
    Ok(None)
}
