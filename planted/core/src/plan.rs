//! The two plans, read from their data files: tests/control-faults.json for tests/control.py, and
//! tests/proof-faults.json for tests/planted.py. Nothing in this file names a station, a crate, a change or a command:
//! each comes from the data.

use pyjson::Value;

fn field<'a>(value: &'a Value, name: &str, of: &str) -> Result<&'a Value, String> {
    match value.get(name) {
        Some(found) => Ok(found),
        None => Err(format!("KeyError: '{}' in {}", name, of)),
    }
}

fn text(value: &Value, name: &str, of: &str) -> Result<String, String> {
    match field(value, name, of)?.as_text() {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("{}'s `{}` is not a text", of, name)),
    }
}

fn texts(value: &Value, name: &str, of: &str) -> Result<Vec<String>, String> {
    let Some(list) = field(value, name, of)?.items() else {
        return Err(format!("{}'s `{}` is not a list", of, name));
    };
    let mut out = Vec::new();
    for one in list {
        match one.as_text() {
            Some(found) => out.push(String::from(found)),
            None => return Err(format!("{}'s `{}` holds a value that is not a text", of, name)),
        }
    }
    Ok(out)
}

fn items<'a>(value: &'a Value, name: &str, of: &str) -> Result<&'a Vec<Value>, String> {
    match field(value, name, of)?.items() {
        Some(found) => Ok(found),
        None => Err(format!("{}'s `{}` is not a list", of, name)),
    }
}

/// One change to one file: the text that has to stand there once, and what to put there.
#[derive(Clone)]
pub struct Edit {
    pub file: String,
    pub old: String,
    pub new: String,
}

/// One planted change of the control code.
#[derive(Clone)]
pub struct Case {
    pub name: String,
    pub faulty: bool,
    pub edits: Vec<Edit>,
}

/// tests/control-faults.json.
pub struct ControlPlan {
    pub stations: Vec<String>,
    /// The names the copy of the repository leaves out, as `shutil.ignore_patterns` reads them.
    pub leave_out: Vec<String>,
    /// The folder of the crate whose files the cases change, the folders of it that are put back before each case, and
    /// the folder of it where a file named without a folder is.
    pub crate_folder: String,
    pub folders: Vec<String>,
    pub plain: String,
    /// The design, composed with the specification for the stations.
    pub design: String,
    /// `bazel`'s words that try the changed crate's proofs, and that build the twin.
    pub proof: Vec<String>,
    pub build: Vec<String>,
    /// Where the built twin is in the copy.
    pub twin: String,
    /// The edit that builds the copy's twin without proofs.
    pub build_edit: Edit,
    /// How a line of the proof's words that refuses starts.
    pub proof_error: String,
    /// How a station's finding starts.
    pub starts: Vec<String>,
    /// A finding's figure stands between these two, with a unit before `after`.
    pub before: String,
    pub after: String,
    /// How much worse than the code as it is a known finding has to be to count against a change.
    pub worse: f64,
    pub cases: Vec<Case>,
}

fn edit(value: &Value, of: &str) -> Result<Edit, String> {
    let words = match value.items() {
        Some(words) => words,
        None => return Err(format!("an edit of {} is not a list", of)),
    };
    let mut parts = Vec::new();
    for one in words {
        match one.as_text() {
            Some(found) => parts.push(String::from(found)),
            None => return Err(format!("an edit of {} holds a value that is not a text", of)),
        }
    }
    if parts.len() != 3 {
        return Err(format!("ValueError: an edit of {} has {} parts, not 3", of, parts.len()));
    }
    Ok(Edit { file: parts[0].clone(), old: parts[1].clone(), new: parts[2].clone() })
}

/// Reads tests/control-faults.json.
pub fn control_plan(value: &Value) -> Result<ControlPlan, String> {
    let of = "tests/control-faults.json";
    let finding = field(value, "finding", of)?;
    let figure = field(finding, "figure", "its finding")?;
    let worse = match field(finding, "worse", "its finding")? {
        Value::Float(x) => *x,
        Value::Int(digits) => match digits.parse::<f64>() {
            Ok(x) => x,
            Err(_) => return Err(String::from("its finding's `worse` is not a number")),
        },
        _ => return Err(String::from("its finding's `worse` is not a number")),
    };
    let build_edit = field(value, "build_edit", of)?;
    let mut cases = Vec::new();
    for one in items(value, "cases", of)? {
        let name = text(one, "name", "a case")?;
        let faulty = match field(one, "faulty", "a case")? {
            Value::Bool(faulty) => *faulty,
            _ => return Err(format!("the case {} is neither faulty nor sound", name)),
        };
        let mut edits = Vec::new();
        for each in items(one, "edits", "a case")? {
            edits.push(edit(each, &name)?);
        }
        cases.push(Case { name, faulty, edits });
    }
    Ok(ControlPlan {
        stations: texts(value, "stations", of)?,
        leave_out: texts(value, "leave_out", of)?,
        crate_folder: text(value, "crate", of)?,
        folders: texts(value, "folders", of)?,
        plain: text(value, "plain", of)?,
        design: text(value, "design", of)?,
        proof: texts(value, "proof", of)?,
        build: texts(value, "build", of)?,
        twin: text(value, "twin", of)?,
        build_edit: Edit {
            file: text(build_edit, "file", "its build_edit")?,
            old: text(build_edit, "old", "its build_edit")?,
            new: text(build_edit, "new", "its build_edit")?,
        },
        proof_error: text(value, "proof_error", of)?,
        starts: texts(finding, "starts", "its finding")?,
        before: text(figure, "before", "its figure")?,
        after: text(figure, "after", "its figure")?,
        worse,
        cases,
    })
}

/// Where an edit's file is, from the crate's folder: in the plain folder, unless its name has a folder in it, as
/// `specs/Lib.antt` has.
pub fn place(plan: &ControlPlan, file: &str) -> String {
    if file.contains('/') {
        String::from(file)
    } else {
        format!("{}/{}", plan.plain, file)
    }
}

/// The cases in the order tests/control.py tries them: the faulty ones, then the sound ones, each in the file's order.
pub fn in_turn(cases: &[Case]) -> Vec<Case> {
    let mut out = Vec::new();
    for one in cases {
        if one.faulty {
            out.push(one.clone());
        }
    }
    for one in cases {
        if !one.faulty {
            out.push(one.clone());
        }
    }
    out
}

/// What a refusal in a set counts as.
#[derive(Clone, Copy, PartialEq)]
pub enum Counts {
    /// A change that is not refused is missed: the bugs.
    Missed,
    /// A change that is refused is a false alarm: the harmless changes.
    Alarm,
    /// Nothing: the checkers that are too strict.
    Nothing,
}

/// One change to one crate's file.
#[derive(Clone)]
pub struct Change {
    pub krate: String,
    pub file: String,
    pub name: String,
    pub old: String,
    pub new: String,
}

/// A set of changes, with its title.
#[derive(Clone)]
pub struct Set {
    pub title: String,
    pub counts: Counts,
    pub changes: Vec<Change>,
}

/// tests/proof-faults.json.
pub struct ProofPlan {
    pub crates: Vec<String>,
    pub sets: Vec<Set>,
}

/// Reads tests/proof-faults.json.
pub fn proof_plan(value: &Value) -> Result<ProofPlan, String> {
    let of = "tests/proof-faults.json";
    let mut sets = Vec::new();
    for one in items(value, "sets", of)? {
        let title = text(one, "title", "a set")?;
        let counts = match text(one, "counts", "a set")?.as_str() {
            "missed" => Counts::Missed,
            "false alarm" => Counts::Alarm,
            "nothing" => Counts::Nothing,
            other => return Err(format!("the set {} counts as {}, which is none of missed, false alarm and nothing", title, other)),
        };
        let mut changes = Vec::new();
        for change in items(one, "changes", "a set")? {
            changes.push(Change {
                krate: text(change, "crate", "a change")?,
                file: text(change, "file", "a change")?,
                name: text(change, "name", "a change")?,
                old: text(change, "old", "a change")?,
                new: text(change, "new", "a change")?,
            });
        }
        sets.push(Set { title, counts, changes });
    }
    Ok(ProofPlan { crates: texts(value, "crates", of)?, sets })
}

/// The first set that counts this way, as tests/planted.py takes it: the bugs, or the harmless changes.
pub fn first_that_counts(plan: &ProofPlan, counts: Counts) -> Result<&Set, String> {
    for one in &plan.sets {
        if one.counts == counts {
            return Ok(one);
        }
    }
    Err(String::from("StopIteration: no set of tests/proof-faults.json counts this way"))
}
