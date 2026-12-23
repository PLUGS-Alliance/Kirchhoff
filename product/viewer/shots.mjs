// Renders the viewer's pictures for posting, with no controls on them: node product/viewer/shots.mjs VIEWER_FOLDER OUT
// It serves the folder to a headless browser under a made-up host, so that no port is opened.
import { chromium } from 'playwright';
import { readFileSync, existsSync, mkdirSync } from 'node:fs';
import { join, extname } from 'node:path';
const [folder, out] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const types = { '.html': 'text/html', '.js': 'text/javascript', '.json': 'application/json', '.glb': 'model/gltf-binary', '.ttf': 'font/ttf', '.png': 'image/png' };
const shots = [
  ['closed', 'view=iso&open=0'],
  ['open', 'view=iso&open=1'],
  ['inside', 'view=iso&lid=0'],
  ['xray', 'view=iso&xray=1'],
  ['cutaway', 'view=front&cut=1&lid=1'],
  ['top', 'view=top&lid=0'],
  ['wire-entry', 'view=top&lid=0&focus=part:J1,part:J2'],
  ['clearance', 'view=iso&lid=0&focus=' + encodeURIComponent('part:C1,part:C2,part:J1,part:T1,part:R1,part:R2')],
];
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
// A page of its own for each shot: the software renderer runs out of room when one page draws all of them.
for (const [name, hash] of shots) {
  const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 2 });
  page.on('console', m => { if (m.type() === 'error') console.log('page:', m.text()); });
  page.on('pageerror', e => console.log('page error:', e.message));
  await page.route('http://local.test/**', route => {
    const path = join(folder, decodeURIComponent(new URL(route.request().url()).pathname));
    if (!existsSync(path)) return route.fulfill({ status: 404, body: '' });
    route.fulfill({ status: 200, contentType: types[extname(path)] || 'application/octet-stream', body: readFileSync(path) });
  });
  await page.goto(`http://local.test/index.html?shot=${name}#ui=0&${hash}`);
  await page.waitForFunction(() => window.ready === true, null, { timeout: 600000 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: join(out, `${name}.png`), timeout: 300000 });
  console.log('shot', name);
  await page.close();
}
await browser.close();
