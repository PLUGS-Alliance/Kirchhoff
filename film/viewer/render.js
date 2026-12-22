// Two ways to draw one moment. Live: one pass, for a phone. Film: many passes, each with its own spot on the lens, its own
// instant while the shutter is open and its own point on each light, whose mean has soft shadows, depth of field and motion blur.
import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { clamp } from './data.js';

const V = (x, y, z) => new THREE.Vector3(x, y, z);
/** Halton's sequence: points that fill a square evenly however many are taken. */
const halton = (k, base) => { let f = 1, r = 0; while (k > 0) { f /= base; r += f * (k % base); k = Math.floor(k / base); } return r; };

const full = (fragment, uniforms, extra = {}) => new THREE.ShaderMaterial({
  uniforms, depthTest: false, depthWrite: false, ...extra,
  vertexShader: 'varying vec2 vUv; void main() { vUv = uv; gl_Position = vec4(position.xy, 0.0, 1.0); }',
  fragmentShader: `varying vec2 vUv;\n${fragment}`,
});

export class Renderer {
  constructor({ film, width, height, ratio }) {
    this.film = film;
    const r = (this.gl = new THREE.WebGLRenderer({ antialias: !film, preserveDrawingBuffer: film, powerPreference: 'high-performance' }));
    r.setPixelRatio(ratio);
    r.setSize(width, height, !film);
    r.toneMapping = THREE.ACESFilmicToneMapping;
    r.shadowMap.enabled = true;
    r.shadowMap.type = film ? THREE.PCFShadowMap : THREE.PCFSoftShadowMap;
    this.scene = new THREE.Scene();
    this.scene.fog = new THREE.Fog(0x000000, 1, 2);
    this.scene.background = new THREE.Color();
    const pmrem = new THREE.PMREMGenerator(r);
    this.scene.environment = pmrem.fromScene(new RoomEnvironment(), 0.03).texture;
    this.camera = new THREE.PerspectiveCamera(28, width / height, 0.01, 100);
    this.key = this.light(film ? 2048 : 2048);
    this.hemi = new THREE.HemisphereLight(0xffffff, 0x8a7f74, 1);
    if (film) this.dome = this.light(1024); else this.scene.add(this.hemi);
    if (film) this.buffers(width * ratio, height * ratio);
  }

  light(size) {
    const l = new THREE.DirectionalLight(0xffffff, 1);
    l.castShadow = true;
    l.shadow.mapSize.set(size, size);
    this.scene.add(l, l.target);
    return l;
  }

  buffers(w, h) {
    const make = (w, h, o = {}) => new THREE.WebGLRenderTarget(w, h, { type: THREE.HalfFloatType, ...o });
    this.one = make(w, h, { samples: 4 });
    this.sum = make(w, h, { type: THREE.FloatType, depthBuffer: false });
    this.blur = [2, 4, 8, 16, 32].map(k => [make(Math.ceil(w / k), Math.ceil(h / k), { depthBuffer: false }), make(Math.ceil(w / k), Math.ceil(h / k), { depthBuffer: false })]);
    this.quad = new THREE.Mesh(new THREE.PlaneGeometry(2, 2));
    this.quad.frustumCulled = false;
    this.flat = new THREE.Scene();
    this.flat.add(this.quad);
    this.eye = new THREE.OrthographicCamera(-1, 1, 1, -1, 0, 1);
    this.add = full('uniform sampler2D t; uniform float k; void main() { gl_FragColor = vec4(min(texture2D(t, vUv).rgb, vec3(40.0)) * k, 1.0); }', { t: { value: null }, k: { value: 1 } }, { blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor, toneMapped: false });
    this.bright = full('uniform sampler2D t; void main() { vec3 c = texture2D(t, vUv).rgb; float l = max(c.r, max(c.g, c.b)); gl_FragColor = vec4(c * smoothstep(1.1, 2.6, l), 1.0); }', { t: { value: null } }, { toneMapped: false });
    this.soft = full(`uniform sampler2D t; uniform vec2 d; void main() { vec3 c = texture2D(t, vUv).rgb * 0.227; 
      c += (texture2D(t, vUv + d * 1.385).rgb + texture2D(t, vUv - d * 1.385).rgb) * 0.316; c += (texture2D(t, vUv + d * 3.231).rgb + texture2D(t, vUv - d * 3.231).rgb) * 0.0703; gl_FragColor = vec4(c, 1.0); }`, { t: { value: null }, d: { value: new THREE.Vector2() } }, { toneMapped: false });
    this.last = full(`uniform sampler2D t; uniform sampler2D b0; uniform sampler2D b1; uniform sampler2D b2; uniform sampler2D b3; uniform sampler2D b4; uniform float bloom; uniform float edge; uniform float grain; uniform float seed;
      float noise(vec2 p) { return fract(sin(dot(p + seed, vec2(12.9898, 78.233))) * 43758.5453); }
      void main() {
        vec3 c = texture2D(t, vUv).rgb;
        c += bloom * (texture2D(b0, vUv).rgb * 0.5 + texture2D(b1, vUv).rgb * 0.45 + texture2D(b2, vUv).rgb * 0.4 + texture2D(b3, vUv).rgb * 0.35 + texture2D(b4, vUv).rgb * 0.3);
        vec2 q = vUv - 0.5; c *= 1.0 - edge * dot(q, q);
        gl_FragColor = vec4(c, 1.0);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
        gl_FragColor.rgb += (noise(gl_FragCoord.xy) - 0.5) * grain;
      }`, { t: { value: this.sum.texture }, b0: { value: null }, b1: { value: null }, b2: { value: null }, b3: { value: null }, b4: { value: null }, bloom: { value: 0.5 }, edge: { value: 0.55 }, grain: { value: 0.012 }, seed: { value: 0 } });
    this.last.toneMapped = true;
  }

  pass(material, target, clear = true) {
    this.quad.material = material;
    this.gl.setRenderTarget(target);
    this.gl.autoClear = clear;
    this.gl.render(this.flat, this.eye);
    this.gl.autoClear = true;
  }

  /** Lays the camera and the lights for a view: `v` is what the timeline says, `s` where on the lens and the lights. */
  aim(v, s) {
    const c = this.camera, far = v.dist;
    const dir = V(Math.sin(v.turn) * Math.cos(v.up), Math.sin(v.up), Math.cos(v.turn) * Math.cos(v.up));
    c.position.copy(v.at).addScaledVector(dir, far);
    c.up.set(0, 1, 0);
    c.lookAt(v.at);
    c.near = far * 0.04; c.far = far * 60 + 60;
    c.updateProjectionMatrix();
    c.projectionMatrix.elements[9] -= v.raise; c.projectionMatrix.elements[8] += v.aside;
    c.projectionMatrixInverse.copy(c.projectionMatrix).invert();
    if (s) {
      // A point on the lens: the camera steps aside and still looks so that what is at `focus` stays put.
      const right = V().setFromMatrixColumn(c.matrixWorld.compose(c.position, c.quaternion, V(1, 1, 1)), 0), up = V().setFromMatrixColumn(c.matrixWorld, 1);
      const a = s.lens[0] * Math.PI * 2, r = Math.sqrt(s.lens[1]) * v.lens * far;
      const [dx, dy] = [Math.cos(a) * r, Math.sin(a) * r];
      c.position.addScaledVector(right, dx).addScaledVector(up, dy);
      const e = c.projectionMatrix.elements, [w, h] = [this.one.width, this.one.height];
      const f = far * v.focus;
      e[8] += -dx / f * e[0] + (s.pixel[0] - 0.5) * 2 / w;
      e[9] += -dy / f * e[5] + (s.pixel[1] - 0.5) * 2 / h;
      c.projectionMatrixInverse.copy(c.projectionMatrix).invert();
    }
    const span = far * v.span;
    const lay = (light, d, size) => {
      light.target.position.copy(v.at);
      light.position.copy(v.at).addScaledVector(d, span * 4);
      light.target.updateMatrixWorld();
      const cam = light.shadow.camera;
      Object.assign(cam, { left: -span, right: span, top: span, bottom: -span, near: span * 0.5, far: span * 8 });
      cam.updateProjectionMatrix();
      light.shadow.bias = -0.0006;
      light.shadow.normalBias = span / size * 1.6;
    };
    const k = v.sun.clone();
    if (s) k.add(V(s.key[0] - 0.5, s.key[1] - 0.5, s.key[2] - 0.5).multiplyScalar(v.softness)).normalize();
    lay(this.key, k, 2048);
    this.key.color.copy(v.sunColour); this.key.intensity = v.sunPower;
    if (s) {
      const a = s.dome[0] * Math.PI * 2, z = Math.sqrt(1 - s.dome[1] * 0.96), r = Math.sqrt(1 - z * z);
      lay(this.dome, V(Math.cos(a) * r, z, Math.sin(a) * r), 1024);
      this.dome.color.copy(v.skyColour); this.dome.intensity = v.sky;
    } else { this.hemi.color.copy(v.skyColour); this.hemi.intensity = v.sky * 0.85; }
    this.scene.background.copy(v.back);
    this.scene.fog.color.copy(v.back);
    this.scene.fog.near = v.fog[0]; this.scene.fog.far = v.fog[1];
    this.gl.toneMappingExposure = v.exposure;
    if (this.shine !== v.shine) { this.shine = v.shine; this.scene.traverse(o => { for (const m of Array.isArray(o.material) ? o.material : [o.material]) if (m?.isMeshStandardMaterial) m.envMapIntensity = v.shine; }); }
  }

  live(v) { this.aim(v, null); this.gl.render(this.scene, this.camera); }

  /** `at(time)` sets the world and gives the view. `open` is how long the shutter stays open, in seconds. */
  many(at, time, open, samples) {
    const gl = this.gl;
    gl.setRenderTarget(this.sum); gl.setClearColor(0x000000, 0); gl.clear();
    let v;
    for (let k = 0; k < samples; k++) {
      const i = k + 1;
      v = at(time + ((k + 0.5) / samples - 0.5) * open);
      const s = { pixel: [halton(i, 2), halton(i, 3)], lens: [halton(i, 5), halton(i, 7)], key: [halton(i, 11), halton(i, 13), halton(i, 17)], dome: [halton(i, 2), halton(i, 3)] };
      this.aim(v, s);
      gl.setRenderTarget(this.one);
      gl.render(this.scene, this.camera);
      this.add.uniforms.t.value = this.one.texture;
      this.add.uniforms.k.value = 1 / samples;
      this.pass(this.add, this.sum, false);
    }
    this.bright.uniforms.t.value = this.sum.texture;
    let from = null;
    this.blur.forEach(([a, b], k) => {
      if (k === 0) this.pass(this.bright, a); else { this.soft.uniforms.t.value = from.texture; this.soft.uniforms.d.value.set(0, 0); this.pass(this.soft, a); }
      for (let n = 0; n < 2; n++) {
        this.soft.uniforms.t.value = a.texture; this.soft.uniforms.d.value.set(1 / a.width, 0); this.pass(this.soft, b);
        this.soft.uniforms.t.value = b.texture; this.soft.uniforms.d.value.set(0, 1 / a.height); this.pass(this.soft, a);
      }
      from = a;
      this.last.uniforms[`b${k}`].value = a.texture;
    });
    this.last.uniforms.seed.value = (time * 60) % 97;
    this.pass(this.last, null);
    return v;
  }
}
