// What stands over the picture: the words of each level, and the instruments, which read the same saved runs as the picture.
import { clamp, smooth, lerp, token } from './data.js';

const two = n => String(Math.floor(n)).padStart(2, '0');
const months = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
export function dateOf(day) { let d = Math.floor(day), m = 0; while (m < 11 && d >= lengths[m]) d -= lengths[m++]; return `${Math.min(d + 1, lengths[m])} ${months[m]}`; }
const whole = n => Math.round(n).toLocaleString('en-CA');
const degrees = n => `${Math.round(n)} °C`.replace(/^-0 /, '0 ').replace('-', '−');

export class Hud {
  constructor(film) { this.film = film; }

  /** `w` by `h` in the canvas's own pixels, `foot` how much of the bottom the page's own buttons take. */
  draw(x, w, h, foot = 0) {
    const { film } = this, { t, level, f } = film.now;
    this.setup(x, w, h);
    const { k, tall } = this;
    x.clearRect(0, 0, w, h);
    const left = level.to - t;
    const shown = smooth(0.15, 0.7, f) * (level === film.levels[film.levels.length - 1] ? 1 : smooth(0, 0.35, left));
    this.shade(1, foot);
    this.steps(level);
    x.globalAlpha = shown;
    const m = 64 * k, wide = tall ? w - 2 * m : Math.min(w - 2 * m, 1700 * k);
    let y = h - foot - 52 * k;
    const end = level.last && left < 5.2;
    y = this.text(end ? level.last : level.note, m, y, wide, 27, 400, this.c.muted, true) - 14 * k;
    const more = level.plays && film.now.play ? film.now.play.says : film.now.day && level.daily ? level.daily : level.more;
    y = this.text(more, m, y, wide, 34, 400, this.c.ink, true) - 14 * k;
    this.text(level.says, m, y, wide, 62, 700, this.c.ink, true);
    const draw = this[level.id];
    if (draw) draw.call(this, level, f);
    x.globalAlpha = 1;
  }

  setup(x, w, h) {
    const tall = h > w;
    Object.assign(this, { x, w, h, tall, k: tall ? w / 1080 : Math.min(w / 1920, h / 1080) });
    this.c = { ink: token('ink'), muted: token('ink-muted'), glow: token('glow'), link: token('link'), line: token('line'), house: token('brand'), card: token('surface-200'), ground: token('surface-100') };
  }

  /** A shade under the words, so that they read at 4.5 to 1 or better on any picture. */
  shade(top, foot = 0) {
    const { x, w, h, k, tall } = this;
    const deep = (tall ? 640 : 400) * k + foot;
    const g = x.createLinearGradient(0, h - deep, 0, h);
    g.addColorStop(0, 'rgba(30,24,20,0)'); g.addColorStop(0.45, 'rgba(30,24,20,.78)'); g.addColorStop(1, 'rgba(30,24,20,.96)');
    x.fillStyle = g; x.fillRect(0, h - deep, w, deep);
    if (!top) return;
    const t = x.createLinearGradient(0, 0, 0, 250 * k);
    t.addColorStop(0, 'rgba(30,24,20,.92)'); t.addColorStop(0.62, 'rgba(30,24,20,.8)'); t.addColorStop(1, 'rgba(30,24,20,0)');
    x.fillStyle = t; x.fillRect(0, 0, w, 250 * k);
  }

  font(size, weight) { this.x.font = `${weight} ${size * this.k}px "Atkinson Hyperlegible Next", system-ui, sans-serif`; }
  /** Text broken to fit. With `up`, y is the foot of the last line, and what comes back is the head of the first. */
  text(words, px, y, wide, size, weight, fill, up) {
    const { x, k } = this;
    this.font(size, weight);
    x.fillStyle = fill; x.textBaseline = 'alphabetic'; x.textAlign = 'left';
    const lines = [];
    let line = '';
    for (const w of String(words).split(' ')) { const next = line ? `${line} ${w}` : w; if (line && x.measureText(next).width > wide) { lines.push(line); line = w; } else line = next; }
    lines.push(line);
    const step = size * 1.24 * k;
    const first = up ? y - (lines.length - 1) * step : y + size * k;
    lines.forEach((l, i) => x.fillText(l, px, first + i * step));
    return up ? first - size * k : first + (lines.length - 1) * step;
  }

  steps(level) {
    const { x, k } = this, all = this.film.levels, m = 64 * k, y = 64 * k;
    const at = all.indexOf(level);
    all.forEach((l, i) => { x.fillStyle = i <= at ? this.c.glow : this.c.muted; x.globalAlpha = i <= at ? 1 : 0.45; x.beginPath(); x.roundRect(m + i * 44 * k, y - 6 * k, 34 * k, 6 * k, 3 * k); x.fill(); });
    x.globalAlpha = 1;
    this.font(30, 600); x.fillStyle = this.c.ink; x.textAlign = 'left'; x.textBaseline = 'alphabetic';
    x.fillText(level.title, m, y + 42 * k);
    // The file that this level is played from: a run's own name while one is on show.
    const file = this.film.now.play?.source || level.source;
    if (file) { const words = `From ${file}`; if (this.tall) this.put(words, this.w - m, y + 42 * k, 24, 400, this.c.muted, 'right'); else this.put(words, m, y + 80 * k, 24, 400, this.c.muted); }
  }

  /** A card at the right, or across the top of a phone, with room for `lines` of a height. */
  card(tall) {
    const { x, k, w } = this, wide = (this.tall ? 1080 - 128 : 620) * k, px = this.tall ? 64 * k : w - wide - 64 * k, py = (this.tall ? 140 : 56) * k;
    const a = x.globalAlpha;
    x.globalAlpha = a * 0.92; x.fillStyle = this.c.card; x.beginPath(); x.roundRect(px, py, wide, tall * k, 16 * k); x.fill();
    x.globalAlpha = a;
    return { px: px + 32 * k, py: py + 28 * k, wide: wide - 64 * k };
  }
  put(words, px, y, size, weight, fill, align = 'left') { const { x } = this; this.font(size, weight); x.fillStyle = fill; x.textAlign = align; x.textBaseline = 'alphabetic'; x.fillText(words, px, y); x.textAlign = 'left'; }

  component() {
    const { k } = this, s = this.film.scene, print = s.board.footprints[s.board.prints[s.hero]], b = print?.body;
    if (!b) return;
    const { px, py, wide } = this.card(196);
    this.put(`${print.pads.length} pins`, px, py + 44 * k, 48, 700, this.c.ink);
    this.put(`${Math.round((b.x1 - b.x0) * 10) / 10} by ${Math.round((b.y1 - b.y0) * 10) / 10} mm`, px + wide, py + 44 * k, 48, 700, this.c.ink, 'right');
    this.put(`${s.hero} on the board of a ${s.rated} test device`, px, py + 110 * k, 28, 400, this.c.muted);
  }

  board(level, f) {
    const { k, x } = this, s = this.film.scene, u = f / level.seconds, copper = s.board.copper.length, parts = s.board.places.length;
    const laid = Math.round(copper * clamp((u - 0.1) / 0.36)), on = Math.round(parts * clamp((u - 0.52) / 0.44));
    const { px, py, wide } = this.card(212);
    [['Pieces of copper', laid, copper], ['Parts', on, parts]].forEach(([what, n, of], i) => {
      const y = py + (34 + i * 88) * k;
      this.put(what, px, y, 30, 400, this.c.muted);
      this.put(`${whole(n)} of ${whole(of)}`, px + wide, y, 34, 700, this.c.ink, 'right');
      x.fillStyle = this.c.line; x.fillRect(px, y + 18 * k, wide, 6 * k);
      x.fillStyle = this.c.glow; x.fillRect(px, y + 18 * k, wide * n / of, 6 * k);
    });
  }

  speed(rate) { const n = v => (v < 9.95 ? String(Math.round(v * 10) / 10) : whole(v)); return rate > 0.93 && rate < 1.08 ? 'real time' : rate > 1 ? `${n(rate)} times as fast` : `slowed ${n(1 / rate)} times`; }
  clock(play) {
    if (play.since === null) return 'at full power';
    const s = Math.max(0, play.since + play.second);
    return `${Math.floor(s / 60)}:${two(s % 60)}.${Math.floor((s % 1) * 10)} after power-on`;
  }

  firmware() {
    const { x, k } = this, play = this.film.now.play, d = this.film.device;
    if (!play) return;
    const lines = d.lines.filter(l => play.pins.names.includes(l.column));
    const wave = play.run === 'full' && this.film.runs.fullVolts;
    const row = 47, { px, py, wide } = this.card(100 + lines.length * row + (wave ? 150 : 0));
    this.put(this.clock(play), px, py + 24 * k, 26, 600, this.c.ink);
    this.put(this.speed(play.rate), px + wide, py + 24 * k, 26, 600, this.c.link, 'right');
    const x0 = px + 232 * k, w = px + wide - x0, span = play.rate * 4.2, now = play.second, a = now - span * 0.86;
    const at = s => x0 + (s - a) / span * w;
    lines.forEach((l, i) => {
      const y = py + (72 + i * row) * k, high = 24 * k;
      const what = l.lamp ? 'lamp' : l.switched.length ? l.switched[l.switched.length - 1][0] : l.column === 'RUN' ? 'drivers on' : '';
      this.put(`${l.pin}`, px, y + 20 * k, 26, 600, this.c.ink);
      this.put(what, px + 74 * k, y + 20 * k, 26, 400, this.c.muted);
      x.strokeStyle = this.c.line; x.lineWidth = 1.5 * k; x.beginPath(); x.moveTo(x0, y + high); x.lineTo(x0 + w, y + high); x.stroke();
      x.strokeStyle = play.pins.at(l.column, now) ? this.c.glow : this.c.muted; x.lineWidth = 3 * k; x.beginPath();
      const n = 260;
      let was = null;
      for (let j = 0; j <= n * 0.86; j++) {
        const s = a + span * j / n;
        if (s < play.pins.time[0]) continue;
        const v = play.pins.at(l.column, s), yy = y + high - v * high;
        if (was === null) x.moveTo(at(s), yy); else { if (v !== was) x.lineTo(at(s), y + high - was * high); x.lineTo(at(s), yy); }
        was = v;
      }
      x.stroke();
    });
    if (wave) {
      const y = py + (72 + lines.length * row + 62) * k, high = 52 * k, { fullVolts: v, fullAmps: i } = this.film.runs;
      this.put('current', px, y + 9 * k, 26, 400, this.c.glow); this.put('volts', px + 104 * k, y + 9 * k, 26, 400, this.c.muted);
      for (const [r, top, c] of [[v, 185, this.c.muted], [i, 4, this.c.glow]]) {
        x.strokeStyle = c; x.lineWidth = 3 * k; x.beginPath();
        for (let j = 0; j <= 200 * 0.86; j++) { const s = a + span * j / 200, yy = y - r.at(s) / top * high; if (j) x.lineTo(at(s), yy); else x.moveTo(at(s), yy); }
        x.stroke();
      }
    }
    x.strokeStyle = this.c.link; x.lineWidth = 1.5 * k; x.beginPath(); x.moveTo(at(now), py + 60 * k); x.lineTo(at(now), py + (72 + lines.length * row + (wave ? 122 : -12)) * k); x.stroke();
  }

  enclosure() {
    const { k } = this, s = this.film.scene, { px, py, wide } = this.card(134);
    const what = s.things?.['lid screws']?.what;
    this.put(`Board ${whole(s.board.size[0])} by ${whole(s.board.size[1])} mm`, px, py + 34 * k, 32, 700, this.c.ink);
    if (what) this.put(what.charAt(0).toUpperCase() + what.slice(1).replace(/ into.*/, ', eight nuts in the rim').replace(', eight nuts in the rim', ''), px, py + 80 * k, 28, 400, this.c.muted);
  }

  wall() {
    const { x, k } = this, { play, watts } = this.film.now, power = this.film.runs.power;
    if (!play) return;
    const { px, py, wide } = this.card(power ? 356 : 90);
    this.put(this.clock(play), px, py + 24 * k, 28, 600, this.c.ink);
    this.put(this.speed(play.rate), px, py + 62 * k, 28, 400, this.c.link);
    if (!power) return;
    this.put(`${whole(Math.max(0, watts))} W`, px + wide, py + 132 * k, 76, 700, this.c.ink, 'right');
    this.put('into the outlet', px, py + 132 * k, 30, 400, this.c.muted);
    const y = py + 300 * k, high = 130 * k, all = play.since === null ? 312 : 312 + 306, now = (play.since || 0) + play.second;
    x.strokeStyle = this.c.line; x.lineWidth = 2 * k; x.beginPath(); x.moveTo(px, y); x.lineTo(px + wide, y); x.stroke();
    x.strokeStyle = this.c.glow; x.lineWidth = 4 * k; x.beginPath(); x.moveTo(px, y);
    const off = this.film.starts.wait - this.film.starts.start;
    for (let j = 0; j <= 240; j++) { const s = Math.min(now, all * j / 240); x.lineTo(px + wide * s / all, y - (s > off ? power.at(s - off) : 0) / 250 * high); if (s === now) break; }
    x.stroke();
  }

  home() {
    const { x, k } = this, { day, year } = this.film.now, y = this.film.runs.year;
    if (!y || (!day && !year)) return;
    if (day) {
      const h = day.day * 24 + clamp(Math.floor(day.hour), 0, 23), { heating, cooling, appliances, device } = y.hour;
      const { px, py, wide } = this.card(396);
      this.put(`${dateOf(day.day)}, ${two(day.hour)}:${two((day.hour % 1) * 60)}`, px, py + 30 * k, 34, 700, this.c.ink);
      this.put(`${degrees(y.hour.outdoor[h])} outside`, px + wide, py + 30 * k, 28, 400, this.c.muted, 'right');
      this.put('House draws', px, py + 84 * k, 28, 400, this.c.house); this.put(`${whole(heating[h] + cooling[h] + appliances[h])} W`, px + wide, py + 84 * k, 34, 700, this.c.ink, 'right');
      this.put('Device sends', px, py + 128 * k, 28, 400, this.c.glow); this.put(`${whole(device[h])} W`, px + wide, py + 128 * k, 34, 700, this.c.ink, 'right');
      const foot = py + 338 * k, high = 170 * k, from = day.day * 24;
      let top = 1000;
      for (let j = 0; j < 24; j++) top = Math.max(top, heating[from + j] + cooling[from + j] + appliances[from + j]);
      for (let j = 0; j <= Math.min(23, Math.floor(day.hour)); j++) {
        const w = wide / 24, a = from + j, use = (heating[a] + cooling[a] + appliances[a]) / top * high, sent = device[a] / top * high;
        x.fillStyle = this.c.house; x.fillRect(px + j * w, foot - use, w * 0.8, use);
        x.fillStyle = this.c.glow; x.fillRect(px + j * w, foot - sent, w * 0.8, sent);
      }
      return;
    }
    const d = clamp(year.day, 0, y.days), i = Math.min(y.days - 1, Math.floor(d));
    const { px, py, wide } = this.card(230);
    this.put(dateOf(i), px, py + 30 * k, 34, 700, this.c.ink);
    this.put(`${degrees(y.day.week[i])}, week’s mean`, px + wide, py + 30 * k, 28, 400, this.c.muted, 'right');
    const used = lerp(y.day.usedBy[Math.floor(d)], y.day.usedBy[Math.min(y.days, Math.floor(d) + 1)], d % 1), sent = lerp(y.day.sentBy[Math.floor(d)], y.day.sentBy[Math.min(y.days, Math.floor(d) + 1)], d % 1);
    this.put('House used', px, py + 92 * k, 30, 400, this.c.house); this.put(`${whole(used)} kWh`, px + wide, py + 92 * k, 44, 700, this.c.ink, 'right');
    this.put('Device sent', px, py + 152 * k, 30, 400, this.c.glow); this.put(`${whole(sent)} kWh`, px + wide, py + 152 * k, 44, 700, this.c.ink, 'right');
  }

  feeder() {
    const { x, k } = this, s = this.film.runs.street, clock = this.film.now.clock;
    if (!s || clock === null) return;
    const at = (run, hour) => run.load[clamp(Math.floor(hour * 60), 0, 1439)] / 1000;
    const smoothed = (run, hour) => { let a = 0; for (let j = -7; j <= 7; j++) a += at(run, hour + j / 60); return a / 15; };
    const { px, py, wide } = this.card(436);
    this.put(`${whole(s.joinedBy(clock * 3600))} of ${whole(s.count)} homes`, px, py + 34 * k, 40, 700, this.c.ink);
    this.put(`${two(clock)}:${two((clock % 1) * 60)}`, px + wide, py + 34 * k, 34, 600, this.c.muted, 'right');
    const [a, b] = [smoothed(s.none, clock), smoothed(s.joining, clock)];
    this.put('On the wire without them', px, py + 92 * k, 28, 400, this.c.muted); this.put(`${whole(a)} kW`, px + wide, py + 92 * k, 34, 700, this.c.ink, 'right');
    this.put('On the wire with them', px, py + 138 * k, 28, 400, this.c.glow); this.put(`${whole(b)} kW`, px + wide, py + 138 * k, 34, 700, this.c.ink, 'right');
    const [h0, h1, foot, high] = [8, 14, py + 352 * k, 180 * k];
    this.top ||= (() => { let m = 0; for (let h = h0; h < h1; h += 0.1) m = Math.max(m, smoothed(s.none, h)); return Math.ceil(m / 500) * 500; })();
    const X = h => px + wide * (h - h0) / (h1 - h0), Y = v => foot - v / this.top * high;
    x.strokeStyle = this.c.line; x.lineWidth = 2 * k; x.beginPath(); x.moveTo(px, foot); x.lineTo(px + wide, foot); x.stroke();
    for (const h of [8, 10, 12, 14]) this.put(`${h}:00`, X(h), foot + 32 * k, 24, 400, this.c.muted, h === h0 ? 'left' : h === h1 ? 'right' : 'center');
    const until = Math.min(clock, h1);
    x.fillStyle = this.c.glow; const alpha = x.globalAlpha; x.globalAlpha = alpha * 0.3; x.beginPath();
    for (let h = h0; h <= until; h += 0.05) x.lineTo(X(h), Y(smoothed(s.none, h)));
    for (let h = until; h >= h0; h -= 0.05) x.lineTo(X(h), Y(smoothed(s.joining, h)));
    x.fill(); x.globalAlpha = alpha;
    for (const [run, c] of [[s.none, this.c.muted], [s.joining, this.c.glow]]) { x.strokeStyle = c; x.lineWidth = 3.5 * k; x.beginPath(); for (let h = h0; h <= until; h += 0.05) x.lineTo(X(h), Y(smoothed(run, h))); x.stroke(); }
  }
}
