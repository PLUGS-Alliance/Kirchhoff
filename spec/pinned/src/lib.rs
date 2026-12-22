//! The first adapter of the specification port: PLUGS's class files at a pinned commit, read through `git`, and our
//! reading of them as figures in `requirements/limits/CLASS.json`.
//!
//! This is where the files are read and `git` is started. It decides nothing: each check is the core's
//! (`spec_core`). A later adapter, such as a `limits` block in PLUGS's own class file, would replace this crate and
//! hand the core the same facts.

use json::Json;
use spec_core::{Refused, Spec};

fn refused<T>(why: String) -> Result<T, Refused> {
    Err(Refused(why))
}

/// Where the pin is, under the root.
pub const PIN: &str = classes::PIN;

/// Where the pin of a class is, under the root, when it is not the class that `PIN` names.
pub fn class_pin_path(class: &str) -> String {
    format!("requirements/specifications/{}.json", class)
}

/// The pin to read for a class: `PIN` for no class and for the class it names, else the class's own. A class with no
/// pin is refused, never graded against another's.
pub fn pin_path(root: &str, class: Option<&str>) -> Result<String, Refused> {
    let asked = match class {
        Some(asked) if !asked.is_empty() => asked,
        _ => return Ok(String::from(PIN)),
    };
    let pinned = spec_core::class_of(&spec_core::read_json(&read(&join(root, PIN), PIN)?, PIN)?)?;
    if asked == pinned {
        return Ok(String::from(PIN));
    }
    let own = class_pin_path(asked);
    if asked.contains('/') || !exists(&join(root, &own)) {
        return refused(format!("no pin for the {} class: {} names the {} class, and there is no {}", asked, PIN, pinned, own));
    }
    Ok(own)
}

/// The class that the design file at `path` says it belongs to, if it can be read and says one.
pub fn class_of_design(path: &str) -> Option<String> {
    match std::fs::read(path) {
        Ok(bytes) => match spec_core::read_json(&bytes, path) {
            Ok(design) => spec_core::declared_class(&design),
            Err(_) => None,
        },
        Err(_) => None,
    }
}

/// The specification of the class that the design file at `design` names, or the pinned one if it names none.
pub fn load_for(root: &str, design: &str, strict: bool) -> Result<Spec, Refused> {
    match class_of_design(design) {
        Some(class) => load(root, Some(class.as_str()), strict),
        None => load(root, None, strict),
    }
}

/// Where our reading of a class as figures is, under the root: `requirements/limits/CLASS.json`. Every reader asks the
/// port for it (the engine's disk adapter, the stages' stamp).
pub fn limits_path(class: &str) -> String {
    format!("requirements/limits/{}.json", class)
}

fn exists(path: &str) -> bool {
    std::fs::metadata(path).is_ok()
}

/// The folder that holds `path`, as `pathlib`'s `parent` gives it.
fn parent(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => String::from("/"),
        Some(at) => String::from(&trimmed[..at]),
        None => String::from("."),
    }
}

fn join(folder: &str, name: &str) -> String {
    if folder.ends_with('/') { format!("{}{}", folder, name) } else { format!("{}/{}", folder, name) }
}

fn variable(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

/// The root of Kirchhoff's repository: `$KIRCHHOFF_ROOT`; or, under `bazel run`, the workspace; or the nearest folder
/// at or above the working folder that holds the pin.
pub fn root() -> Result<String, Refused> {
    if let Some(named) = variable("KIRCHHOFF_ROOT") {
        return Ok(named);
    }
    if let Some(workspace) = variable("BUILD_WORKSPACE_DIRECTORY") {
        return Ok(workspace);
    }
    let Ok(here) = std::env::current_dir() else {
        return refused(String::from("the working folder can't be read"));
    };
    let Some(here) = here.to_str() else {
        return refused(String::from("the working folder's name is not UTF-8"));
    };
    let mut place = String::from(here);
    loop {
        if exists(&join(&place, PIN)) {
            return Ok(place);
        }
        let up = parent(&place);
        if up == place {
            return refused(format!(
                "no {} here or above, so this is not in Kirchhoff's repository. Set KIRCHHOFF_ROOT.",
                PIN
            ));
        }
        place = up;
    }
}

/// Where PLUGS's repository is: `$PLUGS_REPOSITORY`, or a folder named `plugs` beside the root or beside its parent.
pub fn plugs_repository(root: &str) -> Option<String> {
    let mut places = Vec::new();
    if let Some(named) = variable("PLUGS_REPOSITORY") {
        places.push(python_path(&named));
    }
    places.push(join(&parent(root), "plugs"));
    places.push(join(&parent(&parent(root)), "plugs"));
    for place in places {
        if exists(&join(&place, ".git")) {
            return Some(place);
        }
    }
    None
}

fn read(path: &str, named: &str) -> Result<Vec<u8>, Refused> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(_) => refused(format!("{} can't be read", named)),
    }
}

/// The pinned specification of a class, checked. With `strict` false, a run goes on without PLUGS's repository and
/// says so in what it writes; a file that is there and differs is refused either way.
pub fn load(root: &str, class: Option<&str>, strict: bool) -> Result<Spec, Refused> {
    let pin_name = pin_path(root, class)?;
    let pin = spec_core::read_json(&read(&join(root, &pin_name), &pin_name)?, &pin_name)?;
    let pinned_class = spec_core::class_of(&pin)?;
    if let Some(asked) = class {
        if !asked.is_empty() && asked != pinned_class {
            return refused(format!("{} names the {} class, not {}", pin_name, pinned_class, asked));
        }
    }
    let named = limits_path(&pinned_class);
    let path = join(root, &named);
    if !exists(&path) {
        return refused(format!("no limits file for the {} class at {}", pinned_class, named));
    }
    let limits_bytes = read(&path, &named)?;
    let limits = spec_core::read_json(&limits_bytes, &named)?;
    spec_core::limits_agree(&pin, &limits, &named)?;

    let (files, checked) = match plugs_repository(root) {
        None => {
            if strict {
                return refused(String::from(
                    "PLUGS's repository is not here, so the pinned specification can't be checked. Set PLUGS_REPOSITORY.",
                ));
            }
            (Vec::new(), String::from(spec_core::NOT_CHECKED))
        }
        Some(repository) => {
            let mut files = Vec::new();
            for (file, want) in spec_core::pinned(&pin)? {
                let bytes = show(&repository, &spec_core::commit(&pin), &file)?;
                spec_core::verify(&pin, &file, &want, &bytes)?;
                files.push((file, bytes));
            }
            let checked = spec_core::checked_line(&pin, files.len());
            (files, checked)
        }
    };
    let mut spec = Spec::new(pin, &limits_bytes, &named, files, checked)?;
    // The rig that the class's devices are tested on, and the program that they run. A class with no file yet names neither,
    // and a station that needs one refuses the device.
    if let Ok(class) = classes::Class::read(root, &pinned_class) {
        if let Some(rig) = class.get("rig") {
            spec.carried.push((String::from("rig"), rig.clone()));
        }
        if let Some(said) = class.get("program") {
            // Most of the program's nets stand in the files that the gates read.
            let file = |key: &str| -> Result<Option<Json>, Refused> {
                match class.need(key) {
                    Ok(path) => Ok(Some(spec_core::read_json(&read(&join(root, &path), &path)?, &path)?)),
                    Err(_) => Ok(None),
                }
            };
            let (board, family) = (file("files.board")?, file("files.family")?);
            spec.carried.push((String::from("program"), spec_core::program::program(said, board.as_ref(), family.as_ref())?));
        }
    }
    Ok(spec)
}

/// One file as it was at a commit, by `git show COMMIT:PATH`.
fn show(repository: &str, commit: &str, file: &str) -> Result<Vec<u8>, Refused> {
    let at = format!("{}:{}", commit, file);
    let done = match run::run("git", &["-C", repository, "show", &at], None, None) {
        Ok(done) => done,
        Err(why) => return refused(format!("git could not be started to read {}: {}", file, why)),
    };
    if !done.succeeded() {
        let said = match String::from_utf8(done.stderr.clone()) {
            Ok(text) => text,
            Err(_) => String::from("(an answer that is not UTF-8)"),
        };
        return refused(format!(
            "{} is not at {} in {}: {}",
            file,
            commit,
            repository,
            spec_core::python::first_chars(&said, 200)
        ));
    }
    Ok(done.stdout)
}

/// Writes the design composed with the specification to `out`, as JSON with two spaces of indent and a newline at
/// the end, and returns `out` as Python's `pathlib` writes it.
pub fn compose_file(spec: &Spec, design_path: &str, out_path: &str, profile: Option<&str>) -> Result<String, Refused> {
    let design = spec_core::read_json(&read(design_path, design_path)?, design_path)?;
    let composed: Json = spec.compose(&design, profile)?;
    let folder = parent(out_path);
    if std::fs::create_dir_all(&folder).is_err() {
        return refused(format!("the folder {} can't be made", folder));
    }
    let mut text = spec_core::python::dumps(&composed);
    text.push('\n');
    if std::fs::write(out_path, text.as_bytes()).is_err() {
        return refused(format!("{} can't be written", out_path));
    }
    Ok(python_path(out_path))
}

/// A path as `pathlib` writes it: no empty or `.` parts, no `/` at the end, `.` for nothing.
pub fn python_path(path: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_written_as_pathlib_writes_them() {
        assert!(python_path("out/x.json") == "out/x.json");
        assert!(python_path("./out//x.json") == "out/x.json");
        assert!(python_path("out/./x.json/") == "out/x.json");
        assert!(python_path("/tmp/x") == "/tmp/x");
        assert!(python_path("//tmp/x") == "//tmp/x");
        assert!(python_path("///tmp/x") == "/tmp/x");
        assert!(python_path("") == ".");
    }

    #[test]
    fn parents_are_found() {
        assert!(parent("/a/b/c") == "/a/b");
        assert!(parent("/a") == "/");
        assert!(parent("x.json") == ".");
        assert!(parent("a/b/") == "a");
    }
}
