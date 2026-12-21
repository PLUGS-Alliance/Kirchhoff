//! A house from its properties: R-values, areas, air changes and mass, turned into the four equivalent thermal
//! parameters that the air and the mass need.
//!
//! The figures and the defaults are GridLAB-D's (`house_e::init`, `residential/house_e.cpp`, lines 1727 to 1889 of
//! version 5.3.0). Where GridLAB-D counts in feet and Btu, the constant is written here in its own units and converted
//! once, by [`crate::gld`].

use crate::gld;

/// What a house is made of. Every field is in SI units. [`Properties::gridlabd`] gives GridLAB-D's defaults.
#[derive(Clone)]
pub struct Properties {
    /// Conditioned floor area, m².
    pub floor_area: f64,
    /// Storeys above grade. GridLAB-D rounds it down to a whole number.
    pub stories: f64,
    /// Ceiling height, m.
    pub ceiling_height: f64,
    /// Length over width of the floor plan.
    pub aspect_ratio: f64,
    /// Window area over gross exterior wall area.
    pub window_wall_ratio: f64,
    /// Doors, each 3 ft by 78 in. GridLAB-D rounds it down to a whole number.
    pub doors: f64,
    /// Interior wall area over exterior wall area.
    pub interior_exterior_wall_ratio: f64,
    /// The parts of the wall, ceiling and floor that face the outdoors.
    pub exterior_wall_fraction: f64,
    pub exterior_ceiling_fraction: f64,
    pub exterior_floor_fraction: f64,
    /// RSI of the roof, walls, floor, windows and doors, m²·K/W.
    pub rsi_roof: f64,
    pub rsi_wall: f64,
    pub rsi_floor: f64,
    pub rsi_window: f64,
    pub rsi_door: f64,
    /// Air changes an hour by infiltration.
    pub air_changes: f64,
    /// Heat capacity of the whole house per floor area, J/(K·m²), of which the air is a part.
    pub mass_per_floor_area: f64,
    /// Heat transfer from the inner surfaces to the air, W/(K·m²).
    pub surface_coefficient: f64,
    /// Solar heat gain coefficient of the glazing, and what the screens and frames let through.
    pub glazing_shgc: f64,
    pub window_transmission: f64,
    /// How much of the internal and of the solar gain warms the mass first, not the air.
    pub mass_internal_gain_fraction: f64,
    pub mass_solar_gain_fraction: f64,
}

/// Air's density times its heat capacity at 80 °F, J/(m³·K): GridLAB-D's 0.0735 lb/ft³ and 0.2402 Btu/(lb·°F).
pub fn air_volumetric_heat() -> f64 {
    0.0735 * 0.2402 * gld::BTU / (gld::CUBIC_FOOT * gld::DEGREE_F)
}

impl Properties {
    /// GridLAB-D's defaults. The five RSI values are 0 and must be given: GridLAB-D's own defaults for them depend on
    /// its glazing tables and its levels of thermal integrity, which are not ported yet.
    pub fn gridlabd() -> Properties {
        Properties {
            floor_area: 2500.0 * gld::SQUARE_FOOT,
            stories: 1.0,
            ceiling_height: 8.0 * gld::FOOT,
            aspect_ratio: 1.5,
            window_wall_ratio: 0.15,
            doors: 4.0,
            interior_exterior_wall_ratio: 1.5,
            exterior_wall_fraction: 1.0,
            exterior_ceiling_fraction: 1.0,
            exterior_floor_fraction: 1.0,
            rsi_roof: 0.0,
            rsi_wall: 0.0,
            rsi_floor: 0.0,
            rsi_window: 0.0,
            rsi_door: 0.0,
            air_changes: 0.5,
            mass_per_floor_area: 2.0 * gld::BTU / (gld::DEGREE_F * gld::SQUARE_FOOT),
            surface_coefficient: 1.46 * gld::BTU / (gld::HOUR * gld::DEGREE_F * gld::SQUARE_FOOT),
            glazing_shgc: 0.0,
            window_transmission: 0.60,
            mass_internal_gain_fraction: 0.5,
            mass_solar_gain_fraction: 0.5,
        }
    }
}

/// The house as the air and the mass see it.
#[derive(Clone)]
pub struct Etp {
    /// Conductance from the air to the outdoors, through the envelope and by infiltration, W/K.
    pub ua: f64,
    pub envelope_ua: f64,
    pub infiltration_ua: f64,
    /// Heat capacity of the air, J/K. GridLAB-D takes three times the air's own, for the surfaces that move with it.
    pub ca: f64,
    /// Heat capacity of the mass, J/K.
    pub cm: f64,
    /// Conductance between the air and the mass, W/K.
    pub hm: f64,
    /// Window area times what reaches the inside, m². Sun on it, in W/m², gives the solar gain in watts.
    pub solar_aperture: f64,
    /// The areas, m², and the air's volume, m³.
    pub gross_wall_area: f64,
    pub window_area: f64,
    pub door_area: f64,
    pub net_wall_area: f64,
    pub ceiling_area: f64,
    pub exterior_floor_area: f64,
    pub volume: f64,
    pub mass_internal_gain_fraction: f64,
    pub mass_solar_gain_fraction: f64,
}

fn whole(x: f64) -> f64 {
    let mut n = 0.0;
    while n + 1.0 <= x {
        n += 1.0;
    }
    n
}

/// The four parameters and the areas, from the properties. Refuses a house that GridLAB-D would refuse or that has no
/// R-value for some part.
pub fn etp(p: &Properties) -> Result<Etp, String> {
    let checks = [
        ("floor_area", p.floor_area),
        ("ceiling_height", p.ceiling_height),
        ("aspect_ratio", p.aspect_ratio),
        ("rsi_roof", p.rsi_roof),
        ("rsi_wall", p.rsi_wall),
        ("rsi_floor", p.rsi_floor),
        ("rsi_window", p.rsi_window),
        ("rsi_door", p.rsi_door),
        ("mass_per_floor_area", p.mass_per_floor_area),
        ("surface_coefficient", p.surface_coefficient),
    ];
    for (name, value) in checks.iter() {
        if !(*value > 0.0) {
            return Err(format!("the house's {} must be more than 0", name));
        }
    }
    if p.air_changes < 0.0 {
        return Err(String::from("the house's air_changes can't be below 0"));
    }
    let stories = if p.stories < 1.0 { 1.0 } else { whole(p.stories) };
    let doors = whole(p.doors);
    let gross_wall_area =
        2.0 * stories * (p.aspect_ratio + 1.0) * p.ceiling_height * (p.floor_area / p.aspect_ratio / stories).sqrt();
    let volume = p.ceiling_height * p.floor_area;
    let air = air_volumetric_heat();
    let infiltration_ua = p.air_changes * volume * air / gld::HOUR;
    let door_area = doors * (3.0 * gld::FOOT) * (78.0 * gld::INCH);
    let window_area = gross_wall_area * p.window_wall_ratio * p.exterior_wall_fraction;
    let net_wall_area = p.exterior_wall_fraction * gross_wall_area - window_area - door_area;
    let ceiling_area = p.floor_area * p.exterior_ceiling_fraction / stories;
    let exterior_floor_area = p.floor_area * p.exterior_floor_fraction / stories;
    if !(net_wall_area > 0.0) {
        return Err(String::from("the windows and doors take more than the whole wall"));
    }
    let envelope_ua = ceiling_area / p.rsi_roof
        + exterior_floor_area / p.rsi_floor
        + net_wall_area / p.rsi_wall
        + window_area / p.rsi_window
        + door_area / p.rsi_door;
    let ca = 3.0 * air * volume;
    let cm = p.mass_per_floor_area * p.floor_area - 2.0 * air * volume;
    let hm = p.surface_coefficient
        * ((gross_wall_area - window_area - door_area)
            + gross_wall_area * p.interior_exterior_wall_ratio
            + stories * ceiling_area / p.exterior_ceiling_fraction);
    if !(cm > 0.0) {
        return Err(String::from("the house's mass is less than its air's"));
    }
    Ok(Etp {
        ua: envelope_ua + infiltration_ua,
        envelope_ua,
        infiltration_ua,
        ca,
        cm,
        hm,
        solar_aperture: window_area * p.glazing_shgc * p.window_transmission,
        gross_wall_area,
        window_area,
        door_area,
        net_wall_area,
        ceiling_area,
        exterior_floor_area,
        volume,
        mass_internal_gain_fraction: p.mass_internal_gain_fraction,
        mass_solar_gain_fraction: p.mass_solar_gain_fraction,
    })
}
