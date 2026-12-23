//! KiCad's 3D picture of the board, made light enough for a phone to turn.
//!
//! KiCad writes each face of each part's model as a mesh of its own: 13,330 of them for the micro-inverter, each a draw
//! call for the phone, twice over with the shadow. Here the meshes that share a look (a material) are gathered into
//! one, in runs of at most 65,535 corners so that a corner's number fits in 16 bits, packed small (see `pack`) and
//! squeezed (see `meshopt`).
//! Each mesh keeps beside it which part each run of its triangles belongs to, so that a tap still finds the part and a
//! finding can still light it. Nothing is moved by more than half a step, which `lean` prints.

use crate::geom::p;
use crate::glb::{index, numbers, then, turn, Place};
use json::Json;

pub struct Lean {
    pub bytes: Vec<u8>,
    /// Meshes as KiCad wrote them, and as they are now.
    pub was: usize,
    pub now: usize,
    pub corners_was: usize,
    pub corners_now: usize,
    pub triangles: usize,
    /// One step, in metres.
    pub step: f64,
}

/// One of KiCad's meshes, moved into the board's frame.
struct Piece {
    owner: usize,
    look: usize,
    pos: Vec<f64>,
    nor: Vec<f64>,
    idx: Vec<u32>,
}

fn word(b: &Vec<u8>, at: usize) -> u32 {
    b[at] as u32 | (b[at + 1] as u32) << 8 | (b[at + 2] as u32) << 16 | (b[at + 3] as u32) << 24
}

/// The number that a 32-bit float's bits hold, exactly, as a 64-bit one.
fn float(bits: u32) -> f64 {
    let sign = (bits >> 31) as u64;
    let exp = ((bits >> 23) & 0xff) as u64;
    let frac = (bits & 0x7f_ffff) as u64;
    if exp == 255 {
        // Infinity or not a number, which no model should hold.
        return 0.0;
    }
    if exp == 0 {
        // Zero, or below the smallest normal float: the fraction times 2 to the -149.
        let v = frac as f64 * 1.401298464324817e-45;
        return if sign == 1 { -v } else { v };
    }
    f64::from_bits((sign << 63) | ((exp + 1023 - 127) << 52) | (frac << 29))
}

fn list<'a>(root: &'a Json, key: &str) -> Result<&'a Vec<Json>, String> {
    match root.get(key) {
        Some(Json::List(items)) => Ok(items),
        _ => Err(format!("the 3D file has no {}", key)),
    }
}

fn count(value: &Json, key: &str) -> usize {
    match index(value.get(key)) {
        Some(n) => n,
        None => 0,
    }
}

/// Where an accessor's numbers start in the file, how far apart its items stand, and how many there are.
fn reach(accessors: &Vec<Json>, views: &Vec<Json>, bin: usize, a: usize, size: usize) -> Result<(usize, usize, usize), String> {
    if a >= accessors.len() {
        return Err(format!("the 3D file has no accessor {}", a));
    }
    let accessor = &accessors[a];
    let v = count(accessor, "bufferView");
    if v >= views.len() {
        return Err(format!("the 3D file has no buffer view {}", v));
    }
    let view = &views[v];
    let stride = match index(view.get("byteStride")) {
        Some(s) => s,
        None => size,
    };
    Ok((bin + count(view, "byteOffset") + count(accessor, "byteOffset"), stride, count(accessor, "count")))
}

fn vectors(bytes: &Vec<u8>, accessors: &Vec<Json>, views: &Vec<Json>, bin: usize, a: usize) -> Result<Vec<f64>, String> {
    if count(&accessors[a], "componentType") != 5126 {
        return Err(String::from("the 3D file has corners that aren't 32-bit floats"));
    }
    let (start, stride, n) = reach(accessors, views, bin, a, 12)?;
    if n > 0 && start + stride * (n - 1) + 12 > bytes.len() {
        return Err(String::from("the 3D file is cut short"));
    }
    let mut out = Vec::new();
    let mut k = 0;
    while k < n {
        let at = start + stride * k;
        out.push(float(word(bytes, at)));
        out.push(float(word(bytes, at + 4)));
        out.push(float(word(bytes, at + 8)));
        k += 1;
    }
    Ok(out)
}

fn corners(bytes: &Vec<u8>, accessors: &Vec<Json>, views: &Vec<Json>, bin: usize, a: usize) -> Result<Vec<u32>, String> {
    let kind = count(&accessors[a], "componentType");
    let size = if kind == 5121 { 1 } else if kind == 5123 { 2 } else if kind == 5125 { 4 } else { 0 };
    if size == 0 {
        return Err(String::from("the 3D file has triangles of a kind it can't hold"));
    }
    let (start, stride, n) = reach(accessors, views, bin, a, size)?;
    if n > 0 && start + stride * (n - 1) + size > bytes.len() {
        return Err(String::from("the 3D file is cut short"));
    }
    let mut out = Vec::new();
    let mut k = 0;
    while k < n {
        let at = start + stride * k;
        out.push(if size == 1 {
            bytes[at] as u32
        } else if size == 2 {
            bytes[at] as u32 | (bytes[at + 1] as u32) << 8
        } else {
            word(bytes, at)
        });
        k += 1;
    }
    Ok(out)
}

/// A material's look, without its name: two that look the same are drawn as one.
fn look_of(material: &Json) -> String {
    let mut fields = Vec::new();
    if let Json::Object(all) = material {
        for (name, value) in all {
            if name.as_str() != "name" {
                fields.push((name.clone(), value.clone()));
            }
        }
    }
    let mut out = String::new();
    Json::Object(fields).write(&mut out);
    out
}

/// Gathers a run of pieces of one look into a mesh, and writes it.
pub struct Run {
    pub pos: Vec<f64>,
    pub nor: Vec<f64>,
    pub idx: Vec<u32>,
    /// The owner of each triangle.
    pub owners: Vec<usize>,
}

impl Run {
    pub fn new() -> Run {
        Run { pos: Vec::new(), nor: Vec::new(), idx: Vec::new(), owners: Vec::new() }
    }
}

pub struct Sink {
    pub out: crate::pack::Out,
    pub nodes: Vec<String>,
    pub meshes: Vec<String>,
    pub corners: usize,
    pub triangles: usize,
}

pub fn flush(sink: &mut Sink, run: &Run, look: usize, frame: &crate::pack::Frame, owners: &Vec<String>) {
    if run.idx.len() == 0 {
        return;
    }
    let packed = crate::pack::pack(frame, &run.pos, &run.nor, &run.idx);
    if packed.idx.len() == 0 {
        return;
    }
    // Which part each run of the kept triangles belongs to: its name, its first triangle and how many.
    let mut parts: Vec<String> = Vec::new();
    let (mut at, mut kept) = (0, 0);
    let mut current: Option<usize> = None;
    let mut first = 0;
    while at < packed.kept.len() {
        if packed.kept[at] {
            let owner = run.owners[at];
            if current != Some(owner) {
                if let Some(o) = current {
                    parts.push(format!("[\"{}\",{},{}]", crate::glb::plain(&owners[o]), first, kept - first));
                }
                current = Some(owner);
                first = kept;
            }
            kept += 1;
        }
        at += 1;
    }
    if let Some(o) = current {
        parts.push(format!("[\"{}\",{},{}]", crate::glb::plain(&owners[o]), first, kept - first));
    }
    sink.corners += packed.at.len() / 3;
    sink.triangles += packed.idx.len() / 3;
    let prim = sink.out.prim(&packed, look);
    sink.meshes.push(format!("{{\"primitives\":[{}]}}", prim));
    sink.nodes.push(format!(
        "{{\"name\":\"board {}\",\"mesh\":{},{},\"extras\":{{\"parts\":[{}]}}}}",
        sink.meshes.len(), sink.meshes.len() - 1, crate::pack::placing(frame), parts.join(",")
    ));
}

/// Reads KiCad's binary glTF file and writes the light one, squeezed too if `squeeze`.
pub fn board(bytes: &Vec<u8>, squeeze: bool) -> Result<Lean, String> {
    if bytes.len() < 28 || bytes[0] != b'g' || bytes[1] != b'l' || bytes[2] != b'T' || bytes[3] != b'F' {
        return Err(String::from("the 3D file isn't binary glTF"));
    }
    let size = word(bytes, 12) as usize;
    if 28 + size > bytes.len() {
        return Err(String::from("the 3D file is cut short"));
    }
    let mut text = String::new();
    let mut k = 20;
    while k < 20 + size {
        text.push(bytes[k] as char);
        k += 1;
    }
    // The binary chunk follows the text, after its own length and kind.
    let bin = 20 + size + 8;
    let root = json::parse(&text)?;
    let nodes = list(&root, "nodes")?;
    let meshes = list(&root, "meshes")?;
    let accessors = list(&root, "accessors")?;
    let views = list(&root, "bufferViews")?;
    let materials = list(&root, "materials")?;

    // The looks, each once, and which look each material has.
    let mut looks: Vec<(String, usize)> = Vec::new();
    let mut look_of_material = Vec::new();
    let mut m = 0;
    while m < materials.len() {
        let key = look_of(&materials[m]);
        let mut found = looks.len();
        let mut l = 0;
        while l < looks.len() {
            if looks[l].0.as_str() == key.as_str() {
                found = l;
            }
            l += 1;
        }
        if found == looks.len() {
            looks.push((key, m));
        }
        look_of_material.push(found);
        m += 1;
    }

    // A walk down the tree, as `glb::models` takes it: a part's node is a named node that isn't KiCad's "=>" copy of a
    // shape, and what lies under no part is the board itself, its copper, mask and print.
    let mut owners: Vec<String> = vec![String::from("board")];
    let mut pieces: Vec<Piece> = Vec::new();
    let mut roots = Vec::new();
    if let Some(Json::List(scenes)) = root.get("scenes") {
        if scenes.len() > 0 {
            if let Some(Json::List(found)) = scenes[0].get("nodes") {
                for one in found {
                    if let Some(i) = index(Some(one)) {
                        roots.push(i);
                    }
                }
            }
        }
    }
    let mut stack: Vec<(usize, Place, usize)> = Vec::new();
    for r in roots {
        stack.push((r, Place { at: p(0.0, 0.0, 0.0), q: [0.0, 0.0, 0.0, 1.0] }, 0));
    }
    let mut was = 0;
    let mut corners_was = 0;
    let mut guard = 0;
    while stack.len() > 0 && guard < 1_000_000 {
        guard += 1;
        let (i, parent, owner) = match stack.pop() {
            Some(one) => one,
            None => break,
        };
        if i >= nodes.len() {
            continue;
        }
        let node = &nodes[i];
        let t = numbers(node.get("translation"));
        let r = numbers(node.get("rotation"));
        let local = Place {
            at: if t.len() == 3 { p(t[0], t[1], t[2]) } else { p(0.0, 0.0, 0.0) },
            q: if r.len() == 4 { [r[0], r[1], r[2], r[3]] } else { [0.0, 0.0, 0.0, 1.0] },
        };
        let here = then(parent, local);
        let mut owner = owner;
        if let Some(Json::Text(name)) = node.get("name") {
            if owner == 0 && !name.starts_with("=>") && name.len() > 0 {
                owners.push(name.clone());
                owner = owners.len() - 1;
            }
        }
        if let Some(mesh) = index(node.get("mesh")) {
            if mesh < meshes.len() {
                if let Some(Json::List(prims)) = meshes[mesh].get("primitives") {
                    for prim in prims {
                        let mode = match index(prim.get("mode")) {
                            Some(mode) => mode,
                            None => 4,
                        };
                        let (pos_at, nor_at) = match prim.get("attributes") {
                            Some(attributes) => (index(attributes.get("POSITION")), index(attributes.get("NORMAL"))),
                            None => (None, None),
                        };
                        let (Some(pa), Some(na), Some(ia)) = (pos_at, nor_at, index(prim.get("indices"))) else {
                            continue;
                        };
                        if mode != 4 || pa >= accessors.len() || na >= accessors.len() || ia >= accessors.len() {
                            continue;
                        }
                        let raw = vectors(bytes, accessors, views, bin, pa)?;
                        let normals = vectors(bytes, accessors, views, bin, na)?;
                        let idx = corners(bytes, accessors, views, bin, ia)?;
                        let mut pos = Vec::new();
                        let mut nor = Vec::new();
                        let mut c = 0;
                        while c + 2 < raw.len() {
                            let w = crate::geom::add(here.at, turn(here.q, p(raw[c], raw[c + 1], raw[c + 2])));
                            pos.push(w.x);
                            pos.push(w.y);
                            pos.push(w.z);
                            let n = if c + 2 < normals.len() { turn(here.q, p(normals[c], normals[c + 1], normals[c + 2])) } else { p(0.0, 1.0, 0.0) };
                            nor.push(n.x);
                            nor.push(n.y);
                            nor.push(n.z);
                            c += 3;
                        }
                        let material = match index(prim.get("material")) {
                            Some(m) => m,
                            None => 0,
                        };
                        let look = if material < look_of_material.len() { look_of_material[material] } else { 0 };
                        was += 1;
                        corners_was += pos.len() / 3;
                        pieces.push(Piece { owner, look, pos, nor, idx });
                    }
                }
            }
        }
        if let Some(Json::List(kids)) = node.get("children") {
            // Pushed last first, so that they come off the stack in the file's order.
            let mut k = kids.len();
            while k > 0 {
                k -= 1;
                if let Some(kid) = index(Some(&kids[k])) {
                    stack.push((kid, here, owner));
                }
            }
        }
    }

    // One frame across the whole board, so that every mesh stands in the same steps.
    let (mut lo, mut hi) = ([f64::MAX; 3], [-f64::MAX; 3]);
    for piece in &pieces {
        let mut k = 0;
        while k < piece.pos.len() {
            let axis = k % 3;
            let v = piece.pos[k];
            lo[axis] = if v < lo[axis] { v } else { lo[axis] };
            hi[axis] = if v > hi[axis] { v } else { hi[axis] };
            k += 1;
        }
    }
    if lo[0] == f64::MAX {
        return Err(String::from("the 3D file has no triangles"));
    }
    let frame = crate::pack::frame(lo, hi);

    let mut sink = Sink { out: crate::pack::Out::new(squeeze), nodes: Vec::new(), meshes: Vec::new(), corners: 0, triangles: 0 };
    let mut l = 0;
    while l < looks.len() {
        let mut run = Run::new();
        for piece in &pieces {
            if piece.look != l {
                continue;
            }
            let n = piece.pos.len() / 3;
            if run.pos.len() / 3 + n > 65535 {
                flush(&mut sink, &run, l, &frame, &owners);
                run = Run::new();
            }
            let base = (run.pos.len() / 3) as u32;
            for v in &piece.pos {
                run.pos.push(*v);
            }
            for v in &piece.nor {
                run.nor.push(*v);
            }
            let mut t = 0;
            while t + 2 < piece.idx.len() {
                run.idx.push(base + piece.idx[t]);
                run.idx.push(base + piece.idx[t + 1]);
                run.idx.push(base + piece.idx[t + 2]);
                run.owners.push(piece.owner);
                t += 3;
            }
        }
        flush(&mut sink, &run, l, &frame, &owners);
        l += 1;
    }

    let mut kids = Vec::new();
    let mut k = 0;
    while k < sink.nodes.len() {
        kids.push(format!("{}", k + 1));
        k += 1;
    }
    let mut all_nodes = vec![format!("{{\"name\":\"board\",\"children\":[{}]}}", kids.join(","))];
    for node in &sink.nodes {
        all_nodes.push(node.clone());
    }
    let mut mats = Vec::new();
    for (_, m) in &looks {
        let mut one = String::new();
        materials[*m].write(&mut one);
        mats.push(one);
    }
    let now = sink.meshes.len();
    let (corners_now, triangles) = (sink.corners, sink.triangles);
    let bytes = sink.out.file(&all_nodes, &sink.meshes, &mats, "Kirchhoff product designer, from KiCad's picture");
    Ok(Lean { bytes, was, now, corners_was, corners_now, triangles, step: frame.step })
}
