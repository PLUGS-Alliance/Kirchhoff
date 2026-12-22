//! Which robot arms can do the cell's work, by what their makers say. A figure that was not found is said to be not
//! known, and never counts as a pass.

use crate::{figure, figures};
use place::value::{fixed, Value};

pub struct Need {
    pub dof: i64,
    pub reach_mm: f64,
    pub payload_kg: f64,
    pub repeat_mm: f64,
    pub wrist_nm: f64,
}

/// What the lid and its screws ask of an arm, from the cell's own figures. The reach is the least that will do: over every
/// place on a 10 mm grid where the arm's foot could stand clear of the box, the tray and the screws, the shortest reach
/// that gets to the farthest of them. It is measured on the table, so an arm needs somewhat more than this.
pub fn need(cell: &Value, solids: &Value) -> Need {
    let lid = solids.at("lid").at("mm3").num() * 1.0e-9 * figure(cell, "contact", "lid_kg_m3");
    let tool = figure(cell, "vacuum", "tool_mass");
    let nest = figures(cell, "layout", "nest");
    let tray = figures(cell, "layout", "lid_tray");
    let stand = figures(cell, "layout", "screw_stand");
    let mut rows = Vec::new();
    let mut size = (0.0, 0.0);
    for p in solids.at("lid").at("prisms").list() {
        let (x, y) = (p.at("x").nums(), p.at("y").nums());
        if p.at("what").text() == "a lid screw's hole" {
            rows.push((nest[0] + (x[0] + x[1]) / 2000.0, nest[1] + (y[0] + y[1]) / 2000.0));
        }
        if p.at("what").text() == "the lid's outline" {
            size = (x[1] / 1000.0, y[1] / 1000.0);
        }
    }
    rows.push((tray[0] + size.0 / 2.0, tray[1] + size.1 / 2.0));
    rows.push((stand[0], stand[1]));
    rows.push((stand[0] + 0.105, stand[1]));
    // What the foot must stay clear of: the box and the lid's tray, and the stand of screws.
    let taken = [(nest[0], nest[1], size.0, size.1), (tray[0], tray[1], size.0, size.1), (stand[0], stand[1], 0.105, 0.0)];
    let mut least = f64::MAX;
    for i in -60..100 {
        for j in -60..100 {
            let (fx, fy) = (i as f64 * 0.01, j as f64 * 0.01);
            let stands = taken.iter().all(|t| fx < t.0 - FOOT || fx > t.0 + t.2 + FOOT || fy < t.1 - FOOT || fy > t.1 + t.3 + FOOT);
            if !stands {
                continue;
            }
            let mut far = 0.0;
            for (x, y) in &rows {
                let d = ((x - fx) * (x - fx) + (y - fy) * (y - fy)).sqrt();
                if d > far {
                    far = d;
                }
            }
            if far < least {
                least = far;
            }
        }
    }
    Need { dof: 4, reach_mm: least * 1000.0, payload_kg: lid + tool, repeat_mm: figure(cell, "foam", "margin") * 1000.0, wrist_nm: figure(cell, "driver", "torque") * 1.5 }
}

/// Half the width of an arm's foot, and the room round it, in metres.
const FOOT: f64 = 0.09;

pub struct Said {
    pub id: String,
    pub name: String,
    pub fails: Vec<String>,
    pub unknown: Vec<String>,
    pub notes: Vec<String>,
}

pub fn compare(arm: &Value, need: &Need) -> Said {
    let mut out = Said { id: String::from(arm.at("id").text()), name: String::from(arm.at("name").text()), fails: Vec::new(), unknown: Vec::new(), notes: Vec::new() };
    if arm.at("dof").int() < need.dof {
        out.fails.push(format!("{} degrees of freedom of the {} it takes", arm.at("dof").int(), need.dof));
    }
    if arm.at("dof").int() < 6 {
        out.notes.push(String::from("fewer than 6 degrees: no tilted board, no wires"));
    }
    for (key, what, unit, least, bar) in [("reach_mm", "reach", "mm", true, need.reach_mm), ("payload_kg", "payload", "kg", true, need.payload_kg), ("repeat_mm", "repeatability", "mm", false, need.repeat_mm), ("wrist_nm", "last joint", "N m", true, need.wrist_nm)] {
        let v = arm.at(key).at("value");
        if v.is_null() {
            out.unknown.push(String::from(what));
            continue;
        }
        let x = v.num();
        let good = if least { x >= bar } else { x <= bar };
        if !good {
            out.fails.push(format!("{} {} {} against {}", what, fixed(x, 2), unit, fixed(bar, 2)));
        }
    }
    match arm.at("endless").at("value") {
        Value::Bool(true) => out.notes.push(String::from("its last joint turns without end, so it could drive a screw itself")),
        Value::Bool(false) => out.notes.push(String::from("its last joint has a stop, so it needs a spindle for the screws")),
        _ => out.unknown.push(String::from("whether the last joint has a stop")),
    }
    out
}

impl Said {
    pub fn verdict(&self) -> String {
        if self.fails.len() > 0 {
            format!("no: {}", self.fails.join("; "))
        } else if self.unknown.len() > 0 {
            format!("not known: {}", self.unknown.join(", "))
        } else {
            String::from("yes, on paper")
        }
    }
}
