// Draws the film: node film/render.mjs [--out FILE.mp4] [--samples 32] [--fps 30] [--size 1920x1080] [--pages 2]
//                                      [--from 0] [--to 88] [--stills 3,12.5,31] [--viewer out/film] [--bare] [--cut NAME]
// It serves the viewer to a headless browser under a made-up host, so no port is opened, and each frame comes back as a
// picture that goes straight into ffmpeg. With --stills it writes a JPEG for each of those seconds instead.
import { writeFileSync, mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { dirname } from 'node:path';
import { launch, serve } from './open.mjs';

const ask = {};
for (let k = 2; k < process.argv.length; k++) if (process.argv[k].startsWith('--')) ask[process.argv[k].slice(2)] = process.argv[k + 1]?.startsWith('--') || k + 1 >= process.argv.length ? '1' : process.argv[++k];
const [w, h] = (ask.size || '1920x1080').split('x').map(Number);
const fps = +(ask.fps || 30), samples = +(ask.samples || 32), folder = ask.viewer || 'out/film', out = ask.out || 'out/film.mp4', count = +(ask.pages || 2);
const browser = await launch();
const got = new Map();
async function open() {
  const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
  page.on('console', m => { if (['error', 'warning'].includes(m.type())) console.error('page:', m.text().slice(0, 600)); });
  page.on('pageerror', e => { console.error('page error:', e.message); });
  await serve(page, folder, { posted: (at, bytes) => { got.get(at)(bytes); got.delete(at); } });
  await page.goto(`http://film.test/index.html#film=1&w=${w}&h=${h}${ask.cut ? `&cut=${ask.cut}` : ''}`);
  await page.waitForFunction(() => window.ready === true, null, { timeout: 60000 });
  return page;
}
const pages = await Promise.all(Array.from({ length: ask.stills ? 1 : count }, open));
const seconds = await pages[0].evaluate(() => (window.cut || window.film).seconds);
const shot = async (page, t, n) => {
  const name = `/frame-${n}`, picture = new Promise(ok => got.set(name, ok));
  await page.evaluate(([t, s, o, to, bare]) => window.frame(t, s, o, to, bare), [t, samples, 0.5 / fps, name, ask.bare === '1']);
  return picture;
};
mkdirSync(dirname(out), { recursive: true });
if (ask.stills) {
  for (const t of ask.stills.split(',').map(Number)) { const f = `${out.replace(/\.\w+$/, '')}-${String(t).replace('.', '_')}.jpg`; writeFileSync(f, await shot(pages[0], t, t)); console.log(f); }
} else {
  const [first, last] = [Math.round(+(ask.from || 0) * fps), Math.round(Math.min(seconds, +(ask.to || seconds)) * fps)];
  const ff = spawn(process.env.FFMPEG || 'ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(fps), '-c:v', 'mjpeg', '-i', '-', '-c:v', 'libx264', '-preset', 'slow', '-crf', ask.crf || '18', '-pix_fmt', 'yuv420p', '-color_range', 'tv', '-vf', 'scale=in_range=pc:out_range=tv', '-movflags', '+faststart', out], { stdio: ['pipe', 'inherit', 'inherit'] });
  const began = Date.now(), waiting = new Map();
  let next = first, write = first;
  const flush = async () => { while (waiting.has(write)) { const b = waiting.get(write); waiting.delete(write++); if (!ff.stdin.write(b)) await new Promise(ok => ff.stdin.once('drain', ok)); } };
  await Promise.all(pages.map(async page => {
    while (next < last) {
      const n = next++;
      waiting.set(n, await shot(page, n / fps, n));
      await flush();
      if (n % 150 === 0) console.log(`${(n / fps).toFixed(0)} s of ${(last / fps).toFixed(0)}, ${((Date.now() - began) / 1000).toFixed(0)} s gone`);
    }
  }));
  await flush();
  ff.stdin.end();
  await new Promise(ok => ff.on('close', ok));
  console.log(`${out}: ${last - first} frames, ${samples} samples each, in ${((Date.now() - began) / 1000).toFixed(0)} s`);
}
await browser.close();
