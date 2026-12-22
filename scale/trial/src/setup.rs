//! From the facts to a [`Case`]: everything that needs a real number happens here, once, on one machine. The runners get
//! whole numbers in a file, so none of them has to agree with another on `exp`.

use feeder::case::*;
use home::etp;
use home::house::Etp;
use json::Json;

const DEGREE: f64 = 16777216.0; // 2^24
const UNIT: f64 = 4294967296.0; // 2^32
const VOLT: f64 = 1048576.0; // 2^20
const FINE: f64 = 17592186044416.0; // 2^44

struct Facts<'a> {
    j: &'a Json,
    wrong: Vec<String>,
}

fn number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok()
}

fn near(x: f64) -> i64 {
    if x < 0.0 { -((0.5 - x) as i64) } else { (x + 0.5) as i64 }
}

impl<'a> Facts<'a> {
    fn section(&self, part: &str) -> Option<&'a Json> {
        self.j.get(part)
    }

    /// The first item of a figure, `["155 W/K", mark, source]`, which must be in the unit asked for.
    fn read(&mut self, figure: Option<&Json>, name: &str, unit: &str) -> f64 {
        if let Some(Json::List(items)) = figure {
            if items.len() == 3 {
                if let Json::Text(said) = &items[0] {
                    let mut words = said.split(' ');
                    let value = words.next().and_then(number);
                    let has = words.next().unwrap_or("");
                    if let Some(x) = value {
                        if has == unit {
                            return x;
                        }
                    }
                }
            }
        }
        self.wrong.push(format!("{name} is not a figure in {unit}"));
        0.0
    }

    fn get(&mut self, part: &str, key: &str, unit: &str) -> f64 {
        let found = self.section(part).and_then(|s| s.get(key));
        self.read(found, key, unit)
    }

    fn nth(&mut self, part: &str, key: &str, k: usize, unit: &str) -> f64 {
        if let Some(Json::List(items)) = self.section(part).and_then(|s| s.get(key)) {
            if k < items.len() {
                return self.read(Some(&items[k]), key, unit);
            }
        }
        self.wrong.push(format!("{key} is missing"));
        0.0
    }

    fn hours(&mut self, key: &str) -> Vec<f64> {
        let mut out = Vec::new();
        if let Some(Json::List(items)) = self.section("day").and_then(|s| s.get(key)) {
            for item in items {
                if let Json::Number(text) = item {
                    if let Some(x) = number(text.as_str()) {
                        out.push(x);
                    }
                }
            }
        }
        out
    }

    fn day(&mut self, key: &str) -> Vec<f64> {
        let mut out = self.hours(key);
        if out.len() != 24 {
            self.wrong.push(format!("{key} has {} figures, not 24", out.len()));
            out = vec![0.0; 24];
        }
        out
    }
}

fn at_minute(day: &Vec<f64>, minute: usize) -> f64 {
    let (hour, past) = (minute / 60, (minute % 60) as f64 / 60.0);
    day[hour] + (day[(hour + 1) % 24] - day[hour]) * past
}

/// The one-second solution of the house's two temperatures, by asking `home` for each input's effect alone.
pub fn second(house: &Etp) -> [f64; 8] {
    let ask = |ta: f64, tm: f64, to: f64, qa: f64, qm: f64| etp::after(&etp::course(house, ta, tm, to, qa, qm), 1.0);
    let (out, mass, air, qa, qm) = (
        ask(0.0, 0.0, 1.0, 0.0, 0.0),
        ask(0.0, 1.0, 0.0, 0.0, 0.0),
        ask(1.0, 0.0, 0.0, 0.0, 0.0),
        ask(0.0, 0.0, 0.0, 1000.0, 0.0),
        ask(0.0, 0.0, 0.0, 0.0, 1000.0),
    );
    [out.0, mass.0, qa.0 / 1000.0, qm.0 / 1000.0, out.1, air.1, qa.1 / 1000.0, qm.1 / 1000.0]
}

/// The house as `home` takes it: the four lumped figures, and nothing of the areas they came from.
pub fn lumped(ua: f64, ca: f64, cm: f64, hm: f64) -> Etp {
    Etp {
        ua,
        envelope_ua: ua,
        infiltration_ua: 0.0,
        ca,
        cm,
        hm,
        solar_aperture: 0.0,
        gross_wall_area: 0.0,
        window_area: 0.0,
        door_area: 0.0,
        net_wall_area: 0.0,
        ceiling_area: 0.0,
        exterior_floor_area: 0.0,
        volume: 0.0,
        mass_internal_gain_fraction: 0.0,
        mass_solar_gain_fraction: 0.0,
    }
}

/// `feeders` feeders of the made kind, each with homes of its own drawn from `seed`, on
/// lines `longer` times as long as the file says.
pub fn case(facts: &Json, seed: u64, feeders: usize, longer: f64) -> Result<Case, String> {
    let mut f = Facts { j: facts, wrong: Vec::new() };
    let laterals = f.get("feeder", "laterals", "") as usize;
    let depth = f.get("feeder", "transformers_a_lateral", "") as usize;
    let homes = f.get("feeder", "homes_a_transformer", "") as usize;

    let mut c = vec![0; C];
    let house = lumped(f.get("home", "ua", "W/K"), f.get("home", "air", "J/K"), f.get("home", "mass", "J/K"), f.get("home", "between", "W/K"));
    let e = second(&house);
    for (at, k, scale) in [
        (AIR_OUT, 0, 1.0),
        (AIR_MASS, 1, 1.0),
        (AIR_QA, 2, DEGREE),
        (AIR_QM, 3, DEGREE),
        (MASS_OUT, 4, 1.0),
        (MASS_AIR, 5, 1.0),
        (MASS_QA, 6, DEGREE),
        (MASS_QM, 7, DEGREE),
    ] {
        c[at] = near(e[k] * scale * UNIT);
    }
    c[BAND] = near(f.get("home", "band", "K") * DEGREE);
    c[HP_WAIT] = near(f.get("heat_pump", "wait", "s"));
    let thermal = f.get("tank", "litres", "L") * 4186.0;
    c[TANK_LOSS] = near(f.get("tank", "loss", "W/K") / thermal * UNIT);
    c[TANK_GAIN] = near(DEGREE / thermal * UNIT);
    c[TANK_DRAW] = near(f.get("tank", "tap", "L/min") / 60.0 / f.get("tank", "litres", "L") * UNIT);
    c[TANK_ROOM] = near(f.get("tank", "room", "degC") * DEGREE);
    c[TANK_IN] = near(f.get("tank", "inlet", "degC") * DEGREE);
    c[TANK_LOW] = near(f.get("tank", "low", "degC") * DEGREE);
    c[TANK_HIGH] = near(f.get("tank", "high", "degC") * DEGREE);
    c[TANK_FLOOR] = near(f.get("tank", "floor", "degC") * DEGREE);
    c[WH_HEAT] = near(f.get("tank", "heat", "W"));
    c[WH_DRAW] = near(f.get("tank", "draw", "W"));
    c[Z_SHARE] = near(f.get("home", "load_square_share", "") * 1024.0);
    c[VW_FROM] = near(f.nth("solar", "volt_watt", 0, "pu") * VOLT);
    c[VW_TO] = near(f.nth("solar", "volt_watt", 1, "pu") * VOLT);
    c[V_TRIP] = near(f.get("solar", "trip", "pu") * VOLT);
    c[TRIP_HOLD] = near(f.get("solar", "hold", "s"));
    c[RETURN_WAIT] = near(f.get("solar", "back", "s"));
    c[VQ_LOW] = near(f.nth("solar", "volt_var", 0, "pu") * VOLT);
    c[VQ_DEAD_LOW] = near(f.nth("solar", "volt_var", 1, "pu") * VOLT);
    c[VQ_DEAD_HIGH] = near(f.nth("solar", "volt_var", 2, "pu") * VOLT);
    c[VQ_HIGH] = near(f.nth("solar", "volt_var", 3, "pu") * VOLT);
    c[LAG] = near(f.get("solar", "lag", "/s") * 1024.0);
    c[Q_MOST] = near(f.get("solar", "vars", "") * 1024.0);
    c[PANEL_W] = near(f.get("home", "panel", "W"));
    c[KETTLE_W] = near(f.get("home", "kettle", "W"));
    c[KETTLE_CHANCE] = near(f.get("home", "kettle_chance", "") * 1024.0);
    c[HP_Q] = near(f.get("heat_pump", "vars", "") * 1024.0);
    c[LOAD_Q] = near(f.get("home", "load_vars", "") * 1024.0);
    c[WINDOW] = near(f.get("home", "window", "m2") * 1000.0);
    c[TO_MASS] = near(f.get("home", "to_mass", "") * 1024.0);
    c[CHARGE] = near(f.get("batteries", "kept", "") * 1024.0);
    for (at, key, times) in [(R_BACK, "backbone", longer), (R_LATERAL, "lateral", longer), (R_LAST, "last", 1.0)] {
        c[at] = near(f.nth("feeder", key, 0, "pu/kW") * times / 1000.0 * FINE);
        c[at + 1] = near(f.nth("feeder", key, 1, "pu/kW") * times / 1000.0 * FINE);
    }
    c[SOURCE] = near(f.get("feeder", "source", "pu") * FINE);

    let (cold, mild) = (f.get("heat_pump", "cold", "degC"), f.get("heat_pump", "mild", "degC"));
    let (h0, h1) = (f.get("heat_pump", "heat_cold", "W"), f.get("heat_pump", "heat_mild", "W"));
    let (d0, d1) = (f.get("heat_pump", "draw_cold", "W"), f.get("heat_pump", "draw_mild", "W"));
    let (out, sun, load, tap) = (f.day("outdoors_degC"), f.day("sun_W_m2"), f.day("load_W"), f.day("tap_chance"));
    let peaks = f.hours("peak_hours");
    let mut minutes = Vec::with_capacity(MINUTES * M);
    for k in 0..MINUTES {
        let t = at_minute(&out, k);
        let along = (t - cold) / (mild - cold);
        let mut peak = 0;
        for h in peaks.iter() {
            if *h as usize == k / 60 {
                peak = 1;
            }
        }
        minutes.push(near(t * DEGREE));
        minutes.push(near(at_minute(&sun, k) * 1.024));
        minutes.push(near(h0 + (h1 - h0) * along));
        minutes.push(near(d0 + (d1 - d0) * along));
        minutes.push(near(at_minute(&load, k)));
        minutes.push(near(at_minute(&tap, k) * 1024.0));
        minutes.push(peak);
    }

    let set = f.get("home", "set", "degC");
    let spread = f.get("home", "set_spread", "K");
    let sizes = f.get("heat_pump", "size_spread", "");
    let solar = (f.get("solar", "share", ""), f.get("solar", "most", "W"));
    let big = (f.get("batteries", "home_share", ""), f.get("batteries", "home_energy", "Wh"), f.get("batteries", "home_power", "W"));
    let small = (f.get("batteries", "plug_share", ""), f.get("batteries", "plug_energy", "Wh"), f.get("batteries", "plug_power", "W"));
    let (mut own, mut start) = (Vec::new(), Vec::new());
    for h in 0..feeders * laterals * depth * homes {
        // Each figure of each home has its own key, so a home's figures don't depend on how many homes there are.
        let draw = |k: u64| (mix(mix(seed.wrapping_add(h as u64)).wrapping_add(k)) >> 12) as f64 / 4503599627370496.0;
        let has = |k: u64, share: f64| draw(k) < share;
        own.push((mix(seed.wrapping_add(h as u64)) >> 2) as i64);
        own.push(near((1.0 + sizes * (2.0 * draw(1) - 1.0)) * 1024.0));
        own.push(near((set + spread * (2.0 * draw(2) - 1.0)) * DEGREE));
        own.push(near((0.4 + 1.2 * draw(3)) * 1024.0));
        own.push(if has(4, solar.0) { near(solar.1 * (1.0 + 2.0 * draw(5)) / 3.0) } else { 0 });
        let (home_battery, plug_battery) = (has(6, big.0), has(7, small.0));
        own.push(if home_battery { near(big.1 * 3600.0) } else { 0 });
        own.push(if home_battery { near(big.2) } else { 0 });
        own.push(if plug_battery { near(small.1 * 3600.0) } else { 0 });
        own.push(if plug_battery { near(small.2) } else { 0 });
        let mut s = vec![0; S];
        s[AIR] = near((set - 1.0 + 2.0 * draw(8)) * DEGREE);
        s[MASS] = s[AIR];
        s[TANK] = c[TANK_LOW] + near(draw(9) * (c[TANK_HIGH] - c[TANK_LOW]) as f64);
        for x in s {
            start.push(x);
        }
    }
    if f.wrong.is_empty() {
        Ok(Case { laterals, depth, homes, feeders, shared: c, minutes, own, start })
    } else {
        Err(f.wrong.join("; "))
    }
}

/// How far the whole-number house is from `home`'s own solution after `seconds` of one course, K: the air and the mass.
pub fn drift(facts: &Json, seconds: i64) -> Result<(f64, f64), String> {
    let case = case(facts, 1, 1, 1.0)?;
    let c = &case.shared;
    let mut f = Facts { j: facts, wrong: Vec::new() };
    let house = lumped(f.get("home", "ua", "W/K"), f.get("home", "air", "J/K"), f.get("home", "mass", "J/K"), f.get("home", "between", "W/K"));
    let (ta, tm, to, qa, qm) = (21.0, 20.0, -10.0, 3000.0, 500.0);
    let whole = etp::after(&etp::course(&house, ta, tm, to, qa, qm), seconds as f64);
    let (mut air, mut mass, out) = (near(ta * DEGREE), near(tm * DEGREE), near(to * DEGREE));
    let (qa, qm) = (near(qa), near(qm));
    for _ in 0..seconds {
        let a = air + feeder::home::share(c[AIR_OUT] * (out - air) + c[AIR_MASS] * (mass - air) + c[AIR_QA] * qa + c[AIR_QM] * qm);
        mass += feeder::home::share(c[MASS_OUT] * (out - mass) + c[MASS_AIR] * (air - mass) + c[MASS_QA] * qa + c[MASS_QM] * qm);
        air = a;
    }
    Ok((air as f64 / DEGREE - whole.0, mass as f64 / DEGREE - whole.1))
}
