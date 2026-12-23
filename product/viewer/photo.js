// A photograph of a built unit beside the model: open the viewer with #photo=1, choose a photograph, and mark on it the
// board's corners and mounting holes that can be seen, four or more. From those and the board's own size it works out where
// the camera stood, draws the model from there, and lays it over the photograph. The photograph stays in the browser:
// nothing is sent anywhere.

/// The camera that saw points of a flat board. Each mark is [x, y, u, v]: a point's place on the board in millimetres, y
/// towards the front, and its place on the photograph in pixels from the middle, y down. It gives the lens in pixels, the
/// board's own axes as the camera sees them, where the board's zero lies, and the furthest that a mark is off, in pixels.
export function camera_of(marks) {
  // A first answer from the flat map between the board and the photograph, in units near one so that the sums hold.
  const m = 100, p = Math.max(...marks.flatMap(k => [Math.abs(k[2]), Math.abs(k[3])]), 1);
  const rows = marks.flatMap(([x, y, u, v]) => { [x, y, u, v] = [x / m, y / m, u / p, v / p]; return [[x, y, 1, 0, 0, 0, -u * x, -u * y, u], [0, 0, 0, x, y, 1, -v * x, -v * y, v]]; });
  const h = least(rows);
  if (!h) return null;
  const a = [h[0], h[3], h[6]], b = [h[1], h[4], h[7]], c = [h[2], h[5], 1];
  // The board's two edges are square to each other and drawn at one scale: two equations for the lens.
  const e = [a[2] * b[2], a[2] * a[2] - b[2] * b[2]];
  const q = [a[0] * b[0] + a[1] * b[1], a[0] * a[0] + a[1] * a[1] - b[0] * b[0] - b[1] * b[1]];
  const inverse = -(e[0] * q[0] + e[1] * q[1]) / (q[0] * q[0] + q[1] * q[1]);
  // Seen from straight above, the marks say nothing of the lens: a common one starts the search.
  let lens = inverse > 0 ? 1 / Math.sqrt(inverse) : 2.5;
  const back = w => [w[0] / lens, w[1] / lens, w[2]];
  const scale = 2 / (long(back(a)) + long(back(b))) * (c[2] < 0 ? -1 : 1);
  let place = times(back(c), scale * m);
  let axes = square(times(back(a), scale), times(back(b), scale));
  lens *= p;
  // Then the camera that all the marks agree with best: Gauss and Newton's steps on the lens, three turns and the place.
  const seen = (lens, axes, place) => marks.map(([x, y]) => { const w = [0, 1, 2].map(k => axes[0][k] * x + axes[1][k] * y + place[k]); return [lens * w[0] / w[2], lens * w[1] / w[2]]; });
  const moved = s => [lens * Math.exp(s[0]), axes.map(w => turned(w, s.slice(1, 4))), place.map((w, k) => w + s[4 + k] * 100)];
  const off = s => seen(...moved(s)).flatMap(([u, v], k) => [u - marks[k][2], v - marks[k][3]]);
  const none = [0, 0, 0, 0, 0, 0, 0];
  const size = v => v.reduce((t, x) => t + x * x, 0);
  let held = 1e-3;
  for (let round = 0; round < 60; round++) {
    const now = off(none), each = none.map((_, k) => { const s = [...none]; s[k] = 1e-5; return off(s).map((v, i) => (v - now[i]) / 1e-5); });
    // Held back where a full step would overshoot, by rows that ask each step to be small.
    const hold = each.map((col, k) => [...none.map((_, j) => (j === k ? Math.sqrt(held * size(col)) : 0)), 0]);
    const step = least([...now.map((v, i) => [...each.map(col => col[i]), -v]), ...hold]);
    if (!step || !(size(off(step)) < size(now))) { held *= 10; if (held > 1e6) break; continue; }
    const gained = size(now) - size(off(step));
    [lens, axes, place] = moved(step);
    axes = square(axes[0], axes[1]);
    held /= 10;
    if (gained < 1e-12) break;
  }
  const miss = Math.max(...seen(lens, axes, place).map(([u, v], k) => Math.hypot(u - marks[k][2], v - marks[k][3])));
  return place[2] > 0 && Number.isFinite(miss) ? { lens, right: axes[0], down: axes[1], into: axes[2], place, miss } : null;
}
/// Three axes made exactly square from two that nearly are: each gives way by half.
function square(right, down) {
  const off = dot(right, down) / 2, r = unit(less(right, times(down, off))), d0 = unit(less(down, times(right, off)));
  const into = unit(cross(r, d0));
  return [r, cross(into, r), into];
}
/// A direction turned by a small turn, given as its axis times its angle.
function turned(w, by) {
  const angle = long(by);
  if (angle < 1e-15) return w;
  const n = times(by, 1 / angle), side = cross(n, w), along = dot(n, w);
  return w.map((v, k) => v * Math.cos(angle) + side[k] * Math.sin(angle) + n[k] * along * (1 - Math.cos(angle)));
}
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const long = a => Math.sqrt(dot(a, a));
const times = (a, s) => a.map(x => x * s);
const less = (a, b) => a.map((x, k) => x - b[k]);
const unit = a => times(a, 1 / long(a));
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/// The least squares answer to rows of coefficients with the right side last.
function least(rows) {
  const n = rows[0].length - 1;
  return solve(Array.from({ length: n }, (_, i) => Array.from({ length: n + 1 }, (_, j) => rows.reduce((t, r) => t + r[i] * r[j], 0))));
}

/// Rows of coefficients with the answer last, by elimination with the largest first.
function solve(rows) {
  const n = rows.length, m = rows.map(r => [...r]);
  for (let k = 0; k < n; k++) {
    let best = k;
    for (let i = k + 1; i < n; i++) if (Math.abs(m[i][k]) > Math.abs(m[best][k])) best = i;
    if (Math.abs(m[best][k]) < 1e-14) return null;
    [m[k], m[best]] = [m[best], m[k]];
    for (let i = 0; i < n; i++) {
      if (i === k) continue;
      const f = m[i][k] / m[k][k];
      for (let j = k; j <= n; j++) m[i][j] -= f * m[k][j];
    }
  }
  return m.map((r, k) => r[n] / r[k]);
}

export function compare({ THREE, renderer, scene, camera, controls, groups, floor, box, holes, redraw }) {
  // The corners clockwise from the board's own zero, then the mounting holes, each said by where it lies.
  const where = (x, y) => `${x < box.width / 3 ? 'the panel end' : x > box.width * 2 / 3 ? 'the mains end' : 'the middle'}, on the side of ${y < box.height / 2 ? 'C4 and the relay K2' : 'C3 and C42'}`;
  const spots = [...[[0, 0], [box.width, 0], [box.width, box.height], [0, box.height]].map(([x, y]) => [x, y, `the board’s corner at ${where(x, y)}`]),
    ...holes.map(([x, y]) => [x, y, `the middle of the mounting hole at ${where(x, y)}`])];
  const mm = 0.001, canvas = renderer.domElement;
  for (const name of ['base', 'lid', 'wires']) groups[name].visible = false;
  floor.visible = false;
  scene.background = null;
  // The photograph says where the camera stands, so nothing else may turn it.
  controls.enabled = false;
  controls.update = () => false;
  document.getElementById('sheet').innerHTML = `<div class="row"><input id="photo" type="file" accept="image/*" aria-label="A photograph of the board">
    <button class="chip" id="skip">Can’t see it</button><button class="chip" id="again">Mark again</button><button class="chip" id="through" aria-pressed="false">See through</button></div>
    <div class="row"><label class="open">Model <input id="wipe" type="range" min="0" max="1" step="0.005" value="0.5" aria-label="How much of the model is laid over the photograph"></label></div>
    <div class="row" id="told" role="status">Choose a photograph. It stays on this device.</div>`;
  const told = document.getElementById('told'), wipe = document.getElementById('wipe'), through = document.getElementById('through');
  const photo = document.createElement('img');
  photo.alt = 'The photograph';
  document.body.prepend(photo);
  Object.assign(canvas.style, { position: 'fixed', pointerEvents: 'none', visibility: 'hidden' });
  let marks = [], at = 0, shown = null, rect = null;
  const say = text => { told.textContent = text; };
  function lay() {
    if (!photo.naturalWidth) return;
    const high = innerHeight - document.getElementById('sheet').offsetHeight;
    const s = Math.min(innerWidth / photo.naturalWidth, high / photo.naturalHeight);
    rect = { w: photo.naturalWidth * s, h: photo.naturalHeight * s, s };
    rect.x = (innerWidth - rect.w) / 2; rect.y = (high - rect.h) / 2;
    for (const el of [photo, canvas]) Object.assign(el.style, { position: 'fixed', left: `${rect.x}px`, top: `${rect.y}px`, width: `${rect.w}px`, height: `${rect.h}px` });
    if (shown) {
      renderer.setSize(rect.w, rect.h);
      camera.aspect = rect.w / rect.h;
      camera.fov = 2 * Math.atan(photo.naturalHeight / 2 / shown.lens) * 180 / Math.PI;
      camera.updateProjectionMatrix();
    }
    canvas.style.clipPath = through.getAttribute('aria-pressed') === 'true' ? '' : `inset(0 0 0 ${(1 - wipe.value) * 100}%)`;
    canvas.style.opacity = through.getAttribute('aria-pressed') === 'true' ? wipe.value : 1;
    redraw();
  }
  function next() {
    if (marks.length >= 4) place();
    if (at < spots.length) say(`${shown ? `${agree()} To make it finer, tap` : `Mark ${marks.length + 1} of at least 4: tap`} ${spots[at][2]}.`);
    else say(shown ? agree() : 'Fewer than four could be marked. Choose another photograph.');
  }
  const agree = () => `The camera stood ${Math.round(long(shown.place))} mm from the board’s corner. ${marks.length} marks agree with the model within ${shown.miss.toFixed(1)} pixels of the photograph.`;
  function place() {
    shown = camera_of(marks);
    if (!shown) return;
    // The board's x runs right, its y towards the front, and into the board is down in the viewer.
    const turn = w => new THREE.Vector3(w[0], -w[2], w[1]);
    const row = k => turn([shown.right[k], shown.down[k], shown.into[k]]);
    const from = [0, 1, 2].map(j => -dot([shown.right, shown.down, shown.into][j], shown.place));
    const top = (box.below + box.board) * mm;
    camera.position.copy(turn(from).multiplyScalar(mm)).add(new THREE.Vector3(0, top, 0));
    camera.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(row(0), row(1).negate(), row(2).negate()));
    canvas.style.visibility = 'visible';
    lay();
  }
  function mark(u, v) {
    if (at >= spots.length) return;
    marks.push([spots[at][0], spots[at][1], u - photo.naturalWidth / 2, v - photo.naturalHeight / 2]);
    at++;
    next();
  }
  photo.addEventListener('click', e => mark((e.clientX - rect.x) / rect.s, (e.clientY - rect.y) / rect.s));
  const skip = () => { if (at < spots.length) { at++; next(); } };
  const start = () => { marks = []; at = 0; shown = null; canvas.style.visibility = 'hidden'; lay(); next(); };
  photo.addEventListener('load', start);
  document.getElementById('again').addEventListener('click', start);
  document.getElementById('skip').addEventListener('click', skip);
  document.getElementById('photo').addEventListener('change', e => { const f = e.target.files[0]; if (f) photo.src = URL.createObjectURL(f); });
  wipe.addEventListener('input', lay);
  through.addEventListener('click', () => { through.setAttribute('aria-pressed', String(through.getAttribute('aria-pressed') !== 'true')); lay(); });
  addEventListener('resize', lay);
  window.comparing = { mark, skip, spots, result: () => shown };
}
