//! glTF 2.0 in its binary form: written for the product's own solids, and read for where KiCad put each part's model.

use crate::geom::{cube, p, Cube, P};
use crate::mesh::Prim;
use json::Json;

pub struct Material {
    pub name: String,
    /// Red, green and blue, from 0 to 1, as a screen shows them.
    pub colour: (f64, f64, f64),
    pub metal: f64,
    pub rough: f64,
}

/// A thing in the picture that the viewer can pick, hide and move: a part, a wire, the lid.
pub struct Thing {
    pub name: String,
    /// Which set it moves with when the box is opened: base, lid, board, wires, outside.
    pub group: String,
    /// What it is, for the viewer's label.
    pub what: String,
    pub prims: Vec<Prim>,
}

/// A colour as `#rrggbb`, in the sRGB that screens use, turned into the linear light that glTF asks for.
pub fn colour(text: &str) -> (f64, f64, f64) {
    let bytes = text.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return (0.5, 0.5, 0.5);
    }
    let mut v = [0.0, 0.0, 0.0];
    let mut k = 0;
    while k < 3 {
        let hi = hex(bytes[1 + 2 * k]);
        let lo = hex(bytes[2 + 2 * k]);
        let s = (hi * 16 + lo) as f64 / 255.0;
        // The cubic that stands close to the sRGB curve: within a few hundredths, enough for a picture.
        v[k] = 0.012522878 * s + 0.682171111 * s * s + 0.305306011 * s * s * s;
        k += 1;
    }
    (v[0], v[1], v[2])
}

fn hex(b: u8) -> u32 {
    if b >= b'0' && b <= b'9' {
        (b - b'0') as u32
    } else if b >= b'a' && b <= b'f' {
        (b - b'a') as u32 + 10
    } else if b >= b'A' && b <= b'F' {
        (b - b'A') as u32 + 10
    } else {
        0
    }
}

fn number(value: f64) -> String {
    // Six places are a micrometre of a metre, finer than anything drawn here.
    crate::pack::fixed(value, 6)
}

/// The whole file, each thing's meshes packed small (see `pack`), and squeezed too if `squeeze`. Lengths in the solids
/// are millimetres; the file has metres.
pub fn write(things: &Vec<Thing>, materials: &Vec<Material>, squeeze: bool) -> Vec<u8> {
    let mut out = crate::pack::Out::new(squeeze);
    let (mut meshes, mut nodes, mut children) = (Vec::new(), Vec::new(), Vec::new());
    for thing in things {
        // A part on the board is drawn with the board, from its maker's drawing: see `view`.
        if thing.name.ends_with("'s body") {
            continue;
        }
        // The thing's own box, in metres, over all its colours: its meshes are packed in steps across it.
        let (mut lo, mut hi) = ([f64::MAX; 3], [-f64::MAX; 3]);
        for prim in &thing.prims {
            if prim.idx.len() == 0 {
                continue;
            }
            let mut k = 0;
            while k < prim.pos.len() {
                let v = prim.pos[k] / 1000.0;
                let axis = k % 3;
                lo[axis] = if v < lo[axis] { v } else { lo[axis] };
                hi[axis] = if v > hi[axis] { v } else { hi[axis] };
                k += 1;
            }
        }
        if lo[0] == f64::MAX {
            continue;
        }
        let frame = crate::pack::frame(lo, hi);
        let mut prims = Vec::new();
        for prim in &thing.prims {
            if prim.idx.len() == 0 {
                continue;
            }
            let mut metres = Vec::new();
            for v in &prim.pos {
                metres.push(*v / 1000.0);
            }
            let packed = crate::pack::pack(&frame, &metres, &prim.nor, &prim.idx);
            if packed.idx.len() > 0 {
                prims.push(out.prim(&packed, prim.material));
            }
        }
        if prims.len() == 0 {
            continue;
        }
        meshes.push(format!("{{\"name\":\"{}\",\"primitives\":[{}]}}", plain(&thing.name), prims.join(",")));
        nodes.push(format!(
            "{{\"name\":\"{}\",\"mesh\":{},{},\"extras\":{{\"group\":\"{}\",\"what\":\"{}\"}}}}",
            plain(&thing.name), meshes.len() - 1, crate::pack::placing(&frame), plain(&thing.group), plain(&thing.what)
        ));
        children.push(format!("{}", nodes.len()));
    }
    let mut mats = Vec::new();
    for m in materials {
        mats.push(format!(
            "{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":{},\"roughnessFactor\":{}}},\"doubleSided\":true}}",
            plain(&m.name), number(m.colour.0), number(m.colour.1), number(m.colour.2), number(m.metal), number(m.rough)
        ));
    }
    let mut all_nodes = vec![format!("{{\"name\":\"product\",\"children\":[{}]}}", children.join(","))];
    for node in nodes {
        all_nodes.push(node);
    }
    out.file(&all_nodes, &meshes, &mats, "Kirchhoff product designer")
}

/// A name as JSON may hold it without escapes.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c != '"' && c != '\\' && c >= ' ' {
            out.push(c);
        }
    }
    out
}

/// Where a model lies: a turn and a shift, as a glTF node has them.
#[derive(Clone, Copy)]
pub struct Place {
    pub at: P,
    /// A quaternion: x, y, z and w.
    pub q: [f64; 4],
}

pub fn turn(q: [f64; 4], v: P) -> P {
    // v + 2w(q x v) + 2 q x (q x v)
    let u = p(q[0], q[1], q[2]);
    let t = crate::geom::scale(crate::geom::cross(u, v), 2.0);
    crate::geom::add(crate::geom::add(v, crate::geom::scale(t, q[3])), crate::geom::cross(u, t))
}

fn times(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub fn then(outer: Place, inner: Place) -> Place {
    Place { at: crate::geom::add(outer.at, turn(outer.q, inner.at)), q: times(outer.q, inner.q) }
}

pub fn numbers(value: Option<&Json>) -> Vec<f64> {
    let mut out = Vec::new();
    if let Some(Json::List(items)) = value {
        for item in items {
            if let Json::Number(text) = item {
                out.push(match text.parse::<f64>() {
                    Ok(v) => v,
                    Err(_) => 0.0,
                });
            }
        }
    }
    out
}

pub fn index(value: Option<&Json>) -> Option<usize> {
    match value {
        Some(Json::Number(text)) => match text.parse::<usize>() {
            Ok(v) => Some(v),
            Err(_) => None,
        },
        _ => None,
    }
}

/// A model that KiCad placed, by the name of its node: where its corners lie, in millimetres in KiCad's frame, which
/// has y up from the board's back face.
pub struct Placed {
    pub name: String,
    pub bounds: Cube,
    /// Triangles in its meshes.
    pub triangles: usize,
}

/// Reads the JSON part of a binary glTF file, and finds every named node under the scene's roots with its bounds.
pub fn models(bytes: &Vec<u8>) -> Result<Vec<Placed>, String> {
    if bytes.len() < 20 || bytes[0] != b'g' || bytes[1] != b'l' || bytes[2] != b'T' || bytes[3] != b'F' {
        return Err(String::from("the 3D file isn't binary glTF"));
    }
    let size = bytes[12] as usize | (bytes[13] as usize) << 8 | (bytes[14] as usize) << 16 | (bytes[15] as usize) << 24;
    if 20 + size > bytes.len() {
        return Err(String::from("the 3D file is cut short"));
    }
    let mut text = String::new();
    let mut k = 20;
    while k < 20 + size {
        text.push(bytes[k] as char);
        k += 1;
    }
    let root = json::parse(&text)?;
    let nodes = match root.get("nodes") {
        Some(Json::List(nodes)) => nodes,
        _ => return Err(String::from("the 3D file has no nodes")),
    };
    let meshes = match root.get("meshes") {
        Some(Json::List(meshes)) => meshes,
        _ => return Err(String::from("the 3D file has no meshes")),
    };
    let accessors = match root.get("accessors") {
        Some(Json::List(accessors)) => accessors,
        _ => return Err(String::from("the 3D file has no accessors")),
    };
    let mut roots = Vec::new();
    if let Some(Json::List(scenes)) = root.get("scenes") {
        if scenes.len() > 0 {
            if let Some(Json::List(list)) = scenes[0].get("nodes") {
                for one in list {
                    if let Some(i) = index(Some(one)) {
                        roots.push(i);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    // A walk down the tree with the place of each node's parent. A part's node is a node with a name that doesn't
    // start with KiCad's "=>" for a shape's copy.
    let mut stack: Vec<(usize, Place, Option<usize>)> = Vec::new();
    for r in roots {
        stack.push((r, Place { at: p(0.0, 0.0, 0.0), q: [0.0, 0.0, 0.0, 1.0] }, None));
    }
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
            if owner.is_none() && !name.starts_with("=>") && name.len() > 0 {
                out.push(Placed { name: name.clone(), bounds: cube(p(f64::MAX, f64::MAX, f64::MAX), p(f64::MAX, f64::MAX, f64::MAX)), triangles: 0 });
                owner = Some(out.len() - 1);
            }
        }
        if let (Some(m), Some(o)) = (index(node.get("mesh")), owner) {
            if m < meshes.len() {
                if let Some(Json::List(prims)) = meshes[m].get("primitives") {
                    for prim in prims {
                        let at = match prim.get("attributes") {
                            Some(attributes) => index(attributes.get("POSITION")),
                            None => None,
                        };
                        if let Some(a) = at {
                            if a < accessors.len() {
                                let lo = numbers(accessors[a].get("min"));
                                let hi = numbers(accessors[a].get("max"));
                                if lo.len() == 3 && hi.len() == 3 {
                                    let mut c = 0;
                                    while c < 8 {
                                        let corner = p(
                                            if c & 1 == 0 { lo[0] } else { hi[0] },
                                            if c & 2 == 0 { lo[1] } else { hi[1] },
                                            if c & 4 == 0 { lo[2] } else { hi[2] },
                                        );
                                        let w = crate::geom::add(here.at, turn(here.q, corner));
                                        let mm = p(w.x * 1000.0, w.y * 1000.0, w.z * 1000.0);
                                        let b = out[o].bounds;
                                        out[o].bounds = if b.lo.x == f64::MAX { cube(mm, mm) } else { b.with(&cube(mm, mm)) };
                                        c += 1;
                                    }
                                }
                            }
                        }
                        if let Some(ix) = index(prim.get("indices")) {
                            if ix < accessors.len() {
                                if let Some(count) = index(accessors[ix].get("count")) {
                                    out[o].triangles += count / 3;
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(Json::List(kids)) = node.get("children") {
            for kid in kids {
                if let Some(k) = index(Some(kid)) {
                    stack.push((k, here, owner));
                }
            }
        }
    }
    let mut kept = Vec::new();
    for one in out {
        if one.bounds.lo.x != f64::MAX {
            kept.push(one);
        }
    }
    Ok(kept)
}
