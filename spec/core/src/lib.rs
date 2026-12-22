//! The specification side of the Bench: what a design is graded against, kept apart from the design and the grader.
//!
//! This is the core, and it is pure: it reads no file and starts no program. An adapter hands it the facts, and it
//! decides. The first adapter, `spec_pinned`, reads PLUGS's class file at a pinned commit through `git`, and our
//! reading of it as figures from `requirements/limits/CLASS.json`. A later adapter, such as a `limits` block in
//! PLUGS's own class file, hands the core the same facts.
//!
//! It is a port of `bench/spec.py`, and prints what that prints. See README.md for what it promises and what is not
//! done yet.

pub mod amount;
pub mod program;
pub mod python;
pub mod select;

use json::Json;

pub use amount::amount;

/// The specification can't be read as pinned, or a question of it has no answer in it. Nothing is graded.
#[derive(Clone, Debug)]
pub struct Refused(pub String);

fn refused<T>(why: String) -> Result<T, Refused> {
    Err(Refused(why))
}

/// The specification port: what a grader asks of a specification, whatever adapter it comes through.
pub trait Specification {
    /// One limit in SI units, by its key, under a profile, or under the default with `None`. A key that the
    /// specification lacks is refused, never guessed.
    fn limit(&self, key: &str, profile: Option<&str>) -> Result<f64, Refused>;

    /// The rules of one profile, as written: the class's figures, with the profile's own over them.
    fn rules(&self, profile: Option<&str>) -> Result<Vec<(String, Json)>, Refused>;

    /// The row of the class that a limit comes from, such as `H9`, or `ours: ...` and `method: ...`.
    fn row(&self, key: &str) -> Option<&Json>;

    /// The profiles, in order. The first is the default unless the limits name another.
    fn profiles(&self) -> &[String];
}

// ---- Reading JSON as Python does

fn fields(value: &Json) -> Option<&Vec<(String, Json)>> {
    match value {
        Json::Object(fields) => Some(fields),
        _ => None,
    }
}

fn text(value: Option<&Json>) -> Option<&str> {
    match value {
        Some(Json::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// Python's truth of a value: `None`, `false`, 0, "", [] and {} are false.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) | Some(Json::Bool(false)) => false,
        Some(Json::Number(number)) => python::number_value(number) != 0.0,
        Some(Json::Text(text)) => !text.is_empty(),
        Some(Json::List(items)) => !items.is_empty(),
        Some(Json::Object(fields)) => !fields.is_empty(),
        Some(Json::Bool(true)) => true,
    }
}

/// `value.get(key) or {}`: the fields of an object, or none.
fn object_or_empty(value: Option<&Json>) -> Vec<(String, Json)> {
    match value {
        Some(Json::Object(fields)) => fields.clone(),
        _ => Vec::new(),
    }
}

fn has(fields: &[(String, Json)], key: &str) -> bool {
    for (name, _) in fields {
        if name.as_str() == key {
            return true;
        }
    }
    false
}

fn lookup<'a>(fields: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    for (name, value) in fields {
        if name.as_str() == key {
            return Some(value);
        }
    }
    None
}

/// `fields[key] = value`: in place if the key is there, at the end if not, as a Python dict keeps its order.
fn set(fields: &mut Vec<(String, Json)>, key: &str, value: Json) {
    for field in fields.iter_mut() {
        if field.0.as_str() == key {
            field.1 = value;
            return;
        }
    }
    fields.push((String::from(key), value));
}

/// `len(value)` of what a profile's `rules` holds.
fn size(value: Option<&Json>) -> usize {
    match value {
        Some(Json::Object(fields)) => fields.len(),
        Some(Json::List(items)) => items.len(),
        Some(Json::Text(text)) => text.chars().count(),
        _ => 0,
    }
}

// ---- The pin

/// The pin's class, which names the limits file.
pub fn class_of(pin: &Json) -> Result<String, Refused> {
    match text(pin.get("class")) {
        Some(class) => Ok(String::from(class)),
        None => refused(String::from("the pin names no class")),
    }
}

/// The pinned files, each with the sha256 that the pin gives it, in the pin's order.
pub fn pinned(pin: &Json) -> Result<Vec<(String, String)>, Refused> {
    let Some(Json::Object(files)) = pin.get("files") else {
        return refused(String::from("the pin names no files"));
    };
    let mut out = Vec::new();
    for (path, want) in files {
        out.push((path.clone(), python::str_of(want)));
    }
    Ok(out)
}

/// The pin's commit, as written.
pub fn commit(pin: &Json) -> String {
    match pin.get("commit") {
        Some(value) => python::str_of(value),
        None => String::from("None"),
    }
}

/// The check that the limits file was read from a file that the pin names, with the sha256 that the pin gives it.
/// `named` is how messages name the limits file, such as `requirements/limits/micro-inverter.json`.
pub fn limits_agree(pin: &Json, limits: &Json, named: &str) -> Result<(), Refused> {
    if let Some(said) = text(limits.get("class")) {
        let class = class_of(pin)?;
        if said != class {
            return refused(format!("{} is of the {} class, and the pin names the {} class", named, said, class));
        }
    }
    let of = object_or_empty(if truthy(limits.get("of")) { limits.get("of") } else { None });
    let file = lookup(&of, "file");
    let sha = lookup(&of, "sha256");
    let files = pinned(pin)?;
    let mut agrees = false;
    if let Some(Json::Text(file)) = file {
        for (path, want) in &files {
            if path == file {
                agrees = match sha {
                    Some(Json::Text(sha)) => sha == want,
                    _ => false,
                };
            }
        }
    }
    if agrees {
        return Ok(());
    }
    let file_said = match file {
        Some(value) => python::str_of(value),
        None => String::from("None"),
    };
    let sha_said = match sha {
        Some(value) => python::str_of(value),
        None => String::from("None"),
    };
    refused(format!(
        "{} was read from {} with sha256 {}, and the pin names other files",
        named,
        file_said,
        python::first_chars(&sha_said, 12)
    ))
}

/// The check of one pinned file's bytes against the sha256 that the pin gives it (FIPS 180-4).
pub fn verify(pin: &Json, path: &str, want: &str, bytes: &[u8]) -> Result<(), Refused> {
    let got = sha256::hex(bytes);
    if got == want {
        return Ok(());
    }
    refused(format!(
        "{} at {} has sha256 {}, and the pin says {}",
        path,
        commit(pin),
        python::first_chars(&got, 12),
        python::first_chars(want, 12)
    ))
}

/// The class that a design file says it belongs to, under `class`, if it says one.
pub fn declared_class(design: &Json) -> Option<String> {
    match text(design.get("class")) {
        Some(class) if !class.is_empty() => Some(String::from(class)),
        _ => None,
    }
}

/// What a run says of the pinned files when every one of them was checked.
pub fn checked_line(pin: &Json, count: usize) -> String {
    let repository = match pin.get("repository") {
        Some(value) => python::str_of(value),
        None => String::from("None"),
    };
    format!("checked: {} files at {}@{}, each by sha256", count, repository, commit(pin))
}

/// What a run says when PLUGS's repository was not at hand, so nothing was checked.
pub const NOT_CHECKED: &str = "not checked: no copy of PLUGS's repository";

// ---- One revision of one class's specification

/// One revision of one class's specification, as a program grades against it.
pub struct Spec {
    pin: Json,
    limits: Json,
    files: Vec<(String, Vec<u8>)>,
    /// How the pinned files were checked, or that they weren't.
    pub checked: String,
    named: String,
    limits_sha256: String,
    /// The class, such as `micro-inverter`.
    pub class: String,
    /// The profiles, in the limits file's order.
    pub order: Vec<String>,
    /// The profile used when none is named.
    pub default: String,
    /// What the class file says that a station needs with the device: its `rig` and its `program`, once an adapter has read
    /// them. `compose` writes each into a design that has none of its own.
    pub carried: Vec<(String, Json)>,
}

impl Spec {
    /// The specification from what an adapter read: the pin, the limits file's bytes and how messages name it, the
    /// pinned files that were fetched and checked, and how they were checked.
    pub fn new(
        pin: Json,
        limits_bytes: &[u8],
        named: &str,
        files: Vec<(String, Vec<u8>)>,
        checked: String,
    ) -> Result<Spec, Refused> {
        let limits = read_json(limits_bytes, named)?;
        let class = class_of(&pin)?;
        let mut order = Vec::new();
        match limits.get("profiles") {
            Some(Json::Object(profiles)) => {
                for (name, _) in profiles {
                    order.push(name.clone());
                }
            }
            _ => return refused(format!("{} has no profiles", named)),
        }
        if order.is_empty() {
            return refused(format!("{} has no profiles", named));
        }
        if fields(limits.get("rules").unwrap_or(&Json::Null)).is_none() {
            return refused(format!("{} has no rules", named));
        }
        let default = if truthy(limits.get("default")) {
            python::str_of(limits.get("default").unwrap())
        } else {
            order[0].clone()
        };
        Ok(Spec {
            pin,
            limits,
            files,
            checked,
            named: String::from(named),
            limits_sha256: sha256::hex(limits_bytes),
            class,
            order,
            default,
            carried: Vec::new(),
        })
    }

    /// The specification's name, class, revision and pin, on one line.
    pub fn line(&self) -> String {
        let said = |key: &str| match self.pin.get(key) {
            Some(value) => python::str_of(value),
            None => String::from("None"),
        };
        format!("{}, {} {}, {}@{}", said("name"), said("class"), said("rev"), said("repository"), said("commit"))
    }

    /// The limits file by path and the first 12 digits of its sha256.
    pub fn limits_name(&self) -> String {
        format!("{}@{}", self.named, python::first_chars(&self.limits_sha256, 12))
    }

    /// The limits file, as read.
    pub fn limits(&self) -> &Json {
        &self.limits
    }

    /// One pinned file's bytes, if it was fetched.
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        for (name, bytes) in &self.files {
            if name.as_str() == path {
                return Some(bytes.as_slice());
            }
        }
        None
    }

    /// The class document, if the pinned files were fetched.
    pub fn class_document(&self) -> Option<Result<Json, Refused>> {
        let path = format!("specification/classes/{}.json", self.class);
        self.file(&path).map(|bytes| read_json(bytes, &path))
    }

    fn profiles_fields(&self) -> Vec<(String, Json)> {
        object_or_empty(self.limits.get("profiles"))
    }

    /// The profile's name and what the limits file says of it. `None` or an empty name is the default.
    pub fn profile(&self, name: Option<&str>) -> Result<(String, Json), Refused> {
        let name = match name {
            Some(name) if !name.is_empty() => String::from(name),
            _ => self.default.clone(),
        };
        let profiles = self.profiles_fields();
        match lookup(&profiles, &name) {
            Some(profile) => Ok((name, profile.clone())),
            None => refused(format!(
                "no profile {} in the {} class; there are {}",
                python::repr_text(&name),
                self.class,
                self.order.join(", ")
            )),
        }
    }

    /// The rules of one profile: the class's figures, with the profile's own over them.
    pub fn rules(&self, name: Option<&str>) -> Result<Vec<(String, Json)>, Refused> {
        let (_, profile) = self.profile(name)?;
        let mut out = object_or_empty(self.limits.get("rules"));
        let own = if truthy(profile.get("rules")) { object_or_empty(profile.get("rules")) } else { Vec::new() };
        for (key, figure) in own {
            set(&mut out, &key, figure);
        }
        Ok(out)
    }

    fn bench(&self) -> Vec<(String, Json)> {
        if truthy(self.limits.get("bench")) { object_or_empty(self.limits.get("bench")) } else { Vec::new() }
    }

    /// One limit in SI units, by its key. A key that the specification lacks is refused, never guessed.
    ///
    /// Which figure it is, `select::choose` decides, and its contract is proved: the profile's own rule, else the
    /// class's rule, else the Bench's figure, else none. That is the figure of `rules(name)`, which puts the profile's
    /// rules over the class's, and then of `bench`, as Python's `limit` reads them.
    pub fn limit(&self, key: &str, name: Option<&str>) -> Result<f64, Refused> {
        let (_, profile) = self.profile(name)?;
        let own = if truthy(profile.get("rules")) { object_or_empty(profile.get("rules")) } else { Vec::new() };
        let class = object_or_empty(self.limits.get("rules"));
        let bench = self.bench();
        let figure = match select::choose(&keys(&own), &keys(&class), &keys(&bench), key) {
            select::Source::Own(i) => &own[i].1,
            select::Source::Class(i) => &class[i].1,
            select::Source::Bench(i) => &bench[i].1,
            select::Source::Missing => {
                return refused(format!("the {} class has no limit {}", self.class, python::repr_text(key)));
            }
        };
        amount(figure).map_err(Refused)
    }

    /// The figure as written, `[amount, mark, source]`, or `None` if no rule or Bench figure has the key.
    pub fn figure(&self, key: &str, name: Option<&str>) -> Result<Option<Json>, Refused> {
        let rules = self.rules(name)?;
        let found = lookup(&rules, key);
        if truthy(found) {
            return Ok(found.cloned());
        }
        Ok(lookup(&self.bench(), key).cloned())
    }

    /// A table of the Bench's own, such as a limit line over frequency, as written. A missing one is refused.
    pub fn table(&self, key: &str) -> Result<Json, Refused> {
        let tables = object_or_empty(self.limits.get("tables"));
        match lookup(&tables, key) {
            Some(table) => Ok(table.clone()),
            None => refused(format!("the {} class has no table {}", self.class, python::repr_text(key))),
        }
    }

    /// The row of the class specification that a limit comes from, such as H9.
    pub fn row(&self, key: &str) -> Option<&Json> {
        match self.limits.get("rows") {
            Some(Json::Object(rows)) => lookup(rows, key),
            _ => None,
        }
    }

    /// A copy of the design with the specification's rules in it, as the twin reads them.
    ///
    /// `rules` is the chosen profile's. Each profile that the design carries settings for gets the specification's
    /// own rules beside them, so the twin can judge each one. A design that brings its own `rules` is refused.
    pub fn compose(&self, design: &Json, name: Option<&str>) -> Result<Json, Refused> {
        let (name, _) = self.profile(name)?;
        let Json::Object(design_fields) = design else {
            return refused(String::from("the design is not a JSON object"));
        };
        if let Some(declared) = declared_class(design) {
            if declared != self.class {
                return refused(format!(
                    "the design is of the {} class, and this is the specification of the {} class",
                    declared, self.class
                ));
            }
        }
        let mut out = design_fields.clone();
        if has(&out, "rules") {
            return refused(String::from(
                "the design file holds its own rules. A design says what it is and what it carries; its limits come from the specification",
            ));
        }
        out.push((String::from("rules"), Json::Object(self.rules(Some(&name))?)));
        for (key, value) in &self.carried {
            if !has(&out, key) {
                out.push((key.clone(), value.clone()));
            }
        }

        let profiles = self.profiles_fields();
        for field in out.iter_mut() {
            if field.0.as_str() != "profiles" || !truthy(Some(&field.1)) {
                continue;
            }
            let Json::Object(carried) = &mut field.1 else {
                continue;
            };
            let mut order = Vec::new();
            if let Some(Json::List(items)) = lookup(carried, "order") {
                for item in items {
                    if let Json::Text(other) = item {
                        order.push(other.clone());
                    }
                }
            }
            for other in order {
                let Some(theirs) = lookup(&profiles, &other) else {
                    continue;
                };
                let rules = if truthy(theirs.get("rules")) { object_or_empty(theirs.get("rules")) } else { Vec::new() };
                for setting in carried.iter_mut() {
                    if setting.0 == other {
                        if let Json::Object(settings) = &mut setting.1 {
                            set(settings, "rules", Json::Object(rules.clone()));
                        }
                    }
                }
            }
        }

        let graded_against = Json::Object(vec![
            (String::from("specification"), Json::Text(self.line())),
            (String::from("profile"), Json::Text(name)),
            (String::from("limits"), Json::Text(self.limits_name())),
            (String::from("checked"), Json::Text(self.checked.clone())),
        ]);
        set(&mut out, "graded_against", graded_against);
        Ok(Json::Object(out))
    }

    /// Whether the pin, PLUGS's files and the limits file agree, and the limits file covers what it should. Each
    /// problem is one line. It needs the pinned files.
    pub fn problems(&self) -> Result<Vec<String>, Refused> {
        let document = match self.class_document() {
            Some(read) => read?,
            None => return refused(String::from("the class file was not fetched, so the limits can't be checked")),
        };
        let mut rows: Vec<String> = Vec::new();
        if let Some(Json::List(hard)) = document.get("hard") {
            for row in hard {
                if let Some(Json::Text(id)) = row.get("id") {
                    rows.push(id.clone());
                }
            }
        }
        if let Some(Json::List(merit)) = document.get("merit") {
            for row in merit {
                if let Some(Json::Text(id)) = row.get("id") {
                    rows.push(id.clone());
                }
            }
        }
        if let Some(bytes) = self.file("specification/common.json") {
            let common = read_json(bytes, "specification/common.json")?;
            if let Some(Json::List(hard)) = common.get("hard") {
                for row in hard {
                    if let Some(Json::Text(id)) = row.get("id") {
                        rows.push(id.clone());
                    }
                }
            }
        }

        let mut problems = Vec::new();
        let named_rows = object_or_empty(self.limits.get("rows"));
        for (key, row) in &named_rows {
            let row = python::str_of(row);
            if row.starts_with("method") || row.starts_with("ours") {
                continue;
            }
            let mut ids = row_ids(&row);
            if ids.is_empty() {
                ids.push(row.clone());
            }
            for one in ids {
                if !rows.contains(&one) {
                    problems.push(format!("{} names row {}, which the class does not have", key, one));
                }
            }
        }

        let mut keys: Vec<String> = Vec::new();
        for (key, _) in object_or_empty(self.limits.get("rules")) {
            keys.push(key);
        }
        for (key, _) in self.bench() {
            keys.push(key);
        }
        if truthy(self.limits.get("tables")) {
            for (key, _) in object_or_empty(self.limits.get("tables")) {
                keys.push(key);
            }
        }
        for key in keys {
            if !has(&named_rows, &key) {
                problems.push(format!("{} names no row of the class, and is not marked ours or method", key));
            }
        }

        for name in &self.order {
            for (key, figure) in self.rules(Some(name))? {
                if let Err(why) = amount(&figure) {
                    problems.push(format!("{}: {}: {}", name, key, why));
                }
            }
        }

        let mut columns: Vec<String> = Vec::new();
        if let Some(Json::Object(tables)) = document.get("settings_by_utility") {
            for (_, table) in tables {
                let Json::List(table_rows) = table else {
                    continue;
                };
                for row in table_rows {
                    let mut names: Vec<String> = Vec::new();
                    match row {
                        Json::Object(cells) => {
                            for (name, _) in cells {
                                names.push(name.clone());
                            }
                        }
                        Json::Text(letters) => {
                            for c in letters.chars() {
                                let mut one = String::new();
                                one.push(c);
                                names.push(one);
                            }
                        }
                        Json::List(items) => {
                            for item in items {
                                if let Json::Text(name) = item {
                                    names.push(name.clone());
                                }
                            }
                        }
                        _ => {}
                    }
                    for name in names {
                        if name != "when" && !columns.contains(&name) {
                            columns.push(name);
                        }
                    }
                }
            }
        }
        for (name, profile) in self.profiles_fields() {
            let column = profile.get("column");
            if !truthy(column) {
                continue;
            }
            let wanted = python::str_of(column.unwrap());
            let mut found = columns.contains(&wanted);
            for c in &columns {
                if c.contains(wanted.as_str()) {
                    found = true;
                }
            }
            if !found {
                problems.push(format!(
                    "profile {} reads column {}, which settings_by_utility does not have",
                    name,
                    python::repr(column.unwrap())
                ));
            }
        }
        Ok(problems)
    }

    // ---- What the command line prints

    /// `check`'s report: the pin, how it was checked, the limits file, and each problem.
    pub fn check_lines(&self, problems: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        out.push(self.line());
        out.push(self.checked.clone());
        out.push(format!(
            "limits: {}, {} rules, {} more for the Bench, {} profiles",
            self.limits_name(),
            object_or_empty(self.limits.get("rules")).len(),
            self.bench().len(),
            self.order.len()
        ));
        for problem in problems {
            out.push(format!("PROBLEM {}", problem));
        }
        out
    }

    /// `profiles`: one line for each.
    pub fn profiles_lines(&self) -> Vec<String> {
        let profiles = self.profiles_fields();
        let mut out = Vec::new();
        for name in &self.order {
            let profile = lookup(&profiles, name).cloned().unwrap_or(Json::Null);
            let title = match profile.get("title") {
                Some(value) => python::str_of(value),
                None => String::new(),
            };
            let default = if *name == self.default { "  (default)" } else { "" };
            let rules = if truthy(profile.get("rules")) { size(profile.get("rules")) } else { 0 };
            out.push(format!("{} {}{}  {} rules of its own", python::left(name, 16), title, default, rules));
        }
        out
    }

    /// `limits`: every limit of one profile, then the Bench's, each sorted by key, in SI units with the figure as
    /// written, its row and the start of its source. A figure that can't be read ends the list, as it ends Python's:
    /// the lines before it, and why.
    pub fn limits_lines(&self, name: Option<&str>) -> Result<(Vec<String>, Option<Refused>), Refused> {
        let (name, _) = self.profile(name)?;
        let mut out = Vec::new();
        for part in [self.rules(Some(&name))?, self.bench()] {
            let mut sorted = part;
            sorted.sort_by(|a, b| a.0.cmp(&b.0));
            for (key, figure) in &sorted {
                let value = match amount(figure) {
                    Ok(value) => value,
                    Err(why) => return Ok((out, Some(Refused(why)))),
                };
                // Python pads a text on the right and a number on the left.
                let row = match self.row(key) {
                    Some(value) if truthy(Some(value)) => match value {
                        Json::Number(number) => python::right(&python::number_text(number), 10),
                        other => python::left(&python::str_of(other), 10),
                    },
                    _ => python::left("", 10),
                };
                let first = item(figure, 0);
                let shown = match &first {
                    Json::Text(written) => python::right(written, 12),
                    other => python::right(&python::str_of(other), 12),
                };
                let source = python::str_of(&item(figure, 2));
                out.push(format!(
                    "{} {} {}  {} {}",
                    python::left(key, 24),
                    python::left(&python::general(value), 12),
                    shown,
                    row,
                    python::first_chars(&source, 70)
                ));
            }
        }
        Ok((out, None))
    }
}

/// The keys of an object's fields, in order.
fn keys(fields: &[(String, Json)]) -> Vec<String> {
    let mut out = Vec::new();
    for (key, _) in fields {
        out.push(key.clone());
    }
    out
}

/// `figure[i]`: an item of a list, or a character of a text.
fn item(figure: &Json, i: usize) -> Json {
    match figure {
        Json::List(items) => items.get(i).cloned().unwrap_or(Json::Text(String::new())),
        Json::Text(written) => {
            let mut one = String::new();
            if let Some(c) = written.chars().nth(i) {
                one.push(c);
            }
            Json::Text(one)
        }
        _ => Json::Text(String::new()),
    }
}

impl Specification for Spec {
    fn limit(&self, key: &str, profile: Option<&str>) -> Result<f64, Refused> {
        Spec::limit(self, key, profile)
    }

    fn rules(&self, profile: Option<&str>) -> Result<Vec<(String, Json)>, Refused> {
        Spec::rules(self, profile)
    }

    fn row(&self, key: &str) -> Option<&Json> {
        Spec::row(self, key)
    }

    fn profiles(&self) -> &[String] {
        &self.order
    }
}

/// The ids of the class's rows that a row of the limits file names: each match of `[A-Z]+[0-9]+`, as Python's
/// `re.findall` finds them, left to right and apart.
pub fn row_ids(row: &str) -> Vec<String> {
    let chars: Vec<char> = row.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].is_ascii_uppercase() {
            at += 1;
            continue;
        }
        let start = at;
        while at < chars.len() && chars[at].is_ascii_uppercase() {
            at += 1;
        }
        let letters_end = at;
        while at < chars.len() && chars[at].is_ascii_digit() {
            at += 1;
        }
        if at > letters_end {
            let mut id = String::new();
            for c in &chars[start..at] {
                id.push(*c);
            }
            out.push(id);
        }
    }
    out
}

/// JSON from bytes, or a refusal that names the file.
pub fn read_json(bytes: &[u8], named: &str) -> Result<Json, Refused> {
    let Ok(text) = String::from_utf8(bytes.to_vec()) else {
        return refused(format!("{} is not UTF-8", named));
    };
    match json::parse(&text) {
        Ok(value) => Ok(value),
        Err(why) => refused(format!("{} can't be read: {}", named, why)),
    }
}

#[cfg(test)]
mod tests;
