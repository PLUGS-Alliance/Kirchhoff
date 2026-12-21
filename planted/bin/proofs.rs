//! tests/planted.py: `proofs` changes one thing at a time in a copy of the proved crates, and looks whether Rattle
//! refuses the right changes. First `bazel build //board:board.dev //circuit:circuit.dev` (for each crate of
//! tests/proof-faults.json).
//!
//! Each crate has to pass as it is first. Then a bug can be refused in two ways: no proof (a goal that the prover
//! settled by itself has no proof now) or proof fails (a proof that was written is no proof of the changed code). A
//! change that only breaks the code says BROKEN. Harmless changes, which leave what the code does as it was, must not
//! be refused; one that is, is a false alarm. The score is 1, less the share of bugs missed, less the share of false
//! alarms. Last come checkers that are too strict, which the proofs let through. The crates and the sets of changes are
//! tests/proof-faults.json's; each trial is the crate's `.dev` program from bazel-bin, copied as Python copies it and
//! started through //run as `env RATTLE_DEV_STATE=... bash ../trial`.

use planted::{chmod, copy_file, copy_tree, json_file, real, remove_temporary, start, symlink, temporary_folder};
use planted_core::judge::judge;
use planted_core::plan::{first_that_counts, proof_plan, Counts, Set};
use planted_core::report::{change_line, score, score_line, set_line, Verdicts};
use planted_core::tally::{alarms, missed};
use pypath::join;

/// The files that `bazel run //CRATE:CRATE.dev` reads: ours copied, the toolchain's linked.
fn copy(root: &str, krate: &str, into: &str) -> Result<(), String> {
    let made = join(&join(&join(root, "bazel-bin"), krate), &format!("{}.dev", krate));
    let runfiles = format!("{}.runfiles", made);
    if std::fs::create_dir(into).is_err() {
        return Err(format!("FileExistsError: [Errno 17] File exists: '{}'", into));
    }
    if !pypath::is_dir(&runfiles) {
        return Err(format!("FileNotFoundError: [Errno 2] No such file or directory: '{}'", runfiles));
    }
    for (entry, folder) in pypath::listing(&runfiles) {
        let source = join(&runfiles, &entry);
        if entry.as_str() == "_main" {
            copy_tree(&source, &join(into, &entry), &[])?;
        } else if folder {
            symlink(&real(&source)?, &join(into, &entry))?;
        }
    }
    copy_file(&made, &join(into, "trial"))
}

/// Whether the copy in `into` passes its trial, and what it said.
fn trial(into: &str) -> Result<(bool, String), String> {
    let words = vec![format!("RATTLE_DEV_STATE={}", join(into, "state")), String::from("bash"), String::from("../trial")];
    let done = start("env", &words, Some(&join(into, "_main")))?;
    Ok((done.passed, format!("{}{}", done.stdout, done.stderr)))
}

/// Each set's verdicts, by the set's place in the plan.
struct Counted {
    sets: Vec<Verdicts>,
    /// Each change of each set, by the set's place: its name and whether a proof refused it.
    refused: Vec<Vec<(String, bool)>>,
}

/// The crates' trials, in the temporary folder `root`. `Err` is the message on which tests/planted.py stops.
fn trials(home: &str, sets: &[Set], crates: &[String], root: &str) -> Result<Counted, String> {
    let mut counted = Counted { sets: Vec::new(), refused: Vec::new() };
    for one in sets {
        counted.sets.push(Verdicts::new());
        let mut each = Vec::new();
        for change in &one.changes {
            each.push((change.name.clone(), false));
        }
        counted.refused.push(each);
    }
    for krate in crates {
        let into = join(root, krate);
        copy(home, krate, &into)?;
        let (passes, said) = trial(&into)?;
        if !passes {
            return Err(format!(
                "{} does not pass as it is, so nothing here would mean a thing:\n{}",
                krate,
                pyjson::text::first_chars(&said, 3000)
            ));
        }
        println!("{} passes as it is", krate);
        let mut s = 0;
        while s < sets.len() {
            println!("  {}", sets[s].title);
            let mut c = 0;
            while c < sets[s].changes.len() {
                let change = &sets[s].changes[c];
                if change.krate.as_str() == krate.as_str() {
                    let path = join(&join(&join(&join(&into, "_main"), krate), "src"), &change.file);
                    let good = pypath::read_text(&path)?;
                    let times = good.matches(change.old.as_str()).count();
                    if times != 1 {
                        return Err(format!("{}: the line to change is there {} times", change.name, times));
                    }
                    chmod(&path, 0o644)?;
                    pypath::write_text(&path, &good.replace(change.old.as_str(), change.new.as_str()))?;
                    let (passes, said) = trial(&into)?;
                    pypath::write_text(&path, &good)?;
                    let (verdict, place) = judge(krate, passes, &said);
                    counted.sets[s].add(&verdict);
                    counted.refused[s][c].1 = verdict.as_str() == "no proof" || verdict.as_str() == "proof fails";
                    println!("{}", change_line(&verdict, &change.name, &place));
                }
                c += 1;
            }
            s += 1;
        }
    }
    Ok(counted)
}

fn main() {
    let root = match spec_pinned::root() {
        Ok(root) => root,
        Err(why) => planted::stop(&why.0),
    };
    let plan = match json_file(&join(&root, "tests/proof-faults.json")).and_then(|value| proof_plan(&value)) {
        Ok(plan) => plan,
        Err(why) => planted::stop(&why),
    };
    let (bugs, harmless) = match (first_that_counts(&plan, Counts::Missed), first_that_counts(&plan, Counts::Alarm)) {
        (Ok(bugs), Ok(harmless)) => (bugs.clone(), harmless.clone()),
        (Err(why), _) | (_, Err(why)) => planted::stop(&why),
    };
    let folder = match temporary_folder() {
        Ok(folder) => folder,
        Err(why) => planted::stop(&why),
    };
    let done = trials(&root, &plan.sets, &plan.crates, &folder);
    remove_temporary(&folder);
    let counted = match done {
        Ok(counted) => counted,
        Err(why) => planted::stop(&why),
    };
    let mut s = 0;
    let mut broken = false;
    // Each bug as the proved tallies take it: faulty, and refused if a proof refused it; each harmless change sound.
    let mut bug_cases = Vec::new();
    let mut harmless_cases = Vec::new();
    while s < plan.sets.len() {
        println!("{}", set_line(plan.sets[s].changes.len(), &plan.sets[s].title, &counted.sets[s]));
        if counted.sets[s].has("BROKEN") {
            broken = true;
        }
        if plan.sets[s].title == bugs.title {
            bug_cases.clear();
            for (name, refused) in &counted.refused[s] {
                bug_cases.push((name.clone(), (true, *refused)));
            }
        }
        if plan.sets[s].title == harmless.title {
            harmless_cases.clear();
            for (name, refused) in &counted.refused[s] {
                harmless_cases.push((name.clone(), (false, *refused)));
            }
        }
        s += 1;
    }
    let missed_bugs = missed(&bug_cases).len();
    let false_alarms = alarms(&harmless_cases).len();
    match score(missed_bugs, bugs.changes.len(), false_alarms, harmless.changes.len()) {
        Ok(x) => println!("{}", score_line(missed_bugs, false_alarms, x)),
        Err(why) => planted::stop(&why),
    }
    std::process::exit(if missed_bugs != 0 || broken { 1 } else { 0 });
}
