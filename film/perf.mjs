// Measures the live viewer on a phone's screen: node film/perf.mjs [out/film] [seconds a level]
// As product/viewer/perf.mjs does: a mid-range Android phone (Playwright's Galaxy A55, 480 x 1040 at 2.25), its main thread
// slowed 4 times, drawn by the laptop's own graphics. Each level plays alone and the time between its frames is taken.
// It prints the frames a second (from the median), the 95th percentile of the gap, the sharpness that the viewer chose, and draw calls.
import { playwright, launch, serve } from './open.mjs';

const [folder = 'out/film', each = '5'] = process.argv.slice(2);
const phone = playwright().devices['Galaxy A55'];
const browser = await launch(true);
const page = await (await browser.newContext({ ...phone })).newPage();
const errors = [];
page.on('pageerror', e => errors.push(e.message));
const cdp = await page.context().newCDPSession(page);
await cdp.send('Emulation.setCPUThrottlingRate', { rate: 4 });
let bytes = 0;
await serve(page, folder, { fetched: (_, n) => { bytes += n; } });
const began = Date.now();
await page.goto('http://film.test/index.html');
await page.waitForFunction(() => window.ready === true, null, { timeout: 60000 });
console.log(`first picture after ${((Date.now() - began) / 1000).toFixed(1)} s, ${(bytes / 1e6).toFixed(1)} MB read`);
console.log(await page.evaluate(() => { const g = view.gl.getContext(), e = g.getExtension('WEBGL_debug_renderer_info'); return e ? g.getParameter(e.UNMASKED_RENDERER_WEBGL) : ''; }));
for (const k of await page.evaluate(() => film.levels.map((_, i) => i))) {
  await page.evaluate(k => document.querySelectorAll('#levels button')[k].click(), k);
  await page.waitForTimeout(700);
  const r = await page.evaluate(s => new Promise(ok => {
    const gaps = []; let last = performance.now(); const from = last;
    const tick = t => { gaps.push(t - last); last = t; if (t - from < s * 1000) requestAnimationFrame(tick); else { gaps.sort((a, b) => a - b); ok({ id: film.now.level.id, middle: gaps[gaps.length >> 1], late: gaps[Math.floor(gaps.length * 0.95)], ratio: view.gl.getPixelRatio(), calls: view.gl.info.render.calls, triangles: view.gl.info.render.triangles }); } };
    requestAnimationFrame(tick);
  }), +each);
  console.log(`${r.id.padEnd(10)} ${(1000 / r.middle).toFixed(0).padStart(3)} frames a second, 95 in 100 within ${r.late.toFixed(0)} ms, sharpness ${r.ratio}, ${r.calls} calls, ${Math.round(r.triangles / 1000)}k triangles`);
  await page.evaluate(k => document.querySelectorAll('#levels button')[k].click(), k);
}
if (errors.length) { console.log(errors.join('\n')); process.exitCode = 1; }
await page.screenshot({ path: 'out/phone.png' }).catch(() => {});
await browser.close();
