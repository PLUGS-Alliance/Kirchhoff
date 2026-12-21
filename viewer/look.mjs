// Opens the viewer in a browser and goes through it as a reader does: by touch at 390x844, and with a mouse at 1280x800.
//
//     PLAYWRIGHT=/path/to/node_modules/playwright [CHROME=/path/to/chrome] node viewer/look.mjs OUT.html PICTURES_DIR
//
// It fails on an error in the console, on a request to the network, on a page that scrolls sideways, on a button that is too
// small for a thumb, and where a tap does not choose what stands under it. It needs Playwright, and installs nothing.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [file, dir = "pictures"] = process.argv.slice(2);
let chromium;
try {
  ({ chromium } = createRequire(import.meta.url)(process.env.PLAYWRIGHT || "playwright"));
} catch {
  console.log("not run: Playwright isn't here. Set PLAYWRIGHT to its folder.");
  process.exit(2);
}
mkdirSync(dir, { recursive: true });
const page_ = pathToFileURL(resolve(file)).href, faults = [];
let held = 0;
const hold = (ok, text) => { if (ok) held++; else { faults.push(text); console.log("FAULT " + text); } };
const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });

async function open(hash, { wide = false, theme = "light" } = {}) {
  const context = await browser.newContext(wide ? { viewport: { width: 1280, height: 800 }, colorScheme: theme }
    : { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true, colorScheme: theme });
  const page = await context.newPage(), name = `${wide ? "wide" : "phone"}-${theme}-${hash || "start"}`;
  page.on("console", m => { if (m.type() === "error" || m.type() === "warning" && !/GPU stall|GL Driver/.test(m.text())) hold(false, `${name}: the console says ${m.text()}`); });
  page.on("pageerror", e => hold(false, `${name}: ${e.message}`));
  page.on("request", r => { if (!/^(file|data|blob):/.test(r.url())) hold(false, `${name}: it asks the network for ${r.url()}`); });
  await page.goto(page_ + (hash ? "#" + hash : ""));
  await page.waitForTimeout(700);
  const close = async () => {
    hold(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.body.scrollWidth <= innerWidth), `${name}: the page scrolls sideways`);
    await context.close();
  };
  return { page, name, close, picture: async more => { await page.screenshot({ path: `${dir}/${name}${more ? "-" + more : ""}.png` }); } };
}
const chosen = page => page.evaluate(() => { const s = viewer.state.sel; return s ? `${s.t}:${s.t === "part" ? viewer.M.parts[s.i].ref : viewer.M.nets[s.i].name}` : "nothing"; });
const rest = async page => { await page.waitForTimeout(80); await page.waitForFunction(() => viewer.still(), null, { timeout: 20000 }); await page.waitForTimeout(60); };
// Whether a thing can be seen: on the canvas, and not under the panel.
const seen = (page, t, name) => page.evaluate(([t, name]) => { const [x, y] = viewer.at(t, name), c = document.querySelector(".view:not([hidden]) canvas"), s = document.getElementById("sheet"); return x > 0 && x < c.clientWidth && y > 0 && y < c.clientHeight - (s.hidden || innerWidth >= 900 ? 0 : s.offsetHeight); }, [t, name]);
const spot = async (page, t, name) => {
  const p = await page.evaluate(([t, name]) => { const p = viewer.at(t, name), c = document.querySelector(".view:not([hidden]) canvas").getBoundingClientRect(); return p && [p[0] + c.left, p[1] + c.top]; }, [t, name]);
  return p;
};

// What there is to choose: this device's own parts, so that another device can be looked at too.
const first = await open("");
const model = await first.page.evaluate(() => ({
  placed: viewer.M.parts.filter(p => p.place).map(p => [p.ref, p.land, p.sym]), parts: viewer.M.parts.map(p => p.ref),
  pages: document.getElementById("score-pages") ? [...document.getElementById("score-pages").children].map(b => "scores-" + b.dataset.page) : [],
  nets: viewer.M.nets.map(n => n.name), hot: viewer.M.findings.flatMap(f => f.on).filter(o => o.startsWith("part:")).map(o => o.slice(5)), board: !!viewer.M.board,
}));
await first.close();
const refs = model.placed.map(p => p[0]), pick = (want, from) => from.includes(want) ? want : from[0];
const part = pick("D1", refs.length ? refs : model.parts), other = pick("Q1", refs.length ? refs : model.parts), net = pick("LINK", model.nets);
const small = (model.placed.find(p => p[1] === "0603" && p[2] === "resistor") || model.placed[0] || [])[0];

// Every view, with nothing chosen, with a part and with a net, in both themes and at both sizes.
for (const wide of [false, true]) for (const theme of ["light", "dark"]) for (const view of ["board", "schematic", "stations", ...model.pages, "3d"]) {
  for (const more of view === "stations" || view.startsWith("scores") ? [""] : ["", `-part-${part}`, `-net-${net}`]) {
    const p = await open(view + more, { wide, theme });
    if (more && (view === "schematic" || refs.includes(part))) hold(await seen(p.page, ...(more.includes("part") ? ["part", part] : view === "3d" ? ["part", part] : ["net", net])) || view === "3d", `${p.name}: what is chosen is not in sight`);
    if (more) hold(await chosen(p.page) === (more.includes("part") ? "part:" + part : "net:" + net), `${p.name}: the address doesn't choose what it names`);
    await p.picture();
    await p.close();
  }
}

// Buttons are large enough for a thumb.
for (const view of ["board", "schematic", "stations", ...model.pages, "3d", `board-part-${part}`, `schematic-net-${net}`]) {
  const p = await open(view);
  if (view.startsWith("scores")) { await p.page.evaluate(() => document.querySelectorAll("#score-page details").forEach(d => { d.open = true; })); await p.picture("open"); }
  const low = await p.page.evaluate(() => [...document.querySelectorAll("button, summary, input, a.tag")].filter(b => b.offsetParent && !b.closest(".unseen")).map(b => {
    const r = b.getBoundingClientRect(), a = getComputedStyle(b, "::after"), grow = a.position === "absolute" && a.content !== "none" ? 12 : 0;
    return [b.textContent.trim().slice(0, 20) || b.id || b.className, Math.round(r.width), Math.round(r.height + grow)];
  }).filter(b => b[1] < 44 || b[2] < 44 && b[0] !== "grip"));
  hold(!low.length, `${p.name}: too small for a thumb: ${JSON.stringify(low)}`);
  const tiny = await p.page.evaluate(() => [...document.querySelectorAll("body *")].filter(e => e.offsetParent && [...e.childNodes].some(n => n.nodeType === 3 && n.data.trim()) && parseFloat(getComputedStyle(e).fontSize) < 13).map(e => e.textContent.slice(0, 30)));
  hold(!tiny.length, `${p.name}: text under 13 px: ${JSON.stringify(tiny)}`);
  await p.close();
}

// Taps on the board, from the first look at it: no zooming first.
if (model.board) {
  for (const ref of [part, other, small]) {
    const p = await open("board"), at = await spot(p.page, "part", ref);
    await p.page.touchscreen.tap(...at); await rest(p.page);
    let got = await chosen(p.page), taps = 1;
    // Where parts stand close together, a second tap on the same spot goes on to the next one.
    while (got !== "part:" + ref && taps < 4) { await p.page.touchscreen.tap(...at); await rest(p.page); got = await chosen(p.page); taps++; }
    hold(got === "part:" + ref, `a tap on ${ref} on the whole board chose ${got}`);
    hold(await seen(p.page, "part", ref), `${ref} is not in sight after a tap on it`);
    console.log(`  ${ref} on the whole board: ${taps} tap${taps > 1 ? "s" : ""}`);
    await p.picture("tap-" + ref); await p.close();
  }
  // The same small part after a pinch, and then its first net from the panel.
  const p = await open("board"), client = await p.page.context().newCDPSession(p.page), at = await spot(p.page, "part", small);
  const touch = (type, pts) => client.send("Input.dispatchTouchEvent", { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const scale = () => p.page.evaluate(() => { const a = viewer.at("part", viewer.M.parts.find(p => p.place).ref), b = viewer.at("part", viewer.M.parts.filter(p => p.place).at(-1).ref); return Math.hypot(a[0] - b[0], a[1] - b[1]); });
  const before = await scale();
  await touch("touchStart", [[at[0] - 20, at[1]], [at[0] + 20, at[1]]]);
  for (let i = 1; i <= 10; i++) await touch("touchMove", [[at[0] - 20 - i * 9, at[1]], [at[0] + 20 + i * 9, at[1]]]);
  await touch("touchEnd", []);
  await p.page.waitForTimeout(200);
  hold(await scale() > before * 2.5, "a pinch doesn't zoom the board");
  hold(await chosen(p.page) === "nothing", "a pinch chose something");
  await p.page.touchscreen.tap(...await spot(p.page, "part", small)); await rest(p.page);
  hold(await chosen(p.page) === "part:" + small, `after a pinch, a tap on ${small} chose ${await chosen(p.page)}`);
  await p.picture("pinch");
  await p.page.locator(".pins .tag").first().tap(); await rest(p.page);
  hold((await chosen(p.page)).startsWith("net:"), "a tap on a net's button in the panel doesn't choose the net");
  await p.close();

  // Layers, the back, and the heat.
  const q = await open("board");
  for (const b of await q.page.locator("#layers button").all()) { await b.tap(); await q.page.waitForTimeout(60); await b.tap(); }
  await q.page.locator("[data-layer=heat]").tap(); await q.page.waitForTimeout(200); await q.picture("heat");
  await q.page.locator("[data-layer=heat]").tap(); await q.page.locator("#flip").tap(); await q.page.waitForTimeout(200); await q.picture("back");
  await q.page.locator("#turn").tap(); await q.page.waitForTimeout(200); await q.picture("turned");
  await q.close();

  // How long the page works on one picture. A screen leaves it 16 ms.
  for (const view of ["board", "schematic"]) {
    const r = await open(view), ms = await r.page.evaluate(() => viewer.time(60));
    console.log(`  one picture of the ${view} takes the page ${ms.toFixed(1)} ms`);
    hold(ms < 16, `one picture of the ${view} takes ${ms.toFixed(1)} ms`);
    await r.close();
  }
}

// The schematic: a tap on a part and on a net's name, and the steps along the net.
{
  const p = await open(`schematic-net-${net}`);
  await p.page.touchscreen.tap(...await spot(p.page, "net", net)); await rest(p.page);
  const steps = p.page.locator(".walk span");
  if (await steps.count()) {
    const a = await steps.textContent();
    await p.page.locator("[aria-label='Next place on this net']").tap(); await rest(p.page);
    const b = await steps.textContent();
    hold(await seen(p.page, "net", net), `the next place of ${net} is not in sight`);
    hold(a !== b && /^Place 2 of/.test(a) && /^Place 3 of|^Place 1 of/.test(b), `the steps along ${net} read '${a}', then '${b}'`);
    await p.picture("next");
  }
  await p.close();
  const q = await open(`schematic-part-${part}`);
  await q.page.locator(".shut").tap(); hold(await chosen(q.page) === "nothing", "the panel's close button keeps the choice"); await q.page.waitForTimeout(200);
  await q.page.touchscreen.tap(...await spot(q.page, "part", part)); await rest(q.page);
  hold(await chosen(q.page) === "part:" + part, `a tap on ${part} on the schematic chose ${await chosen(q.page)}`);
  // The choice goes along to the other views.
  for (const view of ["board", "3d", "schematic"]) { await q.page.locator(`[data-view='${view}']`).tap(); await rest(q.page); hold(await chosen(q.page) === "part:" + part, `the choice is lost on the way to ${view}`); }
  await q.page.locator("#grip").tap(); await rest(q.page); await q.picture("panel");
  await q.close();
}

// 3D: a tap on a part, and a turn with one finger.
if (model.board) {
  const p = await open("3d"), big = model.placed.map(q => q[0]).find(r => r === "T1") || other;
  await p.page.touchscreen.tap(...(await spot(p.page, "part", big)).slice(0, 2)); await rest(p.page);
  hold(await chosen(p.page) === "part:" + big, `a tap on ${big} in 3D chose ${await chosen(p.page)}`);
  await p.picture("tap");
  await p.page.locator("#under").tap(); await rest(p.page); await p.picture("under");
  await p.close();
}

// The stations: a row leads to its part, and the search finds one.
{
  const p = await open("stations");
  const row = p.page.locator("#closest button.fig").first();
  if (await row.count()) { const name = await row.locator("b").textContent(); await row.tap(); await rest(p.page); hold((await chosen(p.page)).endsWith(":" + name), `the row of ${name} chose ${await chosen(p.page)}`); }
  await p.page.locator("[data-view=stations]").tap();
  await p.page.evaluate(() => document.getElementById("v-stations").scrollTo(0, 1500)); await p.page.waitForTimeout(200); await p.picture("cards");
  await p.page.evaluate(() => document.getElementById("v-stations").scrollTo(0, 1e6)); await p.page.waitForTimeout(200); await p.picture("foot");
  await p.page.locator("#open-find").tap(); await p.page.keyboard.type("10 k"); await p.page.waitForTimeout(200); await p.picture("search");
  await p.page.locator("#q").fill(net); await p.page.keyboard.press("Enter"); await rest(p.page);
  hold(await chosen(p.page) === "net:" + net, `the search for ${net} chose ${await chosen(p.page)}`);
  await p.close();
}

// With a mouse: the short label.
if (model.board) {
  const p = await open("board", { wide: true });
  await p.page.mouse.move(...await spot(p.page, "part", other)); await p.page.waitForTimeout(200);
  hold((await p.page.locator("#hover").textContent()).startsWith(other), `the label over ${other} reads '${await p.page.locator("#hover").textContent()}'`);
  await p.picture("hover"); await p.close();
}
await browser.close();
console.log(faults.length ? `FAIL: ${faults.length} faults, ${held} checks hold` : `PASS: ${held} checks hold. The pictures are in ${dir}`);
process.exit(faults.length ? 1 : 0);
