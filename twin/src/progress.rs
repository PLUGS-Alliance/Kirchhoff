//! How far a station has come, for whoever waits for it.
//!
//! It is off unless the environment names a file in `KIRCHHOFF_PROGRESS`. Then the station writes one line of JSON there: how many runs
//! it was asked for so far, how many are done, how many of those were outside their limit, and the first one that was. The file is
//! written over at most once in two seconds, and at once for the first run outside its limit.
//!
//! It only counts. No run reads it, and nothing that a station prints, writes to its folder or answers comes from here. A line in this
//! file is not a verdict: a station can pass with a few runs outside, as the trip does on healthy mains.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// The least time between two writes, in seconds.
const BETWEEN: f64 = 2.0;

struct Far {
    path: String,
    station: String,
    began: Instant,
    told: f64,
    part: String,
    lists: usize,
    asked: usize,
    done: usize,
    outside: usize,
    first: String,
    ended: bool,
}

static ON: AtomicBool = AtomicBool::new(false);
/// Off while a station only looks for cases, or runs controls with a fault put in: a run outside its limit is no news there.
static JUDGED: AtomicBool = AtomicBool::new(true);
static FAR: Mutex<Option<Far>> = Mutex::new(None);

fn far() -> std::sync::MutexGuard<'static, Option<Far>> {
    match FAR.lock() {
        Ok(far) => far,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// Text for a JSON string: what these words can hold is plain, so anything else becomes a space.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        out.push(if c == '"' || c == '\\' || (c as u32) < 32 { ' ' } else { c });
    }
    out
}

fn tell(far: &mut Far) {
    let now = far.began.elapsed().as_secs_f64();
    far.told = now;
    let line = format!(
        "{{\"station\": \"{}\", \"part\": \"{}\", \"lists\": {}, \"asked\": {}, \"done\": {}, \"outside\": {}, \"first\": \"{}\", \"seconds\": {:.1}, \"ended\": {}}}\n",
        plain(&far.station), plain(&far.part), far.lists, far.asked, far.done, far.outside, plain(&far.first), now, far.ended
    );
    // A reader never sees half a line: the file is made beside and then put in its place. A failure here is nobody's fault but the
    // reader's, so the station goes on.
    let beside = format!("{}.part", far.path);
    if std::fs::write(beside.as_str(), line.as_bytes()).is_ok() {
        let _ = std::fs::rename(beside.as_str(), far.path.as_str());
    }
}

/// Starts to count, if the environment asks for it.
pub fn begin(station: &str) {
    let path = match std::env::var("KIRCHHOFF_PROGRESS") {
        Ok(path) if path.len() > 0 => path,
        _ => return,
    };
    let mut new = Far {
        path, station: String::from(station), began: Instant::now(), told: 0.0, part: String::new(), lists: 0, asked: 0, done: 0, outside: 0,
        first: String::new(), ended: false,
    };
    tell(&mut new);
    *far() = Some(new);
    ON.store(true, Ordering::SeqCst);
}

/// Whether a run outside its limit is news from here on.
pub fn judged(yes: bool) {
    JUDGED.store(yes, Ordering::SeqCst);
}

/// A list of runs is about to start.
pub fn list(part: &str, count: usize) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    if let Some(far) = &mut *far() {
        far.part = String::from(part);
        far.lists += 1;
        far.asked += count;
        tell(far);
    }
}

/// One run is done. `outside` says in words what was outside its limit, if anything was.
pub fn ran(outside: Option<String>) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let news = JUDGED.load(Ordering::SeqCst);
    if let Some(far) = &mut *far() {
        far.done += 1;
        let mut now = far.began.elapsed().as_secs_f64() - far.told > BETWEEN;
        if let Some(why) = outside {
            if news {
                far.outside += 1;
                if far.outside == 1 {
                    far.first = why;
                    now = true;
                }
            }
        }
        if now {
            tell(far);
        }
    }
}

/// The station has its answer.
pub fn end() {
    if let Some(far) = &mut *far() {
        far.ended = true;
        tell(far);
    }
}
