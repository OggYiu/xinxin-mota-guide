import * as T from "../vendor/three.min.js";
import { WASH, chance } from "./floor.js";
import { CUT, LIGHT } from "./glsl.js";
import { clamp, ease, mix } from "./rig.js";

const V = (...a) => new T.Vector3(...a);

// ---------------------------------------------------------------- things to pick up

const ITEMS = { yellowKey: ["key", "yellow", 0.86], blueKey: ["key", "blue", 0.86], redKey: ["key", "red", 0.86], redGem: ["gem", "red", 1.12], blueGem: ["gem", "blue", 1.12], redPotion: ["potion", "red", 1.05], bluePotion: ["potion", "blue", 1.05] };

/** A key, a gem or a flask. It hovers a hand's breadth over the ground and sways, so that you notice it. */
export class Item {
  group = new T.Group();
  high = 0.62;
  body = [0, 0.62, 0.20];  // where you can point at it: from which height to which, and half its width
  taken = 0;

  constructor(kit, engraving, id, x, z) {
    const [piece, wash, scale] = ITEMS[id];
    this.uniforms = { uFigure: { value: 0.5 }, uTold: { value: 0 }, uHurt: { value: V() }, uLook: { value: new T.Vector4(0, 1.35, ...WASH[wash]) } };
    this.mesh = new T.Mesh(kit.get(piece), (this.material = engraving.material({}, this.uniforms)));
    this.mesh.frustumCulled = false;
    this.piece = piece;
    this.scale = scale;
    this.seed = chance(x, z, 9) * 6;
    this.group.add(this.mesh);
    this.group.position.set(x, 0, z);
  }

  take() { this.taken = 1e-6; }

  update(dt, t) {
    const s = t + this.seed, up = this.piece === "potion" ? 0.03 : 0.10;
    this.mesh.position.y = up + 0.022 * Math.sin(s * 2.1);
    this.mesh.rotation.y = Math.PI / 4 + 0.42 * Math.sin(s * 0.8);
    this.mesh.scale.setScalar(this.scale);
    if (this.taken) {
      this.taken += dt;
      const k = clamp(this.taken / 0.34);
      this.mesh.position.y += 0.75 * ease(k);
      this.mesh.scale.multiplyScalar(1 - 0.92 * k * k);
      this.gone = k >= 1;
    }
  }

  dispose() { this.material.dispose(); }
}

// ---------------------------------------------------------------- doors

/** Two leaves that swing open, or an iron gate that goes up. */
export class Door {
  group = new T.Group();
  high = 1.15;
  body = [0, 1.15, 0.30];
  swing = 0;

  constructor(kit, engraving, spec) {
    Object.assign(this, spec, { spec });
    this.group.position.set(spec.x, 0, spec.y);
    this.group.rotation.y = (spec.turn * Math.PI) / 2;
    this.uniforms = { uFigure: { value: spec.kind === "gate" ? 0 : 0.5 }, uTold: { value: 0 }, uHurt: { value: V() }, uLook: { value: new T.Vector4(0, 1.6, ...WASH[spec.wash]) } };
    this.material = engraving.material(spec.kind === "gate" ? { UNDER: "1.46" } : {}, this.uniforms);
    this.leaves = (spec.kind === "gate" ? ["gatebars"] : ["leafL", "leafR"]).map((n, i) => {
      const m = new T.Mesh(kit.get(n), this.material);
      m.frustumCulled = false;
      if (spec.kind !== "gate") m.position.x = i ? 0.34 : -0.34;
      this.group.add(m);
      return m;
    });
    this.swing = spec.open;
    this.#set();
  }

  /** way: the side he pushes from, so that they swing away from him. */
  unlock(way = 1) { this.way = way; this.open = this.spec.open = 1; }

  /** Opens or shuts it at once. */
  set(open) { this.open = this.spec.open = this.swing = open; this.#set(); }

  /** Says whether it is moving. */
  update(dt) {
    if (this.swing >= this.open) return false;
    this.swing = Math.min(this.swing + dt / (this.kind === "gate" ? 0.95 : 0.55), 1);
    this.#set();
    return true;
  }

  #set() {
    const k = ease(this.swing);
    this.spec.swing = this.swing;
    if (this.kind === "gate") this.leaves[0].position.y = 1.02 * this.swing ** 1.4;
    else this.leaves.forEach((m, i) => (m.rotation.y = (i ? 1 : -1) * (this.way ?? 1) * 1.72 * k));
  }

  dispose() { this.material.dispose(); }
}

// ---------------------------------------------------------------- fire

const FLAME_VERTEX = /* glsl */ `
attribute vec4 at;    // where, and how big
attribute float own;  // a number of its own
varying vec2 vAt;
varying float vOwn;
varying vec3 vW;
uniform float uWide;
void main() {
  vec3 right = vec3(viewMatrix[0][0], viewMatrix[1][0], viewMatrix[2][0]), up = vec3(0.0, 1.0, 0.0);
  vAt = position.xy;
  vOwn = own;
  vW = at.xyz + at.w * uWide * (right * position.x + up * position.y);
  gl_Position = projectionMatrix * viewMatrix * vec4(vW, 1.0);
}
`;
/** A flame is bare paper with a few cuts of ink at its foot. */
const FLAME_FRAGMENT = /* glsl */ `
varying vec2 vAt;
varying float vOwn;
varying vec3 vW;
${CUT}
void main() {
  float t = uTime * 1.9 + vOwn * 40.0, y = vAt.y * 0.5 + 0.5;
  float sway = (n1(t + y * 1.6, 5) - 0.5) * 0.75 * y * y + (n1(t * 2.7 - y * 3.0, 6) - 0.5) * 0.35 * y;
  float x = vAt.x * 1.0 - sway, tall = 0.80 + 0.20 * n1(t * 1.7, 7), h = y / tall;
  float wide = 0.44 * sqrt(clamp(h * 5.0, 0.0, 1.0)) * pow(clamp(1.0 - h, 0.0, 1.0), 0.72) * (0.92 + 0.16 * n1(t * 2.0 + h * 5.0, 8));
  float d = wide - abs(x), px = max(fwidth(vAt.x), 1e-4);
  if (h > 1.0 || d < -px) discard;
  // strokes of ink run up from the wick along its edges
  float a = x / max(wide, 1e-3), strokes = abs(fract(a * 3.0 + 0.5) - 0.5), dark = smoothstep(0.62, 0.05, h) * smoothstep(0.10, 0.75, abs(a) + 0.30 * n1(h * 14.0 + floor(a * 3.0 + 0.5) * 7.0, 9));
  float W = 1.0 - 0.95 * smoothstep(0.10, 0.10 + 6.0 * px, dark * 0.62 - strokes);
  gl_FragColor = cutInto(W * opened(vW) * smoothstep(-px, px, d), vec2(0.30, 0.62) * (0.35 + 0.65 * smoothstep(0.9, 0.2, h)), 0.5);
}
`;
/** Its glow in the damp air: short white strokes that fly away from it. */
const GLOW_FRAGMENT = /* glsl */ `
varying vec2 vAt;
varying float vOwn;
varying vec3 vW;
uniform float uGlow;
${CUT}
void main() {
  float r = length(vAt);
  if (r > 1.0) discard;
  float ring = 56.0, th = atan(vAt.y, vAt.x) / 6.2831853 * ring, i = floor(th), f = abs(th - i - 0.5);
  float own = rnd(int(i), int(vOwn * 997.0)), beat = 0.92 + 0.16 * n1(uTime * 5.0 + vOwn * 30.0, 4);
  float from = 0.20 + 0.10 * own, to = (0.52 + 0.46 * rnd(int(i), 77 + int(vOwn * 997.0))) * beat;
  float px = max(fwidth(vAt.x), 1e-4), wide = 0.30 * (1.0 - smoothstep(from, to, r)) * smoothstep(from - 0.05, from + 0.05, r), cell = 6.2831853 * r / ring;
  float dash = step(0.22, n1(r * 26.0 + own * 50.0, int(i) + 11));
  float W = clamp((wide - f) * cell / px + 0.5, 0.0, 1.0) * dash * uGlow * min(1.0, wide * cell / px * 1.6);
  gl_FragColor = vec4(0.0, 0.0, 0.0, W * opened(vW));
}
`;

/** All flames of a floor at once. */
export class Fire {
  group = new T.Group();

  constructor(engraving, flames) {
    const quad = () => {
      const g = new T.InstancedBufferGeometry();
      g.setAttribute("position", new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
      g.setIndex([0, 1, 2, 0, 2, 3]);
      return g;
    };
    const make = (list, lift, wide, fragment, uniforms, more) => {
      const g = quad();
      g.setAttribute("at", new T.InstancedBufferAttribute(new Float32Array(list.flatMap((f) => [f.x, f.y + lift * f.size, f.z, f.size])), 4));
      g.setAttribute("own", new T.InstancedBufferAttribute(new Float32Array(list.map((f) => chance(Math.round(f.x * 8), Math.round(f.z * 8), 3))), 1));
      g.instanceCount = list.length;
      const m = new T.Mesh(g, engraving.shader(FLAME_VERTEX, fragment, {}, { uWide: { value: wide }, ...uniforms }, more));
      m.frustumCulled = false;
      m.userData.airy = true;
      this.group.add(m);
      return m;
    };
    if (!flames.length) return;
    make(flames, 0.145, 0.165, FLAME_FRAGMENT, {}, {});
    const glow = make(flames, 0.10, 0.62, GLOW_FRAGMENT, { uGlow: { value: 0.9 } }, { transparent: true, depthWrite: false, blending: T.CustomBlending, blendEquation: T.AddEquation, blendSrc: T.ZeroFactor, blendDst: T.OneFactor, blendEquationAlpha: T.MaxEquation, blendSrcAlpha: T.OneFactor, blendDstAlpha: T.OneFactor });
    glow.renderOrder = 5;
  }

  dispose() { this.group.traverse((o) => o.isMesh && (o.geometry.dispose(), o.material.dispose())); }
}

// ---------------------------------------------------------------- lava

const LAVA_VERTEX = /* glsl */ `
varying vec3 vW;
void main() {
  vec4 world = modelMatrix * instanceMatrix * vec4(position, 1.0);
  vW = world.xyz;
  gl_Position = projectionMatrix * viewMatrix * world;
}
`;
const LAVA_FRAGMENT = /* glsl */ `
varying vec3 vW;
${CUT}
${LIGHT}
vec2 cellAt(vec2 c) { ivec2 i = ivec2(c); return vec2(rnd(i.x * 31 + 7, i.y), rnd(i.y * 17 + 3, i.x + 91)); }
void main() {
  // plates of crust that drift slowly, with fire between them
  vec2 p = vW.xz * 1.55 + vec2(0.05, 0.03) * uTime;
  p += 0.34 * vec2(n2(p * 1.3 + 0.05 * uTime, 21), n2(p * 1.3 - 0.04 * uTime + 9.0, 22)) + 0.08 * vec2(n2(p * 6.0, 23), n2(p * 6.0 + 5.0, 24));
  vec2 g = floor(p), f = p - g, best = vec2(9.0), own = vec2(0.0);
  for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
    vec2 c = vec2(float(i), float(j)), o = cellAt(g + c), q = c + 0.5 + 0.38 * sin(0.22 * uTime + 6.28 * o) - f;
    float d = length(q);
    if (d < best.x) { best.y = best.x; best.x = d; own = o; } else if (d < best.y) best.y = d;
  }
  float gap = best.y - best.x, beat = 0.75 + 0.35 * n2(vW.xz * 0.8 + vec2(0.3 * uTime, 0.0), 25);
  float fire = 1.0 - smoothstep(0.05, 0.20 * beat + 0.06, gap), near = 1.0 - smoothstep(0.10, 0.55, gap);
  float W = mix(0.05 + 0.10 * own.x + 0.26 * near * near, 1.0, fire);
  vec2 uv = vec2(vW.x + vW.z, vW.x - vW.z) * 0.7071;
  uv.x += 0.10 * n2(p * 1.7, 26) + 0.05 * own.y;
  vec2 fuv = vec2(length(vec2(dFdx(uv.x), dFdy(uv.x))), length(vec2(dFdx(uv.y), dFdy(uv.y))));
  W *= opened(vW) * smoothstep(12.0, 10.4, max(vW.x, vW.z));
  gl_FragColor = cutInto(engrave(W, uv, min(fuv.x, 0.05), min(fuv.y, 0.05), uPeriod, 0.5, int(own.x * 97.0)), vec2(0.95, 0.42) * smoothstep(0.02, 0.7, fire + 0.75 * near), 0.0);
}
`;

export function lava(engraving, cells) {
  const g = new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), m = new T.InstancedMesh(g, engraving.shader(LAVA_VERTEX, LAVA_FRAGMENT), cells.length);
  cells.forEach(([x, y], i) => m.setMatrixAt(i, new T.Matrix4().setPosition(x, -0.34, y)));
  m.frustumCulled = false;
  return m;
}

// ---------------------------------------------------------------- what flies about

const MANY = 140;

/** Splinters of bone, drops of slime and blood. They fall, bounce once and shrink away. */
export class Splinters {
  constructor(kit, engraving) {
    const g = kit.get("chip").clone();
    this.look = new T.InstancedBufferAttribute(new Float32Array(MANY * 4), 4);
    g.setAttribute("look", this.look);
    this.mesh = new T.InstancedMesh(g, engraving.material({}, { uFigure: { value: 0.5 } }), MANY);
    this.mesh.frustumCulled = false;
    this.mesh.userData.airy = true;
    this.bits = Array.from({ length: MANY }, () => ({ life: 0, at: V(0, -9, 0), v: V(), size: 0, spin: V(), turn: new T.Euler() }));
    this.next = 0;
    this.update(0);
  }

  burst(at, away, wash, count, { speed = 2.2, size = 0.05, light = 1 } = {}) {
    for (let i = 0; i < count; i++) {
      const b = this.bits[this.next], r = () => Math.random() - 0.5;
      b.at.copy(at).add(V(0.16 * r(), 0.2 * r(), 0.16 * r()));
      b.v.set(away.x * speed * (0.3 + Math.random()) + 1.7 * r(), 1.0 + 2.1 * Math.random(), away.z * speed * (0.3 + Math.random()) + 1.7 * r());
      b.size = size * (0.45 + Math.random());
      b.long = b.life = 0.7 + 0.8 * Math.random();
      b.spin.set(9 * r(), 9 * r(), 9 * r());
      this.look.setXYZW(this.next, Math.random() * 9, light, ...WASH[wash]);
      this.next = (this.next + 1) % MANY;
    }
    this.look.needsUpdate = true;
  }

  update(dt) {
    const m = new T.Matrix4(), q = new T.Quaternion();
    this.bits.forEach((b, i) => {
      if (b.life > 0) {
        b.life -= dt;
        b.v.y -= 9.5 * dt;
        b.at.addScaledVector(b.v, dt);
        if (b.at.y < b.size * 0.4 && b.v.y < 0) { b.at.y = b.size * 0.4; b.v.y *= -0.28; b.v.x *= 0.45; b.v.z *= 0.45; b.spin.multiplyScalar(0.4); }
        b.turn.x += b.spin.x * dt; b.turn.y += b.spin.y * dt; b.turn.z += b.spin.z * dt;
      }
      const s = b.life > 0 ? b.size * Math.min(b.life / (0.35 * b.long), 1) : 0;
      this.mesh.setMatrixAt(i, m.compose(b.at, q.setFromEuler(b.turn), V(s, s, s)));
    });
    this.mesh.instanceMatrix.needsUpdate = true;
  }
}

const STAIN_FRAGMENT = /* glsl */ `
varying vec2 vAt;
varying float vOwn;
varying vec3 vW;
${CUT}
void main() {
  float th = atan(vAt.y, vAt.x), r = length(vAt) * (1.0 + 0.55 * (n1(th * 2.2 + 20.0 + vOwn * 50.0, 3) - 0.5) + 0.30 * (n1(th * 7.0 + 40.0 + vOwn * 90.0, 4) - 0.5));
  float blot = smoothstep(0.62, 0.55, r), drops = smoothstep(0.70, 0.74, n2(vAt * 6.0 + vOwn * 70.0, 5)) * smoothstep(1.0, 0.6, length(vAt));
  gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0 - 0.9 * max(blot, drops));
}
`;
const STAIN_VERTEX = /* glsl */ `
attribute vec4 at;
attribute float own;
varying vec2 vAt;
varying float vOwn;
varying vec3 vW;
void main() {
  vAt = position.xy; vOwn = own;
  vW = at.xyz + at.w * vec3(position.x, 0.0, position.y);
  gl_Position = projectionMatrix * viewMatrix * vec4(vW, 1.0);
}
`;

/** Ink spilled on the floor where something has died. */
export class Stains {
  constructor(engraving, most = 40) {
    const g = new T.InstancedBufferGeometry();
    g.setAttribute("position", new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
    g.setIndex([0, 2, 1, 0, 3, 2]);
    g.setAttribute("at", (this.at = new T.InstancedBufferAttribute(new Float32Array(most * 4), 4)));
    g.setAttribute("own", (this.own = new T.InstancedBufferAttribute(new Float32Array(most), 1)));
    g.instanceCount = 0;
    this.most = most;
    this.mesh = new T.Mesh(g, engraving.shader(STAIN_VERTEX, STAIN_FRAGMENT, {}, {}, { transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -4, polygonOffsetUnits: -8, blending: T.CustomBlending, blendEquation: T.AddEquation, blendSrc: T.ZeroFactor, blendDst: T.OneFactor, blendSrcAlpha: T.ZeroFactor, blendDstAlpha: T.SrcAlphaFactor }));
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = 3;
    this.mesh.userData.airy = true;
  }
  add(x, z, size) {
    const g = this.mesh.geometry, i = g.instanceCount % this.most;
    this.at.setXYZW(i, x, 0.012, z, size);
    this.own.setX(i, Math.random());
    this.at.needsUpdate = this.own.needsUpdate = true;
    g.instanceCount = Math.min(g.instanceCount + 1, this.most);
  }
  dispose() { this.mesh.geometry.dispose(); this.mesh.material.dispose(); }
}

/** Where the pointer is: a thin square on the ground. */
export class Mark {
  constructor(engraving) {
    this.uniforms = { uShow: { value: 0 }, uWash: { value: new T.Vector2() } };
    this.mesh = new T.Mesh(new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), engraving.shader(/* glsl */ `varying vec2 vAt; void main() { vAt = position.xz * 2.0; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`, /* glsl */ `
      varying vec2 vAt;
      uniform float uShow, uTime;
      void main() {
        vec2 a = abs(vAt);
        float e = max(a.x, a.y), px = max(fwidth(e), 1e-4), corner = step(0.42, min(a.x, a.y)), line = clamp((0.045 - abs(e - 0.90)) / px + 0.5, 0.0, 1.0);
        float W = line * corner * uShow;
        if (W < 0.02) discard;
        gl_FragColor = vec4(0.5, 0.5, 0.0, W);
      }`, {}, this.uniforms, { transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -6, polygonOffsetUnits: -12, blending: T.CustomBlending, blendEquation: T.AddEquation, blendSrc: T.ZeroFactor, blendDst: T.OneFactor, blendEquationAlpha: T.MaxEquation, blendSrcAlpha: T.OneFactor, blendDstAlpha: T.OneFactor }));
    this.mesh.position.y = 0.02;
    this.mesh.renderOrder = 4;
    this.mesh.userData.airy = true;
    this.mesh.frustumCulled = false;
  }
  show(x, z, on) { this.mesh.position.set(x, 0.02, z); this.uniforms.uShow.value = mix(this.uniforms.uShow.value, on, 0.35); }
}
