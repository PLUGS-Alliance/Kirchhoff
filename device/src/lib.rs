//! The device file: one file that says everything about one device, and that every station of the twin reads.
//!
//! A figure in it is three texts: the amount with its unit, a mark, and where it came from, such as
//! `["5.4 uH", "E", "design"]`. The mark is K for known from the source, E for estimated and ? for a guess. A station asks
//! for a figure by its path and says which quantity it wants. If the unit in the file isn't one of that quantity's, the
//! station gets a refusal and not a number.

pub mod amount;

use crate::amount::{name, read, si, ALL};
use json::Json;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use units::Quantity;

pub struct Device {
    root: Json,
    /// The paths of the figures that a station has asked for.
    read: RefCell<Vec<String>>,
    /// Every path that a station has asked for, whether anything stood there or not, and whether it looked at the file as a whole.
    asked: RefCell<HashSet<String>>,
    whole: Cell<bool>,
}

/// Whether this is how a figure is written.
fn figure(value: &Json) -> Option<(&str, &str, &str)> {
    if let Json::List(items) = value {
        if items.len() == 3 {
            if let (Json::Text(amount), Json::Text(mark), Json::Text(source)) = (&items[0], &items[1], &items[2]) {
                if mark.as_str() == "K" || mark.as_str() == "E" || mark.as_str() == "?" {
                    return Some((amount.as_str(), mark.as_str(), source.as_str()));
                }
            }
        }
    }
    None
}

impl Device {
    /// The same file once more, with nothing read from it yet.
    pub fn copy(&self) -> Device {
        self.whole.set(true);
        Device::new(self.root.clone())
    }

    pub fn parse(text: &str) -> Result<Device, String> {
        let root = match json::parse(text) {
            Ok(root) => root,
            Err(fault) => return Err(format!("the device file isn't JSON: {}", fault)),
        };
        Ok(Device::new(root))
    }

    fn new(root: Json) -> Device {
        Device { root, read: RefCell::new(Vec::new()), asked: RefCell::new(HashSet::new()), whole: Cell::new(false) }
    }

    /// The whole file.
    pub fn root(&self) -> &Json {
        self.whole.set(true);
        &self.root
    }

    /// Every path that was asked for, in order, or `None` if somebody looked at the file as a whole.
    pub fn asked(&self) -> Option<Vec<String>> {
        if self.whole.get() {
            return None;
        }
        let mut paths = Vec::new();
        for path in self.asked.borrow().iter() {
            paths.push(path.clone());
        }
        paths.sort();
        Some(paths)
    }

    /// Forgets what was asked for until now.
    pub fn forget(&self) {
        self.whole.set(false);
        self.asked.borrow_mut().clear();
    }

    /// What stands at a path, without noting that anybody asked. The empty path is the whole file.
    pub fn peek(&self, path: &str) -> Option<&Json> {
        let mut here = &self.root;
        if path.len() > 0 {
            for key in path.split('.') {
                here = here.get(key)?;
            }
        }
        Some(here)
    }

    /// What stands at a path such as `control.trip.over_frequency`.
    pub fn at(&self, path: &str) -> Result<&Json, String> {
        if !self.asked.borrow().contains(path) {
            self.asked.borrow_mut().insert(String::from(path));
        }
        match self.peek(path) {
            Some(value) => Ok(value),
            None => Err(format!("the device file has no {}", path)),
        }
    }

    pub fn has(&self, path: &str) -> bool {
        self.at(path).is_ok()
    }

    pub fn text(&self, path: &str) -> Result<&str, String> {
        match self.at(path)? {
            Json::Text(text) => Ok(text.as_str()),
            _ => Err(format!("{} isn't a text", path)),
        }
    }

    pub fn list(&self, path: &str) -> Result<&Vec<Json>, String> {
        match self.at(path)? {
            Json::List(items) => Ok(items),
            _ => Err(format!("{} isn't a list", path)),
        }
    }

    pub fn fields(&self, path: &str) -> Result<&Vec<(String, Json)>, String> {
        match self.at(path)? {
            Json::Object(fields) => Ok(fields),
            _ => Err(format!("{} isn't a group", path)),
        }
    }

    /// A figure in whole steps of the shared list.
    pub fn get(&self, path: &str, quantity: Quantity) -> Result<i64, String> {
        let value = self.at(path)?;
        let (amount, _, _) = match figure(value) {
            Some(figure) => figure,
            None => return Err(format!("{} isn't a figure, which is an amount, a mark and a source", path)),
        };
        match read(amount, quantity) {
            Ok(steps) => {
                let mut read = self.read.borrow_mut();
                if !read.iter().any(|old| old.as_str() == path) {
                    read.push(String::from(path));
                }
                Ok(steps)
            }
            Err(fault) => Err(format!("{}: {}", path, fault)),
        }
    }

    /// A figure in SI units, for a simulator.
    pub fn si(&self, path: &str, quantity: Quantity) -> Result<f64, String> {
        Ok(si(self.get(path, quantity)?, quantity))
    }

    /// A count.
    pub fn count(&self, path: &str) -> Result<i64, String> {
        self.get(path, Quantity::Count)
    }

    pub fn mark(&self, path: &str) -> Result<&str, String> {
        match figure(self.at(path)?) {
            Some((_, mark, _)) => Ok(mark),
            None => Err(format!("{} isn't a figure", path)),
        }
    }

    /// Every figure in the file, by its path.
    pub fn figures(&self) -> Vec<(String, &str, &str, &str)> {
        self.whole.set(true);
        let mut found = Vec::new();
        walk(&self.root, String::new(), &mut found);
        found
    }

    /// Checks what can be checked without knowing who reads a figure: that each one has a unit of the list and is a whole
    /// number of its steps, and that its source is in the file's list of sources.
    pub fn check(&self) -> Result<Vec<String>, Vec<String>> {
        let mut faults = Vec::new();
        let figures = self.figures();
        let (mut known, mut estimated, mut guessed) = (0, 0, 0);
        for (path, amount, mark, source) in &figures {
            let mut fits = false;
            let mut why = String::from("its unit isn't in the list");
            for quantity in ALL {
                match read(amount, quantity) {
                    Ok(_) => fits = true,
                    Err(fault) => {
                        if fault.contains("whole number") || fault.contains("decimal") || fault.contains("below") {
                            why = fault;
                        }
                    }
                }
            }
            if !fits {
                faults.push(format!("{}: {:?}: {}", path, amount, why));
            }
            let start = match source.find(',') {
                Some(at) => &source[..at],
                None => *source,
            };
            let listed = match self.root.get("sources") {
                Some(sources) => sources.get(start).is_some(),
                None => false,
            };
            if !listed {
                faults.push(format!("{}: {:?} isn't in the list of sources", path, start));
            }
            match *mark {
                "K" => known += 1,
                "E" => estimated += 1,
                _ => guessed += 1,
            }
        }
        if faults.len() > 0 {
            return Err(faults);
        }
        Ok(vec![format!(
            "{} figures, each a whole number of steps of the shared list: {} known from a source, {} estimated, {} guessed",
            figures.len(), known, estimated, guessed
        )])
    }

    /// The figures that no station has asked for. A misspelt name ends up here.
    pub fn unread(&self) -> Vec<String> {
        let read = self.read.borrow();
        let mut left = Vec::new();
        for (path, _, _, _) in self.figures() {
            if !read.iter().any(|old| old.as_str() == path.as_str()) {
                left.push(path);
            }
        }
        left
    }

    pub fn read_count(&self) -> usize {
        self.read.borrow().len()
    }
}

fn walk<'a>(value: &'a Json, path: String, found: &mut Vec<(String, &'a str, &'a str, &'a str)>) {
    if let Some((amount, mark, source)) = figure(value) {
        found.push((path, amount, mark, source));
        return;
    }
    match value {
        Json::Object(fields) => {
            for (key, inner) in fields {
                let next = if path.len() == 0 { key.clone() } else { format!("{}.{}", path, key) };
                walk(inner, next, found);
            }
        }
        Json::List(items) => {
            let mut k = 0;
            for inner in items {
                walk(inner, format!("{}.{}", path, k), found);
                k += 1;
            }
        }
        _ => {}
    }
}

/// What a quantity is called, for a message.
pub fn called(quantity: Quantity) -> &'static str {
    name(quantity)
}
