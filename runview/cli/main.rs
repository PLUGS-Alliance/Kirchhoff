//! `runview_cli RUN_FOLDER [--check] [--commit TEXT]`: one run's result page.
//!
//! Reads RUN_FOLDER/request.json, the files it names (paths from the repository's root), runview/runview.json and the
//! page's own files; writes RUN_FOLDER/result.json and RUN_FOLDER/result.html. With `--check` it writes nothing and
//! exits with 1 if either file is not what the inputs make now. The root is `$KIRCHHOFF_ROOT`, or the folder at or
//! above the working folder that holds `runview/runview.json`.
//!
//! This is the adapter: it reads files through the standard library, which calls the C library, so no proof covers
//! it. The decisions are the core's (src/), and the page's guard is page_safe's, proved.

use pyjson::Value;
use runview::util::{at, items, text};
use runview::Input;

fn fail(what: &str) -> ! {
    eprintln!("runview: {}", what);
    std::process::exit(2);
}

fn here() -> String {
    match std::env::var("BUILD_WORKING_DIRECTORY") {
        Ok(d) if !d.is_empty() => d,
        _ => match std::env::current_dir() {
            Ok(d) => match d.to_str() {
                Some(s) => String::from(s),
                None => String::from("."),
            },
            Err(_) => String::from("."),
        },
    }
}

fn root() -> String {
    if let Ok(r) = std::env::var("KIRCHHOFF_ROOT") {
        if !r.is_empty() {
            return r;
        }
    }
    let mut dir = here();
    loop {
        if std::fs::metadata(&format!("{}/runview/runview.json", dir)).is_ok() {
            return dir;
        }
        match dir.rfind('/') {
            Some(0) | None => fail("no runview/runview.json at or above this folder; set KIRCHHOFF_ROOT"),
            Some(i) => dir = String::from(&dir[..i]),
        }
    }
}

fn absolute(path: &str) -> String {
    if path.starts_with('/') {
        String::from(path)
    } else {
        format!("{}/{}", here(), path)
    }
}

fn read(root: &str, path: &str) -> Result<Vec<u8>, String> {
    let full = if path.starts_with('/') { String::from(path) } else { format!("{}/{}", root, path) };
    match std::fs::read(&full) {
        Ok(b) => Ok(b),
        Err(e) => Err(format!("couldn't read {}: {}", path, e)),
    }
}

fn input(root: &str, role: &str, path: &str) -> Result<Input, String> {
    let bytes = read(root, path)?;
    let sum = sha256::hex(&bytes);
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Input { role: String::from(role), path: String::from(path), sha256: sum, text: text }),
        Err(_) => Err(format!("{} is not UTF-8", path)),
    }
}

fn base64(bytes: &[u8]) -> String {
    let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let w = (b0 << 16) | (b1 << 8) | b2;
        out.push(table[((w >> 18) & 63) as usize] as char);
        out.push(table[((w >> 12) & 63) as usize] as char);
        out.push(if i + 1 < bytes.len() { table[((w >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i + 2 < bytes.len() { table[(w & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

/// A run folder as a path from the root, so that the stamp names no folder of this machine.
fn from_root(root: &str, folder: &str) -> String {
    let full = absolute(folder);
    let prefix = format!("{}/", root);
    match full.strip_prefix(&prefix) {
        Some(rest) => String::from(rest.trim_end_matches('/')),
        None => fail(&format!("{} is not inside the repository at {}", folder, root)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut folder = String::new();
    let mut check = false;
    let mut commit = String::new();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--check" {
            check = true;
        } else if a == "--commit" && i + 1 < args.len() {
            i += 1;
            commit = args[i].clone();
        } else if folder.is_empty() && !a.starts_with("--") {
            folder = args[i].clone();
        } else {
            fail("usage: runview RUN_FOLDER [--check] [--commit TEXT]");
        }
        i += 1;
    }
    if folder.is_empty() {
        fail("usage: runview RUN_FOLDER [--check] [--commit TEXT]");
    }
    let root = root();
    let run = from_root(&root, &folder);

    let facts_bytes = match read(&root, "runview/runview.json") {
        Ok(b) => b,
        Err(e) => fail(&e),
    };
    let facts_value = match pyjson::loads(&String::from_utf8_lossy(&facts_bytes)) {
        Ok(v) => v,
        Err(e) => fail(&format!("runview/runview.json: {}", e.text())),
    };
    let facts = match runview::bundle::Facts::read(&facts_value) {
        Ok(f) => f,
        Err(e) => fail(&e),
    };

    let mut inputs: Vec<Input> = Vec::new();
    let request_path = format!("{}/request.json", run);
    let request = match input(&root, "request", &request_path) {
        Ok(i) => i,
        Err(e) => fail(&e),
    };
    let request_value: Value = match pyjson::loads(&request.text) {
        Ok(v) => v,
        Err(e) => fail(&format!("{}: {}", request_path, e.text())),
    };
    inputs.push(request);
    let mut missing: Vec<String> = Vec::new();
    if let Some(Value::Object(files)) = request_value.get("files") {
        for (role, path) in files {
            match input(&root, role, &text(Some(path))) {
                Ok(i) => inputs.push(i),
                Err(e) => missing.push(e),
            }
        }
    }
    let weights = text(request_value.get("weights"));
    if !weights.is_empty() {
        match input(&root, "weights", &weights) {
            Ok(i) => inputs.push(i),
            Err(e) => missing.push(e),
        }
    }
    let mut k = 0;
    for tr in items(request_value.get("traces")) {
        k += 1;
        let path = text(tr.get("file"));
        match input(&root, &format!("trace:{}", k), &path) {
            Ok(i) => inputs.push(i),
            Err(e) => missing.push(e),
        }
        let watch = text(tr.get("watch"));
        if !watch.is_empty() {
            match input(&root, &format!("watch:{}", k), &watch) {
                Ok(i) => inputs.push(i),
                Err(e) => missing.push(e),
            }
        }
    }
    for m in &missing {
        eprintln!("runview: {}", m);
    }

    let bundle = match runview::compose(&inputs, &facts, &commit) {
        Ok(b) => b,
        Err(e) => fail(&e),
    };
    let json = pyjson::dumps(&bundle);

    let page_file = |key: &str| -> Vec<u8> {
        let path = text(at(&facts_value, &["page", key]));
        match read(&root, &path) {
            Ok(b) => b,
            Err(e) => fail(&e),
        }
    };
    let template = String::from_utf8_lossy(&page_file("template")).into_owned();
    let style = String::from_utf8_lossy(&page_file("style")).into_owned();
    let code = String::from_utf8_lossy(&page_file("code")).into_owned();
    let font = base64(&page_file("font"));
    let title = format!("{}: {}", text(request_value.get("id")), text(at(&bundle, &["run", "device"])));
    let parts = runview::page::Parts { template: &template, style: &style, code: &code, font_base64: &font, title: &title };
    let page = match runview::page::fill(&parts, &json) {
        Ok(p) => p,
        Err(e) => fail(&e),
    };

    let out_json = format!("{}/{}/result.json", root, run);
    let out_page = format!("{}/{}/result.html", root, run);
    if check {
        let same_json = std::fs::read(&out_json).map(|b| b == json.as_bytes()).unwrap_or(false);
        let same_page = std::fs::read(&out_page).map(|b| b == page.as_bytes()).unwrap_or(false);
        if same_json && same_page {
            println!("{}: result.json and result.html are what the inputs make", run);
            return;
        }
        println!("{}: {} is not what the inputs make", run, if same_json { "result.html" } else { "result.json" });
        std::process::exit(1);
    }
    if let Err(e) = std::fs::write(&out_json, json.as_bytes()) {
        fail(&format!("couldn't write {}: {}", out_json, e));
    }
    if let Err(e) = std::fs::write(&out_page, page.as_bytes()) {
        fail(&format!("couldn't write {}: {}", out_page, e));
    }
    println!(
        "{}: score {} (A {}, Q {}), {} stations, {} findings, {} inputs; wrote result.json ({} bytes) and result.html ({} bytes)",
        run,
        num_text(at(&bundle, &["score", "score"])),
        num_text(at(&bundle, &["score", "A"])),
        num_text(at(&bundle, &["score", "Q"])),
        items(bundle.get("stations")).len(),
        num_text(bundle.get("findings")),
        inputs.len(),
        json.len(),
        page.len()
    );
}

fn num_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::Float(x)) => pyjson::float_repr(*x),
        Some(Value::Int(t)) => t.clone(),
        _ => String::from("none"),
    }
}
