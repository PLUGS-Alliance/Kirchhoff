// Measures the viewer as a phone would load and turn it: node product/viewer/perf.mjs VIEWER_FOLDER [runs]
// It serves the folder to headless Chromium under a made-up host (no port is opened), sized as a mid-range Android
// phone (Playwright's Galaxy A55: 480 x 1040 css px at 2.25 device px each), with the main thread slowed 4 times
// (Chrome's own "mid-tier mobile" setting) and the laptop's integrated GPU drawing through ANGLE, as a phone's
// Chrome does. It reports, as JSON:
//   bytes       what the page fetched, as sent and as gzip -9 would send it, and how much came before the first picture;
//   first_ms    from asking for the page to the first picture of the device on screen;
//   inside_ms   until the board and its parts are in place too;
//   calls, triangles   WebGL draw calls and triangles in one frame while the view turns (both passes: colour and shadow);
//   frame_ms    the time between frames while a finger drags the view round: median, 95th percentile and mean;
//   draw_ms     one frame drawn alone and finished by the GPU, 60 times round the device: median and 95th percentile.
//               This is the cleaner figure on a busy machine, since it waits for no screen refresh.
// A 4G line is assumed at 10 Mbit/s with 60 ms to the server and back; load_4g_s adds the transfer of the bytes before
// the first picture to first_ms, as a rough figure for a phone that has nothing cached.
import { chromium, devices } from 'playwright';
import { readFileSync, existsSync, statSync } from 'node:fs';
import { join, extname } from 'node:path';
import { gzipSync } from 'node:zlib';

const [folder, runsArg] = process.argv.slice(2);
const runs = +(runsArg || 3);
const types = { '.html': 'text/html', '.js': 'text/javascript', '.json': 'application/json', '.glb': 'model/gltf-binary', '.ttf': 'font/ttf', '.woff2': 'font/woff2', '.png': 'image/png' };
const phone = devices['Galaxy A55'];
const gz = new Map();
const gzSize = path => { if (!gz.has(path)) gz.set(path, gzipSync(readFileSync(path), { level: 9 }).length); return gz.get(path); };

// Counts draw calls and triangles per frame, whatever the page's own code is.
const counter = () => {
  window.__frames = [];
  window.__now = { calls: 0, triangles: 0 };
  const tri = (mode, count) => (mode === 4 ? count / 3 : 0);
  for (const C of [WebGLRenderingContext, WebGL2RenderingContext]) {
    const de = C.prototype.drawElements, da = C.prototype.drawArrays;
    C.prototype.drawElements = function (mode, count, type, offset) { window.__now.calls++; window.__now.triangles += tri(mode, count); return de.call(this, mode, count, type, offset); };
    C.prototype.drawArrays = function (mode, first, count) { window.__now.calls++; window.__now.triangles += tri(mode, count); return da.call(this, mode, first, count); };
  }
  const tick = t => { window.__frames.push({ t, ...window.__now }); window.__now = { calls: 0, triangles: 0 }; requestAnimationFrame(tick); };
  requestAnimationFrame(tick);
};

const browser = await chromium.launch({ args: ['--use-angle=gl', '--enable-gpu', '--ignore-gpu-blocklist'] });
const results = [];
for (let run = 0; run < runs; run++) {
  const context = await browser.newContext({ ...phone });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
  await page.addInitScript(counter);
  const fetched = [];
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('console', m => { if (m.type() === 'error') errors.push(m.text()); });
  const start = Date.now();
  await page.route('http://local.test/**', route => {
    const path = join(folder, decodeURIComponent(new URL(route.request().url()).pathname));
    if (!existsSync(path) || statSync(path).isDirectory()) return route.fulfill({ status: 404, body: '' });
    fetched.push({ path: path.slice(folder.length + 1), bytes: statSync(path).size, gzip: gzSize(path), at: Date.now() - start });
    route.fulfill({ status: 200, contentType: types[extname(path)] || 'application/octet-stream', body: readFileSync(path) });
  });
  await page.goto('http://local.test/index.html');
  await page.waitForFunction(() => window.ready === true, null, { timeout: 600000, polling: 50 });
  const first = Date.now() - start;
  // The board comes after the first picture in a viewer that loads it later, one that has window.viewer; an older viewer
  // has it already.
  await page.waitForFunction(() => window.inside === true || !window.viewer, null, { timeout: 600000, polling: 50 });
  const inside = Date.now() - start;
  // Open it up, so that every part is drawn, then drag a finger round for a while.
  await page.evaluate(() => { const o = document.getElementById('open'); o.value = 0.6; o.dispatchEvent(new Event('input')); });
  await page.waitForTimeout(500);
  const box = page.viewportSize();
  const y = box.height * 0.4;
  await page.mouse.move(box.width * 0.2, y);
  await page.mouse.down();
  const from = await page.evaluate(() => window.__frames.length);
  const t0 = Date.now();
  for (let i = 0; Date.now() - t0 < 4000; i++) {
    await page.mouse.move(box.width * (0.2 + 0.6 * ((i % 60) / 60)), y + 20 * Math.sin(i / 7));
  }
  await page.mouse.up();
  const frames = await page.evaluate(from => window.__frames.slice(from), from);
  // Each frame timed alone, with the GPU made to finish it: the view turned 3 degrees a frame, 60 frames.
  const draw = await page.evaluate(() => {
    const v = window.viewer;
    if (!v) return null;
    const gl = v.renderer.getContext();
    const target = v.controls.target.clone();
    const from = v.camera.position.clone().sub(target);
    const times = [];
    for (let i = 0; i < 60; i++) {
      const a = (i * 3 * Math.PI) / 180;
      v.camera.position.set(target.x + from.x * Math.cos(a) - from.z * Math.sin(a), target.y + from.y, target.z + from.x * Math.sin(a) + from.z * Math.cos(a));
      v.camera.lookAt(target);
      const t = performance.now();
      v.renderer.render(v.scene, v.camera);
      gl.finish();
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
      times.push(performance.now() - t);
    }
    times.sort((a, b) => a - b);
    return { median: Math.round(times[30] * 10) / 10, p95: Math.round(times[57] * 10) / 10 };
  });
  const gaps = frames.slice(1).map((f, i) => f.t - frames[i].t).sort((a, b) => a - b);
  const drawn = frames.filter(f => f.calls > 0);
  const most = drawn.reduce((a, f) => (f.calls > a.calls ? f : a), { calls: 0, triangles: 0 });
  const pick = q => Math.round(gaps[Math.min(gaps.length - 1, Math.floor(q * gaps.length))] * 10) / 10;
  // What came before the first picture: by the page's own clock where the viewer marks the moment, else by ours.
  const asked = await page.evaluate(() => ({ at: window.readyAt ?? null, files: performance.getEntriesByType('resource').map(e => [new URL(e.name).pathname.slice(1), e.startTime]) }));
  const askedAt = new Map(asked.files);
  const before = fetched.filter(f => (asked.at !== null && askedAt.has(f.path) ? askedAt.get(f.path) <= asked.at : f.at <= first));
  const sum = (list, k) => list.reduce((a, f) => a + f[k], 0);
  results.push({
    first_ms: first, inside_ms: inside,
    frame_ms: { median: pick(0.5), p95: pick(0.95), mean: Math.round((frames.length > 1 ? (frames[frames.length - 1].t - frames[0].t) / (frames.length - 1) : 0) * 10) / 10, frames: gaps.length },
    draw_ms: draw,
    calls: most.calls, triangles: Math.round(most.triangles),
    bytes: { all: sum(fetched, 'bytes'), all_gzip: sum(fetched, 'gzip'), before_first: sum(before, 'bytes'), before_first_gzip: sum(before, 'gzip') },
    load_4g_s: Math.round((first / 1000 + 0.06 * 3 + (sum(before, 'gzip') * 8) / 10e6) * 10) / 10,
    files: fetched.map(f => `${f.path} ${f.bytes} (${f.gzip} gzip) at ${f.at} ms`),
    errors,
  });
  await context.close();
}
await browser.close();
const med = k => { const v = results.map(k).sort((a, b) => a - b); return v[Math.floor(v.length / 2)]; };
console.log(JSON.stringify({
  phone: 'Galaxy A55 size, CPU slowed 4x, integrated GPU through ANGLE', runs,
  first_ms: med(r => r.first_ms), inside_ms: med(r => r.inside_ms), load_4g_s: med(r => r.load_4g_s),
  frame_ms_median: med(r => r.frame_ms.median), frame_ms_p95: med(r => r.frame_ms.p95), frame_ms_mean: med(r => r.frame_ms.mean),
  draw_ms_median: med(r => r.draw_ms?.median ?? null), draw_ms_p95: med(r => r.draw_ms?.p95 ?? null),
  calls: results[0].calls, triangles: results[0].triangles, bytes: results[0].bytes, files: results[0].files,
  each: results.map(r => ({ first_ms: r.first_ms, inside_ms: r.inside_ms, frame_ms: r.frame_ms, errors: r.errors })),
}, null, 1));
