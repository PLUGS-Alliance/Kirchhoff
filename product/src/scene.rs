//! The whole product as solids: the box, its lid, the blocks and pads that cool the board, the parts, the copper, what
//! comes through the walls, the wires and the screws. Each solid has a role for the checks, and most have triangles for
//! the picture. KiCad's own models of the parts are a second picture, which the checks read too.

use crate::files::{field, mm, value_mm, Files};
use crate::geom::{add, cube, into, p, scale, sub, turned, without, Cube, Rod, P};
use crate::glb::{colour, Material, Thing};
use crate::mesh::{circle, rounded, Prim};
use board::{distance, Kind};
use device::Device;
use drawing::design::{placed, Design, On, Shape};
use json::Json;

#[derive(Clone, Copy)]
pub enum Role {
    /// A part's body or anything else solid that is no conductor in reach.
    Body,
    /// Bare metal on a net of this kind.
    Live(Kind),
    /// Metal of the box, which the cord's earth wire holds at earth.
    Earth,
    /// A sheet of insulation.
    Sheet,
    /// An insulated wire.
    Wire,
}

pub struct Solid {
    pub name: String,
    /// What it belongs to, as a finding names it: `part:J1`, `net:PV`, `box`, `wire:PV+`.
    pub on: String,
    pub cube: Cube,
    pub rod: Option<Rod>,
    pub role: Role,
    /// Metal that goes through the board, where every sheet under the board has a hole for it.
    pub hole: bool,
}

/// Where a wire goes into a terminal, and which way it comes in.
pub struct Entry {
    pub part: String,
    pub pin: String,
    pub at: P,
    /// Out of the terminal, along the board.
    pub out: P,
    pub ferrule: f64,
    pub wire: f64,
}

pub struct Run {
    pub name: String,
    pub part: String,
    /// What it is joined to at each end, as the solids name what they belong to.
    pub ends: Vec<String>,
    pub points: Vec<P>,
    pub r: f64,
}

pub struct Scene {
    pub solids: Vec<Solid>,
    pub things: Vec<Thing>,
    pub materials: Vec<Material>,
    pub width: f64,
    pub height: f64,
    pub below: f64,
    pub board: f64,
    pub top: f64,
    pub lid_in: f64,
    pub rim: f64,
    pub inside: Cube,
    pub outside: Cube,
    pub tallest: (String, f64),
    pub entries: Vec<Entry>,
    pub runs: Vec<Run>,
    /// The light pipe's lower end, and the top of the lamp under it.
    /// The light pipe: where it ends, the top of its lamp, the part it is over, its own part, and the thickness of the
    /// lid where it goes through.
    pub pipe: Option<(f64, f64, String, String, f64)>,
    /// Where each thing through a wall ends inside the box, and the way in.
    pub ends: Vec<(String, P, P)>,
    pub blocks: Vec<Cube>,
    pub holes: Vec<(f64, f64)>,
    /// Each part's body on the board, from its land and the catalogue's height.
    pub bodies: Vec<(String, Cube)>,
    /// For each part that the lid cools, the share of its top that its pedestal presses on.
    pub feet: Vec<(String, f64)>,
    /// Where each plug waits before a robot takes it: the header it is for, its place, and how high its foot stands.
    pub parks: Vec<(String, f64, f64, f64)>,
}

pub fn kind_of(design: &Design, on: &On) -> Kind {
    match design.net_of(on) {
        Some(net) => design.nets[net].kind,
        None => match on {
            On::Pin(part, pin) => design.open_kind(*part, *pin),
            On::Net(net) => design.nets[*net].kind,
        },
    }
}

/// A part's land body where it lies, in millimetres with z down the page as y is in the board's files.
pub fn body_rect(design: &Design, part: usize) -> Option<(f64, f64, f64, f64)> {
    let one = &design.parts[part];
    let (place, f) = match (&one.place, one.footprint) {
        (Some(place), Some(f)) => (place, f),
        _ => return None,
    };
    let (x0, y0, x1, y1) = match design.footprints[f].body {
        Some(body) => body,
        None => return None,
    };
    let (ax, ay) = turned(x0 as f64 / 1.0e6, y0 as f64 / 1.0e6, place.turns);
    let (bx, by) = turned(x1 as f64 / 1.0e6, y1 as f64 / 1.0e6, place.turns);
    let (cx, cy) = (place.x as f64 / 1.0e6, place.y as f64 / 1.0e6);
    Some((cx + less(ax, bx), cy + less(ay, by), cx + more(ax, bx), cy + more(ay, by)))
}

fn less(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn more(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// The height that a part stands to above the board: the catalogue's, from the datasheet, or else the land's.
pub fn tall(files: &Files, part: &str) -> Result<f64, String> {
    let kind = files.type_of(part)?;
    let file = files.part(kind)?;
    if file.has("body.height") {
        return mm(file, "body.height");
    }
    let land = files.device.text(&format!("types.{}.land", kind))?;
    crate::files::length(&files.device, &format!("lands.{}.height", land))
}

impl Scene {
    fn material(&mut self, name: &str, text: &str, metal: f64, rough: f64) -> usize {
        let mut k = 0;
        while k < self.materials.len() {
            if self.materials[k].name.as_str() == name {
                return k;
            }
            k += 1;
        }
        self.materials.push(Material { name: String::from(name), colour: colour(text), metal, rough });
        self.materials.len() - 1
    }

    fn solid(&mut self, name: &str, on: &str, c: Cube, role: Role) {
        self.solids.push(Solid { name: String::from(name), on: String::from(on), cube: c, rod: None, role, hole: false });
    }

    fn hole_solid(&mut self, name: &str, on: &str, c: Cube, rod: Option<Rod>, role: Role) {
        self.solids.push(Solid { name: String::from(name), on: String::from(on), cube: c, rod, role, hole: true });
    }

    fn rod_solid(&mut self, name: &str, on: &str, rod: Rod, role: Role) {
        self.solids.push(Solid { name: String::from(name), on: String::from(on), cube: crate::geom::rod_cube(&rod), rod: Some(rod), role, hole: false });
    }

    fn thing(&mut self, name: &str, group: &str, what: &str, prims: Vec<Prim>) {
        self.things.push(Thing { name: String::from(name), group: String::from(group), what: String::from(what), prims });
    }
}

/// Reads a catalogue shape's primitives and draws them in a frame given by an origin and three axes.
fn shapes(scene: &mut Scene, file: &Device, origin: P, ax: P, ay: P, az: P, on: &str, name: &str, group: &str, what: &str, role: Role) -> Result<(), String> {
    if !file.has("body.shape") {
        return Ok(());
    }
    let list = file.list("body.shape")?.clone();
    let mut prims: Vec<Prim> = Vec::new();
    let map = |q: P| add(origin, add(scale(ax, q.x), add(scale(ay, q.y), scale(az, q.z))));
    for shape in &list {
        let form = field(shape, "form").unwrap_or("box");
        let tint = String::from(field(shape, "colour").unwrap_or("#808080"));
        let metal = if tint.as_str() == "#c9ccd1" || tint.as_str() == "#b9bdc2" { 0.9 } else { 0.0 };
        let m = scene.material(&format!("shape {}", tint), &tint, metal, if metal > 0.5 { 0.35 } else { 0.6 });
        let mut k = 0;
        while k < prims.len() && prims[k].material != m {
            k += 1;
        }
        if k == prims.len() {
            prims.push(Prim::new(m));
        }
        if form == "box" {
            let (Some(Json::List(a)), Some(Json::List(b))) = (shape.get("from"), shape.get("to")) else {
                return Err(format!("a box in {}'s shape has no corners", what));
            };
            if a.len() != 3 || b.len() != 3 {
                return Err(format!("a box in {}'s shape needs three numbers a corner", what));
            }
            let lo = map(p(value_mm(&a[0])?, value_mm(&a[1])?, value_mm(&a[2])?));
            let hi = map(p(value_mm(&b[0])?, value_mm(&b[1])?, value_mm(&b[2])?));
            let c = cube(lo, hi);
            prims[k].cube(&c);
            scene.solid(name, on, c, role);
        } else {
            let Some(Json::List(c)) = shape.get("centre") else {
                return Err(format!("a cylinder in {}'s shape has no centre", what));
            };
            if c.len() != 3 {
                return Err(format!("a cylinder in {}'s shape needs a centre of three numbers", what));
            }
            let centre = p(value_mm(&c[0])?, value_mm(&c[1])?, value_mm(&c[2])?);
            let d = match shape.get("diameter") {
                Some(v) => value_mm(v)?,
                None => 1.0,
            };
            let l = match shape.get("length") {
                Some(v) => value_mm(v)?,
                None => 1.0,
            };
            let axis = match field(shape, "axis") {
                Some("x") => p(1.0, 0.0, 0.0),
                Some("y") => p(0.0, 1.0, 0.0),
                _ => p(0.0, 0.0, 1.0),
            };
            let a = map(sub(centre, scale(axis, l / 2.0)));
            let b = map(add(centre, scale(axis, l / 2.0)));
            prims[k].rod(a, b, d / 2.0, 24);
            let rod = Rod { a, b, r: d / 2.0 };
            scene.rod_solid(name, on, rod, role);
        }
    }
    scene.thing(name, group, what, prims);
    Ok(())
}

/// The blocks that come up from the floor under the board, as the heat station has them: each cell of its grid whose middle
/// lies within `around` of a listed part's body and that keeps `clear` from every pin through the board. Each row's run
/// of cells is one rectangle, seen from above, in millimetres.
pub fn block_cells(files: &Files) -> Result<Vec<(f64, f64, f64, f64)>, String> {
    let device = &files.device;
    let design = &files.design;
    let (width, height) = (design.width as f64 / 1.0e6, design.height as f64 / 1.0e6);
    let cell = mm(device, "box.cell")?;
    let around = mm(device, "box.blocks.around")?;
    let clear = mm(device, "box.blocks.clear")?;
    let mut listed: Vec<String> = Vec::new();
    for list in ["parts", "floor"] {
        let path = format!("box.blocks.{}", list);
        if !device.has(&path) {
            continue;
        }
        for name in device.list(&path)? {
            if let Json::Text(name) = name {
                listed.push(name.clone());
            }
        }
    }
    let mut pins = Vec::new();
    for part in &design.parts {
        if let (Some(place), Some(f)) = (&part.place, part.footprint) {
            for pad in &design.footprints[f].pads {
                if pad.drill > 0 {
                    let at = placed(pad, place);
                    let (x, z, w, h) = (at.x as f64 / 1.0e6, at.y as f64 / 1.0e6, at.w as f64 / 1.0e6, at.h as f64 / 1.0e6);
                    pins.push((x - w / 2.0 - clear, z - h / 2.0 - clear, x + w / 2.0 + clear, z + h / 2.0 + clear));
                }
            }
        }
    }
    let (nx, nz) = ((width / cell + 0.5) as usize, (height / cell + 0.5) as usize);
    let mut blocked = vec![false; nx * nz];
    let mut k = 0;
    while k < design.parts.len() {
        let name = &design.parts[k].name;
        if listed.iter().any(|one| one.as_str() == name.as_str()) {
            if let Some((x0, z0, x1, z1)) = body_rect(design, k) {
                let mut c = 0;
                while c < nx * nz {
                    let (cx, cz) = ((c % nx) as f64 * cell, (c / nx) as f64 * cell);
                    let (mx, mz) = (cx + cell / 2.0, cz + cell / 2.0);
                    if mx > x0 - around && mx < x1 + around && mz > z0 - around && mz < z1 + around {
                        let mut free = true;
                        for pin in &pins {
                            let sx = less(cx + cell, pin.2) - more(cx, pin.0);
                            let sz = less(cz + cell, pin.3) - more(cz, pin.1);
                            free = free && !(sx > 0.0 && sz > 0.0);
                        }
                        blocked[c] = blocked[c] || free;
                    }
                    c += 1;
                }
            }
        }
        k += 1;
    }
    let mut out = Vec::new();
    let mut row = 0;
    while row < nz {
        let mut i = 0;
        while i < nx {
            if !blocked[row * nx + i] {
                i += 1;
                continue;
            }
            let start = i;
            while i < nx && blocked[row * nx + i] {
                i += 1;
            }
            out.push((start as f64 * cell, row as f64 * cell, i as f64 * cell, (row + 1) as f64 * cell));
        }
        row += 1;
    }
    Ok(out)
}

/// How far a wall of the box stands from the board's edge, inside: the heat station's `box.side`, or more where the product
/// file asks it of that wall, as for the wires that go into a terminal on that side. A box larger than the heat station's
/// is the cooler one, so the heat station's answer holds for it; `fit` checks that no wall stands nearer.
pub fn stand(files: &Files, wall: &str) -> Result<f64, String> {
    let path = format!("box.stand.{}", wall);
    if files.product.has(&path) {
        mm(&files.product, &path)
    } else {
        mm(&files.device, "box.side")
    }
}

pub fn build(files: &Files, holes: &Vec<(f64, f64)>) -> Result<Scene, String> {
    let device = &files.device;
    let product = &files.product;
    let design = &files.design;
    let width = design.width as f64 / 1.0e6;
    let height = design.height as f64 / 1.0e6;
    let wall = mm(device, "box.wall")?;
    let below = mm(device, "box.below")?;
    let board = mm(device, "box.board")?;
    let above = mm(device, "box.above")?;
    let copper = mm(device, "box.copper")?;
    let flange = mm(device, "case.flange")?;
    let rim_thick = mm(device, "case.rim")?;
    let corner = mm(product, "box.corner")?;
    let lid_thick = mm(product, "box.lid")?;
    let gasket = files.part(product.text("box.gasket")?)?;
    let squeezed = mm(gasket, "body.squeezed")?;
    let top = below + board;
    // The tallest part sets the lid.
    let mut tallest = (String::new(), 0.0);
    for part in &design.parts {
        if part.place.is_none() {
            continue;
        }
        let h = tall(files, &part.name)?;
        if h > tallest.1 {
            tallest = (part.name.clone(), h);
        }
    }
    let lid_in = top + tallest.1 + above;
    let rim = lid_in - squeezed;
    let (ix0, iz0, ix1, iz1) = (-stand(files, "left")?, -stand(files, "top")?, width + stand(files, "right")?, height + stand(files, "bottom")?);
    let (ox0, oz0, ox1, oz1) = (ix0 - wall, iz0 - wall, ix1 + wall, iz1 + wall);
    let mut scene = Scene {
        solids: Vec::new(), things: Vec::new(), materials: Vec::new(), width, height, below, board, top, lid_in, rim,
        inside: cube(p(ix0, 0.0, iz0), p(ix1, lid_in, iz1)),
        outside: cube(p(ox0 - flange, -wall, oz0 - flange), p(ox1 + flange, lid_in + lid_thick, oz1 + flange)),
        tallest: tallest.clone(), entries: Vec::new(), runs: Vec::new(), pipe: None, ends: Vec::new(), blocks: Vec::new(), holes: holes.clone(), bodies: Vec::new(), feet: Vec::new(), parks: Vec::new(),
    };
    let shell = scene.material("box", product.text("box.colour")?, 0.55, 0.45);
    let inner = scene.material("box inside", product.text("box.inside")?, 0.55, 0.5);
    // The base: floor, walls and the rim round the top of the walls.
    let per = 6;
    let outer = rounded(ox0, oz0, ox1, oz1, corner, per);
    let inner_line = rounded(ix0, iz0, ix1, iz1, if corner > wall { corner - wall } else { 0.5 }, per);
    let flange_line = rounded(ox0 - flange, oz0 - flange, ox1 + flange, oz1 + flange, corner + flange, per);
    let mut base = Prim::new(shell);
    base.slab(&outer, -wall, 0.0);
    base.ring(&outer, &inner_line, 0.0, rim);
    base.ring(&flange_line, &outer, rim - rim_thick, rim);
    // The hard stop: a land on the flange outside the gasket, as high as the gasket is squeezed, that the lid comes down on.
    let stop_from = mm(product, "box.stop.from")?;
    let stop_line = rounded(ox0 - stop_from, oz0 - stop_from, ox1 + stop_from, oz1 + stop_from, corner + stop_from, per);
    base.ring(&flange_line, &stop_line, rim, lid_in);
    let mut floor_in = Prim::new(inner);
    floor_in.slab(&inner_line, 0.0, 0.05);
    scene.thing("base", "base", "the box's base, machined from one plate", vec![base, floor_in]);
    // The walls and the lid as earthed metal for the checks; the floor comes with the liner below.
    scene.solid("left wall", "box", cube(p(ox0, 0.0, oz0), p(ix0, rim, oz1)), Role::Earth);
    scene.solid("right wall", "box", cube(p(ix1, 0.0, oz0), p(ox1, rim, oz1)), Role::Earth);
    scene.solid("wall above the board", "box", cube(p(ox0, 0.0, oz0), p(ox1, rim, iz0)), Role::Earth);
    scene.solid("wall below the board", "box", cube(p(ox0, 0.0, iz1), p(ox1, rim, oz1)), Role::Earth);
    scene.solid("lid", "box", cube(p(ix0, lid_in, iz0), p(ix1, lid_in + lid_thick, iz1)), Role::Earth);
    // A light pipe sunk into the lid sits in a bore through it, on a web at the foot of a cup under it.
    let mut sunk_at: Option<(f64, f64, f64, f64, f64, f64, f64)> = None;
    for one in &product.list("through")?.clone() {
        if let (Some(over), Some(sunk)) = (field(one, "over"), one.get("sunk")) {
            let mut k = 0;
            while k < design.parts.len() && design.parts[k].name.as_str() != over {
                k += 1;
            }
            if k == design.parts.len() {
                return Err(format!("the light pipe goes over {}, and there is no such part", over));
            }
            if let Some(place) = &design.parts[k].place {
                let size = |name: &str| -> Result<f64, String> {
                    match one.get(name) {
                        Some(v) => value_mm(v),
                        None => Err(format!("a sunk light pipe needs its {}", name)),
                    }
                };
                let pipe = files.part(field(one, "part").unwrap_or("?"))?;
                sunk_at = Some((place.x as f64 / 1.0e6, place.y as f64 / 1.0e6, value_mm(sunk)?, size("bore")?, size("web")?, size("cup")?, mm(pipe, "body.hole")?));
            }
        }
    }
    let mut lid = Prim::new(shell);
    match sunk_at {
        Some((x, z, _, bore, _, _, _)) => lid.holed(&flange_line, x, z, bore / 2.0, 24, lid_in, lid_in + lid_thick),
        None => lid.slab(&flange_line, lid_in, lid_in + lid_thick),
    }
    if let Some((x, z, sunk, bore, web, cup, hole)) = sunk_at {
        let floor = lid_in + lid_thick - sunk;
        let mut c = Prim::new(shell);
        if floor < lid_in {
            c.ring(&circle(x, z, cup / 2.0, 24), &circle(x, z, bore / 2.0, 24), floor, lid_in);
        }
        c.ring(&circle(x, z, cup / 2.0, 24), &circle(x, z, hole / 2.0, 24), floor - web, floor);
        scene.thing("lamp cup", "lid", "the cup under the lid that the light pipe sits down in, machined with the lid", vec![c]);
        scene.solid("the cup under the lid for the light pipe", "box", cube(p(x - cup / 2.0, floor - web, z - cup / 2.0), p(x + cup / 2.0, lid_in, z + cup / 2.0)), Role::Earth);
    }
    // The gasket on the walls' top, inside the line of screws.
    let gasket_tint = String::from(gasket.text("body.colour").unwrap_or("#c33a2c"));
    let red = scene.material("gasket", &gasket_tint, 0.0, 0.8);
    let mut seal = Prim::new(red);
    let g_in = rounded(ix0 + 0.5, iz0 + 0.5, ix1 - 0.5, iz1 - 0.5, if corner > wall { corner - wall } else { 0.5 }, per);
    let reach = mm(product, "box.stop.gasket")?;
    let g_out = rounded(ox0 - reach, oz0 - reach, ox1 + reach, oz1 + reach, corner + reach, per);
    seal.ring(&g_out, &g_in, rim, lid_in);
    scene.thing("gasket", "lid", "the gasket, silicone foam squeezed to its hard stop", vec![seal]);
    // The lid's screws, and the nuts pressed into the rim.
    let screw = files.part(product.text("box.screws.part")?)?;
    let (head, head_tall, screw_long) = (mm(screw, "body.head")?, mm(screw, "body.head_tall")?, mm(screw, "body.long")?);
    let steel = scene.material("stainless", "#c9ccd1", 0.9, 0.3);
    let mut heads = Prim::new(steel);
    let mut nuts = Prim::new(steel);
    let at = product.list("box.screws.at")?.clone();
    for pair in &at {
        let Json::List(xz) = pair else {
            return Err(String::from("a lid screw's place isn't two lengths"));
        };
        if xz.len() != 2 {
            return Err(String::from("a lid screw's place isn't two lengths"));
        }
        let (x, z) = (value_mm(&xz[0])?, value_mm(&xz[1])?);
        heads.rod(p(x, lid_in + lid_thick, z), p(x, lid_in + lid_thick + head_tall, z), head / 2.0, 20);
        heads.rod(p(x, lid_in + lid_thick, z), p(x, lid_in + lid_thick - screw_long, z), 2.0, 12);
        // A clinch nut sits flush in the flange from below, its body under it.
        nuts.rod(p(x, rim - rim_thick - 3.0, z), p(x, rim - rim_thick, z), 3.9, 6);
    }
    scene.thing("lid", "lid", "the lid, a machined plate", vec![lid]);
    scene.thing("lid screws", "lid", "eight M4 screws into nuts pressed into the rim", vec![heads]);
    scene.thing("rim nuts", "base", "the nuts pressed into the rim", vec![nuts]);

    // The blocks under the board: the heat station's own rule, cell by cell.
    let gap = mm(device, "box.blocks.gap")?;
    let cells = block_cells(files)?;
    let block_top = below - gap;
    let pad = files.part(product.text("pads.part")?)?;
    let pad_tint = String::from(pad.text("body.colour").unwrap_or("#d77f8a"));
    let pink = scene.material("gap pad", &pad_tint, 0.0, 0.9);
    let (mut blocks, mut pads) = (Prim::new(inner), Prim::new(pink));
    // Each pad reaches past its block, so that air round the pad's edge keeps the board's distance to earth.
    let overhang = mm(product, "pads.overhang")?;
    for (x0, z0, x1, z1) in cells {
        let c = cube(p(x0, 0.0, z0), p(x1, block_top, z1));
        blocks.cube(&c);
        let sheet = cube(p(x0 - overhang, block_top, z0 - overhang), p(x1 + overhang, below, z1 + overhang));
        pads.cube(&sheet);
        scene.blocks.push(c);
        scene.solid("a block under the board", "box", c, Role::Earth);
        scene.solid("a gap pad on a block", "box", sheet, Role::Sheet);
    }
    scene.thing("blocks", "base", "the blocks that come up from the floor to cool the board, cell by cell as the heat station has them", vec![blocks]);
    scene.thing("block pads", "base", "the gap pads on the blocks", vec![pads]);
    // The floor: under the liner it is out of reach; round each block the liner stands back, and the floor is bare.
    if product.has("liner.part") {
        let liner = files.part(product.text("liner.part")?)?;
        let thick = mm(liner, "body.thick")?;
        let margin = mm(product, "liner.margin")?;
        let tint = String::from(liner.text("body.colour").unwrap_or("#e9e4d0"));
        let sheet = scene.material("liner", &tint, 0.0, 0.9);
        let mut s = Prim::new(sheet);
        s.slab(&inner_line, 0.05, 0.05 + thick);
        scene.thing("liner", "base", "the insulating sheet on the floor", vec![s]);
        scene.solid("the liner on the floor", "box", cube(p(ix0, 0.0, iz0), p(ix1, thick, iz1)), Role::Sheet);
        let mut k = 0;
        while k < scene.blocks.len() {
            let b = scene.blocks[k];
            let ring = cube(p(b.lo.x - margin, -0.01, b.lo.z - margin), p(b.hi.x + margin, 0.0, b.hi.z + margin));
            scene.solid("bare floor round a block", "box", ring, Role::Earth);
            k += 1;
        }
    } else {
        scene.solid("floor", "box", cube(p(ox0, -wall, oz0), p(ox1, 0.0, oz1)), Role::Earth);
    }

    // The parts: their bodies, their pads and their leads.
    let out = mm(product, "leads.out")?;
    let fillet = mm(product, "leads.fillet")?;
    let tin = scene.material("tin", "#c8ccd0", 0.85, 0.35);
    let mut leads = Prim::new(tin);
    let mut k = 0;
    while k < design.parts.len() {
        let part = &design.parts[k];
        let (place, f) = match (&part.place, part.footprint) {
            (Some(place), Some(f)) => (place, f),
            _ => {
                k += 1;
                continue;
            }
        };
        let name = part.name.clone();
        let on = format!("part:{}", name);
        let kind = String::from(files.type_of(&name)?);
        let file = files.part(&kind)?;
        let h = tall(files, &name)?;
        if let Some((x0, z0, x1, z1)) = body_rect(design, k) {
            let c = cube(p(x0, top, z0), p(x1, top + h, z1));
            scene.bodies.push((name.clone(), c));
            if !file.has("body.shape") {
                scene.solid(&format!("{}'s body", name), &on, c, Role::Body);
            }
            // A can that conducts, at the top of its body.
            if file.has("conducts.can.pin") {
                let pin = file.text("conducts.can.pin")?;
                let pins = &design.devices[part.device].pins;
                let mut j = 0;
                while j < pins.len() && pins[j].number.as_str() != pin {
                    j += 1;
                }
                if j < pins.len() {
                    let kind = kind_of(design, &match part.nets[j] { Some(n) => On::Net(n), None => On::Pin(k, j) });
                    scene.solid(&format!("{}'s can", name), &on, cube(p(x0, top + h - 1.0, z0), p(x1, top + h, z1)), Role::Live(kind));
                }
            }
        }
        // The shape from the datasheet, where KiCad has no model.
        let (cx, cz) = (place.x as f64 / 1.0e6, place.y as f64 / 1.0e6);
        let (ux, uz) = turned(1.0, 0.0, place.turns);
        let (vx, vz) = turned(0.0, 1.0, place.turns);
        shapes(&mut scene, file, p(cx, top, cz), p(ux, 0.0, uz), p(vx, 0.0, vz), p(0.0, 1.0, 0.0), &on, &format!("{}'s body", name), "board", &format!("{} {}", name, kind), Role::Body)?;
        let pins = &design.devices[part.device].pins;
        for pad in &design.footprints[f].pads {
            let mut j = 0;
            while j < pins.len() && pins[j].number != pad.pin {
                j += 1;
            }
            if j == pins.len() {
                continue;
            }
            let kind = kind_of(design, &match part.nets[j] { Some(n) => On::Net(n), None => On::Pin(k, j) });
            let at = placed(pad, place);
            let (x, z, w, d) = (at.x as f64 / 1.0e6, at.y as f64 / 1.0e6, at.w as f64 / 1.0e6, at.h as f64 / 1.0e6);
            let label = format!("{} pad {}", name, pad.pin);
            scene.solid(&label, &on, cube(p(x - w / 2.0, top, z - d / 2.0), p(x + w / 2.0, top + copper, z + d / 2.0)), Role::Live(kind));
            if pad.drill > 0 {
                let r = 0.4 * pad.drill as f64 / 1.0e6;
                scene.hole_solid(&format!("{} under the board", label), &on, cube(p(x - w / 2.0, below - copper - fillet, z - d / 2.0), p(x + w / 2.0, below, z + d / 2.0)), None, Role::Live(kind));
                let rod = Rod { a: p(x, below, z), b: p(x, below - out, z), r };
                scene.hole_solid(&format!("{} lead", label), &on, crate::geom::rod_cube(&rod), Some(rod), Role::Live(kind));
                leads.rod(rod.a, rod.b, r, 10);
            }
            // Where a wire goes into this pin, if the part is a terminal.
            if file.has("entry.side") {
                let (sx, sz) = match file.text("entry.side")? {
                    "+x" => (1.0, 0.0),
                    "-x" => (-1.0, 0.0),
                    "-y" => (0.0, -1.0),
                    _ => (0.0, 1.0),
                };
                let (dx, dz) = turned(sx, sz, place.turns);
                let up = mm(file, "entry.up")?;
                // To the body's face on that side.
                let (bx0, bz0, bx1, bz1) = match body_rect(design, k) {
                    Some(b) => b,
                    None => (x, z, x, z),
                };
                let face = if dx > 0.5 { p(bx1, top + up, z) } else if dx < -0.5 { p(bx0, top + up, z) } else if dz > 0.5 { p(x, top + up, bz1) } else { p(x, top + up, bz0) };
                let ferrule = files.part(file.text("entry.ferrule")?)?;
                scene.entries.push(Entry { part: name.clone(), pin: pad.pin.clone(), at: face, out: p(dx, 0.0, dz), ferrule: mm(ferrule, "body.long")?, wire: 0.0 });
            }
        }
        k += 1;
    }
    scene.thing("leads", "board", "the leads of the parts that go through the board, cut 1.5 mm below it", vec![leads]);
    // The board's copper.
    for piece in &design.copper {
        let kind = kind_of(design, &piece.on);
        let on = format!("net:{}", design.name_of(&piece.on));
        match &piece.shape {
            Shape::Plate { x0, y0, x1, y1, back } => {
                let y = if *back { below - copper } else { top };
                let c = cube(p(*x0 as f64 / 1.0e6, y, *y0 as f64 / 1.0e6), p(*x1 as f64 / 1.0e6, y + copper, *y1 as f64 / 1.0e6));
                scene.solid(&format!("copper {}", piece.id), &on, c, Role::Live(kind));
            }
            Shape::Track { x0, y0, x1, y1, width: w, back } => {
                let y = if *back { below - copper / 2.0 } else { top + copper / 2.0 };
                let rod = Rod { a: p(*x0 as f64 / 1.0e6, y, *y0 as f64 / 1.0e6), b: p(*x1 as f64 / 1.0e6, y, *y1 as f64 / 1.0e6), r: *w as f64 / 2.0e6 };
                // A track is a flat strip: as wide as a rod of its width, as thick as the copper.
                let mut flat = crate::geom::rod_cube(&rod);
                flat.lo.y = y - copper / 2.0;
                flat.hi.y = y + copper / 2.0;
                scene.solids.push(Solid { name: format!("copper {}", piece.id), on: on.clone(), cube: flat, rod: Some(rod), role: Role::Live(kind), hole: false });
            }
            Shape::Via { x, y, size, .. } => {
                let rod = Rod { a: p(*x as f64 / 1.0e6, below - copper, *y as f64 / 1.0e6), b: p(*x as f64 / 1.0e6, top + copper, *y as f64 / 1.0e6), r: *size as f64 / 2.0e6 };
                scene.rod_solid(&format!("copper {}", piece.id), &on, rod, Role::Live(kind));
            }
        }
    }
    // What holds the board down: a boss up from the floor at each hole, and a nylon screw.
    let boss = mm(product, "mounts.boss")?;
    let board_screw = files.part(product.text("mounts.screw")?)?;
    let (bhead, btall) = (mm(board_screw, "body.head")?, mm(board_screw, "body.head_tall")?);
    let nylon = scene.material("nylon", "#efece4", 0.0, 0.7);
    let (mut bosses, mut nylons) = (Prim::new(inner), Prim::new(nylon));
    let mut k = 0;
    while k < holes.len() {
        let (x, z) = holes[k];
        bosses.rod(p(x, 0.0, z), p(x, below, z), boss / 2.0, 24);
        scene.solid(&format!("boss under hole H{}", k + 1), "box", cube(p(x - boss / 2.0, 0.0, z - boss / 2.0), p(x + boss / 2.0, below, z + boss / 2.0)), Role::Earth);
        nylons.rod(p(x, top, z), p(x, top + btall, z), bhead / 2.0, 20);
        scene.solid(&format!("screw in hole H{}", k + 1), "box", cube(p(x - bhead / 2.0, top, z - bhead / 2.0), p(x + bhead / 2.0, top + btall, z + bhead / 2.0)), Role::Body);
        k += 1;
    }
    scene.thing("bosses", "base", "bosses machined up from the floor, tapped M3, under the board's holes", vec![bosses]);
    if product.has("mounts.pillar") {
        // No screw holds the board: it drops over a pin on each boss, and a pillar under the lid presses it down there.
        scene.thing("board pins", "base", "nylon pins screwed into the bosses, that guide the board to its place", vec![nylons]);
        let pillar = files.part(product.text("mounts.pillar")?)?;
        let (wide, bore) = (mm(pillar, "body.outside")?, mm(pillar, "body.bore")?);
        let mut pillars = Prim::new(nylon);
        for (k, (x, z)) in holes.iter().enumerate() {
            pillars.ring(&circle(*x, *z, wide / 2.0, 20), &circle(*x, *z, bore / 2.0, 20), top, lid_in);
            scene.solid(&format!("the lid's pillar over hole H{}", k + 1), "box", cube(p(x - wide / 2.0, top, z - wide / 2.0), p(x + wide / 2.0, lid_in, z + wide / 2.0)), Role::Body);
        }
        scene.thing("lid pillars", "lid", "nylon pillars pressed into the lid, that hold the board down on its bosses once the lid is on", vec![pillars]);
    } else {
        scene.thing("board screws", "board", "nylon screws that hold the board down on the bosses and the pads", vec![nylons]);
    }

    // The clips that each plug waits in, on bosses of their own beside the board.
    if product.has("parks.at") {
        let park = files.part(product.text("parks.part")?)?;
        let (wide, up) = (mm(park, "body.wide")?, mm(park, "body.up")?);
        let mut clips = Prim::new(nylon);
        for one in &product.list("parks.at")?.clone() {
            let (Some(x), Some(z), Some(name)) = (one.get("x"), one.get("y"), field(one, "for")) else {
                return Err(String::from("a park needs its x, its y and the header that its plug is for"));
            };
            let (x, z) = (value_mm(x)?, value_mm(z)?);
            clips.rod(p(x, below, z), p(x, up, z), wide / 2.0, 20);
            scene.solid(&format!("the clip that {}'s plug waits in", name), &format!("park:{}", name), cube(p(x - wide / 2.0, 0.0, z - wide / 2.0), p(x + wide / 2.0, up, z + wide / 2.0)), Role::Body);
            scene.parks.push((String::from(name), x, z, up));
        }
        scene.thing("plug parks", "base", "nylon clips beside the board, where each plug waits with its wires on", vec![clips]);
    }
    // The pedestals that come down from the lid to the parts the heat station cools through the lid. Where one would come
    // nearer to another part's bare can than the board's rules ask of that can's net to earth, it is cut back there and
    // keeps its whole face on its own part below it; a piece thinner than a cutter can leave standing is left out.
    let least_wall = mm(product, "pedestals.least")?;
    let mut lid_parts: Vec<String> = Vec::new();
    if device.has("box.blocks.lid") {
        for name in device.list("box.blocks.lid")? {
            if let Json::Text(name) = name {
                lid_parts.push(name.clone());
            }
        }
    }
    let mut cans: Vec<(String, Cube, f64)> = Vec::new();
    for s in &scene.solids {
        if let Role::Live(kind) = s.role {
            if s.name.ends_with("'s can") {
                cans.push((s.on.clone(), s.cube, distance(kind, Kind::Earth) as f64 / 1.0e6));
            }
        }
    }
    let (mut feet, mut feet_pads) = (Prim::new(inner), Prim::new(pink));
    let mut k = 0;
    while k < design.parts.len() {
        let name = design.parts[k].name.clone();
        if lid_parts.iter().any(|one| one.as_str() == name.as_str()) {
            if let Some((x0, z0, x1, z1)) = body_rect(design, k) {
                let h = top + tall(files, &name)?;
                let c = cube(p(x0, h + gap, z0), p(x1, lid_in, z1));
                if h + gap < lid_in {
                    let mut pieces = vec![c];
                    for (on, can, rule) in &cans {
                        if on.as_str() == format!("part:{}", name).as_str() {
                            continue;
                        }
                        let g = can.grown(*rule);
                        let mut next = Vec::new();
                        for piece in &pieces {
                            let cut = into(piece, &g) > 0.0;
                            let left = without(piece, &g);
                            for one in &left {
                                let thin = less(less(one.hi.x - one.lo.x, one.hi.y - one.lo.y), one.hi.z - one.lo.z);
                                if !cut || thin >= least_wall {
                                    next.push(*one);
                                }
                            }
                        }
                        pieces = next;
                    }
                    // How much of the part's top the pedestal still presses on, through its pad.
                    let mut face = 0.0;
                    for piece in &pieces {
                        feet.cube(piece);
                        scene.solid(&format!("the lid's pedestal over {}", name), "box", *piece, Role::Earth);
                        if piece.lo.y < c.lo.y + 0.01 {
                            face += (piece.hi.x - piece.lo.x) * (piece.hi.z - piece.lo.z);
                        }
                    }
                    scene.feet.push((name.clone(), face / ((x1 - x0) * (z1 - z0))));
                }
                let sheet = cube(p(x0 - overhang, h, z0 - overhang), p(x1 + overhang, h + gap, z1 + overhang));
                feet_pads.cube(&sheet);
                scene.solid(&format!("the lid's pad on {}", name), "box", sheet, Role::Sheet);
            }
        }
        k += 1;
    }
    scene.thing("lid pedestals", "lid", "pedestals machined under the lid, down to each part that the heat station cools through the lid", vec![feet]);
    scene.thing("lid pads", "lid", "the gap pads between the pedestals and the parts", vec![feet_pads]);

    // What comes through the walls and the lid.
    let through = product.list("through")?.clone();
    let mut ends: Vec<(String, P, P)> = Vec::new();
    for one in &through {
        let name = String::from(field(one, "name").unwrap_or("?"));
        let part = String::from(field(one, "part").unwrap_or("?"));
        let file = files.part(&part)?;
        let on = format!("through:{}", name);
        if let Some(w) = field(one, "wall") {
            let along = match one.get("along") {
                Some(v) => value_mm(v)?,
                None => 0.0,
            };
            let up = match one.get("up") {
                Some(v) => value_mm(v)?,
                None => 0.0,
            };
            let (origin, inward, run) = match w {
                "left" => (p(ix0, up, along), p(1.0, 0.0, 0.0), p(0.0, 0.0, 1.0)),
                "right" => (p(ix1, up, along), p(-1.0, 0.0, 0.0), p(0.0, 0.0, 1.0)),
                "top" => (p(along, up, iz0), p(0.0, 0.0, 1.0), p(1.0, 0.0, 0.0)),
                _ => (p(along, up, iz1), p(0.0, 0.0, -1.0), p(1.0, 0.0, 0.0)),
            };
            let role = if file.has("earthed") { Role::Earth } else { Role::Body };
            shapes(&mut scene, file, origin, inward, run, p(0.0, 1.0, 0.0), &on, &name, "base", &format!("{}: {}", name, part), role)?;
            let reach = if file.has("body.wire_end") { mm(file, "body.wire_end")? } else if file.has("body.long") { mm(file, "body.long")? / 2.0 } else { 0.0 };
            ends.push((name.clone(), add(origin, scale(inward, reach)), inward));
            if file.has("earthed") {
                // The ring terminals and the nut on the stud, all earthed.
                let stud = mm(file, "body.long")?;
                let rings = scene.material("tinned copper", "#d9a066", 0.8, 0.4);
                let mut r = Prim::new(rings);
                r.rod(add(origin, scale(inward, stud - 5.0)), add(origin, scale(inward, stud - 3.0)), 4.0, 16);
                r.rod(add(origin, scale(inward, stud - 3.0)), add(origin, scale(inward, stud)), 3.5, 6);
                scene.thing("earth rings and nut", "base", "the earth wire's and the lid wire's rings, a star washer and a nut", vec![r]);
                scene.solid("the rings and nut on the earth stud", &on, cube(sub(add(origin, scale(inward, stud - 5.0)), p(4.0, 4.0, 4.0)), add(add(origin, scale(inward, stud)), p(4.0, 4.0, 4.0))), Role::Earth);
            }
        } else if let Some(over) = field(one, "over") {
            // Through the lid, over a part on the board.
            let mut k = 0;
            while k < design.parts.len() && design.parts[k].name.as_str() != over {
                k += 1;
            }
            if k == design.parts.len() {
                return Err(format!("{} goes over {}, and there is no such part", name, over));
            }
            let place = match &design.parts[k].place {
                Some(place) => place,
                None => return Err(format!("{} isn't on the board", over)),
            };
            let (x, z) = (place.x as f64 / 1.0e6, place.y as f64 / 1.0e6);
            // The pipe's head sits on the lid, or on the web of its cup where it is sunk.
            let (sunk, panel) = match sunk_at {
                Some((_, _, sunk, _, web, _, _)) => (sunk, web),
                None => (0.0, lid_thick),
            };
            let origin = p(x, lid_in + lid_thick - sunk, z);
            shapes(&mut scene, file, origin, p(1.0, 0.0, 0.0), p(0.0, 0.0, 1.0), p(0.0, 1.0, 0.0), &on, &name, "lid", &format!("{}: {}", name, part), Role::Body)?;
            let long = mm(file, "body.long")?;
            scene.pipe = Some((origin.y - long, top + tall(files, over)?, String::from(over), part.clone(), panel));
        }
    }
    scene.ends = ends.clone();
    // The stud under the lid that the lid's bond wire is bolted to, over the end of the thing it names.
    if product.has("box.lid_stud.part") {
        let stud = files.part(product.text("box.lid_stud.part")?)?;
        let under = product.text("box.lid_stud.under")?;
        let mut at: Option<P> = None;
        for (n, e, _) in &ends {
            if n.as_str() == under {
                at = Some(*e);
            }
        }
        let Some(e) = at else {
            return Err(format!("the lid's stud goes over {}, and nothing called that comes through a wall", under));
        };
        let long = mm(stud, "body.long")?;
        let r = mm(stud, "body.hole")? / 2.0;
        let steel = scene.material("stainless", "#c9ccd1", 0.9, 0.3);
        let mut rod = Prim::new(steel);
        rod.rod(p(e.x, lid_in, e.z), p(e.x, lid_in - long, e.z), r, 12);
        scene.thing("lid stud", "lid", "the stud pressed into the lid that the lid's bond wire is bolted to", vec![rod]);
        scene.solid("the lid's stud", "box", cube(p(e.x - r, lid_in - long, e.z - r), p(e.x + r, lid_in, e.z + r)), Role::Earth);
    }
    // The wires.
    let wires = product.list("wires")?.clone();
    for wire in &wires {
        let name = String::from(field(wire, "name").unwrap_or("?"));
        let part = String::from(field(wire, "part").unwrap_or("?"));
        let file = files.part(&part)?;
        let r = if file.has("body.conductor") { mm(file, "body.conductor")? / 2.0 } else { mm(file, "body.outside")? / 2.0 };
        let tint = match field(wire, "colour") {
            Some(c) => String::from(file.text(&format!("body.colours.{}", c)).unwrap_or("#808080")),
            None => String::from("#808080"),
        };
        let m = scene.material(&format!("wire {}", tint), &tint, 0.0, 0.55);
        let mut points: Vec<P> = Vec::new();
        let mut joined: Vec<String> = Vec::new();
        let mut last_out: Option<P> = None;
        for end in ["from", "to"] {
            let spec = match wire.get(end) {
                Some(spec) => spec,
                None => return Err(format!("the wire {} has no {}", name, end)),
            };
            let mut here: Option<P> = None;
            if let Some(t) = field(spec, "through") {
                joined.push(format!("through:{}", t));
                for (n, at, _) in &ends {
                    if n.as_str() == t {
                        here = Some(*at);
                    }
                }
            } else if let Some(d) = field(spec, "terminal") {
                joined.push(format!("part:{}", d));
                let pin = field(spec, "pin").unwrap_or("1");
                for e in &scene.entries {
                    if e.part.as_str() == d && e.pin.as_str() == pin {
                        here = Some(e.at);
                        last_out = Some(add(e.at, scale(e.out, e.ferrule)));
                    }
                }
            } else if let Some(under) = field(spec, "lid") {
                // To the lid, over the place where the named thing comes through the wall.
                joined.push(String::from("box"));
                for (n, at, _) in &ends {
                    if n.as_str() == under {
                        here = Some(p(at.x, lid_in, at.z));
                    }
                }
            }
            let here = match here {
                Some(here) => here,
                None => return Err(format!("the wire {} can't find its {}", name, end)),
            };
            if end == "from" {
                points.push(here);
                if let Some(Json::List(via)) = wire.get("via") {
                    for v in via {
                        let Json::List(xyz) = v else {
                            return Err(format!("a point of the wire {} isn't three lengths", name));
                        };
                        if xyz.len() != 3 {
                            return Err(format!("a point of the wire {} isn't three lengths", name));
                        }
                        points.push(p(value_mm(&xyz[0])?, value_mm(&xyz[2])?, value_mm(&xyz[1])?));
                    }
                }
            } else {
                if let Some(o) = last_out {
                    points.push(o);
                }
                points.push(here);
            }
        }
        let mut prim = Prim::new(m);
        let mut k = 0;
        while k + 1 < points.len() {
            prim.rod(points[k], points[k + 1], r, 12);
            // The last piece is the ferrule in the terminal, and counts as part of it.
            let role = Role::Wire;
            scene.rod_solid(&format!("wire {}", name), &format!("wire:{}", name), Rod { a: points[k], b: points[k + 1], r }, role);
            k += 1;
        }
        scene.thing(&format!("wire {}", name), "wires", &format!("{}: {}", name, part), vec![prim]);
        scene.runs.push(Run { name: name.clone(), part: part.clone(), ends: joined, points, r });
    }
    Ok(scene)
}
