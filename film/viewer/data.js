// Reads the scene, its pictures and its saved runs. Nothing here knows which device it is.
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

const get = (url, how) => fetch(url).then(r => (r.ok ? r[how]() : null)).catch(() => null);

/** A CSV as {column: Float64Array}, by the heading's names. */
function table(text) {
  if (!text) return null;
  const lines = text.trim().split('\n');
  const names = lines[0].split(',');
  const columns = names.map(() => new Float64Array(lines.length - 1));
  for (let k = 1; k < lines.length; k++) {
    const words = lines[k].split(',');
    for (let c = 0; c < names.length; c++) columns[c][k - 1] = +words[c];
  }
  return { names, rows: lines.length - 1, at: Object.fromEntries(names.map((n, c) => [n, columns[c]])) };
}

/** The last row whose first column is not past x. */
function before(column, x) {
  let lo = 0, hi = column.length - 1;
  if (!(column[0] <= x)) return -1;
  while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (column[mid] <= x) lo = mid; else hi = mid - 1; }
  return lo;
}

/** A pin log: each pin holds its level from a row until the next. */
export class Pins {
  constructor(t) {
    this.time = t.at.seconds;
    this.names = t.names.slice(1);
    this.level = t.at;
    // The time that each pin has been high, up to each row, so that a mean over any stretch is exact.
    this.sum = {};
    for (const n of this.names) {
      const s = new Float64Array(t.rows);
      for (let k = 1; k < t.rows; k++) s[k] = s[k - 1] + this.level[n][k - 1] * (this.time[k] - this.time[k - 1]);
      this.sum[n] = s;
    }
  }
  high(name, x) {
    const k = before(this.time, x);
    return k < 0 ? 0 : this.sum[name][k] + this.level[name][k] * (x - this.time[k]);
  }
  /** The share of the time from a to b that the pin was high. */
  mean(name, a, b) { return b - a < 1e-9 ? this.at(name, b) : (this.high(name, b) - this.high(name, a)) / (b - a); }
  at(name, x) { const k = before(this.time, x); return k < 0 ? 0 : this.level[name][k]; }
}

export class Series {
  constructor(t, x, y) { this.x = t.at[x]; this.y = t.at[y]; }
  at(x) {
    const k = before(this.x, x);
    if (k < 0) return this.y[0];
    if (k >= this.x.length - 1) return this.y[this.x.length - 1];
    return this.y[k] + (this.y[k + 1] - this.y[k]) * (x - this.x[k]) / (this.x[k + 1] - this.x[k]);
  }
}

export async function load(say) {
  const scene = await get('scene.json', 'json');
  if (!scene) throw new Error('scene.json did not load');
  say(scene);
  const run = name => get(`runs/${name}.csv`, 'text').then(table);
  const [wait, first, full, start, power, firstWave, fullWave, year, street] = await Promise.all([
    run('wait-pins'), run('first-pins'), run('full-pins'), run('start-pins'), run('start-power'), run('first-wave'), run('full-wave'),
    run('home-year'), get('street.json', 'json'),
  ]);
  const loader = new GLTFLoader();
  const decoder = await Promise.race([
    import('meshopt').then(m => m.MeshoptDecoder.ready.then(() => m.MeshoptDecoder.supported && m.MeshoptDecoder)),
    new Promise(ok => setTimeout(() => ok(null), 4000)),
  ]).catch(() => null);
  if (decoder) loader.setMeshoptDecoder(decoder);
  // A device may have no picture: the viewer then draws its parts from their footprints.
  const glb = async name => {
    if (!scene.box) return null;
    try { return (await loader.loadAsync(`${name}${decoder ? '' : '-plain'}.glb`)).scene; } catch { return null; }
  };
  const [board, product] = await Promise.all([glb('board-view'), glb('product')]);
  const pins = t => (t ? new Pins(t) : null);
  const runs = {
    wait: pins(wait), first: pins(first), full: pins(full), start: pins(start),
    power: power && new Series(power, 'seconds', 'watts'),
    firstVolts: firstWave && new Series(firstWave, 'seconds', 'volts'), firstAmps: firstWave && new Series(firstWave, 'seconds', 'amperes'),
    fullVolts: fullWave && new Series(fullWave, 'seconds', 'volts'), fullAmps: fullWave && new Series(fullWave, 'seconds', 'amperes'),
    year: year && yearOf(year), street: street && street.homes ? streetOf(street) : null,
  };
  return { scene, runs, board, product };
}

/** The year's hours, and from them each day's energy and the week's mean outdoors. */
function yearOf(t) {
  const col = n => t.at[Object.keys(t.at).find(k => k.startsWith(n))];
  const [outdoor, indoor, heating, cooling, appliances, light, device] =
    ['outdoor', 'indoor', 'heating', 'cooling', 'appliances', 'light', 'device'].map(col);
  const days = Math.floor(t.rows / 24);
  const day = { heat: [], cool: [], use: [], sent: [], outdoor: [] };
  for (let d = 0; d < days; d++) {
    let [h, c, u, s, o] = [0, 0, 0, 0, 0];
    for (let k = d * 24; k < d * 24 + 24; k++) { h += heating[k]; c += cooling[k]; u += appliances[k]; s += device[k]; o += outdoor[k]; }
    day.heat.push(h / 1000); day.cool.push(c / 1000); day.use.push((h + c + u) / 1000); day.sent.push(s / 1000); day.outdoor.push(o / 24);
  }
  const sum = a => { let s = 0; return [0, ...a.map(x => (s += x))]; };
  day.usedBy = sum(day.use); day.sentBy = sum(day.sent);
  day.week = day.outdoor.map((_, d) => { let s = 0; for (let k = -3; k <= 3; k++) s += day.outdoor[(d + k + days) % days]; return s / 7; });
  // The day to look at closely: the one on which the device sends the most.
  let best = 0;
  day.sent.forEach((x, d) => { if (x > day.sent[best]) best = d; });
  return { days, day, best, hour: { outdoor, indoor, heating, cooling, appliances, light, device } };
}

function streetOf(s) {
  const order = s.joins.map((t, h) => [t, h]).sort((a, b) => a[0] - b[0]);
  return { ...s, count: s.joins.length, joinedBy: x => { let lo = 0, hi = order.length; while (lo < hi) { const m = (lo + hi) >> 1; if (order[m][0] <= x) lo = m + 1; else hi = m; } return lo; } };
}

export const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const smooth = (a, b, x) => { const u = clamp((x - a) / (b - a)); return u * u * (3 - 2 * u); };
export const lerp = (a, b, u) => a + (b - a) * u;
export const ease = u => { u = clamp(u); return u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2; };
export const settle = u => { u = clamp(u); return 1 - (1 - u) ** 3; };

/** PLUGS's tokens, from the page, as colours. */
const css = getComputedStyle(document.documentElement);
export const token = name => css.getPropertyValue(`--${name}`).trim();
export const colour = name => new THREE.Color(token(name));
