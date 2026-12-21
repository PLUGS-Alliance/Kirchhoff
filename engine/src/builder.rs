//! The Design port's adapter for a hand-in: the family's builder (family/), in this process. Its files are read
//! through the Store, so the stamp names each of them.

use crate::config::{need_text, Config};
use crate::grade::parse;
use crate::ports::{refused, Builder, Refused, Store};
use json::Json;

pub struct Family {
    given: family::Given,
}

impl Family {
    /// Reads the family's files: the family, the kinds, the pins, the catalogue and the family's reference device.
    pub fn read<S: Store>(store: &mut S, config: &Config) -> Result<Family, Refused> {
        let block = config.adapter("family")?;
        let family = parse(store, &need_text(block, &["family"])?)?;
        let reference_key = need_text(block, &["reference_key"])?;
        let reference = match family.get(&reference_key) {
            Some(Json::Text(path)) => parse(store, path)?,
            _ => return refused(format!("the family names no {}", reference_key)),
        };
        let catalogue_key = need_text(block, &["catalogue_key"])?;
        let catalogue = match parse(store, &need_text(block, &["catalogue"])?)?.get(&catalogue_key) {
            Some(parts) => parts.clone(),
            None => return refused(format!("the catalogue has no {}", catalogue_key)),
        };
        let given = family::Given {
            family,
            kinds: parse(store, &need_text(block, &["kinds"])?)?,
            pins: parse(store, &need_text(block, &["pins"])?)?,
            catalogue,
            reference,
        };
        Ok(Family { given })
    }
}

impl Builder for Family {
    fn build(&mut self, hand_in: &Json) -> Result<Result<Json, Vec<String>>, Refused> {
        let data = match self.given.read() {
            Ok(data) => data,
            Err(fault) => return refused(fault),
        };
        match family::build(&data, hand_in) {
            Ok(device) => Ok(Ok(device)),
            Err(family::Refused::Wrong(faults)) => Ok(Err(faults)),
            Err(family::Refused::Broken(fault)) => refused(fault),
        }
    }
}
