import * as T from "../vendor/three.min.js";

const MOST = 40, FIELD = 208, PLAN = 208;

/**
 * The light on a floor, seen from above. For every spot of the plan it adds up how much light gets there and from which side,
 * past the walls that stand in between. The surfaces look it up (LIGHT in glsl.js), so any number of torches costs them nothing.
 */
export class Light {
  /** Every light: where (x, y, z), how strong, how far it reaches, how much it flickers. */
  lights = [];
  #walls = new Uint8Array(13 * 13 * 64);
  #target = new T.WebGLRenderTarget(FIELD, FIELD, { type: T.HalfFloatType, depthBuffer: false });
  #scene = new T.Scene();
  #camera = new T.OrthographicCamera(-0.5, 12.5, 12.5, -0.5, 0, 10);
  #at = new T.InstancedBufferAttribute(new Float32Array(MOST * 4), 4);
  #how = new T.InstancedBufferAttribute(new Float32Array(MOST * 2), 2);

  constructor(renderer, uniforms) {
    this.renderer = renderer;
    this.wallMap = new T.DataTexture(this.#walls, 104, 104, T.RedFormat);
    this.wallMap.magFilter = this.wallMap.minFilter = T.LinearFilter;
    this.plan = new T.DataTexture(new Uint8Array(PLAN * PLAN).fill(255), PLAN, PLAN, T.RedFormat);
    this.plan.magFilter = this.plan.minFilter = T.LinearFilter;
    this.plan.needsUpdate = true;
    uniforms.tField.value = this.#target.texture;
    uniforms.tPlan.value = this.plan;
    const quad = new T.InstancedBufferGeometry();
    quad.setAttribute("position", new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3));
    quad.setIndex([0, 1, 2, 0, 2, 3]);
    quad.setAttribute("at", this.#at);
    quad.setAttribute("how", this.#how);
    this.geometry = quad;
    const mesh = new T.Mesh(quad, new T.ShaderMaterial({
      vertexShader: /* glsl */ `
        attribute vec4 at;
        attribute vec2 how;
        varying vec2 vXZ;
        varying vec4 vAt;
        varying vec2 vHow;
        void main() {
          vAt = at; vHow = how;
          vXZ = at.xz + position.xy * how.x;
          gl_Position = vec4((vXZ + 0.5) / 13.0 * 2.0 - 1.0, 0.0, 1.0);
        }`,
      fragmentShader: /* glsl */ `
        uniform sampler2D tWalls;
        varying vec2 vXZ;
        varying vec4 vAt;
        varying vec2 vHow;
        void main() {
          vec2 way = vAt.xz - vXZ;
          float d = length(way);
          if (d > vHow.x) discard;
          // walls on the way swallow most of it, but it does come over them
          float solid = 0.0, steps = 22.0, len = d / steps;
          for (float i = 0.5; i < steps; i++) {
            float s = i * len;
            if (s < 0.35) continue;
            solid += texture2D(tWalls, (vXZ + way * i / steps + 0.5) / 13.0).r * len;
          }
          float r = d / vHow.x, fade = 1.0 - r * r;
          float w = vAt.w * fade * fade / (1.0 + 0.16 * d * d) * exp(-1.25 * max(solid - 0.05, 0.0));
          vec3 to = normalize(vec3(way.x, vAt.y - 0.35, way.y));
          gl_FragColor = vec4(to * w, w);
        }`,
      uniforms: { tWalls: { value: this.wallMap } },
      depthTest: false, depthWrite: false, transparent: true, blending: T.CustomBlending, blendEquation: T.AddEquation, blendSrc: T.OneFactor, blendDst: T.OneFactor,
    }));
    mesh.frustumCulled = false;
    this.#scene.add(mesh);
  }

  /** solid(x, y): how much a tile keeps light back, 0..1. near(x, z): how open a spot on the ground is, 0..1. */
  setPlan(solid, near) {
    for (let j = 0; j < 104; j++) for (let i = 0; i < 104; i++) this.#walls[j * 104 + i] = 255 * solid(i >> 3, j >> 3);
    this.wallMap.needsUpdate = true;
    if (!near) return;
    const d = this.plan.image.data;
    for (let j = 0; j < PLAN; j++) for (let i = 0; i < PLAN; i++) d[j * PLAN + i] = 255 * near(((i + 0.5) / PLAN) * 13 - 0.5, ((j + 0.5) / PLAN) * 13 - 0.5);
    this.plan.needsUpdate = true;
  }

  update(seconds) {
    const n = Math.min(this.lights.length, MOST);
    for (let i = 0; i < n; i++) {
      const l = this.lights[i], t = seconds * 7 + i * 31.7;
      const waver = 1 + (l.flicker ?? 0) * (0.5 * Math.sin(t) + 0.3 * Math.sin(t * 2.3 + 1) + 0.2 * Math.sin(t * 5.1 + 2));
      this.#at.setXYZW(i, l.x, l.y, l.z, l.power * waver * (l.on ?? 1));
      this.#how.setXY(i, l.reach, 0);
    }
    this.#at.needsUpdate = this.#how.needsUpdate = true;
    this.geometry.instanceCount = n;
    this.renderer.setRenderTarget(this.#target);
    this.renderer.setClearColor(0x000000, 0);
    this.renderer.clear();
    this.renderer.render(this.#scene, this.#camera);
  }
}
