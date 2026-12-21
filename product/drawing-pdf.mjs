// Prints the box's two drawing sheets, A3 landscape, into one PDF with Chromium through Playwright. Rattle writes the SVG
// sheets; this only prints them, with the font the sheets name.
//   node product/drawing-pdf.mjs results/micro-inverter/product
// PLAYWRIGHT may name Playwright's index.mjs where it is not installed beside the repository.
import { readFileSync, writeFileSync } from 'node:fs';
const { chromium } = await import(process.env.PLAYWRIGHT || 'playwright');

const dir = process.argv[2];
const sheets = ['base-drawing.svg', 'lid-drawing.svg'].map((f) => readFileSync(`${dir}/${f}`, 'utf8').replace(/^<\?xml[^>]*>\s*/, ''));
const page = `<!DOCTYPE html><html><head><meta charset="utf-8"><style>
@page { size: 420mm 297mm; margin: 0; }
html, body { margin: 0; padding: 0; }
.sheet { width: 420mm; height: 297mm; page-break-after: always; overflow: hidden; }
.sheet:last-child { page-break-after: auto; }
.sheet svg { display: block; }
</style></head><body>${sheets.map((s) => `<div class="sheet">${s}</div>`).join('\n')}</body></html>`;
writeFileSync(`${dir}/drawing.html`, page);
const browser = await chromium.launch();
const tab = await browser.newPage();
await tab.goto(`file://${process.cwd()}/${dir}/drawing.html`);
await tab.evaluate(() => document.fonts.ready);
const fonts = await tab.evaluate(() => [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family));
if (!fonts.some((f) => f.includes('Atkinson'))) {
  console.error('drawing: the sheets\' font did not load');
  process.exit(2);
}
await tab.pdf({ path: `${dir}/enclosure-drawing.pdf`, width: '420mm', height: '297mm', printBackground: true });
await browser.close();
console.log(`drawing: ${dir}/enclosure-drawing.pdf, 2 sheets, A3`);
