// Checks that the squeezed 3D files hold what the plain ones hold, byte for byte, as meshoptimizer's own decoder reads
// them: node product/viewer/meshopt-check.mjs DECODER.module.js FOLDER
// For each of product.glb and board-view.glb in FOLDER, every view squeezed by EXT_meshopt_compression is decoded and
// compared with the same view of the -plain twin, which the same code wrote unsqueezed. Corners must come back byte
// for byte. A triangle may come back turned, its corners started at another one in the same order round it, which
// draws the same face: the codec turns a triangle so that the edge it shares comes first. It prints a line per file
// and ends with a non-zero code if any view differs or fails to decode.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [decoderPath, folder] = process.argv.slice(2);
const { MeshoptDecoder } = await import(pathToFileURL(decoderPath).href);
await MeshoptDecoder.ready;

function parts(path) {
  const b = readFileSync(path);
  const jsonLength = b.readUInt32LE(12);
  const json = JSON.parse(b.subarray(20, 20 + jsonLength).toString('utf8'));
  const binStart = 20 + jsonLength + 8;
  const bin = b.subarray(binStart, binStart + b.readUInt32LE(20 + jsonLength));
  return { json, bin };
}

// Whether two lists of triangles are the same faces in the same order, each perhaps started at another corner.
function sameFaces(got, want, size) {
  const read = b => (size === 2 ? new Uint16Array(b.buffer, b.byteOffset, b.length / 2) : new Uint32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)));
  const g = read(new Uint8Array(got)), w = read(new Uint8Array(want));
  for (let t = 0; t < w.length; t += 3) {
    const ok = [0, 1, 2].some(r => g[t] === w[t + r] && g[t + 1] === w[t + (r + 1) % 3] && g[t + 2] === w[t + (r + 2) % 3]);
    if (!ok) return false;
  }
  return true;
}

let bad = 0;
for (const name of ['product', 'board-view']) {
  const squeezed = parts(join(folder, `${name}.glb`));
  const plain = parts(join(folder, `${name}-plain.glb`));
  const views = squeezed.json.bufferViews;
  if (views.length !== plain.json.bufferViews.length) { console.log(`${name}: ${views.length} views, plain has ${plain.json.bufferViews.length}`); bad++; continue; }
  let same = 0, turned = 0, packed = 0, unpacked = 0;
  for (let i = 0; i < views.length; i++) {
    const ext = views[i].extensions?.EXT_meshopt_compression;
    const p = plain.json.bufferViews[i];
    const want = plain.bin.subarray(p.byteOffset || 0, (p.byteOffset || 0) + p.byteLength);
    if (!ext) { bad++; console.log(`${name}: view ${i} is not squeezed`); continue; }
    const source = squeezed.bin.subarray(ext.byteOffset || 0, (ext.byteOffset || 0) + ext.byteLength);
    const got = new Uint8Array(ext.count * ext.byteStride);
    try {
      MeshoptDecoder.decodeGltfBuffer(got, ext.count, ext.byteStride, source, ext.mode, ext.filter);
    } catch (e) {
      bad++; console.log(`${name}: view ${i} (${ext.mode}) does not decode: ${e.message}`); continue;
    }
    packed += ext.byteLength; unpacked += got.length;
    if (got.length === want.length && Buffer.compare(Buffer.from(got), Buffer.from(want)) === 0) { same++; continue; }
    if (ext.mode === 'TRIANGLES' && got.length === want.length && sameFaces(got, want, ext.byteStride)) { turned++; continue; }
    bad++; console.log(`${name}: view ${i} (${ext.mode}) decodes to other bytes`);
  }
  console.log(`${name}: ${same} of ${views.length} views decode to the plain file's bytes, ${turned} more to its triangles turned; ${packed} bytes squeezed from ${unpacked}`);
}
process.exit(bad ? 1 : 0);
