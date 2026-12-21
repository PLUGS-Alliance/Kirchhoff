//! The adapters of tests/control.py and tests/planted.py: what they do to files and folders, as Python's `shutil`,
//! `os` and `tempfile` do it, and how they start a program. What they decide is //planted/core's.

use pypath::join;

/// A path as the kernel takes it: its bytes and a zero.
fn c_path(path: &str) -> Vec<u8> {
    let mut out = path.as_bytes().to_vec();
    out.push(0);
    out
}

/// `os.path.realpath(path)` and `Path(path).resolve()`: //pypath's `resolve`, with the one leading slash that Python
/// gives an absolute path. //pypath's `join` of `/` and a name keeps two slashes, as `os.path.normpath` of `//name`
/// does, so its `resolve` begins `//`; this does not change //pypath, which other crates read.
pub fn real(path: &str) -> Result<String, String> {
    let found = pypath::resolve(path)?;
    if found.starts_with("//") && !found.starts_with("///") {
        return Ok(String::from(&found[1..]));
    }
    Ok(found)
}

/// `os.symlink(target, link)`.
pub fn symlink(target: &str, link: &str) -> Result<(), String> {
    if std::os::linux::symlink(&c_path(target), &c_path(link)) < 0 {
        return Err(format!("FileExistsError: [Errno 17] File exists: '{}' -> '{}'", target, link));
    }
    Ok(())
}

/// `os.chmod(path, mode)`.
pub fn chmod(path: &str, mode: u32) -> Result<(), String> {
    if std::os::linux::chmod(&c_path(path), mode) < 0 {
        return Err(format!("PermissionError: the mode of {} can't be set", path));
    }
    Ok(())
}

/// The mode bits of a path, with links followed.
pub fn mode_of(path: &str) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(found) => Some(found.permissions().mode() & 0o7777),
        Err(_) => None,
    }
}

/// Whether a link stands at `path`, whether or not it leads anywhere.
pub fn is_link(path: &str) -> bool {
    std::fs::read_link(path).is_ok()
}

/// Whether `name` fits a pattern of `fnmatch`: `*` any run, `?` any one character, `[...]` and `[!...]` a set.
pub fn fits(name: &str, pattern: &str) -> bool {
    let n: Vec<char> = name.chars().collect();
    let p: Vec<char> = pattern.chars().collect();
    fits_at(&n, 0, &p, 0)
}

/// A set at `p[at]` (just after `[`): whether `c` is in it, and where the set ends; `None` if it never closes, and
/// then the `[` is a plain character.
fn in_set(p: &[char], at: usize, c: char) -> Option<(bool, usize)> {
    let mut k = at;
    let negated = k < p.len() && p[k] == '!';
    if negated {
        k += 1;
    }
    let first = k;
    let mut found = false;
    while k < p.len() && (p[k] != ']' || k == first) {
        if k + 2 < p.len() && p[k + 1] == '-' && p[k + 2] != ']' {
            if p[k] <= c && c <= p[k + 2] {
                found = true;
            }
            k += 3;
        } else {
            if p[k] == c {
                found = true;
            }
            k += 1;
        }
    }
    if k >= p.len() {
        return None;
    }
    Some((found != negated, k + 1))
}

fn fits_at(n: &[char], i: usize, p: &[char], j: usize) -> bool {
    if j == p.len() {
        return i == n.len();
    }
    match p[j] {
        '*' => {
            let mut k = i;
            while k <= n.len() {
                if fits_at(n, k, p, j + 1) {
                    return true;
                }
                k += 1;
            }
            false
        }
        '?' => i < n.len() && fits_at(n, i + 1, p, j + 1),
        '[' => {
            if i >= n.len() {
                return false;
            }
            match in_set(p, j + 1, n[i]) {
                Some((true, next)) => fits_at(n, i + 1, p, next),
                Some((false, _)) => false,
                None => n[i] == '[' && fits_at(n, i + 1, p, j + 1),
            }
        }
        c => i < n.len() && n[i] == c && fits_at(n, i + 1, p, j + 1),
    }
}

/// `shutil.copytree(from, to, ignore=shutil.ignore_patterns(*leave_out))`: every file and folder under `from` whose
/// name fits none of the patterns, at every depth, with links followed, and each file's and folder's mode. A folder
/// that is there already is an error, as it is to `copytree`.
pub fn copy_tree(from: &str, to: &str, leave_out: &[String]) -> Result<(), String> {
    if pypath::exists(to) || is_link(to) {
        return Err(format!("FileExistsError: [Errno 17] File exists: '{}'", to));
    }
    copy_into(from, to, leave_out)
}

fn copy_into(from: &str, to: &str, leave_out: &[String]) -> Result<(), String> {
    if std::fs::create_dir_all(to).is_err() {
        return Err(format!("{} can't be made", to));
    }
    for (name, folder) in pypath::listing(from) {
        let mut left = false;
        for pattern in leave_out {
            if fits(&name, pattern) {
                left = true;
            }
        }
        if left {
            continue;
        }
        let (a, b) = (join(from, &name), join(to, &name));
        if folder {
            copy_into(&a, &b, leave_out)?;
        } else {
            copy_file(&a, &b)?;
        }
    }
    if let Some(mode) = mode_of(from) {
        chmod(to, mode)?;
    }
    Ok(())
}

/// `shutil.copy2(from, to)` without the times: the bytes, and the mode.
pub fn copy_file(from: &str, to: &str) -> Result<(), String> {
    pypath::copy_file(from, to)?;
    if let Some(mode) = mode_of(from) {
        chmod(to, mode)?;
    }
    Ok(())
}

/// `tempfile.mkdtemp()`: a new folder, only the user's, in `$TMPDIR` or `/tmp`, named `tmp` and eight characters.
pub fn temporary_folder() -> Result<String, String> {
    let letters = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let base = match std::env::temp_dir().to_str() {
        Some(base) => String::from(base),
        None => String::from("/tmp"),
    };
    let mut tries = 0;
    while tries < 100 {
        let mut bytes = [0u8; 8];
        if std::os::linux::getrandom(&mut bytes, 0) != 8 {
            return Err(String::from("no random bytes for a temporary folder's name"));
        }
        let mut name = String::from("tmp");
        for byte in bytes {
            name.push(letters[byte as usize % letters.len()] as char);
        }
        let path = join(&base, &name);
        if std::fs::create_dir(path.as_str()).is_ok() {
            chmod(&path, 0o700)?;
            return Ok(path);
        }
        tries += 1;
    }
    Err(String::from("FileExistsError: no usable temporary folder name found"))
}

/// `tempfile.TemporaryDirectory`'s clean-up: the folder and all in it, with each folder under it made writable
/// first, and links removed, never followed.
pub fn remove_temporary(path: &str) {
    open_up(path);
    let _ = std::fs::remove_dir_all(path);
}

fn open_up(path: &str) {
    let Ok(found) = std::fs::symlink_metadata(path) else {
        return;
    };
    if found.is_symlink() || !found.is_dir() {
        return;
    }
    let _ = chmod(path, 0o700);
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries {
            let Ok(entry) = entry else {
                continue;
            };
            let name = entry.file_name();
            if let Some(name) = name.to_str() {
                open_up(&join(path, name));
            }
        }
    }
}

/// What a program left: whether it exited with 0, and both its outputs as text mode reads them.
pub struct Done {
    pub passed: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Starts a program through //run, in `folder` or here, and waits for it.
pub fn start(program: &str, words: &[String], folder: Option<&str>) -> Result<Done, String> {
    let started: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let done = match run::run(program, &started, folder, None) {
        Ok(done) => done,
        Err(why) => return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}' ({})", program, why)),
    };
    Ok(Done { passed: done.succeeded(), stdout: pypath::decoded(&done.stdout)?, stderr: pypath::decoded(&done.stderr)? })
}

/// Reads a JSON file.
pub fn json_file(path: &str) -> Result<pyjson::Value, String> {
    match pyjson::loads(&pypath::read_text(path)?) {
        Ok(value) => Ok(value),
        Err(why) => Err(format!("json.decoder.JSONDecodeError: {}: {}", path, why.text())),
    }
}

/// Stops the program with Python's exit for an error: the message on standard error, and 1.
pub fn stop(why: &str) -> ! {
    eprintln!("{}", why);
    std::process::exit(1)
}
