//! Paths and files as Python 3.11's `pathlib`, `shutil` and `subprocess` in text mode give them, so that a port of the
//! full run's scripts names, finds, reads and copies what the Python did.
//!
//! | Here | Python |
//! |---|---|
//! | `normal` | `str(pathlib.PurePosixPath(p))`: no empty or `.` parts, no `/` at the end |
//! | `join` | `Path(a) / b` |
//! | `resolve` | `Path(p).resolve()`: whole, with links followed, also for a path that is not there yet |
//! | `glob_under` | `sorted(Path(p).glob('**/' + pattern))` for a pattern `PREFIX*SUFFIX`, sorted as paths sort, by part |
//! | `read_text`, `write_text` | `Path.read_text()` (UTF-8, universal newlines) and `Path.write_text()` |
//! | `said` | `(done.stdout + done.stderr).strip()` of `subprocess.run(..., text=True)` |
//! | `which` | `shutil.which(name)` |
//! | `copy_tree` | `shutil.copytree(a, b)` of the files, without their times and modes |

#[cfg(test)]
mod tests;

/// `str(PurePosixPath(path))`.
pub fn normal(path: &str) -> String {
    let absolute = path.starts_with('/');
    let two = path.starts_with("//") && !path.starts_with("///");
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if !part.is_empty() && part != "." {
            parts.push(part);
        }
    }
    let joined = parts.join("/");
    if two {
        format!("//{}", joined)
    } else if absolute {
        format!("/{}", joined)
    } else if joined.is_empty() {
        String::from(".")
    } else {
        joined
    }
}

/// `str(Path(folder) / name)`: `name` itself if it is whole.
pub fn join(folder: &str, name: &str) -> String {
    if name.starts_with('/') {
        normal(name)
    } else if name.is_empty() {
        normal(folder)
    } else if folder.ends_with('/') {
        normal(&format!("{}{}", folder, name))
    } else {
        normal(&format!("{}/{}", folder, name))
    }
}

/// The last part of a path, as `Path.name`.
pub fn name(path: &str) -> String {
    let path = normal(path);
    match path.rfind('/') {
        Some(at) => String::from(&path[at + 1..]),
        None => if path == "." { String::new() } else { path },
    }
}

/// The folder of a path, as `Path.parent`.
pub fn parent(path: &str) -> String {
    let path = normal(path);
    match path.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&path[..at]),
        None => String::from("."),
    }
}

/// The parts of a path, as `pathlib` compares two paths: part by part.
pub fn parts(path: &str) -> Vec<String> {
    let path = normal(path);
    let mut out = Vec::new();
    if path.starts_with('/') {
        out.push(String::from("/"));
    }
    for part in path.split('/') {
        if !part.is_empty() {
            out.push(String::from(part));
        }
    }
    out
}

/// Sorts paths as `sorted()` sorts `Path`s: by their parts, each compared as Python compares texts.
pub fn sort_paths(paths: &mut Vec<String>) {
    paths.sort_by(|a, b| {
        let (pa, pb) = (parts(a), parts(b));
        let mut k = 0;
        while k < pa.len() && k < pb.len() {
            let order = pa[k].as_str().cmp(pb[k].as_str());
            if order != std::cmp::Ordering::Equal {
                return order;
            }
            k += 1;
        }
        pa.len().cmp(&pb.len())
    });
}

/// The working folder.
pub fn here() -> Result<String, String> {
    match std::env::current_dir() {
        Ok(path) => match path.to_str() {
            Some(text) => Ok(String::from(text)),
            None => Err(String::from("the working folder's name is not UTF-8")),
        },
        Err(_) => Err(String::from("the working folder can't be read")),
    }
}

/// `str(Path(path).resolve())`: the whole path with every link followed; the part that is not there yet is kept as
/// written, with `..` taken lexically.
pub fn resolve(path: &str) -> Result<String, String> {
    let whole = if path.starts_with('/') { normal(path) } else { join(&here()?, path) };
    let mut done = String::from("/");
    let mut pending: Vec<String> = Vec::new();
    for part in whole.split('/') {
        if !part.is_empty() {
            pending.push(String::from(part));
        }
    }
    let mut hops = 0;
    let mut k = 0;
    while k < pending.len() {
        let part = pending[k].clone();
        k += 1;
        if part == ".." {
            done = parent(&done);
            continue;
        }
        let next = join(&done, &part);
        match std::fs::read_link(next.as_str()) {
            Ok(target) => {
                hops += 1;
                if hops > 40 {
                    return Err(format!("Symlink loop from '{}'", next));
                }
                let Some(target) = target.to_str() else {
                    return Err(format!("a link's target is not UTF-8: {}", next));
                };
                let mut rest: Vec<String> = Vec::new();
                for piece in target.split('/') {
                    if !piece.is_empty() {
                        rest.push(String::from(piece));
                    }
                }
                while k < pending.len() {
                    rest.push(pending[k].clone());
                    k += 1;
                }
                if target.starts_with('/') {
                    done = String::from("/");
                }
                pending = rest;
                k = 0;
            }
            Err(_) => done = next,
        }
    }
    Ok(done)
}

/// Whether a path is there (`Path.exists()`, links followed).
pub fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
}

/// Whether a path is a folder (`Path.is_dir()`).
pub fn is_dir(path: &str) -> bool {
    match std::fs::metadata(path) {
        Ok(found) => found.is_dir(),
        Err(_) => false,
    }
}

/// A file's size, or 0 if it is not there.
pub fn size(path: &str) -> u64 {
    match std::fs::metadata(path) {
        Ok(found) => found.len(),
        Err(_) => 0,
    }
}

/// What the folder holds: each name, and whether it is a folder (links followed).
pub fn listing(folder: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let whole = join(folder, name);
            out.push((String::from(name), is_dir(&whole)));
        }
    }
    out
}

/// Whether `name` fits a pattern with at most one `*`, as `fnmatch` reads it.
pub fn fits(name: &str, pattern: &str) -> bool {
    match pattern.find('*') {
        Some(at) => {
            let (head, tail) = (&pattern[..at], &pattern[at + 1..]);
            name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        }
        None => name == pattern,
    }
}

fn walk(folder: &str, pattern: &str, out: &mut Vec<String>) {
    for (name, folder_too) in listing(folder) {
        let whole = join(folder, &name);
        if fits(&name, pattern) {
            out.push(whole.clone());
        }
        if folder_too {
            walk(&whole, pattern, out);
        }
    }
}

/// `sorted(Path(folder).glob('**/' + pattern))`, the paths under `folder` whose name fits the pattern, sorted by part.
pub fn glob_under(folder: &str, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    walk(&normal(folder), pattern, &mut out);
    sort_paths(&mut out);
    out
}

/// `sorted(Path(folder).glob(pattern))`, in the folder alone.
pub fn glob_in(folder: &str, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (name, _) in listing(folder) {
        if fits(&name, pattern) {
            out.push(join(folder, &name));
        }
    }
    sort_paths(&mut out);
    out
}

/// `Path(path).read_text()`: UTF-8, with `\r\n` and `\r` read as `\n`.
pub fn read_text(path: &str) -> Result<String, String> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(pyjson::text::universal(&text)),
            Err(_) => Err(format!("UnicodeDecodeError: {} is not UTF-8", path)),
        },
        Err(_) => Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", path)),
    }
}

/// `Path(path).write_text(text)`.
pub fn write_text(path: &str, text: &str) -> Result<(), String> {
    match std::fs::write(path, text.as_bytes()) {
        Ok(()) => Ok(()),
        Err(_) => Err(format!("{} can't be written", path)),
    }
}

/// `Path(path).mkdir(parents=True, exist_ok=True)`.
pub fn make_folder(path: &str) -> Result<(), String> {
    if std::fs::create_dir_all(path).is_err() || !is_dir(path) {
        return Err(format!("FileExistsError: [Errno 17] File exists: '{}'", path));
    }
    Ok(())
}

/// `shutil.copyfile(a, b)`: the bytes.
pub fn copy_file(from: &str, to: &str) -> Result<(), String> {
    match std::fs::read(from) {
        Ok(bytes) => match std::fs::write(to, &bytes) {
            Ok(()) => Ok(()),
            Err(_) => Err(format!("{} can't be written", to)),
        },
        Err(_) => Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", from)),
    }
}

/// `shutil.copytree(from, to)`: every file and folder under `from`, the files' bytes.
pub fn copy_tree(from: &str, to: &str) -> Result<(), String> {
    make_folder(to)?;
    for (name, folder) in listing(from) {
        let (a, b) = (join(from, &name), join(to, &name));
        if folder {
            copy_tree(&a, &b)?;
        } else {
            copy_file(&a, &b)?;
        }
    }
    Ok(())
}

/// `shutil.rmtree(path, ignore_errors=True)`.
pub fn remove_tree(path: &str) {
    let _ = std::fs::remove_dir_all(path);
}

/// One output of a program as `subprocess.run(..., text=True)` gives it: UTF-8, with universal newlines.
pub fn decoded(bytes: &[u8]) -> Result<String, String> {
    match String::from_utf8(bytes.to_vec()) {
        Ok(text) => Ok(pyjson::text::universal(&text)),
        Err(_) => Err(String::from("UnicodeDecodeError: 'utf-8' codec can't decode the program's output")),
    }
}

/// `(done.stdout + done.stderr).strip()`.
pub fn said(stdout: &[u8], stderr: &[u8]) -> Result<String, String> {
    let mut all = decoded(stdout)?;
    all.push_str(&decoded(stderr)?);
    Ok(String::from(pyjson::strip(&all)))
}

/// `text[-count:]`: the last `count` characters.
pub fn last_chars(text: &str, count: usize) -> String {
    let all: Vec<char> = text.chars().collect();
    let from = if all.len() > count { all.len() - count } else { 0 };
    let mut out = String::new();
    for c in &all[from..] {
        out.push(*c);
    }
    out
}

/// `shutil.which(name)`: the first file of that name on `PATH` that may be run.
pub fn which(name: &str) -> Option<String> {
    if name.contains('/') {
        return if runnable(name) { Some(String::from(name)) } else { None };
    }
    let path = match std::env::var("PATH") {
        Ok(path) => path,
        Err(_) => return None,
    };
    for folder in path.split(':') {
        let whole = if folder.is_empty() {
            String::from(name)
        } else if folder.ends_with('/') {
            format!("{}{}", folder, name)
        } else {
            format!("{}/{}", folder, name)
        };
        if runnable(&whole) {
            return Some(whole);
        }
    }
    None
}

fn runnable(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        // Python asks `os.access(path, X_OK)`; this reads the mode's three execute bits, which agree for the user's
        // own files and for files that every user may run.
        Ok(found) => !found.is_dir() && found.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}
