//! glTF's EXT_meshopt_compression, written: the two codecs of meshoptimizer (Arseny Kapoulkine) that the extension's
//! specification lays out bit by bit, one for corners and one for triangles. three.js reads them with meshoptimizer's
//! own decoder. Both keep every byte: what goes in comes back out, which `product/viewer/meshopt-check.mjs` decodes and
//! compares, file by file.
//!
//! The corner codec ("ATTRIBUTES") takes the corners in blocks, and each byte of a corner on its own: the difference
//! from the same byte of the corner before, folded so that small steps either way are small numbers ("zigzag"), in
//! groups of 16 that each take 0, 2, 4 or 8 bits a number, with a number too big for its bits written whole after
//! the group. Corners that follow each other through the triangles stand close, so most differences are small.
//!
//! The triangle codec ("TRIANGLES") remembers the last 16 edges and the last 16 corners it wrote. A triangle that
//! shares an edge with one just written costs one byte: which edge, and whether its third corner is the next new one,
//! one of the remembered ones, or one more or less than the last written whole.

/// The specification's block size: as many corners as fill 8 KB at this stride, in sixteens, and at most 256.
fn block(stride: usize) -> usize {
    let n = (8192 / stride) & !15;
    if n > 256 {
        256
    } else {
        n
    }
}

/// A byte's difference from the one before, as a byte that is small when the step is small, either way.
fn zigzag(now: u32, before: u32) -> u32 {
    let d = (now + 256 - before) & 0xff;
    if d & 0x80 != 0 {
        (!(d << 1)) & 0xff
    } else {
        (d << 1) & 0xff
    }
}

/// Bytes a group of 16 takes with each header: 0 if all are nothing, 4 or 8 packed bytes and those too big for 2 or
/// 4 bits written after, or 16 whole.
fn costs(codes: &Vec<u32>, from: usize) -> [usize; 4] {
    let (mut zero, mut two, mut four) = (true, 4, 8);
    let mut m = 0;
    while m < 16 {
        let c = codes[from + m];
        if c != 0 {
            zero = false;
        }
        if c >= 3 {
            two += 1;
        }
        if c >= 15 {
            four += 1;
        }
        m += 1;
    }
    [if zero { 0 } else { 99 }, two, four, 16]
}

/// The corners, `count` of them, each `stride` bytes, as the corner codec writes them.
pub fn corners(data: &Vec<u8>, count: usize, stride: usize) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0xa0];
    // What the first corner's bytes are taken from: the first corner itself, written last, in the tail.
    let mut last: Vec<u32> = Vec::new();
    let mut b = 0;
    while b < stride {
        last.push(if count > 0 { data[b] as u32 } else { 0 });
        b += 1;
    }
    let size = block(stride);
    let mut base = 0;
    while base < count {
        let n = if count - base < size { count - base } else { size };
        let groups = (n + 15) / 16;
        let header = (groups + 3) / 4;
        let mut b = 0;
        while b < stride {
            let mut codes: Vec<u32> = Vec::new();
            let mut before = last[b];
            let mut k = 0;
            while k < groups * 16 {
                if k < n {
                    let now = data[(base + k) * stride + b] as u32;
                    codes.push(zigzag(now, before));
                    before = now;
                } else {
                    codes.push(0);
                }
                k += 1;
            }
            last[b] = before;
            let head = out.len();
            let mut h = 0;
            while h < header {
                out.push(0);
                h += 1;
            }
            let mut g = 0;
            while g < groups {
                let from = g * 16;
                let cost = costs(&codes, from);
                let mut mode = 3;
                let mut best = cost[3];
                let mut c = 0;
                while c < 3 {
                    if cost[c] < best {
                        best = cost[c];
                        mode = c;
                    }
                    c += 1;
                }
                out[head + g / 4] |= (mode << ((g % 4) * 2)) as u8;
                if mode == 1 {
                    let mut j = 0;
                    while j < 4 {
                        let mut byte = 0;
                        let mut i = 0;
                        while i < 4 {
                            let v = codes[from + 4 * j + i];
                            byte |= (if v >= 3 { 3 } else { v }) << (6 - 2 * i);
                            i += 1;
                        }
                        out.push(byte as u8);
                        j += 1;
                    }
                    let mut m = 0;
                    while m < 16 {
                        if codes[from + m] >= 3 {
                            out.push(codes[from + m] as u8);
                        }
                        m += 1;
                    }
                } else if mode == 2 {
                    let mut j = 0;
                    while j < 8 {
                        let hi = codes[from + 2 * j];
                        let lo = codes[from + 2 * j + 1];
                        out.push((((if hi >= 15 { 15 } else { hi }) << 4) | (if lo >= 15 { 15 } else { lo })) as u8);
                        j += 1;
                    }
                    let mut m = 0;
                    while m < 16 {
                        if codes[from + m] >= 15 {
                            out.push(codes[from + m] as u8);
                        }
                        m += 1;
                    }
                } else if mode == 3 {
                    let mut m = 0;
                    while m < 16 {
                        out.push(codes[from + m] as u8);
                        m += 1;
                    }
                }
                g += 1;
            }
            b += 1;
        }
        base += n;
    }
    // The tail: at least 32 bytes, so that a decoder that reads ahead stays inside the data, ending in the first corner.
    let tail = if stride < 32 { 32 } else { stride };
    let mut k = stride;
    while k < tail {
        out.push(0);
        k += 1;
    }
    let mut b = 0;
    while b < stride {
        out.push(if count > 0 { data[b] } else { 0 });
        b += 1;
    }
    out
}

/// An unsigned number in 7-bit pieces, low first, each but the last with its top bit set.
fn varint(out: &mut Vec<u8>, value: u32) {
    let mut v = value;
    while v >= 0x80 {
        out.push(((v & 0x7f) | 0x80) as u8);
        v = v >> 7;
    }
    out.push(v as u8);
}

/// A corner's number written whole, as its difference from the last one written whole, folded as `zigzag` folds.
fn whole(out: &mut Vec<u8>, last: &mut u32, value: u32) {
    let d = value.wrapping_sub(*last);
    let folded = if d & 0x8000_0000 != 0 { !(d << 1) } else { d << 1 };
    varint(out, folded);
    *last = value;
}

/// The last 16 of something, newest first.
fn remember<T: Copy>(list: &mut Vec<T>, item: T) {
    list.insert(0, item);
    if list.len() > 16 {
        list.pop();
    }
}

fn find(list: &Vec<u32>, item: u32, from: usize, upto: usize) -> Option<usize> {
    let mut k = from;
    while k < list.len() && k <= upto {
        if list[k] == item {
            return Some(k);
        }
        k += 1;
    }
    None
}

/// The table of pairs that a code may name in one byte, for a triangle of its own: meshoptimizer's own. Its last two
/// entries are nothing, and no half of an entry is 15, as the specification asks.
const PAIRS: [u32; 16] = [0x00, 0x76, 0x87, 0x56, 0x67, 0x78, 0xa9, 0x86, 0x65, 0x89, 0x68, 0x98, 0x01, 0x69, 0x00, 0x00];

/// The triangles, three corner numbers each, as the triangle codec writes them.
pub fn triangles(idx: &Vec<u32>) -> Vec<u8> {
    let count = idx.len() / 3;
    let mut codes: Vec<u8> = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    let mut edges: Vec<(u32, u32)> = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    let (mut next, mut last): (u32, u32) = (0, 0);
    let mut t = 0;
    while t < count {
        let tri = [idx[3 * t], idx[3 * t + 1], idx[3 * t + 2]];
        // A remembered edge that this triangle shares, turned so that the edge comes first: turning keeps its winding.
        let mut shared: Option<(usize, usize)> = None;
        let mut e = 0;
        while e < edges.len() && e < 15 && shared.is_none() {
            let mut r = 0;
            while r < 3 {
                if edges[e].0 == tri[r] && edges[e].1 == tri[(r + 1) % 3] {
                    shared = Some((e, r));
                    break;
                }
                r += 1;
            }
            e += 1;
        }
        if let Some((e, r)) = shared {
            let (a, b, c) = (tri[r], tri[(r + 1) % 3], tri[(r + 2) % 3]);
            let code: u32 = if c == next {
                next = next.wrapping_add(1);
                remember(&mut seen, c);
                (e << 4) as u32
            } else if let Some(k) = find(&seen, c, 1, 12) {
                ((e << 4) | k) as u32
            } else if c == last.wrapping_sub(1) {
                last = c;
                remember(&mut seen, c);
                ((e << 4) | 13) as u32
            } else if c == last.wrapping_add(1) {
                last = c;
                remember(&mut seen, c);
                ((e << 4) | 14) as u32
            } else {
                whole(&mut data, &mut last, c);
                remember(&mut seen, c);
                ((e << 4) | 15) as u32
            };
            codes.push(code as u8);
            remember(&mut edges, (c, b));
            remember(&mut edges, (a, c));
        } else {
            // A triangle of its own: turned, if it can be, so that its first corner is the next new one.
            let mut r = 0;
            let mut k = 0;
            while k < 3 {
                if tri[k] == next {
                    r = k;
                }
                k += 1;
            }
            let (a, b, c) = (tri[r], tri[(r + 1) % 3], tri[(r + 2) % 3]);
            let fresh = a == next;
            // How each of the other two corners is found: 0 the next new one, 1 to 14 a remembered one (one more
            // than its place), 15 written whole.
            let mut after = if fresh { next.wrapping_add(1) } else { next };
            let zb = if b == after {
                after = after.wrapping_add(1);
                0
            } else {
                match find(&seen, b, 0, 13) {
                    Some(k) => k as u32 + 1,
                    None => 15,
                }
            };
            let mut zc = if c == after {
                0
            } else {
                match find(&seen, c, 0, 13) {
                    Some(k) => k as u32 + 1,
                    None => 15,
                }
            };
            let pair = (zb << 4) | zc;
            let mut named: Option<usize> = None;
            if fresh && zb != 15 && zc != 15 {
                let mut y = 0;
                while y < 14 {
                    if PAIRS[y] == pair {
                        named = Some(y);
                        break;
                    }
                    y += 1;
                }
            }
            if let Some(y) = named {
                codes.push((0xf0 | y) as u8);
                next = next.wrapping_add(1);
                if zb == 0 {
                    next = next.wrapping_add(1);
                }
                if zc == 0 {
                    next = next.wrapping_add(1);
                }
                remember(&mut seen, a);
                if zb == 0 {
                    remember(&mut seen, b);
                }
                if zc == 0 {
                    remember(&mut seen, c);
                }
            } else {
                // A pair byte of nothing would start the new corners again from 0, so write the last corner whole.
                if !fresh && pair == 0 {
                    zc = 15;
                }
                codes.push(if fresh { 0xfe } else { 0xff });
                data.push(((zb << 4) | zc) as u8);
                if fresh {
                    next = next.wrapping_add(1);
                } else {
                    whole(&mut data, &mut last, a);
                }
                if zb == 0 {
                    next = next.wrapping_add(1);
                } else if zb == 15 {
                    whole(&mut data, &mut last, b);
                }
                if zc == 0 {
                    next = next.wrapping_add(1);
                } else if zc == 15 {
                    whole(&mut data, &mut last, c);
                }
                remember(&mut seen, a);
                if zb == 0 || zb == 15 {
                    remember(&mut seen, b);
                }
                if zc == 0 || zc == 15 {
                    remember(&mut seen, c);
                }
            }
            remember(&mut edges, (b, a));
            remember(&mut edges, (c, b));
            remember(&mut edges, (a, c));
        }
        t += 1;
    }
    let mut out: Vec<u8> = vec![0xe1];
    for c in codes {
        out.push(c);
    }
    for d in data {
        out.push(d);
    }
    let mut p = 0;
    while p < 16 {
        out.push(PAIRS[p] as u8);
        p += 1;
    }
    out
}
