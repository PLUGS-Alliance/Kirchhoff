//! Which rig a device is tested on: the model of its own power path and of what stands round it. The class file names it
//! (`classes/CLASS.json`, `rig`), and the composer writes it into the device file. A design whose power path isn't its
//! class's names its own. A rig that isn't here is refused by its name, so that no device is run as if it were another.

use device::Device;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rig {
    /// A panel, two flyback stages, a link, a bridge of four switches, a filter and a relay in each line (`rig.rs`).
    FlybackBridge,
    /// The mains, a fuse, a relay and an outlet, with no power stage (`load.rs`).
    SwitchedLoad,
}

const ALL: [Rig; 2] = [Rig::FlybackBridge, Rig::SwitchedLoad];

impl Rig {
    pub fn name(self) -> &'static str {
        match self {
            Rig::FlybackBridge => "flyback-bridge",
            Rig::SwitchedLoad => "switched-load",
        }
    }
}

/// The device's rig, or why it has none.
pub fn of(device: &Device) -> Result<Rig, String> {
    if !device.has("rig") {
        return Err(String::from("the device file names no rig. Compose it with its class, whose file names one (classes/CLASS.json, rig)"));
    }
    let said = device.text("rig")?;
    let mut names = Vec::new();
    for rig in ALL {
        if rig.name() == said {
            return Ok(rig);
        }
        names.push(rig.name());
    }
    Err(format!("the twin has no rig {}. It has {}", said, names.join(" and ")))
}

/// Refuses a device that isn't for this rig.
pub fn wants(device: &Device, rig: Rig) -> Result<(), String> {
    let has = of(device)?;
    if has == rig {
        return Ok(());
    }
    Err(format!("this station runs on the rig {}, and {} is for the rig {}", rig.name(), device.text("name")?, has.name()))
}
