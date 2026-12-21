//! The product designer: the whole device around the board, as solids that can be drawn, checked and built.
//!
//! `product kicad PRODUCT.json RESULTS` writes the board for KiCad with a model in each part and the holes that hold it
//! down, in `RESULTS/product/`, for KiCad to turn into the parts' 3D picture.
//! `product check PRODUCT.json RESULTS` builds the product, writes its 3D picture, its bill of parts and labels, and
//! checks how it fits together and how far its bare metal stands from the earthed box. From KiCad's 3D picture of the
//! board it also writes `board-view.glb`, the same picture light enough for a phone, and `-plain` copies of both 3D
//! files for a browser that can't decode the squeezed ones. The answer is in the exit code:
//! 0 for a pass, 1 for a fail, 2 if it couldn't work.
//!
//! `RESULTS` is the twin's folder for the device, which holds the board's log.

mod bom;
mod checks;
mod files;
mod findings;
mod geom;
mod glb;
mod kicad;
mod lean;
mod mesh;
mod meshopt;
mod mounts;
mod pack;
mod scene;

use drawing::api;
use files::Files;

fn draw(product: &str, results: &str) -> Result<bool, String> {
    let files = Files::open(product, results)?;
    let out = format!("{}/product", results);
    let found = mounts::find(&files)?;
    for note in &found.notes {
        println!("mounts: {}", note);
    }
    let models = kicad::models(&files)?;
    let design = &files.design;
    let (released, sound) = api::try_release(design, api::admitted(design)?)?;
    let base = drawing::kicad::board(design, &released, &sound);
    let text = kicad::board(&files, &base, &models, &found.sites)?;
    findings::save(&out, "board3d.kicad_pcb", &text)?;
    findings::save(&out, "board3d.kicad_pro", &drawing::kicad::project(design))?;
    findings::save(&out, "board3d.kicad_dru", &drawing::kicad::rules(design))?;
    println!("kicad: {} models on {} parts, {} holes, written to {}/board3d.kicad_pcb", models.len(), design.parts.len(), found.sites.len(), out);
    Ok(true)
}

fn check(product: &str, results: &str) -> Result<bool, String> {
    let files = Files::open(product, results)?;
    let out = format!("{}/product", results);
    let found = mounts::find(&files)?;
    let models = kicad::models(&files)?;
    let scene = scene::build(&files, &found.sites)?;
    // Squeezed for the viewer, and plain for a browser that can't run meshoptimizer's decoder.
    let squeezed = glb::write(&scene.things, &scene.materials, true);
    let plain = glb::write(&scene.things, &scene.materials, false);
    findings::save_bytes(&out, "product.glb", &squeezed)?;
    findings::save_bytes(&out, "product-plain.glb", &plain)?;
    println!("product: {} bytes, {} plain", squeezed.len(), plain.len());
    let (lines, missing) = bom::write(&files, &scene, &out)?;
    bom::labels(&files, &scene, &out)?;
    println!("bill: {} lines, {} parts with no order number", lines, missing);
    let mut pass = true;
    let fit = checks::fit(&files, &scene, &models, found.sites.len(), &found.notes)?;
    pass = findings::report(&out, "fit", "whether the product fits together: the parts' models on their lands, their heights, the room under the lid, the wires' way into the terminals, and what holds the board", &fit)? && pass;
    let air = checks::clearance(&files, &scene)?;
    pass = findings::report(&out, "insulation", "how far each piece of bare metal on the board stands from the earthed box, against the board's own proved distances", &air)? && pass;
    let path = format!("{}/board.glb", out);
    match std::fs::read(&path) {
        Ok(bytes) => {
            // KiCad's picture, light enough for a phone: one mesh for each look instead of one for each face.
            let lean = lean::board(&bytes, true)?;
            let plain = lean::board(&bytes, false)?;
            findings::save_bytes(&out, "board-view.glb", &lean.bytes)?;
            findings::save_bytes(&out, "board-view-plain.glb", &plain.bytes)?;
            println!(
                "view: {} meshes in place of {}, {} corners in place of {}, {} triangles, {} bytes ({} plain) in place of {}, a step of {} um",
                lean.now, lean.was, lean.corners_now, lean.corners_was, lean.triangles, lean.bytes.len(), plain.bytes.len(), bytes.len(), pack::fixed(lean.step * 1_000_000.0, 3)
            );
            let placed = glb::models(&bytes)?;
            let seen = checks::picture(&files, &scene, &models, &placed)?;
            // The picture is a yardstick for the renders, and judges nothing: the other checks use the datasheets.
            let _ = findings::report(&out, "picture", "how KiCad's 3D models of the parts compare with the datasheets; the other checks use the datasheets, so this judges only the picture", &seen)?;
        }
        Err(_) => println!("picture: not run: there is no {}; run make.sh", path),
    }
    Ok(pass)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("product: product kicad|check PRODUCT.json RESULTS");
        std::process::exit(2);
    }
    let answer = match args[1].as_str() {
        "kicad" => draw(&args[2], &args[3]),
        "check" => check(&args[2], &args[3]),
        other => Err(format!("there is no command {}", other)),
    };
    match answer {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(fault) => {
            eprintln!("product: {}", fault);
            std::process::exit(2);
        }
    }
}
