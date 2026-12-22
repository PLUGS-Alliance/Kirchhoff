//! What a run needs, as one row of whole numbers that every runner reads: Rattle, WebAssembly and the GPU.

/// The minutes of the day that the tables cover.
pub const MINUTES: usize = 1440;

/// The columns of the table by minute.
pub const M: usize = 7;
pub const TO: usize = 0; // outdoors, 2^-24 degC
pub const SUN: usize = 1; // 1024 is 1,000 W/m2
pub const HP_HEAT: usize = 2; // W, for a heat pump of size 1024
pub const HP_DRAW: usize = 3; // W, for a heat pump of size 1024
pub const LOAD: usize = 4; // W, the mean home
pub const HOT: usize = 5; // the chance of a hot-water draw in this minute, of 1024
pub const PEAK: usize = 6; // 1 in the hours when stored energy is worth most

/// A home's own figures.
pub const P: usize = 9;
pub const KEY: usize = 0;
pub const HP_SIZE: usize = 1; // of 1024
pub const SET: usize = 2; // 2^-24 degC
pub const LOAD_SCALE: usize = 3; // of 1024
pub const PV_W: usize = 4; // W at 1,000 W/m2
pub const BAT_J: usize = 5;
pub const BAT_W: usize = 6;
pub const PLUG_J: usize = 7;
pub const PLUG_W: usize = 8;

/// A home's state.
pub const S: usize = 16;
pub const AIR: usize = 0;
pub const MASS: usize = 1;
pub const TANK: usize = 2;
pub const SOC: usize = 3;
pub const PLUG: usize = 4;
pub const HP_ON: usize = 5;
pub const HP_LEFT: usize = 6;
pub const WH_ON: usize = 7;
pub const OVER: usize = 8;
pub const AWAY: usize = 9;
pub const DRAWN: usize = 10;
pub const TAP: usize = 11;
pub const JOULES: usize = 12;
pub const TRIPS: usize = 13;
pub const WATTS: usize = 14; // the inverter's own output, 2^-10 W
pub const VARS: usize = 15; // and its vars, 2^-10 var

/// The figures that all homes share.
pub const C: usize = 48;
pub const BAND: usize = 0;
pub const HP_WAIT: usize = 1;
pub const AIR_OUT: usize = 2; // the 1 s solution of the air and the mass, each of 2^-32
pub const AIR_MASS: usize = 3;
pub const AIR_QA: usize = 4;
pub const AIR_QM: usize = 5;
pub const MASS_OUT: usize = 6;
pub const MASS_AIR: usize = 7;
pub const MASS_QA: usize = 8;
pub const MASS_QM: usize = 9;
pub const TANK_LOSS: usize = 10;
pub const TANK_GAIN: usize = 11;
pub const TANK_DRAW: usize = 12;
pub const TANK_ROOM: usize = 13;
pub const TANK_IN: usize = 14;
pub const TANK_LOW: usize = 15;
pub const TANK_HIGH: usize = 16;
pub const TANK_FLOOR: usize = 17;
pub const WH_HEAT: usize = 18;
pub const WH_DRAW: usize = 19;
pub const Z_SHARE: usize = 20; // the share of a home's load that follows the square of the voltage, of 1024
pub const VW_FROM: usize = 21;
pub const VW_TO: usize = 22;
pub const V_TRIP: usize = 23;
pub const TRIP_HOLD: usize = 24;
pub const RETURN_WAIT: usize = 25;
pub const VQ_LOW: usize = 26;
pub const VQ_DEAD_LOW: usize = 27;
pub const VQ_DEAD_HIGH: usize = 28;
pub const VQ_HIGH: usize = 29;
pub const Q_MOST: usize = 30; // of 1024 of the inverter's rating
pub const PANEL_W: usize = 31;
pub const KETTLE_W: usize = 32;
pub const KETTLE_CHANCE: usize = 33; // of 1024 a minute
pub const HP_Q: usize = 34; // vars a watt, of 1024
pub const LOAD_Q: usize = 35;
pub const WINDOW: usize = 36; // W into the mass at 1,000 W/m2
pub const TO_MASS: usize = 37; // the share of the devices' heat into the mass, of 1024
pub const CHARGE: usize = 38; // the share of a charge that is kept, of 1024
pub const R_BACK: usize = 39; // the feeder's drops, each 2^-44 of nominal for a watt or a var
pub const X_BACK: usize = 40;
pub const R_LATERAL: usize = 41;
pub const X_LATERAL: usize = 42;
pub const R_LAST: usize = 43;
pub const X_LAST: usize = 44;
pub const SOURCE: usize = 45; // the substation's voltage, 2^-44 of nominal
pub const LAG: usize = 46; // how far the inverter moves in a second towards what it aims at, of 1024

/// The figures at the front of the row: a mark, the feeder's shape, and how many feeders follow, each with its own homes.
pub const FRONT: usize = 5;
pub const MARK: i64 = 0x504c_5547_5331;

#[derive(Clone)]
pub struct Case {
    /// Laterals off the backbone, transformers on each, homes on each transformer.
    pub laterals: usize,
    pub depth: usize,
    pub homes: usize,
    pub feeders: usize,
    pub shared: Vec<i64>,
    pub minutes: Vec<i64>,
    pub own: Vec<i64>,
    pub start: Vec<i64>,
}

impl Case {
    /// The homes on one feeder.
    pub fn count(&self) -> usize {
        self.laterals * self.depth * self.homes
    }

    pub fn transformers(&self) -> usize {
        self.laterals * self.depth
    }

    pub fn to_row(&self) -> Vec<i64> {
        let mut row = vec![MARK, self.laterals as i64, self.depth as i64, self.homes as i64, self.feeders as i64];
        for part in [&self.shared, &self.minutes, &self.own, &self.start] {
            for x in part.iter() {
                row.push(*x);
            }
        }
        row
    }

    pub fn from_row(row: &[i64]) -> Option<Case> {
        if row.len() < FRONT || row[0] != MARK {
            return None;
        }
        let (laterals, depth, homes) = (row[1] as usize, row[2] as usize, row[3] as usize);
        let feeders = row[4] as usize;
        let n = laterals * depth * homes * feeders;
        if row.len() != FRONT + C + MINUTES * M + n * P + n * S {
            return None;
        }
        let mut at = FRONT;
        let shared = piece(row, &mut at, C);
        let minutes = piece(row, &mut at, MINUTES * M);
        let own = piece(row, &mut at, n * P);
        let start = piece(row, &mut at, n * S);
        Some(Case { laterals, depth, homes, feeders, shared, minutes, own, start })
    }
}

fn piece(row: &[i64], at: &mut usize, count: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(count);
    let mut k = 0;
    while k < count {
        out.push(row[*at + k]);
        k += 1;
    }
    *at += count;
    out
}

/// SplitMix64's mixing of a key into 64 bits (Steele, Lea, Flood 2014): a draw is a function of its key alone, so any
/// machine makes any draw.
pub fn mix(key: u64) -> u64 {
    let mut z = key.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// FNV-1a over 64-bit words: any change of one bit in any word changes it.
pub fn fold(hash: u64, word: i64) -> u64 {
    (hash ^ word as u64).wrapping_mul(0x0000_0100_0000_01b3)
}

pub const FOLD_START: u64 = 0xcbf2_9ce4_8422_2325;
