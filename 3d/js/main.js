import * as T from "../vendor/three.min.js";
import { MagicTowerEngine } from "../../js/engine.js";
import { Engraving } from "./engraving.js";
import { Game } from "./game.js";
import { Hud } from "./hud.js";
import { Light } from "./light.js";
import { clamp } from "./rig.js";
import { Sound } from "./sound.js";
import { say, speak, language } from "./text.js";
import { World } from "./world.js";

const $ = (id) => document.getElementById(id), page = document.body;
const touch = matchMedia("(pointer: coarse)").matches, sound = new Sound();
speak(language());

/** The words are there at once; the pictures come when they have been loaded. */
let game = null, hud = null;
const words = () => (hud ? hud.words(touch) : Hud.prototype.words.call({ shown: {} }, touch));
words();

const renderer = (() => {
  try {
    const r = new T.WebGLRenderer({ canvas: $("stage"), antialias: false, powerPreference: "high-performance" });
    r.outputColorSpace = T.LinearSRGBColorSpace;
    return r;
  } catch { return null; }
})();
const fail = (what) => { $("enter").hidden = true; $("anew").hidden = true; $("trouble").hidden = false; $("trouble").textContent = say()[what]; };

async function load() {
  const engraving = new Engraving(renderer), light = new Light(renderer, engraving.uniforms), loader = new T.GLTFLoader().setMeshoptDecoder(T.MeshoptDecoder);
  const names = ["kit", "skull", "hero", "slime", "bat", "skeleton", "zombie", "oldman", "merchant"], files = {};
  let there = 0;
  const step = () => $("enter").style.setProperty("--there", `${(100 * ++there) / (names.length + 2)}%`);
  const [data] = await Promise.all([
    fetch(new URL("../../data/game_data.json", import.meta.url)).then((r) => { if (!r.ok) throw new Error(r.status); return r.json(); }).then((d) => { step(); return d; }),
    ...names.map((n) => loader.loadAsync(new URL(`../models/${n}.glb`, import.meta.url).href).then((f) => { files[n] = f; step(); })),
    document.fonts?.ready.then(step),
  ]);
  const kit = new Map();
  for (const n of ["kit", "skull"]) files[n].scene.traverse((o) => o.isMesh && kit.set(o.name, o.geometry));
  kit.materials = { ground: engraving.material({ GROUND: "" }), stone: engraving.material(), tall: engraving.material({ TALL: "" }), sinks: engraving.material({ SINKS: "" }) };
  const engine = new MagicTowerEngine(data), world = new World(kit, files, engraving, light, engine), camera = new T.PerspectiveCamera(20, 1, 4, 60);
  hud = new Hud(kit, engraving);
  engraving.panelScene = hud.scene;
  engraving.panelCamera = hud.camera;
  game = new Game({ engine, world, hud, sound, engraving, light, camera });
  game.hints = !touch;
  game.load();
  return { engraving, light, world, camera };
}

// ---------------------------------------------------------------- the hand on the mouse, the keys or the glass

const KEYS = { ArrowUp: "up", KeyW: "up", Numpad8: "up", ArrowDown: "down", KeyS: "down", Numpad2: "down", ArrowLeft: "left", KeyA: "left", Numpad4: "left", ArrowRight: "right", KeyD: "right", Numpad6: "right" };
const fingers = new Map();
let pinch = 0, pressed = null;

function listen() {
  const stage = $("stage"), at = (e) => ({ x: e.clientX, y: e.clientY });
  const click = (p, near) => { const to = game.world.pick(p.x, p.y, game.camera, game.width, game.height, near); game.go(to.x, to.y); };
  const spread = () => { const [a, b] = [...fingers.values()]; return Math.hypot(a.x - b.x, a.y - b.y); };
  stage.addEventListener("pointerdown", (e) => {
    sound.start();
    if (hud.goOn) return hud.goOn();
    if (e.pointerType !== "touch") { if (e.button === 0) { game.pointer = at(e); game.dragging = true; click(at(e)); stage.setPointerCapture(e.pointerId); } return; }
    fingers.set(e.pointerId, at(e));
    pressed = fingers.size === 1 ? { ...at(e), time: performance.now() } : null;
    game.pointer = pressed && at(e);
    if (fingers.size === 2) pinch = spread() / game.zoom;
  });
  stage.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "touch") { game.pointer = at(e); return; }
    if (!fingers.has(e.pointerId)) return;
    fingers.set(e.pointerId, at(e));
    if (fingers.size === 2) game.zoom = Math.min(Math.max(spread() / pinch, 0.4), 2.2);
    else if (pressed) game.pointer = at(e);
  });
  const up = (e) => {
    game.dragging = false;
    if (e.pointerType !== "touch") return;
    const p = pressed;
    fingers.delete(e.pointerId);
    pressed = null;
    game.pointer = null;
    // a long press only looks
    if (p && e.type === "pointerup" && performance.now() - p.time < 450 && Math.hypot(e.clientX - p.x, e.clientY - p.y) < 16) click(p, 22);  // a finger is not that exact
  };
  stage.addEventListener("pointerup", up);
  stage.addEventListener("pointercancel", up);
  stage.addEventListener("pointerleave", (e) => { if (e.pointerType !== "touch") game.pointer = null; });
  stage.addEventListener("contextmenu", (e) => e.preventDefault());
  addEventListener("wheel", (e) => { if (game.mode !== "play") return; e.preventDefault(); game.overview = false; game.zoom = Math.min(Math.max(game.zoom * Math.exp(-Math.sign(e.deltaY) * Math.min(Math.abs(e.deltaY), 60) * 0.0022), 0.4), 2.2); }, { passive: false });

  const map = () => { game.overview = !game.overview; $("b-map").classList.toggle("on", game.overview); };
  const again = (on) => { if (game.mode === "play" && !game.busy) $("sure").hidden = !on; };
  const mute = () => { sound.start(); $("b-sound").classList.toggle("off", !sound.toggle()); };
  addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    sound.start();
    if (e.code === "Tab" && game.mode === "play") { e.preventDefault(); if (!e.repeat) map(); return; }
    if (hud.goOn) { if (["Enter", "Space", "Escape"].includes(e.code) || KEYS[e.code]) { e.preventDefault(); if (!e.repeat) hud.goOn(); } return; }
    if (e.code === "Escape") { $("sure").hidden = true; game.overview = false; return; }
    if (game.mode !== "play" || !$("sure").hidden) return;
    if (KEYS[e.code]) { e.preventDefault(); if (!e.repeat) { page.classList.add("keys"); game.press(KEYS[e.code]); } }
    else if (e.code === "KeyZ" || e.code === "Backspace") { e.preventDefault(); game.undo(); }
    else if (e.code === "KeyM" && !e.repeat) mute();
  });
  addEventListener("keyup", (e) => KEYS[e.code] && game.release(KEYS[e.code]));
  addEventListener("blur", () => { game.held = []; game.dragging = false; });
  document.addEventListener("visibilitychange", () => sound.context?.[document.hidden ? "suspend" : "resume"]());

  // the buttons
  const on = (id, f) => $(id).addEventListener("click", (e) => { e.currentTarget.blur(); sound.start(); f(); });
  const change = () => { hud.change(); words(); enterWords(); };
  const enterWords = () => { $("enter-word").textContent = game.saved ? say().resume : say().enter; };
  const begin = () => { page.className = page.className.replace("on-title", "on-play"); game.begin(); };
  on("enter", begin);
  on("anew", () => { game.forget(); begin(); });
  on("t-language", change);
  on("b-language", change);
  on("b-map", map);
  on("b-undo", () => game.undo());
  on("b-sound", mute);
  on("b-again", () => again(true));
  on("b-full", () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.()));
  on("sure-yes", () => { $("sure").hidden = true; game.restart(); });
  on("sure-no", () => { $("sure").hidden = true; });
  on("end-again", () => { page.classList.replace("on-end", "on-play"); game.mode = "play"; game.restart(); });
  $("talk").addEventListener("click", () => hud.goOn?.());
  $("b-sound").classList.toggle("off", !sound.on);
  $("b-full").hidden = touch || !document.documentElement.requestFullscreen;
  game.onend = (how) => { for (const k of ["hp", "atk", "def", "slain", "steps"]) $(`end-${k}`).textContent = how[k]; page.classList.replace("on-play", "on-end"); };
  enterWords();
  $("anew").hidden = !game.saved;
  $("enter").disabled = false;
  page.classList.add("ready");
}

// ---------------------------------------------------------------- every frame

function run({ engraving, light, world, camera }) {
  let ratio = Math.min(devicePixelRatio, 2), last = 0, time = -1, frames = 0;  // time: how long it has been watched. Below 0 it settles.
  const resize = () => {
    const w = innerWidth, h = innerHeight;
    renderer.setPixelRatio(ratio);
    renderer.setSize(w, h, false);
    game.resize(w, h);
  };
  addEventListener("resize", () => { ratio = Math.min(devicePixelRatio, 2); time = -0.5; frames = 0; resize(); });
  resize();
  const frame = (ms) => {
    requestAnimationFrame(frame);
    const real = (ms - last) / 1000, dt = clamp(real, 0, 0.1);
    last = ms;
    game.update(dt, ms / 1000);
    light.update(ms / 1000);
    engraving.panelHeight = game.panel * game.raised;
    engraving.covered = game.raised > 0.998 ? hud.solid : 0;
    engraving.render(world.scene, camera, world.casters);
    window.__frames = (window.__frames ?? 0) + 1;
    // a slow computer gets rougher edges, then coarser lines, instead of a slow game
    if (real > 0 && real < 1 && (time += real) > 0) frames++;
    if (time > 1.4) {
      const each = time / frames, { smooth } = engraving, slow = each > 1 / 48 && (smooth || ratio > 0.61);
      if (slow && smooth) engraving.smooth = false;
      if (slow && (!smooth || each > 1 / 30)) { ratio = Math.max(ratio * clamp(Math.sqrt(1 / 52 / each), 0.6, 0.88), 0.6); resize(); }
      time = slow ? -0.3 : 0;
      frames = 0;
    }
  };
  requestAnimationFrame(frame);
}

if (!renderer) fail("broken");
else load().then((parts) => {
  listen();
  words();
  $("enter-word").textContent = game.saved ? say().resume : say().enter;
  game.open = [0, 4.35, 3.2];
  run(parts);
  window.__game = game;
}).catch((e) => { console.error(e); fail("lost"); });
