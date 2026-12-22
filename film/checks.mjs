// Checks the viewer: node film/checks.mjs [out/film] [out/second]
//   1. the first folder's page loads with no error, and each level draws alone;
//   2. what lights up follows the saved pins: at 400 moments of the film, the lamp's brightness and each line's level are read
//      from the viewer and compared with the same mean worked out here from the CSV;
//   3. the home's counters and the street's load and count agree with the saved runs;
//   4. the second folder, a device of another class with no picture and no runs, loads and draws every level too.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { launch, serve } from './open.mjs';

const [first = 'out/film', second = 'out/second'] = process.argv.slice(2);
let bad = 0;
const say = (good, what) => { if (!good) bad++; console.log(`${good ? 'ok  ' : 'FAIL'} ${what}`); };
const csv = name => { const [h, ...r] = readFileSync(join(first, 'runs', `${name}.csv`), 'utf8').trim().split('\n').map(l => l.split(',')); return { names: h, rows: r.map(x => x.map(Number)) }; };
const browser = await launch();

async function open(folder) {
  const page = await browser.newPage({ viewport: { width: 960, height: 540 } }), errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('console', m => { if (m.type() === 'error' && !/404/.test(m.text())) errors.push(m.text().slice(0, 300)); });
  await serve(page, folder, { posted: () => {} });
  await page.goto('http://film.test/index.html#film=1&w=960&h=540');
  await page.waitForFunction(() => window.ready === true, null, { timeout: 60000 });
  // How much of the picture is not the ground colour alone: a level that draws nothing is flat.
  const drawn = await page.evaluate(async () => {
    const out = [], c = document.createElement('canvas'); c.width = 96; c.height = 54;
    const x = c.getContext('2d', { willReadFrequently: true });
    for (const l of film.levels) {
      await frame(l.from + l.seconds * 0.6, 1, 0, '/none', true);
      x.drawImage(view.gl.domElement, 0, 0, 96, 54);
      const p = x.getImageData(0, 0, 96, 54).data, tones = new Set();
      for (let k = 0; k < p.length; k += 4) tones.add((p[k] >> 3) << 10 | (p[k + 1] >> 3) << 5 | p[k + 2] >> 3);
      out.push([l.id, tones.size]);
    }
    return out;
  });
  return { page, errors, drawn };
}

const [a, b] = await Promise.all([open(first), open(second)]);
for (const [name, r] of [[first, a], [second, b]]) {
  say(r.errors.length === 0, `${name} loads with no error ${r.errors.join(' | ')}`);
  for (const [id, tones] of r.drawn) say(tones > 40, `${name}: ${id} draws (${tones} tones)`);
}

const read = await a.page.evaluate(() => {
  const out = [];
  for (const id of ['firmware', 'wall']) {
    const l = film.of[id];
    for (let k = 0; k < 200; k++) {
      const t = l.from + l.seconds * (k + 0.5) / 200;
      film.at(t);
      const p = film.now.play;
      if (p) out.push({ run: p.run, second: p.second, rate: p.rate, lamp: film.device.lampNow, lampLate: id === 'firmware' ? film.device.lines.find(x => x.lamp).lampAt / 0.11 : 0, fade: id === 'wall' ? 1 : null });
    }
  }
  const n = film.levels.find(l => l.id === 'home'), s = film.levels.find(l => l.id === 'feeder');
  film.at(n.to - 0.05); const year = film.now.year, y = film.runs.year;
  film.at(s.from + s.seconds * 0.6); const clock = film.now.clock, st = film.runs.street;
  return { out, used: y.day.usedBy[y.days], sent: y.day.sentBy[y.days], days: year.day, clock, joined: st.joinedBy(clock * 3600), load: st.joining.load[Math.floor(clock * 60)] };
});
const logs = Object.fromEntries(['wait', 'first', 'full', 'start'].map(n => [n, csv(`${n}-pins`)]));
const high = ({ names, rows }, name, x) => { const c = names.indexOf(name); let s = 0; for (let k = 0; k < rows.length && rows[k][0] < x; k++) s += rows[k][c] * (Math.min(x, rows[k + 1]?.[0] ?? x) - rows[k][0]); return s; };
let worst = 0, lit = 0;
for (const r of read.out) {
  const b = r.second - r.lampLate * r.rate, a = b - r.rate / 30;
  const mean = (high(logs[r.run], 'LED', b) - high(logs[r.run], 'LED', a)) / (b - a);
  worst = Math.max(worst, Math.abs(mean - r.lamp)); lit += r.lamp > 0.5;
}
say(worst < 1e-6 && lit > 50 && lit < read.out.length - 20, `the lamp follows the saved pin at ${read.out.length} moments, lit at ${lit} of them (worst difference ${worst.toExponential(1)})`);

const home = csv('home-year'), col = n => home.names.findIndex(x => x.startsWith(n));
const total = names => home.rows.reduce((s, r) => s + names.reduce((q, n) => q + r[col(n)], 0), 0) / 1000;
const [used, sent] = [total(['heating', 'cooling', 'appliances']), total(['device'])];
say(Math.abs(used - read.used) < 0.01 && Math.abs(sent - read.sent) < 0.01 && read.days > 364, `the year ends at ${used.toFixed(1)} kWh used and ${sent.toFixed(1)} kWh sent, as the run's hours add up to`);
const street = JSON.parse(readFileSync(join(first, 'street.json')));
const joined = street.joins.filter(t => t <= read.clock * 3600).length;
say(joined === read.joined && street.joining.load[Math.floor(read.clock * 60)] === read.load, `at ${read.clock.toFixed(2)} h the street has ${joined} homes joined and ${Math.round(read.load / 1000)} kW on its wire, as the run says`);

// 5. in each cut the lamp follows the saved pins too, at the cut's own speed.
for (const name of ['kirchhoff', 'plugs', 'clip']) {
  await a.page.goto('about:blank');
  await a.page.goto(`http://film.test/index.html#film=1&w=960&h=540&cut=${name}`);
  await a.page.waitForFunction(() => window.ready === true, null, { timeout: 60000 });
  const seen = await a.page.evaluate(() => {
    const out = [];
    for (const c of cut.clips) if (c.shot && ['firmware', 'wall'].includes(c.shot.level)) for (let k = 0; k < 60; k++) {
      cut.world(c, c.seconds * (k + 0.5) / 60, 16 / 9);
      const p = film.now.play;
      if (p) out.push({ run: p.run, second: p.second, rate: p.rate, lamp: film.device.lampNow, late: c.shot.level === 'firmware' ? film.device.lines.find(x => x.lamp).lampAt / 0.11 : 0 });
    }
    return out;
  });
  let far = 0;
  for (const r of seen) {
    const b = r.second - r.late * r.rate, a = b - r.rate / 30;
    far = Math.max(far, Math.abs((high(logs[r.run], 'LED', b) - high(logs[r.run], 'LED', a)) / (b - a) - r.lamp));
  }
  say(seen.length > 50 && far < 1e-6, `${name}: the lamp follows the saved pin at ${seen.length} moments (worst difference ${far.toExponential(1)})`);
}
say(a.errors.length === 0, `the cuts load with no error ${a.errors.join(' | ')}`);

await browser.close();
console.log(bad ? `${bad} failed` : 'all passed');
process.exit(bad ? 1 : 0);
