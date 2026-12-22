// A cut: a film made of clips. A clip is a stretch of the timeline of film.js, which plays the saved runs, or a drawn card.
// cuts/NAME.json says which clips, for how long, and the words over them; this holds only how each is drawn. Everything is
// a function of the time alone, as in film.js, so any frame can be drawn at any moment.
import * as THREE from 'three';
import { clamp, smooth, lerp, ease, settle } from './data.js';

const TAU = Math.PI * 2, RAD = Math.PI / 180;
const one = n => (Math.round(n * 10) / 10).toFixed(1);

export async function loadCut(name) {
  const get = (url, how = 'json') => fetch(url).then(r => (r.ok ? r[how]() : null));
  const cut = await get(`cuts/${name}.json`);
  if (!cut) throw new Error(`no cut is called ${name}`);
  const picture = url => new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = no; i.src = url; });
  const [canada, program, mark] = await Promise.all([get('cuts/canada.json'), get('cuts/program.bin', 'arrayBuffer'), picture('cuts/mark.svg')]);
  return { ...cut, canada, program: program && new Uint8Array(program), mark };
}

export class Cut {
  constructor(cut, film, hud, view) {
    Object.assign(this, { cut, film, hud, view });
    let at = 0;
    this.clips = cut.clips.map(c => { const from = at; at += c.seconds; return { ...c, from, to: at }; });
    this.seconds = at;
  }

  clip(t) { return this.clips.find(c => t < c.to) || this.clips[this.clips.length - 1]; }

  /** The words with their times, for the captions' file and for whoever reads them aloud. */
  said() { return this.clips.flatMap(c => (c.say || []).map(s => ({ from: c.from + s.at, to: c.from + Math.min(s.to ?? c.seconds, c.seconds), words: [s.big, s.more].filter(Boolean).join(' ') }))); }

  /** The world for a clip that plays a stretch of the timeline, `f` seconds into it. */
  world(clip, f, aspect) {
    const { film } = this, { level, from, to } = clip.shot, l = film.of[level];
    const speed = film.speed = (to - from) / (clip.shot.for ?? clip.seconds);
    const v = film.at(l.from + clamp(from + (clip.shot.hold ? 0 : f * speed), 0, l.seconds - 1e-3), aspect);
    const keys = clip.camera;
    if (keys) {
      let i = 0;
      while (i < keys.length - 2 && keys[i + 1].at * clip.seconds < f) i++;
      const [a, b] = [keys[i], keys[i + 1] || keys[i]], u = ease(clamp((f / clip.seconds - a.at) / Math.max(1e-6, b.at - a.at)));
      const place = k => film.anchor[k.on];
      v.at = place(a).at.clone().lerp(place(b).at, u);
      v.turn = lerp(a.turn, b.turn, u) * RAD; v.up = lerp(a.up, b.up, u) * RAD;
      v.dist = Math.exp(lerp(Math.log(a.far * place(a).size), Math.log(b.far * place(b).size), u)) * Math.pow(Math.max(1, 1.55 / aspect), 0.85);
      v.fog = [v.dist + 0.5, v.dist + 1.6];
      if (clip.middle) v.aside = 0;
    }
    if (clip.raise !== undefined) v.raise = clip.raise;
    return v;
  }

  /** One frame onto `x`, whose canvas is w by h. */
  draw(x, t, samples, open, w, h, over) {
    const clip = this.clip(t), f = t - clip.from, { view, hud } = this;
    this.size(x, w, h);
    x.globalAlpha = 1; x.globalCompositeOperation = 'source-over'; x.fillStyle = this.c.ground; x.fillRect(0, 0, w, h);
    if (clip.shot) {
      view.many(s => this.world(clip, clamp(s - clip.from, 0, clip.seconds), w / h), t, open, samples);
      this.world(clip, f, w / h);
      x.drawImage(view.gl.domElement, 0, 0, w, h);
      if (clip.lines) this.lines(x, clip, f, t, samples, open);
      hud.setup(over, w, h);
      over.clearRect(0, 0, w, h);
      hud.shade(clip.ladder ? 1 : 0);
      if (!this.tall) hud.k *= 1.2; // the instruments a fifth larger than in the viewer, for a phone
      if (clip.card) { over.globalAlpha = smooth(0.2, 0.8, f) * (1 - smooth(clip.seconds - 0.5, clip.seconds - 0.1, f)); hud[clip.shot.level](this.film.now.level, this.film.now.f); over.globalAlpha = 1; }
      x.drawImage(over.canvas, 0, 0);
    } else { this[clip.draw](x, f, clip, { t, samples, open }); this.grain(x, t); }
    this.size(x, w, h);
    // A clip comes out of the dark and goes back into it, but where it runs on into the next.
    const dark = Math.max(clip.joined ? 0 : 1 - smooth(0, clip.rise ?? 0.45, f), clip.runs_on ? 0 : smooth(clip.seconds - (clip.fall ?? 0.35), clip.seconds, f));
    if (dark > 0) { x.globalAlpha = dark; x.fillStyle = this.c.ground; x.fillRect(0, 0, w, h); x.globalAlpha = 1; }
    if (clip.ladder) this.ladder(x, clip);
    this.words(x, clip, f);
  }

  size(x, w, h) { this.x = x; this.w = w; this.h = h; this.tall = h >= w; this.k = this.tall ? w / 1080 : Math.min(w / 1920, h / 1080); this.hud.setup(x, w, h); this.c = this.hud.c; }

  /** Which level the film is at, of all that it goes through. */
  ladder(x, clip) {
    const { k } = this, all = this.cut.ladder, at = all.indexOf(clip.ladder), m = 64 * k, y = 64 * k;
    const wide = Math.min(44, (this.tall ? 950 : 700) / all.length);
    all.forEach((l, i) => { x.globalAlpha = i <= at ? 1 : 0.45; x.fillStyle = i <= at ? this.c.glow : this.c.muted; x.beginPath(); x.roundRect(m + i * wide * k, y - 6 * k, (wide - 10) * k, 6 * k, 3 * k); x.fill(); });
    x.globalAlpha = 1;
    this.hud.put(clip.ladder, m, y + 46 * k, 36, 600, this.c.ink);
  }

  /** The captions: each rises a little as it comes, and fades as it goes. */
  words(x, clip, f) {
    const { k, w, h, hud } = this, m = (clip.draw && !this.tall ? 110 : 64) * k;
    for (const s of clip.say || []) {
      const to = s.to ?? clip.seconds, on = smooth(s.at, s.at + 0.55, f) * (1 - smooth(to - 0.35, to, f));
      if (on <= 0) continue;
      x.globalAlpha = on;
      const rise = (1 - settle((f - s.at) / 0.9)) * 26 * k, wide = this.tall ? w - 2 * m : (clip.narrow ?? 1500) * k;
      const big = s.size ?? (this.tall ? 64 : clip.draw ? 76 : 64);
      if (clip.words === 'middle') {
        let y = (s.y ?? 0.5) * h + rise;
        x.textAlign = 'center';
        y = this.centred(s.big, y, this.even(s.big, this.tall ? w - 2 * m : 1500 * k, big, 700), big, 700, this.c.ink);
        if (s.more) this.centred(s.more, y + 34 * k, this.tall ? w - 2 * m : 1400 * k, 40, 400, this.c.muted);
      } else {
        let y = h - (this.tall ? 90 : 72) * k + rise;
        if (clip.note) y = hud.text(clip.note, m, y - rise, this.tall ? w - 2 * m : 1700 * k, this.tall ? 30 : 32, 400, this.c.muted, true) - 18 * k + rise;
        if (s.more) y = hud.text(s.more, m, y, wide, 40, 400, this.c.ink, true) - 16 * k;
        hud.text(s.big, m, y, this.even(s.big, wide, big, 700), big, 700, this.c.ink, true);
      }
      x.globalAlpha = 1; x.textAlign = 'left';
    }
    if (clip.note && !(clip.say || []).some(s => f >= s.at && f < (s.to ?? clip.seconds)) && clip.words !== 'middle') { x.globalAlpha = smooth(0.2, 0.8, f); hud.text(clip.note, m, h - (this.tall ? 90 : 72) * k, this.tall ? w - 2 * m : 1700 * k, this.tall ? 30 : 32, 400, this.c.muted, true); x.globalAlpha = 1; }
  }
  /** The narrowest width that breaks the words into no more lines than `wide` does, so that no line is left with one word. */
  even(words, wide, size, weight) {
    const { x, hud } = this; hud.font(size, weight);
    const count = v => { let n = 1, line = ''; for (const w of words.split(' ')) { const next = line ? `${line} ${w}` : w; if (line && x.measureText(next).width > v) { n++; line = w; } else line = next; } return n; };
    const n = count(wide); let v = wide;
    while (n > 1 && v > wide * 0.5 && count(v * 0.97) === n) v *= 0.97;
    return v;
  }
  /** A little noise over a drawn card, which keeps its gradients from breaking into steps. */
  grain(x, t) {
    if (!this.noise) {
      const c = this.noise = document.createElement('canvas'); c.width = c.height = 256;
      const g = c.getContext('2d'), d = g.createImageData(256, 256); let s = 7;
      for (let i = 0; i < d.data.length; i += 4) { s = (s * 16807) % 2147483647; const v = s % 256; d.data[i] = d.data[i + 1] = d.data[i + 2] = v; d.data[i + 3] = 3; }
      g.putImageData(d, 0, 0);
    }
    const n = Math.round(t * 30), dx = (n * 97) % 256, dy = (n * 61) % 256;
    for (let a = -dx; a < this.w; a += 256) for (let b = -dy; b < this.h; b += 256) x.drawImage(this.noise, a, b);
  }
  /** Lines broken to fit, about the middle, from `y` down. Gives where the last one stands. */
  centred(words, y, wide, size, weight, fill) {
    const { x, k, hud } = this, lines = []; let line = '';
    hud.font(size, weight);
    for (const w of words.split(' ')) { const n = line ? `${line} ${w}` : w; if (line && x.measureText(n).width > wide) { lines.push(line); line = w; } else line = n; }
    lines.push(line);
    lines.forEach((l, i) => hud.put(l, this.w / 2, y + (i + 0.8) * size * 1.2 * k, size, weight, fill, 'center'));
    return y + lines.length * size * 1.2 * k;
  }

  /** Light on a drawn card: strokes with a glow round them. */
  glow(colour, width, blur = 18) { const { x, k } = this; x.strokeStyle = colour; x.lineWidth = width * k; x.lineCap = x.lineJoin = 'round'; x.shadowColor = colour; x.shadowBlur = blur * k; }
  plain() { this.x.shadowBlur = 0; this.x.shadowColor = 'transparent'; }
  /** The first share `u` of a line through points. */
  path(points, u) {
    const { x } = this; let all = 0; const long = points.slice(1).map((p, i) => { const d = Math.hypot(p[0] - points[i][0], p[1] - points[i][1]); all += d; return d; });
    let left = all * clamp(u); if (left <= 0) return points[0];
    x.beginPath(); x.moveTo(...points[0]);
    let end = points[0];
    for (let i = 0; i < long.length && left > 0; i++) { const v = Math.min(1, left / long[i]); end = [lerp(points[i][0], points[i + 1][0], v), lerp(points[i][1], points[i + 1][1], v)]; x.lineTo(...end); left -= long[i]; }
    x.stroke();
    return end;
  }

  /** The same board as lines, up to an edge that crosses the picture: what the files say on one side, the picture of it on the other. */
  lines(x, clip, f, t, samples, open) {
    const { view, film, w, h, k } = this, device = film.device;
    if (!this.wire) {
      const scene = this.wire = new THREE.Scene(), group = new THREE.Group();
      scene.background = new THREE.Color(); scene.fog = new THREE.Fog(0, 1, 2);
      const ink = new THREE.LineBasicMaterial({ color: new THREE.Color(this.c.glow).multiplyScalar(0.85), transparent: true, opacity: 0.8 });
      device.root.updateMatrixWorld(true);
      device.root.traverse(o => {
        if (!o.isMesh || o.isInstancedMesh) return;
        for (let p = o; p; p = p.parent) if (!p.visible) return;
        const l = new THREE.LineSegments(new THREE.EdgesGeometry(o.geometry, 28), ink);
        l.applyMatrix4(o.matrixWorld); group.add(l);
      });
      scene.add(group);
    }
    const [a, b] = clip.lines, edge = lerp(-0.02, 1.02, ease((f - a) / (b - a))) * w;
    if (edge >= w) return;
    const was = view.scene; view.scene = this.wire;
    view.many(s => { const v = this.world(clip, clamp(s - clip.from, 0, clip.seconds), w / h); v.exposure = 1; v.back = this.night ||= new THREE.Color(this.c.ground).multiplyScalar(2.6); return v; }, t, open, Math.min(samples, 8));
    view.scene = was;
    x.save(); x.beginPath(); x.rect(Math.max(0, edge), 0, w, h); x.clip(); x.drawImage(view.gl.domElement, 0, 0, w, h); x.restore();
    if (edge > 0) { this.size(x, w, h); this.glow(this.c.glow, 4, 40); x.beginPath(); x.moveTo(edge, 0); x.lineTo(edge, h); x.stroke(); this.plain(); }
  }

  /** What the test device does: light to a panel, the box, an outlet. */
  device(x, f) {
    const { w, h, k, tall, c } = this, u = (a, b) => ease((f - a) / (b - a));
    const cy = (tall ? 0.4 : 0.4) * h, gap = (tall ? 330 : 470) * k, cx = w / 2, s = (tall ? 0.8 : 1.05) * k;
    const at = i => cx + (i - 1) * gap;
    // The panel, seen a little from the side.
    this.glow(c.glow, 4);
    const P = (a, b) => [at(0) + (a * 118 + b * 26) * s, cy + (b * 96 - a * 14) * s];
    this.path([P(-1, -1), P(1, -1), P(1, 1), P(-1, 1), P(-1, -1)], u(0.1, 1.1));
    x.globalAlpha = 0.6; for (let i = 1; i < 4; i++) { this.path([P(-1 + i / 2, -1), P(-1 + i / 2, 1)], u(0.5 + i * 0.1, 1.2 + i * 0.1)); if (i < 3) this.path([P(-1, -1 + i * 2 / 3), P(1, -1 + i * 2 / 3)], u(0.5 + i * 0.1, 1.2 + i * 0.1)); } x.globalAlpha = 1;
    // The box with its lamp.
    const B = [[-100, -62], [100, -62], [100, 62], [-100, 62], [-100, -62]].map(([a, b]) => [at(1) + a * s, cy + b * s]);
    this.path(B, u(0.7, 1.7));
    if (f > 1.7) { const on = (f * 1.0) % 1 < 0.5 ? 1 : 0.15; x.globalAlpha = on; x.fillStyle = '#7dffa0'; x.shadowColor = '#7dffa0'; x.shadowBlur = 30 * k; x.beginPath(); x.arc(at(1) + 66 * s, cy - 32 * s, 8 * s, 0, TAU); x.fill(); x.globalAlpha = 1; }
    // The outlet.
    this.glow(c.glow, 4);
    const O = [[-62, -100], [62, -100], [62, 100], [-62, 100], [-62, -100]].map(([a, b]) => [at(2) + a * s, cy + b * s]);
    this.path(O, u(1.3, 2.3));
    for (const y of [-46, 46]) { this.path([[at(2) - 18 * s, cy + (y - 14) * s], [at(2) - 18 * s, cy + (y + 12) * s]], u(1.9, 2.3)); this.path([[at(2) + 18 * s, cy + (y - 14) * s], [at(2) + 18 * s, cy + (y + 12) * s]], u(1.9, 2.3)); }
    // The way of the power, and light that runs along it.
    for (const [i, from, to] of [[0, 140, -112], [1, 112, -74]]) {
      const a = [at(i) + from * s, cy], b = [at(i + 1) + to * s, cy];
      this.glow(c.link, 3, 10); x.globalAlpha = 0.7; this.path([a, b], u(1.1 + i * 0.7, 1.9 + i * 0.7)); x.globalAlpha = 1;
      if (f > 2.6) for (let j = 0; j < 3; j++) { const p = (f * 0.55 + j / 3) % 1; x.fillStyle = c.glow; x.shadowColor = c.glow; x.shadowBlur = 24 * k; x.globalAlpha = smooth(2.6, 3.1, f) * Math.sin(p * Math.PI); x.beginPath(); x.arc(lerp(a[0], b[0], p), cy, 7 * k, 0, TAU); x.fill(); x.globalAlpha = 1; }
    }
    this.plain();
    [['Solar panel', 0], ['The device', 1], ['Wall outlet', 2]].forEach(([n, i]) => { x.globalAlpha = u(0.8 + i * 0.6, 1.5 + i * 0.6); this.hud.put(n, at(i), cy + 168 * s, 36, 600, c.muted, 'center'); x.globalAlpha = 1; });
  }

  /** The program's own bytes, as the build left them. */
  program(x, f) {
    const { w, h, k, c } = this, bytes = this.cut.program;
    if (!bytes) return;
    const step = 58 * k, row = 46 * k, cols = Math.floor((w - 100 * k) / step), rows = Math.ceil(h / row), x0 = (w - cols * step) / 2 + step / 2;
    this.hud.font(28, 400); x.textAlign = 'center'; x.textBaseline = 'alphabetic';
    const first = Math.floor(f * 5) * cols, slip = (f * 5 % 1) * row, head = (f * 0.8 % 1) * rows * cols;
    for (let r = 0; r <= rows; r++) for (let i = 0; i < cols; i++) {
      const n = r * cols + i, b = bytes[(first + n) % bytes.length], near = Math.exp(-Math.max(0, ((head - n) + rows * cols) % (rows * cols)) / 60);
      x.globalAlpha = 0.13 + 0.87 * near; x.fillStyle = near > 0.15 ? c.glow : c.muted;
      x.fillText(b.toString(16).padStart(2, '0'), x0 + i * step, r * row - slip + 30 * k);
    }
    x.globalAlpha = 1; x.textAlign = 'left';
    const g = x.createLinearGradient(0, h * 0.35, 0, h); g.addColorStop(0, 'rgba(30,24,20,0)'); g.addColorStop(0.5, 'rgba(30,24,20,.93)'); g.addColorStop(1, 'rgba(30,24,20,1)');
    x.fillStyle = g; x.fillRect(0, 0, w, h);
  }

  /** Where a province's circle stands, and how big: its area is the power that it made. */
  spot(p) {
    const { w, h, k, tall } = this, [px, py] = this.cut.places[p.short];
    const wide = tall ? w - 130 * k : 1560 * k, high = tall ? 720 * k : 520 * k;
    return { x: (w - wide) / 2 + px * wide, y: (tall ? 330 : 190) * k + py * high, r: Math.sqrt(p.generated / 195.1e6) * (tall ? 118 : 150) * k };
  }
  circle(p, at, on, sent) {
    const { x, k, c } = this;
    if (on <= 0) return;
    x.globalAlpha = 0.22 * on; x.fillStyle = c.glow; x.beginPath(); x.arc(at.x, at.y, at.r * on, 0, TAU); x.fill();
    x.globalAlpha = on; this.glow(c.glow, 3, 16); x.beginPath(); x.arc(at.x, at.y, at.r * on, 0, TAU); x.stroke();
    // What it sent to other provinces, on the same scale, set in the foot of its own circle.
    const r = at.r * Math.sqrt((p.to_provinces || 0) / p.generated) * sent;
    if (r > 0.5) { x.fillStyle = c.house; x.shadowColor = c.house; x.shadowBlur = 26 * k; x.beginPath(); x.arc(at.x, at.y + at.r - r, r, 0, TAU); x.fill(); }
    this.plain(); x.globalAlpha = 1;
  }

  large() { const { w, h, k, tall } = this; return { x: tall ? w / 2 : w * 0.6, y: tall ? h * 0.37 : h * 0.355, r: (tall ? 330 : 285) * k }; }
  /** The feeder draws back to one point of light inside its province. */
  province(x, f, clip, how) {
    const { w, h, k, c, tall, view, cut } = this, p = cut.canada.provinces.find(q => q.short === clip.of);
    const mid = this.large();
    const home = { x: mid.x - mid.r * 0.55, y: mid.y - mid.r * 0.2 };
    const back = ease(f / 2.6), stays = 1 - smooth(clip.seconds - 0.5, clip.seconds - 0.05, f);
    this.circle(p, mid, smooth(1.0, 2.8, f), ease((f - clip.sent) / 1.2));
    if (back < 1) {
      const shot = clip.shrinks, was = { shot: { ...shot, hold: true }, seconds: 1, from: how.t, raise: undefined };
      view.many(() => this.world(was, 0, w / h), how.t, 0, how.samples);
      this.film.speed = 1;
      const size = Math.exp(lerp(0, Math.log(0.004), back)), cx = lerp(w / 2, home.x, smooth(0, 0.75, back)), cy = lerp(h / 2, home.y, smooth(0, 0.75, back));
      x.save(); x.globalAlpha = 1 - smooth(0.82, 1, back);
      const round = lerp(0.02, 0.5, smooth(0, 0.35, back)) * Math.min(w, h) * size;
      const side = lerp(w, Math.min(w, h), smooth(0, 0.5, back)) * size, tallSide = Math.min(w, h) === h ? h * size : lerp(h, w, smooth(0, 0.5, back)) * size;
      x.beginPath(); x.roundRect(cx - side / 2, cy - tallSide / 2, side, tallSide, Math.min(side, tallSide) * Math.min(0.5, round / (Math.min(w, h) * size || 1))); x.clip();
      x.drawImage(view.gl.domElement, cx - w * size / 2, cy - h * size / 2, w * size, h * size);
      x.restore(); this.size(x, w, h);
    }
    const spark = smooth(1.8, 2.6, f) * stays;
    if (spark > 0) { x.globalAlpha = spark; x.fillStyle = c.ink; x.shadowColor = c.glow; x.shadowBlur = 40 * k; x.beginPath(); x.arc(home.x, home.y, (5 + 1.2 * Math.sin(f * 3)) * k, 0, TAU); x.fill(); this.plain(); this.hud.put('one feeder, not to scale', home.x + 22 * k, home.y + 10 * k, 32, 400, c.ink); x.globalAlpha = 1; }
    x.globalAlpha = smooth(clip.sent + 0.4, clip.sent + 1.1, f) * stays;
    if (tall) this.hud.put(`${one(p.to_provinces / 1e6)} TWh to other provinces`, mid.x, mid.y + mid.r + 54 * k, 36, 600, c.ink, 'center');
    else { this.hud.put(`${one(p.to_provinces / 1e6)} TWh`, mid.x + mid.r * 0.62, mid.y + mid.r * 0.9, 44, 700, c.ink); this.hud.put('sent to other provinces', mid.x + mid.r * 0.62, mid.y + mid.r * 0.9 + 44 * k, 34, 400, c.ink); }
    x.globalAlpha = 1;
  }

  /** Every province by what it made, and inside it what it sent to the others. */
  country(x, f, clip) {
    const { k, c, cut } = this, all = cut.canada.provinces.filter(p => cut.places[p.short]);
    const order = [...all].sort((a, b) => (b.short === clip.of) - (a.short === clip.of) || cut.places[a.short][0] - cut.places[b.short][0]);
    const lit = {};
    order.forEach((p, i) => { lit[p.short] = p.short === clip.of ? 1 : ease((f - 0.7 - i * 0.16) / 0.9); });
    const large = this.large(), home = ease(f / 1.5), labels = smooth(1.2, 1.9, f);
    this.glow(c.muted, 2, 0);
    for (const [a, b] of cut.links) {
      const [p, q] = [a, b].map(s => this.spot(all.find(o => o.short === s))), d = Math.hypot(q.x - p.x, q.y - p.y), [ux, uy] = [(q.x - p.x) / d, (q.y - p.y) / d];
      x.globalAlpha = 0.5 * Math.pow(Math.min(lit[a], lit[b], smooth(1.6, 2.6, f)), 3);
      if (d > p.r + q.r + 4) { x.beginPath(); x.moveTo(p.x + ux * p.r, p.y + uy * p.r); x.lineTo(q.x - ux * q.r, q.y - uy * q.r); x.stroke(); }
    }
    x.globalAlpha = 1;
    for (const p of order) {
      const s = this.spot(p), own = p.short === clip.of;
      if (own) for (const a of ['x', 'y', 'r']) s[a] = lerp(large[a], s[a], home);
      this.circle(p, s, lit[p.short], own ? 1 : ease((f - clip.sent) / 1.4));
      x.globalAlpha = Math.min(labels, lit[p.short]);
      if (s.r > 80 * k) { this.hud.put(p.short, s.x, s.y - s.r * 0.2, 42, 700, c.ink, 'center'); this.hud.put(one(p.generated / 1e6), s.x, s.y - s.r * 0.2 + 40 * k, 34, 400, c.ink, 'center'); }
      else { this.hud.put(p.short, s.x, s.y - s.r - 50 * k, 34, 700, c.ink, 'center'); this.hud.put(one(p.generated / 1e6), s.x, s.y - s.r - 16 * k, 32, 400, c.ink, 'center'); }
      x.globalAlpha = 1;
    }
    // The key.
    const m = (this.tall ? 64 : 110) * k, y = (this.tall ? 200 : 178) * k;
    x.globalAlpha = smooth(1.2, 2, f); x.fillStyle = c.glow; x.beginPath(); x.arc(m + 12 * k, y - 11 * k, 12 * k, 0, TAU); x.fill(); this.hud.put('TWh made in 2025', m + 40 * k, y, 32, 400, c.ink);
    x.globalAlpha = smooth(clip.sent, clip.sent + 0.8, f); x.fillStyle = c.house; x.beginPath(); x.arc(m + 12 * k, y + 37 * k, 12 * k, 0, TAU); x.fill(); this.hud.put('TWh sent to other provinces', m + 40 * k, y + 48 * k, 32, 400, c.ink);
    x.globalAlpha = 1;
  }

  /** The loop: each step lights as it is spoken of, and what fails goes round again. */
  loop(x, f, clip) {
    const { w, h, k, c, tall } = this, steps = clip.steps, n = steps.length;
    const [cx, cy, rx, ry] = [w / 2, (tall ? 0.4 : 0.385) * h, (tall ? 330 : 560) * k, (tall ? 330 : 235) * k];
    const angle = i => (i / n) * TAU - Math.PI * (tall ? 0.5 : 0.75), P = a => [cx + rx * Math.cos(a), cy + ry * Math.sin(a)];
    const times = steps.map(s => s.at), again = clip.again;
    // How far round the light has come.
    let turn = 0;
    for (let i = 0; i < n; i++) turn = f >= times[i] ? i : turn;
    const next = turn < n - 1 ? times[turn + 1] : again, into = ease((f - next + 1) / 1);
    const far = f < again ? turn + into : n + (f - again) * 1.1;
    this.glow(c.line, 4, 0); x.beginPath(); x.ellipse(cx, cy, rx, ry, 0, 0, TAU); x.globalAlpha = smooth(0, 1, f); x.stroke(); x.globalAlpha = 1;
    this.glow(c.glow, 6, 26); x.beginPath(); x.ellipse(cx, cy, rx, ry, 0, angle(0), angle(Math.min(n, far))); x.stroke();
    const [hx, hy] = P(angle(far)); x.fillStyle = c.ink; x.shadowBlur = 50 * k; x.beginPath(); x.arc(hx, hy, 11 * k, 0, TAU); x.fill(); this.plain();
    // A second light keeps going round what is lit, so that the loop is never still.
    const round = Math.min(n, far), lap = (f * 0.45) % 1;
    if (round > 0.9) { const [qx, qy] = P(angle(lap * round)); x.globalAlpha = Math.sin(lap * Math.PI); x.fillStyle = c.glow; x.shadowColor = c.glow; x.shadowBlur = 36 * k; x.beginPath(); x.arc(qx, qy, 7 * k, 0, TAU); x.fill(); this.plain(); x.globalAlpha = 1; }
    steps.forEach((s, i) => {
      const [px, py] = P(angle(i)), on = smooth(s.at - 0.2, s.at + 0.6, f), now = f >= s.at && f < (times[i + 1] ?? again);
      const bw = (tall ? 300 : 380) * k, bh = 104 * k;
      x.fillStyle = c.card; x.beginPath(); x.roundRect(px - bw / 2, py - bh / 2, bw, bh, 16 * k); x.fill();
      this.glow(on > 0 ? c.glow : c.line, now ? 4 : 2.5, now ? 34 : 8 * on); x.globalAlpha = 0.35 + 0.65 * on; x.beginPath(); x.roundRect(px - bw / 2, py - bh / 2, bw, bh, 16 * k); x.stroke(); this.plain();
      this.hud.put(s.name, px, py + 15 * k, tall ? 40 : 44, 700, on > 0.5 ? c.ink : c.muted, 'center'); x.globalAlpha = 1;
    });
    if (clip.centre) { x.globalAlpha = smooth(clip.centre.at, clip.centre.at + 0.8, f); this.hud.put(clip.centre.says, cx, cy + 18 * k, 56, 700, c.glow, 'center'); x.globalAlpha = 1; }
  }

  /** The name, with light rising from the foot. The name fades in with its glow and does not move. */
  end(x, f, clip) {
    const { w, h, k, c, cut } = this, up = ease(f / 2.4);
    const g = x.createRadialGradient(w / 2, h * 1.22, 0, w / 2, h * 1.22, Math.max(w, h) * 0.78);
    g.addColorStop(0, `rgba(245,165,107,${0.42 * up})`); g.addColorStop(0.45, `rgba(242,96,63,${0.16 * up})`); g.addColorStop(1, 'rgba(30,24,20,0)');
    x.fillStyle = g; x.fillRect(0, 0, w, h);
    x.globalAlpha = up; x.fillStyle = c.glow; x.shadowColor = c.glow; x.shadowBlur = 60 * k; x.fillRect(0, h - 6 * k, w, 6 * k); this.plain();
    const high = (clip.high ?? 250) * k, wide = high * cut.mark.width / cut.mark.height;
    x.globalAlpha = smooth(0.4, 1.9, f); x.shadowColor = 'rgba(242,96,63,.45)'; x.shadowBlur = 70 * k; x.drawImage(cut.mark, (w - wide) / 2, h * (this.tall ? 0.3 : 0.2), wide, high); this.plain(); x.globalAlpha = 1;
  }
}
