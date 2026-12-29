import * as T from "../vendor/three.min.js";
import { Hero, KINDS, towards } from "./figures.js";
import { Floor } from "./floor.js";
import { clamp } from "./rig.js";
import { Door, Fire, Item, Mark, Splinters, Stains, lava } from "./things.js";

const V = (...a) => new T.Vector3(...a);
export const key = (x, y) => `${x},${y}`;
const CLASSES = { enemys: "foe", items: "item", npcs: "person" };

/** A floor of the tower as you see it. What stands where is always asked of the rules (js/engine.js of the main game). */
export class World {
  scene = new T.Scene();
  /** "x,y" → { kind: foe, item, person, door or stairs, id, x, y, view }. */
  things = new Map();
  #remains = new Map();
  #floors = new Map();
  #moving = new T.Group();  // everything that throws a new shadow in every frame
  #here = new T.Group();

  constructor(kit, files, engraving, light, engine) {
    Object.assign(this, { kit, files, engraving, light, engine });
    this.hero = new Hero(files.hero, engraving, kit);
    this.splinters = new Splinters(kit, engraving);
    this.mark = new Mark(engraving);
    this.lamp = { x: 6, y: 1.15, z: 6, power: 1.42, reach: 5.6, flicker: 0.03 };
    this.#moving.add(this.hero.group);
    this.scene.add(this.#here, this.#moving, this.splinters.mesh, this.mark.mesh);
  }

  /** Goes to a floor. Floors that have been seen are kept. */
  show(id) {
    if (this.id !== id) {
      for (const [k, t] of this.things) this.#drop(k, t);
      for (const [k, r] of this.#remains) if (r.floor === id) this.#moving.add(r.view.group); else this.#moving.remove(r.view.group);
      this.id = id;
      if (!this.#floors.has(id)) {
        const map = this.engine.data.floors[id].map, floor = new Floor(this.kit, map, (x, y) => this.engine.getBlock(id, x, y), id === "main0" ? 0 : +id.replace(/\D/g, ""));
        const group = new T.Group(), fire = new Fire(this.engraving, floor.flames), stains = new Stains(this.engraving), doors = new T.Group();
        const gates = [...floor.doors.values()].map((d) => new Door(this.kit, this.engraving, d));
        doors.add(...gates.map((d) => d.group));
        group.add(floor.group, fire.group, stains.mesh, doors);
        if (floor.lava.length) group.add(lava(this.engraving, floor.lava));
        this.#floors.set(id, { floor, group, stains, doors, gates });
      }
      const f = this.#floors.get(id);
      Object.assign(this, f);
      this.#here.clear();
      this.#here.add(f.group);
      this.light.lights = [this.lamp, ...f.floor.lights];
      this.light.setPlan((x, y) => f.floor.solid(x, y), (x, z) => f.floor.openness(x, z));
      this.casters = [f.floor.casters, f.doors, this.#moving];
    }
    this.sync();
  }

  /** Makes everything look as the rules say it is, at once: after a step back, and on a new floor. */
  sync() {
    const { engine, id, floor } = this;
    for (const d of this.gates) {
      const open = engine.getBlock(id, d.x, d.y) === 0 ? 1 : 0;
      if (d.open !== open || d.swing !== open) d.set(open);
      if (open) this.things.delete(key(d.x, d.y)); else this.things.set(key(d.x, d.y), { kind: "door", id: d.kind, x: d.x, y: d.y, view: d });
    }
    this.light.setPlan((x, y) => floor.solid(x, y));
    for (let y = 0; y < 13; y++) for (let x = 0; x < 13; x++) {
      const info = engine.getBlockInfo(engine.getBlock(id, x, y)), k = key(x, y), old = this.things.get(k), kind = CLASSES[info.cls];
      if (floor.spots.has(k)) { this.things.set(k, { kind: "stairs", id: info.id, x, y, view: null }); continue; }
      if (old?.kind === "door") continue;
      if (old && (old.kind !== kind || old.id !== info.id)) this.#drop(k, old);
      if (!kind || this.things.has(k)) continue;
      const thing = this.#make(kind, info.id, x, y);
      if (!thing) continue;
      const lies = `${id}:${k}`;
      if (this.#remains.has(lies)) { this.#moving.remove(this.#remains.get(lies).view.group); this.#remains.get(lies).view.dispose(); this.#remains.delete(lies); }
      this.things.set(k, thing);
    }
  }

  #make(kind, id, x, y) {
    if (kind === "item") {
      const view = new Item(this.kit, this.engraving, id, x, y);
      this.#moving.add(view.group);
      return { kind, id, x, y, view };
    }
    if (!KINDS[id]) return null;
    const [file, make] = KINDS[id], view = make(this.files[file], this.engraving);
    // it looks towards you, but also a little to where one can come from
    let a = 1, b = 1;
    for (const [dx, dy] of [[0, 1], [1, 0], [0, -1], [-1, 0]]) if (!this.floor.isWall(x + dx, y + dy)) { a += 0.55 * dx; b += 0.55 * dy; }
    view.place(x, y, Math.atan2(a, b));
    view.home = view.yaw;
    view.update(0.016, 0, null);
    this.#moving.add(view.group);
    return { kind, id, x, y, view };
  }

  #drop(k, t) {
    this.things.delete(k);
    if (!t.view || t.kind === "door") return;
    this.#moving.remove(t.view.group);
    t.view.dispose();
  }

  /** It is dead and stays lying there. */
  fell(t) {
    const k = key(t.x, t.y);
    this.things.delete(k);
    this.#remains.set(`${this.id}:${k}`, { floor: this.id, view: t.view });
    if (this.#remains.size > 24) { const [old, r] = this.#remains.entries().next().value; this.#moving.remove(r.view.group); r.view.dispose(); this.#remains.delete(old); }
  }

  /** The hero has it now. */
  took(t) { this.things.delete(key(t.x, t.y)); (this.leaving ??= []).push(t); t.view.take(); }
  opened(d) { this.things.delete(key(d.x, d.y)); }

  /** Where to stand on a tile. */
  spot(x, y) {
    const s = this.floor.spots.get(key(x, y));
    return s ? V(x + 0.44 * s.dx, 0, y + 0.44 * s.dy) : V(x, 0, y);
  }

  update(dt, t) {
    const { hero, lamp } = this, at = hero.group.position;
    let gaze = this.gaze ?? null, nearest = 2.6;
    for (const { kind, view, fighting } of this.things.values()) {
      if (kind === "item") view.update(dt, t);
      if (kind !== "foe" && kind !== "person") continue;
      const p = view.group.position, d = p.distanceTo(at);
      if (d < nearest && !this.gaze) { nearest = d; gaze = p; }
      const to = fighting || (kind === "foe" && d < 2.4) ? Math.atan2(at.x - p.x, at.z - p.z) : view.home;
      view.yaw = towards(view.yaw, to, 1 - Math.exp(-dt * (fighting ? 14 : 3.5)));
      view.update(dt, t, d < 6 ? at : null);
    }
    for (const r of this.#remains.values()) if (r.floor === this.id && r.view.dead < 2.5) {
      r.view.update(dt, t, null);
      r.view.uniforms.uFigure.value = 0.5 * clamp(1.6 - r.view.dead);  // it becomes part of the floor
    }
    if (this.leaving) this.leaving = this.leaving.filter(({ view }) => { view.update(dt, t); if (view.gone) { this.#moving.remove(view.group); view.dispose(); } return !view.gone; });
    let moved = false;
    for (const d of this.gates) moved = d.update(dt) || moved;
    if (moved) this.light.setPlan((x, y) => this.floor.solid(x, y));
    hero.update(dt, t, gaze);
    this.splinters.update(dt);
    lamp.x = at.x;
    lamp.z = at.z;
  }

  /** Leaves out whoever stands outside the picture. */
  cull(camera) {
    const p = V(), hide = (view) => { p.copy(view.group.position).setY(0.6).project(camera); view.group.visible = Math.abs(p.x) < 1 + this.margin[0] && Math.abs(p.y) < 1 + this.margin[1]; };
    // two tiles further than the picture goes, for their shadows
    const o = V().copy(this.hero.group.position), x = Math.abs(V(o.x + 1.45, 0.6, o.z - 1.45).project(camera).x - V(o.x, 0.6, o.z).project(camera).x);
    this.margin = [x, x * camera.aspect];
    for (const t of this.things.values()) if (t.view && t.kind !== "door") hide(t.view);
    for (const r of this.#remains.values()) if (r.floor === this.id) hide(r.view);
  }

  /** What the pointer is on: the thing in front whose body it touches, else one that is no more than `near` pixels away, else the ground. */
  pick(x, y, camera, w, h, near = 8) {
    const on = (a, b, c) => { const p = V(a, b, c).project(camera); return [(p.x * 0.5 + 0.5) * w, (0.5 - p.y * 0.5) * h]; };
    let best = null, front = -1, close = null, least = near;
    for (const t of this.things.values()) {
      const s = t.kind === "stairs" ? this.floor.spots.get(key(t.x, t.y)) : null;
      if (s && !s.up) continue;  // a hole in the ground
      const [low, high, half] = s ? [0, 0.93, 0.34] : t.view.body, [i, j] = s ? [0.42 * s.dx, 0.42 * s.dy] : [0, 0], d = half * Math.SQRT1_2;
      const [ax, ay] = on(t.x + i, low, t.y + j), [bx, by] = on(t.x - i, high, t.y - j), [cx] = on(t.x + i + d, low, t.y + j - d), long = Math.hypot(bx - ax, by - ay);
      const along = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / long, side = Math.abs((x - ax) * (by - ay) - (y - ay) * (bx - ax)) / long;
      const off = Math.hypot(Math.max(side - (cx - ax), 0), Math.max(-along, along - long, 0));
      if (off === 0 && t.x + t.y > front) { best = t; front = t.x + t.y; }
      if (off > 0 && off < least) { close = t; least = off; }
    }
    best ??= close;
    if (best) return { x: best.x, y: best.y, thing: best };
    const from = camera.position, way = V((x / w) * 2 - 1, 1 - (y / h) * 2, 0.5).unproject(camera).sub(from), k = -from.y / way.y, tx = Math.round(from.x + k * way.x), ty = Math.round(from.z + k * way.z);
    return { x: tx, y: ty, thing: this.things.get(key(tx, ty)) ?? null };
  }
}
