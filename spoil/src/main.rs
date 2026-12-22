//! tests/stations.py in Rattle: spoils the micro-inverter one thing at a time, and looks whether the stations notice.
//!
//!     spoil TWIN schematic|board|circuit|devices [OUT]
//!
//! TWIN is the built program, and OUT the folder that its stations wrote to (default: out). The cases are
//! tests/spoiled.json's. This is the adapter: it reads and writes the files, starts the twin through //run, has ngspice
//! solve the spoiled decks through //fullrun's `spice` (as tests/spice.py), and prints. The edits and the tally are
//! //spoil/core's. Where Python would stop with a traceback, this writes the exception's kind and message to standard
//! error and exits with 1. The exit code is 1 if a faulty case was missed.

use draw::Draw;
use pyjson::Value;
use pypath::join;
use spoil_core::board::{self, Board, Rules};
use spoil_core::device;
use spoil_core::raw::{self, Change, Header};
use spoil_core::report::{judged, lines, Ended};
use std::os::unix::fs::FileExt;

fn stop(why: String) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}

fn or_stop<T>(done: Result<T, String>) -> T {
    match done {
        Ok(value) => value,
        Err(why) => stop(why),
    }
}

fn got<'a>(value: &'a Value, name: &str) -> Result<&'a Value, String> {
    match value.get(name) {
        Some(found) => Ok(found),
        None => Err(format!("KeyError: '{}'", name)),
    }
}

fn text_of(value: &Value, name: &str) -> Result<String, String> {
    match got(value, name)?.as_text() {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("tests/spoiled.json: `{}` is not a text", name)),
    }
}

fn items<'a>(value: &'a Value, name: &str) -> Result<&'a Vec<Value>, String> {
    match got(value, name)?.items() {
        Some(found) => Ok(found),
        None => Err(format!("tests/spoiled.json: `{}` is not a list", name)),
    }
}

fn loaded(text: &str, whence: &str) -> Result<Value, String> {
    match pyjson::loads(text) {
        Ok(value) => Ok(value),
        Err(why) => Err(format!("{}: json.decoder.JSONDecodeError: {}", whence, why.text())),
    }
}

/// What every group shares.
struct Spoil {
    root: String,
    twin: String,
    firmware: Option<String>,
    /// The design composed with the specification, which the twin reads its limits from.
    device: String,
    spoiled: Value,
    out: String,
}

impl Spoil {
    /// What the twin says of a station: whether it refused, and why.
    fn twin(&self, device: &str, station: &str, folder: &str) -> Result<(bool, String), String> {
        let mut words = vec![String::from(device), String::from(station), String::from(folder)];
        if let Some(firmware) = &self.firmware {
            words.push(firmware.clone());
        }
        let started: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
        let done = match run::run(&self.twin, &started, None, None) {
            Ok(done) => done,
            Err(why) => return Err(format!("FileNotFoundError: {}: {}", self.twin, why)),
        };
        let said = pypath::said(&done.stdout, &done.stderr)?;
        let code = match done.status {
            run::Status::Exited(code) => code as u64,
            // Python's return code of a signal is negative, which is no verdict either.
            run::Status::Killed(_) => u64::MAX,
        };
        match judged(code, &said) {
            Some(verdict) => Ok(verdict),
            None => {
                // `assert done.returncode in (0, 1, 2), said[-3:]`
                let all = pyjson::splitlines(&said);
                let from = if all.len() > 3 { all.len() - 3 } else { 0 };
                let mut last = Vec::new();
                for line in &all[from..] {
                    last.push(pyjson::text(line));
                }
                Err(format!("AssertionError: {}", pyjson::repr(&Value::List(last))))
            }
        }
    }

    fn group(&self, name: &str) -> Result<&Value, String> {
        got(&self.spoiled, name)
    }

    fn design(&self) -> Result<Value, String> {
        loaded(&pypath::read_text(&self.device)?, &self.device)
    }

    fn folder(&self) -> Result<String, String> {
        Ok(join(&self.out, &text_of(&self.spoiled, "spoiled")?))
    }

    fn report(&self, name: &str, ended: &[Ended]) -> Result<usize, String> {
        let (said, missed) = lines(name, ended)?;
        for line in said {
            println!("{}", line);
        }
        Ok(missed)
    }

    fn schematic(&self) -> Result<usize, String> {
        let group = self.group("schematic")?;
        let station = text_of(group, "station")?;
        let design = self.design()?;
        let folder = self.folder()?;
        let mut ended = Vec::new();
        for case in items(group, "cases")? {
            let d = device::spoiled(&design, items(case, "edits")?)?;
            pypath::make_folder(&folder)?;
            let path = join(&folder, "device.json");
            pypath::write_text(&path, &pyjson::dumps(&d))?;
            let (refused, why) = self.twin(&path, &station, &folder)?;
            ended.push(Ended { title: text_of(case, "title")?, faulty: got(case, "faulty")?.truthy(), refused, why });
        }
        pypath::remove_tree(&folder);
        self.report("schematic", &ended)
    }

    fn board(&self) -> Result<usize, String> {
        let group = self.group("board")?;
        let station = text_of(group, "station")?;
        let file = text_of(group, "file")?;
        let edits = board::read(&pypath::read_text(&join(&self.out, &file))?)?;
        let made = Board::new(edits, Rules::read(group)?)?;
        let folder = self.folder()?;
        let mut ended = Vec::new();
        for case in items(group, "cases")? {
            let e = made.spoiled(got(case, "edit")?)?;
            pypath::make_folder(&folder)?;
            pypath::write_text(&join(&folder, &file), &board::text(&e))?;
            let (refused, why) = self.twin(&self.device, &station, &folder)?;
            ended.push(Ended { title: text_of(case, "title")?, faulty: got(case, "faulty")?.truthy(), refused, why });
        }
        pypath::remove_tree(&folder);
        self.report("board", &ended)
    }

    fn circuit(&self) -> Result<usize, String> {
        let group = self.group("circuit")?;
        let station = text_of(group, "station")?;
        let folder = join(&self.out, &text_of(group, "folder")?);
        let cases = items(group, "cases")?;
        let mut tables: Vec<(String, Table)> = Vec::new();
        for case in cases {
            let file = text_of(case, "file")?;
            if !tables.iter().any(|(name, _)| name.as_str() == file.as_str()) {
                let table = Table::open(&join(&folder, &file))?;
                tables.push((file, table));
            }
        }
        let seed = match pyjson::number(got(group, "seed")?) {
            Some(pyjson::Num::Int(seed)) if seed >= 0 => seed as u64,
            _ => return Err(String::from("tests/spoiled.json: the circuit's `seed` is not a whole number")),
        };
        // numpy's default_rng and this draw differ: the noise is another, of the same size (README).
        let mut rng = draw::Xoshiro::new(seed);
        let where_ = got(group, "opened")?;
        let word = match pyjson::number(got(where_, "word")?) {
            Some(pyjson::Num::Int(word)) if word >= 0 => word as usize,
            _ => return Err(String::from("tests/spoiled.json: `opened.word` is not a whole number")),
        };
        let deck = pypath::read_text(&join(&folder, &text_of(where_, "deck")?))?;
        let opened = raw::opened(&deck, &text_of(where_, "line")?, word)?;
        let currents = got(group, "currents")?;
        let every = match pyjson::number(got(currents, "every")?) {
            Some(pyjson::Num::Int(every)) if every > 0 => every as usize,
            _ => return Err(String::from("tests/spoiled.json: `currents.every` is not a whole number above 0")),
        };
        let starts = text_of(currents, "starts")?;
        let holds = text_of(currents, "holds")?;
        let time = text_of(group, "time")?;
        // Which column each case changes, the largest current found once for each file.
        let mut largest: Vec<(String, String)> = Vec::new();
        let mut columns = Vec::new();
        for case in cases {
            let which = got(case, "column")?;
            let name = match which.as_text() {
                Some(name) => String::from(name),
                None => {
                    let file = text_of(which, "largest_current")?;
                    match largest.iter().find(|(f, _)| f.as_str() == file.as_str()) {
                        Some((_, name)) => name.clone(),
                        None => {
                            let table = find(&tables, &file)?;
                            let amps = raw::currents(&table.header, &starts, &holds)?;
                            let swings = table.swings(&amps, every)?;
                            let Some(best) = raw::first_greatest(&swings) else {
                                return Err(String::from("ValueError: max() arg is an empty sequence"));
                            };
                            let name = table.header.names[amps[best]].clone();
                            largest.push((file, name.clone()));
                            name
                        }
                    }
                }
            };
            columns.push(name);
        }
        let mut ended = Vec::new();
        let mut k = 0;
        while k < cases.len() {
            let case = &cases[k];
            let table = find(&tables, &text_of(case, "file")?)?;
            let name = &columns[k];
            let at = raw::column(&table.header, name)?;
            let at_time = raw::column(&table.header, &time)?;
            let (kept, times) = table.two(at, at_time)?;
            let change = raw::read_change(got(case, "change")?)?;
            let mut normals = Vec::new();
            if raw::noisy(&change) {
                let mut i = 0;
                while i < kept.len() {
                    normals.push(rng.standard_normal());
                    i += 1;
                }
            }
            table.set(at, &raw::changed(&kept, &times, opened, &normals, &change))?;
            let said = self.twin(&self.device, &station, &folder);
            table.set(at, &kept)?;
            let (refused, why) = said?;
            ended.push(Ended { title: text_of(case, "title")?.replace("{column}", name), faulty: got(case, "faulty")?.truthy(), refused, why });
            k += 1;
        }
        self.report("circuit", &ended)
    }

    fn devices(&self) -> Result<usize, String> {
        let group = self.group("devices")?;
        let decks = text_of(group, "decks")?;
        let station = text_of(group, "station")?;
        let island = text_of(group, "island")?;
        let design = self.design()?;
        let folder = self.folder()?;
        let settings = fullrun::spice_settings(&self.root, &fullrun::run_file(&self.root)?)?;
        let mut ended = Vec::new();
        for case in items(group, "cases")? {
            let d = device::spoiled(&design, items(case, "edits")?)?;
            pypath::remove_tree(&folder);
            if std::fs::create_dir(folder.as_str()).is_err() {
                return Err(format!("FileExistsError: [Errno 17] File exists: '{}'", folder));
            }
            let path = join(&folder, "device.json");
            pypath::write_text(&path, &pyjson::dumps(&d))?;
            pypath::copy_file(&join(&self.out, &island), &join(&folder, &pypath::name(&island)))?;
            let (mut refused, mut why) = self.twin(&path, &decks, &folder)?;
            if !refused {
                let bad = fullrun::spice(&settings, &folder, false)?;
                if bad != 0 {
                    return Err(format!("subprocess.CalledProcessError: ngspice gave no answer to {} decks in {}", bad, folder));
                }
                let again = self.twin(&path, &station, &folder)?;
                refused = again.0;
                why = again.1;
            }
            ended.push(Ended { title: text_of(case, "title")?, faulty: got(case, "faulty")?.truthy(), refused, why });
        }
        pypath::remove_tree(&folder);
        self.report("devices", &ended)
    }
}

fn find<'a>(tables: &'a [(String, Table)], file: &str) -> Result<&'a Table, String> {
    for (name, table) in tables {
        if name.as_str() == file {
            return Ok(table);
        }
    }
    Err(format!("KeyError: '{}'", file))
}

/// An answer of ngspice on disk, whose columns are read and written in place, as numpy's memmap of it.
struct Table {
    path: String,
    header: Header,
    file: std::fs::File,
}

/// How many bytes of rows are read at once.
const BLOCK: usize = 1 << 22;

impl Table {
    fn open(path: &str) -> Result<Table, String> {
        let file = match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(file) => file,
            Err(_) => return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", path)),
        };
        let size = pypath::size(path);
        let mut want: u64 = 1 << 16;
        loop {
            let take = if want < size { want } else { size };
            let mut start = vec![0u8; take as usize];
            if file.read_exact_at(&mut start, 0).is_err() {
                return Err(format!("{} can't be read", path));
            }
            if let Some(header) = raw::header(&start)? {
                let need = header.at as u64 + (header.rows * header.names.len() * 8) as u64;
                if need > size {
                    return Err(String::from("ValueError: mmap length is greater than file size"));
                }
                return Ok(Table { path: String::from(path), header, file });
            }
            if take == size {
                return Err(format!("{} has no line `Binary:`", path));
            }
            want *= 4;
        }
    }

    fn width(&self) -> usize {
        self.header.names.len() * 8
    }

    /// The rows from `first`, as many as fit in a block, and how many those are.
    fn rows(&self, first: usize) -> Result<(Vec<u8>, usize), String> {
        let per = if BLOCK / self.width() == 0 { 1 } else { BLOCK / self.width() };
        let count = if first + per > self.header.rows { self.header.rows - first } else { per };
        let mut bytes = vec![0u8; count * self.width()];
        let offset = (self.header.at + first * self.width()) as u64;
        if self.file.read_exact_at(&mut bytes, offset).is_err() {
            return Err(format!("{} can't be read", self.path));
        }
        Ok((bytes, count))
    }

    fn cell(&self, bytes: &[u8], row: usize, column: usize) -> f64 {
        let at = row * self.width() + column * 8;
        let mut word = [0u8; 8];
        word.copy_from_slice(&bytes[at..at + 8]);
        f64::from_le_bytes(word)
    }

    /// Two columns, whole.
    fn two(&self, a: usize, b: usize) -> Result<(Vec<f64>, Vec<f64>), String> {
        let mut first = Vec::with_capacity(self.header.rows);
        let mut second = Vec::with_capacity(self.header.rows);
        let mut row = 0;
        while row < self.header.rows {
            let (bytes, count) = self.rows(row)?;
            let mut r = 0;
            while r < count {
                first.push(self.cell(&bytes, r, a));
                second.push(self.cell(&bytes, r, b));
                r += 1;
            }
            row += count;
        }
        Ok((first, second))
    }

    /// For each column, numpy's `abs(table[::every, k]).max()`.
    fn swings(&self, columns: &[usize], every: usize) -> Result<Vec<f64>, String> {
        let mut seen: Vec<Vec<f64>> = Vec::new();
        for _ in columns {
            seen.push(Vec::new());
        }
        let mut row = 0;
        while row < self.header.rows {
            let (bytes, count) = self.rows(row)?;
            let mut r = 0;
            while r < count {
                if (row + r) % every == 0 {
                    let mut i = 0;
                    while i < columns.len() {
                        seen[i].push(self.cell(&bytes, r, columns[i]));
                        i += 1;
                    }
                }
                r += 1;
            }
            row += count;
        }
        let mut out = Vec::new();
        for values in &seen {
            out.push(raw::largest_swing(values));
        }
        Ok(out)
    }

    /// Writes a column, whole, in place.
    fn set(&self, column: usize, values: &[f64]) -> Result<(), String> {
        let mut row = 0;
        while row < self.header.rows {
            let (mut bytes, count) = self.rows(row)?;
            let mut r = 0;
            while r < count {
                let at = r * self.width() + column * 8;
                bytes[at..at + 8].copy_from_slice(&values[row + r].to_le_bytes());
                r += 1;
            }
            let offset = (self.header.at + row * self.width()) as u64;
            if self.file.write_all_at(&bytes, offset).is_err() {
                return Err(format!("{} can't be written", self.path));
            }
            row += count;
        }
        Ok(())
    }
}

/// `str(Path(path).resolve())`. pypath's `resolve` starts a whole path with `//` (it joins each part to `/`, and
/// pathlib keeps two leading slashes); Python's starts it with one, so one is taken off here.
fn resolve(path: &str) -> Result<String, String> {
    let whole = pypath::resolve(path)?;
    if whole.starts_with("//") && !whole.starts_with("///") {
        return Ok(String::from(&whole[1..]));
    }
    Ok(whole)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(why.0),
    };
    let spoiled = or_stop(loaded(&or_stop(pypath::read_text(&join(&root, "tests/spoiled.json"))), "tests/spoiled.json"));
    let design = join(&root, &or_stop(text_of(&spoiled, "design")));
    let spec = match spec_pinned::load_for(&root, &design, false) {
        Ok(spec) => spec,
        Err(why) => stop(why.0),
    };
    // As bench/spec.py's `composed_path` did, it writes to out/composed/.
    let device = or_stop(firmware_build::composed(&spec, &design, &join(&root, "out/composed")));
    let Some(twin) = arguments.get(1) else {
        stop(String::from("IndexError: list index out of range"));
    };
    let twin = or_stop(resolve(twin));
    let out = match arguments.get(3) {
        Some(out) => or_stop(resolve(out)),
        None => or_stop(resolve("out")),
    };
    let made = join(&out, &or_stop(text_of(&spoiled, "firmware")));
    let firmware = if pypath::is_dir(&made) { Some(made) } else { None };
    let Some(group) = arguments.get(2) else {
        stop(String::from("IndexError: list index out of range"));
    };
    let run = Spoil { root, twin, firmware, device, spoiled, out };
    let missed = match group.as_str() {
        "schematic" => run.schematic(),
        "board" => run.board(),
        "circuit" => run.circuit(),
        "devices" => run.devices(),
        other => Err(format!("KeyError: '{}'", other)),
    };
    let missed = or_stop(missed);
    std::process::exit(if missed > 0 { 1 } else { 0 });
}
