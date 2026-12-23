//! Writes the board as a scene for a path tracer: the bare board with its holes, its two faces drawn from the Gerber files,
//! every part from its maker's drawing with its marking, and the solder. The scene is laid out as Backplane's renderer
//! reads it (native/sexcrandr_wgpu, MIT), in place of the step that they write in Python. Nothing of theirs is in here.

use crate::files::{mm, Files};
use crate::gerber;
use crate::glb::colour;
use crate::land::land;
use crate::parts::{bare, catalogue, drilled, gather, lay, part, read, shade, skin, Skin, Spot, Without};
use crate::raster::{face, Look, Looks, Maps, Sheet};
use json::Json;
use shape::family::Fine;
use shape::geom::p;
use shape::mesh::Prim;
use shape::solid::{less, more};

fn look(all: &Json, name: &str, flat: bool) -> Result<Look, String> {
    let Some(one) = all.get("board").and_then(|list| list.get(name)) else {
        return Err(format!("catalogue/finishes.json has no board look {}", name));
    };
    let bytes = shade(one).as_bytes();
    let mut rgb = [0.5, 0.5, 0.5];
    let mut k = 0;
    while k < 3 && bytes.len() == 7 {
        match u32::from_str_radix(&shade(one)[1 + 2 * k..3 + 2 * k], 16) {
            Ok(v) => rgb[k] = v as f64 / 255.0,
            Err(_) => return Err(format!("{} has no colour", name)),
        }
        k += 1;
    }
    if flat {
        return Ok(Look { colour: rgb, rough: 0.6, metal: 0.0, coat: 0.0, coat_rough: 0.2 });
    }
    Ok(Look { colour: rgb, rough: part(one, "rough"), metal: part(one, "metal"), coat: part(one, "coat"), coat_rough: part(one, "coat_rough") })
}

/// A mesh for the scene file: its triangles, and for the board's faces where each corner lies in the picture.
struct Mesh<'a> {
    name: String,
    prims: Vec<(&'a Prim, usize)>,
    /// The board's size and which way its picture's second axis turns, for a face with pictures.
    pictured: Option<(f64, f64, f64)>,
}

fn four(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&(v as f32).to_le_bytes());
}

fn number(v: f64) -> String {
    crate::pack::fixed(v, 6)
}

/// The meshes as a plain glTF binary, in metres.
fn glb(meshes: &Vec<Mesh>, skins: &Vec<(String, Skin)>) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut nodes, mut bodies) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for mesh in meshes {
        let mut prims = Vec::new();
        for (prim, skin) in &mesh.prims {
            if prim.idx.len() == 0 {
                continue;
            }
            let count = prim.pos.len() / 3;
            let (mut lo, mut hi) = ([f64::MAX; 3], [-f64::MAX; 3]);
            let from = bin.len();
            let mut k = 0;
            while k < prim.pos.len() {
                let v = (prim.pos[k] / 1000.0) as f32 as f64;
                lo[k % 3] = less(lo[k % 3], v);
                hi[k % 3] = more(hi[k % 3], v);
                four(&mut bin, v);
                k += 1;
            }
            views.push((from, bin.len() - from));
            accessors.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
                views.len() - 1, count, number(lo[0]), number(lo[1]), number(lo[2]), number(hi[0]), number(hi[1]), number(hi[2])));
            let mut names = format!("\"POSITION\":{}", accessors.len() - 1);
            let from = bin.len();
            for v in &prim.nor {
                four(&mut bin, *v);
            }
            views.push((from, bin.len() - from));
            accessors.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\"}}", views.len() - 1, count));
            names.push_str(&format!(",\"NORMAL\":{}", accessors.len() - 1));
            if let Some((w, h, hand)) = mesh.pictured {
                let from = bin.len();
                let mut k = 0;
                while k < count {
                    four(&mut bin, prim.pos[3 * k] / w);
                    four(&mut bin, prim.pos[3 * k + 2] / h);
                    k += 1;
                }
                views.push((from, bin.len() - from));
                accessors.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC2\"}}", views.len() - 1, count));
                names.push_str(&format!(",\"TEXCOORD_0\":{}", accessors.len() - 1));
                let from = bin.len();
                k = 0;
                while k < count {
                    for v in [1.0, 0.0, 0.0, hand] {
                        four(&mut bin, v);
                    }
                    k += 1;
                }
                views.push((from, bin.len() - from));
                accessors.push(format!("{{\"bufferView\":{},\"componentType\":5126,\"count\":{},\"type\":\"VEC4\"}}", views.len() - 1, count));
                names.push_str(&format!(",\"TANGENT\":{}", accessors.len() - 1));
            }
            let from = bin.len();
            for v in &prim.idx {
                bin.extend_from_slice(&v.to_le_bytes());
            }
            views.push((from, bin.len() - from));
            accessors.push(format!("{{\"bufferView\":{},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}", views.len() - 1, prim.idx.len()));
            prims.push(format!("{{\"attributes\":{{{}}},\"indices\":{},\"material\":{}}}", names, accessors.len() - 1, skin));
        }
        nodes.push(format!("{{\"name\":\"{}\",\"mesh\":{}}}", mesh.name, bodies.len()));
        bodies.push(format!("{{\"name\":\"{}\",\"primitives\":[{}]}}", mesh.name, prims.join(",")));
    }
    let mut mats = Vec::new();
    for (name, s) in skins {
        let coat = if s.coat > 0.0 { format!(",\"extensions\":{{\"KHR_materials_clearcoat\":{{\"clearcoatFactor\":{},\"clearcoatRoughnessFactor\":{}}}}}", number(s.coat), number(s.coat_rough)) } else { String::new() };
        mats.push(format!("{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":{},\"roughnessFactor\":{}}},\"doubleSided\":true{}}}",
            crate::glb::plain(name), number(s.colour.0), number(s.colour.1), number(s.colour.2), number(s.metal), number(s.rough), coat));
    }
    let mut spans = Vec::new();
    for (from, long) in &views {
        spans.push(format!("{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{}}}", from, long));
    }
    let mut roots = Vec::new();
    let mut k = 0;
    while k < nodes.len() {
        roots.push(format!("{}", k));
        k += 1;
    }
    let mut head = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Kirchhoff product designer\"}},\"extensionsUsed\":[\"KHR_materials_clearcoat\"],\"scene\":0,\"scenes\":[{{\"nodes\":[{}]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        roots.join(","), nodes.join(","), bodies.join(","), mats.join(","), accessors.join(","), spans.join(","), bin.len()
    );
    while head.len() % 4 != 0 {
        head.push(' ');
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    for v in [2u32, (28 + head.len() + bin.len()) as u32, head.len() as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(head.as_bytes());
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

/// The two faces of the board, drawn from the layers that go to its maker, `wide` pixels along the board.
pub fn faces(files: &Files, results: &str, looks_file: &Json, small: &Vec<(f64, f64, f64)>, without: &Without, wide: usize) -> Result<(usize, usize, Maps, Maps), String> {
    let design = &files.design;
    let (w, h) = (design.width as f64 / 1.0e6, design.height as f64 / 1.0e6);
    let base = format!("{}/factory/{}", results, design.name);
    let fine = wide as f64 / w;
    let (pw, ph) = (wide, (h * fine).round() as usize);
    let sheet = |name: &str| -> Result<Sheet, String> {
        let mut one = Sheet::new(pw, ph, fine);
        for piece in &gerber::layer(&read(&format!("{}-{}.gbr", base, name))?, h)? {
            one.draw(piece);
        }
        Ok(one)
    };
    let flat = without.finishes;
    let looks = Looks {
        mask_copper: look(looks_file, "mask_copper", flat)?, mask_bare: look(looks_file, "mask_bare", flat)?, pad: look(looks_file, "pad", flat)?,
        laminate: look(looks_file, "laminate", flat)?, ink: look(looks_file, "ink", flat)?,
    };
    let silk = sheet("F_Silkscreen")?;
    let none = Vec::new();
    let (step, dimples) = if without.texture { (0.0, &none) } else { (mm(&files.device, "box.copper")?, small) };
    let front = face(&sheet("F_Cu")?, &sheet("F_Mask")?, Some(&silk), dimples, step, &looks);
    let back = face(&sheet("B_Cu")?, &sheet("B_Mask")?, None, dimples, step, &looks);
    Ok((pw, ph, front, back))
}

/// Writes the whole scene into `out`. `detail` is how many pixels the board's length takes.
pub fn write(files: &Files, results: &str, scene: &crate::scene::Scene, out: &str, without: &Without, detail: usize) -> Result<(), String> {
    let design = &files.design;
    let (w, h) = (design.width as f64 / 1.0e6, design.height as f64 / 1.0e6);
    let thick = mm(&files.device, "box.board")?;
    let (looks_file, letters) = catalogue(files)?;
    let (through, small) = drilled(files, results, &scene.holes)?;
    let flat = without.finishes;
    let (pw, ph, front, back) = faces(files, results, &looks_file, &small, without, detail)?;
    let save = |name: &str, maps: &Maps| -> Result<(), String> {
        let mut plain = Vec::new();
        if without.texture {
            let mut k = 0;
            while k < pw * ph {
                plain.push(128);
                plain.push(128);
                plain.push(255);
                k += 1;
            }
        }
        crate::findings::save_bytes(out, &format!("{}_basecolor.png", name), &crate::png::write(pw, ph, 3, &maps.colour))?;
        crate::findings::save_bytes(out, &format!("{}_surface.png", name), &crate::png::write(pw, ph, 4, &maps.surface))?;
        crate::findings::save_bytes(out, &format!("{}_normal.png", name), &crate::png::write(pw, ph, 3, if without.texture { &plain } else { &maps.slope }))?;
        crate::findings::save_bytes(out, &format!("{}_layers.png", name), &crate::png::write(pw, ph, 4, &maps.layers))
    };
    save("top", &front)?;
    save("bot", &back)?;
    // How high the board's back stands: on the bench, or in its box.
    let lift = if without.whole { scene.below + scene.inside.lo.y - scene.outside.lo.y } else { 0.0 };
    let raised = Spot { x: 0.0, z: 0.0, turns: 0, top: lift };
    let up = |from: &Prim| -> Prim {
        let mut one = Prim::new(0);
        lay(&mut one, from, &raised, 0.0, 0.0);
        one
    };
    let board = bare(w, h, thick, &through);
    let mask = colour(shade(match looks_file.get("board").and_then(|b| b.get("mask_copper")) { Some(one) => one, None => return Err(String::from("no look for the mask")) }));
    let face_skin = || Skin { colour: mask, metal: 0.0, rough: 0.4, coat: 0.0, coat_rough: 0.2 };
    let (top, bottom, edge) = (up(&board.top), up(&board.bottom), up(&board.edge));
    let board_file = glb(&vec![
        Mesh { name: String::from("board_top"), prims: vec![(&top, 0)], pictured: Some((w, h, -1.0)) },
        Mesh { name: String::from("board_bot"), prims: vec![(&bottom, 1)], pictured: Some((w, h, 1.0)) },
        Mesh { name: String::from("board_edge"), prims: vec![(&edge, 2)], pictured: None },
    ], &vec![(String::from("board_top_mat"), face_skin()), (String::from("board_bot_mat"), face_skin()), (String::from("board_edge_mat"), skin(&looks_file, "edge", flat)?)]);
    crate::findings::save_bytes(out, "board.glb", &board_file)?;
    // The parts and the solder.
    let fine = Fine { per: 8, wire: 14, through: thick + 1.2, edge: if without.edges { 0.02 } else { 1.0 } };
    let all = gather(files, &letters, fine, 0.09, without)?;
    let (mut skins, mut sets, mut tin) = (Vec::new(), Vec::new(), Prim::new(0));
    let mut k = 0;
    while k < all.sets.len() {
        if all.names[k].as_str() == "solder" {
            tin = up(&all.sets[k]);
        } else {
            skins.push((all.names[k].clone(), skin(&looks_file, &all.names[k], flat)?));
            sets.push(up(&all.sets[k]));
        }
        k += 1;
    }
    skins.push((String::from("barrel"), skin(&looks_file, "barrel", flat)?));
    sets.push(up(&board.barrels));
    if without.whole {
        // The box round it, from the same scene that the checks and the shop's drawing use.
        let base = skins.len();
        for m in &scene.materials {
            skins.push((format!("box: {}", m.name), Skin { colour: m.colour, metal: m.metal, rough: m.rough, coat: 0.0, coat_rough: 0.2 }));
            sets.push(Prim::new(0));
        }
        let whole = Spot { x: 0.0, z: 0.0, turns: 0, top: -scene.outside.lo.y };
        for thing in &scene.things {
            if thing.name.ends_with("'s body") || (thing.group.as_str() == "lid" && !without.lid) {
                continue;
            }
            for prim in &thing.prims {
                lay(&mut sets[base + prim.material], prim, &whole, 0.0, 0.0);
            }
        }
    }
    let mut prims = Vec::new();
    let (mut triangles, mut k) = (0, 0);
    while k < sets.len() {
        triangles += sets[k].idx.len() / 3;
        prims.push((&sets[k], k));
        k += 1;
    }
    crate::findings::save_bytes(out, "components.glb", &glb(&vec![Mesh { name: String::from("components"), prims, pictured: None }], &skins))?;
    crate::findings::save_bytes(out, "solder.glb", &glb(&vec![Mesh { name: String::from("solder_joints"), prims: vec![(&tin, 0)], pictured: None }], &vec![(String::from("solder"), skin(&looks_file, "solder", flat)?)]))?;
    let mut rows = Vec::new();
    for (n, a, b) in &all.fitted {
        let one = &design.parts[*n];
        if let (Some(f), Some(place)) = (one.footprint, &one.place) {
            let holes = land(design, f).pads.iter().any(|pad| pad.drill > 0.0);
            rows.push(format!("{{\"ref\":\"{}\",\"value\":\"{}\",\"footprint\":\"{}\",\"layer\":\"F.Cu\",\"mount\":\"{}\",\"dnp\":false,\"pos_mm\":[{},{}],\"rot_deg\":{},\"bbox_mm\":[{},{},{},{}]}}",
                one.name, crate::glb::plain(&one.value), design.footprints[f].name, if holes { "tht" } else { "smd" }, number(place.x as f64 / 1.0e6), number(place.y as f64 / 1.0e6), place.turns as u32 * 90,
                number(a.x), number(a.z), number(b.x), number(b.z)));
        }
    }
    let mut assets = vec![String::from("\"board_glb\":\"board.glb\""), String::from("\"components_glb\":\"components.glb\""), String::from("\"solder_glb\":\"solder.glb\"")];
    for side in ["top", "bot"] {
        for map in ["basecolor", "surface", "normal", "layers"] {
            assets.push(format!("\"{}_{}\":\"{}_{}.png\"", side, map, side, map));
        }
    }
    crate::findings::save(out, "scene.json", &format!(
        "{{\"schema_version\":4,\"digest\":\"kirchhoff\",\"pcb_file\":\"{}\",\"board_bbox_mm\":[0,0,{},{}],\"board_size_mm\":[{},{}],\"board_center_mm\":[{},{}],\"board_y_mm\":[{},{}],\"thickness_mm\":{},\"layers\":[\"F.Cu\",\"B.Cu\"],\"layer_count\":2,\"style\":{{\"soldermask\":\"green\",\"silkscreen\":\"white\",\"finish\":\"enig\"}},\"include_dnp\":false,\"assets\":{{{}}},\"textures\":{{\"width_px\":{},\"height_px\":{},\"mm_per_px\":{}}},\"components\":[\n{}\n]}}\n",
        design.name, number(w), number(h), number(w), number(h), number(w / 2.0), number(h / 2.0), number(0.0), number(lift + thick), number(thick), assets.join(","), pw, ph, number(w / detail as f64), rows.join(",\n")
    ))?;
    println!("picture: {} parts of {} from their makers' drawings, {} triangles in {} finishes, {} strokes of print, {} joints of {} triangles, {} holes, faces of {} by {} pixels, written to {}",
        all.fitted.len(), design.parts.len(), triangles, sets.len(), all.strokes, all.joints, tin.idx.len() / 3, through.len(), pw, ph, out);
    if all.lost.len() > 0 {
        println!("picture: the alphabet has no letter for {}", all.lost);
    }
    Ok(())
}
