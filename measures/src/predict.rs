//! Does a measure go with an outcome, and does it say more than plain size does?
//!
//! Only items of one group are compared (the same task, or the same task and model), and only pairs whose outcomes
//! differ. The figure is the share of those pairs in which the item with the worse (greater) outcome has the greater
//! measure, a tie counting half: 0.5 is chance, 1 is always. For an outcome that is yes or no this is the area under
//! the curve; for a number, twice it less one is Kendall's tau with the outcome's ties left out (Somers' d).

use layout::Dice;
use pyjson::Value;

pub const DRAWS: usize = 2000;
/// Fewer groups than this with a pair to compare give no interval.
pub const FEWEST: usize = 5;
/// Two items have one size if their sizes differ by at most this share of the greater.
pub const NEAR: f64 = 0.1;

pub struct Item {
    pub group: String,
    pub outcome: f64,
    pub measures: Vec<(String, f64)>,
}

impl Item {
    fn get(&self, name: &str) -> Option<f64> {
        for (own, value) in &self.measures {
            if own.as_str() == name {
                return Some(*value);
            }
        }
        None
    }
}

/// Reads one row of a table. `None` if its outcome is missing.
pub fn item(row: &Value, outcome: &str, group: &Vec<String>) -> Result<Option<Item>, String> {
    let outcome = match row.get(outcome) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Bool(bad)) => if *bad { 1.0 } else { 0.0 },
        Some(other) => match pyjson::number(other) {
            Some(n) => n.float(),
            None => return Err(format!("the outcome {} is neither yes or no nor a number", pyjson::repr(other))),
        },
    };
    let mut name = String::new();
    for key in group {
        let Some(part) = row.get(key) else {
            return Err(format!("a row has no {}", key));
        };
        name.push_str(&pyjson::str_of(part));
        name.push('|');
    }
    let Some(fields) = row.get("m").and_then(|m| m.fields()) else {
        return Err(String::from("a row has no measures `m`"));
    };
    let mut measures = Vec::new();
    for (key, value) in fields {
        if let Some(n) = pyjson::number(value) {
            measures.push((key.clone(), n.float()));
        }
    }
    Ok(Some(Item { group: name, outcome, measures }))
}

/// Two items of a group, and which has the greater measure: 1 the first, 0 neither, -1 the second.
struct Pair {
    a: usize,
    b: usize,
    sign: i32,
}

pub struct Found {
    /// The share of pairs in which the worse item has the greater measure.
    pub share: f64,
    pub pairs: usize,
    pub groups: usize,
    /// 95 % by drawing whole groups again; `None` with too few groups.
    pub range: Option<(f64, f64)>,
    /// How often shuffled outcomes come as far from a half.
    pub p: f64,
}

pub struct Line {
    pub name: String,
    pub items: usize,
    pub all: Option<Found>,
    /// Among pairs of one size only: what is left once size is out of it.
    pub same_size: Option<Found>,
}

pub struct Report {
    pub items: usize,
    pub bad: usize,
    pub groups: usize,
    /// Groups in which at least two outcomes differ.
    pub mixed: usize,
    /// Whether every outcome is 0 or 1.
    pub yes_no: bool,
    pub size: String,
    pub lines: Vec<Line>,
}

fn share(pairs: &Vec<Pair>, outcome: &Vec<f64>) -> (f64, usize) {
    let (mut won, mut count) = (0.0, 0usize);
    for pair in pairs {
        let (a, b) = (outcome[pair.a], outcome[pair.b]);
        if a == b {
            continue;
        }
        count += 1;
        let agree = if a > b { pair.sign } else { -pair.sign };
        won += 0.5 + 0.5 * agree as f64;
    }
    (won, count)
}

fn found(groups: &Vec<Vec<Pair>>, outcome: &Vec<f64>, shuffled: &Vec<Vec<f64>>, seed: u64) -> Option<Found> {
    let mut each = Vec::new();
    let (mut won, mut count) = (0.0, 0usize);
    for pairs in groups {
        let (w, c) = share(pairs, outcome);
        if c > 0 {
            each.push((w, c));
            won += w;
            count += c;
        }
    }
    if count == 0 {
        return None;
    }
    let value = won / count as f64;
    let mut as_far = 0usize;
    for other in shuffled {
        let (mut w, mut c) = (0.0, 0usize);
        for pairs in groups {
            let (one, many) = share(pairs, other);
            w += one;
            c += many;
        }
        if c == 0 || (w / c as f64 - 0.5).abs() >= (value - 0.5).abs() - 1.0e-12 {
            as_far += 1;
        }
    }
    let range = if each.len() < FEWEST {
        None
    } else {
        let mut dice = Dice::new(seed ^ 0x5EED);
        let mut drawn = Vec::new();
        for _ in 0..DRAWS {
            let (mut w, mut c) = (0.0, 0usize);
            for _ in 0..each.len() {
                let (one, many) = each[dice.below(each.len())];
                w += one;
                c += many;
            }
            drawn.push(w / c as f64);
        }
        drawn.sort_by(|a, b| if a < b { core::cmp::Ordering::Less } else if a > b { core::cmp::Ordering::Greater } else { core::cmp::Ordering::Equal });
        Some((drawn[DRAWS / 40], drawn[DRAWS - 1 - DRAWS / 40]))
    };
    Some(Found { share: value, pairs: count, groups: each.len(), range, p: (as_far + 1) as f64 / (shuffled.len() + 1) as f64 })
}

/// Compares every measure with the outcome, the one named `size` first.
pub fn predict(items: &Vec<Item>, size: &str, seed: u64) -> Result<Report, String> {
    if items.is_empty() {
        return Err(String::from("no row has the outcome"));
    }
    let mut names: Vec<String> = Vec::new();
    names.push(String::from(size));
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut outcome = Vec::new();
    let mut i = 0;
    for item in items {
        for (name, _) in &item.measures {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        match groups.iter().position(|(name, _)| *name == item.group) {
            Some(at) => groups[at].1.push(i),
            None => {
                let mut first = Vec::new();
                first.push(i);
                groups.push((item.group.clone(), first));
            }
        }
        outcome.push(item.outcome);
        i += 1;
    }
    if !items.iter().any(|item| item.get(size).is_some()) {
        return Err(format!("no row has the size {}", size));
    }
    // The same shuffles serve every measure, so that their p-values stand beside each other.
    let mut dice = Dice::new(seed);
    let mut shuffled = Vec::new();
    for _ in 0..DRAWS {
        let mut other = outcome.clone();
        for (_, members) in &groups {
            let mut left = members.len();
            while left > 1 {
                let with = dice.below(left);
                left -= 1;
                other.swap(members[left], members[with]);
            }
        }
        shuffled.push(other);
    }
    let mut lines = Vec::new();
    for name in &names {
        let (mut every, mut alike) = (Vec::new(), Vec::new());
        for (_, members) in &groups {
            let (mut pairs, mut near) = (Vec::new(), Vec::new());
            let mut i = 0;
            while i < members.len() {
                let mut j = i + 1;
                while j < members.len() {
                    let (a, b) = (members[i], members[j]);
                    if let (Some(x), Some(y)) = (items[a].get(name), items[b].get(name)) {
                        let sign = if x > y { 1 } else if x < y { -1 } else { 0 };
                        pairs.push(Pair { a, b, sign });
                        if let (Some(p), Some(q)) = (items[a].get(size), items[b].get(size)) {
                            let most = if p > q { p } else { q };
                            if (p - q).abs() <= NEAR * most {
                                near.push(Pair { a, b, sign });
                            }
                        }
                    }
                    j += 1;
                }
                i += 1;
            }
            every.push(pairs);
            alike.push(near);
        }
        let count = items.iter().filter(|item| item.get(name).is_some()).count();
        lines.push(Line {
            name: name.clone(),
            items: count,
            all: found(&every, &outcome, &shuffled, seed),
            same_size: found(&alike, &outcome, &shuffled, seed),
        });
    }
    let mixed = groups.iter().filter(|(_, members)| members.iter().any(|m| outcome[*m] != outcome[members[0]])).count();
    Ok(Report {
        items: items.len(),
        bad: outcome.iter().filter(|x| **x > 0.0).count(),
        groups: groups.len(),
        mixed,
        yes_no: outcome.iter().all(|x| *x == 0.0 || *x == 1.0),
        size: String::from(size),
        lines,
    })
}

/// Holm's correction for having tried this many: each p as it stands after it, in the order given.
pub fn holm(ps: &Vec<f64>) -> Vec<f64> {
    let mut order: Vec<usize> = (0..ps.len()).collect();
    order.sort_by(|a, b| if ps[*a] < ps[*b] { core::cmp::Ordering::Less } else if ps[*a] > ps[*b] { core::cmp::Ordering::Greater } else { a.cmp(b) });
    let mut fixed = ps.clone();
    let mut most = 0.0;
    let mut rank = 0;
    for at in order {
        let p = ps[at] * (ps.len() - rank) as f64;
        if p > most {
            most = p;
        }
        fixed[at] = if most > 1.0 { 1.0 } else { most };
        rank += 1;
    }
    fixed
}
