//! The checks that the 3D model feeds: whether the product fits together, and whether its bare live metal keeps the
//! board's own distances from the earthed box. Every limit is read: from the board's proved rules, from the product's
//! limits file, or from a part's file.

use crate::files::{count, mm, share, Files};
use crate::findings::{least, most, one, Finding};
use crate::geom::{apart, into, over, rod_into, rod_to_cube, Cube, P, Rod};
use crate::glb::Placed;
use crate::kicad::Model;
use crate::scene::{Role, Scene};
use board::{distance, Kind};

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Live => "live",
        Kind::Rectified => "rectified",
        Kind::Divided => "divided",
        Kind::Neutral => "neutral",
        Kind::Hot => "hot",
        Kind::Earth => "earth",
        Kind::Low => "low",
        Kind::Contact => "contact",
        Kind::Riding => "riding",
        Kind::Swing => "swing",
        Kind::Battery => "battery",
    }
}

/// How far apart two solids are through the air.
fn gap(a: &Cube, ar: &Option<Rod>, b: &Cube) -> f64 {
    match ar {
        Some(rod) => rod_to_cube(rod, b),
        None => apart(a, b),
    }
}

/// The air path between bare metal on one face of the board and earthed metal on the other: round the board's nearest
/// edge, since the board is solid between them.
fn round_the_edge(scene: &Scene, live: &Cube, earth: &Cube) -> f64 {
    let (w, h) = (scene.width, scene.height);
    let edges = [
        (live.lo.x, earth.lo.x),
        (w - live.hi.x, w - earth.hi.x),
        (live.lo.z, earth.lo.z),
        (h - live.hi.z, h - earth.hi.z),
    ];
    let mut least = f64::MAX;
    for (a, b) in edges {
        let a = if a > 0.0 { a } else { 0.0 };
        let b = if b > 0.0 { b } else { 0.0 };
        least = if a + b < least { a + b } else { least };
    }
    let up = if live.lo.y > scene.top { live.lo.y - scene.top } else if earth.lo.y > scene.top { earth.lo.y - scene.top } else { 0.0 };
    let down = if earth.hi.y < scene.below { scene.below - earth.hi.y } else if live.hi.y < scene.below { scene.below - live.hi.y } else { 0.0 };
    least + scene.board + up + down
}

/// The least air path round a sheet that lies between bare metal and earthed metal and reaches past one of them on every
/// side: round the sheet's edge, through its thickness, and on to the metal past the edge. None if no sheet lies so.
fn sheet_between(scene: &Scene, live: &Cube, earth: &Cube) -> Option<f64> {
    let tol = 0.1;
    let mut best: Option<f64> = None;
    for s in &scene.solids {
        if let Role::Sheet = s.role {
        } else {
            continue;
        }
        let c = &s.cube;
        let live_above = c.lo.y >= earth.hi.y - tol && c.hi.y <= live.lo.y + tol;
        let live_below = c.lo.y >= live.hi.y - tol && c.hi.y <= earth.lo.y + tol;
        if !live_above && !live_below {
            continue;
        }
        let thick = c.hi.y - c.lo.y;
        let mut path: f64 = 0.0;
        // How far the sheet reaches past a box on its narrowest side, and how far the box stands off the sheet.
        for (b, b_above) in [(earth, live_below), (live, live_above)] {
            let reach = less4(b.lo.x - c.lo.x, c.hi.x - b.hi.x, b.lo.z - c.lo.z, c.hi.z - b.hi.z);
            if reach < 0.0 {
                continue;
            }
            let off = if b_above { b.lo.y - c.hi.y } else { c.lo.y - b.hi.y };
            let off = if off > 0.0 { off } else { 0.0 };
            let round = thick + (reach * reach + off * off).sqrt();
            path = if round > path { round } else { path };
        }
        if path > 0.0 {
            best = match best {
                Some(b) if b >= path => Some(b),
                _ => Some(path),
            };
        }
    }
    best
}

/// Where a figure comes from.
fn source(file: &device::Device, path: &str) -> String {
    match file.at(path) {
        Ok(json::Json::List(items)) if items.len() == 3 => match &items[2] {
            json::Json::Text(text) => text.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

fn less4(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let ab = if a < b { a } else { b };
    let cd = if c < d { c } else { d };
    if ab < cd { ab } else { cd }
}

pub fn clearance(files: &Files, scene: &Scene) -> Result<Vec<Finding>, String> {
    let mut out = Vec::new();
    // For each thing that bare metal belongs to: its nearest earthed metal, by how much it misses its rule.
    let mut worst: Vec<(String, f64, f64, String, String)> = Vec::new();
    for live in &scene.solids {
        let kind = match live.role {
            Role::Live(kind) => kind,
            _ => continue,
        };
        let limit = distance(kind, Kind::Earth) as f64 / 1.0e6;
        for earth in &scene.solids {
            if let Role::Earth = earth.role {
            } else {
                continue;
            }
            // Far apart at a glance.
            if apart(&live.cube, &earth.cube) > limit + 1.0 {
                continue;
            }
            let above = live.cube.lo.y >= scene.top - 0.01 && earth.cube.hi.y <= scene.below + 0.01;
            let below = live.cube.hi.y <= scene.below + 0.01 && earth.cube.lo.y >= scene.top - 0.01;
            let mut d = if above || below { round_the_edge(scene, &live.cube, &earth.cube) } else { gap(&live.cube, &live.rod, &earth.cube) };
            if !live.hole {
                if let Some(g) = sheet_between(scene, &live.cube, &earth.cube) {
                    d = if g > d { g } else { d };
                }
            }
            let short = d - limit;
            let mut k = 0;
            while k < worst.len() && worst[k].0.as_str() != live.on.as_str() {
                k += 1;
            }
            let row = (live.on.clone(), d, limit, format!("{} to {}", live.name, earth.name), String::from(kind_name(kind)));
            if k == worst.len() {
                worst.push(row);
            } else if short < worst[k].1 - worst[k].2 {
                worst[k] = row;
            }
        }
    }
    for (on, d, limit, between, kind) in &worst {
        out.push(least(one(on), &format!("air between bare {} metal and the earthed box, nearest: {}", kind, between), *d, *limit, "mm"));
    }
    // Where a sheet is the insulation by itself.
    let through = mm(&files.limits, "insulation.through")?;
    let pad = files.part(files.product.text("pads.part")?)?;
    out.push(least(one("box"), "the gap pads' thickness, where bare metal lies on them over a block or under the lid", mm(pad, "body.thick")?, through, "mm"));
    if files.product.has("liner.part") {
        let liner = files.part(files.product.text("liner.part")?)?;
        out.push(least(one("box"), "the floor's liner, under the leads and the copper of the board's back", mm(liner, "body.thick")?, through, "mm"));
    }
    // The pads reach past their blocks by as much as the board's rules ask of anything to earth.
    let mut most_asked = 0.0;
    let kinds = [Kind::Live, Kind::Rectified, Kind::Divided, Kind::Neutral, Kind::Hot, Kind::Low, Kind::Contact, Kind::Riding, Kind::Swing, Kind::Battery];
    for k in kinds {
        let d = distance(k, Kind::Earth) as f64 / 1.0e6;
        most_asked = if d > most_asked { d } else { most_asked };
    }
    out.push(least(one("box"), "how far the gap pads reach past their blocks and pedestals", mm(&files.product, "pads.overhang")?, most_asked, "mm"));
    Ok(out)
}

pub fn fit(files: &Files, scene: &Scene, models: &Vec<Model>, mounts: usize, mount_notes: &Vec<String>) -> Result<Vec<Finding>, String> {
    let limits = &files.limits;
    let mut out = Vec::new();
    // The KiCad models' pads on the lands' pads, once for each type.
    let mut seen: Vec<String> = Vec::new();
    for m in models {
        let kind = String::from(files.type_of(&m.part)?);
        if seen.iter().any(|s| s.as_str() == kind.as_str()) {
            continue;
        }
        seen.push(kind.clone());
        out.push(most(vec![format!("type:{}", kind), format!("part:{}", m.part)], &format!("the land's pads that the middle of KiCad's {} pad misses, {} mm the farthest apart", m.footprint, device::amount::round(m.fit.worst, 2)), m.fit.off as f64, 0.0, "pieces"));
    }
    // The height that the heat station and the lid use, against the datasheet's.
    let off = share(limits, "fit.height_off")?;
    for (kind, file) in &files.parts {
        if !files.device.has(&format!("types.{}", kind)) || !file.has("body.height") {
            continue;
        }
        // A height that is only the land's own says nothing new.
        if source(file, "body.height").starts_with("kicad-lands") {
            continue;
        }
        let land = files.device.text(&format!("types.{}.land", kind))?;
        let used = crate::files::length(&files.device, &format!("lands.{}.height", land))?;
        let sheet = mm(file, "body.height")?;
        if sheet <= 0.0 {
            continue;
        }
        out.push(least(vec![format!("type:{}", kind)], "the land's height, which the heat station and the lid use, against the datasheet's", used, sheet, "mm"));
        // Where the lid cools the part through a pad, the height has to be near, not only enough.
        let mut on_lid = false;
        if files.device.has("box.blocks.lid") {
            for name in files.device.list("box.blocks.lid")? {
                if let json::Json::Text(name) = name {
                    on_lid = on_lid || files.type_of(name).unwrap_or("") == kind.as_str();
                }
            }
        }
        if on_lid {
            let rel = (used - sheet).abs() / sheet;
            out.push(most(vec![format!("type:{}", kind)], &format!("the land's height, {} mm, off the datasheet's, {} mm, for a part the lid cools through a pad", device::amount::round(used, 2), device::amount::round(sheet, 2)), rel * 100.0, off * 100.0, "%"));
        }
    }
    // No two solids share room.
    let limit = mm(limits, "fit.interference")?;
    let mut deepest = 0.0;
    let mut k = 0;
    while k < scene.solids.len() {
        let a = &scene.solids[k];
        let a_hard = match a.role {
            Role::Body | Role::Wire => true,
            Role::Earth => a.on.as_str() != "box" || a.name.starts_with("the lid's pedestal"),
            _ => false,
        };
        if !a_hard {
            k += 1;
            continue;
        }
        let mut j = k + 1;
        while j < scene.solids.len() {
            let b = &scene.solids[j];
            let b_hard = match b.role {
                Role::Body | Role::Wire => true,
                Role::Earth => b.on.as_str() != "box" || b.name.starts_with("the lid's pedestal"),
                _ => false,
            };
            if !b_hard || a.on.as_str() == b.on.as_str() {
                j += 1;
                continue;
            }
            // A wire may go into what it is joined to, and wires may lie on each other.
            let joined = |w: &crate::scene::Solid, o: &crate::scene::Solid| -> bool {
                for run in &scene.runs {
                    if format!("wire:{}", run.name).as_str() == w.on.as_str() {
                        return run.ends.iter().any(|e| e.as_str() == o.on.as_str());
                    }
                }
                false
            };
            if joined(a, b) || joined(b, a) || a.on.starts_with("wire:") && b.on.starts_with("wire:") {
                j += 1;
                continue;
            }
            let depth = match (&a.rod, &b.rod) {
                (Some(r), None) => rod_into(r, &b.cube),
                (None, Some(r)) => rod_into(r, &a.cube),
                (Some(r), Some(_)) => rod_into(r, &b.cube),
                (None, None) => into(&a.cube, &b.cube),
            };
            if depth > 0.05 {
                out.push(most(vec![a.on.clone(), b.on.clone()], &format!("how deep {} and {} go into each other", a.name, b.name), depth, limit, "mm"));
            }
            deepest = if depth > deepest { depth } else { deepest };
            j += 1;
        }
        k += 1;
    }
    out.push(most(one("product"), "the deepest that any two solids go into each other, past 0.05 mm", if deepest > 0.05 { deepest } else { 0.0 }, limit, "mm"));
    // Room under the lid, where no pad lies between.
    let lid_clear = mm(limits, "fit.lid_clear")?;
    let mut lid_parts: Vec<String> = Vec::new();
    if files.device.has("box.blocks.lid") {
        for name in files.device.list("box.blocks.lid")? {
            if let json::Json::Text(name) = name {
                lid_parts.push(name.clone());
            }
        }
    }
    let (mut least_room, mut at) = (f64::MAX, String::new());
    for (name, body) in &scene.bodies {
        if lid_parts.iter().any(|s| s.as_str() == name.as_str()) {
            continue;
        }
        let room = scene.lid_in - body.hi.y;
        if room < least_room {
            least_room = room;
            at = name.clone();
        }
    }
    out.push(least(one(&format!("part:{}", at)), "the least room between a part and the lid, where no pad lies between", least_room, lid_clear, "mm"));
    // The pads have to reach: as thick as the gap they fill.
    let pad = files.part(files.product.text("pads.part")?)?;
    out.push(least(one("box"), "the gap pad's thickness against the gap that the heat station fills with it", mm(pad, "body.thick")?, mm(&files.device, "box.blocks.gap")?, "mm"));
    // Each part that the lid cools keeps the whole of its pedestal's face, as the heat station has it.
    for (name, share) in &scene.feet {
        out.push(least(one(&format!("part:{}", name)), "how much of its top the lid's pedestal presses on, through its pad", share * 100.0, 100.0 - 0.01, "%"));
    }
    // Each wall stands at least as far from the board as the heat station's box has it.
    for wall in ["left", "right", "top", "bottom"] {
        out.push(least(one("box"), &format!("how far the {} wall stands from the board, against the heat station's box", wall), crate::scene::stand(files, wall)?, mm(&files.device, "box.side")?, "mm"));
    }
    // The light pipe.
    if let Some((bottom, lamp, over, part, panel)) = &scene.pipe {
        let pipe = files.part(part)?;
        out.push(least(vec![format!("part:{}", over), String::from("through:lamp")], "the lid's thickness where the light pipe goes through, against the thinnest panel it takes", *panel, mm(pipe, "body.panel_least")?, "mm"));
        out.push(most(vec![format!("part:{}", over), String::from("through:lamp")], "the lid's thickness where the light pipe goes through, against the thickest panel it takes", *panel, mm(pipe, "body.panel_most")?, "mm"));
        out.push(most(vec![format!("part:{}", over), String::from("through:lamp")], "how far the light pipe ends above its lamp", bottom - lamp, mm(pipe, "body.gap_most")?, "mm"));
        out.push(least(vec![format!("part:{}", over), String::from("through:lamp")], "room between the light pipe and its lamp", bottom - lamp, 0.0, "mm"));
    }
    // A wire's way into each terminal: room for the ferrule and the bend before it.
    for e in &scene.entries {
        let mut wire_part = String::new();
        for run in &scene.runs {
            let last = run.points[run.points.len() - 1];
            if (last.x - e.at.x).abs() < 0.01 && (last.z - e.at.z).abs() < 0.01 && (last.y - e.at.y).abs() < 0.01 {
                wire_part = run.part.clone();
            }
        }
        if wire_part.len() == 0 {
            continue;
        }
        let wire = files.part(&wire_part)?;
        let od = if wire.has("body.conductor") { mm(wire, "body.conductor")? } else { mm(wire, "body.outside")? };
        let bend = count(wire, "body.bend")? as f64;
        let need = e.ferrule + bend * od;
        let mut room = 0.0;
        let r = od / 2.0;
        let mut blocked = false;
        // Look as far as the need and a little past it.
        while room < need + 1.0 && !blocked {
            let q = crate::geom::add(e.at, crate::geom::scale(e.out, room + 0.25));
            let probe = Cube { lo: crate::geom::sub(q, crate::geom::p(r, r, r)), hi: crate::geom::add(q, crate::geom::p(r, r, r)) };
            for s in &scene.solids {
                let hard = match s.role {
                    Role::Body | Role::Earth => true,
                    _ => false,
                };
                if hard && s.on.as_str() != format!("part:{}", e.part).as_str() && into(&probe, &s.cube) > 0.0 {
                    blocked = true;
                }
            }
            if !blocked {
                room += 0.25;
            }
        }
        out.push(least(vec![format!("part:{}", e.part)], &format!("straight room in front of {} pin {}'s wire entry, for the ferrule and the bend", e.part, e.pin), room, need, "mm"));
    }
    // The board is held down.
    out.push(least(one("board"), "places found for the screws that hold the board down", mounts as f64, count(limits, "fit.mounts_least")? as f64, "pieces"));
    // Each board screw stops short of the bottom of its boss's thread, and the drill that the thread is cut in leaves
    // floor under it.
    let screw = files.part(files.product.text("mounts.screw")?)?;
    let reach = mm(screw, "body.long")? - scene.board - mm(screw, "body.washer")?;
    out.push(most(one("board"), "how far each board screw reaches into its boss's thread, against the thread's depth", reach, mm(&files.product, "mounts.thread")?, "mm"));
    let wall_floor = mm(&files.device, "box.wall")?;
    out.push(least(one("box"), "the floor left under each boss's tapped hole", wall_floor + scene.below - mm(&files.product, "mounts.drill")?, mm(limits, "fit.floor_under")?, "mm"));
    // Where pillars under the lid hold the board and no screw does: each presses when the lid is on its stop, and the bore
    // it sits in leaves lid over it.
    if files.product.has("mounts.pillar") {
        let pillar = files.part(files.product.text("mounts.pillar")?)?;
        let (long, deep) = (mm(pillar, "body.long")?, mm(&files.product, "mounts.pillar_bore")?);
        out.push(least(one("board"), "how far each of the lid's pillars is squeezed onto the board once the lid is on its stop", long - deep - (scene.lid_in - scene.top), mm(limits, "fit.pillar_press")?, "mm"));
        out.push(least(one("box"), "the lid left over each pillar's blind bore", mm(&files.product, "box.lid")? - deep, mm(limits, "fit.floor_under")?, "mm"));
        let pin = files.part(files.product.text("mounts.screw")?)?;
        out.push(least(one("board"), "room round a board pin inside its pillar, all round", (mm(pillar, "body.bore")? - mm(pin, "body.head")?) / 2.0, mm(limits, "fit.pillar_room")?, "mm"));
    }
    // The rim nuts: far enough from the flange's edge for the nut to clinch, and inside the hard stop.
    let f = crate::enclosure::frame(files, scene)?;
    let nut = files.part(files.product.text("box.screws.nut")?)?;
    let hole = mm(nut, "body.hole")?;
    let (ox0, oz0, ox1, oz1) = f.outside;
    let (mut to_edge, mut to_stop) = (f64::MAX, f64::MAX);
    for (x, z) in &f.screws {
        let e = to_rounded_edge(*x, *z, (ox0 - f.flange, oz0 - f.flange, ox1 + f.flange, oz1 + f.flange), f.corner + f.flange);
        let mut out_from = ox0 - *x;
        for d in vec![*x - ox1, oz0 - *z, *z - oz1] {
            if d > out_from {
                out_from = d;
            }
        }
        if e < to_edge {
            to_edge = e;
        }
        if out_from - hole / 2.0 - f.stop_from < to_stop {
            to_stop = out_from - hole / 2.0 - f.stop_from;
        }
    }
    out.push(least(one("box"), "a rim nut's hole centre to the flange's edge, against the least that PEM asks", to_edge, mm(nut, "body.edge")?, "mm"));
    out.push(least(one("box"), "the hard stop left between a rim nut's hole and the stop's inside edge", to_stop, mm(limits, "fit.stop_land")?, "mm"));
    for note in mount_notes {
        println!("  mounts: {}", note);
    }
    // What goes through a wall: the wall's thickness and the spacing that the maker asks.
    let wall = mm(&files.device, "box.wall")?;
    let through = files.product.list("through")?.clone();
    let mut done: Vec<String> = Vec::new();
    for t in &through {
        let part = crate::files::field(t, "part").unwrap_or("?");
        if done.iter().any(|d| d.as_str() == part) {
            continue;
        }
        done.push(String::from(part));
        let file = files.part(part)?;
        if file.has("body.wall_least") {
            out.push(least(vec![format!("through:{}", part)], "the wall's thickness, for the panel input", wall, mm(file, "body.wall_least")?, "mm"));
            out.push(most(vec![format!("through:{}", part)], "the wall's thickness, for the panel input", wall, mm(file, "body.wall_most")?, "mm"));
        }
    }
    // Two of the same maker's inputs side by side.
    let mut inputs: Vec<(String, f64, f64)> = Vec::new();
    for t in &through {
        let part = crate::files::field(t, "part").unwrap_or("?");
        let file = files.part(part)?;
        if file.has("body.spacing") {
            let along = match t.get("along") {
                Some(v) => crate::files::value_mm(v)?,
                None => 0.0,
            };
            inputs.push((String::from(crate::files::field(t, "name").unwrap_or("?")), along, mm(file, "body.spacing")?));
        }
    }
    let mut i = 0;
    while i < inputs.len() {
        let mut j = i + 1;
        while j < inputs.len() {
            out.push(least(vec![format!("through:{}", inputs[i].0), format!("through:{}", inputs[j].0)], "centre to centre between two panel inputs", (inputs[i].1 - inputs[j].1).abs(), inputs[i].2, "mm"));
            j += 1;
        }
        i += 1;
    }
    Ok(out)
}

/// How KiCad's own pictures of the parts compare with the datasheets: where the picture is wrong, the checks above still
/// use the datasheet, and this says which parts to look at.
pub fn picture(files: &Files, scene: &Scene, models: &Vec<Model>, placed: &Vec<Placed>) -> Result<Vec<Finding>, String> {
    let mut out = Vec::new();
    let off = share(&files.limits, "fit.height_off")?;
    // KiCad's frame has y up from the board's back. Its board's top is where the chips sit.
    let mut missing = 0;
    let mut seen: Vec<String> = Vec::new();
    for m in models {
        let mut found: Option<&Placed> = None;
        for p in placed {
            if p.name.as_str() == m.part.as_str() {
                found = Some(p);
            }
        }
        let Some(p) = found else {
            missing += 1;
            continue;
        };
        let kind = String::from(files.type_of(&m.part)?);
        if seen.iter().any(|s| s.as_str() == kind.as_str()) {
            continue;
        }
        seen.push(kind.clone());
        let model_tall = p.bounds.hi.y - scene.board;
        let sheet = crate::scene::tall(files, &m.part)?;
        if sheet > 0.0 {
            out.push(most(vec![format!("type:{}", kind), format!("part:{}", m.part)], &format!("KiCad's model stands {} mm, off the datasheet's {} mm", device::amount::round(model_tall, 2), device::amount::round(sheet, 2)), (model_tall - sheet).abs() / sheet * 100.0, off * 100.0, "%"));
        }
    }
    out.push(most(one("board"), "parts whose KiCad model is missing from KiCad's 3D file", missing as f64, 0.0, "pieces"));
    Ok(out)
}

/// How far a point inside a rectangle with rounded corners stands from its edge.
fn to_rounded_edge(x: f64, z: f64, r: (f64, f64, f64, f64), round: f64) -> f64 {
    let cx = if x < r.0 + round { r.0 + round } else if x > r.2 - round { r.2 - round } else { x };
    let cz = if z < r.1 + round { r.1 + round } else if z > r.3 - round { r.3 - round } else { z };
    if (cx - x).abs() > 0.0 && (cz - z).abs() > 0.0 {
        return round - ((x - cx) * (x - cx) + (z - cz) * (z - cz)).sqrt();
    }
    let mut d = x - r.0;
    for e in vec![r.2 - x, z - r.1, r.3 - z] {
        if e < d {
            d = e;
        }
    }
    d
}
