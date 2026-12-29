// A bench to look at figures and pieces on, while they are being made: test.html?show=hero,zombie&scale=300
import * as T from "../vendor/three.min.js";
import { Engraving } from "./engraving.js";
import { Light } from "./light.js";
import { Floor } from "./floor.js";
import { Hero, KINDS } from "./figures.js";

const q = new URLSearchParams(location.search), num = (k, d) => +(q.get(k) ?? d);
const renderer = new T.WebGLRenderer({ canvas: document.querySelector("#stage"), antialias: false });
renderer.outputColorSpace = T.LinearSRGBColorSpace;
renderer.setPixelRatio(devicePixelRatio);
renderer.setSize(innerWidth, innerHeight, false);
const engraving = new Engraving(renderer), light = new Light(renderer, engraving.uniforms), scene = new T.Scene(), camera = new T.PerspectiveCamera(20, innerWidth / innerHeight, 4, 60);
const loader = new T.GLTFLoader().setMeshoptDecoder(T.MeshoptDecoder), load = (n) => loader.loadAsync(new URL(`../models/${n}.glb`, import.meta.url).href);
const kit = new Map();
for (const f of await Promise.all(["kit", "skull"].map(load))) f.scene.traverse((o) => o.isMesh && kit.set(o.name, o.geometry));
kit.materials = { ground: engraving.material({ GROUND: "" }), stone: engraving.material(), tall: engraving.material({ TALL: "" }), sinks: engraving.material({ SINKS: "" }) };
const map = Array.from({ length: 13 }, (_, y) => Array.from({ length: 13 }, (_, x) => (x < 2 || y < 2 || x > 10 || y > 10 ? 3 : 0)));
const floor = new Floor(kit, map, () => 0, 1);
scene.add(floor.group);
light.setPlan((x, y) => floor.solid(x, y), (x, z) => floor.openness(x, z));
const names = (q.get("show") ?? "hero").split(","), figures = new T.Group(), live = [], gap = num("gap", 1.4);
for (const [i, name] of names.entries()) {
  const off = (i - (names.length - 1) / 2) * gap, at = new T.Vector3(6 + off * Math.SQRT1_2, 0, 6 - off * Math.SQRT1_2);
  if (kit.has(name)) {
    const m = new T.Mesh(kit.get(name), kit.materials.stone);
    m.position.copy(at);
    m.rotation.y = T.MathUtils.degToRad(num("turn", 45));
    figures.add(m);
    continue;
  }
  const [file, make] = name === "hero" ? ["hero", (f, e) => new Hero(f, e, kit)] : KINDS[name], figure = make(await load(file), engraving);
  figure.place(at.x, at.z, T.MathUtils.degToRad(num("turn", 45)));
  figure.seed = i;
  figures.add(figure.group);
  live.push(figure);
}
// what they do: act=strike,die,hurt or walk, stopped after `at` seconds
const act = (q.get("act") ?? "").split(","), stop = q.has("at") ? num("at", 0) : null;
live.forEach((f, i) => { f.update(0.016, 0, null); const a = act[i] ?? act[0]; if (a === "strike") { f.blow = num("blow", 0); f.strike(); } else if (a === "die") f.die(); else if (a === "hurt") f.hit(); else if (a === "walk") f.velocity.set(Math.sin(f.yaw), 0, Math.cos(f.yaw)).multiplyScalar(3.4); else if (a) f.act(a, 1.6); });
let clock = 0;
function step(dt) { clock += dt; for (const f of live) { if (f.velocity) { f.group.position.addScaledVector(f.velocity, dt); } f.update(dt, clock, new T.Vector3(6.8, 0, 7.4)); } }
if (stop !== null) for (let k = 0; k < Math.round(stop / 0.01); k++) step(0.01);
scene.add(figures);
light.lights = [{ x: 6 - 0.4, y: 1.3, z: 6 + 0.9, power: num("power", 1.5), reach: 6.2 }, ...floor.lights];
engraving.uniforms.uMode.value = num("mode", 0);
const yaw = T.MathUtils.degToRad(45), pitch = T.MathUtils.degToRad(num("pitch", 40)), far = innerHeight / 2 / Math.tan(T.MathUtils.degToRad(10)) / num("scale", 165), up = num("up", 0.6);
camera.position.set(6 + far * Math.cos(pitch) * Math.sin(yaw), up + far * Math.sin(pitch), 6 + far * Math.cos(pitch) * Math.cos(yaw));
camera.lookAt(6, up, 6);
camera.near = Math.max(far - 12, 0.5);
camera.far = far + 16;
camera.updateProjectionMatrix();
window.__bench = { live, scene, figures, engraving, light, T };
let last = 0;
function frame(ms) {
  if (stop === null) step(Math.min((ms - last) / 1000, 0.05));
  last = ms;
  engraving.uniforms.uTime.value = ms / 1000;
  light.update(ms / 1000);
  engraving.render(scene, camera, [floor.casters, figures]);
  window.__frames = (window.__frames ?? 0) + 1;
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
