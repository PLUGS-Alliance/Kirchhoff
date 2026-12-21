//! Two adapters of the Solver port that reach the world.
//!
//! `Docker` has ngspice solve each deck in KiCad's image, with no network, exactly as tests/spice.py does: it writes
//! FOLDER/NAME.cir, starts `docker run` through //run, and reads FOLDER/NAME.raw. Inside the container,
//! tests/spice_inside.py drives libngspice. `Cached` keeps every answer by the sha256 of its deck's text, and asks
//! the solver behind it only for decks that it has not seen: FOLDER/SHA.cir, SHA.raw and SHA.said, what the solver
//! said.

use solver::{no_answer, Answer, Solver, Told};
use std::thread;

/// ngspice in a container. `image` is KiCad's image, `code` the folder that holds spice_inside.py, `folder` where
/// the decks and their answers go. Every path is whole.
#[derive(Clone)]
pub struct Docker {
    pub image: String,
    pub code: String,
    pub inside: String,
    pub folder: String,
}

fn read_answer(raw: &str, said: &str) -> Result<Answer, String> {
    let bytes = match std::fs::read(raw) {
        Ok(bytes) => bytes,
        Err(_) => return Err(no_answer(said)),
    };
    if bytes.is_empty() {
        return Err(no_answer(said));
    }
    match Answer::from_raw(&bytes) {
        Ok(answer) => Ok(answer),
        Err(fault) => Err(format!("its answer cannot be read: {}", fault)),
    }
}

impl Docker {
    fn one(&self, name: &str, text: &str) -> Told {
        let deck = format!("{}/{}.cir", self.folder, name);
        let raw = format!("{}/{}.raw", self.folder, name);
        if std::fs::create_dir_all(self.folder.as_str()).is_err() || std::fs::write(deck.as_str(), text.as_bytes()).is_err() {
            return Told { name: String::from(name), answer: Err(format!("cannot write {}", deck)), said: String::new() };
        }
        let _ = std::fs::remove_file(raw.as_str());
        let user = format!("{}:{}", std::os::linux::getuid(), std::os::linux::getgid());
        let code = format!("{}:/code:ro", self.code);
        let work = format!("{}:/work", self.folder);
        let script = format!("/code/{}", self.inside);
        let deck_name = format!("{}.cir", name);
        let raw_name = format!("{}.raw", name);
        let arguments = [
            "run", "--rm", "--network", "none", "--user", user.as_str(), "-e", "HOME=/tmp", "-v", code.as_str(), "-v", work.as_str(), "-w", "/work",
            self.image.as_str(), "python3", script.as_str(), deck_name.as_str(), raw_name.as_str(),
        ];
        let said = match run::run("docker", &arguments, None, None) {
            Ok(done) => {
                let mut all = String::from_utf8_lossy(&done.stdout).to_string();
                all.push_str(&String::from_utf8_lossy(&done.stderr).to_string());
                String::from(all.trim())
            }
            Err(why) => return Told { name: String::from(name), answer: Err(format!("docker could not start: {}", why)), said: String::new() },
        };
        let answer = read_answer(raw.as_str(), said.as_str());
        Told { name: String::from(name), answer, said }
    }
}

impl Solver for Docker {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told> {
        let threads = if workers == 0 { 1 } else if workers > decks.len() { decks.len() } else { workers };
        let mut handles = Vec::new();
        let mut k = 0;
        while k < threads {
            let me = self.clone();
            let mut mine = Vec::new();
            let mut i = k;
            while i < decks.len() {
                mine.push((i, decks[i].0.clone(), decks[i].1.clone()));
                i += threads;
            }
            handles.push(thread::spawn(move || {
                let mut out = Vec::new();
                for (i, name, text) in mine {
                    out.push((i, me.one(name.as_str(), text.as_str())));
                }
                out
            }));
            k += 1;
        }
        let mut found: Vec<Option<Told>> = Vec::new();
        let mut i = 0;
        while i < decks.len() {
            found.push(None);
            i += 1;
        }
        for handle in handles {
            match handle.join() {
                Ok(part) => {
                    for (i, told) in part {
                        found[i] = Some(told);
                    }
                }
                Err(never) => match never {},
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        for slot in found {
            match slot {
                Some(told) => out.push(told),
                None => out.push(Told { name: decks[i].0.clone(), answer: Err(String::from("no worker solved it")), said: String::new() }),
            }
            i += 1;
        }
        out
    }
}

/// Answers kept by the sha256 of the deck's text, in `folder`. A deck seen before is not solved again.
pub struct Cached<S: Solver> {
    pub inner: S,
    pub folder: String,
    /// Decks that were not in the cache, by name, so that a caller can tell that the same decks were written.
    pub missed: Vec<String>,
    /// Whether a deck that is not in the cache may be solved. Without it, such a deck is an `Err`.
    pub may_solve: bool,
}

impl<S: Solver> Cached<S> {
    pub fn new(inner: S, folder: &str, may_solve: bool) -> Cached<S> {
        Cached { inner, folder: String::from(folder), missed: Vec::new(), may_solve }
    }
}

impl<S: Solver> Solver for Cached<S> {
    fn solve(&mut self, decks: &[(String, String)], workers: usize) -> Vec<Told> {
        let mut shas = Vec::new();
        let mut asks = Vec::new();
        for (name, text) in decks {
            let sha = sha256::hex(text.as_bytes());
            let said = format!("{}/{}.said", self.folder, sha);
            if !matches!(std::fs::exists(said.as_str()), Ok(true)) {
                self.missed.push(name.clone());
                let mut seen = false;
                for (other, _) in &asks {
                    if *other == sha {
                        seen = true;
                    }
                }
                if self.may_solve && !seen {
                    asks.push((sha.clone(), text.clone()));
                }
            }
            shas.push(sha);
        }
        if !asks.is_empty() {
            let _ = std::fs::create_dir_all(self.folder.as_str());
            for told in self.inner.solve(&asks, workers) {
                let raw = format!("{}/{}.raw", self.folder, told.name);
                if let Ok(answer) = &told.answer {
                    if !matches!(std::fs::exists(raw.as_str()), Ok(true)) {
                        let _ = std::fs::write(raw.as_str(), answer.to_raw(told.name.as_str()));
                    }
                }
                let _ = std::fs::write(format!("{}/{}.said", self.folder, told.name).as_str(), told.said.as_bytes());
            }
        }
        let mut out = Vec::new();
        let mut k = 0;
        while k < decks.len() {
            let said_path = format!("{}/{}.said", self.folder, shas[k]);
            let told = match std::fs::read(said_path.as_str()) {
                Ok(bytes) => {
                    let said = String::from_utf8_lossy(&bytes).to_string();
                    let answer = read_answer(format!("{}/{}.raw", self.folder, shas[k]).as_str(), said.as_str());
                    Told { name: decks[k].0.clone(), answer, said }
                }
                Err(_) => Told { name: decks[k].0.clone(), answer: Err(format!("not in the cache: {}", shas[k])), said: String::new() },
            };
            out.push(told);
            k += 1;
        }
        out
    }
}
