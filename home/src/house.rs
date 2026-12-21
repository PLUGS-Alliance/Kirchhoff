//! A house from its properties: R-values, areas, air changes and mass, turned into the four equivalent thermal
//! parameters that the air and the mass need.
//!
//! The method is GridLAB-D's (`house_e::init`, `residential/house_e.cpp`, lines 1727 to 1889 of version 5.3.0). The
//! figures are not here: they come from a house's file, `places/houses/<id>.json`, and GridLAB-D's own defaults are in
//! `places/houses/gridlabd-default.json`, each with the line it comes from. What stays in this file is the method:
//! which areas make the envelope, and GridLAB-D's choice to count the air three times over for the surfaces that move
//! with it (line 1760) and to take the air twice out of the mass (line 1883).

/// What a house is made of. Every field is in SI units. A house's file gives them, by way of `homecheck`'s reader.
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
    /// Doors. GridLAB-D rounds it down to a whole number.
    pub doors: f64,
    /// Each door's width and height, m.
    pub door_width: f64,
    pub door_height: f64,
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
    /// Air changes by infiltration, each second: 0.5 an hour is 0.5/3600.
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
    /// The air's density, kg/m³, and its specific heat, J/(kg·K).
    pub air_density: f64,
    pub air_specific_heat: f64,
}

/// The air's heat capacity per volume, J/(m³·K).
pub fn air_volumetric_heat(p: &Properties) -> f64 {
    p.air_density * p.air_specific_heat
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
        ("air_density", p.air_density),
        ("air_specific_heat", p.air_specific_heat),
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
    let air = air_volumetric_heat(p);
    let infiltration_ua = p.air_changes * volume * air;
    let door_area = doors * p.door_width * p.door_height;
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
