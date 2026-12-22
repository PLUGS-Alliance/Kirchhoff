import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { load, clamp } from './data.js';
import { Device } from './device.js';
import { Place } from './place.js';
import { Film } from './film.js';
import { Hud } from './hud.js';
import { Renderer } from './render.js';
import { about } from './part.js';
import { Cut, loadCut } from './cut.js';

const ask = Object.fromEntries(new URLSearchParams(location.hash.slice(1)));
const making = ask.film === '1';
if (making) document.body.classList.add('film');
const $ = id => document.getElementById(id);
const words = $('words');

await document.fonts.load('700 20px "Atkinson Hyperlegible Next"').catch(() => {});
const data = await load(scene => { document.title = `${scene.name}: from one part to the feeder`; });
const device = new Device(data);
const place = new Place(data, device);
const film = new Film(data, device, place);
const hud = new Hud(film);
const size = () => (making ? [+ask.w || 1920, +ask.h || 1080] : [innerWidth, innerHeight]);
const sharp = making ? 1 : Math.min(devicePixelRatio, 2);
const [w0, h0] = size();
const view = new Renderer({ film: making, width: w0, height: h0, ratio: sharp });
view.scene.add(device.root, place.root);
$('stage').append(view.gl.domElement);
$('busy').remove();
place.live = !making;
window.film = film;
window.view = view;

if (making) {
  words.width = w0; words.height = h0;
  const both = document.createElement('canvas');
  both.width = w0; both.height = h0;
  const x = both.getContext('2d'), over = words.getContext('2d');
  /** One frame of the film, as a JPEG sent to the program that renders it. */
  window.frame = async (t, samples, open, to, bare) => {
    view.many(s => film.at(s, w0 / h0), t, open, samples);
    film.at(t, w0 / h0);
    x.drawImage(view.gl.domElement, 0, 0, w0, h0);
    if (!bare) { hud.draw(over, w0, h0); x.drawImage(words, 0, 0); }
    const blob = await new Promise(ok => both.toBlob(ok, 'image/jpeg', 0.95));
    await fetch(to, { method: 'POST', body: blob });
  };
  if (ask.cut) {
    const cut = window.cut = new Cut(await loadCut(ask.cut), film, hud, view);
    window.frame = async (t, samples, open, to) => {
      cut.draw(x, t, samples, open, w0, h0, over);
      const blob = await new Promise(ok => both.toBlob(ok, 'image/jpeg', 0.95));
      await fetch(to, { method: 'POST', body: blob });
    };
  }
  window.ready = true;
} else {
  const controls = new OrbitControls(view.camera, view.gl.domElement);
  controls.enableDamping = true; controls.dampingFactor = 0.08; controls.enabled = true;
  let t = clamp(+ask.t || 0, 0, film.seconds), playing = ask.play !== '0', alone = film.of[ask.level] || null, free = false, last = 0;
  if (alone) t = alone.from;
  const chips = film.levels.map(l => {
    const b = document.createElement('button');
    b.type = 'button'; b.textContent = l.title;
    b.onclick = () => { alone = alone === l ? null : l; t = l.from + 0.01; free = false; playing = true; card.style.display = 'none'; };
    $('levels').append(b);
    return b;
  });
  const card = $('card');
  $('play').onclick = () => { playing = !playing; if (playing) free = false; };
  $('scrub').oninput = e => { t = +e.target.value * film.seconds; alone = null; free = false; playing = false; dirty = true; };
  let dirty = true, ratio = sharp, slow = 0, quick = 0, foot = 0, spoken = null;
  const fit = () => {
    const [w, h] = size();
    view.camera.aspect = w / h;
    view.gl.setPixelRatio(ratio); view.gl.setSize(w, h);
    words.width = w * sharp; words.height = h * sharp;
    foot = $('bar').offsetHeight * sharp;
    dirty = true;
  };
  addEventListener('resize', fit);
  fit();
  controls.addEventListener('start', () => { if (!free) { playing = false; free = true; controls.target.copy(seen.at); } });
  controls.addEventListener('change', () => { dirty = true; });
  let seen = null;
  // A tap on a part says what it is, what it does in the circuit, and which pins of the chip it hangs on.
  const ray = new THREE.Raycaster();
  let down = null;
  view.gl.domElement.addEventListener('pointerdown', e => { down = [e.clientX, e.clientY]; });
  view.gl.domElement.addEventListener('pointerup', e => {
    if (!down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 6) return;
    ray.setFromCamera(new THREE.Vector2(e.clientX / innerWidth * 2 - 1, 1 - e.clientY / innerHeight * 2), view.camera);
    ray.near = 0; ray.far = 5;
    const shown = device.picks.filter(m => { for (let o = m; o; o = o.parent) if (!o.visible) return false; return true; });
    const hit = ray.intersectObjects(shown, false).map(h => device.nameAt(h)).find(n => n);
    const html = hit && about(data.scene, device, hit);
    if (!html) { card.style.display = 'none'; return; }
    playing = false; dirty = true;
    card.innerHTML = html; card.style.display = 'block';
    card.querySelector('.close').onclick = () => { card.style.display = 'none'; };
  });
  view.gl.setAnimationLoop(time => {
    const step = Math.min(0.1, (time - last) / 1000), long = time - last;
    last = time;
    if (playing) {
      t += step;
      if (alone && t >= alone.to) t = alone.from;
      if (t >= film.seconds) t = 0;
    }
    const moved = free && controls.update();
    if (!playing && !dirty && !moved) return;
    dirty = false;
    const [w, h] = size();
    seen = film.at(t, w / h);
    if (free) {
      const c = view.camera, far = c.position.distanceTo(controls.target), d = c.position.clone().sub(controls.target);
      Object.assign(seen, { at: controls.target.clone(), dist: far, turn: Math.atan2(d.x, d.z), up: Math.asin(clamp(d.y / far, -1, 1)) });
    }
    view.live(seen);
    hud.draw(words.getContext('2d'), words.width, words.height, foot);
    // Softer when frames come slowly, sharp again when there is time.
    if (long > 24) { if (++slow > 5 && ratio > 1) { ratio = Math.max(1, ratio - 0.25); slow = 0; fit(); } quick = 0; } else { slow = Math.max(0, slow - 1); if (++quick > 240 && ratio < sharp) { ratio = Math.min(sharp, ratio + 0.25); quick = 0; fit(); } }
    if (!playing && ratio < sharp && !moved) { ratio = sharp; fit(); }
    $('play').textContent = playing ? 'Pause' : 'Play';
    $('scrub').value = t / film.seconds;
    const level = film.now.level;
    chips.forEach((b, i) => b.setAttribute('aria-pressed', String(film.levels[i] === (alone || level))));
    if (spoken !== level) { spoken = level; $('spoken').textContent = `${level.title}. ${level.says} ${level.more} ${level.note}`; }
    window.ready = true;
  });
}
