//! Numbers drawn from a seed: splitmix64 (S. Vigna, public domain algorithm), the same on every machine.

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Random {
        Random(seed)
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ z >> 31) >> 16) as u32
    }

    /// A number under `end`.
    pub fn under(&mut self, end: u32) -> u32 {
        ((self.next() as u64 * end as u64) >> 32) as u32
    }

    /// True this many times in a hundred.
    pub fn often(&mut self, percent: u32) -> bool {
        self.under(100) < percent
    }

    /// A register's value: often one at the edge of something.
    pub fn value(&mut self) -> u32 {
        match self.under(8) {
            0 => [0, 1, 2, 31, 32, 33, 255, 256][self.under(8) as usize],
            1 => [0x7FFF_FFFF, 0x8000_0000, 0x8000_0001, u32::MAX, u32::MAX - 1, 0x7FFF_8000, 0x8000_7FFF, 0x0001_0000]
                [self.under(8) as usize],
            2 => 1 << self.under(32),
            3 => self.next() & 0x00FF_00FF,
            4 => self.next() >> self.under(32),
            _ => self.next(),
        }
    }
}
