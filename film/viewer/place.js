// Where the device lives: the wall, the panel and the cord, then the house and its year, then the street and its wires.
// Everything here is drawn as a paper model in PLUGS's own tones, and the levels' notes say so. What moves on it is read
// from the saved runs.
import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { clamp, smooth, lerp, ease, settle, colour } from './data.js';

const V = (x, y, z) => new THREE.Vector3(x, y, z);
const TONES = { paper: '#ffffff', warm: '#faf5ee', line: '#e6ddd0', stone: '#b5a899', soil: '#675d55', dark: '#3d3229', ink: '#211b18', glow: '#f5a56b', ember: '#c8351b', brown: '#3c2c20' };
const tone = n => new THREE.Color(TONES[n]);

function canvas(w, h, draw) {
  const c = document.createElement('canvas');
  c.width = w; c.height = h;
  draw(c.getContext('2d'), w, h);
  const t = new THREE.CanvasTexture(c);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.anisotropy = 8;
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}
/** Draws that stay the same from run to run. */
const dice = seed => () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 4294967296; };

const matte = (c, o = {}) => new THREE.MeshStandardMaterial({ color: c, roughness: 0.85, ...o });
function put(parent, g, m, x = 0, y = 0, z = 0) {
  const mesh = new THREE.Mesh(g, m);
  mesh.position.set(x, y, z);
  mesh.castShadow = mesh.receiveShadow = true;
  parent.add(mesh);
  return mesh;
}

/** One house as three geometries round its own middle: walls, roof, windows. */
function houseShape(w, d, tall, glass) {
  const [walls, roof, panes] = [[], [], []];
  const quad = (into, a, b, c, e) => { for (const p of [a, b, c, a, c, e]) into.push(...p); };
  const [x, z] = [w / 2, d / 2], up = d * 0.32, over = 0.45;
  quad(walls, [-x, 0, z], [x, 0, z], [x, tall, z], [-x, tall, z]);
  quad(walls, [x, 0, -z], [-x, 0, -z], [-x, tall, -z], [x, tall, -z]);
  quad(walls, [x, 0, z], [x, 0, -z], [x, tall, -z], [x, tall, z]);
  quad(walls, [-x, 0, -z], [-x, 0, z], [-x, tall, z], [-x, tall, -z]);
  walls.push(x, tall, z, x, tall, -z, x, tall + up, 0, -x, tall, -z, -x, tall, z, -x, tall + up, 0);
  const slope = up / z, e = tall - over * slope, t = 0.16;
  for (const s of [1, -1]) {
    const [a, b] = [s * (z + over), 0];
    const flip = (p, q, r, o) => (s > 0 ? quad(roof, p, q, r, o) : quad(roof, q, p, o, r));
    flip([-x - over, e + t, a], [x + over, e + t, a], [x + over, tall + up + t, b], [-x - over, tall + up + t, b]);
    flip([x + over, e, a], [-x - over, e, a], [-x - over, tall + up, b], [x + over, tall + up, b]);
    flip([-x - over, e, a], [x + over, e, a], [x + over, e + t, a], [-x - over, e + t, a]);
  }
  const box = (x0, y0, x1, y1, z0, s) => { quad(panes, [s > 0 ? x0 : x1, y0, z0], [s > 0 ? x1 : x0, y0, z0], [s > 0 ? x1 : x0, y1, z0], [s > 0 ? x0 : x1, y1, z0]); };
  for (const [a, y, wide, high, face] of glass) {
    if (face === 'south') box(a - wide / 2, y, a + wide / 2, y + high, z + 0.02, 1);
    if (face === 'north') box(a - wide / 2, y, a + wide / 2, y + high, -z - 0.02, -1);
    if (face === 'east') quad(panes, [x + 0.02, y, a + wide / 2], [x + 0.02, y, a - wide / 2], [x + 0.02, y + high, a - wide / 2], [x + 0.02, y + high, a + wide / 2]);
    if (face === 'west') quad(panes, [-x - 0.02, y, a - wide / 2], [-x - 0.02, y, a + wide / 2], [-x - 0.02, y + high, a + wide / 2], [-x - 0.02, y + high, a - wide / 2]);
  }
  const make = (list, uv) => {
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(list), 3));
    g.computeVertexNormals();
    if (uv) {
      const p = g.attributes.position, n = g.attributes.normal, at = new Float32Array(p.count * 2);
      for (let k = 0; k < p.count; k++) { at[k * 2] = Math.abs(n.getX(k)) > 0.5 ? p.getZ(k) : p.getX(k); at[k * 2 + 1] = uv === 'roof' ? Math.abs(p.getZ(k)) : p.getY(k); }
      g.setAttribute('uv', new THREE.BufferAttribute(at, 2));
    }
    return g;
  };
  return { walls: make(walls, 'wall'), roof: make(roof, 'roof'), panes: make(panes), ridge: tall + up };
}

/** The windows that make the house file's share of its walls, spread over the four sides. */
function windows(w, d, storeys, ceiling, share, foot) {
  const wide = 1.3, high = 1.5, area = 2 * (w + d) * storeys * ceiling * share;
  const want = Math.max(4, Math.round(area / (wide * high)));
  const sill = s => foot + s * ceiling + 0.85, out = [];
  const spots = [];
  for (let s = storeys - 1; s >= 0; s--) {
    for (const f of [-0.33, -0.11, 0.11, 0.33]) spots.push([f * w, sill(s), 'north']);
    for (const f of s > 0 ? [-0.36, -0.12, 0.12, 0.36] : [0.4]) spots.push([f * w, sill(s), 'south']);
    for (const f of [-0.22, 0.22]) { spots.push([f * d, sill(s), 'east']); spots.push([f * d, sill(s), 'west']); }
  }
  // Take them evenly from the list, so that no side goes without.
  for (let k = 0; k < Math.min(want, spots.length); k++) { const s = spots[Math.floor(k * spots.length / Math.min(want, spots.length))]; out.push([s[0], s[1], wide, high, s[2]]); }
  return out;
}

export class Place {
  constructor({ scene, runs }, device) {
    this.runs = runs;
    this.root = new THREE.Group();
    this.near = new THREE.Group();
    this.own = new THREE.Group();
    this.year = new THREE.Group();
    this.town = new THREE.Group();
    this.root.add(this.near, this.own, this.year, this.town);
    const h = scene.house || {};
    this.storeys = +h.storeys || 2;
    this.ceiling = +h.ceiling || 2.6;
    const foot = (+h.floor || 186) / this.storeys;
    this.w = Math.sqrt(foot * 1.2); this.d = foot / this.w;
    this.foot = 0.2;
    this.tall = this.foot + this.storeys * this.ceiling + 0.35;
    this.wallAt = -0.72;
    // The house's middle: the device stands near the left end of its south wall.
    this.middle = V(this.w * 0.5 - 3.6, 0, this.wallAt - this.d / 2);
    this.glass = windows(this.w, this.d, this.storeys, this.ceiling, +h.windows || 0.15, this.foot);
    this.shape = houseShape(this.w, this.d, this.tall, this.glass);
    this.paint();
    this.ground();
    this.house();
    this.atTheWall(device);
    this.gather(this.near); this.gather(this.own);
    if (runs.year) this.ring();
    if (runs.street) this.street();
  }

  paint() {
    const rnd = dice(7);
    const siding = canvas(64, 256, (x, w, h) => {
      x.fillStyle = '#ffffff'; x.fillRect(0, 0, w, h);
      const g = x.createLinearGradient(0, 0, 0, h);
      g.addColorStop(0, '#e6ddd0'); g.addColorStop(0.08, '#ffffff'); g.addColorStop(0.9, '#faf5ee'); g.addColorStop(0.955, '#b5a899'); g.addColorStop(1, '#675d55');
      x.fillStyle = g; x.fillRect(0, 0, w, h);
    });
    siding.repeat.set(0.5, 1 / 0.18);
    const shingle = canvas(256, 256, (x, w, h) => {
      for (let r = 0; r < 4; r++) for (let c = -1; c < 5; c++) {
        const v = 200 + rnd() * 55;
        x.fillStyle = `rgb(${v},${v * 0.985},${v * 0.965})`;
        x.fillRect(c * 64 + (r % 2) * 32, r * 64, 63, 64);
        x.fillStyle = 'rgba(33,27,24,.35)'; x.fillRect(0, r * 64 + 60, w, 4);
      }
    });
    shingle.repeat.set(0.9, 0.9);
    this.m = {
      wall: matte(tone('warm'), { map: siding, bumpMap: siding, bumpScale: 1.2 }),
      roof: matte(tone('soil'), { map: shingle }),
      pane: new THREE.MeshStandardMaterial({ color: tone('dark'), roughness: 0.12, metalness: 0.2, emissive: tone('glow'), emissiveIntensity: 0 }),
      trim: matte(tone('paper')),
      stone: matte(tone('stone')),
      dark: matte(tone('dark')),
      ground: matte(tone('line')),
    };
  }

  ground() {
    const rnd = dice(3);
    const speck = canvas(512, 512, (x, w, h) => {
      x.fillStyle = '#ffffff'; x.fillRect(0, 0, w, h);
      for (let k = 0; k < 9000; k++) { const v = rnd(); x.fillStyle = v < 0.5 ? 'rgba(103,93,85,.10)' : 'rgba(181,168,153,.16)'; x.fillRect(rnd() * w, rnd() * h, 1 + rnd() * 2, 1 + rnd() * 2); }
    });
    speck.repeat.set(1, 1);
    this.m.slab = matte(tone('stone'), { map: speck, roughness: 0.92 });
    this.lawn = put(this.near, new THREE.PlaneGeometry(6000, 6000).rotateX(-Math.PI / 2), this.m.ground, 0, -0.035, 0);
    this.lawn.castShadow = false;
    const slab = new THREE.BoxGeometry(5.2, 0.12, 2.9);
    this.slab = put(this.near, slab, this.m.slab, 0, -0.0601, this.wallAt + 1.45);
    // The studio's floor, which the first levels stand on.
    this.table = put(this.root, new THREE.CircleGeometry(3, 64).rotateX(-Math.PI / 2), new THREE.MeshStandardMaterial({ map: canvas(1024, 1024, (x, w, h) => { const g = x.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, w * 0.24); g.addColorStop(0, '#675d55'); g.addColorStop(0.45, '#3d3229'); g.addColorStop(1, '#1e1814'); x.fillStyle = g; x.fillRect(0, 0, w, h); }), roughness: 0.55 }), 0, -0.0002, 0);
    this.table.castShadow = false;
  }

  house() {
    const { walls, roof, panes } = this.shape, m = this.m;
    const g = new THREE.Group();
    g.position.copy(this.middle);
    this.own.add(g);
    put(g, walls, m.wall);
    m.wall.side = THREE.DoubleSide; m.roof.side = THREE.DoubleSide;
    m.ownRoof = m.roof.clone(); m.ownWall = m.wall; m.ownPane = m.pane.clone();
    put(g, roof, m.ownRoof);
    const glass = put(g, panes, m.ownPane);
    glass.castShadow = false;
    put(g, new THREE.BoxGeometry(this.w + 0.02, this.foot, this.d + 0.02), m.stone, 0, this.foot / 2, 0);
    for (const [a, y, w, h, face] of this.glass) {
      const frame = new THREE.Group();
      for (const s of [-1, 1]) { put(frame, new THREE.BoxGeometry(0.09, h + 0.18, 0.07), m.trim, s * (w / 2 + 0.045), 0, 0); put(frame, new THREE.BoxGeometry(w + 0.18, 0.09, 0.07), m.trim, 0, s * (h / 2 + 0.045), 0); }
      put(frame, new THREE.BoxGeometry(0.04, h, 0.04), m.trim);
      const [x, z] = [this.w / 2, this.d / 2];
      if (face === 'south') frame.position.set(a, y + h / 2, z); if (face === 'north') frame.position.set(a, y + h / 2, -z);
      if (face === 'east') { frame.position.set(x, y + h / 2, a); frame.rotation.y = Math.PI / 2; } if (face === 'west') { frame.position.set(-x, y + h / 2, a); frame.rotation.y = Math.PI / 2; }
      g.add(frame);
    }
    const door = V(this.w * 0.12, 0, this.d / 2);
    put(g, new THREE.BoxGeometry(1.0, 2.1, 0.06), new THREE.MeshStandardMaterial({ color: tone('ember'), roughness: 0.5 }), door.x, this.foot + 1.05, door.z + 0.02);
    put(g, new THREE.BoxGeometry(1.24, 2.24, 0.04), m.trim, door.x, this.foot + 1.1, door.z + 0.01);
    put(g, new THREE.BoxGeometry(1.8, this.foot, 1.1), m.stone, door.x, this.foot / 2, door.z + 0.55);
    // The heat pump, at the east wall. Its glow follows the run's own power.
    const pump = new THREE.Group();
    pump.position.set(this.w / 2 + 0.75, 0, this.d * 0.22);
    g.add(pump);
    put(pump, new THREE.BoxGeometry(0.4, 0.85, 1.0), m.trim, 0, 0.5, 0);
    this.fan = put(pump, new THREE.CylinderGeometry(0.33, 0.33, 0.02, 40).rotateZ(Math.PI / 2), new THREE.MeshStandardMaterial({ color: tone('dark'), roughness: 0.5, emissive: tone('ember'), emissiveIntensity: 0 }), 0.205, 0.5, 0);
  }

  atTheWall(device) {
    const m = this.m, z = this.wallAt;
    // The panel, upright against the wall as the film's facts put it: 60 cells, as its sheet names it.
    const cells = canvas(1000, 600, (x, w, h) => {
      x.fillStyle = '#e6ddd0'; x.fillRect(0, 0, w, h);
      for (let c = 0; c < 10; c++) for (let r = 0; r < 6; r++) {
        x.fillStyle = '#211b18'; x.beginPath(); x.roundRect(c * 100 + 3, r * 100 + 3, 94, 94, 10); x.fill();
        x.fillStyle = 'rgba(181,168,153,.55)';
        for (let b = 1; b < 5; b++) x.fillRect(c * 100 + 3, r * 100 + b * 20 - 1, 94, 1.6);
      }
    });
    const panel = new THREE.Group();
    panel.position.set(-1.35, 0.62, z + 0.1);
    this.near.add(panel);
    this.cells = new THREE.MeshPhysicalMaterial({ map: cells, roughness: 0.35, clearcoat: 1, clearcoatRoughness: 0.06, emissive: tone('glow'), emissiveIntensity: 0 });
    put(panel, new THREE.BoxGeometry(1.62, 0.96, 0.03), [m.dark, m.dark, m.dark, m.dark, this.cells, m.dark]);
    const metal = new THREE.MeshStandardMaterial({ color: tone('stone'), metalness: 0.9, roughness: 0.35 });
    for (const s of [-1, 1]) { put(panel, new THREE.BoxGeometry(1.66, 0.025, 0.045), metal, 0, s * 0.485, 0.004); put(panel, new THREE.BoxGeometry(0.025, 0.99, 0.045), metal, s * 0.8175, 0, 0.004); put(panel, new THREE.BoxGeometry(0.05, 0.16, 0.12), metal, s * 0.6, -0.545, 0); }

    // The outlet on the wall, and the plug on the device's cord.
    this.outletAt = V(0.62, 0.42, z);
    const outlet = new THREE.Group();
    outlet.position.copy(this.outletAt);
    this.near.add(outlet);
    const white = new THREE.MeshStandardMaterial({ color: tone('paper'), roughness: 0.35 });
    put(outlet, new THREE.BoxGeometry(0.09, 0.135, 0.02), white, 0, 0, 0.01);
    for (const s of [-1, 1]) {
      const y = s * 0.029;
      put(outlet, new THREE.CylinderGeometry(0.0172, 0.0172, 0.004, 40).rotateX(Math.PI / 2), new THREE.MeshStandardMaterial({ color: tone('warm'), roughness: 0.4 }), 0, y, 0.0205);
      for (const [x, tall] of [[-0.0063, 0.009], [0.0063, 0.0075]]) put(outlet, new THREE.BoxGeometry(0.0018, tall, 0.001), m.dark, x, y + 0.002, 0.0228);
      put(outlet, new THREE.CylinderGeometry(0.0024, 0.0024, 0.001, 20).rotateX(Math.PI / 2), m.dark, 0, y - 0.009, 0.0228);
    }
    this.plug = new THREE.Group();
    const rubber = new THREE.MeshStandardMaterial({ color: tone('ink'), roughness: 0.6 });
    const brass = new THREE.MeshStandardMaterial({ color: new THREE.Color(0.85, 0.62, 0.3), metalness: 1, roughness: 0.25 });
    put(this.plug, new THREE.CylinderGeometry(0.0165, 0.0145, 0.032, 40).rotateX(Math.PI / 2), rubber, 0, 0, 0.016);
    put(this.plug, new THREE.CylinderGeometry(0.0052, 0.0095, 0.03, 24).rotateX(Math.PI / 2), rubber, 0, 0, 0.046);
    for (const x of [-0.0063, 0.0063]) put(this.plug, new THREE.BoxGeometry(0.0015, 0.0064, 0.018), brass, x, 0.002, -0.009);
    put(this.plug, new THREE.CylinderGeometry(0.0022, 0.0022, 0.02, 16).rotateX(Math.PI / 2), brass, 0, -0.009, -0.01);
    this.near.add(this.plug);
    const box = device.root.position;
    const find = name => { const m = device.picks.find(p => p.userData.name === name); return m ? new THREE.Box3().setFromBufferAttribute(m.geometry.attributes.position) : null; };
    const grip = find('cord');
    this.from = (grip ? V(grip.max.x - 0.002, (grip.min.y + grip.max.y) / 2, (grip.min.z + grip.max.z) / 2) : V(device.width + 0.01, 0.015, device.height * 0.7)).add(box);
    this.cordMaterial = rubber;
    this.cord = put(this.near, new THREE.BufferGeometry(), rubber);
    // The panel's two leads, into the sockets at the back of the box.
    for (const [k, name] of ['PV+ in', 'PV- in'].entries()) {
      const s = find(name);
      const to = (s ? V((s.min.x + s.max.x) / 2, (s.min.y + s.max.y) / 2, s.min.z + 0.004) : V(0.03 + 0.03 * k, 0.02, 0)).add(box);
      const path = new THREE.CatmullRomCurve3([V(-0.95 + 0.06 * k, 0.55, z + 0.05), V(-0.62 + 0.03 * k, 0.12, z + 0.12), V(to.x - 0.12 + 0.05 * k, 0.012, to.z - 0.22), V(to.x, to.y, to.z - 0.07), to]);
      put(this.near, new THREE.TubeGeometry(path, 80, 0.0032, 10), rubber);
    }
    // Beads of light along the cord, as many and as bright as the power that the run sends.
    this.beads = new THREE.InstancedMesh(new THREE.SphereGeometry(1, 12, 8), new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false }), 54);
    this.beads.frustumCulled = false;
    this.near.add(this.beads);
    this.plugIn(0);
  }

  /** Joins all that stands still in a group into one mesh for each material, so that a phone draws few of them. */
  gather(group) {
    group.updateMatrixWorld(true);
    const by = new Map(), out = group.matrixWorld.clone().invert();
    group.traverse(o => {
      if (!o.isMesh || o.isInstancedMesh || Array.isArray(o.material) || [this.cord, this.lawn, this.slab].includes(o)) return;
      for (let up = o; up; up = up.parent) if (up === this.plug) return;
      const key = `${o.material.uuid}${o.castShadow}`;
      if (!by.has(key)) by.set(key, []);
      by.get(key).push(o);
    });
    for (const list of by.values()) {
      if (list.length < 2) continue;
      const parts = list.map(o => {
        const g = (o.geometry.index ? o.geometry.toNonIndexed() : o.geometry.clone()).applyMatrix4(out.clone().multiply(o.matrixWorld));
        for (const n of Object.keys(g.attributes)) if (!['position', 'normal', 'uv'].includes(n)) g.deleteAttribute(n);
        if (!g.attributes.uv) g.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count * 2), 2));
        return g;
      });
      const mesh = put(group, mergeGeometries(parts), list[0].material);
      mesh.castShadow = list[0].castShadow;
      list.forEach(o => o.removeFromParent());
    }
  }

  plugIn(u) {
    u = Math.round(u * 500) / 500;
    if (u === this.plugged) return;
    this.plugged = u;
    const o = this.outletAt.clone().add(V(0, 0.029, 0.0225));
    const start = V(o.x - 0.12, 0.2, o.z + 0.34);
    const a = ease(u / 0.7), b = ease((u - 0.66) / 0.34);
    const line = o.clone().add(V(0, 0, 0.055));
    const at = start.clone().lerp(line, a);
    at.y += Math.sin(a * Math.PI) * 0.03;
    if (b > 0) at.lerpVectors(line, o, b);
    this.plug.position.copy(at);
    this.plug.rotation.set((1 - a) * 0.7, (1 - a) * -0.5, 0);
    const back = V(0, 0, 0.058).applyEuler(this.plug.rotation).add(at);
    const away = V(0, 0, 0.08).applyEuler(this.plug.rotation).add(back);
    const f = this.from;
    const lie = new THREE.CatmullRomCurve3([f, V(f.x + 0.06, f.y - 0.004, f.z), V(f.x + 0.17, 0.006, f.z + 0.03), V((f.x + away.x) / 2 + 0.05, 0.005, lerp(f.z, away.z, 0.5) + 0.05), V(away.x + 0.02, Math.max(0.03, away.y * 0.32), away.z + 0.05), away, back], false, 'centripetal');
    // It lies on the ground, never in it.
    this.path = new THREE.CatmullRomCurve3(lie.getPoints(70).map(p => p.setY(Math.max(p.y, 0.0046))));
    this.cord.geometry.dispose();
    this.cord.geometry = new THREE.TubeGeometry(this.path, 140, 0.0042, 12);
  }

  /** `watts` over `rated`, and how far the beads have moved. */
  flow(share, phase) {
    this.beads.visible = share > 0.004;
    if (!this.beads.visible) return;
    const n = this.beads.count, m = new THREE.Matrix4(), c = new THREE.Color(), glow = tone('glow');
    for (let k = 0; k < n; k++) {
      const u = (k / n + phase) % 1, p = this.path.getPointAt(u);
      const r = 0.0044 + 0.0026 * share;
      m.makeScale(r, r, r).setPosition(p);
      this.beads.setMatrixAt(k, m);
      this.beads.setColorAt(k, c.copy(glow).multiplyScalar(2.6 * share));
    }
    this.beads.instanceMatrix.needsUpdate = true;
    this.beads.instanceColor.needsUpdate = true;
  }

  /** A year as a ring of days round the house: what the house used, and inside it what the device sent. */
  ring() {
    const { year } = this.runs, n = year.days;
    this.radius = Math.hypot(this.w, this.d) / 2 + 2.6;
    const bar = new THREE.BoxGeometry(1, 1, 1).translate(0, 0.5, 0);
    const make = (material) => { const mesh = new THREE.InstancedMesh(bar, material, n); mesh.castShadow = mesh.receiveShadow = true; mesh.frustumCulled = false; this.year.add(mesh); return mesh; };
    this.useBars = make(new THREE.MeshStandardMaterial({ color: tone('ember'), roughness: 0.55 }));
    this.sunBars = make(new THREE.MeshStandardMaterial({ color: tone('glow'), roughness: 0.45, emissive: tone('glow'), emissiveIntensity: 0.35 }));
    this.year.position.copy(this.middle);
    this.perKwh = 0.052;
    this.sunTimes = 10;
    this.setYear(0, 0);
  }

  /** The bars up to a day of the year, all of them `sunk` 0 to 1 into the ground. */
  setYear(upTo, sunk) {
    if (!this.useBars) return;
    this.year.visible = upTo > 0 && sunk < 0.999;
    if (!this.year.visible) return;
    const { day, days } = this.runs.year, m = new THREE.Matrix4(), q = new THREE.Quaternion(), up = V(0, 1, 0);
    for (let d = 0; d < days; d++) {
      const grown = settle((upTo - d) / 7) * (1 - sunk);
      // January starts at the front, left of the door, and the year goes round with the clock.
      const a = Math.PI * 2 * (d + 0.5) / days + Math.PI;
      q.setFromAxisAngle(up, -a);
      for (const [mesh, value, r, thick] of [[this.useBars, day.use[d] * this.perKwh, this.radius + 1.0, 0.75], [this.sunBars, day.sent[d] * this.perKwh * this.sunTimes, this.radius, 0.75]]) {
        const wide = Math.PI * 2 * r / days * 0.72;
        m.compose(V(Math.sin(a) * r, -0.03, -Math.cos(a) * r), q, V(wide, Math.max(1e-6, value * grown), grown > 0 ? thick : 1e-6));
        mesh.setMatrixAt(d, m);
      }
    }
    this.useBars.instanceMatrix.needsUpdate = this.sunBars.instanceMatrix.needsUpdate = true;
  }

  /** The made feeder: each lateral is a street, and each transformer feeds the homes round one pole. */
  street() {
    const s = this.runs.street, m = this.m;
    const pitch = 17, deep = this.d, road = 15;
    const side = s.homes / 2; // homes on each side of the street at one transformer
    this.block = pitch * side;
    const rows = 2 * deep + road + 26;
    // The film's own house is one of them: the first at the fourth transformer of the ninth lateral.
    const mine = { l: Math.floor(s.laterals / 2), k: Math.floor(s.transformers * 0.4), h: 1 };
    this.mine = (mine.l * s.transformers + mine.k) * s.homes + mine.h;
    const roadZ = this.middle.z + deep / 2 + road / 2 + 5.5;
    const x0 = this.middle.x - (mine.k * this.block + (mine.h + 0.5) * pitch);
    const count = s.count, rnd = dice(18);
    this.spots = [];
    for (let h = 0; h < count; h++) {
      const l = Math.floor(h / (s.transformers * s.homes)), k = Math.floor(h / s.homes) % s.transformers, i = h % s.homes;
      const north = i < side, x = x0 + k * this.block + ((i % side) + 0.5) * pitch, z = roadZ + (l - mine.l) * rows + (north ? -1 : 1) * (road / 2 + 5.5 + deep / 2);
      const own = h === this.mine;
      this.spots.push({ x: own ? this.middle.x : x + (rnd() - 0.5) * 1.4, z: own ? this.middle.z : z + (rnd() - 0.5) * 1.8, turn: north ? 0 : Math.PI, wide: own ? 1 : 0.86 + rnd() * 0.24, tall: own ? 1 : (rnd() < 0.35 ? 0.62 : 0.9 + rnd() * 0.12), shade: rnd() });
    }
    const make = (g, mat, n = count, shadow = true) => { const i = new THREE.InstancedMesh(g, mat, n); i.castShadow = shadow; i.receiveShadow = true; i.frustumCulled = false; this.town.add(i); return i; };
    const plain = matte(tone('warm')), roof = matte(tone('paper'));
    plain.side = roof.side = THREE.DoubleSide;
    this.townPane = new THREE.MeshStandardMaterial({ color: tone('dark'), roughness: 0.2, emissive: 0xffffff, emissiveIntensity: 1 });
    // A pane's own light is its instance's colour: warm once its home has its device.
    this.townPane.onBeforeCompile = shader => {
      shader.fragmentShader = shader.fragmentShader.replace('#include <color_fragment>', '').replace('#include <emissivemap_fragment>', 'totalEmissiveRadiance = vColor;');
    };
    this.wallsAll = make(this.shape.walls, plain);
    this.roofsAll = make(this.shape.roof, roof);
    this.panesAll = make(this.shape.panes, this.townPane, count, false);
    // The panel that each home puts up on its south side, where the film's own stands.
    this.panelsAll = make(new THREE.BoxGeometry(1.66, 1, 0.05), new THREE.MeshBasicMaterial({ color: 0xffffff }), count, false);
    const M = new THREE.Matrix4(), q = new THREE.Quaternion(), up = V(0, 1, 0), c = new THREE.Color();
    const roofTones = ['soil', 'stone', 'dark', 'soil'].map(tone), wallTones = ['warm', 'line', 'paper', 'stone'].map(tone);
    this.spots.forEach((p, h) => {
      const own = h === this.mine;
      q.setFromAxisAngle(up, p.turn);
      M.compose(V(p.x, own ? -50 : -0.03, p.z), q, V(p.wide, p.tall, 1));
      this.wallsAll.setMatrixAt(h, M); this.roofsAll.setMatrixAt(h, M); this.panesAll.setMatrixAt(h, M);
      this.wallsAll.setColorAt(h, c.copy(wallTones[Math.floor(p.shade * 40) % 4]).multiplyScalar(0.92 + 0.08 * p.shade));
      this.roofsAll.setColorAt(h, c.copy(roofTones[Math.floor(p.shade * 97) % 4]));
      // South is +z: on the north side of a street that is a home's front, on the south side its back.
      M.compose(V(p.x - this.w * 0.28, own ? -50 : 0.62, p.z + this.d / 2 + 0.16), new THREE.Quaternion(), V(1, 1, 1));
      this.panelsAll.setMatrixAt(h, M);
      this.panesAll.setColorAt(h, c.setRGB(0, 0, 0)); this.panelsAll.setColorAt(h, c.setRGB(0, 0, 0));
    });
    // Beacons: a light over each home that has one, seen from far up.
    this.beacons = make(new THREE.SphereGeometry(1, 14, 10), new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false }), count, false);
    this.roads(s, mine, x0, roadZ, rows, road);
    this.trees(rnd, road);
    const [wide, long] = [s.transformers * this.block, s.laterals * rows];
    this.townBounds = { at: V(x0 + wide / 2, 0, roadZ + (s.laterals / 2 - mine.l - 0.5) * rows), size: Math.hypot(wide, long) / 2 };
    this.blockBounds = { at: V(this.middle.x, 0, roadZ), size: this.block * 0.95 };
    this.feederAt(0, 0);
  }

  roads(s, mine, x0, roadZ, rows, road) {
    const asphalt = matte(tone('stone')), n = s.laterals, long = s.transformers * this.block;
    const strips = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 0.02, 1), asphalt, n + 1);
    strips.receiveShadow = true; strips.frustumCulled = false;
    this.town.add(strips);
    const M = new THREE.Matrix4();
    const z = l => roadZ + (l - mine.l) * rows;
    for (let l = 0; l < n; l++) strips.setMatrixAt(l, M.makeScale(long + 24, 1, road * 0.55).setPosition(x0 + long / 2 - 8, -0.028, z(l)));
    strips.setMatrixAt(n, M.makeScale(road * 0.7, 1, (n - 1) * rows + road * 0.55).setPosition(x0 - 20, -0.027, (z(0) + z(n - 1)) / 2));
    // Poles, their transformers, and the wire: one stretch for each transformer and one for each lateral on the backbone.
    const poles = s.laterals * s.transformers;
    const pole = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.13, 0.18, 10, 10).translate(0, 5, 0), matte(tone('brown')), poles);
    const can = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.34, 0.34, 0.95, 16), matte(tone('stone'), { metalness: 0.4, roughness: 0.5 }), poles);
    pole.castShadow = can.castShadow = true; pole.frustumCulled = can.frustumCulled = false;
    this.town.add(pole, can);
    this.stretches = [];
    const edge = road * 0.36, high = 9.6;
    for (let l = 0; l < n; l++) for (let k = 0; k < s.transformers; k++) {
      const x = x0 + (k + 0.5) * this.block, id = l * s.transformers + k;
      pole.setMatrixAt(id, M.makeTranslation(x, 0, z(l) + edge)); can.setMatrixAt(id, M.makeTranslation(x, 7.9, z(l) + edge + 0.45));
      const from = k === 0 ? x0 - 20 : x - this.block;
      this.stretches.push({ kind: 'lateral', l, k, a: V(from, high, z(l) + edge), b: V(x, high, z(l) + edge) });
    }
    for (let l = 0; l < n; l++) this.stretches.push({ kind: 'back', l, a: V(x0 - 20, high, (l === 0 ? z(0) - rows * 0.8 : z(l - 1) + edge)), b: V(x0 - 20, high, z(l) + edge) });
    this.wires = new THREE.InstancedMesh(new THREE.CylinderGeometry(1, 1, 1, 10, 1).rotateX(Math.PI / 2), new THREE.MeshStandardMaterial({ color: 0x000000, roughness: 0.6, emissive: 0xffffff, emissiveIntensity: 1 }), this.stretches.length);
    this.wires.material.onBeforeCompile = shader => { shader.fragmentShader = shader.fragmentShader.replace('#include <color_fragment>', '').replace('#include <emissivemap_fragment>', 'totalEmissiveRadiance = vColor;'); };
    this.wires.castShadow = false; this.wires.frustumCulled = false;
    this.town.add(this.wires);
    // The substation, where the backbone starts.
    const g = new THREE.Group();
    g.position.set(x0 - 20, 0, z(0) - rows * 0.8);
    put(g, new THREE.BoxGeometry(12, 4, 8), matte(tone('stone')), 0, 2, -5); put(g, new THREE.BoxGeometry(3, 6, 3), matte(tone('soil')), -7, 3, 0); put(g, new THREE.BoxGeometry(3, 6, 3), matte(tone('soil')), 7, 3, 0);
    this.town.add(g);
  }

  trees(rnd, road) {
    const spots = [];
    this.spots.forEach((p, h) => {
      if (h === this.mine || rnd() < 0.35) return;
      const s = p.turn ? -1 : 1;
      spots.push([p.x + 6.8 + rnd() * 1.5, p.z + s * (this.d / 2 + 1.5 + rnd() * 2.5), 0.8 + rnd() * 0.7]);
      if (rnd() < 0.6) spots.push([p.x + (rnd() - 0.5) * 9, p.z - s * (this.d / 2 + 4 + rnd() * 4), 0.9 + rnd() * 0.9]);
    });
    this.leafMaterial = matte(tone('stone'), { flatShading: true });
    const leaf = new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1.7, 1).scale(1, 1.25, 1).translate(0, 3.6, 0), this.leafMaterial, spots.length);
    const stem = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.1, 0.16, 2.4, 6).translate(0, 1.2, 0), matte(tone('brown')), spots.length);
    leaf.castShadow = stem.castShadow = leaf.receiveShadow = true; leaf.frustumCulled = stem.frustumCulled = false;
    const M = new THREE.Matrix4(), q = new THREE.Quaternion();
    spots.forEach(([x, z, k], i) => { q.setFromAxisAngle(V(0, 1, 0), rnd() * 6); M.compose(V(x, -0.03, z), q, V(k, k, k)); leaf.setMatrixAt(i, M); stem.setMatrixAt(i, M); });
    this.town.add(leaf, stem);
  }

  /** The feeder at a second of the made day: who has joined, what each home draws, and what each stretch of wire carries. */
  feederAt(t, far) {
    const s = this.runs.street;
    if (!s) return;
    // Live, the street's 1,024 homes are gone through again only when its clock has moved on a little.
    if (this.live && Math.abs(t - (this.fedAt ?? -1e9)) < 45 && Math.abs(far - this.fedFar) < 0.02) return;
    this.fedAt = t; this.fedFar = far;
    const run = s.joining, slots = run.net.length / s.count, w = clamp(t / s.slot_seconds - 0.5, 0, slots - 1), a = Math.floor(w), b = Math.min(slots - 1, a + 1), u = w - a;
    const c = new THREE.Color(), glow = tone('glow'), M = new THREE.Matrix4(), O = new THREE.Quaternion();
    const pole = new Float64Array(s.laterals * s.transformers);
    const minute = clamp(t / 60, 0, s.sun.length - 1), sun = lerp(s.sun[Math.floor(minute)], s.sun[Math.min(s.sun.length - 1, Math.ceil(minute))], minute % 1) / 1000;
    this.sunNow = sun;
    const ball = lerp(0.5, 2.6, far);
    this.spots.forEach((p, h) => {
      pole[Math.floor(h / s.homes)] += lerp(run.net[a * s.count + h], run.net[b * s.count + h], u);
      const since = t - s.joins[h], on = clamp(since / 240), fresh = since > 0 ? Math.exp(-since / 420) : 0;
      this.panesAll.setColorAt(h, c.copy(glow).multiplyScalar(on * 0.9 + fresh * 1.5));
      this.panelsAll.setColorAt(h, c.copy(glow).multiplyScalar(on * (0.35 + 0.8 * sun) + fresh * 2));
      M.compose(V(p.x, this.shape.ridge * p.tall + 1.6 + fresh * 3, p.z), O, V(ball, ball, ball).multiplyScalar(on * (0.75 + fresh * 1.1) + 1e-6));
      this.beacons.setMatrixAt(h, M);
      this.beacons.setColorAt(h, c.copy(glow).multiplyScalar(on * lerp(0.75, 4.2, far) + fresh * lerp(2, 5, far)));
    });
    for (const i of [this.panesAll, this.panelsAll, this.beacons]) i.instanceColor.needsUpdate = true;
    this.beacons.instanceMatrix.needsUpdate = true;
    // What each stretch carries is all that hangs behind it.
    const lateral = new Float64Array(s.laterals);
    const carried = this.stretches.map(() => 0);
    for (let l = 0; l < s.laterals; l++) { let sum = 0; for (let k = s.transformers - 1; k >= 0; k--) { sum += pole[l * s.transformers + k]; carried[l * s.transformers + k] = sum; } lateral[l] = sum; }
    let sum = 0;
    for (let l = s.laterals - 1; l >= 0; l--) { sum += lateral[l]; carried[s.laterals * s.transformers + l] = sum; }
    const q = new THREE.Quaternion(), ink = tone('ember');
    this.stretches.forEach((r, i) => {
      const kw = carried[i] / 1000, long = r.a.distanceTo(r.b);
      const back = r.kind === 'back';
      const thick = 0.05 + Math.sqrt(Math.abs(kw)) * (back ? 0.09 : 0.085) * lerp(0.15, 1, far);
      q.setFromUnitVectors(V(0, 0, 1), r.b.clone().sub(r.a).normalize());
      M.compose(r.a.clone().add(r.b).multiplyScalar(0.5), q, V(thick, thick, long));
      this.wires.setMatrixAt(i, M);
      // A stretch glows ember while it carries power out to the homes, and apricot when they send it back.
      this.wires.setColorAt(i, c.copy(kw < 0 ? glow : ink).multiplyScalar(clamp(0.3 + Math.abs(kw) / (back ? 700 : 60), 0.3, 1.5) * lerp(1, 2.6, far)));
    });
    this.wires.instanceMatrix.needsUpdate = true;
    this.wires.instanceColor.needsUpdate = true;
  }

  /** Snow on the ground and the roofs, from the week's mean outdoors; and lights in the windows after dark. */
  weather(snow, night, pump) {
    const m = this.m, white = tone('paper');
    m.ground.color.copy(tone('line')).lerp(white, snow);
    m.ownRoof.color.copy(tone('soil')).lerp(white, snow * 0.92);
    m.slab.color.copy(tone('stone')).lerp(white, snow * 0.8);
    m.ownPane.emissiveIntensity = night * 1.1;
    this.fan.material.emissiveIntensity = pump * 1.6;
  }
}
