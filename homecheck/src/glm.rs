//! The case as GridLAB-D's model: `house.glm` and its weather, `outdoor.csv`, in GridLAB-D's units.
//!
//! Every figure that GridLAB-D would otherwise default is written out, so that the two runs start from the same house.
//! The figures that GridLAB-D fixes whatever its model says, the air's and the door's size, are checked against
//! GridLAB-D's own when the case is read. GridLAB-D's own end uses are turned off: the devices are the case's, as ZIP
//! loads. In a case the sun doesn't reach, the solar gain is turned off and the weather is the case's own hours, played
//! to GridLAB-D's climate. In a case the sun reaches, GridLAB-D's climate reads the typical year itself, as TMY3,
//! `weather.tmy3` (`tmy3.rs`), and the house takes the sun on all four sides, as GridLAB-D's house does by default. The cooling's setpoint sits above the heating's by the station's
//! `cooling_above_heating`, so that GridLAB-D's thermostat never asks for cooling.

use crate::case::{stamp, Found};
use home::gld;
use home::run::Heating;

fn f(x: f64) -> String {
    format!("{:?}", x)
}

pub fn write(found: &Found, out: &str) -> Result<(), String> {
    let p = &found.properties;
    let c = &found.case;
    let mut weather = String::new();
    for (t, celsius) in c.weather.iter() {
        weather.push_str(&format!("{},{}\n", stamp(found, *t), f(gld::fahrenheit(*celsius))));
    }
    let (kind, watts, heating_cop) = match &c.heating {
        Heating::None => ("NONE", 0.0, None),
        Heating::Gas(w) => ("GAS", *w, None),
        Heating::Resistance(w) => ("RESISTANCE", *w, None),
        Heating::HeatPump(p) => ("HEAT_PUMP", p.capacity, Some(p.cop)),
    };
    let mut g = String::new();
    g.push_str(&format!("// {} -- written by homecheck from the case file. Don't edit it.\n", found.name));
    g.push_str("#set double_format=%+.17lg\n");
    g.push_str(&format!(
        "clock {{\n  timezone {};\n  starttime '{}';\n  stoptime '{}';\n}}\n",
        found.clock_zone,
        stamp(found, 0),
        stamp(found, c.seconds)
    ));
    g.push_str("module climate;\nmodule residential { implicit_enduses NONE; }\nmodule tape;\n");
    let mut tmy3 = String::new();
    match &found.tmy3 {
        Some(epw) => {
            tmy3 = crate::tmy3::text(&format!("{}{}", found.root, epw))?;
            g.push_str("object climate {\n  name weather;\n  tmyfile weather.tmy3;\n  interpolate NONE;\n}\n");
        }
        None => g.push_str(&format!(
            "object climate {{\n  name weather;\n  temperature {};\n  object player {{ property temperature; file outdoor.csv; }};\n}}\n",
            f(gld::fahrenheit(c.weather[0].1))
        )),
    }
    g.push_str("object house {\n  name house;\n");
    let mut line = |key: &str, value: String| {
        g.push_str(&format!("  {} {};\n", key, value));
    };
    line("floor_area", f(p.floor_area / gld::SQUARE_FOOT));
    line("number_of_stories", f(p.stories));
    line("ceiling_height", f(p.ceiling_height / gld::FOOT));
    line("aspect_ratio", f(p.aspect_ratio));
    line("window_wall_ratio", f(p.window_wall_ratio));
    line("number_of_doors", f(p.doors));
    line("interior_exterior_wall_ratio", f(p.interior_exterior_wall_ratio));
    line("exterior_wall_fraction", f(p.exterior_wall_fraction));
    line("exterior_ceiling_fraction", f(p.exterior_ceiling_fraction));
    line("exterior_floor_fraction", f(p.exterior_floor_fraction));
    line("Rroof", f(gld::r_value(p.rsi_roof)));
    line("Rwall", f(gld::r_value(p.rsi_wall)));
    line("Rfloor", f(gld::r_value(p.rsi_floor)));
    line("Rwindows", f(gld::r_value(p.rsi_window)));
    line("Rdoors", f(gld::r_value(p.rsi_door)));
    line("airchange_per_hour", f(p.air_changes * gld::HOUR));
    line(
        "total_thermal_mass_per_floor_area",
        f(p.mass_per_floor_area / (gld::BTU / (gld::DEGREE_F * gld::SQUARE_FOOT))),
    );
    line(
        "interior_surface_heat_transfer_coeff",
        f(p.surface_coefficient / (gld::BTU / (gld::HOUR * gld::DEGREE_F * gld::SQUARE_FOOT))),
    );
    line("window_exterior_transmission_coefficient", f(p.window_transmission));
    line("mass_internal_gain_fraction", f(p.mass_internal_gain_fraction));
    line("mass_solar_gain_fraction", f(p.mass_solar_gain_fraction));
    line("window_shading", f(p.glazing_shgc));
    line("include_solar_quadrant", String::from(if found.tmy3.is_some() { "N|E|S|W" } else { "NONE" }));
    line("heating_system_type", String::from(kind));
    if watts > 0.0 {
        line("design_heating_capacity", f(gld::btu_per_hour(watts)));
    }
    if let Some(cop) = heating_cop {
        line("heating_COP", f(cop));
    }
    match &c.cooling {
        None => line("cooling_system_type", String::from("NONE")),
        Some(cooler) => {
            line("cooling_system_type", String::from("ELECTRIC"));
            line("design_cooling_capacity", f(gld::btu_per_hour(cooler.pump.capacity)));
            line("cooling_COP", f(cooler.pump.cop));
            match cooler.latent {
                Some(l) => {
                    line("use_latent_heat", String::from("TRUE"));
                    line("latent_load_fraction", f(l.share));
                }
                None => line("use_latent_heat", String::from("FALSE")),
            }
        }
    }
    line("auxiliary_system_type", String::from("NONE"));
    if c.fan > 0.0 {
        line("fan_type", String::from("ONE_SPEED"));
        line("fan_design_power", f(c.fan));
    } else {
        line("fan_type", String::from("NONE"));
    }
    line("thermostat_control", String::from(if c.thermostat.full { "FULL" } else { "NONE" }));
    line("heating_setpoint", f(gld::fahrenheit(c.thermostat.heat_setpoint)));
    line("cooling_setpoint", f(gld::fahrenheit(c.thermostat.cool_setpoint)));
    line("thermostat_deadband", f(c.thermostat.deadband / gld::DEGREE_F));
    line("thermostat_cycle_time", format!("{}", c.thermostat.cycle_time));
    line("air_temperature", f(gld::fahrenheit(c.air)));
    line("mass_temperature", f(gld::fahrenheit(c.mass)));
    for d in c.devices.iter() {
        g.push_str(&format!(
            "  object ZIPload {{ name {}; base_power {}; heatgain_fraction {}; power_fraction 1.0; impedance_fraction 0.0; current_fraction 0.0; power_pf 1.0; }};\n",
            d.name,
            f(d.power / 1000.0),
            f(d.heat_fraction)
        ));
    }
    g.push_str("}\n");
    g.push_str(&format!(
        "object recorder {{\n  parent house;\n  property air_temperature,mass_temperature,outdoor_temperature,UA,air_heat_capacity,mass_heat_capacity,mass_heat_coeff,heat_cool_gain,internal_gain,system_mode,solar_gain;\n  interval {};\n  file gridlabd.csv;\n}}\n",
        c.every
    ));
    g.push_str("object recorder {\n  parent house;\n  property system_mode;\n  interval -1;\n  file modes.csv;\n}\n");
    g.push_str("object recorder {\n  parent house;\n  property heat_cool_gain,hvac_load;\n  interval -1;\n  file gains.csv;\n}\n");
    let _ = std::fs::create_dir_all(out);
    let mut files = vec![("house.glm", &g)];
    if found.tmy3.is_some() {
        files.push(("weather.tmy3", &tmy3));
    } else {
        files.push(("outdoor.csv", &weather));
    }
    for (name, text) in files.iter() {
        let path = format!("{}/{}", out, name);
        if std::fs::write(&path, text.as_str()).is_err() {
            return Err(format!("couldn't write {}", path));
        }
    }
    Ok(())
}
