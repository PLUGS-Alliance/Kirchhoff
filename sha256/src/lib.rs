//! SHA-256, as FIPS 180-4 (August 2015) defines it in sections 4.1.2, 4.2.2, 5.1.1, 5.3.3 and 6.2.
//!
//! A message of any number of whole bytes is padded with a 1 bit, zeros and its length in bits as a 64-bit
//! big-endian number, to a multiple of 512 bits (5.1.1). Each 512-bit block is expanded to 64 words (6.2.2 step 1)
//! and mixed into eight words of state by 64 rounds (steps 2 to 4). The digest is the state's eight words, big-endian.

/// The first 32 bits of the fractional parts of the cube roots of the first 64 primes (4.2.2).
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The first 32 bits of the fractional parts of the square roots of the first 8 primes (5.3.3).
const H0: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];

/// The digest of `message`, 32 bytes.
pub fn digest(message: &[u8]) -> [u8; 32] {
    let mut state = H0;
    let mut block = [0u8; 64];
    let whole = message.len() / 64;
    let mut at = 0;
    while at < whole {
        block.copy_from_slice(&message[at * 64..at * 64 + 64]);
        compress(&mut state, &block);
        at += 1;
    }

    // 5.1.1: the rest, a 1 bit, zeros, and the length in bits, in one block or two.
    let rest = &message[whole * 64..];
    let mut tail = [0u8; 128];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let blocks = if rest.len() < 56 { 1 } else { 2 };
    let bits = (message.len() as u64).wrapping_mul(8);
    tail[blocks * 64 - 8..blocks * 64].copy_from_slice(&bits.to_be_bytes());
    let mut i = 0;
    while i < blocks {
        block.copy_from_slice(&tail[i * 64..i * 64 + 64]);
        compress(&mut state, &block);
        i += 1;
    }

    let mut out = [0u8; 32];
    let mut word = 0;
    while word < 8 {
        out[word * 4..word * 4 + 4].copy_from_slice(&state[word].to_be_bytes());
        word += 1;
    }
    out
}

/// The digest as 64 lowercase hexadecimal digits, as `sha256sum` and Python's `hexdigest()` write it.
pub fn hex(message: &[u8]) -> String {
    to_hex(&digest(message))
}

pub fn to_hex(bytes: &[u8]) -> String {
    let digits = b"0123456789abcdef";
    let mut out = String::new();
    for byte in bytes {
        out.push(digits[(byte >> 4) as usize] as char);
        out.push(digits[(byte & 15) as usize] as char);
    }
    out
}

/// 6.2.2: one block mixed into the state.
fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    // Step 1: the message schedule.
    let mut w = [0u32; 64];
    let mut t = 0;
    while t < 16 {
        w[t] = u32::from_be_bytes([block[t * 4], block[t * 4 + 1], block[t * 4 + 2], block[t * 4 + 3]]);
        t += 1;
    }
    while t < 64 {
        w[t] = small_sigma1(w[t - 2])
            .wrapping_add(w[t - 7])
            .wrapping_add(small_sigma0(w[t - 15]))
            .wrapping_add(w[t - 16]);
        t += 1;
    }

    // Steps 2 to 4.
    let mut v = *state;
    t = 0;
    while t < 64 {
        let t1 = v[7]
            .wrapping_add(big_sigma1(v[4]))
            .wrapping_add(choose(v[4], v[5], v[6]))
            .wrapping_add(K[t])
            .wrapping_add(w[t]);
        let t2 = big_sigma0(v[0]).wrapping_add(majority(v[0], v[1], v[2]));
        v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        t += 1;
    }
    let mut i = 0;
    while i < 8 {
        state[i] = state[i].wrapping_add(v[i]);
        i += 1;
    }
}

// 4.1.2: the six functions on 32-bit words.

fn choose(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (!x & z)
}

fn majority(x: u32, y: u32, z: u32) -> u32 {
    (x & y) ^ (x & z) ^ (y & z)
}

fn big_sigma0(x: u32) -> u32 {
    x.rotate_right(2) ^ x.rotate_right(13) ^ x.rotate_right(22)
}

fn big_sigma1(x: u32) -> u32 {
    x.rotate_right(6) ^ x.rotate_right(11) ^ x.rotate_right(25)
}

fn small_sigma0(x: u32) -> u32 {
    x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3)
}

fn small_sigma1(x: u32) -> u32 {
    x.rotate_right(17) ^ x.rotate_right(19) ^ (x >> 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repeated(byte: u8, count: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < count {
            out.push(byte);
        }
        out
    }

    // FIPS 180-4's examples, from NIST's "SHA256.pdf" of example values: one block and two blocks.

    #[test]
    fn one_block() {
        assert!(hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn two_blocks() {
        assert!(
            hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
                == "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    // The other vectors that are usually given with them: the empty message, 896 bits, and a million `a`.

    #[test]
    fn empty() {
        assert!(hex(b"") == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn eight_hundred_ninety_six_bits() {
        let message = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        assert!(hex(message) == "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1");
    }

    #[test]
    fn a_million_a() {
        assert!(hex(&repeated(b'a', 1_000_000)) == "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn lengths_at_the_edges_of_the_padding() {
        // 55 bytes pad into one block, 56 into two, and 64 fill one. These digests are sha256sum's.
        assert!(hex(&repeated(b'a', 55)) == "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318");
        assert!(hex(&repeated(b'a', 56)) == "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a");
        assert!(hex(&repeated(b'a', 64)) == "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
    }
}
