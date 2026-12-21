//! tests/control.py: `control OUT [PART OF A NAME ...]` plants faults in the control code, one at a time, in a copy of
//! the repository in OUT, and looks whether a proof or a station refuses them.
//!
//! The copy's twin is built without proofs, so that the stations get to see code that a proof would have stopped, and
//! the changed crate's proofs are tried by themselves. Then the quick stations run with the compiled control code, and
//! no chip. A fault counts as found if a proof or a station refuses it, and the stations after the first one that
//! does aren't asked (//planted/core's `ask_next`, proved). The sound changes have to pass them all. The exit code is 0
//! only if nothing was missed and nothing sound refused. The stations, the changes, what the copy leaves out, the
//! bazel words and how a finding is read are tests/control-faults.json's; bazel and the copy's twin are started
//! through //run.

use planted::{copy_tree, json_file, real, start, stop, symlink};
use planted_core::ask::ask_next;
use planted_core::finding::{proof_refusal, refusal, Known};
use planted_core::plan::{control_plan, in_turn, ControlPlan, Edit};
use planted_core::report::{case_line, control_json, control_summary, counted, known_line, Tried};
use pypath::join;

fn or_stop<T>(done: Result<T, String>) -> T {
    match done {
        Ok(value) => value,
        Err(why) => stop(&why),
    }
}

/// What every trial shares.
struct Run {
    plan: ControlPlan,
    out: String,
    repository: String,
}

impl Run {
    /// What refuses this change: the proofs, or the first station that does.
    fn trial(&self, known: &mut Known, name: &str, edits: &[Edit], faulty: bool) -> Result<Vec<String>, String> {
        let changed = join(&self.repository, &self.plan.changed);
        if !pypath::is_dir(&changed) {
            return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", changed));
        }
        pypath::remove_tree(&changed);
        copy_tree(&join(&self.out, "as-it-is"), &changed, &[])?;
        for edit in edits {
            let path = join(&changed, &edit.file);
            let text = pypath::read_text(&path)?;
            let times = text.matches(edit.old.as_str()).count();
            if times != 1 {
                return Err(format!(
                    "{}: the text to change stands there {} times: {}",
                    name,
                    times,
                    pyjson::text::first_chars(&edit.old, 60)
                ));
            }
            pypath::write_text(&path, &text.replace(edit.old.as_str(), edit.new.as_str()))?;
        }
        let edited = !edits.is_empty();
        let mut refused = Vec::new();
        if !edited {
            known.clear();
        }
        let proof = start("bazel", &self.plan.proof, Some(&self.repository))?;
        if let Some(line) = proof_refusal(&self.plan, &format!("{}{}", proof.stdout, proof.stderr)) {
            refused.push(line);
        }
        let made = start("bazel", &self.plan.build, Some(&self.repository))?;
        if !made.passed {
            return Err(format!(
                "{}: the changed program does not compile, which shows nothing\n{}",
                name,
                pypath::last_chars(&made.stderr, 2000)
            ));
        }
        let twin = join(&self.repository, &self.plan.twin);
        let device = join(&self.out, "device.json");
        let stations = join(&self.out, "stations");
        // One answer for each station asked: whether it counted against the change.
        let mut answers: Vec<bool> = Vec::new();
        for station in &self.plan.stations {
            if !ask_next(faulty, &answers) {
                break;
            }
            let done = start(&twin, &[device.clone(), station.clone(), stations.clone()], None)?;
            let mut counts = false;
            if !done.passed {
                if let Some(line) = refusal(&self.plan, known, station, &format!("{}{}", done.stdout, done.stderr), edited)? {
                    refused.push(line);
                    counts = true;
                }
            }
            answers.push(counts);
        }
        Ok(refused)
    }
}

/// The design with the specification's rules beside it, as `spec.composed_data` gives it, written as
/// `json.dumps(..., indent=2, ensure_ascii=False)` and a newline.
fn composed(root: &str, design: &str) -> Result<String, String> {
    let spec = match spec_pinned::load(root, None, false) {
        Ok(spec) => spec,
        Err(why) => return Err(why.0),
    };
    let bytes = match std::fs::read(join(root, design).as_str()) {
        Ok(bytes) => bytes,
        Err(_) => return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", join(root, design))),
    };
    let read = match spec_core::read_json(&bytes, design) {
        Ok(read) => read,
        Err(why) => return Err(why.0),
    };
    let made = if read.get("rules").is_some() {
        read
    } else {
        match spec.compose(&read, None) {
            Ok(made) => made,
            Err(why) => return Err(why.0),
        }
    };
    let mut text = spec_core::python::dumps(&made);
    text.push('\n');
    Ok(text)
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() < 2 {
        stop("IndexError: list index out of range");
    }
    // Under `bazel run`, a relative OUT is from the folder it was called from, as it is to the Python.
    let given = if arguments[1].starts_with('/') {
        arguments[1].clone()
    } else {
        match std::env::var("BUILD_WORKING_DIRECTORY") {
            Ok(folder) if !folder.is_empty() => join(&folder, &arguments[1]),
            _ => arguments[1].clone(),
        }
    };
    let out = or_stop(real(&given));
    let only: Vec<String> = if arguments.len() > 2 { arguments[2..].to_vec() } else { vec![String::new()] };
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => stop(&why.0),
    };
    let plan = or_stop(control_plan(&or_stop(json_file(&join(&root, "tests/control-faults.json")))));
    let repository = join(&out, "repository");
    or_stop(pypath::make_folder(&out));
    or_stop(pypath::make_folder(&join(&out, "stations")));
    pypath::remove_tree(&repository);
    or_stop(copy_tree(&root, &repository, &plan.leave_out));
    // What each change starts from, whatever happens to this repository meanwhile.
    let as_it_is = join(&out, "as-it-is");
    pypath::remove_tree(&as_it_is);
    or_stop(copy_tree(&join(&repository, &plan.changed), &as_it_is, &[]));
    or_stop(pypath::write_text(&join(&out, "device.json"), &or_stop(composed(&root, &plan.design))));
    // The copy finds Rattle where this repository does.
    let rattle = join(&out, "rattle");
    if !pypath::exists(&rattle) {
        let beside = or_stop(real(&join(&pypath::parent(&root), "rattle")));
        or_stop(symlink(&beside, &rattle));
    }
    let rules = join(&repository, &plan.build_edit.file);
    let text = or_stop(pypath::read_text(&rules));
    or_stop(pypath::write_text(&rules, &text.replace(plan.build_edit.old.as_str(), plan.build_edit.new.as_str())));
    let run = Run { plan, out: out.clone(), repository };
    let mut known_findings = Known::new();
    let known = or_stop(run.trial(&mut known_findings, "the code as it is", &[], false));
    println!("{}", known_line(&known));
    let mut tried = Vec::new();
    for case in in_turn(&run.plan.cases) {
        let mut asked = false;
        for part in &only {
            if case.name.contains(part.as_str()) {
                asked = true;
            }
        }
        if !asked {
            continue;
        }
        let refused_by = or_stop(run.trial(&mut known_findings, &case.name, &case.edits, case.faulty));
        let one = Tried { name: case.name.clone(), faulty: case.faulty, refused_by };
        println!("{}", case_line(&one));
        tried.push(one);
    }
    let counts = counted(&tried);
    or_stop(pypath::write_text(&join(&out, "control-planted.json"), &control_json(&known, &tried, &counts)));
    println!("{}", control_summary(&counts));
    std::process::exit(if counts.missed != 0 || counts.alarms != 0 { 1 } else { 0 });
}
