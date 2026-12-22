//! The Design port's adapter for a hand-in: the family's builder (family/), in this process. Its files are read
//! through the Store, so the stamp names each of them.

use crate::config::{need_text, Config};
use crate::grade::parse;
use crate::ports::{refused, Builder, Refused, Store};
use json::Json;

pub struct Family {
    /// The family's files, or why the class has no family. A whole device needs none, so only a hand-in is refused.
    given: Result<family::Given, String>,
}

impl Family {
    /// Reads the class's family: the family, the kinds, the pins, the catalogue and the family's reference device.
    pub fn read<S: Store>(store: &mut S, config: &Config) -> Result<Family, Refused> {
        let block = config.adapter("family")?;
        let family_path = match config.class.need("files.family") {
            Ok(path) => path,
            Err(why) => return Ok(Family { given: Err(why) }),
        };
        let family = parse(store, &family_path)?;
        let reference_key = need_text(block, &["reference_key"])?;
        let reference = match family.get(&reference_key) {
            Some(Json::Text(path)) => parse(store, path)?,
            _ => return refused(format!("the family names no {}", reference_key)),
        };
        let catalogue_key = need_text(block, &["catalogue_key"])?;
        let catalogue = match parse(store, &config.file("catalogue")?)?.get(&catalogue_key) {
            Some(parts) => parts.clone(),
            None => return refused(format!("the catalogue has no {}", catalogue_key)),
        };
        let given = family::Given {
            family,
            kinds: parse(store, &config.file("kinds")?)?,
            pins: parse(store, &config.file("pins")?)?,
            catalogue,
            reference,
        };
        Ok(Family { given: Ok(given) })
    }
}

impl Builder for Family {
    fn build(&mut self, hand_in: &Json) -> Result<Result<Json, Vec<String>>, Refused> {
        let given = match &self.given {
            Ok(given) => given,
            Err(why) => return refused(format!("a hand-in is built by its class's family, and {}", why)),
        };
        let data = match given.read() {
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
