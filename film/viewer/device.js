// The device: its board as the log made it, its parts, the signals that the program drives, and its box.
import * as THREE from 'three';
import { clamp, smooth, ease, settle, colour } from './data.js';

const MM = 0.001;
const V = (x, y, z) => new THREE.Vector3(x, y, z);

/** How high the hero stands over its place until it is set down, in metres. */
export const HOVER = 0.009;

export class Device {
  constructor({ scene, board, product }) {
    this.scene = scene;
    this.root = new THREE.Group();
    this.groups = { base: new THREE.Group(), lid: new THREE.Group(), board: new THREE.Group(), wires: new THREE.Group(), screws: new THREE.Group() };
    Object.values(this.groups).forEach(g => this.root.add(g));
    this.width = +scene.board.size[0] * MM;
    this.height = +scene.board.size[1] * MM;
    this.box = scene.box || { width: +scene.board.size[0], height: +scene.board.size[1], below: 3, board: 1, lid: 30, rim: 29 };
    this.top = (this.box.below + this.box.board) * MM;
    this.bottom = this.box.below * MM;
    this.materials = [];
    // One texel for each part: how high it is lifted, whether it shows, how much it glows, and the lamp's own light.
    this.names = scene.board.places.map(p => p[0]);
    this.extra = ['screws'];
    this.index = Object.fromEntries([...this.names, ...this.extra].map((n, k) => [n, k]));
    this.state = new Float32Array((this.names.length + this.extra.length) * 4);
    this.texture = new THREE.DataTexture(this.state, this.names.length + this.extra.length, 1, THREE.RGBAFormat, THREE.FloatType);
    this.uniforms = {
      tPart: { value: this.texture }, uSweep: { value: 1 }, uGlow: { value: colour('glow') }, uLamp: { value: new THREE.Color(0.06, 1, 0.16) },
    };
    this.bounds = {};
    this.pictured = !!board;
    if (board) this.adoptBoard(board); else this.drawBoard();
    if (product) this.adoptProduct(product); else this.drawBox();
    this.copper();
    this.markings();
    this.signals();
    this.root.position.set(-this.width / 2, 0.0035, -this.height / 2);
    this.root.updateMatrixWorld(true);
  }

  /** The materials of the pictures are flat colours. What shines is told from the colour itself: grey and gold are metal. */
  look(m) {
    const c = m.color.clone();
    const [hi, lo] = [Math.max(c.r, c.g, c.b), Math.min(c.r, c.g, c.b)];
    const grey = hi > 0 ? (hi - lo) / hi : 0;
    const p = { color: c, side: THREE.DoubleSide, metalness: m.metalness ?? 0, roughness: m.roughness ?? 0.6 };
    if (m.metalness < 0.2 || m.name.startsWith('mat_')) {
      const ownMetal = m.metalness > 0.8 && m.roughness < 0.9; // a colour with nothing else said reads as rough metal
      p.metalness = 0;
      if (ownMetal && lo < 0.05) Object.assign(p, { color: new THREE.Color(0.78, 0.42, 0.2), metalness: 1, roughness: 0.34 });
      else if (ownMetal) Object.assign(p, { color: new THREE.Color(0.75, 0.74, 0.7), metalness: 1, roughness: 0.3 });
      else if (hi > 0.33 && grey < 0.3) Object.assign(p, { metalness: 0.92, roughness: 0.32, color: c.lerp(new THREE.Color(0.8, 0.79, 0.76), 0.5) });
      else if (hi < 0.13 && c.g < c.r * 1.05) Object.assign(p, { metalness: 0, roughness: 0.46, color: new THREE.Color(0.013, 0.013, 0.014) });
      else Object.assign(p, { metalness: 0, roughness: 0.45 });
    }
    if (m.name === 'box') Object.assign(p, { color: new THREE.Color(0.035, 0.036, 0.04), metalness: 0.75, roughness: 0.42 });
    if (m.name === 'box inside') Object.assign(p, { color: new THREE.Color(0.07, 0.072, 0.08), metalness: 0.75, roughness: 0.45 });
    if (m.transparent && m.name.startsWith('mat_')) {
      const mask = new THREE.MeshPhysicalMaterial({ color: new THREE.Color(0.006, 0.075, 0.034), roughness: 0.48, metalness: 0, transparent: true, opacity: 0.86, side: THREE.DoubleSide, clearcoat: 0.25, clearcoatRoughness: 0.4 });
      return mask;
    }
    return new THREE.MeshStandardMaterial(p);
  }

  /** A material whose vertices follow their part's texel, and which shows only behind the sweep where it is asked to. */
  follow(material, sweep) {
    material.onBeforeCompile = shader => {
      Object.assign(shader.uniforms, this.uniforms);
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', `#include <common>\nattribute float aPart;\nuniform sampler2D tPart;\nvarying vec2 vPart;\nvarying float vAcross;`)
        .replace('#include <begin_vertex>', `#include <begin_vertex>
          vPart = vec2(0.0);
          vAcross = position.x;
          if (aPart > -0.5) {
            vec4 part = texelFetch(tPart, ivec2(int(aPart + 0.5), 0), 0);
            transformed.y += part.x;
            transformed *= step(0.5, part.y);
            vPart = part.zw;
          }`);
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', `#include <common>\nuniform vec3 uGlow;\nuniform vec3 uLamp;\nuniform float uSweep;\nvarying vec2 vPart;\nvarying float vAcross;`)
        .replace('#include <clipping_planes_fragment>', `#include <clipping_planes_fragment>\n${sweep > 0 ? 'if (vAcross > uSweep) discard;' : sweep < 0 ? 'if (vAcross < uSweep) discard;' : ''}`)
        .replace('#include <emissivemap_fragment>', `#include <emissivemap_fragment>\ntotalEmissiveRadiance += uGlow * vPart.x + uLamp * vPart.y;`);
    };
    material.customProgramCacheKey = () => `part${sweep}`;
    this.materials.push(material);
    return material;
  }

  mesh(geometry, material, sweep = 0) {
    if (!geometry.attributes.aPart) geometry.setAttribute('aPart', new THREE.BufferAttribute(new Float32Array(geometry.attributes.position.count).fill(-1), 1));
    const mesh = new THREE.Mesh(geometry, this.follow(material, sweep));
    mesh.castShadow = mesh.receiveShadow = true;
    const depth = new THREE.MeshDepthMaterial({ depthPacking: THREE.RGBADepthPacking, side: THREE.DoubleSide });
    depth.onBeforeCompile = shader => {
      Object.assign(shader.uniforms, this.uniforms);
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nattribute float aPart;\nuniform sampler2D tPart;')
        .replace('#include <begin_vertex>', `#include <begin_vertex>
          if (aPart > -0.5) { vec4 part = texelFetch(tPart, ivec2(int(aPart + 0.5), 0), 0); transformed.y += part.x; transformed *= step(0.5, part.y); }`);
    };
    mesh.customDepthMaterial = depth;
    return mesh;
  }

  grow(name, x, y, z) {
    const b = (this.bounds[name] ||= new THREE.Box3());
    b.expandByPoint(V(x, y, z));
  }

  /** The geometry in metres, with no node transform left on it. */
  flat(o) {
    const g = o.geometry.clone();
    const p = g.attributes.position, n = g.attributes.normal;
    const position = new Float32Array(p.count * 3), normal = new Float32Array(p.count * 3);
    const v = V(), turn = new THREE.Matrix3().getNormalMatrix(o.matrixWorld);
    for (let k = 0; k < p.count; k++) {
      v.fromBufferAttribute(p, k).applyMatrix4(o.matrixWorld).toArray(position, k * 3);
      if (n) v.fromBufferAttribute(n, k).applyMatrix3(turn).normalize().toArray(normal, k * 3);
    }
    const out = new THREE.BufferGeometry();
    out.setIndex(g.index);
    out.setAttribute('position', new THREE.BufferAttribute(position, 3));
    if (n) out.setAttribute('normal', new THREE.BufferAttribute(normal, 3)); else out.computeVertexNormals();
    return out;
  }

  adoptBoard(root) {
    root.position.y = this.box.below * MM; // the picture's own zero is the board's underside
    root.updateMatrixWorld(true);
    this.picks = [];
    root.traverse(o => {
      if (!o.isMesh) return;
      const g = this.flat(o);
      const runs = o.userData.parts || o.parent?.userData?.parts || [];
      const part = new Float32Array(g.attributes.position.count).fill(-1);
      const bare = runs.every(([n]) => !(n in this.index));
      if (!bare) {
        const p = g.attributes.position;
        for (const [name, first, count] of runs) {
          const at = this.index[name] ?? -1;
          for (let k = first * 3; k < (first + count) * 3; k++) {
            const v = g.index.getX(k);
            part[v] = at;
            this.grow(name, p.getX(v), p.getY(v), p.getZ(v));
          }
        }
      }
      g.setAttribute('aPart', new THREE.BufferAttribute(part, 1));
      const own = o.material;
      const core = bare && !own.transparent && own.metalness < 0.5;
      if (core) this.core = own.color;
      const mesh = this.mesh(g, this.look(own), bare && !core ? 1 : 0);
      if (core) { mesh.material.color.setRGB(0.3, 0.25, 0.12); mesh.material.roughness = 0.75; this.coreMesh = mesh; }
      if (own.transparent) mesh.castShadow = false;
      mesh.userData.runs = bare ? null : runs;
      mesh.userData.bare = bare;
      this.groups.board.add(mesh);
      this.picks.push(mesh);
    });
  }

  /** With no picture: a slab, and each part as the block that its footprint gives, as tall as a guess from its size. */
  drawBoard() {
    this.picks = [];
    const core = this.mesh(new THREE.BoxGeometry(this.width, this.box.board * MM, this.height).translate(this.width / 2, this.top - this.box.board * MM / 2, this.height / 2),
      new THREE.MeshStandardMaterial({ color: new THREE.Color(0.02, 0.12, 0.06), roughness: 0.4 }));
    this.coreMesh = core;
    core.userData.bare = true;
    this.groups.board.add(core);
    this.picks.push(core);
    for (const [name, x, y, turn] of this.scene.board.places) {
      const print = this.scene.board.footprints[this.scene.board.prints[name]];
      if (!print) continue;
      const b = print.body;
      const [w, d] = [(b.x1 - b.x0) * MM, (b.y1 - b.y0) * MM];
      const tall = clamp(Math.sqrt(w * d) * 0.45, 0.0006, 0.018);
      const put = (g, gap) => g.rotateY(-turn * Math.PI / 180).translate(x * MM, this.top + gap, y * MM);
      const body = put(new THREE.BoxGeometry(w, tall, d).translate((+b.x0 + +b.x1) / 2 * MM, tall / 2, (+b.y0 + +b.y1) / 2 * MM), 0.0001);
      const lit = this.scene.parts[name]?.type === 'led';
      const add = (g, m) => {
        g.setAttribute('aPart', new THREE.BufferAttribute(new Float32Array(g.attributes.position.count).fill(this.index[name]), 1));
        const mesh = this.mesh(g, m);
        mesh.userData.name = name;
        this.groups.board.add(mesh);
        this.picks.push(mesh);
        const box = new THREE.Box3().setFromBufferAttribute(g.attributes.position);
        (this.bounds[name] ||= new THREE.Box3()).union(box);
      };
      add(body, new THREE.MeshStandardMaterial({ color: lit ? new THREE.Color(0.5, 0.6, 0.5) : new THREE.Color(0.02, 0.02, 0.022), roughness: 0.5 }));
      for (const pad of print.pads) {
        add(put(new THREE.BoxGeometry(pad.w * MM, 0.00012, pad.h * MM).translate(pad.x * MM, 0.00006, pad.y * MM), 0), new THREE.MeshStandardMaterial({ color: new THREE.Color(0.75, 0.74, 0.7), metalness: 1, roughness: 0.3 }));
      }
    }
  }

  adoptProduct(root) {
    root.updateMatrixWorld(true);
    const top = root.children.length === 1 ? root.children[0].children : root.children;
    this.lampPipe = [];
    for (const node of [...top]) {
      const group = node.userData?.group || 'base';
      const name = this.unsafe(node.name);
      node.traverse(o => {
        if (!o.isMesh) return;
        const g = this.flat(o);
        const count = g.attributes.position.count;
        const body = /^(.*)'s body$/.exec(name);
        const part = new Float32Array(count).fill(-1);
        const p = g.attributes.position;
        if (body && body[1] in this.index) {
          part.fill(this.index[body[1]]);
          for (let k = 0; k < count; k++) this.grow(body[1], p.getX(k), p.getY(k), p.getZ(k));
        } else if (name === 'board screws') part.fill(this.index.screws);
        else if (name === 'leads') this.leads = { g, part };
        g.setAttribute('aPart', new THREE.BufferAttribute(part, 1));
        const mesh = this.mesh(g, this.look(o.material));
        mesh.userData.name = body ? body[1] : name;
        const into = name === 'lid screws' ? this.groups.screws : this.groups[group] || this.groups.base;
        if (name === 'lamp') { mesh.material.emissive = new THREE.Color(0.06, 1, 0.16); mesh.material.emissiveIntensity = 0; this.lampPipe.push(mesh.material); }
        into.add(mesh);
        this.picks.push(mesh);
      });
    }
    // Each lead goes with the part that stands over it.
    if (this.leads) {
      const { g, part } = this.leads, p = g.attributes.position;
      const bodies = Object.entries(this.bounds).filter(([n]) => n in this.index);
      for (let k = 0; k < p.count; k++) {
        let best = 1e9;
        for (const [n, b] of bodies) {
          const [dx, dz] = [Math.max(b.min.x - p.getX(k), 0, p.getX(k) - b.max.x), Math.max(b.min.z - p.getZ(k), 0, p.getZ(k) - b.max.z)];
          const d = dx * dx + dz * dz;
          if (d < best) { best = d; part[k] = this.index[n]; }
        }
      }
    }
  }

  unsafe(n) {
    this.safe ||= Object.fromEntries(Object.keys(this.scene.things || {}).map(t => [t.replace(/\s/g, '_').replace(/[\[\]\.:\/]/g, ''), t]));
    return this.safe[n] ?? n;
  }

  drawBox() {
    const [w, h, t] = [this.width + 0.012, this.height + 0.012, 0.0025];
    const [x, z, tall] = [this.width / 2, this.height / 2, this.box.rim * MM];
    const m = () => new THREE.MeshStandardMaterial({ color: new THREE.Color(0.035, 0.036, 0.04), metalness: 0.6, roughness: 0.45 });
    const add = (g, group) => { const mesh = this.mesh(g, m()); mesh.userData.name = group; this.groups[group].add(mesh); this.picks.push(mesh); };
    add(new THREE.BoxGeometry(w, t, h).translate(x, -t / 2, z), 'base');
    for (const s of [-1, 1]) {
      add(new THREE.BoxGeometry(w, tall, t).translate(x, tall / 2, z + s * (h / 2 - t / 2)), 'base');
      add(new THREE.BoxGeometry(t, tall, h).translate(x + s * (w / 2 - t / 2), tall / 2, z), 'base');
    }
    add(new THREE.BoxGeometry(w, t, h).translate(x, tall + t / 2, z), 'lid');
  }

  /** The copper in the order in which the design program laid it, as thin bars that grow. */
  copper() {
    const rows = this.scene.board.copper;
    const g = new THREE.BoxGeometry(1, 1, 1);
    const material = new THREE.MeshStandardMaterial({ color: new THREE.Color(0.78, 0.42, 0.2), metalness: 1, roughness: 0.3 });
    this.bars = new THREE.InstancedMesh(g, this.follow(material, -1), rows.length);
    // An instance has its place in its matrix, so what the sweep asks is where it lies on the board.
    material.onBeforeCompile = shader => {
      shader.uniforms.uSweep = this.uniforms.uSweep;
      shader.vertexShader = shader.vertexShader.replace('#include <common>', '#include <common>\nvarying float vAcross;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\nvAcross = (instanceMatrix * vec4(position, 1.0)).x;');
      shader.fragmentShader = shader.fragmentShader.replace('#include <common>', '#include <common>\nuniform float uSweep;\nvarying float vAcross;')
        .replace('#include <clipping_planes_fragment>', '#include <clipping_planes_fragment>\nif (vAcross < uSweep) discard;');
    };
    material.customProgramCacheKey = () => 'bars';
    this.bars.receiveShadow = true;
    this.bars.frustumCulled = false;
    this.laid = rows.map(([kind, r]) => {
      if (kind === 'via') return { x: r[1] * MM, z: r[2] * MM, w: r[3] * MM, d: r[3] * MM, turn: 0, back: false, via: true };
      const [, x0, y0, x1, y1, side, width] = r;
      const back = side === 'back';
      if (kind === 'plate') return { x: (x0 + x1) / 2 * MM, z: (y0 + y1) / 2 * MM, w: Math.abs(x1 - x0) * MM, d: Math.abs(y1 - y0) * MM, turn: 0, back };
      const [dx, dy] = [x1 - x0, y1 - y0];
      return { x: (x0 + x1) / 2 * MM, z: (y0 + y1) / 2 * MM, w: (Math.hypot(dx, dy) + +width) * MM, d: width * MM, turn: -Math.atan2(dy, dx), back };
    });
    this.groups.board.add(this.bars);
    this.barsAt = -1;
  }

  layCopper(u) {
    if (u === this.barsAt) return;
    this.barsAt = u;
    const n = this.laid.length, m = new THREE.Matrix4(), q = new THREE.Quaternion(), up = V(0, 1, 0);
    this.laid.forEach((b, k) => {
      const grown = settle((u * (n + 40) - k) / 40);
      const thick = 0.00007;
      const y = b.back ? this.bottom - thick / 2 : this.top + thick / 2;
      q.setFromAxisAngle(up, b.turn);
      m.compose(V(b.x, b.via ? (this.top + this.bottom) / 2 : y, b.z), q, V(Math.max(b.w * grown, 1e-9), b.via ? (this.top - this.bottom + 0.00016) * (grown > 0 ? 1 : 1e-6) : thick * (grown > 0 ? 1 : 1e-6), Math.max(b.d * grown, 1e-9)));
      this.bars.setMatrixAt(k, m);
    });
    this.bars.instanceMatrix.needsUpdate = true;
  }

  /** The order number on top of each chip, as its marking. */
  markings() {
    for (const name of this.names) {
      const part = this.scene.parts[name], b = this.bounds[name];
      if (!part?.number || !b) continue;
      const flat = /^(LQFP|SOIC|TO-|relay|HVSSOP|SOT-223|DIP)/.test(this.scene.board.prints[name]);
      if (!flat && name !== this.scene.hero) continue;
      const place = this.scene.board.places[this.index[name]];
      const print = this.scene.board.footprints[this.scene.board.prints[name]].body;
      const size = Math.min(print.x1 - print.x0, print.y1 - print.y0) * MM;
      const hero = name === this.scene.hero;
      const c = document.createElement('canvas');
      c.width = c.height = hero ? 1024 : 512;
      const x = c.getContext('2d'), s = c.width;
      const lines = part.number.match(/.{1,9}/g).slice(0, 3);
      x.fillStyle = '#ffffff';
      x.textAlign = 'center';
      x.textBaseline = 'middle';
      x.font = `500 ${s * 0.135}px "Atkinson Hyperlegible Next"`;
      lines.forEach((l, k) => x.fillText(l, s / 2, s * (0.5 + (k - (lines.length - 1) / 2) * 0.17), s * 0.86));
      const map = new THREE.CanvasTexture(c);
      map.anisotropy = 8;
      const wide = hero ? size * 0.74 : size * 0.8;
      const angle = hero ? 0 : Math.round(-place[3] / 90) * Math.PI / 2;
      const top = this.bodyTop(name, b);
      const g = new THREE.PlaneGeometry(wide, wide).rotateX(-Math.PI / 2).rotateY(angle).translate(place[1] * MM, top + 0.00002, place[2] * MM);
      g.setAttribute('aPart', new THREE.BufferAttribute(new Float32Array(4).fill(this.index[name]), 1));
      const mesh = this.mesh(g, new THREE.MeshStandardMaterial({ color: 0xb8b8b4, map, transparent: true, roughness: 0.8, polygonOffset: true, polygonOffsetFactor: -2 }));
      mesh.castShadow = false;
      this.groups.board.add(mesh);
    }
  }
  bodyTop(name, b) { return b.max.y; }

  /** What hangs on the pins that the program drives, from the net list: tracks, and the parts that they switch. */
  signals() {
    const { parts, board, hero, lamp, columns } = this.scene;
    const nets = {};
    for (const [p, v] of Object.entries(parts)) for (const [pin, net] of Object.entries(v.pins || {})) if (net) (nets[net] ||= []).push([p, pin]);
    this.nets = nets;
    const tracks = {};
    for (const [kind, r] of board.copper) if (kind === 'track') (tracks[r[0]] ||= []).push(r);
    const roles = parts[hero].roles || {};
    const column = {};
    for (const [name, to] of Object.entries(columns || {})) if (Array.isArray(to)) column[to[0]] = { name, turned: true };
    this.lines = [];
    const at = Object.fromEntries(board.places.map(p => [p[0], p]));
    const near = (p, x, y) => Math.hypot(at[p][1] - x, at[p][2] - y);
    for (const [pin, net] of Object.entries(parts[hero].pins || {})) {
      if (!net || roles[pin] !== 'output') continue;
      const line = { pin, net, column: column[net]?.name || net, pieces: [], switched: [], lamp: false };
      const seen = new Set();
      const walk = (net, from, start) => {
        if (seen.has(net) || (nets[net] || []).length > 8 || seen.size > 7) return;
        seen.add(net);
        // How far each end of each track is from where the signal comes in.
        const list = (tracks[net] || []).map(r => ({ r, d: null }));
        const ends = new Map(), key = (x, y) => `${Math.round(x * 5)},${Math.round(y * 5)}`;
        let first = null, least = 1e9;
        for (const { r } of list) for (const [x, y] of [[r[1], r[2]], [r[3], r[4]]]) if (near(from, x, y) < least) { least = near(from, x, y); first = [x, y]; }
        let far = start;
        if (first) {
          ends.set(key(...first), start);
          for (let turn = 0; turn < list.length + 1; turn++) {
            for (const item of list) {
              if (item.d) continue;
              const [a, b] = [key(item.r[1], item.r[2]), key(item.r[3], item.r[4])];
              const long = Math.hypot(item.r[3] - item.r[1], item.r[4] - item.r[2]) * MM;
              if (ends.has(a)) { item.d = [ends.get(a), ends.get(a) + long]; if (!ends.has(b)) ends.set(b, item.d[1]); }
              else if (ends.has(b)) { item.d = [ends.get(b) + long, ends.get(b)]; ends.set(a, item.d[0]); }
            }
          }
          for (const { r, d } of list) {
            const e = d || [start, start];
            far = Math.max(far, ...e);
            const long = Math.hypot(r[3] - r[1], r[4] - r[2]) * MM, n = Math.max(1, Math.ceil(long / 0.0012));
            for (let k = 0; k < n; k++) {
              const [u0, u1] = [k / n, (k + 1) / n], mix = u => [r[1] + (r[3] - r[1]) * u, r[2] + (r[4] - r[2]) * u];
              const [p, q] = [mix(u0), mix(u1)];
              line.pieces.push({ x: (p[0] + q[0]) / 2 * MM, z: (p[1] + q[1]) / 2 * MM, w: long / n + r[6] * MM * 0.5, d: r[6] * MM, turn: -Math.atan2(r[4] - r[2], r[3] - r[1]), dist: e[0] + (e[1] - e[0]) * (u0 + u1) / 2, back: r[5] === 'back' });
            }
          }
        }
        for (const [p, pin] of nets[net]) {
          if (p === from) continue;
          const pins = parts[p].pins, all = Object.entries(pins).filter(([, n]) => n);
          if (p === lamp) { line.lamp = true; line.lampAt = far; continue; }
          const out = pin.startsWith('IN') ? pins[pin.replace('IN', 'OUT')] : null;
          if (out) { walk(out, p, far); continue; }
          if (pin === 'G' && pins.D) {
            line.switched.push([p, far]);
            const coil = (nets[pins.D] || []).find(([q, other]) => q !== p && /^A\d$/.test(other));
            if (coil) { walk(pins.D, p, far); line.switched.push([coil[0], far]); }
            continue;
          }
          if (all.length === 2) { const other = all.find(([, n]) => n !== net); if (other && (nets[other[1]] || []).length <= 5) walk(other[1], p, far); }
        }
      };
      walk(net, hero, 0);
      this.lines.push(line);
    }
    const all = this.lines.flatMap((l, k) => l.pieces.map(p => ({ ...p, line: k })));
    this.pieces = all;
    this.beads = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false, toneMapped: true }), Math.max(all.length, 1));
    this.beads.frustumCulled = false;
    const m = new THREE.Matrix4(), q = new THREE.Quaternion();
    const none = new THREE.Color(0, 0, 0);
    all.forEach((p, k) => {
      q.setFromAxisAngle(V(0, 1, 0), p.turn);
      m.compose(V(p.x, this.top + 0.00016, p.z), q, V(p.w, 0.00004, Math.max(p.d * 1.8, 0.0006)));
      this.beads.setMatrixAt(k, m);
      this.beads.setColorAt(k, none);
    });
    this.groups.board.add(this.beads);
    const box = new THREE.Box3();
    if (this.bounds[hero]) box.union(this.bounds[hero]);
    for (const l of this.lines) { for (const [p] of l.switched) if (this.bounds[p]) box.union(this.bounds[p]); }
    this.signalBounds = box;
    this.lampLight = new THREE.PointLight(new THREE.Color(0.06, 1, 0.16), 0, 0.12, 2);
    this.groups.board.add(this.lampLight);
    if (this.bounds[lamp]) this.lampLight.position.copy(this.bounds[lamp].getCenter(V())).add(V(0, 0.003, 0));
  }

  /** `level(line, late)`: how high the line's pin is, `late` seconds of the film ago; `edge` how fresh its last rise is. */
  drive(level, strength) {
    const speed = 0.11; // metres of copper in a second of the film: drawn
    const glow = this.uniforms.uGlow.value, c = new THREE.Color();
    this.beads.visible = strength > 0;
    const s = this.state;
    for (const n of this.names) { s[this.index[n] * 4 + 2] = 0; s[this.index[n] * 4 + 3] = 0; }
    let lamp = 0;
    if (strength > 0) {
      this.pieces.forEach((p, k) => {
        const l = this.lines[p.line];
        const late = p.dist / speed, now = level(l, late), was = level(l, late + 0.12);
        const v = strength * (now * 1.5 + clamp(now - was, 0, 1) * 4) * (p.back ? 0.35 : 1);
        this.beads.setColorAt(k, c.copy(glow).multiplyScalar(v));
      });
      this.beads.instanceColor.needsUpdate = true;
      for (const l of this.lines) for (const [p, d] of l.switched) {
        const i = this.index[p] * 4 + 2;
        s[i] = Math.max(s[i], level(l, d / speed) * 0.32 * strength);
      }
    }
    for (const l of this.lines) if (l.lamp) lamp = Math.max(lamp, level(l, strength > 0 ? l.lampAt / speed : 0));
    this.shine(lamp);
  }
  shine(lamp) {
    const { lamp: name } = this.scene;
    this.lampNow = lamp;
    if (name) this.state[this.index[name] * 4 + 3] = lamp * 4;
    this.lampLight.intensity = lamp * 0.0005;
    for (const m of this.lampPipe || []) m.emissiveIntensity = lamp * 4;
  }

  /**
   * Where everything is, from how far each level has gone, 0 to 1.
   * The hero stands alone; the bare board rises under it; copper grows; the coat of paint sweeps over; the parts land.
   */
  pose(board, enclosure, opened = 0) {
    const s = this.state, n = this.names.length;
    const rise = ease(board / 0.16);
    const parts = clamp((board - 0.5) / 0.46);
    this.layCopper(clamp((board - 0.1) / 0.34));
    this.uniforms.uSweep.value = this.width * 1.02 * smooth(0.4, 0.56, board);
    if (!this.pictured) this.uniforms.uSweep.value = board < 0.56 ? -1 : 1;
    const hero = this.index[this.scene.hero];
    for (let k = 0; k < n; k++) {
      let u = clamp((parts * (n + 26) - k) / 26);
      let lift = (1 - settle(u)) * 0.05, shown = u > 0;
      if (k === hero) { u = ease((board - 0.44) / 0.1); lift = (1 - u) * HOVER; shown = true; }
      s[k * 4] = lift; s[k * 4 + 1] = shown ? 1 : 0;
    }
    const slab = this.groups.board.children;
    for (const m of slab) if (m.userData.bare) { m.position.y = -(1 - rise) * 0.02; m.visible = board > 0.001; }
    this.bars.visible = board > 0.02 && board < 0.6;
    // The box: the base slides in under the board, the board goes down into it, then the wires, the lid and its screws.
    const [slide, drop, wire, close, turn] = [ease(enclosure / 0.3), ease((enclosure - 0.24) / 0.24), ease((enclosure - 0.4) / 0.16), ease((enclosure - 0.5) / 0.28), ease((enclosure - 0.74) / 0.22)];
    const g = this.groups;
    const shown = enclosure > 0.001;
    g.base.visible = shown; g.wires.visible = enclosure > 0.36; g.lid.visible = enclosure > 0.44; g.screws.visible = enclosure > 0.62;
    g.base.position.set(0, 0, (1 - slide) * 0.42);
    g.board.position.y = shown ? 0.06 * smooth(0, 0.16, enclosure) * (1 - drop) : 0;
    g.wires.position.y = (1 - wire) * 0.05;
    g.lid.position.y = (1 - close) * 0.16 + opened * 0.075;
    g.screws.position.y = (1 - close) * 0.16 + (1 - turn) * 0.02 + opened * 0.09;
    g.board.position.y += opened * 0.03;
    const i = this.index.screws * 4;
    s[i] = (1 - ease((enclosure - 0.44) / 0.1)) * 0.03; s[i + 1] = enclosure > 0.42 ? 1 : 0;
  }
  /** The name of what a ray hit. A mesh of the board holds many parts, each a run of its triangles. */
  nameAt(hit) {
    const { runs, name } = hit.object.userData;
    if (!runs) return name;
    let lo = 0, hi = runs.length - 1;
    while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (runs[mid][1] <= hit.faceIndex) lo = mid; else hi = mid - 1; }
    return runs[lo]?.[0];
  }
  commit() { this.texture.needsUpdate = true; }

  anchor(box) {
    const b = box.clone().applyMatrix4(this.root.matrixWorld);
    return { at: b.getCenter(V()), size: b.getSize(V()).length() / 2 };
  }
}
