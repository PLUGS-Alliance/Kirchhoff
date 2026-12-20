//! What the rooms need of the device file, read once. Each room gets SI floats for its simulator from here, and the
//! control code gets its whole numbers.

use crate::soc::{self, Booted};
use control::{Limits, Settings};
use device::Device;
use units::Quantity;

pub struct Tolerance {
    pub divider: f64,
    pub sense: f64,
    pub coil: f64,
    pub filter_coil: f64,
    pub capacitor: f64,
    pub clock: f64,
    pub offset: f64,
    pub drop: f64,
}

pub struct Rules {
    pub island: f64,
    pub far_time: f64,
    pub near_time: f64,
    pub least_voltage: f64,
    pub low_voltage: f64,
    pub high_voltage: f64,
    pub most_voltage: f64,
    pub low_frequency: f64,
    pub high_frequency: f64,
    pub wait: f64,
    pub quality: f64,
    pub reactive: f64,
    pub distortion: f64,
    pub nuisance: f64,
}

pub struct Plan {
    pub watts: f64,
    pub volts: f64,
    pub hertz: f64,
    pub rules: Rules,
    pub switching: f64,
    pub phases: f64,
    pub coil_henries: f64,
    pub turns: f64,
    pub stage_share: f64,
    pub link_farads: f64,
    pub filter_henries: f64,
    pub filter_ohms: f64,
    pub out_farads: f64,
    pub bridge_ohms: f64,
    pub panel_open: f64,
    pub panel_amps: f64,
    pub panel_volts: f64,
    pub panel_bend: f64,
    pub panel_farads: f64,
    pub mains_ohms: f64,
    pub mains_henries: f64,
    pub tick: f64,
    pub top: u32,
    /// One step of the converter, in volts of the mains, volts of the panel and amperes.
    pub line_step: f64,
    pub panel_step: f64,
    /// How much lower than the panel's voltage the reading is, in volts of the panel.
    pub panel_lost: f64,
    pub current_step: f64,
    pub noise: f64,
    pub tolerance: Tolerance,
    /// The chip with its firmware, if the rig is to run that. Without it, the rig runs the control code as it's compiled
    /// for this computer.
    pub chip: Option<Booted>,
}

pub fn read(device: &Device) -> Result<Plan, String> {
    let share = |path: &str| device.si(path, Quantity::Share);
    let volts = |path: &str| device.si(path, Quantity::Voltage);
    let amps = |path: &str| device.si(path, Quantity::Current);
    let ohms = |path: &str| device.si(path, Quantity::Resistance);
    let henries = |path: &str| device.si(path, Quantity::Inductance);
    let farads = |path: &str| device.si(path, Quantity::Capacitance);
    let seconds = |path: &str| device.si(path, Quantity::Time);
    let hertz = |path: &str| device.si(path, Quantity::Frequency);
    let count = |path: &str| device.si(path, Quantity::Count);
    let step = volts("sense.reference")? / count("sense.levels")?;
    let (line_top, line_bottom) = (ohms("sense.line_top")?, ohms("sense.line_bottom")?);
    let (panel_top, panel_bottom) = (ohms("sense.panel_top")?, ohms("sense.panel_bottom")?);
    // The winding shows the panel's voltage by its turns, less what its diode keeps.
    let ratio = count("stage.primary")? / count("sense.panel_turns")?;
    let (open, best) = (volts("panel.open_voltage")?, volts("panel.best_voltage")?);
    let (short, best_amps) = (amps("panel.short_current")?, amps("panel.best_current")?);
    Ok(Plan {
        watts: device.si("rating.power", Quantity::Power)?,
        volts: volts("rating.voltage")?,
        hertz: hertz("rating.frequency")?,
        rules: Rules {
            island: seconds("rules.island")?,
            far_time: seconds("rules.far_time")?,
            near_time: seconds("rules.near_time")?,
            least_voltage: share("rules.least_voltage")?,
            low_voltage: share("rules.low_voltage")?,
            high_voltage: share("rules.high_voltage")?,
            most_voltage: share("rules.most_voltage")?,
            low_frequency: hertz("rules.low_frequency")?,
            high_frequency: hertz("rules.high_frequency")?,
            wait: seconds("rules.wait")?,
            quality: share("rules.quality")?,
            reactive: share("rules.reactive_sweep")?,
            distortion: share("rules.distortion")?,
            nuisance: share("rules.nuisance")?,
        },
        switching: hertz("stage.switching")?,
        phases: count("stage.phases")?,
        coil_henries: henries("stage.magnetising")?,
        turns: count("stage.secondary")? / count("stage.primary")?,
        stage_share: share("stage.share")?,
        link_farads: farads("stage.link")?,
        filter_henries: henries("filter.coil")? + henries("filter.choke_leak")?,
        filter_ohms: ohms("filter.resistance")?,
        out_farads: farads("filter.capacitor")?,
        bridge_ohms: ohms("filter.bridge_resistance")?,
        panel_open: open,
        panel_amps: short,
        panel_volts: best,
        // The bend is where the panel's curve passes through its best point.
        panel_bend: (open - best) / -(1.0 - best_amps / short).ln(),
        panel_farads: farads("panel.store")?,
        mains_ohms: ohms("mains.resistance")?,
        mains_henries: henries("mains.inductance")?,
        tick: seconds("control.tick")?,
        top: device.count("control.timer")? as u32,
        line_step: step * (line_top + line_bottom) / line_bottom,
        panel_step: step * (panel_top + panel_bottom) / panel_bottom * ratio,
        panel_lost: volts("sense.panel_drop")? * ratio,
        current_step: step / (count("sense.gain")? * ohms("sense.shunt")?),
        noise: count("sense.noise")?,
        tolerance: Tolerance {
            divider: share("tolerance.divider")?,
            sense: share("tolerance.sense")?,
            coil: share("tolerance.coil")?,
            filter_coil: share("tolerance.filter_coil")?,
            capacitor: share("tolerance.capacitor")?,
            clock: share("tolerance.clock")?,
            offset: count("tolerance.offset")?,
            drop: share("tolerance.drop")?,
        },
        chip: None,
    })
}

/// The control code's own whole numbers.
/// The plan, with the chip that runs the program in this folder, if there is one.
pub fn read_with(device: &Device, firmware: &str) -> Result<Plan, String> {
    let mut plan = read(device)?;
    if firmware.len() > 0 {
        let booted = soc::load(device, &plan, firmware)?;
        plan.chip = Some(booted);
    }
    Ok(plan)
}

pub fn settings(device: &Device, plan: &Plan) -> Result<Settings, String> {
    let nanoseconds = |path: &str| -> Result<u32, String> { Ok(device.get(path, Quantity::Time)? as u32) };
    let share = |path: &str| -> Result<f64, String> { device.si(path, Quantity::Share) };
    let count = |path: &str| -> Result<u32, String> { Ok(device.count(path)? as u32) };
    let cycle = |path: &str| -> Result<f64, String> { Ok(1.0e9 / device.si(path, Quantity::Frequency)?) };
    let square = |path: &str| -> Result<u32, String> {
        let steps = device.si(path, Quantity::Share)? * plan.volts / plan.line_step;
        Ok((steps * steps) as u32)
    };
    Ok(Settings {
        limits: Limits {
            shortest: cycle("control.high_frequency")? as u32,
            longest: cycle("control.low_frequency")? as u32,
            least: square("control.least_voltage")?,
            low: square("control.low_voltage")?,
            high: square("control.high_voltage")?,
            most: square("control.most_voltage")?,
            far: count("control.far")? as u16,
            near: count("control.near")? as u16,
            wait: count("control.wait")?,
        },
        tick: nanoseconds("control.tick")?,
        blank: nanoseconds("control.blank")?,
        late: nanoseconds("control.late")?,
        rest: nanoseconds("control.rest")?,
        push: (share("control.push")? * 1.0e6) as u32,
        swap: count("control.swap")?,
        gain: (share("control.gain")? * 1.0e3) as u32,
        most_push: (share("control.most_push")? * 1.0e6) as u32,
        follow: count("control.follow")?,
        drive: (1.4142135623730951 * plan.watts * share("control.trim")? / plan.line_step * 1000.0) as u32,
        most_current: (device.si("control.most_current", Quantity::Current)? * 1000.0) as u32,
        line_step: (plan.line_step * 1.0e6) as u32,
        // The scale is right at the panel's best voltage, where it matters most.
        panel_step: (plan.panel_step * plan.panel_volts / (plan.panel_volts - plan.panel_lost) * 1.0e6) as u32,
        current_step: (plan.current_step * 1.0e6) as u32,
        stage: (2.0 * plan.coil_henries * plan.switching / (plan.phases * plan.stage_share) * 1000.0) as u32,
        top: plan.top,
        most_duty: (share("control.most_on")? * plan.top as f64) as u32,
    })
}
