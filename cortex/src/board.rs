//! What stands around the chip: a crystal, the voltage that the converters measure against, and what is at each pin.

use crate::clocks::Crystal;

/// A pin of a port: 0 for A, 1 for B and so on, and its number.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pin {
    pub letter: u8,
    pub number: u8,
}

impl Pin {
    /// Reads a name such as `PA8`.
    pub fn named(name: &str) -> Option<Pin> {
        let rest = name.strip_prefix('P')?;
        let letter = rest.bytes().next()?.wrapping_sub(b'A');
        let number: u8 = rest.get(1..)?.parse().ok()?;
        if letter < 8 && number < 16 { Some(Pin { letter, number }) } else { None }
    }

    pub fn index(self) -> usize {
        self.letter as usize * 16 + self.number as usize
    }
}

pub const PINS: usize = 128;

/// What drives a pin from outside.
#[derive(Clone, Copy)]
pub struct Source {
    pub volts: f64,
    /// The resistance on the way to the pin, and the capacitance at it.
    pub ohms: f64,
    pub farads: f64,
}

/// The board, as the chip sees it.
#[derive(Clone)]
pub struct Board {
    pub crystal: Option<Crystal>,
    /// The voltage that a converter calls full, in volts.
    pub reference: f64,
}

impl Board {
    /// A chip by itself.
    pub fn bare() -> Board {
        Board { crystal: None, reference: 0.0 }
    }
}

/// A pin, and the voltage on it. The voltage is worked out when somebody looks.
#[derive(Clone, Copy)]
pub struct Node {
    source: Option<Source>,
    /// A wire holds the pin at this level.
    pub held: Option<bool>,
    volts: f64,
    at: f64,
    /// The capacitance of the converters that sample it now.
    joined: f64,
}

impl Node {
    pub const OPEN: Node = Node { source: None, held: None, volts: 0.0, at: 0.0, joined: 0.0 };

    /// Another source from a time on, in seconds.
    pub fn drive(&mut self, source: Source, now: f64) {
        match self.source {
            None => self.volts = source.volts,
            Some(_) => self.follow(now),
        }
        self.source = Some(source);
        self.at = now;
        if source.ohms * (source.farads + self.joined) <= 0.0 {
            self.volts = source.volts;
        }
    }

    pub fn is_driven(&self) -> bool {
        self.source.is_some()
    }

    /// Lets the pin follow its source up to a time.
    pub fn follow(&mut self, now: f64) {
        let Some(source) = self.source else { return };
        if now <= self.at {
            return;
        }
        let slow = source.ohms * (source.farads + self.joined);
        let left = if slow > 0.0 { (-(now - self.at) / slow).exp() } else { 0.0 };
        self.volts = source.volts + (self.volts - source.volts) * left;
        self.at = now;
    }

    /// A converter's capacitor joins the pin, with a voltage of its own, and the two share what they hold.
    pub fn join(&mut self, volts: f64, farads: f64) {
        if let Some(source) = self.source {
            let here = source.farads + self.joined;
            if here + farads > 0.0 && source.ohms > 0.0 {
                self.volts = (self.volts * here + volts * farads) / (here + farads);
            }
        }
        self.joined += farads;
    }

    pub fn leave(&mut self, farads: f64) {
        self.joined = (self.joined - farads).max(0.0);
    }

    pub fn volts(&self) -> f64 {
        self.volts
    }
}
