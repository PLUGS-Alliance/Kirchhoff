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
mod brep;
mod checks;
mod enclosure;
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
mod sheet;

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
    // The box as a shop makes it: the base and the lid as solids with true planes and cylinders, and a drawing of each.
    let mut base = enclosure::base(&files, &scene)?;
    let mut lid = enclosure::lid(&files, &scene)?;
    let named = files.device.text("name").unwrap_or("the device");
    let mut volumes: Vec<f64> = Vec::new();
    let mut sizes = String::from("{");
    for (name, body) in vec![("base", &mut base), ("lid", &mut lid)] {
        let file = format!("{}.step", name);
        let made = brep::step(body, &file, &format!("the {} of the box of {}, machined from 6061-T6", name, named), "2026-12-21T00:00:00")?;
        findings::save(&out, &file, &made.text)?;
        volumes.push(made.volume);
        println!("{}: {} faces, {} cubic mm, written to {}/{}", name, made.faces, pack::fixed(made.volume, 1), out, file);
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX, f64::MAX), (-f64::MAX, -f64::MAX, -f64::MAX));
        for pr in &body.prisms {
            for sg in &pr.segs {
                for q in vec![sg.a, sg.b] {
                    lo = (if q.0 < lo.0 { q.0 } else { lo.0 }, if q.1 < lo.1 { q.1 } else { lo.1 }, lo.2);
                    hi = (if q.0 > hi.0 { q.0 } else { hi.0 }, if q.1 > hi.1 { q.1 } else { hi.1 }, hi.2);
                }
            }
            lo.2 = if pr.z0 < lo.2 { pr.z0 } else { lo.2 };
            hi.2 = if pr.z1 > hi.2 { pr.z1 } else { hi.2 };
        }
        if sizes.len() > 1 {
            sizes.push_str(", ");
        }
        sizes.push_str(&format!("\"{}\": {{\"file\": \"{}\", \"faces\": {}, \"volume\": {}, \"size\": [{}, {}, {}]}}", name, file, made.faces, pack::fixed(made.volume, 3), pack::fixed(hi.0 - lo.0, 3), pack::fixed(hi.1 - lo.1, 3), pack::fixed(hi.2 - lo.2, 3)));
    }
    sizes.push_str("}\n");
    findings::save(&out, "enclosure.json", &sizes)?;
    findings::save(&out, "cell-solids.json", &enclosure::features(&files, &scene, &base, &lid, (volumes[0], volumes[1]))?)?;
    let (base_sheet, lid_sheet) = enclosure::sheets(&files, &scene, &base, &lid)?;
    findings::save(&out, "base-drawing.svg", &sheet::draw(&base, &base_sheet)?)?;
    findings::save(&out, "lid-drawing.svg", &sheet::draw(&lid, &lid_sheet)?)?;
    println!("drawing: {}/base-drawing.svg and lid-drawing.svg, {} and {} holes, {} blocks and {} pedestals in their tables", out, base_sheet.holes.len(), lid_sheet.holes.len(), base_sheet.blocks.len(), lid_sheet.blocks.len());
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
