//! The viewer's builder in Rattle: a port of viewer/build.py, model.py, sheet.py and symbols.py that writes the same
//! page, byte for byte.
//!
//! The core is pure: it reads files, asks for the specification and asks git for a commit only through the `World`
//! port, which the command line's adapter fills (cli/viewer_build.rs). The facts it reads (words, patterns, sizes,
//! the typeface's widths, file names) are viewer/viewer.json's, the file the Python reads too.
//!
//! The page itself (page.html, style.css, app.js, solid.js, scores.js, look.mjs) stays HTML, CSS and JavaScript:
//! a browser runs only those.

pub mod checks;
pub mod facts;
pub mod model;
pub mod page;
pub mod py;
pub mod sheet;
pub mod symbols;

#[cfg(test)]
mod tests;

pub use facts::Facts;
pub use py::Fault;
use pyjson::Value;

/// What the core asks of the world.
pub trait World {
    /// A file's bytes, or why not.
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Fault>;
    /// Whether a file or folder is there.
    fn exists(&mut self, path: &str) -> bool;
    /// The design composed with the pinned specification's rules, as bench/spec.py's composed_data gives it.
    fn compose(&mut self, design: &Value) -> Result<Value, Fault>;
    /// The last commit that touched these files, and whether they were changed since, or "" where git can't say.
    fn commit_of(&mut self, root: &str, paths: &[String], dirty: &str) -> String;
}

/// The sums of all that was read, so that the page can say what it was made from: build.py's `Inputs`. A file is kept
/// under its path from the repository's root, so that two files of one name are two; a file outside the repository,
/// under its name alone. A name read twice keeps the last sum, as a dict does.
pub struct Inputs {
    pub sums: Vec<(String, String)>,
    root: String,
}

impl Inputs {
    /// `root` is the repository's root, as an absolute path.
    pub fn new(root: &str) -> Inputs {
        Inputs { sums: Vec::new(), root: String::from(root.trim_end_matches('/')) }
    }

    /// The name a file's sum is kept under: its path from the root, or its name if it is outside the root.
    pub fn key(&self, path: &str) -> String {
        let inside = format!("{}/", self.root);
        match path.strip_prefix(inside.as_str()) {
            Some(rest) if !rest.is_empty() => String::from(rest),
            _ => model::name_of(path),
        }
    }

    fn put(&mut self, name: &str, sum: String) {
        for entry in self.sums.iter_mut() {
            if entry.0.as_str() == name {
                entry.1 = sum;
                return;
            }
        }
        self.sums.push((String::from(name), sum));
    }

    /// Reads a file as UTF-8 text, and keeps its sum under its name.
    pub fn text<W: World>(&mut self, world: &mut W, path: &str) -> Result<String, Fault> {
        let bytes = world.read(path)?;
        let key = self.key(path);
        self.put(&key, sha256::hex(&bytes));
        model::utf8(bytes, path)
    }

    /// Keeps the sum of a text that stands for something read another way.
    pub fn note(&mut self, name: &str, text: &str) {
        self.put(name, sha256::hex(text.as_bytes()));
    }

    /// The sum of every name and its sum, one per line, in the order of the names.
    pub fn stamp(&self) -> String {
        let mut rows: Vec<&(String, String)> = self.sums.iter().collect();
        rows.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        let mut text = String::new();
        for (k, v) in rows {
            text.push_str(k);
            text.push(' ');
            text.push_str(v);
            text.push('\n');
        }
        sha256::hex(text.as_bytes())
    }
}

