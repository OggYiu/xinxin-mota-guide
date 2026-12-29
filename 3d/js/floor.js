import * as T from "../vendor/three.min.js";

export const LOW = 0.58;  // how high the walls are that have floor behind them (tools/kit/kit.py)
const WHITE = 2, BLUE = 3, LAVA = 5, AIR = 17;
const DOORS = { 16: "yellow", 18: "blue", 19: "red", 68: "gate" };
const UP = 87, DOWN = 88, PEOPLE = [121, 122, 123];

/** A number in 0..1 that belongs to a place, always the same one. */
export function chance(x, y, k = 0) {
  let h = Math.imul(x * 374761 + 11, 668265263) ^ Math.imul(y * 1274126 + 7, 374761393) ^ Math.imul(k * 9176 + 3, 1440662683);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/** Washes of colour, as the print knows them: red and green on one scale, yellow and blue on the other. */
export const WASH = { yellow: [0.12, 1], blue: [-0.1, -1], red: [1, 0.1], green: [-1, 0.25], zombie: [-0.5, 0.35], none: [0, 0] };

/**
 * Builds a floor of the tower out of the pieces of the kit, from nothing but its map: flagstones, low walls with everything behind
 * them in sight, and tall gothic walls only at the back, to the north and the west.
 */
export class Floor {
  group = new T.Group();
  /** What throws shadows. */
  casters = new T.Group();
  lights = [];
  flames = [];
  doors = new Map();
  lava = [];
  /** Where to stand on a tile, if that isn't its middle: beside the stairs. */
  spots = new Map();
  #put = new Map();
  #gatehouses = [];

  /** map: rows of tile numbers as the floor was drawn. now(x, y): what stands there at the moment. */
  constructor(kit, map, now, id) {
    Object.assign(this, { kit, map, now, id });
    this.group.add(this.casters);
    this.#ground();
    this.#walls();
    this.#gates();
    this.#back();
    this.#decor();
    this.#build();
  }

  at(x, y) { return this.map[y]?.[x] ?? BLUE; }
  isWall(x, y) { const n = this.at(x, y); return n === WHITE || n === BLUE || n === AIR || n === 1; }
  /** The walls you see from their front: everything inside the outer ring. */
  isLow(x, y) { return this.isWall(x, y) && x > 1 && y > 1 && x < 12 && y < 12; }
  /** The side from which you get to a flight of stairs: [dx, dy]. */
  entry(x, y) { return [[0, 1], [1, 0], [-1, 0], [0, -1]].find(([dx, dy]) => { const n = this.at(x + dx, y + dy); return !this.isWall(x + dx, y + dy) && n !== UP && n !== DOWN && n !== LAVA; }) ?? [0, 1]; }

  /** Puts a piece somewhere. turn is in quarter turns: 0 looks south, 1 east. */
  put(piece, x, y, z, turn = 0, { seed = 0, light = 1, wash = "none", scale = 1 } = {}) {
    if (!this.#put.has(piece)) this.#put.set(piece, []);
    const m = new T.Matrix4().compose(new T.Vector3(x, y, z), new T.Quaternion().setFromAxisAngle(new T.Vector3(0, 1, 0), (turn * Math.PI) / 2), new T.Vector3(scale, scale, scale));
    this.#put.get(piece).push([m, [seed, light, ...WASH[wash]]]);
  }

  #ground() {
    for (let y = 1; y < 12; y++) for (let x = 1; x < 12; x++) {
      const n = this.at(x, y);
      if (this.isWall(x, y)) continue;
      const seed = chance(x, y, 1) * 8, light = 0.86 + 0.28 * chance(x, y, 2);
      if (n === LAVA) {
        this.lava.push([x, y]);
        if ((x + y) % 2 && x > 1) this.lights.push({ x, y: 0.2, z: y, power: 0.36, reach: 2.5, flicker: 0.35 });
        // the banks, where it meets anything that is not lava
        if (this.at(x, y - 1) !== LAVA) this.put("foot0", x, 0, y - 0.5, 0, { seed, light: 0.9 });
        if (this.at(x - 1, y) !== LAVA) this.put("foot0", x - 0.5, 0, y, 1, { seed, light: 0.9 });
        continue;
      }
      if (n === DOWN) continue;  // a hole
      const c = chance(x, y, 3);
      let kind = Math.floor(chance(x, y, 4) * 8);
      if (n === 0 && c > 0.955) kind = 8;
      else if (n === 0 && c > 0.90) kind = 9;
      this.put(`floor${kind}`, x, 0, y, 0, { seed, light });
    }
  }

  #walls() {
    for (let y = 2; y < 12; y++) for (let x = 2; x < 12; x++) {
      if (!this.isLow(x, y)) continue;
      const open = (dx, dy) => !this.isWall(x + dx, y + dy) || x + dx > 11 || y + dy > 11;
      const seed = chance(x, y, 5) * 8, light = 0.9 + 0.2 * chance(x, y, 6);
      this.put(`core${Math.floor(chance(x, y, 7) * 3)}`, x, 0, y, 0, { seed });
      for (const [dx, dy, turn] of [[0, 1, 0], [1, 0, 1], [0, -1, 2], [-1, 0, 3]]) {
        if (!open(dx, dy)) continue;
        const px = x + 0.5 * dx, pz = y + 0.5 * dy, k = turn * 3 + 8;
        this.put(`cope${Math.floor(chance(x, y, k) * 3)}`, px, 0, pz, turn, { seed: seed + turn, light });
        if (turn > 1) continue;  // nobody sees the back of it
        this.put(`face${Math.floor(chance(x, y, k + 1) * 6)}`, px, 0, pz, turn, { seed: seed + turn, light });
        if (x + dx > 11 || y + dy > 11) this.put("foot0", px, 0, pz, turn, { seed, light: 0.8 });
      }
      // a square stone wherever a wall turns a corner
      for (const [dx, dy] of [[1, 1], [-1, 1], [1, -1], [-1, -1]]) {
        const a = open(dx, 0), b = open(0, dy);
        if (a && b) this.put("capstone", x + 0.46 * dx, 0, y + 0.46 * dy, 0, { seed: seed + dx + 2 * dy, light });
      }
    }
  }

  /** The tall walls behind everything. */
  #back() {
    const last = [1, 1];  // where the last torch was, on the north and on the west side
    for (let i = 2; i < 12; i++) {
      for (const north of [true, false]) {
        const x = north ? i : 1.5, z = north ? 1.5 : i, turn = north ? 0 : 1, k = north ? 20 : 30;
        const n = north ? this.at(i, 2) : this.at(2, i), c = chance(i, k, this.id);
        const [dx, dy] = n === UP ? this.entry(...(north ? [i, 2] : [2, i])) : [0, 0], way = north ? dy === 1 : dx === 1;
        const piece = way ? "bayway" : c < 0.24 ? "bay1" : c < 0.40 ? "bay2" : "bay0";
        this.put(piece, x, 0, z, turn, { seed: chance(i, k, 2) * 8 });
        const px = north ? i - 0.5 : 1.5, pz = north ? 1.5 : i - 0.5;
        if (piece === "bay2") for (const [j, up] of [0.30, 0.70, 1.10].entries()) for (const off of [-0.23, 0, 0.23]) {
          if (chance(i * 7 + j, k + off * 30, 4) < 0.22) continue;
          const a = off + 0.05 * (chance(i, j, off * 30) - 0.5);
          this.put("skull", north ? x + a : x - 0.09, up, north ? z - 0.09 : z - a, turn + 0.5 * (chance(j, i, off * 9) - 0.5), { seed: chance(i, j, 7) * 9, scale: 0.94 + 0.16 * chance(j, k, off * 20), light: 0.85 });
        }
        this.put("pier", px, 0, pz, turn, { seed: chance(i, k, 3) * 8 });
        // a torch on every third pillar, unless a gatehouse stands in front of it
        const hidden = north && this.#gatehouses.some((g) => g - 1.4 < px && px < g + 0.24);
        if (i > 3 && i - last[turn] >= 3 && !hidden) { last[turn] = i; this.torch(px + (north ? 0 : 0.09), 0.08, pz + (north ? 0.09 : 0), turn); }
      }
    }
    this.put("buttress", 11.86, 0, 1.18, 0);
    this.put("buttress", 1.18, 0, 11.86, 0, { seed: 3 });
  }

  torch(x, y, z, turn) {
    this.put("torch", x, y, z, turn);
    const dx = turn === 1 ? 0.165 : 0, dz = turn === 1 ? 0 : 0.165;
    this.flames.push({ x: x + dx, y: y + 1.235, z: z + dz, size: 1 });
    this.lights.push({ x: x + dx * 2.4, y: 1.35, z: z + dz * 2.4, power: 1.15, reach: 3.4, flicker: 0.13 });
  }

  #gates() {
    for (let y = 2; y < 11; y++) for (let x = 2; x < 11; x++) {
      const n = this.at(x, y);
      if (n === UP || n === DOWN) {
        const [dx, dy] = this.entry(x, y), turn = dx === 1 ? 1 : dx === -1 ? 3 : dy === 1 ? 0 : 2;
        this.put(n === UP ? "stairsup" : "stairsdown", x, 0, y, n === UP ? turn : (turn + 2) % 4);  // that one is entered from its back
        this.spots.set(`${x},${y}`, { dx, dy, up: n === UP });
        if (n === UP && !(dy === 1 && y === 2) && !(dx === 1 && x === 2)) {
          // no tall wall behind them, so they go up into a small gatehouse on the low one
          this.put("gateframe", x - 0.79 * dx, LOW, y - 0.79 * dy, turn, { seed: 2 });
          if (y === 2) this.#gatehouses.push(x - 0.79 * dx);
          this.put("dark", x - 0.86 * dx, LOW, y - 0.86 * dy, turn);
        }
      }
      const kind = DOORS[n];
      if (!kind) continue;
      const turn = this.isWall(x - 1, y) && this.isWall(x + 1, y) ? 0 : 1, wash = kind === "gate" ? "none" : kind;
      this.put(kind === "gate" ? "gateframe" : "doorframe", x, 0, y, turn);
      if (kind !== "gate") {
        // a small lamp on the keystone, so that you find the door and see its colour
        this.flames.push({ x, y: 1.44, z: y, size: 0.62 });
        this.lights.push({ x, y: 1.6, z: y, power: 0.62, reach: 2.5, flicker: 0.10 });
      }
      this.doors.set(`${x},${y}`, { x, y, turn, kind, wash, open: this.now(x, y) === 0 ? 1 : 0 });
    }
  }

  /** Candles, bones and broken stone. They lie on the walls and in the corners, never in the way. */
  #decor() {
    const gate = (x, y) => [[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => DOORS[this.at(x + dx, y + dy)]), wall = LOW + 0.02;
    const candles = (x, z, k, wall) => {
      const wicks = k ? [[0, 0.11, 0], [-0.08, 0.17, -0.03], [0.075, 0.06, 0.05]] : [[0, 0.16, 0], [0.085, 0.10, 0.02], [-0.07, 0.075, 0.05], [0.02, 0.12, -0.085], [0.03, 0.05, 0.095]];
      this.put(`candles${k}`, x, wall, z, 0);
      for (const [a, b, c] of wicks) this.flames.push({ x: x + a, y: wall + b + 0.008, z: z + c, size: 0.30 });
      this.lights.push({ x, y: wall + 0.35, z, power: 0.50, reach: 2.4, flicker: 0.10 });
    };
    const lit = [];
    for (let y = 2; y < 12; y++) for (let x = 2; x < 12; x++) {
      const c = chance(x, y, 40), d = chance(x, y, 41);
      if (this.isLow(x, y)) {
        const front = !this.isWall(x, y + 1) || !this.isWall(x + 1, y);
        if (this.at(x + 1, y) === 68 || this.at(x - 1, y) === 68) {
          // fire on both sides of the great gate
          this.put("brazier", x + (this.at(x + 1, y) === 68 ? -0.18 : 0.18), wall, y + 0.05, 0, { scale: 0.9 });
          const at = { x: x + (this.at(x + 1, y) === 68 ? -0.18 : 0.18), z: y + 0.05 };
          for (const [a, b, s] of [[0, 0, 1.25], [0.07, 0.05, 0.8], [-0.07, 0.03, 0.85]]) this.flames.push({ x: at.x + a, y: wall + 0.53, z: at.z + b, size: s });
          this.lights.push({ ...at, y: 1.35, power: 1.15, reach: 3.6, flicker: 0.16 });
        } else if (front && !gate(x, y) && c < 0.24 && lit.every(([a, b]) => Math.hypot(a - x, b - y) > 3.1)) { candles(x + 0.24 * (d - 0.5), y + 0.24 * (chance(x, y, 42) - 0.5), d < 0.5 ? 0 : 1, wall); lit.push([x, y]); }
        else if (front && c > 0.90 && !gate(x, y)) this.put("skull", x + 0.3 * (d - 0.5), wall, y + 0.2, 0.5 + 0.9 * (d - 0.5), { seed: d * 9 });
        else if (c > 0.80 && c < 0.88) this.put(`rubble${d < 0.5 ? 0 : 1}`, x, wall, y, d * 4, { seed: d * 5 });
        continue;
      }
      if (PEOPLE.includes(this.at(x, y)) && this.now(x, y)) candles(x + 0.36, y - 0.30, d < 0.5 ? 0 : 1, 0);  // whoever lives here has a light
      if (this.isWall(x, y) || this.at(x, y) !== 0) continue;
      // in the corners on the floor
      const north = this.isWall(x, y - 1), west = this.isWall(x - 1, y);
      if (north && west && c < 0.62) this.put(c < 0.22 ? "skull" : `rubble${d < 0.5 ? 0 : 1}`, x - 0.32, 0, y - 0.32, c < 0.22 ? 0.4 + 0.5 * d : d * 4, { seed: c * 9, scale: c < 0.22 ? 1 : 1.15 });
      else if ((north || west) && c > 0.86) this.put(`rubble${d < 0.5 ? 0 : 1}`, x - (west ? 0.36 : 0.3 * (d - 0.5)), 0, y - (north ? 0.36 : 0.3 * (d - 0.5)), d * 4, { seed: c * 9 });
    }
  }

  /** One instanced mesh per piece. What is in front is drawn first, so that the card can skip whatever it hides. */
  #build() {
    const near = ([{ elements: e }]) => 0.54 * (e[12] + e[14]) + 0.64 * e[13], ORDER = { stone: -3, sinks: -3, ground: -2, tall: -1 };
    for (const [name, list] of this.#put) {
      list.sort((a, b) => near(b) - near(a));
      const geometry = this.kit.get(name);
      if (!geometry) throw new Error(`The kit has no piece called ${name}`);
      const g = geometry.clone(), looks = new Float32Array(list.length * 4);
      const kind = name.startsWith("floor") ? "ground" : /^(bay|pier|buttress)/.test(name) ? "tall" : /^(foot|stairsdown)/.test(name) ? "sinks" : "stone";
      const mesh = new T.InstancedMesh(g, this.kit.materials[kind], list.length);
      list.forEach(([m, look], i) => { mesh.setMatrixAt(i, m); looks.set(look, i * 4); });
      g.setAttribute("look", new T.InstancedBufferAttribute(looks, 4));
      mesh.frustumCulled = false;
      mesh.renderOrder = ORDER[kind];
      mesh.name = name;
      (/^(face|cope|core|capstone|doorframe|gateframe|stairsup|torch|candles|brazier|skull|rubble)/.test(name) ? this.casters : this.group).add(mesh);
    }
  }

  /** How much a tile keeps light back. */
  solid(x, y) {
    if (this.isWall(x, y)) return 1;
    const door = this.doors.get(`${x},${y}`);
    return door ? 0.9 * (1 - (door.swing ?? door.open)) : 0;
  }

  /** How open a spot on the ground is: darker towards the foot of a wall. */
  openness(x, z) {
    let near = 9;
    const cx = Math.round(x), cy = Math.round(z);
    for (let j = -1; j <= 1; j++) for (let i = -1; i <= 1; i++) {
      const n = this.at(cx + i, cy + j);
      if (!this.isWall(cx + i, cy + j) && n !== UP) continue;
      const dx = Math.max(Math.abs(x - cx - i) - 0.5, 0), dz = Math.max(Math.abs(z - cy - j) - 0.5, 0);
      near = Math.min(near, Math.hypot(dx, dz));
    }
    return 1 - 0.72 * Math.exp(-near / 0.07) - 0.16 * Math.exp(-near / 0.30);
  }

  dispose() {
    this.group.traverse((o) => o.isInstancedMesh && (o.geometry.dispose(), o.dispose()));
  }
}
