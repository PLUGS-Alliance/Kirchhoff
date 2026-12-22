//! Answers that are kept: a station whose inputs have not changed gives the answer it gave before, at once.
//!
//! It is off unless the environment names a folder in `KIRCHHOFF_KEPT`. While a station runs, everything that it asks for is noted: each
//! path of the device file with what stood there, or that nothing did, and each file with its SHA-256. With the answer goes what it
//! printed, the files that it wrote and its exit code. The next time, the answer is taken only if this very program (by its SHA-256)
//! was asked for the same station and every one of those things is the same. Anything else runs the station.
//!
//! So a change to a price runs no station that doesn't read prices, and nobody keeps a list of who reads what.
//!
//! With `KIRCHHOFF_KEPT_CHECK` set as well, the station runs in any case, and the program exits with 2 if a kept answer that would
//! have been taken isn't the same.
//!
//! The station `kept:NAME,NAME,...` runs nothing. It says of each station whether its answer is kept, how long it took, and if it isn't,
//! what has changed.

use device::Device;
use std::sync::Mutex;
use std::time::Instant;

/// So many answers of one station are kept at most, for one build of the program.
const MOST: usize = 64;

struct Book {
    out: String,
    firmware: String,
    /// The files that were read, each as a line of the record.
    files: Vec<String>,
    wrote: Vec<(String, Vec<u8>)>,
    words: String,
    /// Something was written outside the station's folder, so the answer can't be put back.
    astray: bool,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

/// Prints a line of the station's answer, and notes it. What only says how far a station has come is printed with `println!`.
macro_rules! say {
    ($($x:tt)*) => { crate::kept::said(&format!($($x)*)) };
}

fn book() -> std::sync::MutexGuard<'static, Option<Book>> {
    match BOOK.lock() {
        Ok(book) => book,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub fn said(text: &str) {
    let mut book = book();
    println!("{}", text);
    if let Some(book) = &mut *book {
        book.words.push_str(text);
        book.words.push('\n');
    }
}

/// Where a file is, without the machine's folders: in the station's folder, in the firmware's, or somewhere else.
fn place(out: &str, firmware: &str, path: &str) -> String {
    for (name, folder) in [("out", out), ("firmware", firmware)] {
        if folder.len() > 0 && path.len() > folder.len() + 1 && path.starts_with(folder) && path.as_bytes()[folder.len()] == b'/' {
            return format!("{} {}", name, &path[folder.len() + 1..]);
        }
    }
    format!("path {}", path)
}

fn path_of(out: &str, firmware: &str, place: &str) -> String {
    match place.split_once(' ') {
        Some(("out", name)) => format!("{}/{}", out, name),
        Some(("firmware", name)) => format!("{}/{}", firmware, name),
        Some((_, name)) => String::from(name),
        None => String::from(place),
    }
}

/// Reads a file, and notes what was in it. All that a station reads has to come through here or through the device file.
pub fn read(path: &str) -> Result<Vec<u8>, ()> {
    let found = std::fs::read(path);
    if let Some(book) = &mut *book() {
        let place = place(&book.out, &book.firmware, path);
        // What the station wrote itself is no input.
        if !book.wrote.iter().any(|(name, _)| place == format!("out {}", name)) {
            let line = match &found {
                Ok(bytes) => format!("file {} {}", sha256::hex(bytes), place),
                Err(_) => format!("nofile - {}", place),
            };
            if !book.files.iter().any(|old| old.as_str() == line.as_str()) {
                book.files.push(line);
            }
        }
    }
    found.map_err(|_| ())
}

pub fn read_to_string(path: &str) -> Result<String, ()> {
    String::from_utf8(read(path)?).map_err(|_| ())
}

/// Notes a file that the station wrote.
pub fn wrote(path: &str, text: &str) {
    if let Some(book) = &mut *book() {
        match place(&book.out, &book.firmware, path).split_once(' ') {
            Some(("out", name)) => {
                book.wrote.retain(|(old, _)| old.as_str() != name);
                book.wrote.push((String::from(name), Vec::from(text.as_bytes())));
            }
            _ => book.astray = true,
        }
    }
}

/// What stands at a path of the device file, as one text's hash.
fn figure(device: &Device, path: &str) -> String {
    match device.peek(path) {
        Some(value) => {
            let mut text = String::new();
            value.write(&mut text);
            sha256::hex(text.as_bytes())
        }
        None => String::from("nothing"),
    }
}

/// The program's folder in the store: its own SHA-256, so another build shares no answer with this one.
fn shelf(store: &str) -> Result<String, String> {
    match std::fs::read("/proc/self/exe") {
        Ok(program) => Ok(format!("{}/{}", store, &sha256::hex(&program)[..24])),
        Err(_) => Err(String::from("couldn't read this program to name it")),
    }
}

struct Kept {
    folder: String,
    files: Vec<(String, Vec<u8>)>,
    words: String,
    passed: bool,
    seconds: String,
    /// How many figures and files it read.
    inputs: usize,
}

/// Reads one kept answer against what stands there now. `Err` holds what has changed, or nothing if there is no whole answer.
fn look(device: &Device, folder: &str, out: &str, firmware: &str) -> Result<Kept, Vec<String>> {
    let text = match std::fs::read_to_string(&format!("{}/record.txt", folder)) {
        Ok(text) => text,
        Err(_) => return Err(Vec::new()),
    };
    // The last line is written last.
    if !text.ends_with("\nend\n") {
        return Err(Vec::new());
    }
    let mut kept = Kept { folder: String::from(folder), files: Vec::new(), words: String::new(), passed: false, seconds: String::new(), inputs: 0 };
    let mut changed = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, ' ');
        let (what, hash, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        match what {
            "figure" => {
                kept.inputs += 1;
                if figure(device, rest).as_str() != hash {
                    changed.push(String::from(if rest.is_empty() { "the device file" } else { rest }));
                }
            }
            "file" | "nofile" => {
                kept.inputs += 1;
                let now = match std::fs::read(&path_of(out, firmware, rest)) {
                    Ok(bytes) => sha256::hex(&bytes),
                    Err(_) => String::from("-"),
                };
                if now.as_str() != hash {
                    changed.push(String::from(rest));
                }
            }
            "folders" => {
                if sha256::hex(format!("{}\n{}", out, firmware).as_bytes()).as_str() != hash {
                    changed.push(String::from("the folders, which its answer names"));
                }
            }
            "wrote" | "words" => {
                let bytes = match std::fs::read(&format!("{}/{}", folder, kept.files.len() + (what == "wrote") as usize)) {
                    Ok(bytes) => bytes,
                    Err(_) => return Err(Vec::new()),
                };
                if sha256::hex(&bytes).as_str() != hash {
                    return Err(Vec::new());
                }
                if what == "wrote" {
                    kept.files.push((String::from(rest), bytes));
                } else {
                    kept.words = match String::from_utf8(bytes) {
                        Ok(words) => words,
                        Err(_) => return Err(Vec::new()),
                    };
                }
            }
            "passed" => kept.passed = hash == "yes",
            "seconds" => kept.seconds = String::from(hash),
            _ => {}
        }
    }
    if changed.is_empty() { Ok(kept) } else { Err(changed) }
}

/// The kept answer that holds now, or what has changed since the one that is nearest.
fn find(device: &Device, shelf: &str, station: &str, out: &str, firmware: &str) -> Result<Kept, Option<Vec<String>>> {
    let mut nearest: Option<Vec<String>> = None;
    for k in 0..MOST {
        match look(device, &format!("{}/{}/{}", shelf, station, k), out, firmware) {
            Ok(kept) => return Ok(kept),
            Err(changed) => {
                let nearer = match &nearest {
                    Some(old) => changed.len() < old.len(),
                    None => true,
                };
                if changed.len() > 0 && nearer {
                    nearest = Some(changed);
                }
            }
        }
    }
    Err(nearest)
}

/// Puts an answer on the shelf. The record comes last, so that half an answer is never taken for one.
fn keep(device: &Device, shelf: &str, station: &str, book: &Book, passed: bool, seconds: f64) -> Result<(), String> {
    let mut record = String::new();
    let paths = match device.asked() {
        Some(paths) => paths,
        // It looked at the file as a whole.
        None => vec![String::new()],
    };
    for path in &paths {
        record.push_str(&format!("figure {} {}\n", figure(device, path), path));
    }
    for line in &book.files {
        record.push_str(line);
        record.push('\n');
    }
    let names = |text: &str| {
        book.out.len() > 0 && text.contains(book.out.as_str()) || book.firmware.len() > 0 && text.contains(book.firmware.as_str())
    };
    if names(&book.words) || book.wrote.iter().any(|(_, bytes)| match std::str::from_utf8(bytes) { Ok(text) => names(text), Err(_) => true }) {
        record.push_str(&format!("folders {}\n", sha256::hex(format!("{}\n{}", book.out, book.firmware).as_bytes())));
    }
    let _ = std::fs::create_dir_all(&format!("{}/{}", shelf, station));
    let mut folder = None;
    for k in 0..MOST {
        let one = format!("{}/{}/{}", shelf, station, k);
        // Only one program can make a folder, so two that end at once don't share one.
        if std::fs::create_dir(&one).is_ok() {
            folder = Some(one);
            break;
        }
    }
    let folder = match folder {
        Some(folder) => folder,
        None => return Err(format!("{} answers of {} are kept already, or {} can't be written", MOST, station, shelf)),
    };
    let put = |name: &str, bytes: &[u8]| match std::fs::write(&format!("{}/{}", folder, name), bytes) {
        Ok(_) => Ok(()),
        Err(_) => Err(format!("couldn't write to {}", folder)),
    };
    put("0", book.words.as_bytes())?;
    record.push_str(&format!("words {}\n", sha256::hex(book.words.as_bytes())));
    let mut k = 1;
    for (name, bytes) in &book.wrote {
        put(&format!("{}", k), bytes)?;
        record.push_str(&format!("wrote {} {}\n", sha256::hex(bytes), name));
        k += 1;
    }
    record.push_str(&format!("passed {}\nseconds {:.1}\nend\n", if passed { "yes" } else { "no" }, seconds));
    put("record.txt", record.as_bytes())
}

/// Runs a station, or gives its kept answer.
pub fn through(device: &Device, station: &str, out: &str, firmware: &str, run: fn(&Device, &str, &str, &str) -> Result<bool, String>) -> Result<bool, String> {
    let store = match std::env::var("KIRCHHOFF_KEPT") {
        Ok(store) if store.len() > 0 => store,
        _ => {
            if station.starts_with("kept:") {
                return Err(String::from("name the folder of the kept answers in KIRCHHOFF_KEPT"));
            }
            return run(device, station, out, firmware);
        }
    };
    let shelf = shelf(&store)?;
    if let Some(names) = station.strip_prefix("kept:") {
        for name in names.split(',') {
            match find(device, &shelf, name, out, firmware) {
                Ok(kept) => println!("kept    {:24} {} s when it ran, {} inputs the same", name, kept.seconds, kept.inputs),
                Err(None) => println!("to run  {:24} this program has no answer of it yet", name),
                Err(Some(changed)) => {
                    let more = if changed.len() > 3 { format!(" and {} more", changed.len() - 3) } else { String::new() };
                    println!("to run  {:24} changed: {}{}", name, changed[..if changed.len() < 3 { changed.len() } else { 3 }].join(", "), more);
                }
            }
        }
        return Ok(true);
    }
    let checks = match std::env::var("KIRCHHOFF_KEPT_CHECK") { Ok(text) => text.len() > 0, Err(_) => false };
    let found = find(device, &shelf, station, out, firmware).ok();
    if let (Some(kept), false) = (&found, checks) {
        let _ = std::fs::create_dir_all(out);
        for (name, bytes) in &kept.files {
            let path = format!("{}/{}", out, name);
            if let Some((folder, _)) = path.rsplit_once('/') {
                let _ = std::fs::create_dir_all(folder);
            }
            if std::fs::write(&path, bytes).is_err() {
                return Err(format!("couldn't write {}", path));
            }
        }
        print!("{}", kept.words);
        eprintln!("kept: {} read {} figures and files, all as they were when it ran for {} s", station, kept.inputs, kept.seconds);
        return Ok(kept.passed);
    }
    *book() = Some(Book {
        out: String::from(out), firmware: String::from(firmware), files: Vec::new(), wrote: Vec::new(), words: String::new(), astray: false,
    });
    device.forget();
    let began = Instant::now();
    let result = run(device, station, out, firmware);
    let seconds = began.elapsed().as_secs_f64();
    let book = book().take();
    let (book, passed) = match (book, &result) {
        (Some(book), Ok(passed)) => (book, *passed),
        // A station that couldn't work has no answer to keep.
        _ => return result,
    };
    if let Some(kept) = found {
        let same = kept.words == book.words && kept.passed == passed && kept.files == book.wrote;
        if !same {
            return Err(format!("the kept answer of {} in {} isn't what it says now", station, kept.folder));
        }
        eprintln!("kept: the answer of {} in {} is the same", station, kept.folder);
        return result;
    }
    if book.astray {
        eprintln!("kept: {} wrote outside its folder, so its answer isn't kept", station);
    } else if let Err(fault) = keep(device, &shelf, station, &book, passed, seconds) {
        eprintln!("kept: {}", fault);
    }
    result
}
