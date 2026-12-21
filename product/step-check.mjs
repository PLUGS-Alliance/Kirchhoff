// Checks the box's STEP files against a second reader. KiCad's container reads each STEP with OpenCascade and writes the
// triangles it makes of it as a GLB; this sums the volume those triangles enclose and their bounds, and compares them with
// what the product designer found in its own solid (enclosure.json). A STEP that OpenCascade reads as some other solid,
// or as an open or inside-out shell, fails here.
//   node product/step-check.mjs results/micro-inverter/product
import { readFileSync } from 'node:fs';

const dir = process.argv[2];
const made = JSON.parse(readFileSync(`${dir}/enclosure.json`, 'utf8'));

function multiply(a, b) {
  const out = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) out[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
  return out;
}

function local(n) {
  if (n.matrix) return n.matrix;
  const [x, y, z, w] = n.rotation || [0, 0, 0, 1];
  const [sx, sy, sz] = n.scale || [1, 1, 1];
  const t = n.translation || [0, 0, 0];
  return [
    (1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0,
    2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
    2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    t[0], t[1], t[2], 1,
  ];
}

function measure(path) {
  const b = readFileSync(path);
  const jsonLength = b.readUInt32LE(12);
  const gltf = JSON.parse(b.subarray(20, 20 + jsonLength).toString('utf8'));
  const bin = 20 + jsonLength + 8;
  const read = (i) => {
    const a = gltf.accessors[i];
    const v = gltf.bufferViews[a.bufferView];
    const n = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[a.type];
    const size = { 5126: 4, 5125: 4, 5123: 2, 5121: 1 }[a.componentType];
    const stride = v.byteStride || n * size;
    const at = bin + (v.byteOffset || 0) + (a.byteOffset || 0);
    const out = [];
    for (let k = 0; k < a.count; k++) {
      const row = [];
      for (let j = 0; j < n; j++) {
        const o = at + k * stride + j * size;
        row.push(a.componentType === 5126 ? b.readFloatLE(o) : a.componentType === 5125 ? b.readUInt32LE(o) : a.componentType === 5123 ? b.readUInt16LE(o) : b.readUInt8(o));
      }
      out.push(row);
    }
    return out;
  };
  let volume = 0;
  let triangles = 0;
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  const walk = (i, parent) => {
    const n = gltf.nodes[i];
    const m = multiply(parent, local(n));
    if (n.mesh !== undefined) {
      for (const prim of gltf.meshes[n.mesh].primitives) {
        const p = read(prim.attributes.POSITION).map(([x, y, z]) => [0, 1, 2].map((r) => m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r]));
        for (const q of p) for (let r = 0; r < 3; r++) { lo[r] = Math.min(lo[r], q[r]); hi[r] = Math.max(hi[r], q[r]); }
        const index = prim.indices !== undefined ? read(prim.indices).map((r) => r[0]) : p.map((_, k) => k);
        for (let k = 0; k < index.length; k += 3) {
          const [a, c, d] = [p[index[k]], p[index[k + 1]], p[index[k + 2]]];
          volume += (a[0] * (c[1] * d[2] - c[2] * d[1]) - a[1] * (c[0] * d[2] - c[2] * d[0]) + a[2] * (c[0] * d[1] - c[1] * d[0])) / 6;
          triangles++;
        }
      }
    }
    for (const c of n.children || []) walk(c, m);
  };
  const identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  for (const r of gltf.scenes[gltf.scene || 0].nodes) walk(r, identity);
  // KiCad writes metres.
  const k = Math.max(...hi.map((h, r) => h - lo[r])) < 10 ? 1000 : 1;
  return { volume: volume * k * k * k, triangles, size: hi.map((h, r) => (h - lo[r]) * k) };
}

let failed = false;
for (const part of ['base', 'lid']) {
  const got = measure(`${dir}/occ/${part}.glb`);
  const want = made[part];
  const off = Math.abs(got.volume - want.volume) / want.volume;
  const sizes = [...got.size].sort((a, b) => a - b);
  const wanted = [...want.size].sort((a, b) => a - b);
  const sized = sizes.every((s, r) => Math.abs(s - wanted[r]) < 0.01);
  // OpenCascade's triangles cut each curved face into flat pieces, so a box with holes reads a little more solid than it is.
  const pass = got.volume > 0 && off < 0.001 && sized;
  failed = failed || !pass;
  console.log(`${part}: OpenCascade reads ${got.volume.toFixed(1)} cubic mm in ${got.triangles} triangles, the designer ${want.volume.toFixed(1)}: off by ${(off * 100).toFixed(3)} %; ${sizes.map((s) => s.toFixed(2)).join(' x ')} mm against ${wanted.map((s) => s.toFixed(2)).join(' x ')}: ${pass ? 'PASS' : 'FAIL'}`);
}
process.exit(failed ? 1 : 0);
