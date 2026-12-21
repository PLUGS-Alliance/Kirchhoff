//! The sum that the program works out over its own image, word by word, and compares with the word after the image
//! (firmware/src/main.rs, where it reads the flash back): start at all ones, and for each little-endian word rotate the
//! sum left by 5, add the word without carry (exclusive or), and multiply by 0x9E3779B1, keeping 32 bits. The constants
//! are the program's method, not a fact of a device, so they stand here beside it.

pub fn total(words: &[u32]) -> u32 {
    let mut value: u32 = 0xFFFF_FFFF;
    for &word in words {
        value = ((value << 5) | (value >> 27)) ^ word;
        value = value.wrapping_mul(0x9E37_79B1);
    }
    value
}
