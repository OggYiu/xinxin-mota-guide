import * as T from "../vendor/three.min.js";
import { CUT } from "./glsl.js";
import { clamp, mix } from "./rig.js";
import { language, say, speak } from "./text.js";

const $ = (id) => document.getElementById(id);
const ORB_VERTEX = /* glsl */ `varying vec2 vAt; void main() { vAt = position.xy; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
/** A glass globe with something in it that sloshes. It is cut in rings, like the ogre's eyes. */
const ORB_FRAGMENT = /* glsl */ `
varying vec2 vAt;
uniform float uFull;   // how full it is
uniform float uSlosh;  // how much it moves
uniform vec2 uWash;
uniform float uPixel;  // one pixel of the screen, as a share of the globe
${CUT}
void main() {
  float r = length(vAt);
  if (r > 1.0) discard;
  vec3 n = vec3(vAt, sqrt(1.0 - r * r));
  float level = mix(-0.99, 0.97, uFull), swell = (0.022 + 0.10 * uSlosh) * sin(vAt.x * 4.6 + uTime * 2.3) + (0.012 + 0.05 * uSlosh) * sin(vAt.x * 9.0 - uTime * 3.7) + 0.16 * uSlosh * vAt.x * sin(uTime * 9.0);
  float half_ = sqrt(max(1.0 - level * level, 0.0)), top = level + swell;
  float lid = length(vec2(vAt.x / max(half_, 1e-3), (vAt.y - top) / max(0.17 * half_, 1e-3)));  // its surface, seen a little from above
  bool wet = vAt.y < top || lid < 1.0, surface = lid < 1.0;
  float lit = max(dot(n, normalize(vec3(-0.45, 0.60, 0.66))), 0.0), back = max(dot(n, normalize(vec3(0.62, -0.62, 0.35))), 0.0);
  float rim = smoothstep(0.70, 1.0, r);
  float W = wet ? 0.30 + 0.52 * lit * lit + 0.45 * smoothstep(0.55, 0.98, back) : 0.05 + 0.13 * lit + 0.30 * smoothstep(0.75, 1.0, back);
  if (surface) W = 0.62 + 0.20 * vAt.x + 0.10 * sin(vAt.x * 14.0 + uTime * 3.0);
  W *= 1.0 - 0.75 * smoothstep(0.88, 1.0, r);
  // lines like the parallels of a globe that is tipped towards you
  vec3 q = vec3(n.x, 0.88 * n.y - 0.47 * n.z, 0.47 * n.y + 0.88 * n.z);
  vec2 uv = surface ? vec2(vAt.y * 1.8, vAt.x) : vec2(asin(clamp(q.y, -1.0, 1.0)), atan(q.x, q.z) * 0.8);
  if (wet && !surface) uv.x += 0.025 * sin(uv.y * 5.0 + uTime * 1.6);
  float a = uPixel / max(sqrt(1.0 - min(r * r, 0.93)), 0.27);
  float line = engrave(W, uv, surface ? 1.8 * uPixel : a, uPixel, uPeriod * 0.86, 0.25, wet ? 3 : 5);
  float edge = abs(lid - 1.0) * 0.17 * half_;
  line = max(line, clamp((0.013 - edge) / uPixel + 0.5, 0.0, 1.0) * step(0.05, half_) * step(0.004, uFull));
  // a window shows in the glass
  vec2 w = (vAt - vec2(-0.40, 0.47)) * mat2(0.90, -0.43, 0.43, 0.90);
  w.x += 0.55 * w.y * w.y;
  vec2 pane = abs(w) - vec2(0.17, 0.115);
  float glint = clamp(0.5 - max(pane.x, pane.y) / uPixel, 0.0, 1.0) * (1.0 - clamp((0.018 - min(abs(w.x), abs(w.y))) / uPixel + 0.5, 0.0, 1.0));
  line = max(line, glint);
  gl_FragColor = cutInto(line, uWash * (wet ? 1.0 : 0.0) * (1.0 - glint), 0.4);
}
`;

/** The panel at the bottom: stone and two globes that are cut like everything else, and words on top of them. */
export class Hud {
  scene = new T.Scene();
  camera = new T.PerspectiveCamera(20, 1, 1, 100);
  shown = {};
  #orbs = [];
  #labels = new Map();

  constructor(kit, engraving) {
    const stone = engraving.material({ PANEL: "" }, { uFigure: { value: 0.4 } });  // 0.4 is how the print knows the panel
    this.panel = new T.Group();
    this.wall = new T.Mesh(kit.get("panel"), stone);
    this.panel.add(this.wall);
    for (const side of [-1, 1]) {
      const g = new T.Group(), ring = new T.Mesh(kit.get("globe"), stone);
      const orb = new T.Mesh(new T.PlaneGeometry(2, 2), engraving.shader(ORB_VERTEX, ORB_FRAGMENT, {}, { uFull: { value: 0 }, uSlosh: { value: 0 }, uWash: { value: new T.Vector2(...(side < 0 ? [1, 0.12] : [-0.15, -1])) }, uPixel: { value: 0.01 } }));
      orb.scale.setScalar(0.665);
      orb.position.z = 0.08;
      g.add(ring, orb);
      g.position.set(side * 3.92, 0.80, 0.06);
      this.panel.add(g);
      this.#orbs.push({ g, side, u: orb.material.uniforms, full: 0 });
    }
    // more wall for wide windows
    this.more = [-1, 1].map((side) => { const m = new T.Mesh(this.wall.geometry, stone); m.position.x = side * 19.2; this.wall.add(m); return m; });
    this.scene.add(this.panel);
    this.panel.traverse((o) => (o.frustumCulled = false));
  }

  /** Fits everything to the size of the window. Returns the height of the panel in pixels of the page. */
  fit(w, h) {
    const small = w < 600 || (w < 1000 && h > w), unit = small ? Math.min(w / 8.9, 74) : Math.min(w / 13.2, clamp(h / 10.8, 78, 150)), k = this.camera, far = h / 2 / Math.tan(T.MathUtils.degToRad(k.fov / 2)) / unit;
    const half = w / unit / 2, globe = small ? 1.28 : 1, at = small ? half - 0.86 * globe - 0.05 : clamp(half - 3.66, 2.8, 3.92), wide = small ? (at - 0.86 * globe - 0.06) / 3.07 : (at - 0.94) / 2.98, tall = small ? 1.55 : 1;
    this.unit = unit;
    k.aspect = w / h;
    k.near = far - 6;
    k.far = far + 6;
    k.position.set(0, h / 2 / unit, far);
    k.updateProjectionMatrix();
    this.wall.scale.set(wide, tall, 1);
    for (const m of this.more) m.visible = half > 9.5 * wide;
    this.#orbs.forEach((o) => { o.g.position.set(o.side * at, small ? 0.86 * globe + 0.03 : 0.80, 0.06); o.g.scale.setScalar(globe); });
    const s = document.documentElement.style, px = (n) => `${(n * unit).toFixed(1)}px`;
    for (const [name, v] of Object.entries({ unit: 1, globe: 0.665 * globe, "globe-x": at, "globe-y": small ? 0.86 * globe + 0.03 : 0.80, board: 2.98 * wide, "board-low": 0.15 * tall, "board-high": 1.13 * tall, panel: 1.40 * tall, side: at + 1 })) s.setProperty(`--${name}`, px(v));
    document.body.classList.toggle("small", small);
    this.solid = 1.22 * tall * unit;  // below this there is nothing but stone
    this.taken = 1.40 * tall * unit + (small ? 66 : 0);  // on phones two rows of numbers stand above it
    return (this.height = 1.40 * tall * unit);
  }

  /** Lets it slide up from below: 0 is out of sight, 1 is there. */
  raise(k) { this.panel.position.y = -2.2 * (1 - k); this.panel.visible = k > 0; }

  /** What the panel says about him. hp: what the globe shows, which runs after the real number while he is being hit. */
  tell(engine, hp) {
    this.stats = { engine, hp };
    const t = say(), set = (id, v) => { if (this.shown[id] !== v) { this.shown[id] = v; $(id).textContent = v; } };
    set("hp", String(Math.max(Math.round(hp), 0)));
    set("exp", String(engine.exp));
    set("lv", String(engine.lv));
    for (const k of ["atk", "def", "agi", "cri"]) set(k, String(engine[k]));
    set("gold", String(engine.money));
    for (const k of ["yellow", "blue", "red"]) set(`key-${k}`, String(engine.items[`${k}Key`]));
    this.want = [clamp(hp / Math.max(1000, engine.hp)), clamp(engine.exp / 70)];
  }

  /** One of the numbers has just changed. */
  flash(id) {
    const e = $(id)?.closest("[data-stat]");
    if (!e) return;
    e.classList.remove("flash");
    void e.offsetWidth;
    e.classList.add("flash");
  }

  update(dt, scale) {
    this.#orbs.forEach((o, i) => {
      const to = this.want?.[i] ?? 0, before = o.full;
      o.full = mix(o.full, to, 1 - Math.exp(-dt * 5));
      o.u.uFull.value = o.full;
      o.u.uSlosh.value = mix(o.u.uSlosh.value, clamp(Math.abs(o.full - before) / Math.max(dt, 1e-3) * 1.6), 1 - Math.exp(-dt * (Math.abs(to - before) > 0.004 ? 14 : 1.6)));
      o.u.uPixel.value = 1 / (0.665 * this.unit * o.g.scale.x * scale);
    });
  }

  /** The words in the middle: a name and up to two lines. */
  board(name = "", lines = [], kind = "") {
    const key = [name, kind, ...lines].join("|");
    if (key === this.shown.board) return;
    this.shown.board = key;
    $("name").textContent = name;
    $("line1").textContent = lines[0] ?? "";
    $("line2").textContent = lines[1] ?? "";
    $("words").dataset.kind = kind;
  }

  /** A small number or word that stays with something in the tower. */
  label(key, text, kind, x, y, show = true) {
    let l = this.#labels.get(key);
    if (!l) {
      l = document.createElement("span");
      $("labels").append(l);
      this.#labels.set(key, l);
    }
    if (l.textContent !== text) l.textContent = text;
    if (l.className !== kind) l.className = kind;
    l.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) translate(-50%, 0)`;
    l.style.opacity = show ? 1 : 0;
    l.used = true;
  }
  /** Takes away the labels nobody has asked for since the last time. */
  sweep() {
    for (const [k, l] of this.#labels) { if (!l.used) { l.remove(); this.#labels.delete(k); } l.used = false; }
  }

  /** A number that jumps up from a blow and fades. */
  pop(text, kind, x, y) {
    const e = document.createElement("b");
    e.textContent = text;
    e.className = kind;
    e.style.left = `${x}px`;
    e.style.top = `${y}px`;
    e.style.setProperty("--drift", `${(Math.random() - 0.5) * 46}px`);
    $("pops").append(e);
    e.addEventListener("animationend", () => e.remove());
  }

  /** Somebody speaks. The promise is kept when the player has read it. */
  talk([who, words]) {
    const box = $("talk"), p = $("talk-words");
    $("talk-who").textContent = who;
    p.textContent = "";
    box.hidden = false;
    let n = 0;
    clearInterval(this.typing);
    this.typing = setInterval(() => { n += language() === "zh" ? 1 : 2; p.textContent = words.slice(0, n); if (n >= words.length) clearInterval(this.typing); }, 28);
    return new Promise((done) => {
      this.goOn = () => {
        if (n < words.length) { n = words.length; p.textContent = words; clearInterval(this.typing); return; }
        box.hidden = true;
        this.goOn = null;
        done();
      };
    });
  }

  /** The caption under a new plate. No floor: it goes away. */
  caption(floor) {
    const t = say(), c = $("caption");
    if (!floor) return c.classList.remove("show");
    $("caption-plate").textContent = t.plate[floor] ?? "";
    $("caption-name").textContent = t.floors[floor] ?? "";
    c.classList.remove("show");
    void c.offsetWidth;
    c.classList.add("show");
  }

  /** Puts all fixed words into the language of the moment. */
  words(touch) {
    const t = say();
    for (const e of document.querySelectorAll("[data-t]")) {
      const v = e.dataset.t.split(".").reduce((o, k) => o?.[k], t);
      if (typeof v === "string") e.textContent = v;
    }
    for (const e of document.querySelectorAll("[data-title]")) { const v = e.dataset.title.split(".").reduce((o, k) => o?.[k], t); e.title = v; e.setAttribute("aria-label", v); }
    $("tale").replaceChildren(...t.tale.map((l) => Object.assign(document.createElement("p"), { textContent: l })));
    $("how").replaceChildren(...(touch ? t.howTouch : t.how).map((l) => Object.assign(document.createElement("p"), { textContent: l })));
    document.title = language() === "zh" ? "新新魔塔 3D · 木刻版画" : "The Tower · Xinxin Mota in 3D";
    this.shown.board = null;
  }
  change() { speak(language() === "zh" ? "en" : "zh"); }
}
