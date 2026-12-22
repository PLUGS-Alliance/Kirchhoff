//! firmware/build.py in Rattle: builds the firmware for the chip from the proved control code and the device file.
//!
//! It copies the firmware's sources, writes the control code without its contracts beside them, has the twin write
//! `settings.rs` from the device file composed with the specification, builds Rust's core for the chip once for each
//! version of rustc, and links the program with rustc. It writes `firmware.bin`, `symbols.json` and `release.json`, as
//! build.py does, byte for byte. The twin and rustc are started through //run; the facts are firmware/build.json's.
//! What it works out without a file or a program is //firmware_build/core's.

use firmware_build_core as core;
use pyjson::Value;
use pypath::{join, resolve};

/// firmware/build.json.
pub struct Facts {
    pub target: String,
    pub flash: u32,
    pub control: Vec<String>,
    pub control_ending: String,
    pub source: String,
    pub control_folder: String,
    pub device: String,
    pub level: String,
    pub cache: String,
    pub link: String,
    pub main: String,
    pub settings: String,
    pub settings_station: String,
    pub image_end: String,
    pub library_edition: String,
    pub library_level: String,
    pub builtins: String,
    pub builtins_units: String,
    pub features: Vec<String>,
    pub cfg: Vec<String>,
    pub edition: String,
    pub software: Value,
    /// The record that `release` compares a build with unless it is given another: `release.record`.
    pub record: String,
}

fn text(value: &Value, key: &str) -> Result<String, String> {
    match value.get(key).and_then(|v| v.as_text()) {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("the program's build file has no text `{}`", key)),
    }
}

fn texts(value: &Value, key: &str) -> Result<Vec<String>, String> {
    let Some(list) = value.get(key).and_then(|v| v.items()) else {
        return Err(format!("the program's build file has no list `{}`", key));
    };
    let mut out = Vec::new();
    for one in list {
        match one.as_text() {
            Some(found) => out.push(String::from(found)),
            None => return Err(format!("the program's build file: `{}` holds a value that is not a text", key)),
        }
    }
    Ok(out)
}

/// The build of the program that a design's class names (`program.build` in its class file), or the pinned class's for
/// `None`. A class with no program is refused by its name.
pub fn facts(root: &str, design: Option<&str>) -> Result<Facts, String> {
    let class = classes::open(root, design)?;
    let place = class.need("program.build")?;
    read(root, &place)
}

/// Reads a build file under the repository's root, such as firmware/build.json.
fn read(root: &str, place: &str) -> Result<Facts, String> {
    let path = join(root, place);
    let read = pypath::read_text(&path)?;
    let value = match pyjson::loads(&read) {
        Ok(value) => value,
        Err(why) => return Err(format!("{}: {}", place, why.text())),
    };
    let flash = match value.get("flash") {
        Some(Value::Int(digits)) => match digits.parse::<u32>() {
            Ok(n) => n,
            Err(_) => return Err(format!("{}'s `flash` is not an address", place)),
        },
        _ => return Err(format!("{} has no whole number `flash`", place)),
    };
    let Some(defaults) = value.get("defaults") else {
        return Err(format!("{} has no `defaults`", place));
    };
    let Some(library) = value.get("library") else {
        return Err(format!("{} has no `library`", place));
    };
    let Some(software) = value.get("software") else {
        return Err(format!("{} has no `software`", place));
    };
    let Some(release) = value.get("release") else {
        return Err(format!("{} has no `release`", place));
    };
    Ok(Facts {
        target: text(&value, "target")?,
        flash,
        control: texts(&value, "control")?,
        control_ending: text(&value, "control_ending")?,
        source: join(root, &text(defaults, "source")?),
        control_folder: join(root, &text(defaults, "control")?),
        device: join(root, &text(defaults, "device")?),
        level: text(defaults, "level")?,
        cache: join(root, &text(defaults, "cache")?),
        link: join(root, &text(&value, "link")?),
        main: text(&value, "main")?,
        settings: text(&value, "settings")?,
        settings_station: text(&value, "settings_station")?,
        image_end: text(&value, "image_end")?,
        library_edition: text(library, "edition")?,
        library_level: text(library, "level")?,
        builtins: text(library, "builtins")?,
        builtins_units: text(library, "builtins_units")?,
        features: texts(library, "features")?,
        cfg: texts(library, "cfg")?,
        edition: text(&value, "edition")?,
        software: software.clone(),
        record: join(root, &text(release, "record")?),
    })
}

/// What one build is asked: build.py's command line, with its defaults filled in.
#[derive(Clone)]
pub struct Asked {
    pub twin: String,
    pub out: String,
    pub source: String,
    pub control: String,
    pub device: String,
    pub level: String,
    pub settings: Vec<(String, String)>,
    pub cache: String,
}

impl Asked {
    /// The build of `twin` into `out` with every default.
    pub fn new(facts: &Facts, twin: &str, out: &str) -> Asked {
        Asked {
            twin: String::from(twin),
            out: String::from(out),
            source: facts.source.clone(),
            control: facts.control_folder.clone(),
            device: facts.device.clone(),
            level: facts.level.clone(),
            settings: Vec::new(),
            cache: facts.cache.clone(),
        }
    }
}

/// A program's run that must succeed: its standard output, or build.py's message (the command's first 200
/// characters, then the last 4000 of what it said on standard error). `shown` is the command as the message names
/// it; `program` and `arguments` are what is started.
fn must(program: &str, arguments: &[String], shown: &[String]) -> Result<String, String> {
    let words: Vec<&str> = arguments.iter().map(|w| w.as_str()).collect();
    let done = match run::run(program, &words, None, None) {
        Ok(done) => done,
        Err(why) => return Err(format!("[Errno 2] No such file or directory: '{}' ({})", program, why)),
    };
    if !done.succeeded() {
        let command = shown.join(" ");
        let first: String = command.chars().take(200).collect();
        let stderr = pypath::decoded(&done.stderr)?;
        return Err(format!("{}\n{}", first, pypath::last_chars(&stderr, 4000)));
    }
    pypath::decoded(&done.stdout)
}

fn s(text: &str) -> String {
    String::from(text)
}

/// Rust's core and its helper routines for the chip, built once for each version of Rust into `folder`. Returns the
/// linker's path.
fn library(facts: &Facts, rustc: &str, host: &str, folder: &str) -> Result<String, String> {
    let root = pyjson::strip(&must(rustc, &[s("--print"), s("sysroot")], &[s(rustc), s("--print"), s("sysroot")])?).to_string();
    let root = pypath::normal(&root);
    let source = join(&root, "lib/rustlib/src/rust/library");
    if !pypath::is_dir(&source) {
        return Err(s("Rust is here without its source. `rustup component add rust-src` adds it."));
    }
    let place = join(&join(&join(folder, "lib/rustlib"), &facts.target), "lib");
    if !pypath::exists(&join(&place, "done")) {
        pypath::remove_tree(folder);
        pypath::make_folder(&place)?;
        let helpers = join(&source, &facts.builtins);
        let common = vec![
            s(rustc), s("--edition"), facts.library_edition.clone(), s("--crate-type"), s("rlib"), s("--target"), facts.target.clone(),
            s("-C"), format!("opt-level={}", facts.library_level), s("-C"), s("panic=abort"), s("-A"), s("warnings"), s("--out-dir"), place.clone(),
        ];
        // //run gives a child this program's own environment; `env` adds the two variables that build.py adds.
        let variables = vec![s("RUSTC_BOOTSTRAP=1"), format!("CARGO_MANIFEST_DIR={}", helpers)];
        let mut core_command = common.clone();
        core_command.extend([s("--crate-name"), s("core"), join(&source, "core/src/lib.rs")]);
        let mut started = variables.clone();
        started.extend(core_command.iter().cloned());
        must("env", &started, &core_command)?;
        let mut builtins = common.clone();
        builtins.extend([s("-C"), format!("codegen-units={}", facts.builtins_units), s("--crate-name"), s("compiler_builtins")]);
        for name in &facts.features {
            builtins.push(s("--cfg"));
            builtins.push(format!("feature=\"{}\"", name));
        }
        for one in &facts.cfg {
            builtins.push(s("--cfg"));
            builtins.push(one.clone());
        }
        builtins.extend([s("--sysroot"), s(folder), join(&helpers, "src/lib.rs")]);
        let mut started = variables.clone();
        started.extend(builtins.iter().cloned());
        must("env", &started, &builtins)?;
        pypath::write_text(&join(&place, "done"), "")?;
    }
    Ok(join(&join(&join(&root, "lib/rustlib"), host), "bin/rust-lld"))
}

/// The design composed with the specification, written to `out` under its own name, as `spec.composed_path` writes
/// it; a design that holds rules already is used as it is.
pub fn composed(spec: &spec_core::Spec, design: &str, out: &str) -> Result<String, String> {
    let read = pypath::read_text(design)?;
    let value = match pyjson::loads(&read) {
        Ok(value) => value,
        Err(why) => return Err(format!("json.decoder.JSONDecodeError: {}", why.text())),
    };
    if value.get("rules").is_some() {
        return Ok(pypath::normal(design));
    }
    let path = join(out, &pypath::name(design));
    if resolve(&path)? == resolve(design)? {
        return Err(format!("composing {} would write over it", pypath::normal(design)));
    }
    match spec_pinned::compose_file(spec, design, &path, None) {
        Ok(written) => Ok(written),
        Err(why) => Err(why.0),
    }
}

/// Builds the firmware as build.py does. `Ok` is the line build.py prints; `Err` its message where it stops.
pub fn build(facts: &Facts, spec: &spec_core::Spec, asked: &Asked) -> Result<String, String> {
    let out = resolve(&asked.out)?;
    let work = join(&out, "source");
    pypath::remove_tree(&work);
    pypath::make_folder(&work)?;
    for file in pypath::glob_in(&asked.source, "*.rs") {
        pypath::copy_file(&file, &join(&work, &pypath::name(&file)))?;
    }
    for name in &facts.control {
        let read = pypath::read_text(&join(&asked.control, &format!("{}{}", name, facts.control_ending)))?;
        pypath::write_text(&join(&work, &format!("{}.rs", name)), &core::leave_out_contracts(&read)?)?;
    }
    // The twin reads the limits from the file it is given, so it gets the design with the specification's rules.
    let device = composed(spec, &asked.device, &out)?;
    let twin = resolve(&asked.twin)?;
    let settings_words = vec![device.clone(), facts.settings_station.clone(), work.clone()];
    let mut shown = vec![twin.clone()];
    shown.extend(settings_words.iter().cloned());
    must(&twin, &settings_words, &shown)?;

    let settings = join(&work, &facts.settings);
    for (old, new) in &asked.settings {
        let text = pypath::read_text(&settings)?;
        if text.matches(old.as_str()).count() != 1 {
            return Err(format!("{} does not hold this once: {}", facts.settings, old));
        }
        pypath::write_text(&settings, &text.replacen(old.as_str(), new.as_str(), 1))?;
    }

    let Some(rustc) = pypath::which("rustc") else {
        return Err(s("there is no rustc on the path"));
    };
    let about = must(&rustc, &[s("-vV")], &[rustc.clone(), s("-vV")])?;
    let (host, version) = core::host_and_version(&about)?;
    let cache = join(&resolve(&asked.cache)?, &version);
    let linker = library(facts, &rustc, &host, &cache)?;
    let elf = join(&out, "firmware.elf");
    let words = vec![
        s("--edition"), facts.edition.clone(), s("--crate-name"), s("firmware"), s("--target"), facts.target.clone(),
        s("-C"), format!("opt-level={}", asked.level), s("-C"), s("panic=abort"), s("-C"), s("codegen-units=1"),
        s("-C"), format!("linker={}", linker), s("-C"), format!("link-arg=-T{}", facts.link), s("--sysroot"), cache.clone(),
        s("-A"), s("dead_code"), join(&work, &facts.main), s("-o"), elf.clone(),
    ];
    let mut shown = vec![rustc.clone()];
    shown.extend(words.iter().cloned());
    must(&rustc, &words, &shown)?;

    let data = match std::fs::read(elf.as_str()) {
        Ok(data) => data,
        Err(_) => return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", elf)),
    };
    let (image, names) = core::read_elf(&data, facts.flash)?;
    let mut end = None;
    for (name, (at, _)) in &names {
        if name.as_str() == facts.image_end.as_str() {
            end = Some(*at);
        }
    }
    let Some(end) = end else {
        return Err(format!("KeyError: '{}'", facts.image_end));
    };
    if end < facts.flash {
        return Err(s("the image does not end where the linker says"));
    }
    let image = core::sealed_image(image, (end - facts.flash) as usize)?;
    if std::fs::write(join(&out, "firmware.bin").as_str(), &image).is_err() {
        return Err(format!("{} can't be written", join(&out, "firmware.bin")));
    }
    pypath::write_text(&join(&out, "symbols.json"), &core::symbols_text(&names))?;
    let mut sources = Vec::new();
    for file in pypath::glob_in(&work, "*.rs") {
        let bytes = match std::fs::read(file.as_str()) {
            Ok(bytes) => bytes,
            Err(_) => return Err(format!("{} can't be read", file)),
        };
        sources.push((pypath::name(&file), sha256::hex(&bytes)));
    }
    let device_name = match pyjson::loads(&pypath::read_text(&asked.device)?) {
        Ok(value) => match value.get("name") {
            Some(name) => name.clone(),
            None => return Err(s("KeyError: 'name'")),
        },
        Err(why) => return Err(format!("json.decoder.JSONDecodeError: {}", why.text())),
    };
    let release = core::Release {
        device: device_name,
        sha256: sha256::hex(&image),
        bytes: image.len(),
        version: version.clone(),
        level: asked.level.clone(),
        sources,
        software: facts.software.clone(),
    };
    pypath::write_text(&join(&out, "release.json"), &core::release_text(&release))?;
    Ok(core::said(image.len(), &version, &asked.level))
}
