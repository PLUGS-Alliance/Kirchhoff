{
"use strict";
const M = JSON.parse(document.getElementById("model").textContent);
const $ = id => document.getElementById(id);
const calm = matchMedia("(prefers-reduced-motion:reduce)");
const large = matchMedia("(min-width:900px)");
const parts = M.parts, nets = M.nets, board = M.board;
const partAt = new Map(parts.map((p, i) => [p.ref, i])), netAt = new Map(nets.map((n, i) => [n.name, i]));

// ---- what joins what ----
nets.forEach(n => { n.ends = []; n.places = []; });
parts.forEach((p, i) => p.pins.forEach((pin, k) => {
  pin.n = pin.net ? netAt.get(pin.net) : -1;
  if (pin.n >= 0) nets[pin.n].ends.push([i, k]);
}));
M.sheet.blocks.forEach((b, i) => {
  for (const name of new Set([...b.wires, ...b.tags].map(w => w.net))) nets[netAt.get(name)].places.push(i);
});
parts.forEach(p => { p.block = M.sheet.blocks.findIndex(b => b.symbols.some(s => s.ref === p.ref)); });

// ---- the stations' figures, by the part or net that they are about ----
const stationName = r => r.charAt(0).toUpperCase() + r.slice(1).replace(/-/g, " ");
const kindOf = r => (M.kinds || {})[r] === "design check" || (M.kinds || {})[r.split("-")[0]] === "design check" ? "check" : "station";
const about = (t, name) => M.findings.filter(f => f.on.includes(t + ":" + name));
parts.forEach(p => { p.figures = about("part", p.ref); p.heat = p.figures.find(f => f.unit === "°C" && f.limit !== null); });
nets.forEach(n => { n.figures = about("net", n.name); });
const target = f => {
  for (const on of f.on) {
    const [t, name] = [on.slice(0, on.indexOf(":")), on.slice(on.indexOf(":") + 1)];
    if (t === "part" && partAt.has(name)) return { t, i: partAt.get(name) };
    if (t === "net" && netAt.has(name)) return { t, i: netAt.get(name) };
  }
  return null;
};

// ---- small helpers ----
// A figure and its unit stay on one line.
const tie = t => t.replace(/(\d) (?=(?:°C|V|A|W|Wh|mm|ms|s|μs|[kM]?Hz|%|[kMmμ]?Ω|[npμ]F|[mμ]?H)(?![\w]))/g, "$1\u00a0");
function el(tag, attrs, ...inside) {
  const e = document.createElement(tag);
  for (const k in attrs || {}) {
    if (k === "on") e.addEventListener("click", attrs[k]);
    else if (attrs[k] !== undefined && attrs[k] !== false) e.setAttribute(k, attrs[k]);
  }
  for (const x of inside.flat(9)) if (x !== null && x !== undefined && x !== false && x !== "") e.append(typeof x === "string" ? tie(x) : x);
  return e;
}
const ICON = { pass: "M4 12.5l5 5L20 6.5", fail: "M5 5l14 14M19 5L5 19", none: "M6 12h12", shut: "M6 6l12 12M18 6L6 18", prev: "M15 5l-7 7 7 7", next: "M9 5l7 7-7 7" };
function icon(name) {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"), p = document.createElementNS(s.namespaceURI, "path");
  s.setAttribute("viewBox", "0 0 24 24"); s.setAttribute("aria-hidden", "true"); p.setAttribute("d", ICON[name]); s.append(p);
  return s;
}
const num = v => Number(v).toLocaleString("en", { maximumFractionDigits: Math.abs(v) >= 100 ? 1 : Math.abs(v) >= 1 ? 3 : 6 });
const withUnit = (v, u) => num(v) + (u ? "\u00a0" + u : "");
const said = f => f.limit === null ? withUnit(f.value, f.unit)
  : f.sense === "at least" ? `${withUnit(f.value, f.unit)}, at least ${num(f.limit)}` : `${num(f.value)} of ${withUnit(f.limit, f.unit)}`;
const percent = s => (s > 1 ? (s * 100).toFixed(0) : s === 1 ? "100" : (Math.floor(s * 1000) / 10).toFixed(1)) + "\u00a0%";
const several = (n, one, many) => `${num(n)} ${n === 1 ? one : many || one + "s"}`;

// ---- colours ----
const ink = {};
function colours() {
  const s = getComputedStyle(document.documentElement);
  for (const k of ["surface-100", "surface-200", "ink", "ink-muted", "brand", "link", "glow", "glow-soft", "line", "front-plate", "front-track", "back-plate",
    "back-track", "front-lit", "back-lit", "pad", "hole", "mask", "core"]) ink[k] = s.getPropertyValue("--" + k).trim();
  ink.dark = s.colorScheme.includes("dark");
  // From a pale wash to deep ember, so that the order can be read without knowing the colours.
  ink.heat = ink.dark ? ["#4a382b", "#c07a48", "#ffd9b8"] : ["#fbe3cf", "#ee9a62", "#a32a14"];
  ink.heat.forEach((c, i) => document.documentElement.style.setProperty("--heat-" + i, c));
}
const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
const mix = (a, b, t) => { const p = rgb(a), q = rgb(b); return "#" + p.map((v, i) => Math.round(v + (q[i] - v) * t).toString(16).padStart(2, "0")).join(""); };
const heatColour = share => { const t = Math.max(0, Math.min(1, (share - .6) / .4)) * 2; return t < 1 ? mix(ink.heat[0], ink.heat[1], t) : mix(ink.heat[1], ink.heat[2], t - 1); };
// Black or white, whichever reads better on a colour. One of the two is always above 4.5 to 1.
const bright = h => { const [r, g, b] = rgb(h).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
const over = h => bright(h) > .179 ? "#000000" : "#ffffff";
const FONT = '"Atkinson Hyperlegible Next","Atkinson Hyperlegible",system-ui,sans-serif';

// ---- what is chosen ----
const state = { view: "board", sel: null, place: 0, flip: false, turn: 0, again: null };
const same = (a, b) => a && b && a.t === b.t && a.i === b.i;
const nameOf = s => s.t === "part" ? parts[s.i].ref : nets[s.i].name;
// The nets that go with a choice. A part's large grounds stay out, as they would light half of the board.
function lit() {
  if (!state.sel) return new Set();
  if (state.sel.t === "net") return new Set([state.sel.i]);
  const all = parts[state.sel.i].pins.map(p => p.n).filter(n => n >= 0), few = all.filter(n => nets[n].ends.length <= 16);
  return new Set(few.length ? few : all);
}
let litNow = lit();

// ---- a drawing that can be dragged and pinched ----
class Pane {
  constructor(canvas, spec) {
    Object.assign(this, { canvas, x: 0, y: 0, s: 1, wide: 0, high: 0, dirty: false, ready: false, fingers: new Map() }, spec);
    this.ctx = canvas.getContext("2d");
    const size = new ResizeObserver(() => this.resize());
    size.observe(canvas);
    canvas.addEventListener("pointerdown", e => this.down(e));
    canvas.addEventListener("pointermove", e => this.move(e));
    for (const n of ["pointerup", "pointercancel"]) canvas.addEventListener(n, e => this.up(e));
    canvas.addEventListener("pointerleave", () => hover(null));
    canvas.addEventListener("wheel", e => { e.preventDefault(); this.stop(); this.zoom(Math.exp(-e.deltaY * (e.ctrlKey ? .01 : .0016)), e.offsetX, e.offsetY); }, { passive: false });
    canvas.addEventListener("keydown", e => this.key(e));
  }
  resize() {
    const w = this.canvas.clientWidth, h = this.canvas.clientHeight;
    if (!w || !h) return;
    const old = [this.wide, this.high], d = Math.min(devicePixelRatio || 1, 2.5);
    this.wide = w; this.high = h; this.d = d;
    this.canvas.width = Math.round(w * d); this.canvas.height = Math.round(h * d);
    const first = !this.ready;
    if (first || old[0] !== w && !state.sel) { this.ready = true; this.fit(true); }
    if (state.sel && this.late) { this.late = false; this.show(state.sel, true); }
    // When only the height changes, as when a bar comes or goes, the drawing keeps its place under the finger.
    else if (old[0] === w && old[1] !== h) { const o = this.o || [1, 0, 0, 1], d = (h - old[1]) / 2 / this.s; this.x += o[2] * d; this.y += o[3] * d; }
    this.paint();
  }
  low() { return large.matches || $("sheet").hidden ? 0 : Math.min($("sheet").offsetHeight, this.high * .7); }
  // From the drawing to the screen and back. `o` turns and mirrors.
  to(x, y) { const o = this.o || [1, 0, 0, 1]; x -= this.x; y -= this.y; return [(o[0] * x + o[1] * y) * this.s + this.wide / 2, (o[2] * x + o[3] * y) * this.s + this.high / 2]; }
  from(px, py) { const o = this.o || [1, 0, 0, 1]; px = (px - this.wide / 2) / this.s; py = (py - this.high / 2) / this.s; return [o[0] * px + o[2] * py + this.x, o[1] * px + o[3] * py + this.y]; }
  world() { const o = this.o || [1, 0, 0, 1], k = this.s * this.d; this.ctx.setTransform(o[0] * k, o[2] * k, o[1] * k, o[3] * k, (this.wide / 2 - (o[0] * this.x + o[1] * this.y) * this.s) * this.d, (this.high / 2 - (o[2] * this.x + o[3] * this.y) * this.s) * this.d); }
  screen() { this.ctx.setTransform(this.d, 0, 0, this.d, 0, 0); }
  paint() { if (this.dirty || !this.wide) return; this.dirty = true; requestAnimationFrame(() => { this.dirty = false; if (this.canvas.clientWidth) this.draw(this.ctx); }); }
  hold() {
    const b = this.bounds();
    this.s = Math.max(this.least(), Math.min(this.most, this.s));
    this.x = Math.max(b[0], Math.min(b[2], this.x)); this.y = Math.max(b[1], Math.min(b[3], this.y));
  }
  zoom(k, px, py) { const a = this.from(px, py); this.s *= k; this.hold(); const b = this.from(px, py); this.x += a[0] - b[0]; this.y += a[1] - b[1]; this.hold(); this.paint(); }
  // Shows a box of the drawing above the panel at the foot of the screen.
  frame(box, jump, most = this.most, pad = 28, top = 0) {
    const o = this.o || [1, 0, 0, 1], low = this.low(), w = this.wide - 2 * pad, h = this.high - low - top - 2 * pad;
    const bw = Math.max(box[2] - box[0], .01), bh = Math.max(box[3] - box[1], .01), side = o[0] === 0;
    const s = Math.max(this.least(), Math.min(most, w / (side ? bh : bw), Math.max(h, 60) / (side ? bw : bh)));
    const dy = (low - top) / 2 / s;
    this.go((box[0] + box[2]) / 2 + o[2] * dy, (box[1] + box[3]) / 2 + o[3] * dy, s, jump);
  }
  go(x, y, s, jump) {
    this.stop();
    if (jump || calm.matches) { Object.assign(this, { x, y, s }); this.hold(); this.paint(); return; }
    const a = [this.x, this.y, Math.log(this.s)], z = [x, y, Math.log(s)], start = performance.now(), run = this.run = {};
    const step = now => {
      if (this.run !== run) return;
      const t = Math.min(1, (now - start) / 420), k = 1 - (1 - t) ** 3;
      this.s = Math.exp(a[2] + (z[2] - a[2]) * k);
      // The place follows the scale, so that the target doesn't swing past.
      const m = Math.abs(z[2] - a[2]) < 1e-4 ? k : (1 - Math.exp(a[2] - Math.log(this.s))) / (1 - Math.exp(a[2] - z[2]));
      this.x = a[0] + (z[0] - a[0]) * m; this.y = a[1] + (z[1] - a[1]) * m;
      this.hold(); this.paint();
      if (t < 1) requestAnimationFrame(step); else this.run = null;
    };
    requestAnimationFrame(step);
  }
  stop() { this.run = null; }
  down(e) {
    this.stop(); this.canvas.setPointerCapture(e.pointerId);
    this.fingers.set(e.pointerId, [e.offsetX, e.offsetY]);
    if (this.fingers.size === 1) this.tap = { x: e.offsetX, y: e.offsetY, at: e.timeStamp, moved: false };
    else if (this.tap) this.tap.moved = true;
  }
  move(e) {
    const was = this.fingers.get(e.pointerId);
    if (!was) { if (e.pointerType === "mouse") this.over(e); return; }
    const now = [e.offsetX, e.offsetY];
    if (this.fingers.size === 1) {
      if (!this.tap.moved && Math.hypot(now[0] - this.tap.x, now[1] - this.tap.y) < (e.pointerType === "mouse" ? 4 : 9)) return;
      this.tap.moved = true; this.canvas.classList.add("held"); hover(null);
      this.drag(now[0] - was[0], now[1] - was[1]);
    } else {
      const other = [...this.fingers].find(([id]) => id !== e.pointerId)[1];
      const a = Math.hypot(was[0] - other[0], was[1] - other[1]), b = Math.hypot(now[0] - other[0], now[1] - other[1]);
      this.drag((now[0] - was[0]) / 2, (now[1] - was[1]) / 2);
      if (a > 8) this.zoom(b / a, (now[0] + other[0]) / 2, (now[1] + other[1]) / 2);
    }
    this.fingers.set(e.pointerId, now);
  }
  drag(dx, dy) { const a = this.from(0, 0), b = this.from(dx, dy); this.x -= b[0] - a[0]; this.y -= b[1] - a[1]; this.hold(); this.paint(); }
  up(e) {
    if (!this.fingers.delete(e.pointerId)) return;
    this.canvas.classList.remove("held");
    if (e.type === "pointerup" && !this.fingers.size && this.tap && !this.tap.moved) this.pick(e.offsetX, e.offsetY, e.pointerType === "mouse" ? 5 : 22);
  }
  // A second tap on the same spot goes to the next thing there.
  pick(px, py, reach) {
    const found = this.hits(px, py, reach), old = this.last;
    if (!found.length) { this.last = null; if (!state.sel && this.bare) this.bare(px, py); choose(null); return; }
    let k = 0;
    if (old && Math.hypot(px - old.px, py - old.py) < 16 && state.sel) {
      const at = found.findIndex(h => same(h, state.sel));
      if (at >= 0) k = (at + 1) % found.length;
    }
    this.last = { px, py };
    state.again = found.length > 1 ? found[(k + 1) % found.length] : null;
    choose(found[k], { from: this });
  }
  over(e) {
    const h = this.hits(e.offsetX, e.offsetY, 4)[0];
    this.canvas.classList.toggle("at", !!h);
    hover(h, e.offsetX, e.offsetY + this.canvas.parentElement.offsetTop);
  }
  key(e) {
    const step = { ArrowLeft: [60, 0], ArrowRight: [-60, 0], ArrowUp: [0, 60], ArrowDown: [0, -60] }[e.key];
    if (step) this.drag(...step);
    else if (e.key === "+" || e.key === "=") this.zoom(1.3, this.wide / 2, this.high / 2);
    else if (e.key === "-") this.zoom(1 / 1.3, this.wide / 2, this.high / 2);
    else if (e.key === "0") this.fit();
    else return;
    e.preventDefault();
  }
}
function brief(s) {
  if (s.t === "net") return `${nets[s.i].name}, ${nets[s.i].word.toLowerCase()}`;
  const p = parts[s.i], f = p.figures[0];
  return `${p.ref}, ${p.value || p.what.toLowerCase()}${f && f.limit !== null ? ", " + said(f) : ""}`;
}
function hover(h, x, y) {
  const e = $("hover");
  e.hidden = !h;
  if (!h) return;
  e.textContent = brief(h);
  e.style.left = Math.max(4, Math.min(x + 14, e.parentElement.clientWidth - e.offsetWidth - (large.matches ? 410 : 6))) + "px";
  e.style.top = (y > 60 ? y - 38 : y + 20) + "px";
}
function words(c, text, x, y, size, colour, anchor = "center", weight = 600, most) {
  c.font = `${weight} ${size}px ${FONT}`; c.textAlign = anchor; c.textBaseline = "alphabetic"; c.fillStyle = colour;
  c.fillText(text, x, y + size * .345, most);
}
function rounded(c, x, y, w, h, r) { c.beginPath(); if (c.roundRect) c.roundRect(x, y, w, h, r); else c.rect(x, y, w, h); }

// ---- the board ----
const LAYERS = [
  ["outline", "Outline"], ["front-plate", "Front plates"], ["front-track", "Front tracks"], ["back-plate", "Back plates"], ["back-track", "Back tracks"],
  ["via", "Vias and holes"], ["pad", "Pads"], ["silk", "Names and outlines"], ["heat", "Heat"],
];
const on = Object.fromEntries(LAYERS.map(([k]) => [k, k !== "heat"]));
const copper = {};
function paths(keep) {
  // The copper of some nets, or of all, as a few large paths. One path for each width keeps every frame quick.
  const out = { plates: [new Path2D(), new Path2D()], tracks: [new Map(), new Map()], vias: new Path2D(), drills: new Path2D(), pads: new Path2D(), through: new Path2D(), holes: new Path2D() };
  for (const [n, back, x0, y0, x1, y1] of board.plates) if (!keep || keep.has(n)) out.plates[back].rect(x0, y0, x1 - x0, y1 - y0);
  for (const [n, back, x0, y0, x1, y1, w] of board.tracks) if (!keep || keep.has(n)) {
    const m = out.tracks[back];
    if (!m.has(w)) m.set(w, new Path2D());
    m.get(w).moveTo(x0, y0); m.get(w).lineTo(x1, y1);
  }
  const ring = (p, x, y, r) => { p.moveTo(x + r, y); p.arc(x, y, r, 0, 7); };
  for (const [n, x, y, size, drill] of board.vias) if (!keep || keep.has(n)) { ring(out.vias, x, y, size / 2); ring(out.drills, x, y, drill / 2); }
  for (const p of parts) for (const [k, x, y, w, h, hole, round] of p.pads || []) {
    if (keep && !(k >= 0 && keep.has(p.pins[k].n))) continue;
    const path = hole ? out.through : out.pads;
    if (round) ring(path, x, y, w / 2); else path.rect(x - w / 2, y - h / 2, w, h);
    if (hole) ring(out.holes, x, y, hole / 2);
  }
  return out;
}
const litPad = () => mix(ink["front-lit"], ink.ink, ink.dark ? .55 : .5);
const boxOf = list => list.reduce((a, b) => [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])], [1e9, 1e9, -1e9, -1e9]);
function netBox(i) {
  const out = [];
  for (const q of board.plates) if (q[0] === i) out.push(q.slice(2));
  for (const q of board.tracks) if (q[0] === i) out.push([Math.min(q[2], q[4]), Math.min(q[3], q[5]), Math.max(q[2], q[4]), Math.max(q[3], q[5])]);
  for (const [p, k] of nets[i].ends) for (const q of parts[p].pads || []) if (q[0] === k) out.push([q[1], q[2], q[1], q[2]]);
  return out.length ? boxOf(out) : null;
}

// Draws the copper in the order in which it is seen. Used by the board and, as a picture, by the 3D view.
function drawCopper(c, set, back, look) {
  for (const side of back ? [0, 1] : [1, 0]) {
    const name = side ? "back" : "front", far = side !== (back ? 1 : 0);
    c.globalAlpha = look.alpha * (far ? look.far : 1);
    if (on[name + "-plate"] || look.all) { c.fillStyle = look.lit ? ink[name + "-lit"] : look.plate ? look.plate : ink[name + "-plate"]; c.fill(set.plates[side]); }
    if (on[name + "-track"] || look.all) {
      c.strokeStyle = look.lit ? ink[name + "-lit"] : look.track ? look.track : ink[name + "-track"]; c.lineCap = "round";
      for (const [w, path] of set.tracks[side]) { c.lineWidth = Math.max(w, look.thin || 0); c.stroke(path); }
    }
  }
  c.globalAlpha = look.alpha;
}

const paneBoard = board && new Pane($("c-board"), {
  most: 90,
  bounds: () => [0, 0, board.w, board.h],
  least() { return Math.min(this.wide, this.high) / Math.max(board.w, board.h) * .6; },
  face() {
    const t = state.turn * Math.PI / 2, c = Math.round(Math.cos(t)), s = Math.round(Math.sin(t)), f = state.flip ? -1 : 1;
    this.o = [c * f, -s * f, s, c];
  },
  // The board turns over in its own place, beside the buttons.
  mirror() { const p = [this.wide / 2 - 29, this.high / 2], a = this.from(...p); this.face(); const b = this.from(...p); this.x += a[0] - b[0]; this.y += a[1] - b[1]; this.paint(); },
  fit(jump) {
    if (jump && !this.set) state.turn = this.high > this.wide * 1.1 ? 1 : 0;     // the long side of the board along the long side of the screen
    this.face();
    // The buttons stand in a column at the right, and the board beside them.
    const o = this.o, side = o[0] === 0, w = this.wide - 78, h = this.high - this.low() - 24, s = Math.min(w / (side ? board.h : board.w), h / (side ? board.w : board.h));
    const dx = 29 / s, dy = this.low() / 2 / s;
    this.go(board.w / 2 + o[0] * dx + o[2] * dy, board.h / 2 + o[1] * dx + o[3] * dy, s, jump);
  },
  show(sel, jump) {
    const box = sel.t === "part" ? parts[sel.i].place && parts[sel.i].place.box : netBox(sel.i);
    if (box) this.frame(box, jump, sel.t === "part" ? Math.min(16, 120 / Math.min(box[2] - box[0], box[3] - box[1])) : 14, 46);
  },
  draw(c) {
    const s = this.s, px = 1 / s, sel = state.sel, dim = !!sel, hot = on.heat;
    this.screen(); c.globalAlpha = 1; c.fillStyle = ink["surface-100"]; c.fillRect(0, 0, this.wide, this.high);
    this.world();
    if (on.outline) { c.fillStyle = ink["surface-200"]; c.fillRect(0, 0, board.w, board.h); c.strokeStyle = ink.ink; c.lineWidth = Math.max(.2, 1.4 * px); c.strokeRect(0, 0, board.w, board.h); }
    copper.all ??= paths();
    const quiet = dim ? (ink.dark ? .34 : .3) : hot ? .45 : 1, set = copper.all;
    drawCopper(c, set, state.flip, { alpha: quiet, far: .8, thin: .7 * px });
    const pads = (set, alpha, colour) => {
      c.globalAlpha = alpha;
      if (on.via) { c.fillStyle = colour || ink.pad; c.fill(set.vias); c.fillStyle = ink.hole; c.fill(set.drills); }
      if (on.pad) {
        c.fillStyle = colour || ink.pad; c.fill(set.through);
        if (!state.flip) c.fill(set.pads); else { c.globalAlpha = alpha * .35; c.fill(set.pads); c.globalAlpha = alpha; }
      }
      if (on.via || on.pad) { c.fillStyle = ink.hole; c.fill(set.holes); }
    };
    pads(set, quiet);
    if (sel) {
      const key = sel.t + sel.i;
      if (copper.key !== key) { copper.key = key; copper.lit = paths(litNow); }
      drawCopper(c, copper.lit, state.flip, { alpha: 1, far: .85, lit: sel.t === "net", thin: 2 * px, all: sel.t === "net" });
      pads(copper.lit, 1, sel.t === "net" ? litPad() : null);
    }
    c.globalAlpha = 1;
    // Outlines of the parts, and the heat.
    const near = new Set(sel && sel.t === "net" ? nets[sel.i].ends.map(e => e[0]) : sel ? [sel.i] : []);
    for (let i = 0; i < parts.length; i++) {
      const p = parts[i];
      if (!p.place) continue;
      const [x0, y0, x1, y1] = p.place.box, mine = near.has(i);
      c.globalAlpha = dim && !mine ? .3 : 1;
      if (hot && p.heat) { c.fillStyle = heatColour(p.heat.share); c.fillRect(x0, y0, x1 - x0, y1 - y0); }
      if (sel && sel.t === "part" && mine) { c.fillStyle = ink.glow; c.globalAlpha = .55; c.fillRect(x0, y0, x1 - x0, y1 - y0); c.globalAlpha = 1; }
      if (on.silk || mine || hot && p.heat) {
        c.strokeStyle = sel && sel.t === "part" && mine ? ink.brand : ink.ink;
        c.lineWidth = sel && sel.t === "part" && mine ? Math.max(.25, 2.6 * px) : Math.max(.08, (mine ? 1.8 : 1) * px);
        c.strokeRect(x0, y0, x1 - x0, y1 - y0);
        if (p.pins.length > 2 && p.pads.length) { const q = p.pads[0]; c.fillStyle = ink.ink; c.beginPath(); c.arc(q[1], q[2], Math.min(.3, Math.min(q[3], q[4]) * .3), 0, 7); if (p.sym === "chip" || p.sym === "connector") c.fill(); }
      }
    }
    c.globalAlpha = 1;
    if (on.silk || sel || hot) this.names(c, near, hot);
  },
  // Writes as many names as fit. Large parts come first, and no name covers another or a small part.
  names(c, near, hot) {
    this.screen();
    const s = this.s, taken = [], sel = state.sel;
    const order = this.order ??= parts.map((p, i) => i).filter(i => parts[i].place).sort((a, b) => {
      const size = i => { const q = parts[i].place.box; return (q[2] - q[0]) * (q[3] - q[1]); };
      return size(b) - size(a);
    });
    const at = order.map(i => {
      const q = parts[i].place.box, a = this.to(q[0], q[1]), b = this.to(q[2], q[3]);
      return [i, Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
    }).filter(q => q[3] > -40 && q[1] < this.wide + 40 && q[4] > -40 && q[2] < this.high + 40);
    const bodies = at.filter(q => (q[3] - q[1]) * (q[4] - q[2]) > 12);
    const clash = (x0, y0, x1, y1, own) => taken.some(t => x0 < t[2] && t[0] < x1 && y0 < t[3] && t[1] < y1) || own !== null && bodies.some(t => t[0] !== own && x0 < t[3] && t[1] < x1 && y0 < t[4] && t[2] < y1);
    const first = at.filter(q => near.has(q[0])), rest = at.filter(q => !near.has(q[0]));
    for (const [i, x0, y0, x1, y1] of [...first, ...rest]) {
      const p = parts[i], mine = near.has(i), w = x1 - x0, h = y1 - y0;
      if (!on.silk && !mine && !(hot && p.heat)) continue;
      const size = Math.max(12, Math.min(20, Math.min(w, h) * .3));
      c.font = `600 ${size}px ${FONT}`;
      const long = c.measureText(p.ref).width, cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, high = size * .95;
      c.globalAlpha = sel && !mine ? .55 : 1;
      const colour = hot && p.heat ? over(heatColour(p.heat.share)) : ink.ink;
      if (long + 6 < w && high + 2 < h) {
        const heat = hot && p.heat && h > size * 2.3 && w > 44;
        if (!clash(cx - long / 2, cy - high / 2, cx + long / 2, cy + high / 2, null)) {
          const ground = hot && p.heat ? null : sel && sel.t === "part" && mine ? null : ink["surface-200"];
          if (ground) { c.globalAlpha *= .86; rounded(c, cx - long / 2 - 3, cy - high / 2 - 1, long + 6, high + 2, 3); c.fillStyle = ground; c.fill(); c.globalAlpha = sel && !mine ? .55 : 1; }
          words(c, p.ref, cx, cy - (heat ? size * .55 : 0), size, colour);
          if (heat) words(c, num(p.heat.value) + "°", cx, cy + size * .62, size * .92, colour, "center", 400);
          taken.push([cx - long / 2, cy - high / 2, cx + long / 2, cy + high / 2]);
        }
        continue;
      }
      if (!mine && Math.max(w, h) < 9) continue;
      for (const [ax, ay] of [[cx, y0 - high / 2 - 3], [cx, y1 + high / 2 + 3], [x1 + long / 2 + 4, cy], [x0 - long / 2 - 4, cy]]) {
        if (clash(ax - long / 2 - 1, ay - high / 2, ax + long / 2 + 1, ay + high / 2, i)) continue;
        c.globalAlpha *= .8; rounded(c, ax - long / 2 - 2, ay - high / 2, long + 4, high, 2); c.fillStyle = ink["surface-200"]; c.fill();
        c.globalAlpha = sel && !mine ? .55 : 1;
        words(c, p.ref, ax, ay, size, ink.ink);
        taken.push([ax - long / 2 - 1, ay - high / 2, ax + long / 2 + 1, ay + high / 2]);
        break;
      }
    }
    // Close up, each pad says its net.
    if (s > 16 && on.pad) for (const [i] of at) for (const q of parts[i].pads) {
      const n = q[0] >= 0 ? parts[i].pins[q[0]].n : -1;
      if (n < 0) continue;
      const [x, y] = this.to(q[1], q[2]), turned = this.o[0] === 0, w = (turned ? q[4] : q[3]) * s, size = Math.min(12, (turned ? q[3] : q[4]) * s * .5);
      c.font = `600 ${size}px ${FONT}`;
      if (size < 8 || c.measureText(nets[n].name).width > w - 3 || q[5]) continue;
      const ground = sel && sel.t === "net" && litNow.has(n) ? litPad() : ink.pad;
      c.globalAlpha = sel && !litNow.has(n) ? .4 : 1;
      words(c, nets[n].name, x, y, size, over(ground));
    }
    c.globalAlpha = 1;
  },
  hits(px, py, reach) {
    const [x, y] = this.from(px, py), s = this.s, out = [];
    const off = (x0, y0, x1, y1) => Math.hypot(Math.max(x0 - x, 0, x - x1), Math.max(y0 - y, 0, y - y1)) * s;
    let inside = false;
    parts.forEach((p, i) => {
      if (!p.place || !(on.silk || on.pad || on.heat)) return;
      let d = off(...p.place.box);
      if (on.pad) for (const q of p.pads) d = Math.min(d, off(q[1] - q[3] / 2, q[2] - q[4] / 2, q[1] + q[3] / 2, q[2] + q[4] / 2));
      if (d > reach) return;
      if (d === 0) inside = true;
      const b = p.place.box;
      out.push({ t: "part", i, cost: d + .35 * Math.min(44, Math.min(b[2] - b[0], b[3] - b[1]) * s) });
    });
    const best = new Map(), see = (n, d, size) => { if (n < 0 || d > reach * .7) return; const cost = d + .35 * Math.min(44, size * s); if (!(best.get(n) <= cost)) best.set(n, cost); };
    for (const [n, back, x0, y0, x1, y1] of board.plates) if (on[back ? "back-plate" : "front-plate"]) see(n, off(x0, y0, x1, y1), Math.min(x1 - x0, y1 - y0));
    for (const [n, back, x0, y0, x1, y1, w] of board.tracks) if (on[back ? "back-track" : "front-track"]) {
      const l = (x1 - x0) ** 2 + (y1 - y0) ** 2, t = l ? Math.max(0, Math.min(1, ((x - x0) * (x1 - x0) + (y - y0) * (y1 - y0)) / l)) : 0;
      see(n, Math.max(0, Math.hypot(x - x0 - t * (x1 - x0), y - y0 - t * (y1 - y0)) - w / 2) * s, w);
    }
    if (on.via) for (const [n, vx, vy, size] of board.vias) see(n, Math.max(0, Math.hypot(x - vx, y - vy) - size / 2) * s, size);
    for (const [i, cost] of best) out.push({ t: "net", i, cost: cost + (inside ? 16 : 5) });
    return out.sort((a, b) => a.cost - b.cost || a.i - b.i).slice(0, 6);
  },
});

// ---- the schematic ----
const blocks = M.sheet.blocks;
blocks.forEach(b => {
  b.lines = new Path2D(); b.solid = new Path2D(); b.boxes = new Path2D();
  const trace = (path, ops) => {
    for (const op of ops) {
      if (op[0] === "r") path.rect(op[1], op[2], op[3] - op[1], op[4] - op[2]);
      else if (op[0] === "c") { path.moveTo(op[1] + op[3], op[2]); path.arc(op[1], op[2], op[3], 0, 7); }
      else { path.moveTo(op[1], op[2]); for (let k = 3; k < op.length; k += 2) path.lineTo(op[k], op[k + 1]); if (op[0] === "f") path.closePath(); }
    }
  };
  for (const s of b.symbols) {
    s.i = partAt.get(s.ref); s.lines = new Path2D(); s.solid = new Path2D();
    trace(s.lines, s.ops.filter(o => o[0] !== "f")); trace(s.solid, s.ops.filter(o => o[0] === "f"));
    for (const [, net, x, y] of s.pins) if (!net) { s.lines.moveTo(x - .35, y - .35); s.lines.lineTo(x + .35, y + .35); s.lines.moveTo(x + .35, y - .35); s.lines.lineTo(x - .35, y + .35); }
    s.chip = s.ops[0][0] === "r" && s.texts.some(t => t[5] === "pin");
    // The whole of the part on the sheet: its body, its pins and its words.
    s.all = boxOf([s.box, ...s.pins.map(p => [p[2], p[3], p[2], p[3]]), ...s.texts.map(t => { const w = t[4].length * t[2] * .56, x = t[3] === "l" ? t[0] : t[3] === "r" ? t[0] - w : t[0] - w / 2; return [x, t[1] - t[2] / 2, x + w, t[1] + t[2] / 2]; })]);
  }
  for (const w of b.wires) {
    w.n = netAt.get(w.net); w.path = new Path2D(); w.spots = new Path2D();
    for (const l of w.lines) { w.path.moveTo(l[0], l[1]); w.path.lineTo(l[2], l[3]); }
    for (const [x, y] of w.dots) { w.spots.moveTo(x + .24, y); w.spots.arc(x, y, .24, 0, 7); }
  }
  for (const t of b.tags) t.n = netAt.get(t.net);
});
const heavy = n => n.amps || ["live", "neutral", "rectified"].includes(n.kind);
const placeBox = (b, i) => {
  const out = [];
  for (const w of b.wires) if (w.n === i) for (const l of w.lines) out.push([Math.min(l[0], l[2]), Math.min(l[1], l[3]), Math.max(l[0], l[2]), Math.max(l[1], l[3])]);
  for (const t of b.tags) if (t.n === i) out.push(t.box);
  return boxOf(out);
};
const column = Math.max(...blocks.map(b => b.w));
const paneSheet = new Pane($("c-schematic"), {
  most: 42,
  // On a wide screen the blocks stand in rows, from the panel at the left to the wall at the right. On a narrow one they
  // stand under one another, so that the energy runs down the page.
  place() {
    const tall = this.wide < 760, gap = 2.4;
    if (this.tall === tall) return;
    this.tall = tall;
    const byId = new Map(blocks.map(b => [b.id, b]));
    let y = 0, right = 0;
    this.order = [];
    if (tall) {
      const first = M.sheet.flow.map(id => byId.get(id)), rest = M.sheet.wide.flat(2).map(id => byId.get(id)).filter(b => !first.includes(b));
      // The second half of the converter belongs right after the first.
      const list = M.sheet.wide.length ? [...M.sheet.wide[0].flat().map(id => byId.get(id)), ...rest.filter(b => !M.sheet.wide[0].flat().includes(b.id))] : blocks;
      for (const b of list) { Object.assign(b, { x: 0, y, full: column }); y += b.h + gap; this.order.push(b); }
      right = column;
    } else for (const row of M.sheet.wide) {
      let x = 0, low = y;
      for (const col of row) {
        const wide = Math.max(...col.map(id => byId.get(id).w));
        let at = y;
        for (const id of col) { const b = byId.get(id); Object.assign(b, { x, y: at, full: wide }); at += b.h + gap; this.order.push(b); }
        low = Math.max(low, at); x += wide + gap + (row === M.sheet.wide[0] ? 1.6 : 0);
      }
      right = Math.max(right, x - gap); y = low;
    }
    for (const b of blocks) b.dx = (b.full - b.w) / 2;
    this.size = [right, y - gap];
  },
  bounds() { this.place(); return [0, 0, ...this.size]; },
  least() { this.place(); return Math.min(this.wide / this.size[0], this.high / this.size[1]) * .8; },
  fit(jump) {
    this.place();
    if (this.tall) { const s = (this.wide - 16) / column; this.go(column / 2, this.high / 2 / s - 4.4, s, jump); }
    else this.frame([0, 0, ...this.size], jump, 42, 12, 30);       // the line of colours stands above
  },
  // A tap on a block's empty ground brings the block up.
  bare(px, py) { const [x, y] = this.from(px, py), i = blocks.findIndex(b => x > b.x && x < b.x + b.full && y > b.y && y < b.y + b.h); if (i >= 0) this.block(i); },
  block(i, jump) { const b = blocks[i]; this.place(); const s = Math.min(22, (this.wide - 16) / b.full, this.tall ? 99 : (this.high - 32) / b.h); this.go(b.x + b.full / 2, b.y + Math.min(b.h / 2, (this.high / 2 - 10) / s), s, jump); },
  show(sel, jump) {
    this.place();
    let b, box;
    if (sel.t === "part") { b = blocks[parts[sel.i].block]; if (!b) return; box = b.symbols.find(s => s.i === sel.i).all; }
    else {
      const places = nets[sel.i].places;
      if (!places.length) return;
      b = blocks[places[state.place % places.length]]; box = placeBox(b, sel.i);
    }
    const least = (this.wide - 16) / b.full, dx = b.x + b.dx;
    const s = Math.min(24, Math.max(this.tall ? least : Math.min(least, 11), Math.min(13, (this.wide - 40) / (box[2] - box[0] + 4))));
    // The view keeps inside the block, so that no part of the screen is empty beside it.
    const half = this.wide / 2 / s, mid = dx + (box[0] + box[2]) / 2;
    this.go(s * b.full <= this.wide ? b.x + b.full / 2 : Math.max(b.x - 1 + half, Math.min(b.x + b.full + 1 - half, mid)), b.y + (box[1] + box[3]) / 2 + this.low() / 2 / s, s, jump);
  },
  draw(c) {
    this.place();
    const s = this.s, sel = state.sel, px = 1 / s;
    this.screen(); c.globalAlpha = 1; c.fillStyle = ink["surface-100"]; c.fillRect(0, 0, this.wide, this.high);
    const [x0, y0] = this.from(0, 0), [x1, y1] = this.from(this.wide, this.high);
    this.flow(c);
    const near = new Set(sel && sel.t === "net" ? nets[sel.i].ends.map(e => e[0]) : sel ? [sel.i] : []);
    const kd = this.d * s, text = s * 1.1 > 4.2;
    const at = b => c.setTransform(kd, 0, 0, kd, ((b.x + b.dx - this.x) * s + this.wide / 2) * this.d, ((b.y - this.y) * s + this.high / 2) * this.d);
    for (const b of blocks) {
      if (b.x > x1 || b.x + b.full < x0 || b.y > y1 || b.y + b.h < y0) continue;
      at(b);
      c.globalAlpha = 1;
      rounded(c, -b.dx, 0, b.full, b.h, 1.2); c.fillStyle = ink["surface-200"]; c.fill(); c.strokeStyle = ink.line; c.lineWidth = Math.max(.1, px); c.stroke();
      // The heading keeps a size that can be read, however far away the sheet is.
      const faint = sel ? .26 : 1;
      const size = Math.max(2.1, Math.min(13.5 * px, b.full / b.name.length * 1.7)), left = 1.6 - b.dx;
      if (size * s >= 5) words(c, b.name, left, 1.6 + Math.max(1.05, size * .5), size, ink.ink, "left", 700, b.full - 3.2);
      c.globalAlpha = sel ? .45 : 1;
      if (s * 1.55 > 7.5) b.says.forEach((l, i) => words(c, l, left, 1.6 + 2.1 + .7 + (i + .5) * 1.55 * 1.4, 1.55, ink["ink-muted"], "left", 400, b.full - 3));
      c.lineCap = "round"; c.lineJoin = "round";
      // A marker's stroke under what is lit, so that its own colour stays.
      if (sel) {
        c.strokeStyle = ink.glow; c.fillStyle = ink.glow; c.globalAlpha = ink.dark ? .5 : .75;
        if (sel.t === "net") {
          c.lineWidth = Math.max(.9, 5 * px);
          for (const w of b.wires) if (w.n === sel.i) c.stroke(w.path);
          for (const t of b.tags) if (t.n === sel.i) { rounded(c, t.box[0] - .35, t.box[1] - .35, t.box[2] - t.box[0] + .7, t.box[3] - t.box[1] + .7, .7); c.fill(); }
        } else for (const y of b.symbols) if (y.i === sel.i) { const q = y.all; rounded(c, q[0] - .5, q[1] - .5, q[2] - q[0] + 1, q[3] - q[1] + 1, .8); c.fill(); }
      }
      for (const w of b.wires) {
        const n = nets[w.n];
        c.globalAlpha = !sel || litNow.has(w.n) ? 1 : faint;
        c.strokeStyle = c.fillStyle = n.mains ? ink.link : ink.ink;
        c.lineWidth = Math.max(heavy(n) ? .26 : .13, (heavy(n) ? 1.6 : .9) * px);
        c.stroke(w.path); c.fill(w.spots);
      }
      for (const y of b.symbols) {
        c.globalAlpha = !sel || near.has(y.i) ? 1 : faint;
        c.strokeStyle = c.fillStyle = ink.ink; c.lineWidth = Math.max(.15, .9 * px);
        if (y.chip) { c.fillStyle = ink["surface-100"]; const q = y.box; c.fillRect(q[0], q[1], q[2] - q[0], q[3] - q[1]); c.fillStyle = ink.ink; }
        c.stroke(y.lines); c.fill(y.solid);
        if (text) for (const t of y.texts) {
          if (t[5] === "pin" && s < 5) continue;
          words(c, t[4], t[0], t[1], t[2], t[5] === "ref" ? ink.ink : ink["ink-muted"], { l: "left", m: "center", r: "right" }[t[3]], t[5] === "ref" ? 700 : 400);
        }
      }
      for (const t of b.tags) {
        const [ax, ay] = t.at, [ux, uy] = t.way, q = t.box, n = nets[t.n], mid = (q[0] + q[2]) / 2, colour = n.mains ? ink.link : ink.ink;
        c.globalAlpha = !sel || litNow.has(t.n) ? 1 : faint;
        c.strokeStyle = c.fillStyle = colour; c.lineWidth = Math.max(.13, .9 * px);
        c.beginPath(); c.moveTo(ax, ay); c.lineTo(ax + ux * .5, ay + uy * .5);
        if (t.ground) {
          c.moveTo(ax, ay + .5); c.lineTo(ax, ay + .7);
          for (const [k, w] of [[0, 1], [1, .62], [2, .24]]) { c.moveTo(ax - w, ay + .7 + k * .32); c.lineTo(ax + w, ay + .7 + k * .32); }
          c.stroke();
          if (text) words(c, t.net, mid, ay + 2.3, 1.1, colour, "center", 600);
        } else {
          c.stroke();
          rounded(c, q[0], q[1], q[2] - q[0], q[3] - q[1], .4);
          c.fillStyle = ink["surface-200"]; c.fill(); c.lineWidth = Math.max(.1, .8 * px); c.stroke();
          if (text) words(c, t.net, mid, (q[1] + q[3]) / 2, 1.1, colour, "center", 600, q[2] - q[0] - .3);
        }
      }
    }
    c.globalAlpha = 1;
  },
  // The energy's way from block to block, as a broad line behind them.
  flow(c) {
    const way = M.sheet.flow.map(id => blocks.find(b => b.id === id));
    if (way.length < 2) return;
    c.setTransform(this.d * this.s, 0, 0, this.d * this.s, (this.wide / 2 - this.x * this.s) * this.d, (this.high / 2 - this.y * this.s) * this.d);
    c.fillStyle = ink.glow;
    const list = this.tall ? this.order.slice(0, M.sheet.wide[0].flat().length) : way;
    for (let k = 1; k < list.length; k++) {
      const a = list[k - 1], b = list[k];
      c.beginPath();
      if (this.tall) { const x = column / 2, y = a.y + a.h + .1, h = b.y - y - .1; c.moveTo(x - 2.6, y); c.lineTo(x + 2.6, y); c.lineTo(x, y + h); }
      else { const x = a.x + a.full + .3, y = 12, w = b.x - x - .3; c.moveTo(x, y - 2.6); c.lineTo(x, y + 2.6); c.lineTo(x + w, y); }
      c.closePath(); c.fill();
    }
  },
  hits(px, py, reach) {
    const [x, y] = this.from(px, py), s = this.s, out = [];
    for (const b of blocks) {
      const u = x - b.x - b.dx, v = y - b.y, pad = reach / s;
      if (u + b.dx < -pad || u > b.full + pad || v < -pad || v > b.h + pad) continue;
      const off = q => Math.hypot(Math.max(q[0] - u, 0, u - q[2]), Math.max(q[1] - v, 0, v - q[3])) * s;
      for (const y of b.symbols) { const d = Math.min(off(y.box), off(y.all) + 3); if (d <= reach) out.push({ t: "part", i: y.i, cost: d + .12 * Math.min(60, Math.min(y.box[2] - y.box[0], y.box[3] - y.box[1]) * s) }); }
      for (const t of b.tags) { const d = off(t.box); if (d <= reach) out.push({ t: "net", i: t.n, cost: d - 1, block: b }); }
      for (const w of b.wires) for (const l of w.lines) { const d = off([Math.min(l[0], l[2]), Math.min(l[1], l[3]), Math.max(l[0], l[2]), Math.max(l[1], l[3])]); if (d <= reach * .8) out.push({ t: "net", i: w.n, cost: d + 2, block: b }); }
    }
    out.sort((a, b) => a.cost - b.cost);
    return out.filter((h, k) => out.findIndex(o => same(o, h)) === k).slice(0, 6);
  },
});

// ---- the panel that says what is chosen ----
const mark = m => M.marks[m] || "";
function figure(f, open) {
  const bar = f.limit === null || f.share === null ? null : el("div", { class: "bar" },
    el("i", {}, (() => { const u = el("u", { class: f.share >= .98 || f.holds === false ? "hard" : "" }); u.style.width = Math.min(100, f.share * 100) + "%"; return u; })()),
    el("em", {}, percent(f.share)));
  const on = target(f);
  const what = open ? [on ? el("b", {}, nameOf(on)) : el("b", {}, "Board"), ", " + f.what.charAt(0).toLowerCase() + f.what.slice(1)] : f.what;
  return el(open && on ? "button" : "div", { class: "fig", on: open && on ? () => jump(on) : undefined },
    el("span", { class: "what" }, el("span", {}, what), el("span", { class: "num" }, said(f))), bar,
    el("span", { class: "more" }, f.holds === false ? el("span", { class: "over" }, "Past its limit. ") : null, stationName(f.station) + " " + kindOf(f.station) + ".", f.mark ? ` ${mark(f.mark)}.` : "", !open && f.note ? " " + f.note : ""));
}
const netButton = i => el("button", { class: "tag", on: () => choose({ t: "net", i }, { move: true }) }, nets[i].name);
const partButton = (i, more) => el("button", { class: "tag", on: () => choose({ t: "part", i }, { move: true }) }, parts[i].ref, more ? el("small", {}, more) : null);
const row = (name, ...value) => value.flat().some(v => v) ? [el("dt", {}, name), el("dd", {}, ...value)] : [];
const asText = v => v.replace(/ ?mV$/, " mV").replace(/-/, "−");

function describePart(p) {
  const src = p.source;
  return [
    el("p", { class: "does" }, p.says || p.does),
    M.off.includes(p.ref) ? el("p", { class: "again" }, "Not on the board yet. It is in the device file and in the schematic.") : M.changed.includes(p.ref) ? el("p", { class: "again" }, "The device file has changed this part since the board was drawn. Its place is from before that, and its figures may be too.") : null,
    p.figures.length ? p.figures.map(f => figure(f)) : el("p", { class: "hint" }, "No station gives a figure for this part alone."),
    el("h3", {}, "Joins"),
    el("ul", { class: "pins" }, p.pins.map(pin => {
      const others = pin.n >= 0 ? nets[pin.n].ends.filter(([i]) => parts[i] !== p) : [], limits = pin.min || pin.max;
      return el("li", {},
        el("div", { class: "pin" }, el("span", {}, pin.name), pin.n >= 0 ? netButton(pin.n) : el("small", {}, "open, on purpose"),
          el("small", {}, [pin.numbers.length && pin.numbers.join() !== pin.name ? `pin${pin.numbers.length > 1 ? "s" : ""} ${pin.numbers.join(", ")}` : "", pin.does,
            limits ? `stands ${pin.min ? asText(pin.min) : "any"} to ${pin.max ? asText(pin.max) : "any"}` : ""].filter(Boolean).join(", "))),
        others.length ? el("small", {}, "with " + [...new Set(others.map(([i]) => parts[i].ref))].slice(0, 8).join(", ") + (new Set(others.map(([i]) => i)).size > 8 ? ` and ${new Set(others.map(([i]) => i)).size - 8} more` : "")) : null);
    })),
    el("h3", {}, "The part"),
    el("dl", {},
      row("Value", p.value, p.tolerance ? `, within ${p.tolerance}` : ""),
      row("Part number", p.number), row("Maker", p.maker),
      row("Source", src.url ? el("a", { href: src.url, rel: "noopener" }, src.text) : src.text, src.more ? ", " + src.more : ""),
      row("How sure", mark(p.mark)),
      row("Case", `${p.land}, ${num(p.height)} mm high`),
      p.place ? row("On the board", `${num(p.place.x)} mm from the left, ${num(p.place.y)} mm from the top, turned ${p.place.turn}°`) : [],
      p.ceiling ? row("Ceiling", p.ceiling.amount, p.ceiling.mark ? el("em", {}, ` ${mark(p.ceiling.mark)}: ${p.ceiling.from}`) : null) : []),
    p.facts.length ? el("details", {}, el("summary", {}, "Figures that the stations use for it"),
      el("dl", {}, p.facts.map(f => row(f.name, f.amount, f.mark ? el("em", {}, ` ${mark(f.mark)}: ${f.from}`) : null)))) : null,
  ];
}
const copperOf = i => {
  if (!board) return "";
  const t = board.tracks.filter(q => q[0] === i), long = t.reduce((a, q) => a + Math.hypot(q[4] - q[2], q[5] - q[3]), 0);
  const list = [[board.plates.filter(q => q[0] === i).length, "plate"], [t.length, "track"], [board.vias.filter(q => q[0] === i).length, "via"]].filter(q => q[0]).map(q => several(...q));
  return list.length ? list.join(", ") + (long ? `. The tracks are ${num(Math.round(long))} mm long together` : "") : "None on the board";
};
function describeNet(n, i) {
  const levels = n.levels.map(l => el("li", {}, el("div", { class: "pin" }, el("span", {}, l.min === l.max ? asText(l.min) : `${asText(l.min)} to ${asText(l.max)}`), l.from && netAt.has(l.from) ? [el("small", {}, "measured from"), netButton(netAt.get(l.from))] : null), el("small", {}, l.why)));
  const at = state.place % Math.max(1, n.places.length);
  return [
    el("p", { class: "does" }, n.says, n.stands_on ? ` It stands on ${n.stands_on}.` : ""),
    state.view === "schematic" && n.places.length > 1 ? el("div", { class: "walk" },
      el("button", { "aria-label": "Place before this one", on: () => step(-1) }, icon("prev")),
      el("span", {}, `Place ${at + 1} of ${n.places.length}: `, el("b", {}, blocks[n.places[at]].name)),
      el("button", { "aria-label": "Next place on this net", on: () => step(1) }, icon("next"))) : null,
    n.figures.map(f => figure(f)),
    el("h3", {}, `Joins ${several(n.ends.length, "pin")}`),
    el("div", { class: "chips" }, n.ends.map(([p, k]) => partButton(p, parts[p].pins.length === 2 && /^[12]$/.test(parts[p].pins[k].name) ? "" : parts[p].pins[k].name))),
    levels.length ? [el("h3", {}, "Voltage, as the design states it"), el("ul", { class: "pins" }, levels)] : null,
    el("h3", {}, "The copper"),
    el("dl", {}, row("Current", n.amps, n.why ? el("em", {}, ` ${n.why}`) : ""),
      n.width ? row("Least width", `${num(n.width)} mm`, el("em", {}, " for its current, says the board check")) : [],
      row("Pieces", copperOf(i))),
  ];
}
function nothingChosen() {
  return [
    el("div", { class: "who" }, el("div", {}, el("h2", {}, headline()), el("p", {}, several(parts.length, "part") + ", " + several(nets.length, "net")))),
    el("p", { class: "does" }, "Choose a part or a net. It lights up, and what joins it is listed here."),
    M.findings.some(f => f.share !== null) ? [el("h3", {}, "Closest to the limit"), M.findings.filter(f => f.share !== null).slice(0, 8).map(f => figure(f, true))] : null,
  ];
}
function fill() {
  const box = $("said"), s = state.sel;
  box.replaceChildren();
  $("sheet").hidden = !s && !large.matches;
  $("lead").hidden = !!s || large.matches || state.view === "stations";
  $("legend").hidden = !!s && !large.matches;
  if (!s) { box.append(...nothingChosen().flat(9).filter(Boolean)); return; }
  const p = s.t === "part" ? parts[s.i] : null, n = p ? null : nets[s.i];
  const who = el("div", { class: "who" },
    el("div", {}, el("h2", {}, p ? p.ref : n.name), el("p", {}, p ? [p.what, p.value ? [", ", el("b", {}, p.value)] : ""] : [`Net, ${n.word.toLowerCase()}`, n.amps ? [", ", el("b", {}, n.amps)] : ""])),
    el("button", { class: "shut", "aria-label": "Close", on: () => choose(null) }, icon("shut")));
  box.append(who);
  if (state.again) box.append(el("p", { class: "again" }, "Tap again there for ", el("b", {}, nameOf(state.again)), "."));
  box.append(...(p ? describePart(p) : describeNet(n, s.i)).flat(9).filter(Boolean));
  box.scrollTop = 0;
}
function step(by) {
  const many = nets[state.sel.i].places.length;
  state.place = (state.place + by + many) % many; state.again = null;
  fill(); paneSheet.show(state.sel);
}

// ---- choosing ----
let solid = null;
const pane = () => state.view === "board" ? paneBoard : state.view === "schematic" ? paneSheet : state.view === "3d" ? solid : null;
function repaint() { if (paneBoard) paneBoard.paint(); paneSheet.paint(); if (solid) solid.choose(); }
function choose(sel, how = {}) {
  if (!how.from) state.again = null;
  if (!sel) state.again = null;
  // On the schematic, a second tap on a net's name goes on to the net's next place.
  if (sel && same(sel, state.sel) && sel.t === "net" && how.from === paneSheet && nets[sel.i].places.length > 1 && !state.again) { step(1); return; }
  state.sel = sel ? { t: sel.t, i: sel.i } : null;
  state.place = sel && sel.block ? Math.max(0, nets[sel.i].places.indexOf(blocks.indexOf(sel.block))) : 0;
  litNow = lit();
  fill(); repaint(); hash();
  if (!sel) return;
  const now = pane();
  if (now && (how.move || hidden(now))) now.show(state.sel, how.jump);
}
// Whether the choice lies under the panel or outside the screen.
function hidden(p) {
  if (p === solid) return solid.hidden();
  let box = null;
  if (p === paneBoard) box = state.sel.t === "part" ? parts[state.sel.i].place && parts[state.sel.i].place.box : null;
  else if (state.sel.t === "part") { const b = blocks[parts[state.sel.i].block], q = b.symbols.find(s => s.i === state.sel.i).all; box = [q[0] + b.x + b.dx, q[1] + b.y, q[2] + b.x + b.dx, q[3] + b.y]; }
  if (!box) return false;
  const a = p.to(box[0], box[1]), b = p.to(box[2], box[3]), x = (a[0] + b[0]) / 2, y = (a[1] + b[1]) / 2;
  if (y > p.high - p.low() - 24 || y < 10 || x < 10 || x > p.wide - 10) {
    if (x > 10 && x < p.wide - 10 && y > 10) { const k = y - (p.high - p.low()) * .5; const u = p.from(p.wide / 2, p.high / 2 + k); p.go(u[0], u[1], p.s); return false; }
    return true;
  }
  return false;
}
function jump(sel) {
  const there = sel.t === "part" ? parts[sel.i].place : board && netBox(sel.i);
  if (state.view === "stations") view(there ? "board" : "schematic");
  else if (state.view !== "schematic" && !there) view("schematic");
  choose(sel, { move: true });
}

// ---- views, and the address ----
const VIEWS = ["board", "schematic", "stations", "scores", "3d"].filter(v => v !== "scores" || M.scores || M.materials);
const slug = t => t.replace(/[^A-Za-z0-9]+/g, "-").replace(/^-|-$/g, "") || "x";
let quietHash = "";
function hash() {
  const h = state.view === "scores" ? "scores-" + scores.now() : state.view + (state.sel ? `-${state.sel.t}-${slug(nameOf(state.sel))}` : "");
  quietHash = "#" + h;
  if (location.hash !== quietHash) try { location.replace("#" + h); } catch { /* a frame may refuse it */ }
}
function fromHash(first) {
  if (location.hash === quietHash && !first) return;
  const s = location.hash.match(/^#scores(?:-(\w+))?$/);
  if (s && scores) { scores.show(s[1]); view("scores"); return; }
  const m = location.hash.match(/^#(board|schematic|stations|3d)(?:-(part|net)-(.+))?$/);
  if (!m) { if (first) view("board"); return; }
  view(m[1]);
  if (m[2]) { const i = (m[2] === "part" ? parts.map(p => p.ref) : nets.map(n => n.name)).findIndex(n => slug(n) === m[3]); if (i >= 0) choose({ t: m[2], i }, { move: true, jump: true }); }
}
function view(name) {
  state.view = name; state.again = null;
  for (const v of VIEWS) $("v-" + v).hidden = v !== name;
  for (const b of document.querySelectorAll(".tabs button")) b.setAttribute("aria-current", b.dataset.view === name);
  const full = name === "stations" || name === "scores";
  document.querySelector("main").classList.toggle("full", full);
  hover(null);
  if (name === "3d" && !solid) solid = Solid({ M, parts, nets, board, canvas: $("c-3d"), note: $("w-3d"), ink, state, calm, large, choose, hover, litNow: () => litNow, texture, low: () => large.matches || $("sheet").hidden ? 0 : $("sheet").offsetHeight });
  fill();
  if (full) $("sheet").hidden = true;
  if (name === "scores") scores.show(scores.now() || scores.pages[0]);
  hash();
  const p = pane();
  if (p && p !== solid) { if (p.canvas.clientWidth && !p.ready) p.resize(); if (state.sel) { if (p.ready && p.wide) p.show(state.sel, true); else p.late = true; } p.paint(); }
  if (name === "3d") { solid.choose(); solid.show(state.sel, true); }
}

// The face of the board as a picture for the 3D view.
function texture(canvas, back) {
  const c = canvas.getContext("2d"), k = canvas.width / board.w, sel = state.sel, look = { alpha: 1, far: 0, all: true };
  c.setTransform(1, 0, 0, 1, 0, 0); c.globalAlpha = 1; c.fillStyle = ink.mask; c.fillRect(0, 0, canvas.width, canvas.height);
  c.setTransform(k, 0, 0, k, 0, 0);
  copper.all ??= paths();
  const quiet = sel ? .3 : 1, one = { plates: [new Path2D(), new Path2D()], tracks: [new Map(), new Map()] }, face = back ? 1 : 0;
  const only = set => { one.plates[face] = set.plates[face]; one.tracks[face] = set.tracks[face]; return one; };
  drawCopper(c, only(copper.all), back, { ...look, alpha: quiet, plate: mix(ink.mask, "#d98a4e", .5), track: mix(ink.mask, "#b4602b", .7) });
  const pads = (set, alpha, colour) => { c.globalAlpha = alpha; c.fillStyle = colour; c.fill(set.vias); c.fill(set.through); if (!back) c.fill(set.pads); c.fillStyle = "#4a3a2c"; c.fill(set.drills); c.fill(set.holes); };
  pads(copper.all, sel ? .4 : 1, "#a98a5c");
  if (sel) {
    const key = sel.t + sel.i, net = sel.t === "net";
    if (copper.key !== key) { copper.key = key; copper.lit = paths(litNow); }
    drawCopper(c, only(copper.lit), back, { ...look, plate: net ? "#d8482c" : "#e0945a", track: net ? "#c8351b" : "#b4602b", thin: net ? .6 : 0 });
    pads(copper.lit, 1, net ? "#8c2412" : "#a98a5c");
  }
  c.globalAlpha = 1;
  if (!back) {
    c.strokeStyle = "rgba(60,44,34,.5)"; c.lineWidth = .16;
    for (const p of parts) if (p.place) { const [x0, y0, x1, y1] = p.place.box; c.strokeRect(x0 - .15, y0 - .15, x1 - x0 + .3, y1 - y0 + .3); }
    // A soft shadow where each part stands.
    c.fillStyle = "rgba(50,34,24,.2)"; c.shadowColor = "rgba(50,34,24,.42)";
    for (const p of parts) if (p.place) { const [x0, y0, x1, y1] = p.place.box; c.shadowBlur = Math.min(16, 2 + p.height * .6) * k / 3; c.shadowOffsetX = k * Math.min(5, p.height * .16); c.shadowOffsetY = k * Math.min(5, p.height * .16) * -.6; c.fillRect(x0, y0, x1 - x0, y1 - y0); }
    c.shadowColor = "transparent"; c.shadowBlur = c.shadowOffsetX = c.shadowOffsetY = 0;
  }
}

// ---- the stations ----
function headline() {
  const bad = M.stations.filter(r => r.verdict === "fail"), idle = M.stations.filter(r => r.verdict === "not run");
  if (bad.length) return `${several(bad.length, "station")} of ${M.stations.length} ${bad.length === 1 ? "fails" : "fail"}`;
  if (idle.length === M.stations.length) return "No station has been run yet";
  return idle.length ? `${M.stations.length - idle.length} of ${M.stations.length} stations pass, ${idle.length} not run` : `All ${M.stations.length} stations pass`;
}
const verdict = v => el("span", { class: "verdict" + (v === "fail" ? " fail" : v === "pass" ? "" : " none") }, icon(v === "pass" || v === "fail" ? v : "none"), v === "pass" ? "Pass" : v === "fail" ? "Fail" : "Not run");
const behind = () => {
  if (!M.off.length && !M.changed.length && !M.gone.length) return "";
  const list = a => a.slice(0, 12).join(", ") + (a.length > 12 ? ` and ${a.length - 12} more` : "");
  if (!board) return "The board has not been placed yet. The schematic shows every part.";
  return [M.off.length ? `Not on the board yet: ${list(M.off)}.` : "", M.changed.length ? `Changed in the device file since the board was drawn: ${list(M.changed)}.` : "", M.gone.length ? `On the board and no longer in the device file: ${list(M.gone)}.` : ""].filter(Boolean).join(" ");
};
function stations() {
  const rows = M.findings.filter(f => f.share !== null), late = behind();
  let open = false;
  const list = el("div", { id: "closest" }), more = el("button", { class: "all", on: () => { open = !open; write(); } });
  const write = () => {
    list.replaceChildren(...rows.slice(0, open ? rows.length : 8).map(f => figure(f, true)));
    more.textContent = open ? "Show the closest 8" : `Show all ${rows.length}`;
  };
  write();
  more.hidden = rows.length <= 8;
  addEventListener("claude:export", e => e.detail.setRows("#closest", rows.map(f => ({ On: f.on.map(o => o.replace(/^\w+:/, "")).join(", "), What: f.what, Figure: said(f), "Part of limit": percent(f.share), Station: f.station, Note: f.note }))));
  const files = M.stamp.files.join(", ");
  $("v-stations").append(el("div", { class: "wide" },
    el("h2", {}, headline()),
    el("p", {}, "A test station measures a built unit as a laboratory's rig would; a design check reads the files alone. Each reads the same device file, asks one question and ends in a pass or a fail."),
    late ? el("p", { class: "warn" }, board ? late + " A verdict here may be from before that change." : late) : null,
    el("div", { class: "two" },
      rows.length ? el("div", { class: "near" }, el("h3", {}, "Closest to the limit"), el("p", { class: "hint" }, "How much of each limit is used, over all stations. Tap a row to see it on the board."), list, more) : el("p", {}, "No station has given a figure yet."),
      el("div", { class: "stations" }, el("h3", {}, "The stations"), M.stations.map(r => {
        const mine = rows.find(f => f.station === r.station);
        return el("article", { class: "station", id: "station-" + slug(r.station) }, el("header", {}, el("h3", {}, stationName(r.station) + " " + kindOf(r.station)), verdict(r.verdict)),
          r.asks ? el("p", { class: "ask" }, r.asks) : null, r.says ? el("p", { class: "says" }, r.says.replace(/ us\b/g, " μs")) : null,
          r.odd ? el("p", { class: "again" }, r.odd) : null,
          mine ? figure(mine, true) : el("p", { class: "hint" }, r.verdict === "not run" ? "There is no result for this station yet." : "This station gives no figure beside a limit."),
          r.lines.length ? el("details", {}, el("summary", {}, "What the station printed"), el("pre", { tabindex: "0" }, r.lines.join("\n"))) : null);
      }))),
    el("div", { class: "foot" }, el("p", {}, M.about),
      el("p", {}, "A bar shows the figure as a part of its limit. Where the limit is a least, it shows the limit as a part of the figure. So 100 % is the limit itself."),
      el("p", {}, `Made from ${files}. Stamp ${M.stamp.hash}${M.stamp.commit ? `, commit ${M.stamp.commit}` : ""}.`))));
}

// ---- search ----
const all = [...parts.map((p, i) => ({ t: "part", i, key: [p.ref, p.value, p.value.replace(/ /g, ""), p.value.replace("μ", "u").replace(" ", ""), p.what, p.number, p.type].join(" ").toLowerCase() })),
  ...nets.map((n, i) => ({ t: "net", i, key: [n.name, n.word].join(" ").toLowerCase() }))];
function search() {
  const q = $("q").value.trim().toLowerCase(), box = $("hits");
  const tight = t => t.toLowerCase().replace(/ /g, "").replace("μ", "u"), bare = tight(q);
  const rank = h => { const name = nameOf(h).toLowerCase(), value = h.t === "part" ? tight(parts[h.i].value) : ""; return name === q ? 0 : name.startsWith(q) ? 1 : value.startsWith(bare) ? 2 : value.includes(bare) ? 3 : 4; };
  const found = all.filter(h => q.split(/\s+/).every(w => h.key.includes(w))).sort((a, b) => q ? rank(a) - rank(b) : 0);
  const line = h => {
    const p = h.t === "part" ? parts[h.i] : null, n = nets[h.i], f = p && p.figures[0];
    return el("button", { class: "hit", on: () => { find(false); if (state.view === "stations") view(p && !p.place ? "schematic" : "board"); choose(h, { move: true }); } },
      el("b", {}, nameOf(h)), el("span", {}, p ? p.what + (p.value ? ", " + p.value : "") : n.word), el("em", {}, p ? (f && f.share !== null ? percent(f.share) : "") : several(n.ends.length, "pin")));
  };
  const group = t => { const g = found.filter(h => h.t === t); return g.length ? [el("h3", {}, several(g.length, t)), ...g.map(line)] : []; };
  const order = found.length && found[0].t === "net" && q ? ["net", "part"] : ["part", "net"];
  box.replaceChildren(...(found.length ? order.flatMap(group) : [el("h3", {}, "Nothing here has that name or value.")]));
  box.scrollTop = 0;
}
function find(open) {
  $("find").hidden = !open;
  if (open) { $("q").value = ""; search(); $("q").focus(); } else $("open-find").focus({ preventScroll: true });
}

// ---- the buttons ----
for (const [k, name] of LAYERS) {
  const swatch = el("i", {}), b = el("button", { "aria-pressed": String(on[k]), "data-layer": k, on: () => { on[k] = !on[k]; b.setAttribute("aria-pressed", on[k]); $("heat-key").hidden = !on.heat; paneBoard && paneBoard.paint(); } }, swatch, el("span", {}, name));
  swatch.style.background = { outline: "var(--surface-200)", via: "radial-gradient(circle,var(--hole) 30%,var(--pad) 34%)", pad: "var(--pad)", silk: "transparent", heat: "linear-gradient(90deg,var(--heat-0),var(--heat-1),var(--heat-2))" }[k] || `var(--${k})`;
  if (k === "outline" || k === "silk") swatch.style.borderColor = "var(--ink)";
  if (k === "silk") swatch.style.borderStyle = "dashed";
  $("layers").append(b);
}
{
  const seen = [...new Set([...M.sheet.wide.flat(2)])].map(id => blocks.findIndex(b => b.id === id));
  for (const i of seen) $("blocks").append(el("button", { on: () => paneSheet.block(i) }, blocks[i].name));
}
for (const b of document.querySelectorAll(".tabs button")) b.addEventListener("click", () => view(b.dataset.view));
$("flip").addEventListener("click", () => { state.flip = !state.flip; $("flip").setAttribute("aria-pressed", state.flip); $("side").textContent = state.flip ? "Back" : "Front"; if (paneBoard) paneBoard.mirror(); });
$("turn").addEventListener("click", () => { state.turn = (state.turn + 1) % 4; if (paneBoard) { paneBoard.set = true; paneBoard.face(); if (state.sel) paneBoard.show(state.sel, true); else paneBoard.fit(true); } });
$("fit").addEventListener("click", () => paneBoard && paneBoard.fit());
$("fit-s").addEventListener("click", () => paneSheet.fit());
$("open-find").addEventListener("click", () => find(true));
$("shut-find").addEventListener("click", () => find(false));
$("q").addEventListener("input", search);
$("q").addEventListener("keydown", e => { if (e.key === "Enter") { const h = $("hits").querySelector(".hit"); if (h) h.click(); } });
addEventListener("keydown", e => {
  if (e.key === "Escape") { if (!$("find").hidden) find(false); else if (state.sel) choose(null); }
  else if (e.key === "/" && $("find").hidden && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { e.preventDefault(); find(true); }
});
$("lead").addEventListener("click", () => view("stations"));
{
  const f = M.findings.find(q => q.share !== null && target(q)) || M.findings[0];
  $("lead").append(el("span", {}, el("b", {}, headline() + ". "), f ? el("span", { class: "then" }, `Closest ${f.on[0].split(":")[0]}: ${f.on[0].replace(/^\w+:/, "")}, ${said(f)}.`) : ""), el("span", { class: "go" }, "Stations"));
}
{
  // The panel's height: drag the grip, or tap it to go between short and tall.
  const sheet = $("sheet"), grip = $("grip");
  let from = null;
  const set = h => sheet.style.setProperty("--tall", Math.round(Math.max(150, Math.min(sheet.parentElement.clientHeight * .86, h))) + "px");
  grip.addEventListener("pointerdown", e => { from = { y: e.clientY, h: sheet.offsetHeight, moved: false }; grip.setPointerCapture(e.pointerId); sheet.classList.add("held"); });
  grip.addEventListener("pointermove", e => { if (!from) return; if (Math.abs(e.clientY - from.y) > 5) from.moved = true; if (from.moved) set(from.h + from.y - e.clientY); });
  for (const n of ["pointerup", "pointercancel"]) grip.addEventListener(n, () => { if (!from) return; sheet.classList.remove("held"); if (from.moved && sheet.offsetHeight < 175) { set(250); choose(null); } });
  grip.addEventListener("click", () => { if (!from || !from.moved) set(sheet.offsetHeight > 320 ? 250 : sheet.parentElement.clientHeight * .86); from = null; });
}
if (!board) { $("layers").hidden = true; for (const q of document.querySelectorAll("#v-board .stage, #v-3d .stage")) q.hidden = true; }
{
  const late = behind(), short = !board ? "The board has not been placed yet." : M.off.length ? `${several(M.off.length, "part")} not on the board yet` : "The device file is newer than the board";
  for (const id of ["n-board", "n-3d"]) if (late) {
    $(id).hidden = false;
    if (!board) $(id).classList.add("alone");
    $(id).append(...[board ? el("details", {}, el("summary", {}, short, el("b", {}, "Which")), el("p", {}, late)) : [el("p", {}, late), el("button", { class: "tag", on: () => view("schematic") }, "Open the schematic")]].flat());
  }
}
function theme() { colours(); copper.key = null; repaint(); if (solid) solid.theme(); }
matchMedia("(prefers-color-scheme:dark)").addEventListener("change", theme);
new MutationObserver(theme).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
large.addEventListener("change", () => { fill(); if (state.view === "stations" || state.view === "scores") $("sheet").hidden = true; });
addEventListener("hashchange", () => fromHash(false));
if (document.fonts && document.fonts.ready) document.fonts.ready.then(repaint);
const scores = M.scores || M.materials ? Scores({ M, el, icon, num, withUnit, percent, several, stationName, verdict, root: $("score-page"), strip: $("score-pages"), openStation: name => { view("stations"); const r = $("station-" + slug(name)); if (r) r.scrollIntoView({ block: "start" }); } }) : null;
if (scores) $("score-pages").addEventListener("turned", hash); else document.querySelector("[data-view=scores]").remove();
document.querySelector(".tabs").style.setProperty("--tabs", VIEWS.length);
colours(); stations(); fromHash(true);
// For the test in a browser: where a thing is on the screen now, and what is chosen.
window.viewer = {
  state, M,
  still: () => { const p = pane(); return !p || !p.run && !p.dirty; },
  // How long the page itself works on one picture of the view, in milliseconds.
  time(n) { const p = pane(), from = performance.now(); for (let i = 0; i < n; i++) { p.x += .01; p.draw(p.ctx); } return (performance.now() - from) / n; },
  at(t, name) {
    const i = (t === "part" ? partAt : netAt).get(name);
    if (state.view === "board") { const b = t === "part" ? parts[i].place.box : netBox(i); return paneBoard.to((b[0] + b[2]) / 2, (b[1] + b[3]) / 2); }
    if (state.view === "3d") return solid.where(i);
    const b = blocks[t === "part" ? parts[i].block : nets[i].places[same(state.sel, { t, i }) ? state.place : 0]], q = t === "part" ? b.symbols.find(s => s.i === i).box : b.tags.find(g => g.n === i).box;
    return paneSheet.to((q[0] + q[2]) / 2 + b.x + b.dx, (q[1] + q[3]) / 2 + b.y);
  },
};
}
