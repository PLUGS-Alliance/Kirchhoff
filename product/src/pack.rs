//! Meshes packed small, for a phone to fetch and draw: each corner's place as three 16-bit steps across its mesh's own
//! box, its normal as three signed bytes, and a corner that two triangles share at the same step, facing the same way,
//! kept once. glTF reads them by its extension KHR_mesh_quantization, which three.js knows without a decoder. The node
//! that holds a mesh carries the box's corner and the step, so the picture stands where it stood, within half a step:
//! a micrometre across the whole board.

pub struct Frame {
    /// The box's lowest corner, in metres, down to a whole micrometre, as the file writes it.
    pub lo: [f64; 3],
    /// One step, in metres, up to a whole nanometre, as the file writes it. The same on every axis, so that a normal
    /// needs no correcting.
    pub step: f64,
}

/// The frame for a box from `lo` to `hi`, in metres: its longest side in 65,535 steps.
pub fn frame(lo: [f64; 3], hi: [f64; 3]) -> Frame {
    let mut at = [0.0, 0.0, 0.0];
    let mut most = 0.0;
    let mut k = 0;
    while k < 3 {
        at[k] = (lo[k] * 1_000_000.0).floor() / 1_000_000.0;
        let side = hi[k] - at[k];
        if side > most {
            most = side;
        }
        k += 1;
    }
    let mut step = (most / 65535.0 * 1_000_000_000.0).ceil() / 1_000_000_000.0;
    if step < 0.000_000_001 {
        step = 0.000_000_001;
    }
    Frame { lo: at, step }
}

pub struct Packed {
    /// x, y and z of each corner, in steps.
    pub at: Vec<u32>,
    /// The normal of each corner: x, y and z in 127ths.
    pub to: Vec<i32>,
    pub idx: Vec<u32>,
    /// For each triangle that came in, whether it is kept. One whose corners fall on fewer than three corners kept is
    /// dropped: it has no area at this step, and would draw nothing.
    pub kept: Vec<bool>,
}

fn steps(v: f64, lo: f64, step: f64) -> u64 {
    let q = ((v - lo) / step).round();
    if q < 0.0 {
        0
    } else if q > 65535.0 {
        65535
    } else {
        q as u64
    }
}

fn byte(n: f64) -> i32 {
    let q = (n * 127.0).round();
    if q < -127.0 {
        -127
    } else if q > 127.0 {
        127
    } else {
        q as i32
    }
}

/// Packs one mesh: `pos` in metres and `nor` as unit vectors, three numbers to a corner, and `idx` three corners to a
/// triangle.
pub fn pack(f: &Frame, pos: &Vec<f64>, nor: &Vec<f64>, idx: &Vec<u32>) -> Packed {
    let n = pos.len() / 3;
    // Each corner's key: its steps, its normal's bytes, and where it came from. Sorted, equal keys stand together.
    let mut keys: Vec<(u64, u64, usize)> = Vec::new();
    let mut k = 0;
    while k < n {
        let x = steps(pos[3 * k], f.lo[0], f.step);
        let y = steps(pos[3 * k + 1], f.lo[1], f.step);
        let z = steps(pos[3 * k + 2], f.lo[2], f.step);
        let (a, b, c) = if 3 * k + 2 < nor.len() { (nor[3 * k], nor[3 * k + 1], nor[3 * k + 2]) } else { (0.0, 1.0, 0.0) };
        let towards = (((byte(a) + 128) as u64) << 16) | (((byte(b) + 128) as u64) << 8) | ((byte(c) + 128) as u64);
        keys.push(((x << 32) | (y << 16) | z, towards, k));
        k += 1;
    }
    keys.sort();
    let mut new: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < n {
        new.push(0);
        k += 1;
    }
    let (mut at, mut to) = (Vec::new(), Vec::new());
    let mut count: u32 = 0;
    let mut i = 0;
    while i < keys.len() {
        let (place, towards, old) = keys[i];
        if i == 0 || keys[i - 1].0 != place || keys[i - 1].1 != towards {
            at.push(((place >> 32) & 0xffff) as u32);
            at.push(((place >> 16) & 0xffff) as u32);
            at.push((place & 0xffff) as u32);
            to.push(((towards >> 16) & 0xff) as i32 - 128);
            to.push(((towards >> 8) & 0xff) as i32 - 128);
            to.push((towards & 0xff) as i32 - 128);
            count += 1;
        }
        new[old] = count - 1;
        i += 1;
    }
    let (mut out, mut kept) = (Vec::new(), Vec::new());
    let mut t = 0;
    while t + 2 < idx.len() {
        let (i, j, l) = (idx[t] as usize, idx[t + 1] as usize, idx[t + 2] as usize);
        if i < n && j < n && l < n {
            let (a, b, c) = (new[i], new[j], new[l]);
            if a != b && b != c && a != c {
                out.push(a);
                out.push(b);
                out.push(c);
                kept.push(true);
            } else {
                kept.push(false);
            }
        } else {
            kept.push(false);
        }
        t += 3;
    }
    // The corners in the order the triangles first use them: the triangle codec then finds most as "the next new
    // one", and corners that follow each other stand close, for the corner codec.
    let mut order: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < count as usize {
        order.push(u32::MAX);
        k += 1;
    }
    let (mut at2, mut to2) = (Vec::new(), Vec::new());
    let mut used: u32 = 0;
    let mut t = 0;
    while t < out.len() {
        let old = out[t] as usize;
        if order[old] == u32::MAX {
            order[old] = used;
            used += 1;
            let mut a = 0;
            while a < 3 {
                at2.push(at[3 * old + a]);
                to2.push(to[3 * old + a]);
                a += 1;
            }
        }
        out[t] = order[old];
        t += 1;
    }
    Packed { at: at2, to: to2, idx: out, kept }
}

/// A number with a fixed count of places after the point, from its value rounded to that many places: no float's
/// digits are left to chance.
pub fn fixed(value: f64, places: u32) -> String {
    let mut unit: i64 = 1;
    let mut k = 0;
    while k < places {
        unit *= 10;
        k += 1;
    }
    let scaled = (value * unit as f64).round() as i64;
    let sign = if scaled < 0 { "-" } else { "" };
    let a = if scaled < 0 { -scaled } else { scaled };
    let mut tail = format!("{}", a % unit);
    while (tail.len() as u32) < places {
        tail = format!("0{}", tail);
    }
    format!("{}{}.{}", sign, a / unit, tail)
}

/// The binary part of a glTF file as it grows, with the views and accessors that point into it.
pub struct Out {
    pub bin: Vec<u8>,
    pub views: Vec<String>,
    pub accessors: Vec<String>,
    /// Whether the views are squeezed by EXT_meshopt_compression (see `meshopt`), as well as packed.
    pub squeeze: bool,
    /// How long the views would be unsqueezed: the length of the placeholder buffer that the extension asks for.
    pub plain: usize,
}

fn push16(bytes: &mut Vec<u8>, value: u32) {
    bytes.push((value & 0xff) as u8);
    bytes.push(((value >> 8) & 0xff) as u8);
}

fn push32(bytes: &mut Vec<u8>, value: u32) {
    push16(bytes, value & 0xffff);
    push16(bytes, (value >> 16) & 0xffff);
}

impl Out {
    pub fn new(squeeze: bool) -> Out {
        Out { bin: Vec::new(), views: Vec::new(), accessors: Vec::new(), squeeze, plain: 0 }
    }

    fn align(&mut self) {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
    }

    /// Writes one view's bytes, squeezed or as they are, and gives its number. `items` is how many items of `size`
    /// bytes it holds; `stride` is written for corners and left out for triangles, as glTF asks.
    fn view(&mut self, bytes: &Vec<u8>, items: usize, size: usize, stride: bool, target: u32) -> usize {
        self.align();
        let stride_text = if stride { format!(",\"byteStride\":{}", size) } else { String::new() };
        if !self.squeeze {
            let start = self.bin.len();
            for b in bytes {
                self.bin.push(*b);
            }
            self.views.push(format!("{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{}{},\"target\":{}}}", start, bytes.len(), stride_text, target));
            return self.views.len() - 1;
        }
        let (squeezed, mode) = if target == 34963 {
            let mut idx = Vec::new();
            let mut k = 0;
            while k + size <= bytes.len() {
                idx.push(if size == 2 { bytes[k] as u32 | (bytes[k + 1] as u32) << 8 } else { bytes[k] as u32 | (bytes[k + 1] as u32) << 8 | (bytes[k + 2] as u32) << 16 | (bytes[k + 3] as u32) << 24 });
                k += size;
            }
            (crate::meshopt::triangles(&idx), "TRIANGLES")
        } else {
            (crate::meshopt::corners(bytes, items, size), "ATTRIBUTES")
        };
        let start = self.bin.len();
        for b in &squeezed {
            self.bin.push(*b);
        }
        let plain_at = self.plain;
        self.plain += bytes.len();
        while self.plain % 4 != 0 {
            self.plain += 1;
        }
        self.views.push(format!(
            "{{\"buffer\":1,\"byteOffset\":{},\"byteLength\":{}{},\"target\":{},\"extensions\":{{\"EXT_meshopt_compression\":{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{},\"byteStride\":{},\"count\":{},\"mode\":\"{}\"}}}}}}",
            plain_at, bytes.len(), stride_text, target, start, squeezed.len(), size, items, mode
        ));
        self.views.len() - 1
    }

    /// Writes one packed mesh, and gives the text of its glTF primitive with this material.
    pub fn prim(&mut self, p: &Packed, material: usize) -> String {
        let n = p.at.len() / 3;
        // Places: three 16-bit steps and two bytes of padding, so that each corner starts on four bytes.
        let mut bytes = Vec::new();
        let (mut lo, mut hi) = ([65535, 65535, 65535], [0, 0, 0]);
        let mut k = 0;
        while k < n {
            let mut a = 0;
            while a < 3 {
                let v = p.at[3 * k + a];
                lo[a] = if v < lo[a] { v } else { lo[a] };
                hi[a] = if v > hi[a] { v } else { hi[a] };
                push16(&mut bytes, v);
                a += 1;
            }
            push16(&mut bytes, 0);
            k += 1;
        }
        let v = self.view(&bytes, n, 8, true, 34962);
        self.accessors.push(format!(
            "{{\"bufferView\":{},\"componentType\":5123,\"count\":{},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}",
            v, n, lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
        ));
        let at_pos = self.accessors.len() - 1;
        // Normals: three signed bytes and one of padding.
        let mut bytes = Vec::new();
        let mut k = 0;
        while k < n {
            let mut a = 0;
            while a < 3 {
                bytes.push(((p.to[3 * k + a] + 256) & 0xff) as u8);
                a += 1;
            }
            bytes.push(0);
            k += 1;
        }
        let v = self.view(&bytes, n, 4, true, 34962);
        self.accessors.push(format!("{{\"bufferView\":{},\"componentType\":5120,\"normalized\":true,\"count\":{},\"type\":\"VEC3\"}}", v, n));
        let at_nor = self.accessors.len() - 1;
        // Triangles: 16-bit corner numbers when they fit, as they do for a mesh of at most 65,535 corners.
        let small = n <= 65535;
        let mut bytes = Vec::new();
        for i in &p.idx {
            if small {
                push16(&mut bytes, *i);
            } else {
                push32(&mut bytes, *i);
            }
        }
        let v = self.view(&bytes, p.idx.len(), if small { 2 } else { 4 }, false, 34963);
        self.accessors.push(format!(
            "{{\"bufferView\":{},\"componentType\":{},\"count\":{},\"type\":\"SCALAR\"}}",
            v, if small { 5123 } else { 5125 }, p.idx.len()
        ));
        format!(
            "{{\"attributes\":{{\"POSITION\":{},\"NORMAL\":{}}},\"indices\":{},\"material\":{}}}",
            at_pos, at_nor, self.accessors.len() - 1, material
        )
    }

    /// The whole file, with these nodes (the first is the scene's root), meshes and materials.
    pub fn file(mut self, nodes: &Vec<String>, meshes: &Vec<String>, materials: &Vec<String>, generator: &str) -> Vec<u8> {
        self.align();
        // Squeezed, the views point at a placeholder buffer with no bytes of its own, as long as they would be
        // unsqueezed, and the file can be read only by a reader that knows the extension.
        let (extensions, buffers) = if self.squeeze {
            (
                "\"KHR_mesh_quantization\",\"EXT_meshopt_compression\"",
                format!("{{\"byteLength\":{}}},{{\"byteLength\":{},\"extensions\":{{\"EXT_meshopt_compression\":{{\"fallback\":true}}}}}}", self.bin.len(), self.plain),
            )
        } else {
            ("\"KHR_mesh_quantization\"", format!("{{\"byteLength\":{}}}", self.bin.len()))
        };
        let mut text = format!(
            "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"{}\"}},\"extensionsUsed\":[{}],\"extensionsRequired\":[{}],\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{}],\"meshes\":[{}],\"materials\":[{}],\"accessors\":[{}],\"bufferViews\":[{}],\"buffers\":[{}]}}",
            generator, extensions, extensions, nodes.join(","), meshes.join(","), materials.join(","), self.accessors.join(","), self.views.join(","), buffers
        );
        while text.len() % 4 != 0 {
            text.push(' ');
        }
        let mut out = Vec::new();
        push32(&mut out, 0x46546C67);
        push32(&mut out, 2);
        push32(&mut out, (12 + 8 + text.len() + 8 + self.bin.len()) as u32);
        push32(&mut out, text.len() as u32);
        push32(&mut out, 0x4E4F534A);
        for b in text.as_bytes() {
            out.push(*b);
        }
        push32(&mut out, self.bin.len() as u32);
        push32(&mut out, 0x004E4942);
        for b in &self.bin {
            out.push(*b);
        }
        out
    }
}

/// The node that holds a packed mesh: where its box's corner stands, and the step.
pub fn placing(f: &Frame) -> String {
    let s = fixed(f.step, 9);
    format!("\"translation\":[{},{},{}],\"scale\":[{},{},{}]", fixed(f.lo[0], 6), fixed(f.lo[1], 6), fixed(f.lo[2], 6), s, s, s)
}
