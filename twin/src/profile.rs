//! The settings profiles: one for each utility whose rules the device is sold under.
//!
//! The device file's own `rules` and `control` are the first profile's. `profiles.order` names them all, in the order of the
//! firmware's table, and each other one says only what it changes. A test station takes a profile by the device file's name and
//! the profile's, such as `devices/micro-inverter.json:hydro-quebec`, and then reads the file as if the profile's figures stood
//! in its own `rules` and `control`.

use device::Device;
use json::Json;

/// The profiles' names, in the order of the firmware's table. A file without profiles has one, with no name.
pub fn names(device: &Device) -> Result<Vec<String>, String> {
    if !device.has("profiles.order") {
        return Ok(vec![String::new()]);
    }
    let mut all = Vec::new();
    for one in device.list("profiles.order")? {
        match one {
            Json::Text(name) => all.push(name.clone()),
            _ => return Err(String::from("profiles.order is a list of names")),
        }
    }
    Ok(all)
}

/// The place of the profile that a station took, in the firmware's table. The file's own is the first.
pub fn index(device: &Device) -> Result<usize, String> {
    let all = names(device)?;
    if !device.has("profile") {
        return Ok(0);
    }
    let name = device.text("profile")?;
    match all.iter().position(|one| one.as_str() == name) {
        Some(at) => Ok(at),
        None => Err(format!("the device file has no profile {}", name)),
    }
}

/// The device file as a station sees it under one profile. The first profile, or an empty name, leaves it as it is.
pub fn named(device: &Device, name: &str) -> Result<Device, String> {
    let all = names(device)?;
    if name.is_empty() || all.first().map(|first| first.as_str() == name).unwrap_or(false) {
        return Ok(device.copy());
    }
    if !all.iter().any(|one| one.as_str() == name) {
        return Err(format!("the device file has no profile {}; it has {}", name, all.join(", ")));
    }
    let changes = device.at(&format!("profiles.{}", name))?.clone();
    let mut root = device.root().clone();
    if let (Json::Object(fields), Json::Object(sections)) = (&mut root, &changes) {
        for (section, inner) in sections {
            if let Json::Object(figures) = inner {
                let place = match fields.iter().position(|(key, _)| key == section) {
                    Some(at) => at,
                    None => return Err(format!("the profile {} changes {}, which the device file doesn't have", name, section)),
                };
                if let Json::Object(own) = &mut fields[place].1 {
                    for (key, value) in figures {
                        match own.iter().position(|(old, _)| old == key) {
                            Some(at) => own[at].1 = value.clone(),
                            None => own.push((key.clone(), value.clone())),
                        }
                    }
                }
            }
        }
        fields.push((String::from("profile"), Json::Text(String::from(name))));
    }
    let mut text = String::new();
    root.write(&mut text);
    Device::parse(&text)
}
