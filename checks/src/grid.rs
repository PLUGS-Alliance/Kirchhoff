//! The board's copper drawn on a grid, so that copper on copper counts once, and the area the heat station's blocks
//! cover. Each cell is copper or not; a cell is in a shape when its centre is. The arithmetic is numpy's, cell by cell,
//! in the same order, so the cells are the same.

use crate::board::{across, amount, float_of, turn, Board, Place};
use crate::facts::Facts;
use pyjson::Value;

/// One side's cells, row by row.
pub struct Grid {
    pub wide: usize,
    pub high: usize,
    pub cells: Vec<bool>,
}

impl Grid {
    pub fn new(wide: usize, high: usize) -> Grid {
        Grid { wide, high, cells: vec![false; wide * high] }
    }

    pub fn count(&self) -> usize {
        self.cells.iter().filter(|cell| **cell).count()
    }

    pub fn at(&self, i: usize, j: usize) -> bool {
        self.cells[j * self.wide + i]
    }

    /// Every cell in the rows j0..j1 and columns i0..i1 set to `to`.
    fn fill(&mut self, i0: usize, i1: usize, j0: usize, j1: usize, to: bool) {
        let mut j = j0;
        while j < j1 {
            let mut i = i0;
            while i < i1 {
                self.cells[j * self.wide + i] = to;
                i += 1;
            }
            j += 1;
        }
    }
}

/// The centres of `count` cells of `pitch`: `(np.arange(count) + 0.5) * pitch`.
pub fn centres(count: usize, pitch: f64) -> Vec<f64> {
    (0..count).map(|k| (k as f64 + 0.5) * pitch).collect()
}

/// `np.searchsorted(xs, v)`: how many centres are below v.
pub fn searchsorted(xs: &[f64], v: f64) -> usize {
    let mut low = 0;
    let mut high = xs.len();
    while low < high {
        let middle = (low + high) / 2;
        if xs[middle] < v {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

fn lesser(a: f64, b: f64) -> f64 {
    // Python's min(a, b): a unless b is less.
    if b < a {
        b
    } else {
        a
    }
}

fn greater(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// Python's `int(round(x))` for the size of a grid: half to even.
fn rounded(x: f64) -> usize {
    let r = crate::num::rint(x);
    if r <= 0.0 {
        0
    } else {
        r as usize
    }
}

/// Both sides of the board.
pub struct Sides {
    pub front: Grid,
    pub back: Grid,
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
}

impl Sides {
    fn side(&mut self, name: &str) -> Result<&mut Grid, String> {
        match name {
            "front" => Ok(&mut self.front),
            "back" => Ok(&mut self.back),
            other => Err(format!("KeyError: {}", pyjson::repr_text(other))),
        }
    }

    /// A rectangle of copper.
    fn rect(&mut self, side: &str, x0: f64, y0: f64, x1: f64, y1: f64) -> Result<(), String> {
        let (x0, x1, y0, y1) = (lesser(x0, x1), greater(x0, x1), lesser(y0, y1), greater(y0, y1));
        let (i0, i1) = (searchsorted(&self.xs, x0), searchsorted(&self.xs, x1));
        let (j0, j1) = (searchsorted(&self.ys, y0), searchsorted(&self.ys, y1));
        self.side(side)?.fill(i0, i1, j0, j1, true);
        Ok(())
    }

    /// A track of round ends: each cell within `width / 2` of the segment.
    fn line(&mut self, side: &str, x0: f64, y0: f64, x1: f64, y1: f64, width: f64) -> Result<(), String> {
        let r = width / 2.0;
        let (i0, i1) = (searchsorted(&self.xs, lesser(x0, x1) - r), searchsorted(&self.xs, greater(x0, x1) + r));
        let (j0, j1) = (searchsorted(&self.ys, lesser(y0, y1) - r), searchsorted(&self.ys, greater(y0, y1) + r));
        let (dx, dy) = (x1 - x0, y1 - y0);
        let long = dx * dx + dy * dy;
        let xs = self.xs.clone();
        let ys = self.ys.clone();
        let grid = self.side(side)?;
        let mut j = j0;
        while j < j1 {
            let mut i = i0;
            while i < i1 {
                let (x, y) = (xs[i], ys[j]);
                let t = if long != 0.0 {
                    let along = ((x - x0) * dx + (y - y0) * dy) / long;
                    if along < 0.0 {
                        0.0
                    } else if along > 1.0 {
                        1.0
                    } else {
                        along
                    }
                } else {
                    0.0
                };
                let (a, b) = (x - x0 - t * dx, y - y0 - t * dy);
                if a * a + b * b <= r * r {
                    grid.cells[j * grid.wide + i] = true;
                }
                i += 1;
            }
            j += 1;
        }
        Ok(())
    }

    /// A hole drilled through both sides: each cell whose centre is within the drill's radius loses its copper.
    fn drill(&mut self, x: f64, y: f64, drill: f64) {
        let (i0, i1) = (searchsorted(&self.xs, x - drill / 2.0), searchsorted(&self.xs, x + drill / 2.0));
        let (j0, j1) = (searchsorted(&self.ys, y - drill / 2.0), searchsorted(&self.ys, y + drill / 2.0));
        let limit = drill * drill / 4.0;
        for grid in [&mut self.front, &mut self.back] {
            let mut j = j0;
            while j < j1 {
                let mut i = i0;
                while i < i1 {
                    let (a, b) = (self.xs[i] - x, self.ys[j] - y);
                    if !(a * a + b * b > limit) {
                        grid.cells[j * grid.wide + i] = false;
                    }
                    i += 1;
                }
                j += 1;
            }
        }
    }
}

/// A hole: where, its drill, and whether a pin goes through it.
#[derive(Clone, Copy)]
pub struct Hole {
    pub x: f64,
    pub y: f64,
    pub drill: f64,
    pub pin: bool,
}

/// What `draw` gives: both sides, the area of pads without a hole, the holes, and how many of each kind it drew.
pub struct Drawn {
    pub sides: Sides,
    pub paste: f64,
    pub holes: Vec<Hole>,
    pub kinds: Vec<(String, usize)>,
}

fn arg(args: &Value, key: &str) -> Result<f64, String> {
    float_of(crate::board::field(args, key)?)
}

/// The land of a part of the board: `device['lands'][device['types'][type]['land']]`.
pub fn land_of<'a>(device: &'a Value, kind: &str) -> Result<&'a Value, String> {
    let types = crate::board::field(device, "types")?;
    let name = pyjson::str_of(crate::board::field(crate::board::field(types, kind)?, "land")?);
    crate::board::field(crate::board::field(device, "lands")?, &name)
}

/// The name of a part's land.
pub fn land_name(device: &Value, kind: &str) -> Result<String, String> {
    let types = crate::board::field(device, "types")?;
    Ok(pyjson::str_of(crate::board::field(crate::board::field(types, kind)?, "land")?))
}

fn pads_of(land: &Value) -> Result<Vec<Vec<Value>>, String> {
    match crate::board::field(land, "pads")?.items() {
        Some(pads) => {
            let mut out = Vec::new();
            for pad in pads {
                match pad.items() {
                    Some(items) => out.push(items.clone()),
                    None => return Err(String::from("TypeError: a pad is not a list")),
                }
            }
            Ok(out)
        }
        None => Err(String::from("TypeError: 'pads' is not a list")),
    }
}

fn pad_figure(pad: &[Value], k: usize, facts: &Facts) -> Result<f64, String> {
    match pad.get(k) {
        Some(value) => amount(value, facts),
        None => Err(String::from("ValueError: not enough values to unpack (expected 4)")),
    }
}

/// `draw(device, board)`: copper on both sides, the pads without a hole, and the holes.
pub fn draw(device: &Value, board: &Board, facts: &Facts) -> Result<Drawn, String> {
    let wide = rounded(board.w / facts.grid);
    let high = rounded(board.h / facts.grid);
    let mut sides = Sides { front: Grid::new(wide, high), back: Grid::new(wide, high), xs: centres(wide, facts.grid), ys: centres(high, facts.grid) };
    let mut holes: Vec<Hole> = Vec::new();
    let mut paste = 0.0;
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for piece in &board.copper {
        match kinds.iter_mut().find(|(kind, _)| kind.as_str() == piece.kind.as_str()) {
            Some(slot) => slot.1 += 1,
            None => kinds.push((piece.kind.clone(), 1)),
        }
        let args = &piece.args;
        match piece.kind.as_str() {
            "plate" => {
                let side = pyjson::str_of(crate::board::field(args, "side")?);
                sides.rect(&side, arg(args, "x0")?, arg(args, "y0")?, arg(args, "x1")?, arg(args, "y1")?)?;
            }
            "track" => {
                let side = pyjson::str_of(crate::board::field(args, "side")?);
                sides.line(&side, arg(args, "x0")?, arg(args, "y0")?, arg(args, "x1")?, arg(args, "y1")?, arg(args, "width")?)?;
            }
            "via" => {
                let (x, y, size) = (arg(args, "x")?, arg(args, "y")?, arg(args, "size")?);
                sides.line("front", x, y, x, y, size)?;
                sides.line("back", x, y, x, y, size)?;
                holes.push(Hole { x, y, drill: arg(args, "drill")?, pin: false });
            }
            other => return Err(format!("ValueError: the board has a {}, and this station cannot weigh one", other)),
        }
    }
    let mut pads = 0;
    for (reference, kind) in &board.parts {
        let place: Place = match board.place_of(reference) {
            Some(place) => place,
            None => return Err(format!("ValueError: {} has no place on the board", reference)),
        };
        for pad in pads_of(land_of(device, kind)?)? {
            let (px, py) = (pad_figure(&pad, 1, facts)?, pad_figure(&pad, 2, facts)?);
            let (mut w, mut h) = (pad_figure(&pad, 3, facts)?, pad_figure(&pad, 4, facts)?);
            let (px, py) = turn(px, py, place.turn);
            if across(place.turn) {
                let was = w;
                w = h;
                h = was;
            }
            let hole = if pad.len() > 5 { amount(&pad[5], facts)? } else { 0.0 };
            pads += 1;
            let (x0, y0) = (place.x + px - w / 2.0, place.y + py - h / 2.0);
            let (x1, y1) = (place.x + px + w / 2.0, place.y + py + h / 2.0);
            sides.rect("front", x0, y0, x1, y1)?;
            if hole != 0.0 {
                sides.rect("back", x0, y0, x1, y1)?;
                holes.push(Hole { x: place.x + px, y: place.y + py, drill: hole, pin: true });
            } else {
                paste += w * h;
            }
        }
    }
    for hole in &holes {
        sides.drill(hole.x, hole.y, hole.drill);
    }
    kinds.push((String::from("pad"), pads));
    Ok(Drawn { sides, paste, holes, kinds })
}

/// `block_area(device, board, refs)`: what the blocks on the floor cover, each part's body grown by `around`, and
/// clear of every pin by `clear`.
pub fn block_area(device: &Value, board: &Board, refs: &[String], facts: &Facts) -> Result<f64, String> {
    let cell = facts.block_cell;
    let high = (board.h / cell).trunc() as usize;
    let wide = (board.w / cell).trunc() as usize;
    let mut grid = Grid::new(wide, high);
    let xs = centres(wide, cell);
    let ys = centres(high, cell);
    let blocks = crate::board::field(crate::board::field(device, "box")?, "blocks")?;
    let around = amount(crate::board::field(blocks, "around")?, facts)?;
    let clear = amount(crate::board::field(blocks, "clear")?, facts)?;
    let span = |x0: f64, y0: f64, x1: f64, y1: f64| -> (usize, usize, usize, usize) {
        (searchsorted(&xs, x0), searchsorted(&xs, x1), searchsorted(&ys, y0), searchsorted(&ys, y1))
    };
    let of = |reference: &str| -> Result<(Place, &Value), String> {
        let place = match board.place_of(reference) {
            Some(place) => place,
            None => return Err(format!("KeyError: {}", pyjson::repr_text(reference))),
        };
        let kind = match board.type_of(reference) {
            Some(kind) => kind,
            None => return Err(format!("KeyError: {}", pyjson::repr_text(reference))),
        };
        Ok((place, land_of(device, &kind)?))
    };
    for reference in refs {
        let (place, land) = of(reference)?;
        let corners = match crate::board::field(land, "body")?.items() {
            Some(items) => items.clone(),
            None => return Err(String::from("TypeError: 'body' is not a list")),
        };
        let mut c = Vec::new();
        for corner in &corners {
            c.push(amount(corner, facts)?);
        }
        if c.len() < 4 {
            return Err(String::from("IndexError: list index out of range"));
        }
        let a = turn(c[0], c[1], place.turn);
        let b = turn(c[2], c[3], place.turn);
        let (i0, i1, j0, j1) = span(
            place.x + lesser(a.0, b.0) - around,
            place.y + lesser(a.1, b.1) - around,
            place.x + greater(a.0, b.0) + around,
            place.y + greater(a.1, b.1) + around,
        );
        grid.fill(i0, i1, j0, j1, true);
    }
    for (reference, _) in &board.places {
        let (place, land) = of(reference)?;
        for pad in pads_of(land)? {
            if pad.len() > 5 {
                let (px, py) = turn(amount(&pad[1], facts)?, amount(&pad[2], facts)?, place.turn);
                let (mut w, mut h) = (amount(&pad[3], facts)?, amount(&pad[4], facts)?);
                if across(place.turn) {
                    let was = w;
                    w = h;
                    h = was;
                }
                let (i0, i1, j0, j1) = span(
                    place.x + px - w / 2.0 - clear,
                    place.y + py - h / 2.0 - clear,
                    place.x + px + w / 2.0 + clear,
                    place.y + py + h / 2.0 + clear,
                );
                grid.fill(i0, i1, j0, j1, false);
            }
        }
    }
    Ok(grid.count() as f64 * cell * cell)
}
