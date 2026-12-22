//! What to buy and make: the board's parts with an order number for each, and the rest of the product.

use crate::files::Files;
use crate::findings::save;
use crate::scene::Scene;
use device::amount::round;
use json::Json;

fn csv(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        if c == '"' {
            out.push('"');
        }
        if c != '\n' {
            out.push(c);
        }
    }
    out.push('"');
    out
}

fn text_of(value: Option<&Json>) -> String {
    match value {
        Some(Json::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

/// The order for one part: the one whose list names it, then the one for its value, then the only one.
fn order<'a>(file: &'a device::Device, designator: &str, value: &str) -> Option<&'a Json> {
    let orders = match file.fields("orders") {
        Ok(orders) => orders,
        Err(_) => return None,
    };
    for (_, o) in orders {
        if let Some(Json::List(names)) = o.get("for") {
            for n in names {
                if let Json::Text(n) = n {
                    if n.as_str() == designator {
                        return Some(o);
                    }
                }
            }
        }
    }
    for (key, o) in orders {
        if key.as_str() == value || key.starts_with(&format!("{} ", value)) {
            return Some(o);
        }
    }
    if orders.len() == 1 {
        return Some(&orders[0].1);
    }
    None
}

fn add(files: &Files, more: &mut String, name: &str, n: usize, what: &str) -> Result<(), String> {
    let file = files.part(name)?;
    let (maker, number, mark) = match order(file, "", "*") {
        Some(o) => (text_of(o.get("maker")), text_of(o.get("number")), text_of(o.get("mark"))),
        None => (String::new(), String::from("NO ORDER NUMBER"), String::from("?")),
    };
    more.push_str(&format!("{},{},{},{},{},{}\n", csv(name), n, csv(&maker), csv(&number), csv(&mark), csv(what)));
    Ok(())
}

pub fn write(files: &Files, scene: &Scene, out: &str) -> Result<(usize, usize), String> {
    let design = &files.design;
    // Rows by type and order number, each with its designators.
    let mut rows: Vec<(String, String, String, Vec<String>, String, String, String, String)> = Vec::new();
    let mut missing = 0;
    for part in &design.parts {
        let kind = String::from(files.type_of(&part.name)?);
        let file = files.part(&kind)?;
        let (maker, number, mark, note) = match order(file, &part.name, &part.value) {
            Some(o) => (text_of(o.get("maker")), text_of(o.get("number")), text_of(o.get("mark")), text_of(o.get("note"))),
            None if file.has("made") => {
                // Made to order from parts that are ordered: each one's number, and the worst mark among them.
                let mut numbers = Vec::new();
                let mut worst = String::from("K");
                if let Ok(orders) = file.fields("orders") {
                    for (_, o) in orders {
                        numbers.push(text_of(o.get("number")));
                        let m = text_of(o.get("mark"));
                        if m.as_str() == "?" || (m.as_str() == "E" && worst.as_str() == "K") {
                            worst = m;
                        }
                    }
                }
                (String::from("made to order"), format!("from {}", numbers.join(" + ")), worst, String::from(file.text("made")?))
            }
            None if file.has("fitted") => (String::new(), String::from("not fitted"), String::from("K"), String::from(file.text("fitted")?)),
            None => {
                missing += 1;
                (String::new(), String::from("NO ORDER NUMBER"), String::from("?"), String::new())
            }
        };
        let footprint = String::from(file.text("body.kicad.footprint").unwrap_or("drawn from the datasheet"));
        let mut k = 0;
        while k < rows.len() && !(rows[k].0.as_str() == kind.as_str() && rows[k].2.as_str() == number.as_str() && rows[k].1.as_str() == part.value.as_str()) {
            k += 1;
        }
        if k == rows.len() {
            rows.push((kind.clone(), part.value.clone(), number.clone(), vec![part.name.clone()], maker, mark, footprint, note));
        } else {
            rows[k].3.push(part.name.clone());
        }
    }
    let mut text = String::from("designators,count,type,value,maker,order number,mark,kicad footprint,note\n");
    for r in &rows {
        text.push_str(&format!("{},{},{},{},{},{},{},{},{}\n", csv(&r.3.join(" ")), r.3.len(), csv(&r.0), csv(&r.1), csv(&r.4), csv(&r.2), csv(&r.5), csv(&r.6), csv(&r.7)));
    }
    save(out, "bom.csv", &text)?;
    // The rest of the product.
    let product = &files.product;
    let mut more = String::from("item,count,maker,order number,mark,what\n");
    more.push_str(&format!("\"box base\",1,\"a CNC shop\",\"to the drawing\",\"E\",{}\n", csv(product.text("box.made")?)));
    more.push_str("\"box lid\",1,\"a CNC shop\",\"to the drawing\",\"E\",\"a plate with pedestals under it, over the parts the heat station cools through the lid\"\n");
    add(files, &mut more, product.text("box.screws.part")?, product.list("box.screws.at")?.len(), "lid screws")?;
    add(files, &mut more, product.text("box.screws.nut")?, product.list("box.screws.at")?.len(), "nuts pressed into the rim")?;
    add(files, &mut more, product.text("box.gasket")?, 1, "cut to the rim")?;
    add(files, &mut more, product.text("pads.part")?, 1, "a sheet, cut to the blocks and the pedestals")?;
    if product.has("liner.part") {
        add(files, &mut more, product.text("liner.part")?, 1, "cut to the floor, with holes round the blocks and the bosses")?;
    }
    if product.has("mounts.pillar") {
        add(files, &mut more, product.text("mounts.screw")?, scene.holes.len(), "board pins, one on each boss")?;
        add(files, &mut more, product.text("mounts.pillar")?, scene.holes.len(), "pillars under the lid, one over each board pin")?;
    } else {
        add(files, &mut more, product.text("mounts.screw")?, scene.holes.len(), "board screws, one in each hole")?;
    }
    for t in product.list("through")? {
        if let (Some(Json::Text(part)), Some(Json::Text(name))) = (t.get("part"), t.get("name")) {
            add(files, &mut more, part, 1, name)?;
        }
    }
    let mut ferrules = 0;
    for run in &scene.runs {
        let mut long = 0.0;
        let mut k = 0;
        while k + 1 < run.points.len() {
            long += crate::geom::long(crate::geom::sub(run.points[k + 1], run.points[k]));
            k += 1;
        }
        let extra = crate::files::mm(product, "harness.cut_more")?;
        let what = format!("wire {}: {} mm as laid, cut to {} mm", run.name, round(long, 0), round(long + extra, 0));
        add(files, &mut more, &run.part, 1, &what)?;
        for e in &scene.entries {
            let last = run.points[run.points.len() - 1];
            if (last.x - e.at.x).abs() < 0.01 && (last.z - e.at.z).abs() < 0.01 {
                ferrules += 1;
            }
        }
    }
    for h in product.list("hardware")? {
        let Some(Json::Text(part)) = h.get("part") else {
            continue;
        };
        let (n, what) = match h.get("count") {
            Some(Json::List(figure)) if figure.len() == 3 => (crate::files::value_count(&figure[0])?, text_of(Some(&figure[2]))),
            Some(Json::Text(why)) => (ferrules, why.clone()),
            _ => (0, String::new()),
        };
        add(files, &mut more, part, n, &what)?;
    }
    save(out, "mechanical.csv", &more)?;
    Ok((rows.len(), missing))
}

/// Each part on the board and each thing in the product, for the viewer's labels: what it is and what to order.
pub fn labels(files: &Files, scene: &Scene, out: &str) -> Result<(), String> {
    use crate::findings::quote;
    let design = &files.design;
    let mut rows = Vec::new();
    for part in &design.parts {
        let kind = String::from(files.type_of(&part.name)?);
        let file = files.part(&kind)?;
        let (maker, number, mark) = match order(file, &part.name, &part.value) {
            Some(o) => (text_of(o.get("maker")), text_of(o.get("number")), text_of(o.get("mark"))),
            None => (String::new(), String::new(), String::from("?")),
        };
        let about = String::from(file.text("about").unwrap_or(""));
        let tall = crate::scene::tall(files, &part.name).unwrap_or(0.0);
        rows.push(format!(
            "  {}: {{\"type\": {}, \"value\": {}, \"maker\": {}, \"number\": {}, \"mark\": {}, \"about\": {}, \"tall\": {}}}",
            quote(&part.name), quote(&kind), quote(&part.value), quote(&maker), quote(&number), quote(&mark), quote(&about), round(tall, 2)
        ));
    }
    let mut things = Vec::new();
    for t in &scene.things {
        things.push(format!("  {}: {{\"group\": {}, \"what\": {}}}", quote(&t.name), quote(&t.group), quote(&t.what)));
    }
    let mut holes = Vec::new();
    for (x, z) in &scene.holes {
        holes.push(format!("[{}, {}]", round(*x, 2), round(*z, 2)));
    }
    crate::findings::save(out, "labels.json", &format!(
        "{{\n\"parts\": {{\n{}\n}},\n\"things\": {{\n{}\n}},\n\"box\": {{\"width\": {}, \"height\": {}, \"below\": {}, \"board\": {}, \"lid\": {}, \"rim\": {}}},\n\"holes\": [{}]\n}}\n",
        rows.join(",\n"), things.join(",\n"), round(scene.width, 2), round(scene.height, 2), round(scene.below, 3), round(scene.board, 3), round(scene.lid_in, 3), round(scene.rim, 3), holes.join(", ")
    ))
}
