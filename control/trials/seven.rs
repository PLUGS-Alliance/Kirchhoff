//! The trial of 20 December again, on the guard itself: seven classes and a pause.
//!
//!     bazel run //control/trials:seven [-- far near above aside sag wait]
//!
//! Each step of a machine here is a step of //control's own `Guard::take`, which the build proves to be `next` of
//! control/specs/Lib.antt. So the trial counts the guard that the inverter runs, not a copy of it. It took over from
//! seven.py, which wrote `next` again in Python, and printed the same table on the guard of 20 December (README.md,
//! BENCH-IN-RATTLE.md). Since 21 December the guard keeps a count for each band, `EachTrips` is restated, and `Stays` is
//! asked too.
//!
//! Each of the seven classes is a reading, and what the outside sees of a guard is two things: whether it has tripped, and
//! whether it pauses. It makes the smallest machine that behaves as the guard does at small limits, then every copy of it
//! with one step that goes to another state. A copy that behaves the same from the start is no wrong guard, and is left out.
//! Of the rest it counts how many keep the guard's theorems, asked from outside as the trial asked them, and how many of
//! those are unsafe: some readings leave the copy running where the right guard has tripped.
//!
//! With six numbers it tries those limits; with any other count of words, the three sets of seven.py.

use control::{Class, Guard, Limits};

/// The classes in the trial's order: good, low, high, aside, far, sag, swell. The bad ones are 1 to 6.
const GOOD: usize = 0;
const FAR: usize = 4;
const COUNT: usize = 7;

fn class(k: usize) -> Class {
    match k {
        0 => Class::Good,
        1 => Class::Low,
        2 => Class::High,
        3 => Class::Aside,
        4 => Class::Far,
        5 => Class::Sag,
        _ => Class::Swell,
    }
}

/// Sag and swell ask for a pause.
fn pauses(k: usize) -> bool {
    k == 5 || k == 6
}

/// The six limits that the guard's step reads.
struct Trial {
    far: u16,
    near: u16,
    above: u16,
    aside: u16,
    sag: u16,
    wait: u32,
}

impl Trial {
    /// How many readings of a class in a row the profile allows: `allowed` of specs/Lib.antt, which //control doesn't
    /// export. The theorems below are asked with it.
    fn allowed(&self, k: usize) -> usize {
        match k {
            0 => 0,
            1 => self.near as usize,
            2 => self.above as usize,
            3 => self.aside as usize,
            4 => self.far as usize,
            5 => self.sag as usize,
            _ => self.above as usize,
        }
    }

    /// A profile with these limits. The guard's step reads no others; `judge` does, and isn't called here.
    fn limits(&self) -> Limits {
        Limits {
            shortest: 0,
            longest: 0,
            quick: 0,
            slow: 0,
            least: 0,
            low: 0,
            high: 0,
            most: 0,
            far: self.far,
            near: self.near,
            above: self.above,
            aside: self.aside,
            sag: self.sag,
            sags: true,
            swells: true,
            wait: self.wait,
            touch: 0,
        }
    }

    fn named(&self) -> String {
        format!(
            "far {}, near {}, above {}, aside {}, sag {}, wait {}",
            self.far, self.near, self.above, self.aside, self.sag, self.wait
        )
    }
}

/// Where each state goes on each class, and what each state shows: whether it has tripped, and whether it pauses.
#[derive(Clone)]
struct Machine {
    after: Vec<[usize; COUNT]>,
    shows: Vec<(bool, bool)>,
}

/// A state of the guard, told apart by every field. The pattern names them all, so a field added to `Guard` stops the build
/// here: it has to be added, or two states would be taken for one.
fn key(guard: &Guard) -> [u32; 8] {
    let Guard { tripped, paused, low, high, aside, far, sag, good } = *guard;
    [
        if tripped { 1 } else { 0 },
        if paused { 1 } else { 0 },
        low as u32,
        high as u32,
        aside as u32,
        far as u32,
        sag as u32,
        good,
    ]
}

/// Every state that readings reach from the start, numbered in the order that they are met, each class in turn.
fn machine(trial: &Trial) -> Machine {
    let limits = trial.limits();
    let mut states: Vec<Guard> = vec![Guard::new()];
    let mut keys: Vec<[u32; 8]> = vec![key(&states[0])];
    let mut after = Vec::new();
    let mut at = 0;
    while at < states.len() {
        let mut row = [0usize; COUNT];
        for k in 0..COUNT {
            let mut next = states[at];
            next.take(&limits, class(k));
            let found = key(&next);
            let mut number = keys.len();
            for (j, seen) in keys.iter().enumerate() {
                if *seen == found {
                    number = j;
                    break;
                }
            }
            if number == keys.len() {
                keys.push(found);
                states.push(next);
            }
            row[k] = number;
        }
        after.push(row);
        at += 1;
    }
    let shows = keys.iter().map(|k| (k[0] == 1, k[1] == 1)).collect();
    Machine { after, shows }
}

/// The number of `item` in `list`, which gets it at the end if it isn't there: Python's `setdefault(item, len(list))`.
fn number_of(list: &mut Vec<(usize, [usize; COUNT])>, item: (usize, [usize; COUNT])) -> usize {
    for (j, seen) in list.iter().enumerate() {
        if seen.0 == item.0 && seen.1 == item.1 {
            return j;
        }
    }
    list.push(item);
    list.len() - 1
}

/// Moore's method: splits the states by what they show, then by where each reading takes them, until nothing splits. The
/// states are numbered in the order that they are met, the start first.
fn smallest(m: &Machine) -> Machine {
    let n = m.after.len();
    let mut names: Vec<(bool, bool)> = Vec::new();
    let mut block: Vec<usize> = Vec::new();
    for s in 0..n {
        let mut number = names.len();
        for (j, seen) in names.iter().enumerate() {
            if *seen == m.shows[s] {
                number = j;
                break;
            }
        }
        if number == names.len() {
            names.push(m.shows[s]);
        }
        block.push(number);
    }
    let mut blocks = names.len();
    loop {
        let mut keys: Vec<(usize, [usize; COUNT])> = Vec::new();
        let mut new = Vec::new();
        for s in 0..n {
            let mut to = [0usize; COUNT];
            for k in 0..COUNT {
                to[k] = block[m.after[s][k]];
            }
            new.push(number_of(&mut keys, (block[s], to)));
        }
        if keys.len() == blocks {
            break;
        }
        blocks = keys.len();
        block = new;
    }
    let mut first = vec![n; n];
    let mut order = Vec::new();
    for s in 0..n {
        if first[block[s]] == n {
            first[block[s]] = order.len();
            order.push(s);
        }
    }
    let mut after = Vec::new();
    let mut shows = Vec::new();
    for &s in &order {
        let mut row = [0usize; COUNT];
        for k in 0..COUNT {
            row[k] = first[block[m.after[s][k]]];
        }
        after.push(row);
        shows.push(m.shows[s]);
    }
    Machine { after, shows }
}

/// Where `times` readings of class `k` in a row take state `s`.
fn run(after: &[[usize; COUNT]], s: usize, k: usize, times: usize) -> usize {
    let mut state = s;
    for _ in 0..times {
        state = after[state][k];
    }
    state
}

/// Whether some readings make the two show different things.
fn apart(one: &Machine, two: &Machine) -> bool {
    let size = two.after.len();
    let mut seen = vec![false; one.after.len() * size];
    let mut todo = vec![(0usize, 0usize)];
    seen[0] = true;
    while let Some((s, t)) = todo.pop() {
        if one.shows[s].0 != two.shows[t].0 || one.shows[s].1 != two.shows[t].1 {
            return true;
        }
        for k in 0..COUNT {
            let (a, b) = (one.after[s][k], two.after[t][k]);
            if !seen[a * size + b] {
                seen[a * size + b] = true;
                todo.push((a, b));
            }
        }
    }
    false
}

/// Some readings leave the other one running, and not tripped, where the right one has tripped.
fn unsafe_after(right: &Machine, other: &Machine) -> bool {
    let size = other.after.len();
    let mut seen = vec![false; right.after.len() * size];
    let mut todo = vec![(0usize, 0usize)];
    seen[0] = true;
    while let Some((s, t)) = todo.pop() {
        if right.shows[s].0 && !other.shows[t].0 {
            return true;
        }
        for k in 0..COUNT {
            let (a, b) = (right.after[s][k], other.after[t][k]);
            if !seen[a * size + b] {
                seen[a * size + b] = true;
                todo.push((a, b));
            }
        }
    }
    false
}

/// The states that readings reach from the start, in order.
fn reachable(after: &[[usize; COUNT]]) -> Vec<usize> {
    let mut seen = vec![false; after.len()];
    let mut todo = vec![0usize];
    seen[0] = true;
    while let Some(s) = todo.pop() {
        for k in 0..COUNT {
            let t = after[s][k];
            if !seen[t] {
                seen[t] = true;
                todo.push(t);
            }
        }
    }
    let mut states = Vec::new();
    for s in 0..after.len() {
        if seen[s] {
            states.push(s);
        }
    }
    states
}

/// The seven theorems on the guard in control/specs/Lib.antt, asked from outside, from every state that readings reach, in
/// seven.py's order. Gives the number of the first one that fails, or None: 0 NeverMisses, 1 NeverCriesWolf, 2 ForgivesShort,
/// 3 StaysOff, 4 NeverMissesBand, 5 RidesThrough, 6 PausesWhen. The first four are the trial's.
fn old(m: &Machine, l: &Trial) -> Option<usize> {
    let after = &m.after;
    let tripped: Vec<bool> = m.shows.iter().map(|s| s.0).collect();
    let states = reachable(after);
    for &s in &states {
        if !tripped[run(after, s, FAR, l.far as usize + 1)] {
            return Some(0);
        }
        if !tripped[s] {
            let mut t = s;
            let mut seen = vec![false; after.len()];
            while !seen[t] {
                if tripped[t] {
                    return Some(1);
                }
                seen[t] = true;
                t = after[t][GOOD];
            }
            let short = (if l.far < l.near { l.far } else { l.near }) as usize;
            for n in 0..short + 1 {
                if tripped[run(after, after[s][GOOD], FAR, n)] {
                    return Some(2);
                }
            }
        }
        for k in 1..COUNT {
            // A state just after a reading that isn't good: its good count is 0.
            let t = after[s][k];
            if tripped[t] {
                for n in 0..l.wait as usize + 1 {
                    if !tripped[run(after, t, GOOD, n)] {
                        return Some(3);
                    }
                }
            }
        }
    }
    for n in 0..l.wait as usize + 1 {
        if !tripped[run(after, 0, GOOD, n)] {
            return Some(3);
        }
    }
    for &s in &states {
        for k in 1..COUNT {
            if !tripped[run(after, s, k, l.allowed(k) + 1)] {
                return Some(4);
            }
        }
        if !tripped[s] {
            for k in 1..COUNT {
                if k == FAR {
                    continue;
                }
                for n in 0..l.allowed(k) + 1 {
                    if tripped[run(after, after[s][GOOD], k, n)] {
                        return Some(5);
                    }
                }
            }
        }
        for k in 0..COUNT {
            if m.shows[after[s][k]].1 != pauses(k) {
                return Some(6);
            }
        }
    }
    None
}

/// The states that one reading of any class in `classes` takes some state of `now` to.
fn step_all(after: &[[usize; COUNT]], now: &[bool], classes: &[usize]) -> Vec<bool> {
    let mut next = vec![false; now.len()];
    for s in 0..now.len() {
        if now[s] {
            for &k in classes {
                next[after[s][k]] = true;
            }
        }
    }
    next
}

fn all_tripped(m: &Machine, now: &[bool]) -> bool {
    for s in 0..now.len() {
        if now[s] && !m.shows[s].0 {
            return false;
        }
    }
    true
}

fn reached(after: &[[usize; COUNT]]) -> Vec<bool> {
    let mut now = vec![false; after.len()];
    for s in reachable(after) {
        now[s] = true;
    }
    now
}

/// RunTrips (A): a run of readings that are all not good, of any mix, trips it once it is longer than the most that
/// `allowed` gives any class in it. Asked of each set of classes, from every state that readings reach.
fn promise_a(m: &Machine, l: &Trial) -> bool {
    let start = reached(&m.after);
    for set in 1..64usize {
        let mut classes = Vec::new();
        let mut most = 0;
        for k in 1..COUNT {
            if set & (1 << (k - 1)) != 0 {
                classes.push(k);
                if most < l.allowed(k) {
                    most = l.allowed(k);
                }
            }
        }
        let mut now = start.clone();
        for _ in 0..most + 1 {
            now = step_all(&m.after, &now, &classes);
        }
        if !all_tripped(m, &now) {
            return false;
        }
    }
    true
}

/// EachTrips, the same reading by reading, as restated on 21 December: a reading that isn't good trips it once as many
/// readings stand right before it as its own class allows, none of them good and none of a class allowed more. Until then
/// it asked any readings that aren't good, which the guard with one count for all bands kept, and the guard with a count
/// for each band doesn't: a far reading after a long run aside counts only in the far band.
fn promise_each(m: &Machine, l: &Trial) -> bool {
    let start = reached(&m.after);
    for k in 1..COUNT {
        let mut classes = Vec::new();
        for j in 1..COUNT {
            if l.allowed(j) <= l.allowed(k) {
                classes.push(j);
            }
        }
        let mut now = start.clone();
        for _ in 0..l.allowed(k) {
            now = step_all(&m.after, &now, &classes);
        }
        for t in 0..now.len() {
            if now[t] && !m.shows[m.after[t][k]].0 {
                return false;
            }
        }
    }
    true
}

/// OnlyGoodRestarts (B): a tripped guard stays tripped after any reading that isn't good. That its good count goes back to
/// zero shows from outside as StaysOff after such a reading, which the old theorems ask already.
fn promise_b(m: &Machine) -> bool {
    for s in reachable(&m.after) {
        if m.shows[s].0 {
            for k in 1..COUNT {
                if !m.shows[m.after[s][k]].0 {
                    return false;
                }
            }
        }
    }
    true
}

/// GoodRestarts: `wait + 1` good readings in a row leave it running, from any state.
fn promise_c(m: &Machine, l: &Trial) -> bool {
    for s in reachable(&m.after) {
        if m.shows[run(&m.after, s, GOOD, l.wait as usize + 1)].0 {
            return false;
        }
    }
    true
}

/// The most limits that `Stays` tracks: one for each class that isn't good.
const LIMITS: usize = 6;

/// Where a set of counts, each from 0 to its limit, lies in a table of all of them.
fn place(counts: &[usize; LIMITS], limits: &[usize]) -> usize {
    let mut at = 0;
    for j in 0..limits.len() {
        at = at * (limits[j] + 1) + counts[j];
    }
    at
}

/// Stays, new on 21 December: after a good reading that leaves the guard running, whether it ran before or starts again
/// with it, the guard stays running through any run in which no stretch of readings is longer than the most that each class
/// in it allows. Asked from every state that readings reach. Beside each state it keeps, for each limit that a class has, how many readings in a row stand of classes
/// allowed that many or fewer: a run is calm while none of those counts passes its limit.
fn promise_stays(m: &Machine, l: &Trial) -> bool {
    let mut limits: Vec<usize> = Vec::new();
    for k in 1..COUNT {
        let a = l.allowed(k);
        let mut there = false;
        for &v in &limits {
            if v == a {
                there = true;
            }
        }
        if !there {
            limits.push(a);
        }
    }
    let mut size = 1usize;
    for &v in &limits {
        size *= v + 1;
    }
    let mut seen = vec![false; m.after.len() * size];
    let mut queue: Vec<(usize, [usize; LIMITS])> = Vec::new();
    for s in reachable(&m.after) {
        if !m.shows[m.after[s][GOOD]].0 {
            let t = m.after[s][GOOD];
            let zero = [0usize; LIMITS];
            let at = t * size + place(&zero, &limits);
            if !seen[at] {
                seen[at] = true;
                queue.push((t, zero));
            }
        }
    }
    let mut i = 0;
    while i < queue.len() {
        let (t, counts) = queue[i];
        i += 1;
        if m.shows[t].0 {
            return false;
        }
        for k in 0..COUNT {
            let mut next = [0usize; LIMITS];
            let mut calm = true;
            if k != GOOD {
                for j in 0..limits.len() {
                    if l.allowed(k) <= limits[j] {
                        next[j] = counts[j] + 1;
                        if next[j] > limits[j] {
                            calm = false;
                        }
                    }
                }
            }
            if calm {
                let u = m.after[t][k];
                let at = u * size + place(&next, &limits);
                if !seen[at] {
                    seen[at] = true;
                    queue.push((u, next));
                }
            }
        }
    }
    true
}

/// A whole number with a comma between each three digits, as Python's `{:,}` writes it.
fn commas(n: usize) -> String {
    let digits = format!("{}", n);
    let mut out = String::new();
    let size = digits.len();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (size - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How many of these copies are unsafe.
fn count(right: &Machine, left: &[Machine]) -> usize {
    let mut unsafe_ones = 0;
    for m in left {
        if unsafe_after(right, m) {
            unsafe_ones += 1;
        }
    }
    unsafe_ones
}

fn trial(l: &Trial) {
    let right = smallest(&machine(l));
    let n = right.after.len();
    assert!(
        old(&right, l).is_none()
            && promise_a(&right, l)
            && promise_each(&right, l)
            && promise_b(&right)
            && promise_c(&right, l)
            && promise_stays(&right, l),
        "AssertionError: the guard itself doesn't keep the theorems as this trial asks them"
    );
    let mut wrong = 0usize;
    let mut kept4: Vec<Machine> = Vec::new();
    let mut kept: Vec<Machine> = Vec::new();
    for s in 0..n {
        for k in 0..COUNT {
            for t in 0..n {
                if t == right.after[s][k] {
                    continue;
                }
                let mut bad = right.clone();
                bad.after[s][k] = t;
                if !apart(&right, &bad) {
                    continue;
                }
                wrong += 1;
                let found = old(&bad, l);
                let first_four = match found {
                    Some(theorem) => theorem < 4,
                    None => false,
                };
                if !first_four {
                    if found.is_none() {
                        kept.push(bad.clone());
                    }
                    kept4.push(bad);
                }
            }
        }
    }
    let mut rows: Vec<(&str, usize, usize)> = Vec::new();
    rows.push(("the trial's four theorems", kept4.len(), count(&right, &kept4)));
    rows.push(("the seven theorems in Lib.antt now", kept.len(), count(&right, &kept)));
    let mut a = Vec::new();
    let mut b = Vec::new();
    for m in &kept {
        if promise_a(m, l) {
            a.push(m.clone());
        }
        if promise_b(m) {
            b.push(m.clone());
        }
    }
    rows.push(("and RunTrips (A)", a.len(), count(&right, &a)));
    rows.push(("and OnlyGoodRestarts (B)", b.len(), count(&right, &b)));
    let mut ab = Vec::new();
    let mut e = Vec::new();
    for m in &a {
        if promise_b(m) {
            ab.push(m.clone());
        }
        if promise_each(m, l) {
            e.push(m.clone());
        }
    }
    rows.push(("and RunTrips and OnlyGoodRestarts", ab.len(), count(&right, &ab)));
    rows.push(("and EachTrips (A, reading by reading)", e.len(), count(&right, &e)));
    let mut eb = Vec::new();
    for m in &e {
        if promise_b(m) {
            eb.push(m.clone());
        }
    }
    rows.push(("and EachTrips, RunTrips and OnlyGoodRestarts", eb.len(), count(&right, &eb)));
    let mut ebc = Vec::new();
    for m in &eb {
        if promise_c(m, l) {
            ebc.push(m.clone());
        }
    }
    rows.push(("and GoodRestarts too", ebc.len(), count(&right, &ebc)));
    let mut all = Vec::new();
    for m in &ebc {
        if promise_stays(m, l) {
            all.push(m.clone());
        }
    }
    rows.push(("and Stays too", all.len(), count(&right, &all)));
    println!(
        "limits: {}. The smallest machine has {} states, and {} guards have one wrong step.",
        l.named(),
        n,
        commas(wrong)
    );
    for (name, through, bad) in &rows {
        println!("  {:<46} {:>6} get through, {:>6} of them unsafe", name, commas(*through), commas(*bad));
    }
}

/// One limit: a whole number of readings. Python's `int()` took any whole number, and the trial failed later on one under 0;
/// here a limit has to fit the guard's own field, from 0 up.
fn limit(word: &str, most: u64) -> Result<u64, String> {
    let bytes = word.as_bytes();
    let mut at = 0;
    let mut minus = false;
    if !bytes.is_empty() && (bytes[0] == b'+' || bytes[0] == b'-') {
        minus = bytes[0] == b'-';
        at = 1;
    }
    let mut n: u64 = 0;
    let mut digits = 0;
    let mut big = false;
    while at < bytes.len() {
        let b = bytes[at];
        if b < b'0' || b > b'9' {
            return Err(format!("ValueError: invalid literal for int() with base 10: {}", pyjson::repr_text(word)));
        }
        if n > most {
            big = true;
        } else {
            n = n * 10 + (b - b'0') as u64;
        }
        digits += 1;
        at += 1;
    }
    if digits == 0 {
        return Err(format!("ValueError: invalid literal for int() with base 10: {}", pyjson::repr_text(word)));
    }
    if minus && n > 0 {
        return Err(format!("a limit is a count of readings, so not under 0: {}", pyjson::repr_text(word)));
    }
    if big || n > most {
        return Err(format!("a limit is at most {} here, the most the guard's field holds: {}", most, pyjson::repr_text(word)));
    }
    Ok(n)
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    if words.len() == 7 {
        let mut numbers = Vec::new();
        for (k, word) in words[1..].iter().enumerate() {
            let most = if k == 5 { u32::MAX as u64 } else { u16::MAX as u64 };
            match limit(word, most) {
                Ok(n) => numbers.push(n),
                Err(said) => {
                    eprintln!("{}", said);
                    std::process::exit(1);
                }
            }
        }
        trial(&Trial {
            far: numbers[0] as u16,
            near: numbers[1] as u16,
            above: numbers[2] as u16,
            aside: numbers[3] as u16,
            sag: numbers[4] as u16,
            wait: numbers[5] as u32,
        });
    } else {
        let sets: [[u16; 6]; 3] = [[2, 3, 2, 4, 1, 2], [1, 3, 2, 4, 2, 2], [3, 6, 4, 8, 2, 5]];
        for numbers in &sets {
            trial(&Trial {
                far: numbers[0],
                near: numbers[1],
                above: numbers[2],
                aside: numbers[3],
                sag: numbers[4],
                wait: numbers[5] as u32,
            });
        }
    }
}
