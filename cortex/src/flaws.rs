//! The ways in which a check spoils the parts around the processor, to see whether it would notice, or to do what a
//! referee does where that leaves the maker's manual. Never set in use.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PartFlaw {
    /// A timer's period is one count short.
    ShortPeriod,
    /// A timer's divider divides by its register, not by one more.
    DividesByLess,
    /// A timer's match comes one count late.
    LateMatch,
    /// A timer takes new values at once, whatever the program asked for.
    TakesAtOnce,
    /// A converter converts the first channel again in every place of a sequence.
    StaysAtFirst,
    /// A converter puts the injected results in the turned order.
    TurnsRound,
    /// A converter never says that a sequence is over.
    NoEnd,
    /// A converter's codes are four steps too high.
    TooHigh,
    /// A converter's injected results are always 0.
    NoInjectedResults,
    /// A port's pins have no weak resistors.
    NoPulls,
    /// Clearing a pin wins over setting it.
    ClearingWins,
    /// A port's key fixes nothing.
    ForgetsTheKey,
}

pub const PART_FLAWS: [PartFlaw; 12] = [
    PartFlaw::ShortPeriod, PartFlaw::DividesByLess, PartFlaw::LateMatch, PartFlaw::TakesAtOnce, PartFlaw::StaysAtFirst,
    PartFlaw::TurnsRound, PartFlaw::NoEnd, PartFlaw::TooHigh, PartFlaw::NoInjectedResults, PartFlaw::NoPulls,
    PartFlaw::ClearingWins, PartFlaw::ForgetsTheKey,
];

/// A set of them, one bit for each.
#[derive(Clone, Copy)]
pub struct Flaws(u32);

impl Flaws {
    pub const NONE: Flaws = Flaws(0);

    pub fn with(self, flaw: PartFlaw) -> Flaws {
        Flaws(self.0 | 1 << flaw as u32)
    }

    pub fn has(self, flaw: PartFlaw) -> bool {
        self.0 >> flaw as u32 & 1 == 1
    }
}
