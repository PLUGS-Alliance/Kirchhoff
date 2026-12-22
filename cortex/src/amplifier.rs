//! An operational amplifier inside the chip, of ST's G4 family, as far as it lifts a pin's voltage for a converter.
//!
//! The rules are those of ST's manual RM0440, chapter 25. Its start-up time, its noise and its error are not in it.

use crate::board::Pin;

#[derive(Clone)]
pub struct AmplifierFacts {
    /// The pins of its plus input, by the number that chooses them.
    pub inputs: Vec<(u32, Pin)>,
}

#[derive(Clone)]
pub struct Amplifier {
    facts: AmplifierFacts,
    control: u32,
}

impl Amplifier {
    pub fn new(facts: AmplifierFacts) -> Amplifier {
        Amplifier { facts, control: 0 }
    }

    pub fn read(&self, offset: u32) -> Option<u32> {
        if offset == 0 { Some(self.control) } else { None }
    }

    pub fn write(&mut self, offset: u32, value: u32) -> Result<(), String> {
        if offset != 0 {
            return Err(String::from("the model has no such register of the amplifier"));
        }
        if self.control >> 31 == 1 {
            return Ok(());
        }
        if value & (1 << 1 | 1 << 11) != 0 {
            return Err(String::from("the model doesn't have the amplifier's calibration"));
        }
        self.control = value & !(1 << 30);
        Ok(())
    }

    /// The pin at its input, and what it multiplies by, if its output goes to the converter inside.
    pub fn path(&self) -> Result<(Pin, f64), String> {
        if self.control & 1 == 0 || self.control >> 8 & 1 == 0 {
            return Err(String::from("a converter reads the amplifier, which isn't on or isn't joined to it"));
        }
        let gain = match (self.control >> 5 & 3, self.control >> 14 & 31) {
            (3, _) => 1.0,
            (2, power @ 0..=5) => (2u32 << power) as f64,
            _ => return Err(String::from("the model doesn't have this way to join the amplifier")),
        };
        let choice = self.control >> 2 & 3;
        match self.facts.inputs.iter().find(|input| input.0 == choice) {
            Some(input) => Ok((input.1, gain)),
            None => Err(format!("the chip's file has no input {} of the amplifier", choice)),
        }
    }
}
