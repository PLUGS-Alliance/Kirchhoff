//! The only code in this crate that touches the disk. Nothing here is proved: each function says only whether it
//! worked.

use std::fs;
use std::io::{self, Write};

/// The whole file, or an empty one if it isn't there. None if it is there and can't be read.
pub fn read(path: &str) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(fault) => {
            if fault.kind() == io::ErrorKind::NotFound {
                Some(String::new())
            } else {
                None
            }
        }
    }
}

/// Appends a line to the file, and waits until the disk holds it.
pub fn append(path: &str, line: &str) -> bool {
    let mut file = match fs::OpenOptions::new().create(true).append(true).open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };
    file.write_all(line.as_bytes()).is_ok() && file.sync_all().is_ok()
}

/// Writes each file, in order: to disk, or, if not `on_disk`, only by its path in `written`. Each one written is added
/// to `written`. The first that can't be written is named, and those after it aren't tried.
pub fn write_all(written: &mut Vec<String>, on_disk: bool, files: Vec<(String, String)>) -> Result<(), String> {
    for (path, contents) in files {
        if on_disk && fs::write(&path, contents).is_err() {
            return Err(path);
        }
        written.push(path);
    }
    Ok(())
}
