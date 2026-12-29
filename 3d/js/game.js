import * as T from "../vendor/three.min.js";
import { WASH } from "./floor.js";
import { clamp, ease, mix } from "./rig.js";
import { say } from "./text.js";
import { key } from "./world.js";

const V = (...a) => new T.Vector3(...a);
const DIRS = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] };
const SPEED = 3.5;           // tiles a second
const LAST = "main1";        // the test level ends where this floor's stairs go up
const SAVE = "tower-3d";
/** When a creature's blow lands, what a hit on it sounds like, how it dies, and what flies off it. */
const FIGHT = {
  greenSlime: { lands: 0.32, hit: "squish", dies: "splat", bits: ["green", 1.1] }, redSlime: { lands: 0.32, hit: "squish", dies: "splat", bits: ["red", 0.95] },
  bat: { lands: 0.30, hit: "squish", dies: "bat", attack: "bat", bits: ["red", 0.7] }, skeleton: { lands: 0.33, hit: "crack", dies: "bones", bits: ["none", 1.3] },
  zombie: { lands: 0.36, hit: "squish", dies: "fall", attack: "groan", bits: ["red", 0.6] },
};
/** Splits a number into n parts that are not quite equal. */
function share(total, n) {
  const parts = Array.from({ length: n }, () => 0.8 + 0.4 * Math.random()), sum = parts.reduce((a, b) => a + b, 0), out = parts.map((p) => Math.max(Math.round((total * p) / sum), 1));
  out[n - 1] += total - out.reduce((a, b) => a + b, 0);
  return out;
}

/**
 * The game. All rules are those of the 2D version: js/engine.js decides at once what a step does, and what you see here is played
 * afterwards. Steps are taken one at a time, while he walks.
 */
export class Game {
  mode = "title";
  busy = false;
  path = [];
  held = [];
  /** How much of the plate has been cut, seen from where he stood: [now, where it is going, how fast]. */
  open = [0, 0, 1];
  fade = [1, 1, 3];
  veil = 0;
  shake = 0;
  zoom = 1;
  overview = false;
  #timers = [];
  #events = [];

  constructor(parts) {
    Object.assign(this, parts);
    this.engine.onEvent = (e) => this.#events.push(e);
    this.camera.up.set(0, 1, 0);
    this.from = V(6.0, 0, 9.2);  // where the plate is being cut from
    this.eye = V();
  }

  // ---------------------------------------------------------------- beginning, saving

  /** Looks for a game that was saved. The title page shows the gate of the tower all the same. */
  load() {
    let route = null;
    try { route = JSON.parse(localStorage.getItem(SAVE)); } catch { /* nothing to take up */ }
    this.engine.reset();
    this.saved = Array.isArray(route) && route.length > 0 && route.every((d) => d in DIRS && this.engine.step(d)) ? route : null;
    this.engine.reset();
    this.#place();
  }
  forget() {
    this.saved = null;
    try { localStorage.removeItem(SAVE); } catch { /* private window */ }
  }
  #save() {
    try { localStorage.setItem(SAVE, JSON.stringify(this.engine.route.filter((d) => d in DIRS))); } catch { /* private window */ }
  }

  /** Shows the state of the rules at once. */
  #place() {
    const { engine, world } = this;
    this.#events.length = 0;
    this.leg = null;
    this.path = [];
    world.show(engine.floor);
    world.hero.place(...world.spot(engine.x, engine.y).toArray().filter((_, i) => i !== 1), this.#yaw(engine.dir));
    world.hero.group.position.y = 0;
    world.hero.velocity.set(0, 0, 0);
    this.look ??= V(6.05, 0, 9.0);
    this.hp = engine.hp;
    this.#refresh();
  }

  restart() {
    this.engine.reset();
    this.forget();
    this.message = null;
    this.#place();
    this.#cut();
  }

  /** From the title page into the tower. */
  begin() {
    this.mode = "play";
    if (this.saved) {  // the same steps lead to the same place
      this.saved.forEach((d) => this.engine.step(d));
      this.saved = null;
      this.#place();
      return this.#cut();
    }
    this.open = [this.open[0], 17, 5.5];
    this.hud.caption(this.engine.floor);
  }

  /** The plate is cut anew, from where he stands. */
  #cut() {
    this.from.copy(this.world.hero.group.position);
    this.open = [0, 17, 6.5];
    this.fade = [1, 1, 4];
    this.side = 0;
    this.look = this.scale = null;  // the camera is there at once
    this.hud.caption(this.engine.floor);
  }

  undo() {
    if (this.busy || this.mode !== "play") return;
    const floor = this.engine.floor, back = this.engine.undo();
    if (!back) return this.#tell(say().nothing);
    this.#place();
    this.#save();
    if (this.engine.floor !== floor) this.#cut();
    this.#tell(say().undone);
  }

  // ---------------------------------------------------------------- what the player wants

  /** Goes to a tile, and does there what there is to do. */
  go(x, y) {
    if (this.mode !== "play") return;
    this.goal = { x, y };
    this.keys = false;
    this.hurry = this.busy;
    const { engine } = this, floor = this.world.floor;
    if (x === engine.x && y === engine.y) {
      const s = floor.spots.get(key(x, y));
      if (s && !this.busy && !this.leg) { const out = Object.keys(DIRS).find((d) => DIRS[d][0] === s.dx && DIRS[d][1] === s.dy), back = { up: "down", down: "up", left: "right", right: "left" }[out]; this.path = [out, back]; }
      return;
    }
    if (floor.isWall(x, y) || floor.at(x, y) === 5) return;
    const way = engine.findFloorPath(x, y, false);
    if (!way) { this.path = []; return this.#tell(say().nowhere); }
    this.path = way.map((s) => s.dir);
    this.refused = null;
  }
  press(dir) {
    if (!this.held.includes(dir)) this.held.push(dir);
    if (!this.busy) this.tapped = dir;  // even the shortest tap is one step
    this.path = [];
    this.refused = null;
    this.keys = true;
  }
  release(dir) { this.held = this.held.filter((d) => d !== dir); if (this.refused === dir) this.refused = null; }

  // ---------------------------------------------------------------- step by step

  wait(seconds) { return new Promise((done) => this.#timers.push({ left: seconds, done })); }
  #yaw(dir) { const [dx, dy] = DIRS[dir]; return Math.atan2(dx, dy); }

  /** He goes along these points. The promise is kept when he is there. */
  #along(points, speed = 1) { return new Promise((done) => (this.leg = { points, speed, done })); }
  /** While this goes on he takes no steps. */
  #play(doing) {
    this.busy = true;
    doing.catch((e) => console.error(e)).finally(() => { this.busy = false; });
    return true;
  }

  /** Takes the next step, if there is one to take. */
  #next() {
    const dir = this.path.shift() ?? this.held.at(-1) ?? this.tapped;
    this.tapped = null;
    if (!dir || dir === this.refused) return false;
    const { engine, world } = this, [dx, dy] = DIRS[dir], x = engine.x + dx, y = engine.y + dy, k = key(x, y), thing = world.things.get(k);
    this.turn = this.#yaw(dir);
    if (thing?.kind === "stairs" && this.engine.floor === LAST && thing.id === "upFloor") { this.#finish(thing); return true; }
    const before = this.engine.floor, foe = thing?.kind === "foe" ? engine.data.enemies[thing.id] : null, cost = foe ? engine.enemyDamage(thing.id) : 0, intro = engine.main0IntroDone;
    this.#events.length = 0;
    if (!engine.step(dir)) {
      this.path = [];
      this.refused = dir;
      if (foe) this.#tell(cost === null ? say().never : say().weak);
      else if (thing?.kind === "door") this.#tell(say().lacks[thing.id]);
      return false;
    }
    this.#save();
    this.refused = null;
    if (foe) return this.#play(this.#battle(thing, foe, cost, [dx, dy]));
    if (thing?.kind === "item") return this.#play(this.#take(thing));
    if (thing?.kind === "door") return this.#play(this.#open(thing, [dx, dy]));
    if (thing?.kind === "person") { this.refused = dir; return this.#play(this.#talk(thing)); }  // once is enough, even if the key is still down
    if (engine.floor !== before) return this.#play(this.#climb(thing));
    this.leg = { points: [world.spot(x, y)], speed: 1, done: () => { if (!intro && engine.main0IntroDone) this.#play(this.#speak("main0:6,10")); } };
    return true;
  }

  #walk(dt) {
    const { hero } = this.world, p = hero.group.position, was = p.clone();
    let left = dt * SPEED;
    for (let i = 0; left > 1e-6 && i < 8; i++) {
      if (!this.leg && (this.busy || this.mode !== "play" || !this.#next() || !this.leg)) break;
      const { points, speed, done } = this.leg, to = points[0], far = Math.hypot(to.x - p.x, to.z - p.z), can = left * speed;
      if (far > 1e-4) this.turn = Math.atan2(to.x - p.x, to.z - p.z);
      if (far > can) { p.lerp(to, can / far); break; }
      p.copy(to);
      left -= far / speed;
      points.shift();
      if (!points.length) { this.leg = null; done(); if (this.busy) break; }
    }
    const v = hero.velocity;
    if (dt > 0) v.set((p.x - was.x) / dt, 0, (p.z - was.z) / dt);
    if (this.turn !== undefined) { const d = this.turn - hero.yaw; hero.yaw += Math.atan2(Math.sin(d), Math.cos(d)) * (1 - Math.exp(-dt * 16)); }
    // a sound for every foot that comes down
    const beat = Math.floor(hero.feet.phase * 2);
    if (v.length() > 0.5 && beat !== this.beat) this.sound.play("step", { loud: 0.55, vary: 0.16 });
    this.beat = beat;
  }

  async #battle(thing, foe, cost, [dx, dy]) {
    const { world, hud, sound } = this, { hero } = world, view = thing.view, how = FIGHT[thing.id], away = V(dx, 0, dy), chest = () => view.group.position.clone().setY(0.5 * view.high);
    const rounds = cost === 0 ? 1 : cost < 60 ? 2 : cost < 200 ? 3 : 4, mine = share(foe.hp, rounds), theirs = cost ? share(cost, rounds - 1) : [];
    thing.fighting = true;
    this.foe = { id: thing.id, hp: foe.hp, left: foe.hp };
    await this.wait(0.07);
    for (let i = 0; i < rounds; i++) {
      hero.strike();
      await this.wait(0.27);
      view.hit();
      this.foe.left -= mine[i];
      sound.play(i % 2 ? how.hit : "sword", { loud: 0.9 });
      if (i % 2 === 0) sound.play(how.hit, { loud: 0.7, wait: 0.02 });
      world.splinters.burst(chest(), away, how.bits[0], 9, { light: how.bits[1], size: 0.05 });
      this.#pop(view, mine[i], "foe");
      this.shake = 0.5;
      if (i === rounds - 1) break;
      await this.wait(0.17);
      view.strike();
      if (how.attack) sound.play(how.attack, { loud: 0.7 });
      await this.wait(how.lands);
      hero.hit();
      sound.play("hurt", { loud: 0.8 });
      this.hp -= theirs[i];
      this.veil = Math.min(0.35 + theirs[i] / 250, 0.85);
      this.shake = 1;
      this.#pop(hero, theirs[i], "me");
      await this.wait(0.21);
    }
    view.die();
    this.foe = null;
    if (how.dies !== "bat") sound.play(how.dies); else sound.play("bat", { pitch: 0.72, loud: 0.8 });
    world.splinters.burst(chest(), away, how.bits[0], 26, { light: how.bits[1], size: 0.065, speed: 2.8 });
    world.stains.add(thing.x + 0.12 * dx, thing.y + 0.12 * dy, thing.id === "skeleton" ? 0.25 : 0.52);
    world.fell(thing);
    this.#refresh();
    for (const k of ["gold", "exp"]) hud.flash(k);
    this.#tell(say().won(say().enemies[thing.id], cost), say().pays(foe.money ?? 0, foe.exp ?? 0));
    await this.wait(0.30);
  }

  async #take(thing) {
    const { world, hud, sound, engine } = this, { id } = thing, t = say(), gives = t.gives[id], n = engine.data.values[id], colour = id.replace(/Key|Gem|Potion/, "");
    world.hero.act("stoop", 0.40);
    await this.wait(0.15);
    world.took(thing);
    sound.play(/Key/.test(id) ? "key" : /Gem/.test(id) ? "gem" : "potion", { vary: 0.02 });
    const old = this.shown;
    this.#refresh();
    if (/Key/.test(id)) hud.flash(`key-${colour}`);
    if (id === "redGem") { hud.flash("atk"); this.#pop(world.hero, `${t.atk} +${this.shown.atk - old.atk}`, "gain"); }
    if (id === "blueGem") { hud.flash("def"); this.#pop(world.hero, `${t.def} +${this.shown.def - old.def}`, "gain"); }
    if (/Potion/.test(id)) { hud.flash("hp"); this.#pop(world.hero, `+${n}`, "gain"); }
    this.#tell(t.got(t.items[id], typeof gives === "function" ? gives(n) : gives));
    await this.wait(0.25);
  }

  async #open(thing, [dx, dy]) {
    const { world, sound } = this, gate = thing.id === "gate";
    world.hero.act("push", 0.46);
    sound.play(gate ? "gate" : "door", { vary: 0.03 });
    await this.wait(0.16);
    thing.view.unlock(thing.view.turn ? dx : dy);
    world.opened(thing);
    this.#refresh();
    if (!gate) this.hud.flash(`key-${thing.id}`);
    this.#tell(say().opened(say().doors[thing.id]));
    await this.wait(gate ? 0.72 : 0.36);
  }

  async #talk(thing) {
    thing.fighting = thing.view.talking = true;  // it turns to him
    await this.#speak(`${this.engine.floor}:${thing.x},${thing.y}`);
    thing.fighting = thing.view.talking = false;
  }
  async #speak(what) {
    const words = say().says[what];
    if (words) await this.hud.talk(words);
  }

  /** Up or down the stairs, to where the rules already are. */
  async #climb(thing) {
    const { world, sound, engine } = this, up = thing.id === "upFloor";
    const run = (s, from, to) => [from, to].map((k) => V(thing.x + (0.5 - k) * s.dx, s.up ? 0.93 * clamp(k) : -0.75 * clamp(k), thing.y + (0.5 - k) * s.dy));
    sound.play("stairs", { loud: 0.9, vary: 0.02 });
    this.path = [];
    const legs = this.#along(run(world.floor.spots.get(key(thing.x, thing.y)), 0.02, up ? 1.35 : 0.95), 0.62);
    this.wait(0.46).then(() => { this.fade = [this.fade[0], 0, 3]; });
    await legs;
    await this.wait(0.12);
    world.show(engine.floor);
    // and out again on the other side
    const s = world.floor.spots.get(key(engine.x, engine.y)), at = world.spot(engine.x, engine.y);
    if (s) {
      const start = run(s, s.up ? 0.75 : 0.85, 0)[0].add(V(engine.x - thing.x, 0, engine.y - thing.y));
      world.hero.place(start.x, start.z, Math.atan2(s.dx, s.dy));
      world.hero.group.position.y = start.y;
    } else world.hero.place(at.x, at.z);
    this.turn = world.hero.yaw;
    this.#refresh();
    this.message = null;
    this.#cut();
    this.from.copy(at);
    await this.#along([at], 0.55);
  }

  /** The stairs to the second floor: the test level ends here, with a last small picture of him in front of the open door. */
  #finish(thing) {
    this.busy = true;
    this.mode = "end";
    const s = this.world.floor.spots.get(key(thing.x, thing.y));
    this.sound.play("stairs", { loud: 0.9 });
    this.from.set(thing.x + 0.15 * s.dx, 0, thing.y + 0.15 * s.dy);
    this.open = [Math.min(this.open[0], 15), 3.3, 5];
    this.hud.caption(null);
    this.#along([0.02, 0.84].map((k) => V(thing.x + (0.5 - k) * s.dx, 0.93 * clamp(k), thing.y + (0.5 - k) * s.dy)), 0.55).then(() => {
      this.busy = false;
      this.onend?.(this.tally());
    });
  }

  /** How he did. */
  tally() {
    const { engine } = this;
    let slain = 0;
    for (const id of engine.visited) engine.data.floors[id].map.forEach((row, y) => row.forEach((n, x) => { if (engine.getBlockInfo(n).cls === "enemys" && engine.getBlock(id, x, y) === 0) slain++; }));
    return { hp: engine.hp, atk: engine.atk, def: engine.def, slain, steps: engine.steps, gold: engine.money };
  }

  // ---------------------------------------------------------------- what the page says

  /** Looks at the rules again: his numbers, and what every fight would cost him now. */
  #refresh() {
    const e = this.engine;
    this.shown = { hp: e.hp, exp: e.exp, lv: e.lv, atk: e.atk, def: e.def, agi: e.agi, cri: e.cri, money: e.money, items: { ...e.items } };
    this.costs = new Map();
    for (const t of this.world.things.values()) if (t.kind === "foe" && !this.costs.has(t.id)) this.costs.set(t.id, e.enemyDamage(t.id));
  }

  #tell(...lines) { this.message = { lines, until: this.time + 4 }; }

  #at(p) {
    const q = p.clone().project(this.camera);
    return [(q.x * 0.5 + 0.5) * this.width, (0.5 - q.y * 0.5) * this.height];
  }
  #pop(view, text, kind) {
    const p = view.group.position, [x, y] = this.#at(V(p.x, view.high + 0.05, p.z));
    this.hud.pop(typeof text === "number" ? `−${text}` : text, kind, x, y);
  }

  /** The words on the panel: what the pointer is on, else what has just happened, else where he is. */
  #board() {
    const t = say(), { engine, hud } = this, on = this.pointed?.thing, fresh = this.message && this.time < this.message.until;
    if (this.foe) return hud.board(t.enemies[this.foe.id], [`${t.hp} ${this.foe.left} / ${this.foe.hp}`], "foe");
    const about = on ?? (!fresh ? this.ahead : null);
    if (!about || this.busy) return fresh ? hud.board("", this.message.lines, "news") : hud.board(t.floors[engine.floor], [t.goal[engine.floor] ?? ""], "place");
    const { kind, id } = about;
    if (kind === "foe") {
      const e = engine.data.enemies[id], n = this.costs.get(id);
      return hud.board(t.enemies[id], [t.foe(e), n === null ? t.never : n >= engine.hp ? t.deadly(n) : `${t.costs(n)}　${t.pays(e.money ?? 0, e.exp ?? 0)}`], n === null || n >= engine.hp ? "deadly" : "foe");
    }
    if (kind === "item") { const g = t.gives[id]; return hud.board(t.items[id], [typeof g === "function" ? g(engine.data.values[id]) : g], "item"); }
    if (kind === "door") return hud.board(t.doors[id], [t.needs[id]], "door");
    if (kind === "person") return hud.board(t.npcs[id], [t.talk], "person");
    const up = id === "upFloor", to = up ? { main0: "main1", main1: "main2" }[engine.floor] : { main1: "main0" }[engine.floor];
    return hud.board(up ? t.upTo(t.floors[to]) : t.downTo(t.floors[to]), [], "stairs");
  }

  /** Small numbers under the creatures: what it costs to beat them. */
  #labels() {
    const { hud, world, engine } = this, here = this.mode === "play" && this.open[0] > 1;
    const p = world.hero.group.position, [hx, feet] = this.#at(V(p.x, 0, p.z)), [, head] = this.#at(V(p.x, world.hero.high, p.z)), wide = 0.34 * this.scale;
    if (here) for (const t of world.things.values()) {
      if (t.kind !== "foe" || t.fighting) continue;
      const n = this.costs.get(t.id), [x, y] = this.#at(V(t.x + 0.26, 0, t.y + 0.26)), far = Math.hypot(t.x - this.from.x, t.y - this.from.z);
      if (n === undefined) continue;
      const covered = p.x + p.z > t.x + t.y + 0.5 && Math.abs(x - hx) < wide && y > head - 16 && y < feet;  // he stands in front of it
      hud.label(key(t.x, t.y), n === null ? "×" : n === 0 ? "0" : `−${n}`, n === null || n >= engine.hp ? "deadly" : n > 0.12 * engine.hp ? "costly" : "cheap", x, y, !covered && y < this.height - hud.taken - 14 && this.open[0] > far + 1.5);
    }
    if (this.hints) for (const [dir, sign] of Object.entries({ up: "↑", right: "→", down: "↓", left: "←" })) {
      const [dx, dy] = DIRS[dir], [x, y] = this.#at(V(p.x + 0.95 * dx, 0, p.z + 0.95 * dy));
      hud.label(`hint-${dir}`, sign, "hint", x, y - 14, here && !this.busy);
    }
    hud.sweep();
  }

  // ---------------------------------------------------------------- every frame

  resize(w, h) {
    this.width = w;
    this.height = h;
    this.panel = this.hud.fit(w, h);
  }

  update(dt, t) {
    this.time = t;
    const { world, hud, camera, engraving } = this, u = engraving.uniforms, print = engraving.print.uniforms;
    // waiting goes faster when the player is in a hurry
    const quick = this.busy && this.mode === "play" && (this.path.length || this.held.length || this.hurry) ? 1.7 : 1, run = dt * quick;
    const due = this.#timers.filter((x) => (x.left -= run) <= 0);
    this.#timers = this.#timers.filter((x) => x.left > 0);
    due.forEach((x) => x.done());
    if (!this.busy) this.hurry = false;
    this.#walk(dt);
    // whoever stands in front of him, for those who play with the keys
    const [fx, fy] = DIRS[this.engine.dir] ?? [0, 0], pos = (this.pointed = this.pointer && this.mode === "play" ? world.pick(this.pointer.x, this.pointer.y, camera, this.width, this.height) : null);
    if (this.dragging && pos && !this.busy && !pos.thing && (pos.x !== this.goal?.x || pos.y !== this.goal?.y)) this.go(pos.x, pos.y);
    this.ahead = this.keys && !this.leg ? world.things.get(key(this.engine.x + fx, this.engine.y + fy)) ?? null : null;
    if (this.hints && this.engine.steps > 2) this.hints = false;
    // the pointer
    for (const thing of world.things.values()) if (thing.view?.uniforms) thing.view.uniforms.uTold.value = thing === pos?.thing && !this.busy && this.mode === "play" ? 1 : 0;
    const ring = pos?.thing ? { foe: WASH.red, item: WASH.yellow, door: WASH.yellow }[pos.thing.kind] ?? WASH.none : WASH.none;
    print.uRing.value.set(...ring);
    const ground = pos && this.mode === "play" && !pos.thing?.view && !world.floor.isWall(pos.x, pos.y) && world.floor.at(pos.x, pos.y) !== 5;
    if (pos) world.mark.show(pos.x, pos.y, ground ? 1 : 0); else world.mark.show(0, 0, 0);
    world.gaze = pos?.thing && this.mode === "play" ? V(pos.thing.x, 0, pos.thing.y) : null;
    world.update(run, t);
    if (this.hp < this.shown.hp && !this.busy) this.hp = Math.min(this.hp + Math.max((this.shown.hp - this.hp) * 6, 60) * dt, this.shown.hp);
    if (this.hp > this.shown.hp && !this.busy) this.hp = this.shown.hp;
    // the page
    const [o, to, speed] = this.open;
    this.open[0] = o < to ? Math.min(o + speed * dt * (0.5 + 0.12 * o), to) : Math.max(o - speed * dt * (0.4 + 0.2 * o), to);
    this.fade[0] = mix(this.fade[0], this.fade[1], clamp(dt * this.fade[2] / Math.max(Math.abs(this.fade[1] - this.fade[0]), 1e-3)));
    this.veil *= Math.exp(-dt * 4.5);
    this.shake *= Math.exp(-dt * 11);
    u.uOpen.value.set(this.from.x, this.from.z, this.open[0] > 16.5 ? 200 : this.open[0] - 0.8, 1.3);
    u.uTime.value = t;
    u.uDim.value = mix(u.uDim.value, this.overview ? 0.42 : 0.10, 1 - Math.exp(-dt * 5));
    world.lamp.power = mix(1.42, 2.1, this.side ?? 1);  // he is what the title page is about
    print.uFade.value = this.fade[0];
    print.uVeil.value.x = this.veil;
    this.#frame(dt, t);
    world.cull(camera);
    this.raised = mix(this.raised ?? 0, this.mode === "play" ? 1 : 0, 1 - Math.exp(-dt * 5));
    hud.raise(this.raised > 0.998 ? 1 : this.raised < 0.002 ? 0 : ease(this.raised));
    hud.tell(this.shown, this.hp);
    hud.update(dt, engraving.renderer.getPixelRatio());
    this.#board();
    this.#labels();
  }

  /** The camera stays behind him, over your right shoulder, and never turns. */
  #frame(dt, t) {
    const { camera, width: w, height: h } = this, hero = this.world.hero.group.position, title = this.mode === "title", page = title || this.mode === "end", up = this.raised ?? 0, small = document.body.classList.contains("small");
    const free = h - this.panel * up, whole = Math.min(w / 15.8, free / 10.9), usual = clamp(Math.min(w / 6.4, free / 5.7), 74, 236);
    const want = page ? (small ? w / 5.2 : Math.min(w / 8.6, h / 5.7)) : this.overview ? whole : clamp(usual * this.zoom, whole, 420);
    this.scale = mix(this.scale ?? want, want, 1 - Math.exp(-dt * 6));
    // near the edge of a floor it looks further in, where there is something to see
    const soft = (v) => (v < 3.9 ? 3.9 + 0.35 * (v - 3.9) : v > 8.1 ? 8.1 + 0.35 * (v - 8.1) : v), aim = title ? V(6.05, 0, 9.0) : page ? this.from : this.overview ? V(6.1, 0, 6.1) : V(soft(hero.x), 0, soft(hero.z));
    if (!this.look) this.look = aim.clone();
    this.look.lerp(aim, 1 - Math.exp(-dt * (this.overview ? 5 : 7.5)));
    const far = h / 2 / Math.tan(T.MathUtils.degToRad(camera.fov / 2)) / this.scale, pitch = T.MathUtils.degToRad(40), yaw = Math.PI / 4;
    this.eye.set(Math.cos(pitch) * Math.sin(yaw), Math.sin(pitch), Math.cos(pitch) * Math.cos(yaw)).multiplyScalar(far);
    const y = page ? 0.75 : 0.35;
    camera.position.copy(this.look).add(this.eye);
    camera.position.y += y;
    camera.lookAt(this.look.x, y, this.look.z);
    camera.near = Math.max(far - 14, 0.5);
    camera.far = far + 18;
    camera.aspect = w / h;
    // he stands in the middle of what the panel leaves free, on the title page beside the words
    this.side = mix(this.side ?? 1, page ? 1 : 0, 1 - Math.exp(-dt * 3.2));
    const dx = this.side * (small ? 0 : (h < 560 ? -0.27 : -0.225) * w) + this.shake * 5 * Math.sin(t * 91), dy = (this.panel * up) / 2 + this.side * (small ? -0.21 * h : 0) + this.shake * 4 * Math.sin(t * 77 + 1);
    camera.setViewOffset(w, h, dx, dy, w, h);
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld();
  }
}
