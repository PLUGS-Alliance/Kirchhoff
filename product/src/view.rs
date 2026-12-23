//! The board for the phone viewer: every part from its maker's drawing, its solder and its marking, in one mesh for each
//! finish with a list of whose each run of triangles is; and the board's two faces as pictures.

use crate::files::{mm, Files};
use crate::lean::{flush, Run, Sink};
use crate::parts::{bare, catalogue, drilled, gather, skin, Without};
use shape::family::Fine;
use shape::mesh::Prim;

pub struct View {
    pub bytes: Vec<u8>,
    pub meshes: usize,
    pub corners: usize,
    pub triangles: usize,
}

/// The file, squeezed too if `squeeze`. Lengths in it are metres, with the board's back at height 0.
pub fn write(files: &Files, results: &str, screws: &Vec<(f64, f64)>, squeeze: bool) -> Result<View, String> {
    let (w, h) = (files.design.width as f64 / 1.0e6, files.design.height as f64 / 1.0e6);
    let thick = mm(&files.device, "box.board")?;
    let (looks, letters) = catalogue(files)?;
    let (through, _) = drilled(files, results, screws)?;
    let all = gather(files, &letters, Fine { per: 2, wire: 6, through: thick + 1.2, edge: 1.0 }, 0.3, &Without::of(""))?;
    let board = bare(w, h, thick, &through);
    let nobody = Vec::new();
    let mut meshes: Vec<(&str, &Prim, &Vec<usize>)> = vec![("board top", &board.top, &nobody), ("board bottom", &board.bottom, &nobody), ("edge", &board.edge, &nobody), ("barrel", &board.barrels, &nobody)];
    let mut k = 0;
    while k < all.sets.len() {
        meshes.push((all.names[k].as_str(), &all.sets[k], &all.owners[k]));
        k += 1;
    }
    let (mut lo, mut hi) = ([f64::MAX; 3], [-f64::MAX; 3]);
    for (_, prim, _) in &meshes {
        let mut k = 0;
        while k < prim.pos.len() {
            let v = prim.pos[k] / 1000.0;
            lo[k % 3] = if v < lo[k % 3] { v } else { lo[k % 3] };
            hi[k % 3] = if v > hi[k % 3] { v } else { hi[k % 3] };
            k += 1;
        }
    }
    let frame = crate::pack::frame(lo, hi);
    let mut sink = Sink { out: crate::pack::Out::new(squeeze), nodes: Vec::new(), meshes: Vec::new(), corners: 0, triangles: 0 };
    let mut mats = Vec::new();
    for (name, prim, owners) in &meshes {
        // A mesh holds 65,535 corners at most: a long one goes in pieces, each corner copied where a triangle needs it.
        let mut run = Run::new();
        let mut copied: Vec<u32> = vec![u32::MAX; prim.pos.len() / 3];
        let mut t = 0;
        while t + 2 < prim.idx.len() {
            if run.pos.len() / 3 + 3 > 65535 {
                flush(&mut sink, &run, mats.len(), &frame, &all.who);
                run = Run::new();
                copied = vec![u32::MAX; prim.pos.len() / 3];
            }
            for c in [t, t + 1, t + 2] {
                let from = prim.idx[c] as usize;
                if copied[from] == u32::MAX {
                    copied[from] = (run.pos.len() / 3) as u32;
                    for v in [3 * from, 3 * from + 1, 3 * from + 2] {
                        run.pos.push(prim.pos[v] / 1000.0);
                        run.nor.push(prim.nor[v]);
                    }
                }
                run.idx.push(copied[from]);
            }
            run.owners.push(if t / 3 < owners.len() { owners[t / 3] } else { 0 });
            t += 3;
        }
        flush(&mut sink, &run, mats.len(), &frame, &all.who);
        let s = skin(&looks, if name.starts_with("board ") { "edge" } else { name }, false)?;
        let f = |v: f64| crate::pack::fixed(v, 4);
        mats.push(format!("{{\"name\":\"{}\",\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},1],\"metallicFactor\":{},\"roughnessFactor\":{}}},\"extras\":{{\"coat\":{}}},\"doubleSided\":true}}",
            name, f(s.colour.0), f(s.colour.1), f(s.colour.2), f(s.metal), f(s.rough), f(s.coat)));
    }
    let mut kids = Vec::new();
    let mut k = 0;
    while k < sink.nodes.len() {
        kids.push(format!("{}", k + 1));
        k += 1;
    }
    let mut nodes = vec![format!("{{\"name\":\"board\",\"children\":[{}]}}", kids.join(","))];
    for node in &sink.nodes {
        nodes.push(node.clone());
    }
    let (count, corners, triangles) = (sink.meshes.len(), sink.corners, sink.triangles);
    let bytes = sink.out.file(&nodes, &sink.meshes, &mats, "Kirchhoff product designer");
    Ok(View { bytes, meshes: count, corners, triangles })
}

/// The board's faces for the viewer: their colour, and in one picture more how rough and how metal each spot is, as glTF
/// has them, in green and blue.
pub fn pictures(files: &Files, results: &str, screws: &Vec<(f64, f64)>, out: &str, wide: usize) -> Result<usize, String> {
    let (looks, _) = catalogue(files)?;
    let (_, small) = drilled(files, results, screws)?;
    let (pw, ph, front, back) = crate::photo::faces(files, results, &looks, &small, &Without::of(""), wide)?;
    let mut total = 0;
    for (name, maps) in [("top", &front), ("bottom", &back)] {
        let mut finish = Vec::new();
        let mut k = 0;
        while k + 3 < maps.surface.len() {
            finish.push(0u8);
            finish.push(maps.surface[k]);
            finish.push(maps.surface[k + 1]);
            k += 4;
        }
        for (what, data) in [("colour", &maps.colour), ("finish", &finish)] {
            let bytes = crate::png::write(pw, ph, 3, data);
            total += bytes.len();
            crate::findings::save_bytes(out, &format!("face-{}-{}.png", name, what), &bytes)?;
        }
    }
    Ok(total)
}
