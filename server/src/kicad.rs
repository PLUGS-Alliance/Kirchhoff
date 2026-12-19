//! A released board as KiCad 10 files. Our own code, written from KiCad's published file format
//! and from a small board that KiCad saved.
//!
//! None of this is proved. `tests/kicad.py` has KiCad read the files back, and compares every pad and piece of copper.

use crate::api::{kind_name, Sound, KINDS};
use crate::design::{Design, Shape};
use crate::units::{millimetres, plain};
use board::{distance, edge, see_through, Released};
use circuit::Role;

fn mm(value: i64) -> String {
    millimetres(value)
}

fn face(back: bool) -> &'static str {
    if back { "B.Cu" } else { "F.Cu" }
}

/// KiCad's name for what a pin does. It has none for a pin that has to be spoken to.
fn pin_type(role: Role) -> &'static str {
    match role {
        Role::Input => "input",
        Role::Pulled => "input",
        Role::Asked => "input",
        Role::Output => "output",
        Role::Both => "bidirectional",
        Role::TriState => "tri_state",
        Role::Pulls => "open_collector",
        Role::PowerIn => "power_in",
        Role::PowerOut => "power_out",
        Role::Return => "power_out",
        Role::Passive => "passive",
        Role::Unused => "no_connect",
    }
}

/// Only a board that passed every check has a `Released`, so nothing else can be written.
pub fn board(design: &Design, _: &Released, _: &Sound) -> String {
    let mut out = String::from("(kicad_pcb\n\t(version 20260206)\n\t(generator \"kirchhoff\")\n\t(generator_version \"0.1\")\n");
    out.push_str("\t(general (thickness 1.6) (legacy_teardrops no))\n\t(paper \"A4\")\n");
    out.push_str(&format!("\t(title_block (title \"{}\"))\n", design.name));
    out.push_str("\t(layers\n\t\t(0 \"F.Cu\" signal)\n\t\t(2 \"B.Cu\" signal)\n\t\t(13 \"F.Paste\" user)\n\t\t(15 \"B.Paste\" user)\n");
    out.push_str("\t\t(5 \"F.SilkS\" user \"F.Silkscreen\")\n\t\t(7 \"B.SilkS\" user \"B.Silkscreen\")\n");
    out.push_str("\t\t(1 \"F.Mask\" user)\n\t\t(3 \"B.Mask\" user)\n\t\t(25 \"Edge.Cuts\" user)\n");
    out.push_str("\t\t(31 \"F.CrtYd\" user \"F.Courtyard\")\n\t\t(29 \"B.CrtYd\" user \"B.Courtyard\")\n");
    out.push_str("\t\t(35 \"F.Fab\" user)\n\t\t(33 \"B.Fab\" user)\n\t)\n");
    // The checks count on 2 oz copper, so the file says it.
    out.push_str("\t(setup\n\t\t(stackup\n\t\t\t(layer \"F.Mask\" (type \"Top Solder Mask\") (thickness 0.01))\n");
    out.push_str("\t\t\t(layer \"F.Cu\" (type \"copper\") (thickness 0.07))\n");
    out.push_str("\t\t\t(layer \"dielectric 1\" (type \"core\") (thickness 1.44) (material \"FR4\") (epsilon_r 4.5) (loss_tangent 0.02))\n");
    out.push_str("\t\t\t(layer \"B.Cu\" (type \"copper\") (thickness 0.07))\n");
    out.push_str("\t\t\t(layer \"B.Mask\" (type \"Bottom Solder Mask\") (thickness 0.01))\n\t\t)\n");
    out.push_str("\t\t(pad_to_mask_clearance 0)\n\t)\n");
    let mut p = 0;
    while p < design.parts.len() {
        let part = &design.parts[p];
        p += 1;
        let (place, footprint) = match (&part.place, part.footprint) {
            (Some(place), Some(footprint)) => (place, &design.footprints[footprint]),
            _ => continue,
        };
        let pins = &design.devices[part.device].pins;
        let angle = place.turns as i64 * 90;
        out.push_str(&format!("\t(footprint \"kirchhoff:{}\"\n\t\t(layer \"F.Cu\")\n", footprint.name));
        out.push_str(&format!("\t\t(at {} {} {})\n", mm(place.x), mm(place.y), angle));
        for (key, value) in [("Reference", &part.name), ("Value", &part.value)] {
            out.push_str(&format!(
                "\t\t(property \"{}\" \"{}\" (at 0 0 {}) (layer \"F.Fab\") (effects (font (size 1 1) (thickness 0.15))))\n",
                key, value, angle
            ));
        }
        if let Some((x0, y0, x1, y1)) = &footprint.body {
            out.push_str(&format!(
                "\t\t(fp_rect (start {} {}) (end {} {}) (stroke (width 0.1) (type solid)) (fill no) (layer \"F.Fab\"))\n",
                mm(*x0), mm(*y0), mm(*x1), mm(*y1)
            ));
        }
        for pad in &footprint.pads {
            let mut k = 0;
            while k < pins.len() && pins[k].number != pad.pin {
                k += 1;
            }
            if k == pins.len() {
                continue;
            }
            let net = match part.nets[k] {
                Some(net) => design.nets[net].name.clone(),
                None => design.open_name(p - 1, k),
            };
            let least = if pad.w < pad.h { pad.w } else { pad.h };
            let (shape, corner) = if pad.radius == 0 {
                ("rect", String::new())
            } else if pad.radius == least / 2 {
                (if pad.w == pad.h { "circle" } else { "oval" }, String::new())
            } else {
                // KiCad keeps the radius as a share of the lesser side. Ten places are exact to a nanometre.
                let share = plain(pad.radius * 10_000_000_000 / least + 1, 10);
                ("roundrect", format!(" (roundrect_rratio {})", share))
            };
            let (what, hole, layers) = if pad.drill > 0 {
                ("thru_hole", format!(" (drill {})", mm(pad.drill)), "\"*.Cu\" \"*.Mask\"")
            } else {
                ("smd", String::new(), "\"F.Cu\" \"F.Mask\" \"F.Paste\"")
            };
            out.push_str(&format!(
                "\t\t(pad \"{}\" {} {} (at {} {} {}) (size {} {}){} (layers {}){} (net \"{}\") (pinfunction \"{}\") (pintype \"{}\"))\n",
                pad.pin, what, shape, mm(pad.x), mm(pad.y), angle, mm(pad.w), mm(pad.h), hole, layers, corner, net,
                pins[k].name, pin_type(pins[k].role)
            ));
        }
        out.push_str("\t)\n");
    }
    for copper in &design.copper {
        let net = design.name_of(&copper.on);
        match &copper.shape {
            Shape::Plate { x0, y0, x1, y1, back } => out.push_str(&format!(
                "\t(gr_rect (start {} {}) (end {} {}) (stroke (width 0) (type solid)) (fill yes) (layer \"{}\") (net \"{}\"))\n",
                mm(*x0), mm(*y0), mm(*x1), mm(*y1), face(*back), net
            )),
            Shape::Track { x0, y0, x1, y1, width, back } => out.push_str(&format!(
                "\t(segment (start {} {}) (end {} {}) (width {}) (layer \"{}\") (net \"{}\"))\n",
                mm(*x0), mm(*y0), mm(*x1), mm(*y1), mm(*width), face(*back), net
            )),
            Shape::Via { x, y, size, drill } => out.push_str(&format!(
                "\t(via (at {} {}) (size {}) (drill {}) (layers \"F.Cu\" \"B.Cu\") (net \"{}\"))\n",
                mm(*x), mm(*y), mm(*size), mm(*drill), net
            )),
        }
    }
    out.push_str(&format!(
        "\t(gr_rect (start 0 0) (end {} {}) (stroke (width 0.05) (type default)) (fill no) (layer \"Edge.Cuts\"))\n)\n",
        mm(design.width), mm(design.height)
    ));
    out
}

/// The same distances as KiCad's own rules, so that KiCad can check the board a second way.
pub fn rules() -> String {
    let mut out = String::from("(version 1)\n");
    let mut i = 0;
    while i < KINDS.len() {
        let a = KINDS[i];
        out.push_str(&format!(
            "(rule \"edge_{0}\" (condition \"A.NetClass == '{0}'\") (constraint edge_clearance (min {1}mm)))\n",
            kind_name(a), mm(edge(a) as i64)
        ));
        let mut j = i;
        while j < KINDS.len() {
            let b = KINDS[j];
            let least = mm(distance(a, b) as i64);
            // KiCad follows each path over the surface. We prove that only between the mains and the insulated side, and
            // argue it for the rest, so this has KiCad check that argument too.
            let far = distance(a, b) > 250_000 || see_through(a, b);
            let creepage = if far { format!(" (constraint creepage (min {}mm))", least) } else { String::new() };
            out.push_str(&format!(
                "(rule \"{0}_{1}\" (condition \"A.NetClass == '{0}' && B.NetClass == '{1}'\") (constraint clearance (min {2}mm)){3})\n",
                kind_name(a), kind_name(b), least, creepage
            ));
            j += 1;
        }
        i += 1;
    }
    out
}

/// KiCad keeps each net's class in the project file.
pub fn project(design: &Design) -> String {
    let mut classes = String::new();
    let mut names = vec!["Default"];
    for kind in KINDS {
        names.push(kind_name(kind));
    }
    for name in names {
        if classes.len() > 0 {
            classes.push(',');
        }
        classes.push_str(&format!(
            "{{\"name\":\"{}\",\"clearance\":0.2,\"track_width\":0.25,\"via_diameter\":0.6,\"via_drill\":0.3,\"priority\":{}}}",
            name, if name == "Default" { 2147483647u32 } else { 0 }
        ));
    }
    let mut nets = Vec::new();
    for net in &design.nets {
        nets.push((net.kind, net.name.clone()));
    }
    // An open pin's pad keeps its distance too.
    let mut part = 0;
    while part < design.parts.len() {
        let mut pin = 0;
        while pin < design.parts[part].nets.len() {
            if design.parts[part].nets[pin].is_none() {
                nets.push((design.open_kind(part, pin), design.open_name(part, pin)));
            }
            pin += 1;
        }
        part += 1;
    }
    let mut patterns = String::new();
    for (kind, name) in &nets {
        if patterns.len() > 0 {
            patterns.push(',');
        }
        patterns.push_str(&format!("{{\"netclass\":\"{}\",\"pattern\":\"{}\"}}", kind_name(*kind), name));
    }
    format!(
        "{{\"meta\":{{\"filename\":\"{}.kicad_pro\",\"version\":3}},\"net_settings\":{{\"classes\":[{}],\"meta\":{{\"version\":4}},\"netclass_patterns\":[{}]}}}}\n",
        design.name, classes, patterns
    )
}
