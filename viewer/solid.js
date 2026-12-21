// The board in 3D, on plain WebGL. Each part is a simple solid with the case's own length, width and height.
// `x` runs to the right and `z` towards the reader, as the board's own millimetres do, and `y` runs up from its front face.
const Solid = opts => {
"use strict";
const { M, parts, nets, board, canvas, note, ink, state, calm, choose, hover, texture, low } = opts;
const say = text => { note.hidden = false; note.textContent = text; };
const idle = { choose() {}, theme() {}, show() {}, hidden: () => false };
if (!board) return idle;
const gl = canvas.getContext("webgl2", { antialias: true }) || canvas.getContext("webgl", { antialias: true });
if (!gl) { say("This browser has no WebGL, so it can't draw the board in 3D. The board and the schematic show every part."); return idle; }

// ---- solids ----
const pos = [], nor = [], col = [], own = [];
let part = -1;
const hex = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16) / 255);
const tone = { black: "#2b2826", dark: "#3a3633", metal: "#cfcac2", ferrite: "#4a4745", copper: "#c9783f", tape: "#e2b45c", cream: "#e6d7bd", tan: "#b99468", film: "#dba64a", blue: "#4f7f93",
  grey: "#8d8780", glass: "#e9e4da", can: "#37404a", foil: "#e3dfd8", base: "#57524d" };
for (const k in tone) tone[k] = hex(tone[k]);
function quad(a, b, c, d, n, colour) {
  for (const v of [a, b, c, a, c, d]) { pos.push(...v); nor.push(...n); col.push(...colour); own.push(part); }
}
function block(x0, y0, z0, x1, y1, z1, colour, top = colour) {
  quad([x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [0, 1, 0], top);
  quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [0, 0, 1], colour);
  quad([x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [0, 0, -1], colour);
  quad([x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [-1, 0, 0], colour);
  quad([x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [1, 0, 0], colour);
  quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], [0, -1, 0], colour);
}
// A round solid about an axis: `rings` are [place along the axis, radius, colour of the band up to the next ring].
function lathe(cx, cy, cz, axis, rings, steps = 28, paint = null) {
  const at = (t, r, a) => { const u = Math.cos(a) * r, v = Math.sin(a) * r; return axis === "y" ? [cx + u, cy + t, cz + v] : axis === "x" ? [cx + t, cy + v, cz + u] : [cx + u, cy + v, cz + t]; };
  const way = (t, r, a) => { const p = at(t, r, a); return [p[0] - cx, p[1] - cy, p[2] - cz]; };
  for (let k = 0; k + 1 < rings.length; k++) {
    const [t0, r0, colour] = rings[k], [t1, r1] = rings[k + 1], long = Math.hypot(t1 - t0, r1 - r0) || 1, nr = (t1 - t0) / long, nt = (r0 - r1) / long;
    for (let i = 0; i < steps; i++) {
      const a = i / steps * 2 * Math.PI, b = (i + 1) / steps * 2 * Math.PI, c = paint ? paint((a + b) / 2, k) || colour : colour;
      const p = [at(t0, r0, a), at(t0, r0, b), at(t1, r1, b), at(t1, r1, a)], n = [way(nt, nr, a), way(nt, nr, b), way(nt, nr, b), way(nt, nr, a)];
      for (const q of [0, 1, 2, 0, 2, 3]) { pos.push(...p[q]); nor.push(...n[q]); col.push(...c); own.push(part); }
    }
  }
}
const W = board.w / 2, H = board.h / 2;
const boxes = [];
parts.forEach((p, i) => {
  if (!p.place) return;
  part = i;
  const b = p.place.box, x0 = b[0] - W, z0 = b[1] - H, x1 = b[2] - W, z1 = b[3] - H, h = p.height, cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, w = x1 - x0, d = z1 - z0;
  const along = w >= d ? "x" : "z", long = Math.max(w, d), thin = Math.min(w, d);
  boxes.push([i, x0, 0, z0, x1, h, z1]);
  // A box in which `u` runs along the part's long side.
  const lay = (u0, y0, v0, u1, y1, v1, c, t) => along === "x" ? block(cx + u0, y0, cz + v0, cx + u1, y1, cz + v1, c, t) : block(cx + v0, y0, cz + u0, cx + v1, y1, cz + u1, c, t);
  const pads = p.pads || [], holes = pads.filter(q => q[5]);
  for (const q of holes) lathe(q[1] - W, -board.thick, q[2] - H, "y", [[-1.3, 0, tone.metal], [-1.3, Math.min(.45, q[5] / 2), tone.metal], [-.5, q[5] * .55, tone.metal], [0, q[3] * .48, tone.metal]], 10);
  const leads = y => { for (const q of pads) if (!q[5]) {
    const px = q[1] - W, pz = q[2] - H, big = Math.min(q[3], q[4]) > 3, inner = [Math.max(x0, Math.min(x1, px)), Math.max(z0, Math.min(z1, pz))];
    const t = Math.min(q[3], q[4]) * .36, l = Math.max(q[3], q[4]) * .36;
    if (big) block(px - q[3] * .46, 0, pz - q[4] * .46, px + q[3] * .46, Math.min(1.2, h * .3), pz + q[4] * .46, tone.metal);
    else if (Math.hypot(inner[0] - px, inner[1] - pz) > .05 || px - x0 < 1 || x1 - px < 1 || pz - z0 < 1 || z1 - pz < 1) {
      const flat = q[3] >= q[4];
      block(Math.min(px - (flat ? l : t), inner[0]), 0, Math.min(pz - (flat ? t : l), inner[1]), Math.max(px + (flat ? l : t), inner[0]), y, Math.max(pz + (flat ? t : l), inner[1]), tone.metal);
    }
  } };
  const legs = y => { for (const q of holes) lathe(q[1] - W, 0, q[2] - H, "y", [[0, .4, tone.metal], [y, .4, tone.metal]], 8); };
  switch (p.shape) {
    case "can": {
      const r = long / 2 - .1, minus = pads.find(q => q[0] >= 0 && /^[-−]|neg|^k$/i.test(p.pins[q[0]].name));
      const way = minus ? Math.atan2(minus[2] - H - cz, minus[1] - W - cx) : null;
      lathe(cx, 0, cz, "y", [[0, 0, tone.black], [0, r * .95, tone.black], [.6, r, tone.can], [h * .05, r * .95, tone.can], [h * .08, r, tone.can], [h - .8, r, tone.can], [h, r * .9, tone.foil], [h, r * .86, tone.foil], [h - .25, r * .8, tone.foil], [h - .25, 0, tone.foil]], 36,
        way === null ? null : (a, k) => k === 4 && Math.abs(Math.atan2(Math.sin(a - way), Math.cos(a - way))) < .36 ? tone.grey : null);
      break;
    }
    case "rod": case "rod-glass": {
      const r = Math.min(thin, h) / 2, y = h - r, l = long / 2, e = l * .22, body = l * (holes.length ? .78 : .98);
      const rings = p.shape === "rod" ? [[-body, 0, tone.cream], [-body, r * .8, tone.cream], [-body + .6, r, tone.cream], [body - .6, r, tone.cream], [body, r * .8, tone.cream], [body, 0, tone.cream]]
        : [[-body, 0, tone.metal], [-body, r, tone.metal], [-body + e, r, tone.metal], [-body + e, r * .88, tone.glass], [body - e, r * .88, tone.metal], [body - e, r, tone.metal], [body, r, tone.metal], [body, 0, tone.metal]];
      lathe(cx, y, cz, along, rings, 24);
      for (const q of holes) {
        const px = q[1] - W, pz = q[2] - H;
        block(px - .35, 0, pz - .35, px + .35, y + .35, pz + .35, tone.metal);
        const u = along === "x" ? px - cx : pz - cz, s = Math.sign(u);
        if (Math.abs(u) > body) lay(Math.min(u, s * body), y - .35, -.35, Math.max(u, s * body), y + .35, .35, tone.metal);
      }
      break;
    }
    case "disc": {
      const r = Math.min(long, h) / 2 - .1, t = thin * .36;
      lathe(cx, h - r, cz, along === "x" ? "z" : "x", [[-t, 0, tone.blue], [-t, r * .82, tone.blue], [-t * .5, r, tone.blue], [t * .5, r, tone.blue], [t, r * .82, tone.blue], [t, 0, tone.blue]], 32);
      legs(Math.max(1, h - 2 * r + 2));
      break;
    }
    case "ring": {
      const r = Math.min(long, h) / 2, inner = r * .42, t = thin * .42, axis = along === "x" ? "z" : "x";
      lay(-r * .55, 0, -thin * .46, r * .55, Math.max(1.5, h - 2 * r + 2), thin * .46, tone.base);
      const turns = 40;
      lathe(cx, h - r, cz, axis, [[-t, inner + 1.4, tone.copper], [-t, r - 1.6, tone.copper], [-t + 1.8, r, tone.copper], [t - 1.8, r, tone.copper], [t, r - 1.6, tone.copper], [t, inner + 1.4, tone.copper], [t - 1.4, inner, tone.copper], [-t + 1.4, inner, tone.copper], [-t, inner + 1.4, tone.copper]], turns,
        a => { const k = Math.round((a / (2 * Math.PI)) * turns - .5), s = Math.abs(Math.sin(a)); return s > .955 ? tone.ferrite : k % 2 ? null : hex("#a9602f"); });
      break;
    }
    case "core": {
      const l = long / 2, v = thin / 2, f = h * .2;
      lay(-l, 0, -v * .98, l, 1.6, v * .98, tone.black);
      lay(-l * .93, 1.6, -v * .8, l * .93, f, v * .8, tone.ferrite);
      lay(-l * .93, h - f, -v * .8, l * .93, h, v * .8, tone.ferrite);
      for (const s of [-1, 1]) lay(Math.min(s * l * .93, s * l * .7), f, -v * .62, Math.max(s * l * .93, s * l * .7), h - f, v * .62, tone.ferrite);
      lathe(cx, 0, cz, "y", [[f, Math.min(l * .68, v * .96), tone.tape], [h - f, Math.min(l * .68, v * .96), tone.tape]], 32);
      break;
    }
    case "drum": {
      const r = thin / 2;
      block(x0, 0, z0, x1, h * .16, z1, tone.base);
      lathe(cx, 0, cz, "y", [[h * .16, r * .84, tone.copper], [h * .84, r * .84, tone.copper], [h * .84, r * .98, tone.ferrite], [h, r * .98, tone.ferrite], [h, 0, tone.ferrite]], 32);
      break;
    }
    case "chip2": {
      const e = long * .18, l = long / 2, v = thin / 2, body = p.sym === "resistor" || p.sym === "fuse" || p.sym === "thermistor" ? tone.black : p.sym === "coil" ? tone.ferrite : p.sym === "led" ? tone.glass : tone.tan;
      // The caps stand at the pads, so a chip that is wider than it is long is still right.
      const two = pads.length === 2 && Math.abs(pads[0][1] - pads[1][1]) > Math.abs(pads[0][2] - pads[1][2]) ? "x" : "z";
      if (two === along) { lay(-l + e, 0, -v, l - e, h, v, body); lay(-l, 0, -v, -l + e, h, v, tone.metal); lay(l - e, 0, -v, l, h, v, tone.metal); }
      else { lay(-l, 0, -v + e, l, h, v - e, body); lay(-l, 0, -v, l, h, -v + e, tone.metal); lay(-l, 0, v - e, l, h, v, tone.metal); }
      break;
    }
    case "case": {
      leads(Math.min(.5, h * .3));
      // A case whose own outline holds its large pad shows the metal at that end.
      const tab = pads.find(q => Math.min(q[3], q[4]) > 3 && !q[5]);
      let a = [x0, z0, x1, z1];
      if (tab && Math.max(w, d) > 6) {
        const px = tab[1] - W, pz = tab[2] - H;
        if (Math.abs(px - cx) > Math.abs(pz - cz)) a = px > cx ? [x0 + w * .22, z0, x1 - w * .1, z1] : [x0 + w * .1, z0, x1 - w * .22, z1];
        else a = pz > cz ? [x0, z0 + d * .22, x1, z1 - d * .1] : [x0, z0 + d * .1, x1, z1 - d * .22];
      }
      block(a[0], Math.min(.12, h * .1), a[1], a[2], h, a[3], tone.black, tone.dark);
      const one = pads.find(q => q[7] === "1") || pads[0];
      if (one && pads.length > 3) { const ux = Math.sign(one[1] - W - (a[0] + a[2]) / 2), uz = Math.sign(one[2] - H - (a[1] + a[3]) / 2), r = Math.min(.5, thin * .08); lathe((a[0] + a[2]) / 2 + ux * ((a[2] - a[0]) / 2 - 2.2 * r), h + .02, (a[1] + a[3]) / 2 + uz * ((a[3] - a[1]) / 2 - 2.2 * r), "y", [[0, r, tone.grey], [0, 0, tone.grey]], 14); }
      break;
    }
    case "pins":
      block(x0, 0, z0, x1, Math.min(2.5, h * .4), z1, tone.black);
      for (const q of holes) block(q[1] - W - .32, 0, q[2] - H - .32, q[1] - W + .32, h, q[2] - H + .32, tone.tape);
      break;
    case "terminal": {
      lay(-long / 2, 0, -thin / 2, long / 2, h * .62, thin / 2, tone.grey);
      lay(-long / 2, h * .62, -thin * .34, long / 2, h, thin * .34, tone.grey);
      for (const q of holes) lathe(q[1] - W, h + .02, q[2] - H, "y", [[0, Math.min(2.1, thin * .25), tone.metal], [0, 0, tone.metal]], 18);
      break;
    }
    case "metal":
      leads(.3); block(x0, 0, z0, x1, h * .3, z1, tone.base); block(x0 + .15, h * .3, z0 + .15, x1 - .15, h, z1 - .15, tone.metal, tone.foil);
      break;
    case "film":
      block(x0, .4, z0, x1, h, z1, tone.film); legs(.4);
      break;
    default:
      leads(.4); block(x0, holes.length ? .4 : 0, z0, x1, h, z1, p.sym === "relay" ? tone.can : tone.black, p.sym === "relay" ? tone.can : tone.dark); legs(.4);
  }
});
const high = Math.max(4, ...boxes.map(b => b[5]));

// ---- programs ----
const shader = (type, text) => { const s = gl.createShader(type); gl.shaderSource(s, text); gl.compileShader(s); return s; };
const program = (v, f) => { const p = gl.createProgram(); gl.attachShader(p, shader(gl.VERTEX_SHADER, v)); gl.attachShader(p, shader(gl.FRAGMENT_SHADER, f)); gl.linkProgram(p); return gl.getProgramParameter(p, gl.LINK_STATUS) ? p : null; };
const light = "vec3 lit(vec3 c,vec3 n,vec3 v){n=normalize(n);float s=max(dot(n,normalize(vec3(-.45,.8,.42))),0.);float r=max(dot(n,normalize(vec3(.7,.25,-.5))),0.);float k=.5+.1*n.y+.46*s+.14*r;vec3 h=normalize(normalize(vec3(-.45,.8,.42))+normalize(v));return c*k+vec3(1.,.95,.88)*pow(max(dot(n,h),0.),34.)*.16;}";
const solids = program("attribute vec3 p,n,c;uniform mat4 m;uniform vec3 e;varying vec3 vn,vc,vv;void main(){gl_Position=m*vec4(p,1.);vn=n;vc=c;vv=e-p;}",
  "precision mediump float;varying vec3 vn,vc,vv;uniform float a;" + light + "void main(){gl_FragColor=vec4(lit(vc,vn,vv),a);}");
const faces = program("attribute vec3 p;attribute vec2 t;uniform mat4 m;varying vec2 vt;void main(){gl_Position=m*vec4(p,1.);vt=t;}",
  "precision mediump float;varying vec2 vt;uniform sampler2D s;void main(){gl_FragColor=texture2D(s,vt);}");
if (!solids || !faces) { say("This browser's WebGL can't draw the board in 3D. The board and the schematic show every part."); return idle; }

// The board's own edge, as four walls.
part = -1;
{
  const t = -board.thick, c = hex(ink.core);
  quad([-W, t, H], [W, t, H], [W, 0, H], [-W, 0, H], [0, 0, 1], c); quad([W, t, -H], [-W, t, -H], [-W, 0, -H], [W, 0, -H], [0, 0, -1], c);
  quad([-W, t, -H], [-W, t, H], [-W, 0, H], [-W, 0, -H], [-1, 0, 0], c); quad([W, t, H], [W, t, -H], [W, 0, -H], [W, 0, H], [1, 0, 0], c);
}
const buffer = (data, how = gl.STATIC_DRAW) => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, how); return b; };
const base = new Float32Array(col), now = new Float32Array(base), many = own.length;
const bPos = buffer(new Float32Array(pos)), bNor = buffer(new Float32Array(nor)), bCol = buffer(now, gl.DYNAMIC_DRAW);
const T = -board.thick;
const bFace = buffer(new Float32Array([-W, 0, -H, 0, 0, -W, 0, H, 0, 1, W, 0, H, 1, 1, -W, 0, -H, 0, 0, W, 0, H, 1, 1, W, 0, -H, 1, 0,
  -W, T, -H, 0, 0, W, T, H, 1, 1, -W, T, H, 0, 1, -W, T, -H, 0, 0, W, T, -H, 1, 0, W, T, H, 1, 1]));
const at = (p, name, b, size, stride = 0, from = 0) => { const a = gl.getAttribLocation(p, name); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, size, gl.FLOAT, false, stride, from); };
const pictures = [0, 1].map(() => { const c = document.createElement("canvas"); c.width = Math.min(2048, gl.getParameter(gl.MAX_TEXTURE_SIZE)); c.height = Math.round(c.width * board.h / board.w); return { c, t: gl.createTexture(), stale: true }; });
const sharp = gl.getExtension("EXT_texture_filter_anisotropic"), two = typeof WebGL2RenderingContext !== "undefined" && gl instanceof WebGL2RenderingContext;
function print(k) {
  const q = pictures[k];
  if (!q.stale) return;
  q.stale = false; texture(q.c, k === 1);
  gl.bindTexture(gl.TEXTURE_2D, q.t);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, q.c);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  if (two) gl.generateMipmap(gl.TEXTURE_2D);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, two ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
  if (sharp) gl.texParameterf(gl.TEXTURE_2D, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 8);
}

// ---- the eye ----
const FOV = .5, eye = { yaw: .5, tilt: .8, far: 300, x: 0, y: 0, z: 0, lift: 0 };
let wide = 0, tall = 0, dirty = false, ready = false, run = null, matrix = null, spot = [0, 0, 0], late = null;
const axes = e => {
  const cy = Math.cos(e.yaw), sy = Math.sin(e.yaw), ct = Math.cos(e.tilt), st = Math.sin(e.tilt);
  return { r: [cy, 0, -sy], u: [-sy * st, ct, -cy * st], f: [sy * ct, st, cy * ct] };       // right, up, and back towards the reader
};
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
function look() {
  const { r, u, f } = axes(eye), c = [eye.x, eye.y, eye.z], near = Math.max(1, eye.far * .05), end = eye.far * 3 + 400, k = 1 / Math.tan(FOV / 2), a = wide / tall;
  spot = c.map((v, i) => v + f[i] * eye.far);
  // The panel at the foot takes part of the screen, so the middle of the picture moves up by half of it.
  const g = Math.min(1, a), kx = k * g / a, ky = k * g, up = eye.lift / tall;
  const p = (end + near) / (near - end), q = 2 * end * near / (near - end);
  const rows = [[...r, -dot(r, spot)], [...u, -dot(u, spot)], [...f, -dot(f, spot)]];
  matrix = [];
  for (let i = 0; i < 4; i++) matrix.push(rows[0][i] * kx, rows[1][i] * ky - rows[2][i] * up, rows[2][i] * p + (i === 3 ? q : 0), -rows[2][i]);
}
function to(x, y, z) {
  const m = matrix, w = m[3] * x + m[7] * y + m[11] * z + m[15];
  return [((m[0] * x + m[4] * y + m[8] * z + m[12]) / w + 1) / 2 * wide, (1 - (m[1] * x + m[5] * y + m[9] * z + m[13]) / w) / 2 * tall, w];
}
function ray(px, py) {
  const { r, u, f } = axes(eye), g = Math.min(1, wide / tall), k = 1 / Math.tan(FOV / 2) * g, nx = (px / wide * 2 - 1) / k * (wide / tall), ny = (1 - py / tall * 2 - eye.lift / tall) / k;
  const d = [0, 1, 2].map(i => r[i] * nx + u[i] * ny - f[i]), l = Math.hypot(...d);
  return d.map(v => v / l);
}
const limits = e => { e.tilt = Math.max(-1.55, Math.min(1.55, e.tilt)); e.far = Math.max(18, Math.min(900, e.far)); e.x = Math.max(-W, Math.min(W, e.x)); e.z = Math.max(-H, Math.min(H, e.z)); return e; };
// Where the eye has to stand to see the whole board, as large as it can be and in the middle of what is free.
function whole(yaw, tilt) {
  const keep = { ...eye }, down = low(), right = 70;
  Object.assign(eye, { yaw, tilt, x: 0, y: 0, z: 0, lift: down, far: 400 });
  const { r, u } = axes(eye), flat = Math.hypot(u[0], u[2]) || 1;
  const corners = [-W, W].flatMap(x => [-H, H].flatMap(z => [[x, T, z], [x, high * .75, z]]));
  for (let i = 0; i < 14; i++) {
    look();
    const at = corners.map(c => to(...c)), x0 = Math.min(...at.map(p => p[0])), x1 = Math.max(...at.map(p => p[0])), y0 = Math.min(...at.map(p => p[1])), y1 = Math.max(...at.map(p => p[1]));
    const k = eye.far * 2 * Math.tan(FOV / 2) / Math.min(wide, tall), dx = (x0 + x1) / 2 - (wide - right + 10) / 2, dy = (y0 + y1) / 2 - (tall - down) / 2;
    eye.x += (r[0] * dx - u[0] / flat * dy) * k; eye.z += (r[2] * dx - u[2] / flat * dy) * k;
    eye.far *= Math.max(.6, Math.min(1.6, Math.max((x1 - x0) / (wide - right - 22), (y1 - y0) / (tall - down - 24))));
  }
  const out = { ...eye };
  Object.assign(eye, keep);
  return out;
}
function go(to, jump) {
  run = null;
  if (jump || calm.matches) { Object.assign(eye, limits(to)); paint(); return; }
  const from = { ...eye }, start = performance.now(), mine = run = {};
  to.yaw = from.yaw + Math.atan2(Math.sin(to.yaw - from.yaw), Math.cos(to.yaw - from.yaw));
  const step = t => {
    if (run !== mine) return;
    const k = Math.min(1, (t - start) / 600), e = k < .5 ? 4 * k ** 3 : 1 - (2 - 2 * k) ** 3 / 2;
    for (const n in to) eye[n] = from[n] + (to[n] - from[n]) * e;
    limits(eye); paint();
    if (k < 1) requestAnimationFrame(step); else run = null;
  };
  requestAnimationFrame(step);
}
const start = () => tall > wide * 1.1 ? { yaw: Math.PI / 2 - .12, tilt: 1 } : { yaw: -.42, tilt: .82 };
function fit(jump, under = false) { const s = start(); go(whole(s.yaw, under ? -s.tilt : s.tilt), jump); }

// ---- drawing ----
const names = document.createElement("canvas");
names.className = "names"; names.setAttribute("aria-hidden", "true");
canvas.after(names);
const pen = names.getContext("2d");
function size() {
  const w = canvas.clientWidth, h = canvas.clientHeight;
  if (!w || !h) return;
  const d = Math.min(devicePixelRatio || 1, 2), turned = !ready || (wide > tall) !== (w > h);
  wide = w; tall = h;
  for (const c of [canvas, names]) { c.width = Math.round(w * d); c.height = Math.round(h * d); }
  pen.setTransform(d, 0, 0, d, 0, 0);
  if (turned) { ready = true; fit(true); if (late || state.sel) show(state.sel, true); late = null; }
  draw();
}
const paint = () => { if (dirty) return; dirty = true; requestAnimationFrame(() => { dirty = false; draw(); }); };
function draw() {
  if (!wide || !canvas.clientWidth) return;
  look();
  const back = hex(ink["surface-100"]), m = new Float32Array(matrix);
  gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(...back, 1); gl.enable(gl.DEPTH_TEST); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  const under = spot[1] < 0 ? 1 : 0;
  print(under);
  gl.useProgram(faces);
  at(faces, "p", bFace, 3, 20, 0); at(faces, "t", bFace, 2, 20, 12);
  gl.uniformMatrix4fv(gl.getUniformLocation(faces, "m"), false, m);
  gl.bindTexture(gl.TEXTURE_2D, pictures[under].t);
  gl.drawArrays(gl.TRIANGLES, under * 6, 6);
  gl.useProgram(solids);
  at(solids, "p", bPos, 3); at(solids, "n", bNor, 3); at(solids, "c", bCol, 3);
  gl.uniformMatrix4fv(gl.getUniformLocation(solids, "m"), false, m); gl.uniform3fv(gl.getUniformLocation(solids, "e"), spot);
  const clear = gl.getUniformLocation(solids, "a");
  gl.uniform1f(clear, 1);
  if (!ghost) gl.drawArrays(gl.TRIANGLES, 0, many);
  else {
    // With a choice made, the other parts turn to glass: only their nearest faces are drawn, so what is chosen shows through.
    for (const q of ghost.solid) gl.drawArrays(gl.TRIANGLES, ...q);
    gl.colorMask(false, false, false, false);
    for (const q of ghost.glass) gl.drawArrays(gl.TRIANGLES, ...q);
    gl.colorMask(true, true, true, true); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthFunc(gl.LEQUAL); gl.uniform1f(clear, .27);
    for (const q of ghost.glass) gl.drawArrays(gl.TRIANGLES, ...q);
    gl.disable(gl.BLEND); gl.depthFunc(gl.LESS);
  }
  write();
}
// Names stand on the parts that can be seen and that are large enough to carry one.
function write() {
  pen.clearRect(0, 0, wide, tall);
  if (spot[1] < 0 && !state.sel) return;
  const near = mine(), taken = [], font = getComputedStyle(document.body).fontFamily;
  const list = boxes.map(b => { const a = to((b[1] + b[4]) / 2, b[5], (b[3] + b[6]) / 2); return { b, a, size: Math.min(b[4] - b[1], b[6] - b[3]) * tall / a[2] }; })
    .filter(q => q.a[2] > 0 && (near.has(q.b[0]) ? q.size > 3 || near.size < 3 : q.size > 30)).sort((p, q) => near.has(q.b[0]) - near.has(p.b[0]) || q.size - p.size);
  for (const { b, a: [x, y], size } of list) {
    const on = near.has(b[0]);
    if (state.sel && !on) continue;
    const s = Math.max(13, Math.min(19, size * .28)), text = parts[b[0]].ref;
    pen.font = `700 ${s}px ${font}`;
    const l = pen.measureText(text).width / 2 + 5, h = s * .72;
    if (taken.some(t => x - l < t[2] && t[0] < x + l && y - h < t[3] && t[1] < y + h)) continue;
    const top = [(b[1] + b[4]) / 2, b[5] + .05, (b[3] + b[6]) / 2], d = top.map((v, i) => v - spot[i]), far = Math.hypot(...d), first = strike(spot, d.map(v => v / far));
    if (!on && first && first.i !== b[0] && first.t < far - .5) continue;
    taken.push([x - l, y - h, x + l, y + h]);
    pen.globalAlpha = on ? 1 : .88; pen.fillStyle = ink["surface-200"];
    pen.beginPath(); if (pen.roundRect) pen.roundRect(x - l, y - h, 2 * l, 2 * h, 4); else pen.rect(x - l, y - h, 2 * l, 2 * h); pen.fill();
    pen.globalAlpha = 1; pen.fillStyle = ink.ink; pen.textAlign = "center"; pen.textBaseline = "alphabetic"; pen.fillText(text, x, y + s * .345);
  }
}
const mine = () => new Set(!state.sel ? [] : state.sel.t === "part" ? [state.sel.i] : nets[state.sel.i].ends.map(e => e[0]));
let ghost = null;
function recolour() {
  const near = mine(), sel = state.sel, mask = hex(ink.mask), glow = hex("#d8482c");
  for (let v = 0; v < many; v++) for (let k = 0; k < 3; k++) {
    const c = base[v * 3 + k], i = own[v];
    now[v * 3 + k] = !sel || i < 0 ? c : !near.has(i) ? c * .3 + mask[k] * .5 : sel.t === "part" ? c * .22 + glow[k] * .78 : c;
  }
  ghost = sel ? { solid: [], glass: [] } : null;
  if (sel) for (let v = 0; v < many;) {
    let z = v;
    const full = own[v] < 0 || near.has(own[v]);
    while (z < many && (own[z] < 0 || near.has(own[z])) === full) z++;
    ghost[full ? "solid" : "glass"].push([v, z - v]); v = z;
  }
  gl.bindBuffer(gl.ARRAY_BUFFER, bCol); gl.bufferData(gl.ARRAY_BUFFER, now, gl.DYNAMIC_DRAW);
  for (const q of pictures) q.stale = true;
  paint();
}

// ---- choosing ----
function strike(from, d, grow = 0) {
  let best = null;
  for (const b of boxes) {
    let a = 0, z = Infinity;
    for (let k = 0; k < 3 && a <= z; k++) {
      const p = (b[1 + k] - grow - from[k]) / d[k], q = (b[4 + k] + grow - from[k]) / d[k];
      a = Math.max(a, Math.min(p, q)); z = Math.min(z, Math.max(p, q));
    }
    if (a <= z && (!best || a < best.t)) best = { i: b[0], t: a };
  }
  return best;
}
function pick(px, py, reach) {
  look();
  const under = spot[1] < 0, seen = (x, y) => {
    const d = ray(x, y), face = under ? T : 0, t = (face - spot[1]) / d[1], hit = strike(spot, d);
    const bx = spot[0] + d[0] * t, bz = spot[2] + d[2] * t, onBoard = t > 0 && Math.abs(bx) < W && Math.abs(bz) < H;
    return hit && !(onBoard && t < hit.t - .01) ? { part: hit.i } : onBoard ? { x: bx + W, y: bz + H } : {};
  };
  const mid = seen(px, py);
  if (mid.part !== undefined) return { t: "part", i: mid.part };
  if (!under) for (const r of [reach * .5, reach]) for (let a = 0; a < 8; a++) { const s = seen(px + Math.cos(a * Math.PI / 4) * r, py + Math.sin(a * Math.PI / 4) * r); if (s.part !== undefined) return { t: "part", i: s.part }; }
  if (mid.x === undefined) return null;
  const { x, y } = mid, side = under ? 1 : 0;
  for (const [n, back, x0, y0, x1, y1, w] of board.tracks) if (back === side) {
    const l = (x1 - x0) ** 2 + (y1 - y0) ** 2, t = l ? Math.max(0, Math.min(1, ((x - x0) * (x1 - x0) + (y - y0) * (y1 - y0)) / l)) : 0;
    if (Math.hypot(x - x0 - t * (x1 - x0), y - y0 - t * (y1 - y0)) < w / 2 + .4) return { t: "net", i: n };
  }
  for (const [n, back, x0, y0, x1, y1] of board.plates) if (back === side && x >= x0 && x <= x1 && y >= y0 && y <= y1) return { t: "net", i: n };
  return null;
}
function middle(sel) {
  if (sel.t === "part") { const b = boxes.find(b => b[0] === sel.i); return b && { x: (b[1] + b[4]) / 2, y: b[5] / 2, z: (b[3] + b[6]) / 2, size: Math.max(b[4] - b[1], b[6] - b[3], b[5]) }; }
  const at = nets[sel.i].ends.map(([p]) => boxes.find(b => b[0] === p)).filter(Boolean);
  if (!at.length) return null;
  const x0 = Math.min(...at.map(b => b[1])), x1 = Math.max(...at.map(b => b[4])), z0 = Math.min(...at.map(b => b[3])), z1 = Math.max(...at.map(b => b[6]));
  return { x: (x0 + x1) / 2, y: 2, z: (z0 + z1) / 2, size: Math.max(x1 - x0, z1 - z0) };
}
function show(sel, jump) {
  if (!ready) { late = sel; return; }
  if (!sel) return;
  const m = middle(sel);
  if (!m) return;
  const s = start(), all = whole(s.yaw, s.tilt), tilt = eye.tilt > .35 ? eye.tilt : s.tilt, yaw = jump ? s.yaw : eye.yaw;
  go({ yaw, tilt, x: m.x, y: m.y, z: m.z, far: Math.min(all.far, 70 + m.size * (sel.t === "part" ? 2.6 : 1.9)), lift: low() }, jump);
}
function hidden() {
  const m = state.sel && middle(state.sel);
  if (!m) return false;
  look();
  const [x, y, w] = to(m.x, m.y, m.z);
  return w < 0 || x < 20 || x > wide - 20 || y < 20 || y > tall - low() - 30;
}

const fingers = new Map();
let tap = null;
canvas.addEventListener("pointerdown", e => { run = null; canvas.setPointerCapture(e.pointerId); fingers.set(e.pointerId, [e.offsetX, e.offsetY]); if (fingers.size === 1) tap = { x: e.offsetX, y: e.offsetY, moved: false }; else if (tap) tap.moved = true; });
const slide = (dx, dy) => { const { r, u } = axes(eye), k = eye.far * 2 * Math.tan(FOV / 2) / Math.min(wide, tall), flat = Math.hypot(u[0], u[2]) || 1, s = Math.sign(eye.tilt) || 1; eye.x -= (r[0] * dx - u[0] / flat * dy * s * s) * k; eye.z -= (r[2] * dx - u[2] / flat * dy) * k; };
canvas.addEventListener("pointermove", e => {
  const was = fingers.get(e.pointerId), at = [e.offsetX, e.offsetY];
  if (!was) { if (e.pointerType === "mouse") { const h = pick(...at, 2); canvas.classList.toggle("at", !!h); hover(h, ...at); } return; }
  if (fingers.size === 1) {
    if (!tap.moved && Math.hypot(at[0] - tap.x, at[1] - tap.y) < (e.pointerType === "mouse" ? 4 : 9)) return;
    tap.moved = true; hover(null); canvas.classList.add("held");
    if (e.shiftKey || e.buttons === 2) slide(at[0] - was[0], at[1] - was[1]);
    else { eye.yaw -= (at[0] - was[0]) * .008; eye.tilt += (at[1] - was[1]) * .008; }
  } else {
    const other = [...fingers].find(([id]) => id !== e.pointerId)[1], a = Math.hypot(was[0] - other[0], was[1] - other[1]), b = Math.hypot(at[0] - other[0], at[1] - other[1]);
    if (a > 8) eye.far *= a / b;
    slide((at[0] - was[0]) / 2, (at[1] - was[1]) / 2);
  }
  fingers.set(e.pointerId, at); limits(eye); paint();
});
for (const n of ["pointerup", "pointercancel"]) canvas.addEventListener(n, e => {
  if (!fingers.delete(e.pointerId)) return;
  canvas.classList.remove("held");
  if (n === "pointerup" && !fingers.size && tap && !tap.moved) choose(pick(e.offsetX, e.offsetY, e.pointerType === "mouse" ? 3 : 14), { from: api });
});
canvas.addEventListener("pointerleave", () => hover(null));
canvas.addEventListener("contextmenu", e => e.preventDefault());
canvas.addEventListener("wheel", e => { e.preventDefault(); run = null; eye.far *= Math.exp(e.deltaY * (e.ctrlKey ? .01 : .0012)); limits(eye); paint(); }, { passive: false });
canvas.addEventListener("keydown", e => {
  const t = { ArrowLeft: ["yaw", .12], ArrowRight: ["yaw", -.12], ArrowUp: ["tilt", -.1], ArrowDown: ["tilt", .1] }[e.key];
  if (t) eye[t[0]] += t[1]; else if (e.key === "+" || e.key === "=") eye.far /= 1.2; else if (e.key === "-") eye.far *= 1.2; else if (e.key === "0") { fit(); e.preventDefault(); return; } else return;
  e.preventDefault(); run = null; limits(eye); paint();
});
let lost = false;
canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); lost = true; say("The browser has stopped the 3D drawing. Open the page again to bring it back."); });
const under = document.getElementById("under");
under.addEventListener("click", () => { const on = under.getAttribute("aria-pressed") !== "true"; under.setAttribute("aria-pressed", on); fit(false, on); });
document.getElementById("fit-3").addEventListener("click", () => fit(false, under.getAttribute("aria-pressed") === "true"));
new ResizeObserver(size).observe(canvas);
// Where the choice is on the screen, for a test that taps it.
const where = i => { look(); const b = boxes.find(q => q[0] === i); return b && to((b[1] + b[4]) / 2, b[5], (b[3] + b[6]) / 2); };
const api = { get run() { return run; }, get dirty() { return dirty; }, choose: () => { if (!lost) recolour(); }, theme: () => { if (!lost) recolour(); }, show, hidden, where };
return api;
};
