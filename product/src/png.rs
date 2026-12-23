//! PNG files, for the board's surfaces: each row is written as its difference from the row above, and what was written
//! in the last 32 kB is pointed back to, in deflate's own fixed codes. A board is mostly flat colour, so that is enough.

struct Bits {
    out: Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits {
    /// The lowest bit goes first.
    fn put(&mut self, value: u64, n: u32) {
        self.held |= value << self.count;
        self.count += n;
        while self.count >= 8 {
            self.out.push((self.held & 255) as u8);
            self.held >>= 8;
            self.count -= 8;
        }
    }

    /// A Huffman code goes highest bit first.
    fn code(&mut self, value: u64, n: u32) {
        let mut turned = 0;
        let mut k = 0;
        while k < n {
            turned = (turned << 1) | ((value >> k) & 1);
            k += 1;
        }
        self.put(turned, n);
    }

    fn literal(&mut self, b: u8) {
        if b < 144 { self.code(0x30 + b as u64, 8) } else { self.code(0x190 + (b as u64 - 144), 9) }
    }

    /// What stands `back` bytes earlier once more, `n` bytes of it, from 3 to 258.
    fn again(&mut self, n: usize, back: usize) {
        let (code, extra, bits) = length(n);
        if code < 280 { self.code(code as u64 - 256, 7) } else { self.code(0xC0 + (code as u64 - 280), 8) }
        if bits > 0 {
            self.put(extra as u64, bits);
        }
        let (code, extra, bits) = distance(back);
        self.code(code as u64, 5);
        if bits > 0 {
            self.put(extra as u64, bits);
        }
    }
}

/// Deflate's code for a distance from 1 to 32768, with what is left over and in how many bits.
fn distance(back: usize) -> (usize, usize, u32) {
    if back <= 4 {
        return (back - 1, 0, 0);
    }
    // Each step of two codes has one more bit.
    let (mut base, mut code, mut bits) = (5, 4, 1u32);
    loop {
        let step = 1usize << bits;
        if back < base + 2 * step {
            let k = (back - base) / step;
            return (code + k, back - base - k * step, bits);
        }
        base += 2 * step;
        code += 2;
        bits += 1;
    }
}

fn length(n: usize) -> (usize, usize, u32) {
    if n == 258 {
        return (285, 0, 0);
    }
    if n <= 10 {
        return (254 + n, 0, 0);
    }
    // Each step of four codes has one more bit.
    let (mut base, mut code, mut bits) = (11, 265, 1u32);
    loop {
        let step = 1usize << bits;
        if n < base + 4 * step {
            let k = (n - base) / step;
            return (code + k, n - base - k * step, bits);
        }
        base += 4 * step;
        code += 4;
        bits += 1;
    }
}

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], body: &Vec<u8>, table: &Vec<u32>) {
    big(out, body.len() as u32);
    let from = out.len();
    out.extend_from_slice(name);
    out.extend_from_slice(body);
    let mut c = 0xFFFF_FFFFu32;
    let mut k = from;
    while k < out.len() {
        c = table[((c ^ out[k] as u32) & 255) as usize] ^ (c >> 8);
        k += 1;
    }
    big(out, c ^ 0xFFFF_FFFF);
}

fn big(out: &mut Vec<u8>, v: u32) {
    out.push((v >> 24) as u8);
    out.push(((v >> 16) & 255) as u8);
    out.push(((v >> 8) & 255) as u8);
    out.push((v & 255) as u8);
}

/// A picture of `w` by `h` with `each` bytes to a pixel: 3 for a colour, 4 with a fourth channel.
pub fn write(w: usize, h: usize, each: usize, data: &Vec<u8>) -> Vec<u8> {
    let mut table = Vec::new();
    let mut n = 0u32;
    while n < 256 {
        let mut c = n;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table.push(c);
        n += 1;
    }
    let mut bits = Bits { out: vec![0x78, 0x01], held: 0, count: 0 };
    // One block, the last, with the fixed codes.
    bits.put(1, 1);
    bits.put(1, 2);
    let row = w * each;
    let (mut a, mut b) = (1u32, 0u32);
    let mut raw: Vec<u8> = Vec::with_capacity((row + 1) * h);
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x <= row {
            let byte = if x == 0 {
                2
            } else {
                let at = y * row + x - 1;
                if y == 0 { data[at] } else { data[at].wrapping_sub(data[at - row]) }
            };
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
            raw.push(byte);
            x += 1;
        }
        y += 1;
    }
    squeeze(&mut bits, &raw);
    bits.code(0, 7);
    if bits.count > 0 {
        let left = 8 - bits.count;
        bits.put(0, left);
    }
    let mut body = bits.out;
    big(&mut body, (b << 16) | a);
    let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut head = Vec::new();
    big(&mut head, w as u32);
    big(&mut head, h as u32);
    head.push(8);
    head.push(if each == 3 { 2 } else { 6 });
    head.push(0);
    head.push(0);
    head.push(0);
    chunk(&mut out, b"IHDR", &head, &table);
    chunk(&mut out, b"IDAT", &body, &table);
    chunk(&mut out, b"IEND", &Vec::new(), &table);
    out
}

/// Where three bytes last stood is kept in a table by a hash of them, and one run of the last byte is always tried.
fn squeeze(bits: &mut Bits, raw: &Vec<u8>) {
    let mut seen: Vec<usize> = vec![0; 32768];
    let mut at = 0;
    while at < raw.len() {
        let (mut best, mut back) = (0, 0);
        if at > 0 {
            best = same(raw, at, 1);
            back = 1;
        }
        if at + 3 <= raw.len() {
            let h = hash(raw, at);
            // A place is kept one higher, so that 0 says none.
            let place = seen[h];
            if place > 0 && at + 1 > place && at + 1 - place <= 32768 && best < 258 {
                let n = same(raw, at, at + 1 - place);
                if n > best {
                    best = n;
                    back = at + 1 - place;
                }
            }
            seen[h] = at + 1;
        }
        if best < 3 {
            bits.literal(raw[at]);
            at += 1;
            continue;
        }
        bits.again(best, back);
        // The places inside a short match are kept too; a long one is a flat stretch, and its start is enough.
        let mut k = 1;
        while k < best && best < 64 && at + k + 3 <= raw.len() {
            let h = hash(raw, at + k);
            seen[h] = at + k + 1;
            k += 1;
        }
        at += best;
    }
}

fn hash(raw: &Vec<u8>, at: usize) -> usize {
    let v = raw[at] as usize | (raw[at + 1] as usize) << 8 | (raw[at + 2] as usize) << 16;
    (v ^ (v >> 9) ^ (v >> 5)) & 32767
}

/// How many bytes from here on are the same as those `back` bytes earlier, up to 258.
fn same(raw: &Vec<u8>, at: usize, back: usize) -> usize {
    let mut n = 0;
    while n < 258 && at + n < raw.len() && raw[at + n] == raw[at + n - back] {
        n += 1;
    }
    n
}
