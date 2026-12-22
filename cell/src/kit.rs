//! The kit as it arrives: whether every row of the product's bill is in one line of it, whether somebody offers each
//! line in its state, and what the drawing itself says about putting it together. The geometry is the product
//! designer's (`cell-solids.json`), in millimetres in the shop's frame.

use crate::{figure, figures, finding, Finding};
use place::value::{fixed, i, obj, s, Value};

fn in_revision(row: &Value, rev: &str) -> bool {
    for r in row.at("revisions").list() {
        if r.text() == rev {
            return true;
        }
    }
    false
}

/// The first field of each row of the product's bill, once each.
pub fn bill_items(csv: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut first = true;
    for line in csv.lines() {
        if first {
            first = false;
            continue;
        }
        let mut parts = line.split('"');
        let _ = parts.next();
        if let Some(name) = parts.next() {
            let name = String::from(name);
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// The accounts of one revision: each bill row in exactly one line, each line offered, and each line fully said.
pub fn accounts(kit: &Value, vendors: &Value, csv: &str, rev: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut missing = Vec::new();
    let mut twice = Vec::new();
    for item in bill_items(csv) {
        let mut n = 0;
        for l in kit.at("lines").list() {
            if in_revision(l, rev) {
                for c in l.at("covers").list() {
                    if c.text() == item.as_str() {
                        n += 1;
                    }
                }
            }
        }
        let extra = kit.at("bill_extra").list().iter().any(|e| e.text() == item.as_str());
        if n == 0 && !extra {
            missing.push(item.clone());
        }
        if n > 1 {
            twice.push(item.clone());
        }
    }
    out.push(finding(&format!("{}: rows of the product's bill that no line of the kit holds", rev), missing.join(", "), String::from("none"), missing.len() == 0));
    out.push(finding(&format!("{}: rows of the bill that two lines hold", rev), twice.join(", "), String::from("none"), twice.len() == 0));
    let mut unsold = Vec::new();
    let mut unsaid = Vec::new();
    for l in kit.at("lines").list() {
        if !in_revision(l, rev) {
            continue;
        }
        let sold = vendors.at("offers").list().iter().any(|o| o.at("item").text() == l.at("item").text() && o.at("state").text() == l.at("state").text());
        if !sold {
            unsold.push(format!("{} as {}", l.at("item").text(), l.at("state").text()));
        }
        for key in ["what", "state", "by", "pack", "record", "check", "hold", "source"] {
            if !l.has(key) || l.at(key).text().len() == 0 {
                unsaid.push(format!("{}: {}", l.at("id").text(), key));
            }
        }
        let mark = l.at("mark").text();
        if mark != "K" && mark != "E" && mark != "?" {
            unsaid.push(format!("{}: mark", l.at("id").text()));
        }
    }
    out.push(finding(&format!("{}: lines that no simulated seller offers in that state", rev), unsold.join(", "), String::from("none"), unsold.len() == 0));
    out.push(finding(&format!("{}: things a line leaves unsaid", rev), unsaid.join(", "), String::from("none"), unsaid.len() == 0));
    out
}

/// What the cell meets with a revision: lines, loose pieces, and the work that needs six directions or two hands.
pub struct Load {
    pub lines: i64,
    pub loose: i64,
    pub steps: i64,
    pub from_above: i64,
    pub two_hands: i64,
    pub most_dof: i64,
}

pub fn load(kit: &Value, rev: &str) -> Load {
    let mut l = Load { lines: 0, loose: 0, steps: 0, from_above: 0, two_hands: 0, most_dof: 0 };
    for row in kit.at("lines").list() {
        if in_revision(row, rev) {
            l.lines += 1;
            l.loose += row.at("loose").int();
        }
    }
    for op in kit.at("operations").list() {
        if in_revision(op, rev) {
            l.steps += 1;
            if op.at("dof").int() <= 4 {
                l.from_above += 1;
            }
            if op.at("hands").int() > 1 {
                l.two_hands += 1;
            }
            if op.at("dof").int() > l.most_dof {
                l.most_dof = op.at("dof").int();
            }
        }
    }
    l
}

fn span(row: &Value, axis: &str) -> (f64, f64) {
    let v = row.at(axis).nums();
    (v[0], v[1])
}

fn prism<'a>(solids: &'a Value, body: &str, what: &str) -> &'a Value {
    for p in solids.at(body).at("prisms").list() {
        if p.at("what").text() == what {
            return p;
        }
    }
    panic!("the solids have no {}", what)
}

/// The gap in plan between two boxes; below zero where they overlap.
fn apart(a: &Value, b: &Value) -> f64 {
    let (ax, bx, ay, by) = (span(a, "x"), span(b, "x"), span(a, "y"), span(b, "y"));
    let dx = f64::max(bx.0 - ax.1, ax.0 - bx.1);
    let dy = f64::max(by.0 - ay.1, ay.0 - by.1);
    if dx > 0.0 && dy > 0.0 {
        (dx * dx + dy * dy).sqrt()
    } else {
        f64::max(dx, dy)
    }
}

/// The tightest place that a pedestal passes on its way down: the gap, the part, and how high the lid is then.
pub fn tightest(solids: &Value) -> (f64, String, f64) {
    let mut best = (f64::MAX, String::new(), 0.0);
    for p in solids.at("lid").at("prisms").list() {
        if p.at("what").text() != "a pedestal" {
            continue;
        }
        let foot = span(p, "z").0;
        for part in solids.at("parts").list() {
            let top = span(part, "z").1;
            let gap = apart(p, part);
            if top > foot && gap >= 0.0 && gap < best.0 {
                best = (gap, String::from(part.at("part").text()), top - foot);
            }
        }
    }
    best
}

/// The highest that the lid still is when a pedestal first comes beside a part nearer than `gap`: a guide has to act by then.
pub fn guide_from(solids: &Value, gap: f64) -> f64 {
    let mut high = 0.0;
    for p in solids.at("lid").at("prisms").list() {
        if p.at("what").text() != "a pedestal" {
            continue;
        }
        let foot = span(p, "z").0;
        for part in solids.at("parts").list() {
            let rise = span(part, "z").1 - foot;
            let g = apart(p, part);
            if rise > high && g >= 0.0 && g < gap {
                high = rise;
            }
        }
    }
    high
}

/// How far the lid lifts straight up while its earth wire is bolted at both ends, and how far apart the two rings are
/// when the lid stands on its right edge.
pub fn wire(kit: &Value, solids: &Value) -> (f64, f64, f64) {
    let long = figure(kit, "figures", "lid_wire") + 2.0 * figure(kit, "figures", "ring_reach");
    let in_from_end = figure(kit, "figures", "stud_ring");
    let pocket = span(prism(solids, "base", "the pocket"), "x").1;
    let mut earth = Vec::new();
    for e in solids.at("ends").list() {
        if e.at("what").text() == "earth" {
            earth = e.at("at").nums();
        }
    }
    let (ex, ey, ez) = (pocket - (figure(kit, "figures", "earth_stud") - in_from_end), earth[1], earth[2]);
    let stud = figures(kit, "figures", "lid_stud_at");
    let lid_in = solids.at("lid_in").num();
    let down = figure(kit, "figures", "lid_stud") - in_from_end;
    let flat = (stud[0] - ex) * (stud[0] - ex) + (stud[1] - ey) * (stud[1] - ey);
    let lift = (long * long - flat).sqrt() - (lid_in - down - ez);
    // On its right edge, with its underside to the box: what was in from the edge is now up from it.
    let edge = span(prism(solids, "lid", "the lid's outline"), "x").1;
    let (sx, sz) = (edge - down, lid_in + (edge - stud[0]));
    let open = ((sx - ex) * (sx - ex) + (stud[1] - ey) * (stud[1] - ey) + (sz - ez) * (sz - ez)).sqrt();
    (long, lift, open)
}

/// What the drawing says about putting it together. A finding that does not hold is about the design, not a robot.
pub fn drawing(kit: &Value, cell: &Value, solids: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    let mm = |x: f64| format!("{} mm", fixed(x, 1));
    let (long, lift, open) = wire(kit, solids);
    let tool = figure(kit, "figures", "nut_tool");
    out.push(finding("how far the lid lifts straight up with its earth wire bolted at both ends, for a nut runner to come in under it", mm(lift), format!("at least {}", mm(tool)), lift >= tool));
    out.push(finding("the two rings of that wire when the lid stands on its right edge, as a person would hold it", format!("{} apart", mm(open)), format!("at most {}, the wire and its rings", mm(long)), open <= long));
    let fit = figures(kit, "figures", "fitting_body");
    let pocket = span(prism(solids, "base", "the pocket"), "y").1;
    let board = solids.at("board");
    let edge = board.at("at").nums()[1] + board.at("size").nums()[1];
    let over = edge - (pocket - fit[1]);
    out.push(finding("how far the panel connectors reach over the board's edge, if they are in the wall before the board goes in", mm(over), String::from("0 mm, for the board to go straight down"), over <= 0.0));
    let (gap, part, high) = tightest(solids);
    let margin = figure(cell, "foam", "margin") * 1000.0;
    out.push(finding(&format!("the tightest gap that a pedestal under the lid passes, beside {}", part), format!("{}, while the lid is still {} up", mm(gap), mm(high)), format!("more than the {} that the gasket allows", mm(margin)), gap > margin));
    let pin = figures(cell, "locating", "pin_up");
    let pin = (pin[0] + pin[1]) * 1000.0;
    let reach = (figure(cell, "locating", "pin_r") + figure(cell, "locating", "pin_gap") - figure(cell, "locating", "pin_tip_r")) * 1000.0;
    let from = guide_from(solids, reach);
    out.push(finding(&format!("the height at which a guide has to act, to bring in a lid that is {} off", mm(reach)), mm(from), format!("at most the {} of a pin in the rim", mm(pin)), from <= pin));
    let (wx, wy) = (span(prism(solids, "base", "the walls' outside"), "x"), span(prism(solids, "base", "the walls' outside"), "y"));
    let round = 2.0 * ((wx.1 - wx.0) + (wy.1 - wy.0));
    let force = round * figure(cell, "foam", "width") * 1000.0 * figure(kit, "figures", "foam_pressure") / 1000.0;
    let weight = solids.at("lid").at("mm3").num() * figure(kit, "figures", "density") / 1.0e6 * 9.81;
    out.push(finding("the force that squeezes the gasket, by the maker's figure at 25 %", format!("{} N; the lid weighs {} N", fixed(force, 0), fixed(weight, 1)), String::from("more than an arm lifts: the screws have to pull the lid down"), force > 49.0));
    out
}

/// One revision's kit for so many units, as the lines of a call to `quote`: each item in the state that the kit names,
/// and never fewer than its seller's least count.
pub fn order_lines(kit: &Value, vendors: &Value, rev: &str, units: i64) -> Value {
    let mut out = Vec::new();
    for l in kit.at("lines").list() {
        if !in_revision(l, rev) {
            continue;
        }
        let mut count = l.at("count").int() * units;
        for o in vendors.at("offers").list() {
            if o.at("item").text() == l.at("item").text() && o.at("state").text() == l.at("state").text() && count < o.at("moq").int() {
                count = o.at("moq").int();
            }
        }
        out.push(obj(vec![("item", s(l.at("item").text())), ("state", s(l.at("state").text())), ("count", i(count))]));
    }
    obj(vec![("lines", Value::List(out))])
}

fn inside(x: &Value) -> Vec<(String, Value)> {
    match x {
        Value::Obj(fields) => fields.clone(),
        _ => Vec::new(),
    }
}

/// Where two device files differ: the key, or the key and the one under it.
pub fn differences(a: &Value, b: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (left, right) in [(a, b), (b, a)] {
        for (key, x) in left.fields() {
            let nothing = Value::Null;
            let y = right.get(key).unwrap_or(&nothing);
            if x.equals(y) {
                continue;
            }
            let whole = inside(x).len() == 0 || inside(y).len() == 0;
            let mut places = Vec::new();
            if whole {
                places.push(key.clone());
            }
            for (under, z) in &inside(x) {
                if !whole && !z.equals(y.get(under).unwrap_or(&nothing)) {
                    places.push(format!("{} {}", key, under));
                }
            }
            for p in places {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// Revision B is the same circuit as A: the files differ only where the kit's facts say so, and the parts that changed
/// sit on the same nets by the same pins.
pub fn same_circuit(kit: &Value, a: &Value, b: &Value) -> Vec<Finding> {
    let facts = kit.at("devices");
    let mut may = Vec::new();
    for x in facts.at("apart").list() {
        may.push(String::from(x.text()));
    }
    let found = differences(a, b);
    let mut wrong = Vec::new();
    for x in &found {
        if !may.contains(x) {
            wrong.push(x.clone());
        }
    }
    let mut idle = Vec::new();
    for x in &may {
        if !found.contains(x) {
            idle.push(x.clone());
        }
    }
    let mut moved = Vec::new();
    for x in facts.at("same_nets").list() {
        let (p, q) = (a.at("parts").at(x.text()).at("pins"), b.at("parts").at(x.text()).at("pins"));
        if inside(p).len() == 0 || !p.equals(q) {
            moved.push(String::from(x.text()));
        }
    }
    vec![
        finding("places where the two device files differ and may not", wrong.join(", "), String::from("none"), wrong.len() == 0),
        finding("places named as different that are the same", idle.join(", "), String::from("none"), idle.len() == 0),
        finding("changed parts that sit on other nets or by other pins", moved.join(", "), String::from("none"), moved.len() == 0),
    ]
}
