// The timeline: at each second of the film, where the camera is, what has been put together, and which second of which
// saved run is on show. Everything is a function of the time alone, so any frame can be drawn at any moment.
import * as THREE from 'three';
import { HOVER } from './device.js';
import { clamp, smooth, lerp, ease, colour } from './data.js';

const V = (x, y, z) => new THREE.Vector3(x, y, z);
const RAD = Math.PI / 180;

export class Film {
  constructor(data, device, place) {
    Object.assign(this, { data, device, place, scene: data.scene, runs: data.runs });
    let at = 0;
    this.levels = this.scene.levels.map(l => { const from = at; at += +l.seconds; return { ...l, from, to: at }; });
    this.seconds = at;
    this.speed = 1; // how fast a cut (cut.js) runs through this timeline
    this.of = Object.fromEntries(this.levels.map(l => [l.id, l]));
    this.anchors();
    this.keys = this.levels.flatMap(l => l.camera.map(c => {
      const a = this.anchor[c.on] || this.anchor.box;
      return { t: l.from + c.at * l.seconds, at: a.at.clone().add(V(0, c.on === 'hero' ? HOVER : 0, 0)), turn: c.turn * RAD, up: c.up * RAD, dist: Math.log(c.far * a.size), lens: c.lens ?? null };
    }));
    this.tone = { studio: colour('surface-100'), dusk: colour('glow-soft'), day: new THREE.Color('#e6ddd0'), warm: colour('glow'), white: new THREE.Color('#ffffff') };
    this.tone.studio.multiplyScalar(0.8);
  }

  anchors() {
    const d = this.device, p = this.place, s = this.scene;
    const whole = new THREE.Box3(V(0, 0, 0), V(d.width, d.top + 0.02, d.height)), box = new THREE.Box3(V(-0.01, -0.003, -0.01), V(d.width + 0.03, d.box.lid * 0.001, d.height + 0.01));
    this.anchor = {
      hero: d.anchor(d.bounds[s.hero]), lamp: d.anchor(d.bounds[s.lamp] || d.bounds[s.hero]), signals: d.anchor(d.signalBounds),
      board: d.anchor(whole), box: d.anchor(box),
      outlet: { at: p.outletAt.clone().add(V(0, -0.01, 0.05)), size: 0.16 },
      cord: { at: V(0.26, 0.2, p.wallAt * 0.5), size: 0.5 },
      wall: { at: V(-0.12, 0.3, p.wallAt * 0.5), size: 1.45 },
      house: { at: p.middle.clone().setY(p.tall * 0.42), size: Math.hypot(p.w, p.d, p.tall) / 2 },
      block: p.blockBounds, street: p.townBounds,
    };
    if (!p.blockBounds) this.anchor.block = this.anchor.street = this.anchor.house;
  }

  /** Smooth through all the keys: the distance by its logarithm, for the path runs from centimetres to a kilometre. */
  camera(t) {
    const k = this.keys;
    if (t <= k[0].t) return { ...k[0], dist: Math.exp(k[0].dist) };
    if (t >= k[k.length - 1].t) return { ...k[k.length - 1], dist: Math.exp(k[k.length - 1].dist) };
    let i = 0;
    while (k[i + 1].t < t) i++;
    const [a, b] = [k[i], k[i + 1]], h = b.t - a.t, u = (t - a.t) / h;
    const slope = (get, j) => {
      if (j <= 0 || j >= k.length - 1) return 0;
      const s0 = (get(k[j]) - get(k[j - 1])) / (k[j].t - k[j - 1].t), s1 = (get(k[j + 1]) - get(k[j])) / (k[j + 1].t - k[j].t);
      return s0 * s1 <= 0 ? 0 : 2 * s0 * s1 / (s0 + s1); // the harmonic mean: it never runs past a key
    };
    const [u2, u3] = [u * u, u * u * u];
    const go = get => get(a) * (2 * u3 - 3 * u2 + 1) + slope(get, i) * h * (u3 - 2 * u2 + u) + get(b) * (3 * u2 - 2 * u3) + slope(get, i + 1) * h * (u3 - u2);
    const dist = go(x => x.dist);
    // While the camera flies far out or in, what it looks at moves in step with the distance, so that the picture stays calm.
    const [e0, e1, e] = [Math.exp(a.dist), Math.exp(b.dist), Math.exp(dist)];
    const plain = V(go(x => x.at.x), go(x => x.at.y), go(x => x.at.z));
    const share = Math.abs(b.dist - a.dist) > 0.05 ? clamp((e - e0) / (e1 - e0)) : u;
    const stepped = a.at.clone().lerp(b.at, share);
    return { at: plain.lerp(stepped, smooth(0.5, 1.2, Math.abs(b.dist - a.dist))), turn: go(x => x.turn), up: go(x => x.up), dist: e };
  }

  level(t) { return this.levels.find(l => t < l.to) || this.levels[this.levels.length - 1]; }

  /** Which run a level shows at its second `f`: the run, its own second, how fast it goes, and what the clock reads. */
  playing(level, f) {
    const list = level.plays || [];
    const p = list.find(p => f < p.to) || list[list.length - 1];
    if (!p || f < p.from) return null;
    const run = this.runs[p.run];
    if (!run) return null;
    const slope = (p.ends - p.begins) / (p.to - p.from), rate = slope * this.speed;
    // The runs meet where the drivers first run: from that, how long the power has been on.
    this.starts ||= Object.fromEntries(['wait', 'first', 'start'].map(n => { const r = this.runs[n]; return [n, r ? r.time[r.level.RUN.indexOf(1)] : 0]; }));
    const since = p.run in this.starts && this.starts.wait ? this.starts.wait - this.starts[p.run] : null;
    return { since, ...p, pins: run, second: Math.min(p.ends, p.begins + (f - p.from) * slope), rate };
  }

  /** Sets the whole world for the time and gives the view: camera, lights, mist. `width` over `height` is `aspect`. */
  at(t, aspect = 16 / 9) {
    t = clamp(t, 0, this.seconds - 1e-4);
    const { of, device: d, place: p, runs, tone } = this;
    const local = id => (of[id] ? clamp((t - of[id].from) / of[id].seconds) : 0);
    const past = id => (of[id] ? t - of[id].from : -1);
    const level = this.level(t), f = t - level.from;
    this.now = { t, level, f };

    d.pose(local('board'), local('enclosure'));
    // The lamp and the signals: the mean of each pin over the time that a frame shows.
    const play = (level.id === 'firmware' || level.id === 'wall') ? this.playing(level, f) : null;
    this.now.play = play;
    const frame = 1 / 30;
    const signal = level.id === 'firmware' ? smooth(0, 0.6, f) * (1 - smooth(level.seconds - 0.6, level.seconds, f)) : 0;
    d.drive((line, late) => {
      if (!play) return 0;
      const s = play.second - late * play.rate;
      return play.pins.names.includes(line.column) ? play.pins.mean(line.column, s - frame * play.rate, s) : 0;
    }, signal);
    d.commit();

    // The way out of the studio: the world comes out of the dark as the mist draws back.
    const w = past('wall'), out = smooth(0, 2.6, w);
    const homeF = past('home'), feedF = past('feeder');
    p.table.visible = w < 2.6;
    p.near.visible = p.own.visible = w > 0;
    p.plugIn(clamp(w / 3));
    const share = level.id === 'wall' && play && runs.power && play.run === 'start' ? clamp(runs.power.at(play.second) / parseFloat(this.scene.rated)) : homeF >= 0 ? 0.6 : 0;
    this.now.watts = level.id === 'wall' && play && play.run === 'start' ? runs.power.at(play.second) : 0;
    p.flow(share * (homeF > 3 ? 0 : 1), (t * 0.22) % 1);

    // The sun: a fair morning at the wall; in the year, the sun's own place over Calgary; on the street, the made day's.
    let day = 100, hour = 10, light = 1, snow = 0;
    if (homeF >= 0 && runs.year) {
      const y = runs.year, n = of.home.seconds, best = y.best;
      const k = this.split ||= { day: [0.9, 5.2], year: [5.6, n - 1.2] };
      if (homeF < k.day[1]) {
        day = best; hour = homeF < k.day[0] ? lerp(10, 5, ease(homeF / k.day[0])) : lerp(5, 22.5, (homeF - k.day[0]) / (k.day[1] - k.day[0]));
        this.now.day = homeF >= k.day[0] ? { day, hour } : null;
        this.now.year = null;
        p.setYear(0, 0);
      } else {
        const u = clamp((homeF - k.year[0]) / (k.year[1] - k.year[0]));
        day = u * y.days; hour = lerp(-1.5, 12, ease((homeF - k.day[1]) / 0.7));
        this.now.day = null; this.now.year = { day };
        p.setYear(day, smooth(0, 1.5, feedF));
        if (feedF > 0) { day = 80; hour = 12; }
      }
      const at = y.day.week[Math.floor(clamp(day, 0, y.days - 1))];
      snow = smooth(1.5, -3.5, at);
      const last = y.day.week[Math.floor(clamp(best, 0, y.days - 1))];
      if (homeF < k.day[1]) snow = smooth(1.5, -3.5, last) * smooth(0, 1.2, homeF);
      const hourNow = Math.floor(clamp(day, 0, y.days - 1)) * 24 + Math.floor(clamp(hour, 0, 23));
      this.now.pump = homeF < k.day[1] ? y.hour.heating[hourNow] + y.hour.cooling[hourNow] : (y.day.heat[Math.floor(clamp(day, 0, y.days - 1))] + y.day.cool[Math.floor(clamp(day, 0, y.days - 1))]) / 24 * 1000;
    } else { this.now.day = this.now.year = null; p.setYear(0, 0); }
    p.town.visible = feedF > 0;
    let far = 0;
    if (feedF > 0 && runs.street) {
      const n = of.feeder.seconds;
      far = smooth(0.1 * n, 0.62 * n, feedF);
      const clock = feedF < 0.16 * n ? lerp(8.4, 9, feedF / (0.16 * n)) : feedF < 0.84 * n ? lerp(9, 12.1, (feedF - 0.16 * n) / (0.68 * n)) : lerp(12.1, 13, (feedF - 0.84 * n) / (0.16 * n));
      this.now.clock = clock;
      day = 80; hour = lerp(12, clock, smooth(0, 1.4, feedF));
      snow = lerp(snow, 0, smooth(0, 1.2, feedF));
      p.feederAt(clock * 3600, far);
    } else this.now.clock = null;

    const decl = 0.40928 * Math.sin(2 * Math.PI * (285 + day) / 365), sky = this.scene.sky, round = 2 * Math.PI * (day - 80) / 364;
    // The sun's own time: the clock's, moved by how far the place lies from its time zone's meridian and by the equation of time.
    const solar = hour + (sky.longitude - sky.meridian) / 15 + (9.87 * Math.sin(2 * round) - 7.53 * Math.cos(round) - 1.5 * Math.sin(round)) / 60;
    const turn = (solar - 12) * 15 * RAD, lat = sky.latitude * RAD;
    const sun = V(-Math.cos(decl) * Math.sin(turn), Math.sin(lat) * Math.sin(decl) + Math.cos(lat) * Math.cos(decl) * Math.cos(turn), Math.sin(lat) * Math.cos(decl) * Math.cos(turn) - Math.cos(lat) * Math.sin(decl));
    light = smooth(-0.04, 0.34, sun.y);
    const night = 1 - smooth(-0.06, 0.12, sun.y);
    p.weather(snow, homeF >= 0 ? night : 0, homeF >= 0 ? clamp((this.now.pump || 0) / 3500) : 0);
    if (sun.y < 0.1) { sun.y = Math.max(0.1, Math.abs(sun.y)); }
    sun.normalize();

    const view = this.camera(t);
    const wide = Math.pow(Math.max(1, 1.55 / aspect), 0.85);
    view.dist *= wide;
    const studio = V(-0.45, 0.82, 0.36).normalize();
    view.sun = studio.lerp(sun, out).normalize();
    const low = 1 - smooth(0.1, 0.55, sun.y);
    const evening = far; // the street is drawn darker as the camera rises, so that its lights show
    const paper = tone.dusk.clone().lerp(tone.day, light * (1 - evening * 0.93));
    view.back = tone.studio.clone().lerp(paper.lerp(tone.studio, night * 0.75), out);
    view.sunColour = tone.white.clone().lerp(tone.warm, out * low * 0.75);
    view.sunPower = lerp(2.5, 2.7 * light * (1 - evening * 0.84), out);
    view.skyColour = tone.white.clone().lerp(tone.day, out * 0.6);
    view.sky = lerp(1.0, (0.12 + 0.95 * light) * (1 - evening * 0.8), out);
    view.shine = Math.round(lerp(0.75, (0.1 + 0.36 * light) * (1 - evening * 0.7), out) * 50) / 50;
    view.exposure = lerp(1.05, 0.88, out) * (1 - 0.5 * evening);
    view.softness = lerp(0.75, 0.07, out);
    const down = smooth(-0.8, 1.2, past('firmware')) * (1 - smooth(-0.4, 1.4, past('enclosure')));
    view.sunPower *= 1 - 0.72 * down; view.sky *= 1 - 0.55 * down; view.shine = Math.round(view.shine * (1 - 0.5 * down) * 50) / 50;
    const near = view.dist;
    view.fog = w <= 0 ? [near + 0.5, near + 1.6] : homeF < 0 ? [near * lerp(1, 1.6, out) + lerp(0.5, 3, out), near + lerp(1.6, 28, out * out)] : feedF <= 0 ? [near + lerp(3, 14, smooth(0, 3, homeF)), near + lerp(28, 70, smooth(0, 3, homeF))] : [near + lerp(14, 500, smooth(0.5, 5, feedF)), near + lerp(70, 2400, smooth(0.3, 5, feedF))];
    view.lens = t < of.enclosure?.from ? 0.012 : lerp(0.008, 0.0035, out) * (feedF > 0 ? 0.6 : 1);
    view.focus = 1;
    // The subject stands over the words, not behind them.
    view.raise = aspect > 1 ? lerp(0.17, 0.24, clamp(homeF)) : 0.04;
    view.aside = aspect > 1 ? 0.16 * smooth(0.2, 2.5, t) * (1 - smooth(6, 10, feedF)) : 0; // and beside the card
    view.span = feedF > 0 ? 0.62 : 0.55;
    return view;
  }
}
