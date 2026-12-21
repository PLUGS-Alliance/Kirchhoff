//! The full run's plan, read from tests/run.json's `carry`, checked against bench/stations.json, and laid out for one
//! run: its first steps, its lanes (one for each lane of the file and one for each profile), and its last steps.
//!
//! The profiles' lanes come from `pairs::each_profile`, which is proved to give each profile and each step of the
//! profile's lane exactly once. Nothing in this file names a station, a profile, a folder or a title: each comes from
//! the data.

use crate::pairs;
use pyjson::Value;

/// One thing the run does.
#[derive(Clone)]
pub enum Action {
    /// Asks the twin for one station.
    Twin(TwinStep),
    /// Builds the firmware for the chip into this folder, under the run's folder.
    Build { folder: String },
    /// Copies a file between two folders under the run's folder ("" is the run's folder itself).
    Copy { name: String, from: String, to: String },
    /// Has ngspice solve every deck in this folder.
    Solve { folder: String },
}

/// One station asked of the twin.
#[derive(Clone)]
pub struct TwinStep {
    /// The name the twin is asked for, with --quick's variant taken if there is one.
    pub name: String,
    /// The id in bench/stations.json that the step serves.
    pub station: String,
    /// How it is printed; without one, it is printed only if it fails.
    pub title: Option<String>,
    /// Whether the firmware's folder is given, so that the program on the chip's model gives the orders.
    pub chip: bool,
    /// Where it writes, under the run's folder.
    pub folder: String,
    /// Where its words go, as NAME.txt, under the run's folder.
    pub said_in: String,
    /// The profile it is judged under, if a profile's lane runs it.
    pub profile: Option<String>,
}

/// Steps that run one after another.
#[derive(Clone)]
pub struct Lane {
    pub name: String,
    /// A folder to make before the first step, under the run's folder.
    pub made: Option<String>,
    pub actions: Vec<Action>,
}

/// The run's last word: the headline, the first line of one station's words, and a line of another's.
#[derive(Clone)]
pub struct Verdict {
    /// The headline, with `{limit}` where the limit's figure goes.
    pub headline: String,
    /// The key of the limit that the headline names, read under the limits file's default profile.
    pub limit: String,
    pub first_line_of: String,
    pub line_of: String,
    pub line_with: String,
}

/// The whole run.
#[derive(Clone)]
pub struct Plan {
    pub design: String,
    pub firmware: String,
    pub first: Vec<Action>,
    pub lanes: Vec<Lane>,
    pub last: Vec<Action>,
    pub verdict: Verdict,
}

fn field<'a>(value: &'a Value, name: &str, of: &str) -> Result<&'a Value, String> {
    match value.get(name) {
        Some(found) => Ok(found),
        None => Err(format!("{} has no `{}`", of, name)),
    }
}

fn text(value: &Value, name: &str, of: &str) -> Result<String, String> {
    match field(value, name, of)?.as_text() {
        Some(found) => Ok(String::from(found)),
        None => Err(format!("{}'s `{}` is not a text", of, name)),
    }
}

fn text_or(value: &Value, name: &str, of: &str, otherwise: &str) -> Result<String, String> {
    match value.get(name) {
        None => Ok(String::from(otherwise)),
        Some(found) => match found.as_text() {
            Some(found) => Ok(String::from(found)),
            None => Err(format!("{}'s `{}` is not a text", of, name)),
        },
    }
}

fn items<'a>(value: &'a Value, name: &str, of: &str) -> Result<&'a Vec<Value>, String> {
    match field(value, name, of)?.items() {
        Some(found) => Ok(found),
        None => Err(format!("{}'s `{}` is not a list", of, name)),
    }
}

/// Every `{profile}` in a text, as the profile's name.
pub fn named(text: &str, profile: Option<&str>) -> String {
    match profile {
        Some(name) => text.replace("{profile}", name),
        None => String::from(text),
    }
}

/// A folder under another, both under the run's folder: "" is the run's folder.
pub fn under(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        String::from(name)
    } else if name.is_empty() {
        String::from(folder)
    } else {
        format!("{}/{}", folder, name)
    }
}

/// The ids of bench/stations.json.
pub fn station_ids(stations: &Value) -> Result<Vec<String>, String> {
    let mut ids = Vec::new();
    for one in items(stations, "stations", "bench/stations.json")? {
        ids.push(text(one, "id", "a station of bench/stations.json")?);
    }
    Ok(ids)
}

fn listed(ids: &[String], id: &str) -> bool {
    for one in ids {
        if one.as_str() == id {
            return true;
        }
    }
    false
}

/// What the lane's folder and the profile make of one step of the file.
struct Place<'a> {
    lane_in: &'a str,
    profile: Option<&'a str>,
    quick: bool,
    ids: &'a [String],
}

fn action(step: &Value, place: &Place) -> Result<Action, String> {
    let of = "a step of tests/run.json";
    if let Some(twin) = step.get("twin") {
        let Some(twin) = twin.as_text() else {
            return Err(format!("{}'s `twin` is not a text", of));
        };
        let mut name = String::from(twin);
        if place.quick {
            if let Some(quick) = step.get("quick") {
                match quick.as_text() {
                    Some(quick) => name = String::from(quick),
                    None => return Err(format!("{}'s `quick` is not a text", of)),
                }
            }
        }
        let station = text(step, "station", of)?;
        if !listed(place.ids, &station) {
            return Err(format!("the step {} serves the station {}, which bench/stations.json does not list", twin, station));
        }
        let title = match step.get("title") {
            None => None,
            Some(title) => match title.as_text() {
                Some(title) => Some(named(title, place.profile)),
                None => return Err(format!("{}'s `title` is not a text", of)),
            },
        };
        let chip = match step.get("chip") {
            None => true,
            Some(Value::Bool(chip)) => *chip,
            Some(_) => return Err(format!("{}'s `chip` is not true or false", of)),
        };
        let folder = named(&text_or(step, "in", of, place.lane_in)?, place.profile);
        return Ok(Action::Twin(TwinStep {
            name,
            station,
            title,
            chip,
            folder,
            said_in: String::from(place.lane_in),
            profile: place.profile.map(String::from),
        }));
    }
    if let Some(build) = step.get("build") {
        return match build.as_text() {
            Some(folder) => Ok(Action::Build { folder: String::from(folder) }),
            None => Err(format!("{}'s `build` is not a text", of)),
        };
    }
    if let Some(copy) = step.get("copy") {
        let Some(name) = copy.as_text() else {
            return Err(format!("{}'s `copy` is not a text", of));
        };
        return Ok(Action::Copy {
            name: String::from(name),
            from: named(&text(step, "from", of)?, place.profile),
            to: named(&text(step, "to", of)?, place.profile),
        });
    }
    if let Some(solve) = step.get("solve") {
        return match solve.as_text() {
            Some(folder) => Ok(Action::Solve { folder: named(folder, place.profile) }),
            None => Err(format!("{}'s `solve` is not a text", of)),
        };
    }
    Err(format!("{} is none of twin, build, copy and solve", of))
}

fn actions(steps: &[Value], place: &Place) -> Result<Vec<Action>, String> {
    let mut out = Vec::new();
    for step in steps {
        out.push(action(step, place)?);
    }
    Ok(out)
}

/// The name a twin step of the file is asked as, with --quick's variant.
fn asked(value: &Value, quick: bool, of: &str) -> Result<String, String> {
    let twin = text(value, "twin", of)?;
    if quick {
        if let Some(variant) = value.get("quick") {
            if let Some(variant) = variant.as_text() {
                return Ok(String::from(variant));
            }
        }
    }
    Ok(twin)
}

/// The plan of one run: `run` is tests/run.json, `stations` bench/stations.json, `profiles` the limits file's, in its
/// order.
pub fn read(run: &Value, stations: &Value, profiles: &[String], quick: bool) -> Result<Plan, String> {
    let carry = field(run, "carry", "tests/run.json")?;
    let of = "tests/run.json's carry";
    let ids = station_ids(stations)?;
    let plain = Place { lane_in: "", profile: None, quick, ids: &ids };
    let first = actions(items(carry, "first", of)?, &plain)?;
    let last = actions(items(carry, "last", of)?, &plain)?;
    let mut lanes = Vec::new();
    for lane in items(carry, "lanes", of)? {
        lanes.push(Lane {
            name: text(lane, "name", "a lane of tests/run.json")?,
            made: None,
            actions: actions(items(lane, "steps", "a lane of tests/run.json")?, &plain)?,
        });
    }
    let each = field(carry, "each_profile", of)?;
    let each_in = text(each, "in", "tests/run.json's each_profile")?;
    let steps = items(each, "steps", "tests/run.json's each_profile")?;
    // Each profile with each of its lane's steps, once: proved in pairs.rt.
    let runs = pairs::each_profile(profiles.len(), steps.len());
    let base = lanes.len();
    for (p, s) in runs {
        let folder = named(&each_in, Some(profiles[p].as_str()));
        let place = Place { lane_in: &folder, profile: Some(profiles[p].as_str()), quick, ids: &ids };
        let made = action(&steps[s], &place)?;
        if lanes.len() == base + p {
            lanes.push(Lane { name: profiles[p].clone(), made: Some(folder.clone()), actions: Vec::new() });
        }
        lanes[base + p].actions.push(made);
    }
    let verdict = field(carry, "verdict", of)?;
    let of_verdict = "tests/run.json's verdict";
    Ok(Plan {
        design: text(carry, "design", of)?,
        firmware: text(carry, "firmware", of)?,
        first,
        lanes,
        last,
        verdict: Verdict {
            headline: text(verdict, "headline", of_verdict)?,
            limit: text(verdict, "limit", of_verdict)?,
            first_line_of: asked(field(verdict, "first_line_of", of_verdict)?, quick, of_verdict)?,
            line_of: asked(field(verdict, "line_of", of_verdict)?, quick, of_verdict)?,
            line_with: text(verdict, "line_with", of_verdict)?,
        },
    })
}

impl Verdict {
    /// The headline with the limit's figure in its SI unit in place of `{limit}`, as Python's `format(figure, 'g')`
    /// writes it: 0.16 for 160 ms.
    pub fn headline_with(&self, figure: f64) -> String {
        self.headline.replace("{limit}", &pyjson::general(figure, 6))
    }
}

/// Every twin step of the plan, in the plan's order: the first steps, each lane in turn, the last steps.
pub fn twin_steps(plan: &Plan) -> Vec<TwinStep> {
    let mut out = Vec::new();
    let mut all: Vec<&Action> = Vec::new();
    for one in &plan.first {
        all.push(one);
    }
    for lane in &plan.lanes {
        for one in &lane.actions {
            all.push(one);
        }
    }
    for one in &plan.last {
        all.push(one);
    }
    for one in all {
        if let Action::Twin(step) = one {
            out.push(step.clone());
        }
    }
    out
}

/// The words the twin is started with for one step: the composed device (with `:PROFILE` in a profile's lane), the
/// station's name, its folder under `out`, and the firmware's folder if the program on the chip's model gives the
/// orders.
pub fn twin_words(step: &TwinStep, device: &str, out: &str, firmware: &str) -> Vec<String> {
    let device = match &step.profile {
        Some(profile) => format!("{}:{}", device, profile),
        None => String::from(device),
    };
    let mut words = vec![device, step.name.clone(), pypath::join(out, &step.folder)];
    if step.chip {
        words.push(String::from(firmware));
    }
    words
}
