//! Finds places for the parts and ways for the copper. Nothing here is proved, and nothing has to be: what it finds goes
//! to the proved `board` crate, which takes it or refuses it.

pub mod place;
pub mod route;

/// Dice with a seed, so that a run can be repeated.
pub struct Dice {
    state: u64,
}

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice { state: seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0x2545F4914F6CDD1D }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// From 0 to 1.
    pub fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / 9007199254740992.0
    }

    pub fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }
}

/// A box in millimetres.
#[derive(Clone, Copy)]
pub struct Area {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

pub fn larger(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

pub fn smaller(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

impl Area {
    pub fn moved(&self, x: f64, y: f64) -> Area {
        Area { x0: self.x0 + x, y0: self.y0 + y, x1: self.x1 + x, y1: self.y1 + y }
    }

    pub fn around(&self, other: &Area) -> Area {
        Area {
            x0: smaller(self.x0, other.x0),
            y0: smaller(self.y0, other.y0),
            x1: larger(self.x1, other.x1),
            y1: larger(self.y1, other.y1),
        }
    }

    /// A quarter turn anticlockwise as the board shows it, so many times.
    pub fn turned(&self, turns: usize) -> Area {
        let mut a = *self;
        let mut k = 0;
        while k < turns {
            a = Area { x0: a.y0, y0: -a.x1, x1: a.y1, y1: -a.x0 };
            k += 1;
        }
        a
    }

    /// How far apart two boxes are: less than 0 if they overlap, by as much.
    pub fn gap(&self, other: &Area) -> f64 {
        let across = larger(other.x0 - self.x1, self.x0 - other.x1);
        let along = larger(other.y0 - self.y1, self.y0 - other.y1);
        if across > 0.0 && along > 0.0 {
            return (across * across + along * along).sqrt();
        }
        larger(across, along)
    }
}
