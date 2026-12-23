//! Whether each part's shape, made from its maker's drawing, sits on the land that the board has for it. This is a gate:
//! a part whose pins don't meet their own pads can't be built, however good its picture looks.

use crate::files::{length, Files};
use crate::findings::{least, most, Finding};
use drawing::design::Design;
use shape::agree::{seat, Land, LandPad, Most, Seat};
use shape::family::{length as amount, make, Fine, Made};

/// A part as its maker draws it, where the board holds it.
pub struct Sat {
    pub made: Made,
    pub seat: Seat,
}

fn mm(v: i64) -> f64 {
    v as f64 / 1.0e6
}

/// A footprint's pads and body, in millimetres, in the land's own frame.
pub fn land(design: &Design, footprint: usize) -> Land {
    let f = &design.footprints[footprint];
    let mut pads = Vec::new();
    for pad in &f.pads {
        pads.push(LandPad { pin: pad.pin.clone(), x: mm(pad.x), z: mm(pad.y), w: mm(pad.w), d: mm(pad.h), drill: mm(pad.drill) });
    }
    Land { pads, body: f.body.map(|(x0, y0, x1, y1)| (mm(x0), mm(y0), mm(x1), mm(y1))) }
}

/// How far apart the land's first two holes are, which is where soft leads are bent to.
fn pitch(land: &Land) -> f64 {
    if land.pads.len() < 2 {
        return 0.0;
    }
    let (a, b) = (&land.pads[0], &land.pads[1]);
    ((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z)).sqrt()
}

/// Makes one part of the board and lays it on its land. None for a part whose file holds no shape, or that isn't fitted.
pub fn sit(files: &Files, part: usize, fine: Fine) -> Result<Option<Sat>, String> {
    let one = &files.design.parts[part];
    let (Some(footprint), Some(_)) = (one.footprint, &one.place) else {
        return Ok(None);
    };
    let kind = files.type_of(&one.name)?;
    let file = files.part(kind)?;
    if file.has("body.form.fitted") && file.text("body.form.fitted")? == "no" {
        return Ok(None);
    }
    let here = land(&files.design, footprint);
    let made = match make(file, &one.value, pitch(&here), fine) {
        Ok(Some(made)) => made,
        Ok(None) => return Ok(None),
        Err(fault) => return Err(format!("{} ({}): {}", one.name, kind, fault)),
    };
    let over = |name: &str| -> f64 {
        match amount(file, &format!("body.form.greatest.{}", name)) {
            Ok(v) => v,
            Err(_) => 0.0,
        }
    };
    let grow = Most { lead: over("lead"), height: over("height"), grow_x: over("grow_x"), grow_z: over("grow_z") };
    let seat = seat(&made, &here, &grow);
    Ok(Some(Sat { made, seat }))
}

/// What the check says of every part: one line for each type, value and land, naming all the parts that share it.
pub fn check(files: &Files, fine: Fine) -> Result<(Vec<Finding>, Vec<String>), String> {
    let design = &files.design;
    let limit = |name: &str| -> Result<f64, String> { length(&files.limits, &format!("land.{}", name)) };
    let (on_least, toe_least, room_least) = (crate::files::share(&files.limits, "land.foot_on")?, limit("toe")?, limit("room")?);
    let (over_most, tall_most) = (limit("body_over")?, limit("height_over")?);
    let mut out = Vec::new();
    let mut notes = Vec::new();
    let mut groups: Vec<(String, usize, String, Vec<usize>)> = Vec::new();
    let mut p = 0;
    while p < design.parts.len() {
        let part = &design.parts[p];
        if let (Some(f), Some(_)) = (part.footprint, &part.place) {
            let kind = files.type_of(&part.name)?;
            // The value matters only to a type whose sizes go by it.
            let value = if files.part(kind)?.has("body.form.sizes") { part.value.clone() } else { String::new() };
            let mut found = false;
            for (k, g, v, all) in &mut groups {
                if k.as_str() == kind && *g == f && *v == value {
                    let list: &mut Vec<usize> = all;
                    list.push(p);
                    found = true;
                }
            }
            if !found {
                groups.push((String::from(kind), f, value, vec![p]));
            }
        }
        p += 1;
    }
    let (mut drawn, mut sister, mut stand, mut bare, mut none) = (0, 0, Vec::new(), Vec::new(), Vec::new());
    for (kind, footprint, _, all) in &groups {
        let file = files.part(kind)?;
        let mut names = Vec::new();
        for k in all {
            names.push(format!("part:{}", design.parts[*k].name));
        }
        let what = |text: &str| -> String { format!("{}: {}", kind, text) };
        if file.has("body.form.fitted") && file.text("body.form.fitted")? == "no" {
            bare.push(plain(&names));
            continue;
        }
        let Some(sat) = sit(files, all[0], fine)? else {
            none.push(plain(&names));
            // A part with no shape can't be judged, so it fails here and isn't passed over.
            out.push(most(names, &what("parts with no shape made from a drawing"), all.len() as f64, 0.0, "parts"));
            continue;
        };
        match file.text("body.form.basis") {
            Ok("drawing") => drawn += all.len(),
            Ok("sister") => sister += all.len(),
            _ => stand.push(plain(&names)),
        }
        let s = &sat.seat;
        let mut wrong = Vec::new();
        for (pad, pin) in &s.wrong {
            wrong.push(format!("pin {} on pad {}", pin, pad));
        }
        out.push(most(names.clone(), &what(&format!("pins that come down on another pin's pad{}{}", if wrong.len() > 0 { ": " } else { "" }, wrong.join(", "))), wrong.len() as f64, 0.0, "pins"));
        out.push(most(names.clone(), &what(&format!("pins with no pad under them{}{}", if s.off.len() > 0 { ": " } else { "" }, s.off.join(", "))), s.off.len() as f64, 0.0, "pins"));
        out.push(most(names.clone(), &what(&format!("pads that no pin comes down on{}{}", if s.empty.len() > 0 { ": " } else { "" }, s.empty.join(", "))), s.empty.len() as f64, 0.0, "pads"));
        if let Some((pin, share)) = &s.least_on {
            out.push(least(names.clone(), &what(&format!("the share of a foot that lies on its pad, at pin {}", pin)), 100.0 * share, 100.0 * on_least, "%"));
        }
        if let Some((pin, toe)) = &s.least_toe {
            out.push(least(names.clone(), &what(&format!("how far the pad reaches past the foot's end, at pin {}", pin)), *toe, toe_least, "mm"));
        }
        if let Some((pin, room)) = &s.least_room {
            out.push(least(names.clone(), &what(&format!("the room between the hole and the greatest lead, less twice how far the lead is off the hole's middle, at pin {}", pin)), *room, room_least, "mm"));
        }
        if let Some((need, has)) = sat.made.bent {
            out.push(least(names.clone(), &what("the pitch that the leads are bent to, against the least that the maker's drawing allows"), has, need, "mm"));
        }
        out.push(most(names.clone(), &what("how far the greatest body stands out past the outline that the board's checks use"), s.over, over_most, "mm"));
        let land_tall = length(&files.device, &format!("lands.{}.height", design.footprints[*footprint].name));
        if let Ok(tall) = land_tall {
            let grown = match amount(file, "body.form.greatest.height") {
                Ok(v) => v,
                Err(_) => 0.0,
            };
            out.push(most(names.clone(), &what("how far the greatest part stands above the height that the land gives"), sat.made.hi.y + grown - tall, tall_most, "mm"));
        }
    }
    notes.push(format!("{} parts drawn from the drawing of the part that is ordered, {} from the drawing of a sister part", drawn, sister));
    notes.push(format!("stand-ins, with no drawing read: {}", if stand.len() > 0 { stand.join(" ") } else { String::from("none") }));
    notes.push(format!("bare holes, with no part fitted: {}", if bare.len() > 0 { bare.join(" ") } else { String::from("none") }));
    notes.push(format!("no shape at all: {}", if none.len() > 0 { none.join(" ") } else { String::from("none") }));
    Ok((out, notes))
}

/// The parts' names without the word that says what they are.
fn plain(names: &Vec<String>) -> String {
    let mut out = Vec::new();
    for name in names {
        out.push(String::from(name.trim_start_matches("part:")));
    }
    out.join(" ")
}

/// Each kind of part once: what its shape was made from, and how its size compares with KiCad's model of it, over the
/// leads and above the board. Returns the table, and what it says in a line.
pub fn beside(files: &Files, placed: &Vec<crate::glb::Placed>, found: &Vec<Finding>) -> Result<(String, String), String> {
    use crate::findings::quote;
    let design = &files.design;
    let thick = crate::files::mm(&files.device, "box.board")?;
    let mut rows: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let (mut both, mut far, mut alone) = (0, Vec::new(), Vec::new());
    let mut n = 0;
    while n < design.parts.len() {
        let one = &design.parts[n];
        n += 1;
        let kind = files.type_of(&one.name)?;
        let key = if files.part(kind)?.has("body.form.sizes") { format!("{} {}", kind, one.value) } else { String::from(kind) };
        if seen.iter().any(|s| *s == key) {
            continue;
        }
        let (Some(place), Some(sat)) = (&one.place, sit(files, n - 1, Fine { per: 3, wire: 6, through: 2.2, edge: 1.0 })?) else {
            continue;
        };
        seen.push(key.clone());
        let file = files.part(kind)?;
        let spot = crate::parts::Spot { x: place.x as f64 / 1.0e6, z: place.y as f64 / 1.0e6, turns: place.turns, top: thick };
        let (mut lo, mut hi) = ([f64::MAX; 3], [-f64::MAX; 3]);
        for prim in &sat.made.work.prims {
            let mut k = 0;
            while k + 2 < prim.pos.len() {
                let q = spot.at(crate::geom::p(prim.pos[k] + sat.seat.dx, prim.pos[k + 1], prim.pos[k + 2] + sat.seat.dz));
                k += 3;
                let mut axis = 0;
                for v in [q.x, q.y, q.z] {
                    lo[axis] = if v < lo[axis] { v } else { lo[axis] };
                    hi[axis] = if v > hi[axis] { v } else { hi[axis] };
                    axis += 1;
                }
            }
        }
        let text = |path: &str| -> String { String::from(file.text(path).unwrap_or("")) };
        let mut kicad = String::from("null");
        for other in placed {
            if other.name == one.name {
                let b = &other.bounds;
                let (dx, dz, dy) = ((hi[0] - lo[0]) - (b.hi.x - b.lo.x), (hi[2] - lo[2]) - (b.hi.z - b.lo.z), hi[1] - b.hi.y);
                let off = [((hi[0] + lo[0]) - (b.hi.x + b.lo.x)) / 2.0, ((hi[2] + lo[2]) - (b.hi.z + b.lo.z)) / 2.0];
                kicad = format!("{{\"longer_x\": {}, \"longer_y\": {}, \"taller\": {}, \"middle_off\": [{}, {}]}}", round(dx), round(dz), round(dy), round(off[0]), round(off[1]));
                both += 1;
                if dx.abs() > 1.0 || dz.abs() > 1.0 || dy.abs() > 1.0 {
                    far.push(String::from(kind));
                }
            }
        }
        if kicad.as_str() == "null" {
            alone.push(String::from(kind));
        }
        let fails = found.iter().filter(|f| !f.holds() && f.on.iter().any(|o| *o == format!("part:{}", one.name))).count();
        rows.push(format!("  {}: {{\"family\": {}, \"from\": {}, \"number\": {}, \"drawing\": {}, \"size\": [{}, {}, {}], \"fails\": {}, \"kicad\": {}}}",
            quote(&key), quote(&text("body.form.family")), quote(&text("body.form.basis")), quote(&text("body.form.read.number")), quote(&text("body.form.read.drawing")),
            round(hi[0] - lo[0]), round(hi[2] - lo[2]), round(hi[1] - thick), fails, kicad));
    }
    let said = if placed.len() == 0 {
        String::from("KiCad's models: not compared, since KiCad has not drawn this board here")
    } else {
        format!("KiCad has a model for {} of the {} shapes; more than 1 mm apart in some direction: {}; with no model: {}", both, seen.len(), if far.len() > 0 { far.join(", ") } else { String::from("none") }, if alone.len() > 0 { alone.join(", ") } else { String::from("none") })
    };
    Ok((format!("{{\n\"about\": \"What each part's shape was made from, its size in mm over its leads and above the board, how many of the land's checks it fails, and how much larger it is than KiCad's model. KiCad's model judges nothing.\",\n\"shapes\": {{\n{}\n}}\n}}\n", rows.join(",\n")), said))
}

fn round(v: f64) -> String {
    crate::pack::fixed(v, 2)
}
