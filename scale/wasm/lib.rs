//! The feeder as a WebAssembly piece, from the very files that Rattle compiles. Rattle has no WebAssembly target, so
//! `rustc` builds this one (`scale/run.py`). The host asks for room, writes a case there, and asks for one feeder.

use feeder::case::Case;
use feeder::run::{whole, Said};

static mut SAID: [i64; 7] = [0; 7];

/// Room for `words` numbers of 8 bytes, which the host fills with a case.
#[no_mangle]
pub extern "C" fn room(words: usize) -> *mut i64 {
    let mut row = vec![0i64; words];
    let at = row.as_mut_ptr();
    std::mem::forget(row);
    at
}

/// Runs one feeder of the case at `at`, and gives the address of its seven answers: the digest, peak, trough, low,
/// high, trips, joules.
#[no_mangle]
pub unsafe extern "C" fn run(at: *const i64, words: usize, feeder: usize, seconds: i32) -> *const i64 {
    let row = std::slice::from_raw_parts(at, words);
    let said = match Case::from_row(row) {
        Some(case) => whole(&case, feeder, seconds as i64, false),
        None => Said { digest: 0, peak: 0, trough: 0, low: 0, high: 0, trips: -1, joules: 0 },
    };
    SAID = [said.digest as i64, said.peak, said.trough, said.low, said.high, said.trips, said.joules];
    &raw const SAID as *const i64
}
