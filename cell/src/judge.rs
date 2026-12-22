//! The judge of the cell's trials. It reads the raw end state that run.py wrote (where the lid's corners are in the
//! base's own frame, and each screw's turns, torque and head) and says what passed, why the rest failed, and where the
//! cause lies. The cause is found by experiment, not by opinion: the same arm, with the same error, and another way of
//! guiding the lid; then another arm, with the same guide and the same error.

use crate::{figure, figures};
use place::value::{fixed, Value};

pub struct Bars {
    pub gasket: f64,
    pub closed: f64,
    pub head: f64,
    pub torque: Vec<f64>,
    pub turns: Vec<f64>,
    pub screws: usize,
}

pub fn bars(cell: &Value) -> Bars {
    Bars {
        gasket: figure(cell, "judge", "gasket"),
        closed: figure(cell, "judge", "closed"),
        head: figure(cell, "judge", "head"),
        torque: figures(cell, "judge", "torque"),
        turns: figures(cell, "judge", "turns"),
        screws: 8,
    }
}

/// What a trial says when the arm cannot get to the plan's first pose. It is the arm's own limit, whatever the error.
const SHORT: &str = "the arm does not reach the lid in its tray";

/// Why a trial failed, or None if it passed. The first reason in the order of the work.
pub fn fault(row: &Value, bars: &Bars) -> Option<String> {
    if row.has("broke") {
        if row.at("broke").text().contains("does not start where the plan does") {
            return Some(String::from(SHORT));
        }
        return Some(String::from("the scene broke"));
    }
    let lid = row.at("lid").text();
    if lid == "dropped" {
        return Some(String::from("the lid was dropped"));
    }
    if lid == "stopped high" {
        return Some(String::from("the lid stopped high: it stands on a part or on the posts"));
    }
    if lid != "placed" {
        return Some(format!("the lid: {}", lid));
    }
    let full = row.at("asked").text() == "full";
    if full {
        if let Some(why) = screws(row.at("screws"), "head_off_lid_mm", bars) {
            return Some(why);
        }
    }
    let mut off = 0.0;
    let mut up: f64 = 0.0;
    for c in row.at("end").at("corners_mm").list() {
        let c = c.nums();
        for d in [c[0].abs(), c[1].abs()] {
            if d > off {
                off = d;
            }
        }
        if c[2].abs() > up {
            up = c[2].abs();
        }
    }
    if off > bars.gasket {
        return Some(String::from("the gasket lies on the hard stop"));
    }
    if full && up > bars.closed {
        return Some(String::from("the lid is not down on its stop"));
    }
    None
}

/// Why the lid's screws are not all home, or None if they are.
pub fn screws(list: &Value, off: &str, bars: &Bars) -> Option<String> {
    if list.list().len() != bars.screws {
        return Some(format!("{} of {} screws were tried", list.list().len(), bars.screws));
    }
    for s in list.list() {
        if !s.at("started").truth() {
            return Some(String::from("a screw did not find its thread"));
        }
        let (torque, turns) = (s.at("torque_nm").num(), s.at("turns").num());
        if s.at("why").text().len() > 0 || torque < bars.torque[0] || torque > bars.torque[1] {
            return Some(String::from("a screw did not get tight"));
        }
        if turns < bars.turns[0] || turns > bars.turns[1] {
            return Some(String::from("a screw got tight at the wrong depth"));
        }
        if s.at(off).num().abs() > bars.head {
            return Some(String::from("a screw's head stands off the lid"));
        }
    }
    None
}

pub struct Cell {
    pub arm: String,
    pub way: String,
    pub asked: String,
    pub mm: f64,
    pub tried: i64,
    pub passed: i64,
    pub why: Vec<(String, i64)>,
    pub cured: i64,
    pub others: i64,
}

fn same(a: &Value, b: &Value) -> bool {
    a.at("asked").text() == b.at("asked").text() && a.at("mm").num() == b.at("mm").num() && a.at("seed").int() == b.at("seed").int()
}

/// Every trial, gathered by arm, way and error. `cured` counts the failures that the same arm, with the same error, does
/// not have when the lid is guided another way, and `others` those that another arm does not have in the same case.
pub fn table(rows: &Vec<Value>, bars: &Bars) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    for r in rows {
        let (arm, way, asked, mm) = (r.at("arm").text(), r.at("way").text(), r.at("asked").text(), r.at("mm").num());
        let mut at = None;
        let mut k = 0;
        while k < out.len() {
            if out[k].arm == arm && out[k].way == way && out[k].asked == asked && out[k].mm == mm {
                at = Some(k);
            }
            k += 1;
        }
        let k = match at {
            Some(k) => k,
            None => {
                out.push(Cell { arm: String::from(arm), way: String::from(way), asked: String::from(asked), mm, tried: 0, passed: 0, why: Vec::new(), cured: 0, others: 0 });
                out.len() - 1
            }
        };
        out[k].tried += 1;
        match fault(r, bars) {
            None => out[k].passed += 1,
            Some(why) => {
                let mut seen = false;
                for w in out[k].why.iter_mut() {
                    if w.0 == why {
                        w.1 += 1;
                        seen = true;
                    }
                }
                if !seen {
                    out[k].why.push((why, 1));
                }
                if rows.iter().any(|o| o.at("arm").text() == arm && o.at("way").text() != way && same(o, r) && fault(o, bars).is_none()) {
                    out[k].cured += 1;
                }
                if rows.iter().any(|o| o.at("arm").text() != arm && o.at("way").text() == way && same(o, r) && fault(o, bars).is_none()) {
                    out[k].others += 1;
                }
            }
        }
    }
    out
}

impl Cell {
    /// Where the cause lies.
    pub fn cause(&self) -> String {
        let failed = self.tried - self.passed;
        if failed == 0 {
            String::from("")
        } else if self.why.iter().all(|w| w.0 == SHORT) {
            String::from("the arm: it is too short for this cell")
        } else if self.mm == 0.0 && self.others == 0 {
            String::from("the design: it fails in a perfect cell")
        } else if self.cured == failed {
            String::from("the design or the nest: the same arm passes with the same error when the lid is guided another way")
        } else if self.cured == 0 && self.others == failed {
            String::from("the arm: another arm passes in the same case")
        } else if self.cured == 0 {
            String::from("the arm or the cell: no way of guiding that was tried takes up this error")
        } else {
            format!("mixed: {} of {} are cured by another way of guiding", self.cured, failed)
        }
    }

    pub fn reasons(&self) -> String {
        let mut out = Vec::new();
        for (w, n) in &self.why {
            out.push(format!("{} ({})", w, n));
        }
        out.join("; ")
    }

    pub fn line(&self) -> String {
        format!("{:<6} {:<5} {:<5} {:>5} mm  {:>3} of {:<3} {}", self.arm, self.asked, self.way, fixed(self.mm, 2), self.passed, self.tried, self.reasons())
    }
}
