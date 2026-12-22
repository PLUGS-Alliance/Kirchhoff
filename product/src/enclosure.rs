//! The box as a machine shop makes it: the base and the lid as solids, from the same facts and the same scene that the
//! picture and the checks use, in the shop's frame. The shop's origin is the corner of the flange's outline at the
//! lower left, seen from above with the panel inputs at the top; X runs along the board, Y up the page, and Z up from
//! the base's underside. The lid is drawn where it sits on the base.

use crate::brep::{circle, rounded, union, Body, Bore, Prism, Seg};
use crate::files::{field, mm, value_mm, Files};
use crate::scene::{stand, Scene};

/// The box's sizes, in the scene's frame (x along the board, y up from the floor's inside face, z down the page).
pub struct Frame {
    pub corner: f64,
    pub wall: f64,
    pub flange: f64,
    pub rim_thick: f64,
    pub lid_thick: f64,
    pub lid_in: f64,
    pub rim: f64,
    pub below: f64,
    pub block_top: f64,
    pub inside: (f64, f64, f64, f64),
    pub outside: (f64, f64, f64, f64),
    pub gasket_out: f64,
    pub stop_from: f64,
    pub screws: Vec<(f64, f64)>,
}

pub fn frame(files: &Files, scene: &Scene) -> Result<Frame, String> {
    let device = &files.device;
    let product = &files.product;
    let wall = mm(device, "box.wall")?;
    let (ix0, iz0, ix1, iz1) = (-stand(files, "left")?, -stand(files, "top")?, scene.width + stand(files, "right")?, scene.height + stand(files, "bottom")?);
    let mut screws = Vec::new();
    for pair in product.list("box.screws.at")? {
        let json::Json::List(xz) = pair else {
            return Err(String::from("a lid screw's place isn't two lengths"));
        };
        if xz.len() != 2 {
            return Err(String::from("a lid screw's place isn't two lengths"));
        }
        screws.push((value_mm(&xz[0])?, value_mm(&xz[1])?));
    }
    Ok(Frame {
        corner: mm(product, "box.corner")?,
        wall,
        flange: mm(device, "case.flange")?,
        rim_thick: mm(device, "case.rim")?,
        lid_thick: mm(product, "box.lid")?,
        lid_in: scene.lid_in,
        rim: scene.rim,
        below: scene.below,
        block_top: scene.below - mm(device, "box.blocks.gap")?,
        inside: (ix0, iz0, ix1, iz1),
        outside: (ix0 - wall, iz0 - wall, ix1 + wall, iz1 + wall),
        gasket_out: mm(product, "box.stop.gasket")?,
        stop_from: mm(product, "box.stop.from")?,
        screws,
    })
}

/// From the scene's frame to the shop's.
pub struct Shop {
    pub x0: f64,
    pub z1: f64,
    pub floor: f64,
}

impl Shop {
    pub fn at(&self, x: f64, z: f64) -> (f64, f64) {
        (x - self.x0, self.z1 - z)
    }

    pub fn up(&self, y: f64) -> f64 {
        y + self.floor
    }

    /// A rectangle (x0, z0, x1, z1) of the scene's, as (X0, Y0, X1, Y1).
    pub fn rect(&self, x0: f64, z0: f64, x1: f64, z1: f64) -> (f64, f64, f64, f64) {
        (x0 - self.x0, self.z1 - z1, x1 - self.x0, self.z1 - z0)
    }
}

pub fn shop(f: &Frame) -> Shop {
    Shop { x0: f.outside.0 - f.flange, z1: f.outside.3 + f.flange, floor: f.wall }
}

fn outline(s: &Shop, r: (f64, f64, f64, f64), corner: f64) -> Vec<Seg> {
    let (x0, y0, x1, y1) = s.rect(r.0, r.1, r.2, r.3);
    rounded(x0, y0, x1, y1, corner)
}

fn grow(r: (f64, f64, f64, f64), by: f64) -> (f64, f64, f64, f64) {
    (r.0 - by, r.1 - by, r.2 + by, r.3 + by)
}

fn prism(name: &str, segs: Vec<Seg>, z0: f64, z1: f64) -> Prism {
    Prism { name: String::from(name), segs, z0, z1 }
}

/// Where a thing through a wall ends inside the box, as the scene put it, by name.
fn end_of(scene: &Scene, name: &str) -> Result<(f64, f64), String> {
    for (n, at, _) in &scene.ends {
        if n.as_str() == name {
            return Ok((at.x, at.z));
        }
    }
    Err(format!("nothing called {} comes through a wall", name))
}

/// The base: floor, walls, the rim's flange with the hard stop on it, the blocks and bosses up from the floor, the
/// holes for the rim nuts and the bores through the walls.
pub fn base(files: &Files, scene: &Scene) -> Result<Body, String> {
    let f = frame(files, scene)?;
    let s = shop(&f);
    let product = &files.product;
    let mut prisms = Vec::new();
    let inner = if f.corner > f.wall { f.corner - f.wall } else { 0.5 };
    prisms.push(prism("the walls' outside", outline(&s, f.outside, f.corner), 0.0, s.up(f.rim - f.rim_thick)));
    prisms.push(prism("the pocket", outline(&s, f.inside, inner), s.up(0.0), s.up(f.rim)));
    prisms.push(prism("the flange", outline(&s, grow(f.outside, f.flange), f.corner + f.flange), s.up(f.rim - f.rim_thick), s.up(f.lid_in)));
    prisms.push(prism("the hard stop's inside edge", outline(&s, grow(f.outside, f.stop_from), f.corner + f.stop_from), s.up(f.rim), s.up(f.lid_in)));
    let nut = files.part(product.text("box.screws.nut")?)?;
    let hole = mm(nut, "body.hole")?;
    for (x, z) in &f.screws {
        prisms.push(prism("a rim nut's hole", circle(s.at(*x, *z), hole / 2.0), s.up(f.rim - f.rim_thick), s.up(f.lid_in)));
    }
    // The blocks under the board.
    let mut rects = Vec::new();
    for b in &scene.blocks {
        rects.push(s.rect(b.lo.x, b.lo.z, b.hi.x, b.hi.z));
    }
    for segs in union(&rects)? {
        prisms.push(prism("a block", segs, s.up(0.0), s.up(f.block_top)));
    }
    // The bosses under the board's holes, each tapped.
    let boss = mm(product, "mounts.boss")?;
    let tap = mm(product, "mounts.tap")?;
    let drill = mm(product, "mounts.drill")?;
    let mut bosses = scene.holes.clone();
    for park in &scene.parks {
        bosses.push((park.1, park.2));
    }
    for (x, z) in &bosses {
        prisms.push(prism("a boss", circle(s.at(*x, *z), boss / 2.0), s.up(0.0), s.up(f.below)));
        prisms.push(prism("a boss's tapped hole", circle(s.at(*x, *z), tap / 2.0), s.up(f.below - drill), s.up(f.below)));
    }
    // The bores through the walls.
    let mut bores = Vec::new();
    for one in &product.list("through")?.clone() {
        let Some(w) = field(one, "wall") else {
            continue;
        };
        let name = field(one, "name").unwrap_or("?");
        let part = files.part(field(one, "part").unwrap_or("?"))?;
        let along = match one.get("along") {
            Some(v) => value_mm(v)?,
            None => 0.0,
        };
        let up = match one.get("up") {
            Some(v) => value_mm(v)?,
            None => 0.0,
        };
        let (ox0, oz0, ox1, oz1) = f.outside;
        let (at, out) = match w {
            "left" => (s.at(ox0, along), (-1.0, 0.0)),
            "right" => (s.at(ox1, along), (1.0, 0.0)),
            "top" => (s.at(along, oz0), (0.0, 1.0)),
            _ => (s.at(along, oz1), (0.0, -1.0)),
        };
        bores.push(Bore { name: String::from(name), at: (at.0, at.1, s.up(up)), out, r: mm(part, "body.hole")? / 2.0 });
    }
    Ok(Body { name: String::from("base"), prisms, bores })
}

/// The lid: a plate over the flange, the holes for the lid screws and the lid's stud, the bore and cup for the light
/// pipe, and the pedestals under it.
pub fn lid(files: &Files, scene: &Scene) -> Result<Body, String> {
    let f = frame(files, scene)?;
    let s = shop(&f);
    let product = &files.product;
    let (z0, z1) = (s.up(f.lid_in), s.up(f.lid_in + f.lid_thick));
    let mut prisms = vec![prism("the lid's outline", outline(&s, grow(f.outside, f.flange), f.corner + f.flange), z0, z1)];
    let screw = files.part(product.text("box.screws.part")?)?;
    let clear = mm(screw, "body.clearance")?;
    for (x, z) in &f.screws {
        prisms.push(prism("a lid screw's hole", circle(s.at(*x, *z), clear / 2.0), z0, z1));
    }
    if product.has("box.lid_stud.part") {
        let stud = files.part(product.text("box.lid_stud.part")?)?;
        let (x, z) = end_of(scene, product.text("box.lid_stud.under")?)?;
        prisms.push(prism("the lid stud's hole", circle(s.at(x, z), mm(stud, "body.hole")? / 2.0), z0, z1));
    }
    // The blind bores under the lid that its pillars are pressed into, one over each hole of the board.
    if product.has("mounts.pillar") {
        let pillar = files.part(product.text("mounts.pillar")?)?;
        let (wide, deep) = (mm(pillar, "body.outside")?, mm(product, "mounts.pillar_bore")?);
        for (x, z) in &scene.holes {
            prisms.push(prism("a pillar's blind bore", circle(s.at(*x, *z), wide / 2.0), z0, z0 + deep));
        }
    }
    // The light pipe's bore, and the cup under it with the web the pipe clamps.
    for one in &product.list("through")?.clone() {
        let (Some(over), Some(sunk)) = (field(one, "over"), one.get("sunk")) else {
            continue;
        };
        let mut k = 0;
        while k < files.design.parts.len() && files.design.parts[k].name.as_str() != over {
            k += 1;
        }
        if k == files.design.parts.len() {
            return Err(format!("the light pipe goes over {}, and there is no such part", over));
        }
        let Some(place) = &files.design.parts[k].place else {
            return Err(format!("the light pipe goes over {}, which isn't on the board", over));
        };
        let c = s.at(place.x as f64 / 1.0e6, place.y as f64 / 1.0e6);
        let size = |name: &str| -> Result<f64, String> {
            match one.get(name) {
                Some(v) => value_mm(v),
                None => Err(format!("a sunk light pipe needs its {}", name)),
            }
        };
        let pipe = files.part(field(one, "part").unwrap_or("?"))?;
        let floor = z1 - value_mm(sunk)?;
        let web = size("web")?;
        prisms.push(prism("the light pipe's bore", circle(c, size("bore")? / 2.0), floor, z1));
        prisms.push(prism("the cup under the lid", circle(c, size("cup")? / 2.0), floor - web, z0));
        prisms.push(prism("the light pipe's hole", circle(c, mm(pipe, "body.hole")? / 2.0), floor - web, floor));
    }
    // The pedestals: their pieces, joined layer by layer between the heights where one starts or stops.
    let mut pieces = Vec::new();
    for solid in &scene.solids {
        if solid.name.starts_with("the lid's pedestal over ") {
            pieces.push(solid.cube);
        }
    }
    let mut ys = Vec::new();
    for c in &pieces {
        ys.push(c.lo.y);
        ys.push(c.hi.y);
    }
    let mut ys2: Vec<f64> = Vec::new();
    for y in &ys {
        if !ys2.iter().any(|v| (v - y).abs() < 1.0e-6) {
            ys2.push(*y);
        }
    }
    let mut k = 1;
    while k < ys2.len() {
        let mut j = k;
        while j > 0 && ys2[j - 1] > ys2[j] {
            let t = ys2[j - 1];
            ys2[j - 1] = ys2[j];
            ys2[j] = t;
            j -= 1;
        }
        k += 1;
    }
    let first = prisms.len();
    let mut k = 0;
    while k + 1 < ys2.len() {
        let (a, b) = (ys2[k], ys2[k + 1]);
        let mid = (a + b) / 2.0;
        let mut rects = Vec::new();
        for c in &pieces {
            if c.lo.y < mid && mid < c.hi.y {
                rects.push(s.rect(c.lo.x, c.lo.z, c.hi.x, c.hi.z));
            }
        }
        for segs in union(&rects)? {
            // An outline the same as one in the layer below goes on up from it.
            let mut j = first;
            let mut joined = false;
            while j < prisms.len() {
                if (prisms[j].z1 - s.up(a)).abs() < 1.0e-6 && same(&prisms[j].segs, &segs) {
                    prisms[j].z1 = s.up(b);
                    joined = true;
                    break;
                }
                j += 1;
            }
            if !joined {
                prisms.push(prism("a pedestal", segs, s.up(a), s.up(b)));
            }
        }
        k += 1;
    }
    Ok(Body { name: String::from("lid"), prisms, bores: Vec::new() })
}

fn same(p: &Vec<Seg>, q: &Vec<Seg>) -> bool {
    if p.len() != q.len() {
        return false;
    }
    let near = |u: (f64, f64), v: (f64, f64)| (u.0 - v.0).abs() < 1.0e-6 && (u.1 - v.1).abs() < 1.0e-6;
    p.iter().all(|a| q.iter().any(|b| a.arc == b.arc && near(a.a, b.a) && near(a.b, b.b)))
}

use crate::sheet::{num, Row, Sheet};

fn row(cells: Vec<String>, flag: bool) -> Row {
    Row { cells, flag }
}

fn centre(segs: &Vec<Seg>) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for s in segs {
        for q in vec![s.a, s.b] {
            x0 = if q.0 < x0 { q.0 } else { x0 };
            y0 = if q.1 < y0 { q.1 } else { y0 };
            x1 = if q.0 > x1 { q.0 } else { x1 };
            y1 = if q.1 > y1 { q.1 } else { y1 };
        }
    }
    (x0, y0, x1, y1)
}

fn mark_of(files: &Files, part: &str, path: &str) -> String {
    match files.part(part) {
        Ok(file) => match file.at(path) {
            Ok(json::Json::List(v)) if v.len() == 3 => match &v[1] {
                json::Json::Text(m) => m.clone(),
                _ => String::from("?"),
            },
            _ => String::from("?"),
        },
        Err(_) => String::from("?"),
    }
}

fn fields(files: &Files, part: &str, model: &str, sheet: &str) -> Vec<(String, String)> {
    let name = String::from(files.device.text("name").unwrap_or("the device"));
    vec![
        (String::from("Product"), name),
        (String::from("Part"), String::from(part)),
        (String::from("Material"), String::from("6061-T6 aluminium plate")),
        (String::from("Finish"), String::from("anodised black, MIL-A-8625 II/2")),
        (String::from("Units"), String::from("millimetres")),
        (String::from("Tolerances"), String::from("ISO 2768-mK unless stated")),
        (String::from("Projection"), String::from("third angle")),
        (String::from("Scale"), String::from("1:2 on A3")),
        (String::from("Model"), String::from(model)),
        (String::from("Revision"), String::from("0, for a pilot quote")),
        (String::from("Date"), String::from("21 December 2026")),
        (String::from("Status"), String::from("not released")),
        (String::from("Drawn by"), String::from("Kirchhoff product designer")),
        (String::from("Sheet"), String::from(sheet)),
    ]
}

/// The two sheets of the drawing, for the base and the lid, from their solids after `brep::step` has written them.
pub fn sheets(files: &Files, scene: &Scene, base: &Body, lid: &Body) -> Result<(Sheet, Sheet), String> {
    let f = frame(files, scene)?;
    let s = shop(&f);
    let product = &files.product;
    let head = vec![String::from("ID"), String::from("What"), String::from("X"), String::from("Y"), String::from("Z from"), String::from("Z to"), String::from("Dia."), String::from("Note")];
    // The base.
    let mut holes = Vec::new();
    let mut labels = Vec::new();
    let nut = product.text("box.screws.nut")?;
    let (mut n, mut m) = (0, 0);
    for pr in &base.prisms {
        let (x0, y0, x1, y1) = centre(&pr.segs);
        let (cx, cy, d) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0);
        if pr.name.as_str() == "a rim nut's hole" {
            n += 1;
            let id = format!("N{}", n);
            holes.push(row(vec![id.clone(), String::from("hole for a rim nut"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("+0.08/0, PEM CLS-M4-1 (E)")], mark_of(files, nut, "body.hole").as_str() != "K"));
            labels.push((id, cx, cy - 4.0));
        } else if pr.name.as_str() == "a boss" {
            m += 1;
            let id = format!("M{}", m);
            holes.push(row(vec![id.clone(), String::from("boss, tapped M3x0.5-6H"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("thread 4 deep, drill 2.5 x 5 deep")], false));
            labels.push((id, cx, cy + 5.0));
        }
    }
    let mut w = 0;
    let through = product.list("through")?.clone();
    for b in &base.bores {
        w += 1;
        let id = format!("W{}", w);
        let mut part = String::from("?");
        for t in &through {
            if field(t, "name") == Some(b.name.as_str()) {
                part = String::from(field(t, "part").unwrap_or("?"));
            }
        }
        let mark = mark_of(files, &part, "body.hole");
        let wall = if b.out.0 > 0.5 { "right wall" } else if b.out.0 < -0.5 { "left wall" } else if b.out.1 > 0.5 { "top wall" } else { "bottom wall" };
        holes.push(row(vec![id.clone(), format!("{} through the {}", b.name, wall), num(b.at.0), num(b.at.1), num(b.at.2), String::from("axis"), num(2.0 * b.r), format!("for {}{}", part, if mark.as_str() == "K" { String::new() } else { format!(" ({}: confirm)", mark) })], mark.as_str() != "K"));
        labels.push((id, b.at.0 - b.out.0 * 9.0, b.at.1 - b.out.1 * 9.0));
    }
    let mut blocks = Vec::new();
    let mut k = 0;
    for pr in &base.prisms {
        if pr.name.as_str() == "a block" {
            k += 1;
            let (x0, y0, x1, y1) = centre(&pr.segs);
            let id = format!("B{}", k);
            let shape = if pr.segs.len() == 4 { String::from("a rectangle") } else { format!("{} sides: see the model", pr.segs.len()) };
            blocks.push(row(vec![id.clone(), num(x0), num(y0), num(x1), num(y1), num(pr.z1), shape], false));
            labels.push((id, (x0 + x1) / 2.0, (y0 + y1) / 2.0));
        }
    }
    let block_head = vec![String::from("ID"), String::from("X from"), String::from("Y from"), String::from("X to"), String::from("Y to"), String::from("Top Z"), String::from("Outline")];
    // Sections through the cord grip, across, and through the first panel input, along.
    let mut cuts = Vec::new();
    let mut across: Option<f64> = None;
    let mut along: Option<f64> = None;
    for b in &base.bores {
        if b.out.0.abs() > 0.5 && across.is_none() {
            across = Some(b.at.1);
        }
        if b.out.1.abs() > 0.5 && along.is_none() {
            along = Some(b.at.0);
        }
    }
    if let Some(c) = across {
        cuts.push((String::from("A-A"), true, c));
    }
    if let Some(c) = along {
        cuts.push((String::from("B-B"), false, c));
    }
    let inner = if f.corner > f.wall { f.corner - f.wall } else { 0.5 };
    let stud = files.part("earth-stud")?;
    let base_notes = vec![
        String::from("The STEP model base.step governs: ISO 10303-21 under AP214, in millimetres, with true planes and cylinders. Take any size that is not in a table from the model. Its origin is datums A, B and C."),
        String::from("Machine from one piece of 6061-T6 aluminium plate. General tolerances ISO 2768-mK unless stated. Break sharp edges 0.2 to 0.5 mm."),
        format!("The hard stop, from Z {} up to Z {}, sets how far the gasket is squeezed: hold its height above the gasket seat to {} +/-0.05 mm, and both faces flat to 0.1 mm.", num(s.up(f.rim)), num(s.up(f.lid_in)), num(f.lid_in - f.rim)),
        format!("The blocks B1 to B{} cool the board through gap pads: hold their tops at Z {} +/-0.05 mm, flat to 0.1 mm. The pocket's inside corners are R {} as modelled; a smaller radius is fine. Fillets at the feet of blocks and bosses: 0.5 mm at most.", k, num(s.up(f.block_top)), num(inner)),
        format!("Bosses M1 to M{}: M3x0.5-6H, full thread 4 mm deep, tap drill 2.5 mm, 5 mm deep from the boss's top. 1 mm of floor stays under each: do not drill through.", m),
        format!("Holes N1 to N{} take PEM CLS-M4-1 self-clinching nuts, pressed in from below after anodising, flush on the gasket side. The hole and its 6.9 mm edge distance are from a search snippet of PEM's page: confirm with PEM's CLS bulletin before cutting.", n),
        format!("The earth stud's hole takes a PEM FHS-M4-12 stud, pressed in from outside after anodising, threads inside: 4.0 +0.08/0 mm, at least {} mm from any edge.", num(mm(stud, "body.edge")?)),
        String::from("The MC4 holes are 12.5 mm as guessed from the maker's photos: confirm with Staubli's drawings of PV-ADBP4 and PV-ADSP4 before cutting. The cord grip's hole takes a Lapp SKINTOP ST-M 20x1.5 with its lock nut."),
        if files.product.has("box.lid_stud.part") {
            String::from("Anodise to MIL-A-8625 Type II Class 2, black, after machining. Mask a 12 mm spot inside round the earth stud's hole, where its star washer bonds to the box.")
        } else {
            String::from("Anodise to MIL-A-8625 Type II Class 2, black, after machining. Mask a 12 mm spot inside round the earth stud's hole, where its star washer bonds to the box, and the holes N, whose nuts carry the lid's earth.")
        },
    ];
    // The rim at the left wall, where the gasket seat and the hard stop are: cut a quarter of the way along the wall,
    // clear of the rim nut at its middle.
    let (lx, _) = s.at(f.outside.0, 0.0);
    let mid_y = s.at(0.0, f.inside.1 + (f.inside.3 - f.inside.1) / 4.0).1;
    let rim_detail = (String::from("C"), true, mid_y, (lx - f.flange - 1.0, s.up(f.rim - f.rim_thick) - 4.0, lx + f.wall + 6.0, s.up(f.lid_in) + 1.0), 3.0, String::from("the rim at the left wall: flange, gasket seat and hard stop"));
    let base_sheet = Sheet {
        title: String::from("Box base"),
        part: String::from("base"),
        file: String::from("base.step"),
        sheet: String::from("1 of 2"),
        cuts,
        details: vec![rim_detail],
        holes,
        hole_head: head.clone(),
        blocks,
        block_head: block_head.clone(),
        block_title: String::from("Blocks up from the floor"),
        notes: base_notes,
        fields: fields(files, "Box base", "base.step", "1 of 2"),
        labels,
    };
    // The lid.
    let mut holes = Vec::new();
    let mut labels = Vec::new();
    let mut n = 0;
    let mut q = 0;
    let mut pipe: Option<(f64, f64)> = None;
    for pr in &lid.prisms {
        let (x0, y0, x1, y1) = centre(&pr.segs);
        let (cx, cy, d) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0);
        let name = pr.name.as_str();
        if name == "a lid screw's hole" {
            n += 1;
            let id = format!("S{}", n);
            holes.push(row(vec![id.clone(), String::from("hole for a lid screw"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("ISO 273 medium, M4")], false));
            labels.push((id, cx, cy - 4.0));
        } else if name == "the lid stud's hole" {
            holes.push(row(vec![String::from("T1"), String::from("hole for the lid's stud"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("+0.08/0, PEM FHS-M4-8")], false));
            labels.push((String::from("T1"), cx, cy - 4.0));
        } else if name == "a pillar's blind bore" {
            q += 1;
            let id = format!("Q{}", q);
            holes.push(row(vec![id.clone(), String::from("blind bore for a pillar, from below"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("H9, flat bottom")], false));
            labels.push((id, cx, cy - 4.0));
        } else if name == "the light pipe's bore" {
            holes.push(row(vec![String::from("L1"), String::from("bore for the light pipe's head"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("flat bottom")], false));
            labels.push((String::from("L1"), cx, cy + 6.0));
            pipe = Some((cx, cy));
        } else if name == "the light pipe's hole" {
            holes.push(row(vec![String::from("L3"), String::from("light pipe's hole, through the web"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("as Bivar PLTR5 asks")], false));
        } else if name == "the cup under the lid" {
            holes.push(row(vec![String::from("L2"), String::from("cup under the lid, round the web"), num(cx), num(cy), num(pr.z0), num(pr.z1), num(d), String::from("a boss on the underside")], false));
        }
    }
    let mut blocks = Vec::new();
    let mut k = 0;
    let mut neck: Option<f64> = None;
    let mut lowest = f64::MAX;
    for pr in &lid.prisms {
        if pr.name.as_str() == "a pedestal" {
            lowest = if pr.z0 < lowest { pr.z0 } else { lowest };
        }
    }
    let top = s.up(f.lid_in);
    for pr in &lid.prisms {
        if pr.name.as_str() == "a pedestal" {
            k += 1;
            let (x0, y0, x1, y1) = centre(&pr.segs);
            let id = format!("P{}", k);
            // A piece that stops short of the lid hangs from a narrower one above it.
            let note = if pr.z1 < top - 1.0e-6 {
                if neck.is_none() {
                    neck = Some((x0 + x1) / 2.0);
                }
                format!("foot, Z {} to {}: undercut, see note 5", num(pr.z0), num(pr.z1))
            } else if pr.segs.len() == 4 {
                format!("face at Z {}", num(pr.z0))
            } else {
                format!("face at Z {}; {} sides", num(pr.z0), pr.segs.len())
            };
            blocks.push(row(vec![id.clone(), num(x0), num(y0), num(x1), num(y1), num(pr.z0), note], pr.z1 < top - 1.0e-6));
            labels.push((id, (x0 + x1) / 2.0, (y0 + y1) / 2.0));
        }
    }
    let ped_head = vec![String::from("ID"), String::from("X from"), String::from("Y from"), String::from("X to"), String::from("Y to"), String::from("Face Z"), String::from("Note")];
    let mut cuts = Vec::new();
    if let Some((_, cy)) = pipe {
        cuts.push((String::from("A-A"), true, cy));
    }
    // Through the neck above the first foot, so the cut shows the foot hanging from it.
    let mut neck_x: Option<f64> = None;
    if neck.is_some() {
        for foot in &lid.prisms {
            if foot.name.as_str() == "a pedestal" && foot.z1 < top - 1.0e-6 && neck_x.is_none() {
                let fb = centre(&foot.segs);
                for n in &lid.prisms {
                    let nb = centre(&n.segs);
                    if n.name.as_str() == "a pedestal" && (n.z0 - foot.z1).abs() < 1.0e-6 && nb.0 < fb.2 && fb.0 < nb.2 && nb.1 < fb.3 && fb.1 < nb.3 && neck_x.is_none() {
                        neck_x = Some((nb.0 + nb.2) / 2.0);
                    }
                }
            }
        }
    }
    if let Some(cx) = neck_x {
        cuts.push((String::from("B-B"), false, cx));
    } else if let Some((cx, _)) = pipe {
        cuts.push((String::from("B-B"), false, cx));
    }
    let mut details = Vec::new();
    if let Some((cx, cy)) = pipe {
        details.push((String::from("C"), true, cy, (cx - 11.0, top - 4.0, cx + 11.0, top + f.lid_thick + 1.0), 3.0, String::from("the light pipe's bore, web and cup")));
    }
    let lid_notes = vec![
        String::from("The STEP model lid.step governs: ISO 10303-21 under AP214, in millimetres, with true planes and cylinders. It is drawn where the lid sits on the base, so its datums are the base's: A, B and C."),
        String::from("Machine from one piece of 6061-T6 aluminium plate. General tolerances ISO 2768-mK unless stated. Break sharp edges 0.2 to 0.5 mm."),
        format!("The underside, Z {}, comes down on the base's hard stop: flat to 0.1 mm where it lies on the stop.", num(top)),
        format!("The pedestals P1 to P{} press on the parts below through 1 mm gap pads: hold each face's Z to +/-0.05 mm, flat to 0.05 mm.", k),
        String::from("Where a pedestal passes a bare capacitor can, it is cut back to keep the board's distance to earth, and its foot below is wider than its neck: an undercut seen from the lid's underside. Cut it with a T-slot or side cutter, or make the foot a separate block screwed and bonded to the neck: say which in the quote."),
        if files.product.has("box.lid_stud.part") {
            format!("Holes S1 to S{} clear the M4 lid screws. T1 takes a PEM FHS-M4-8 stud, pressed in from above after anodising, threads down.", n)
        } else {
            format!("Holes S1 to S{} clear the M4 lid screws. Bores Q1 to Q{} are blind, from below: a nylon pillar is pressed into each after anodising. Do not drill through.", n, q)
        },
        String::from("The light pipe, a Bivar PLTR5-40MM, stands in the bore L1 and clamps the 2 mm web through the hole L3; the cup L2, a boss under the lid, makes the web. Its 40 mm is taken from under its head, as Bivar's drawing shows: confirm on the first lid."),
        if files.product.has("box.lid_stud.part") {
            String::from("Anodise to MIL-A-8625 Type II Class 2, black, after machining. Mask a 12 mm spot under the lid round T1, where the bond wire's ring and star washer bond to the lid.")
        } else {
            String::from("Anodise to MIL-A-8625 Type II Class 2, black, after machining. Mask a 12 mm spot on the lid's outer face round each hole S, where the screw's toothed washer bonds the lid to the base through the screw and its nut.")
        },
    ];
    let lid_sheet = Sheet {
        title: String::from("Box lid"),
        part: String::from("lid"),
        file: String::from("lid.step"),
        sheet: String::from("2 of 2"),
        cuts,
        details,
        holes,
        hole_head: head,
        blocks,
        block_head: ped_head,
        block_title: String::from("Pedestals under the lid"),
        notes: lid_notes,
        fields: fields(files, "Box lid", "lid.step", "2 of 2"),
        labels,
    };
    Ok((base_sheet, lid_sheet))
}

/// What a robot cell needs of the product, in the shop's frame: the size of the lid and the base, each outline of their
/// solids by its extent and heights, the bores through the walls, the hard stop and the gasket, the body of each part
/// on the board, and each thing that ends inside the box. `cell/` reads it; nothing here judges.
pub fn features(files: &Files, scene: &Scene, base: &Body, lid: &Body, volumes: (f64, f64)) -> Result<String, String> {
    let f = frame(files, scene)?;
    let s = shop(&f);
    let n = |x: f64| crate::pack::fixed(x, 3);
    let body = |b: &Body, volume: f64| -> String {
        let mut rows = Vec::new();
        for pr in &b.prisms {
            let (x0, y0, x1, y1) = centre(&pr.segs);
            rows.push(format!("   {{\"what\": \"{}\", \"x\": [{}, {}], \"y\": [{}, {}], \"z\": [{}, {}]}}", pr.name, n(x0), n(x1), n(y0), n(y1), n(pr.z0), n(pr.z1)));
        }
        let mut bores = Vec::new();
        for bore in &b.bores {
            bores.push(format!("   {{\"what\": \"{}\", \"at\": [{}, {}, {}], \"out\": [{}, {}], \"r\": {}}}", bore.name, n(bore.at.0), n(bore.at.1), n(bore.at.2), n(bore.out.0), n(bore.out.1), n(bore.r)));
        }
        format!("{{\n  \"mm3\": {},\n  \"prisms\": [\n{}\n  ],\n  \"bores\": [\n{}\n  ]\n }}", n(volume), rows.join(",\n"), bores.join(",\n"))
    };
    let mut parts = Vec::new();
    for (name, c) in &scene.bodies {
        let (x0, y0, x1, y1) = s.rect(c.lo.x, c.lo.z, c.hi.x, c.hi.z);
        parts.push(format!("  {{\"part\": \"{}\", \"x\": [{}, {}], \"y\": [{}, {}], \"z\": [{}, {}]}}", name, n(x0), n(x1), n(y0), n(y1), n(s.up(c.lo.y)), n(s.up(c.hi.y))));
    }
    let mut ends = Vec::new();
    for (name, at, way) in &scene.ends {
        let (x, y) = s.at(at.x, at.z);
        ends.push(format!("  {{\"what\": \"{}\", \"at\": [{}, {}, {}], \"way\": [{}, {}, {}]}}", name, n(x), n(y), n(s.up(at.y)), n(way.x), n(-way.z), n(way.y)));
    }
    let mut holes = Vec::new();
    for (x, z) in &scene.holes {
        let (a, b) = s.at(*x, *z);
        holes.push(format!("[{}, {}]", n(a), n(b)));
    }
    let mut parks = Vec::new();
    for (name, x, z, up) in &scene.parks {
        let (a, b) = s.at(*x, *z);
        parks.push(format!("{{\"for\": \"{}\", \"at\": [{}, {}], \"up\": {}}}", name, n(a), n(b), n(s.up(*up))));
    }
    let parks = if parks.len() > 0 { format!(" \"parks\": [{}],\n", parks.join(", ")) } else { String::new() };
    // The blocks' outlines are loops with holes in them, so a prism's box says nothing of their area. These are the pieces.
    let mut pieces = Vec::new();
    for c in &scene.blocks {
        let (x0, y0, x1, y1) = s.rect(c.lo.x, c.lo.z, c.hi.x, c.hi.z);
        pieces.push(format!("[{}, {}, {}, {}]", n(x0), n(x1), n(y0), n(y1)));
    }
    let (bx, by) = s.at(0.0, scene.height);
    Ok(format!("{{\n \"about\": \"The product's solids for the robot cell, in millimetres in the shop's frame: X along the board, Y up the page, Z up from the base's underside. Written by product/src/enclosure.rs.\",\n \"board\": {{\"at\": [{}, {}, {}], \"size\": [{}, {}, {}]}},\n \"board_screws\": [{}],\n \"block_pieces\": [{}],\n{} \"rim\": {}, \"lid_in\": {}, \"gasket_out\": {}, \"stop_from\": {}, \"wall\": {}, \"flange\": {},\n \"base\": {},\n \"lid\": {},\n \"parts\": [\n{}\n ],\n \"ends\": [\n{}\n ]\n}}\n",
        n(bx), n(by), n(s.up(scene.below)), n(scene.width), n(scene.height), n(scene.top - scene.below), holes.join(", "), pieces.join(", "), parks,
        n(s.up(f.rim)), n(s.up(f.lid_in)), n(f.gasket_out), n(f.stop_from), n(f.wall), n(f.flange),
        body(base, volumes.0), body(lid, volumes.1), parts.join(",\n"), ends.join(",\n")))
}
