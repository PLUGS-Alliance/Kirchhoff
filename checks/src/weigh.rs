//! `weigh(device, board)`: the whole device as a pile of grams, by place, by what and by stuff, each with its mark and
//! where it is from, and what was measured on the way.

use crate::board::{amount, field, first_figure, Board};
use crate::facts::Facts;
use crate::grid::{block_area, draw, land_name, land_of};
use crate::num::{np, py, sum, Sum, F};
use pyjson::Value;

/// A row of the pile.
#[derive(Clone)]
pub struct Row {
    pub place: String,
    pub what: String,
    pub stuff: String,
    pub grams: F,
    pub mark: String,
    pub source: String,
}

/// A sum of rows: grams, how far they may be off, and grams by mark in the order the marks came.
#[derive(Clone)]
pub struct Cell {
    pub grams: F,
    pub off: F,
    pub marks: Vec<(String, F)>,
}

/// Grams by place and by stuff.
pub struct Pile {
    pub rows: Vec<Row>,
}

impl Pile {
    pub fn add(&mut self, place: &str, what: &str, stuff: &str, grams: F, mark: &str, source: &str) -> Result<(), String> {
        if grams.v < 0.0 {
            return Err(format!("ValueError: {} has {} g of {}", what, pyjson::float_repr(grams.v), stuff));
        }
        if grams.v != 0.0 {
            self.rows.push(Row {
                place: String::from(place),
                what: String::from(what),
                stuff: String::from(stuff),
                grams,
                mark: String::from(mark),
                source: String::from(source),
            });
        }
        Ok(())
    }

    /// `by(key, keep)`: the rows that `keep` keeps, summed by a field, the heaviest first.
    pub fn by(&self, key: &str, keep: &dyn Fn(&Row) -> bool, facts: &Facts) -> Result<Vec<(String, Cell)>, String> {
        let mut made: Vec<(String, Cell)> = Vec::new();
        for row in &self.rows {
            if !keep(row) {
                continue;
            }
            let name = match key {
                "place" => row.place.clone(),
                "what" => row.what.clone(),
                _ => row.stuff.clone(),
            };
            let off = py(facts.off_of(&row.mark).map_err(|key| format!("KeyError: {}", key))?);
            let at = match made.iter().position(|(have, _)| have.as_str() == name.as_str()) {
                Some(at) => at,
                None => {
                    made.push((name, Cell { grams: py(0.0), off: py(0.0), marks: Vec::new() }));
                    made.len() - 1
                }
            };
            let cell = &mut made[at].1;
            cell.grams = cell.grams.add(row.grams);
            cell.off = cell.off.add(row.grams.mul(off));
            match cell.marks.iter_mut().find(|(mark, _)| mark.as_str() == row.mark.as_str()) {
                Some(slot) => slot.1 = slot.1.add(row.grams),
                None => cell.marks.push((row.mark.clone(), py(0.0).add(row.grams))),
            }
        }
        // sorted(..., key=lambda item: -item[1]['grams']), which keeps the order of equals.
        made.sort_by(|a, b| {
            if b.1.grams.v > a.1.grams.v {
                std::cmp::Ordering::Greater
            } else if b.1.grams.v < a.1.grams.v {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        });
        Ok(made)
    }

    /// `sum(row['grams'] for row in pile.rows)`.
    pub fn total(&self) -> Sum {
        let grams: Vec<F> = self.rows.iter().map(|row| row.grams).collect();
        sum(&grams)
    }
}

/// What was measured on the way.
pub struct Measured {
    pub copper_cm2: Vec<(String, f64)>,
    pub board_cm2: f64,
    pub holes: usize,
    pub drawn: Vec<(String, usize)>,
    pub inside: Vec<f64>,
    pub free_cm3: f64,
    pub potted: bool,
}

impl Measured {
    pub fn value(&self) -> Value {
        pyjson::object(vec![
            ("copper_area_cm2", Value::Object(self.copper_cm2.iter().map(|(side, area)| (side.clone(), Value::Float(*area))).collect())),
            ("board_cm2", Value::Float(self.board_cm2)),
            ("holes", pyjson::int(self.holes as i128)),
            ("copper_drawn", Value::Object(self.drawn.iter().map(|(kind, n)| (kind.clone(), pyjson::int(*n as i128))).collect())),
            ("inside_mm", Value::List(self.inside.iter().map(|d| Value::Float(*d)).collect())),
            ("free_cm3", Value::Float(self.free_cm3)),
            ("potted", Value::Bool(self.potted)),
        ])
    }
}

fn texts_of(value: Option<&Value>) -> Result<Vec<String>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::List(items)) => Ok(items.iter().map(pyjson::str_of).collect()),
        Some(other) => Err(format!("TypeError: can only concatenate list (not \"{}\") to list", other.type_name())),
    }
}

/// The body of a land, its four corners in mm.
fn body(land: &Value, facts: &Facts) -> Result<(f64, f64, f64, f64), String> {
    let corners = match field(land, "body")?.items() {
        Some(items) => items.clone(),
        None => return Err(String::from("TypeError: 'body' is not a list")),
    };
    let mut c = Vec::new();
    for corner in &corners {
        c.push(amount(corner, facts)?);
    }
    if c.len() != 4 {
        return Err(format!("ValueError: too many values to unpack (expected 4, got {})", c.len()));
    }
    Ok((c[0], c[1], c[2], c[3]))
}

/// `weigh(device, board)`.
pub fn weigh(device: &Value, board: &Board, parts: &Value, facts: &Facts) -> Result<(Pile, Measured), String> {
    let mut pile = Pile { rows: Vec::new() };
    let the_box = field(device, "box")?;
    let drawn = draw(device, board, facts)?;
    let thick = amount(field(the_box, "copper")?, facts)?;
    let plating = amount(field(the_box, "plating")?, facts)?;
    let base = amount(field(the_box, "board")?, facts)?;
    let grid = facts.grid;
    let flat = vec![
        (String::from("front"), drawn.sides.front.count() as f64 * grid * grid),
        (String::from("back"), drawn.sides.back.count() as f64 * grid * grid),
    ];
    let g = |mm3: F, stuff: &str| -> Result<F, String> {
        let density = facts.density_of(stuff).map_err(|key| format!("KeyError: {}", key))?;
        Ok(mm3.div(py(1000.0)).mul(py(density)))
    };
    for (side, area) in &flat {
        pile.add(
            "board",
            &format!("copper on the {}", side),
            "copper",
            g(py(area * thick), "copper")?,
            "K",
            &format!("the routed board: {} cm2 of {} um", pyjson::fixed(area / 100.0, 0), pyjson::fixed(thick * 1000.0, 0)),
        )?;
    }
    let holes = &drawn.holes;
    let barrel = sum(&holes.iter().map(|hole| py(std::f64::consts::PI * hole.drill * plating * base)).collect::<Vec<F>>());
    pile.add("board", &format!("plating in {} holes", holes.len()), "copper", g(barrel.f(), "copper")?, "E", "the routed board and box.plating")?;
    let area = board.w * board.h;
    let gone = sum(&holes.iter().map(|hole| py(std::f64::consts::PI * hole.drill * hole.drill / 4.0)).collect::<Vec<F>>());
    for (stuff, share) in [("glass", facts.glass), ("epoxy", 1.0 - facts.glass)] {
        let laminate = g(py(area).sub(gone.f()).mul(py(base)), "laminate")?;
        pile.add("board", "laminate", stuff, laminate.mul(py(share)), "E", "box.board, and 60 % glass by mass, a guess")?;
    }
    pile.add("board", "solder mask", "epoxy", g(py(2.0 * area * facts.mask), "mask")?, "?", "20 um on both sides")?;
    let stencil = amount(field(the_box, "solder_thick")?, facts)?;
    let joints = sum(&holes
        .iter()
        .filter(|hole| hole.pin)
        .map(|hole| {
            let d = hole.drill;
            py(facts.joint_hole * d * d * (1.0 - facts.joint_pin) * base + facts.joint_fillet * d * d)
        })
        .collect::<Vec<F>>());
    for (stuff, share) in &facts.solder {
        pile.add(
            "board",
            "solder under the parts",
            stuff,
            g(py(drawn.paste * stencil), "solder")?.mul(py(*share)),
            "E",
            &format!("{} cm2 of pads at box.solder_thick, as SAC305", pyjson::fixed(drawn.paste / 100.0, 1)),
        )?;
        pile.add("board", "solder in the pins' holes", stuff, g(joints.f(), "solder")?.mul(py(*share)), "?", "the pins' holes")?;
    }

    // The parts.
    let mut filled = 0.0;
    let mut tall = 0.0;
    let mut sorted: Vec<(String, String)> = board.parts.clone();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    for (reference, kind) in &sorted {
        let entry = match parts.get(kind) {
            Some(entry) => entry,
            None => return Err(format!("ValueError: parts.json has no {}, which {} is", kind, reference)),
        };
        let land = land_of(device, kind)?;
        let (x0, y0, x1, y1) = body(land, facts)?;
        let height = amount(field(land, "height")?, facts)?;
        let round = if land_name(device, kind)? == facts.round_land && field(device, "lands")?.get(&facts.round_land).is_some() {
            facts.round_share
        } else {
            1.0
        };
        filled += (x1 - x0) * (y1 - y0) * height * round;
        if height > tall {
            tall = height;
        }
        let place = facts.place_of(kind);
        let materials = match field(entry, "materials")?.fields() {
            Some(fields) => fields.clone(),
            None => return Err(String::from("TypeError: 'materials' is not a dict")),
        };
        for (stuff, figure) in &materials {
            let items = match figure.items() {
                Some(items) if items.len() == 3 => items.clone(),
                _ => return Err(String::from("ValueError: a material is not (mg, mark, source)")),
            };
            let mg = crate::board::float_of(&items[0])?;
            pile.add(&place, reference, stuff, py(mg / 1000.0), &pyjson::str_of(&items[1]), &pyjson::str_of(&items[2]))?;
        }
    }

    // The box, from the figures of the heat station: a floor, a lid and four walls.
    let side = amount(field(the_box, "side")?, facts)?;
    let wall = amount(field(the_box, "wall")?, facts)?;
    let below = amount(field(the_box, "below")?, facts)?;
    let above = amount(field(the_box, "above")?, facts)?;
    let inside = [board.w + 2.0 * side, board.h + 2.0 * side, below + base + tall + above];
    let outer = (inside[0] + 2.0 * wall) * (inside[1] + 2.0 * wall) * (inside[2] + 2.0 * wall);
    let volume = inside[0] * inside[1] * inside[2];
    let shell = np(outer - volume);
    pile.add(
        "box",
        "walls, floor and lid",
        "aluminium",
        g(shell, "aluminium 6063")?,
        "E",
        &format!(
            "{} x {} x {} mm inside, walls of {} mm",
            pyjson::fixed(inside[0], 0),
            pyjson::fixed(inside[1], 0),
            pyjson::fixed(inside[2], 0),
            pyjson::fixed(wall, 0)
        ),
    )?;
    if let Some(case) = device.get("case") {
        let flange = amount(field(case, "flange")?, facts)?;
        let rim_thick = amount(field(case, "rim")?, facts)?;
        let outside = (inside[0] + 2.0 * wall, inside[1] + 2.0 * wall);
        let rim = 2.0 * ((outside.0 + 2.0 * flange) * (outside.1 + 2.0 * flange) - outside.0 * outside.1) * rim_thick;
        pile.add("box", "the rims that the lid is screwed to", "aluminium", g(py(rim), "aluminium 6063")?, "E", "case.flange and case.rim")?;
        let screws = first_figure(field(case, "screws")?)? * first_figure(field(case, "screw")?)?;
        pile.add("box", "screws", "iron", py(screws), "E", "case.screws")?;
    }
    let blocks_of = field(the_box, "blocks")?;
    let mut refs = texts_of(Some(field(blocks_of, "parts")?))?;
    refs.extend(texts_of(blocks_of.get("floor"))?);
    let blocks = block_area(device, board, &refs, facts)?;
    let gap = amount(field(blocks_of, "gap")?, facts)?;
    pile.add(
        "box",
        "blocks on the floor",
        "aluminium",
        g(py(blocks * (below - gap)), "aluminium 6063")?,
        "E",
        &format!("{} cm2", pyjson::fixed(blocks / 100.0, 0)),
    )?;
    pile.add("pads", "pads on the blocks", "silicone pad", g(py(blocks * gap), "pad")?, "?", "box.blocks.gap")?;
    let mut lids = 0.0;
    for reference in texts_of(blocks_of.get("lid"))? {
        let kind = match board.type_of(&reference) {
            Some(kind) => kind,
            None => return Err(format!("KeyError: {}", pyjson::repr_text(&reference))),
        };
        let land = land_of(device, &kind)?;
        let (x0, y0, x1, y1) = body(land, facts)?;
        let own = (x1 - x0) * (y1 - y0);
        let drop = tall + above - amount(field(land, "height")?, facts)? - gap;
        lids += own * (drop + gap);
        // max(drop, 0): the drop, unless 0 is more.
        let reach = if 0.0 > drop { 0.0 } else { drop };
        pile.add("box", &format!("a block from the lid to {}", reference), "aluminium", g(py(own * reach), "aluminium 6063")?, "E", "the lid's height over the part")?;
        pile.add("pads", &format!("a pad on {}", reference), "silicone pad", g(py(own * gap), "pad")?, "?", "box.blocks.gap")?;
    }
    let space = volume - area * base - filled - blocks * below - lids;
    let potted = first_figure(field(the_box, "potting")?)? > facts.potted_above;
    if potted {
        pile.add(
            "filling",
            "silicone that fills the box",
            "silicone",
            g(np(space), "silicone")?,
            "?",
            &format!("{} cm3 that nothing else takes", pyjson::fixed(space / 1000.0, 0)),
        )?;
    }
    let measured = Measured {
        copper_cm2: flat.iter().map(|(side, area)| (side.clone(), pyjson::round_float(area / 100.0, 1))).collect(),
        board_cm2: area / 100.0,
        holes: holes.len(),
        drawn: drawn.kinds.clone(),
        inside: inside.iter().map(|d| pyjson::round_float(*d, 1)).collect(),
        free_cm3: pyjson::round_float(space / 1000.0, 1),
        potted,
    };
    Ok((pile, measured))
}
