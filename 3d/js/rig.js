import * as T from "../vendor/three.min.js";

const V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), Q = () => new T.Quaternion();
const E = new T.Euler(), A = V(), B = V(), C = V(), D = V(), QA = Q(), QB = Q();

export const clamp = (x, a = 0, b = 1) => Math.min(Math.max(x, a), b);
export const mix = (a, b, t) => a + (b - a) * t;
export const ease = (t) => { t = clamp(t); return t * t * (3 - 2 * t); };
/** Rises from 0 to 1 between a and b. */
export const rise = (t, a, b) => ease((t - a) / (b - a));

/**
 * A skeleton whose joints are not turned at rest (tools/figures/figure.py). So every turn can be given in the figure's own axes:
 * x to its left, y up, z the way it looks. Go through the joints from the hips outwards, then call done().
 */
export class Rig {
  bones = {};
  /** Where each joint is now, and how it is turned, both in the figure's own space. */
  at = {};
  turn = {};
  rest = {};

  constructor(mesh) {
    const { skeleton } = mesh, ends = mesh.userData.ends ?? {};
    this.order = [];
    for (const b of skeleton.bones) {
      const parent = b.parent?.isBone ? b.parent.name : null, rest = b.position.clone();
      if (parent) rest.add(this.rest[parent]);
      this.rest[b.name] = rest;
      this.bones[b.name] = b;
      this.at[b.name] = rest.clone();
      this.turn[b.name] = Q();
      this.order.push([b.name, parent, b.position.clone()]);
    }
    this.parent = Object.fromEntries(this.order.map(([n, p]) => [n, p]));
    this.offset = Object.fromEntries(this.order.map(([n, , o]) => [n, o]));
    this.end = Object.fromEntries(Object.entries(ends).map(([n, e]) => [n, V(...e)]));
    /** Which way each bone points at rest, and how long it is. */
    this.way = Object.fromEntries(Object.entries(this.end).map(([n, e]) => [n, e.clone().sub(this.rest[n]).normalize()]));
    this.long = Object.fromEntries(Object.entries(this.end).map(([n, e]) => [n, e.distanceTo(this.rest[n])]));
  }

  has(name) { return name in this.bones; }

  /** Moves a joint to where its parent has carried it. */
  #carry(name) {
    const p = this.parent[name];
    if (p) this.at[name].copy(this.offset[name]).applyQuaternion(this.turn[p]).add(this.at[p]);
    return p ? this.turn[p] : QB.identity();
  }

  /** The first joint of all: how far it has moved from its place, and how it is turned. */
  root(name, x, y, z, rx = 0, ry = 0, rz = 0) {
    this.at[name].copy(this.rest[name]).add(A.set(x, y, z));
    this.turn[name].setFromEuler(E.set(rx, ry, rz, "YXZ"));
  }

  /** Turns a joint against its parent: forwards, to its left, over to its left side. */
  spin(name, x = 0, y = 0, z = 0) {
    const p = this.#carry(name);
    this.turn[name].copy(p).multiply(QA.setFromEuler(E.set(x, y, z, "YXZ")));
  }

  /** Points a bone somewhere, with as little twist as possible against its parent. */
  point(name, dir) {
    const p = this.#carry(name);
    A.copy(this.way[name]).applyQuaternion(p);
    this.turn[name].setFromUnitVectors(A, B.copy(dir).normalize()).multiply(p);
  }

  /** Bends two bones so that the end of the second gets to `to`. `knee` is the side the joint between them points to. */
  reach(first, second, to, knee) {
    this.#carry(first);
    const from = this.at[first], l1 = from.distanceTo(from) + this.rest[first].distanceTo(this.rest[second]), l2 = this.long[second];
    C.copy(to).sub(from);
    const far = clamp(C.length(), Math.abs(l1 - l2) + 1e-3, (l1 + l2) * 0.999);
    C.normalize();
    const along = (l1 * l1 - l2 * l2 + far * far) / (2 * far), out = Math.sqrt(Math.max(l1 * l1 - along * along, 0));
    D.copy(knee).addScaledVector(C, -knee.dot(C));
    if (D.lengthSq() < 1e-8) D.set(0, 0, 1);
    D.normalize();
    const dir = C.clone().multiplyScalar(along).addScaledVector(D, out), end = C.clone().multiplyScalar(far).sub(dir);
    // the first bone points at the second joint, which need not lie exactly along the bone
    const p = this.parent[first] ? this.turn[this.parent[first]] : QB.identity();
    A.copy(this.rest[second]).sub(this.rest[first]).normalize().applyQuaternion(p);
    this.turn[first].setFromUnitVectors(A, dir.normalize()).multiply(p);
    this.point(second, end);
  }

  /** Puts a joint anywhere at all, for bones that fall apart. */
  loose(name, at, turn) {
    this.at[name].copy(at);
    this.turn[name].copy(turn);
  }

  /** Hands everything over to the skeleton that three.js draws. */
  done() {
    for (const [name, parent] of this.order) {
      const b = this.bones[name];
      if (!parent) { b.position.copy(this.at[name]); b.quaternion.copy(this.turn[name]); continue; }
      QA.copy(this.turn[parent]).invert();
      b.position.copy(this.at[name]).sub(this.at[parent]).applyQuaternion(QA);
      b.quaternion.copy(QA).multiply(this.turn[name]);
    }
  }
}

/** Mixes two poses: records of numbers and lists of numbers with the same names. */
export function between(a, b, t) {
  if (t <= 0) return a;
  if (t >= 1) return b;
  const out = {};
  for (const k in a) out[k] = Array.isArray(a[k]) ? a[k].map((x, i) => mix(x, b[k][i], t)) : mix(a[k], b[k], t);
  return out;
}

/** Runs through poses: [[at what time, pose], ...]. */
export function through(keys, t) {
  let i = 0;
  while (i < keys.length - 1 && t > keys[i + 1][0]) i++;
  if (i === keys.length - 1 || t <= keys[0][0]) return keys[i][1];
  return between(keys[i][1], keys[i + 1][1], ease((t - keys[i][0]) / (keys[i + 1][0] - keys[i][0])));
}

/**
 * Feet that stay where they are put. While he walks, each foot stands still on the ground for a part of the stride and then swings to
 * where it will be needed next. When he stops, the feet come together one after the other.
 */
export class Feet {
  phase = 0;
  going = 0;

  /** stride: how far he gets with both feet. duty: the share of it that a foot stands on the ground, less than half when he runs. */
  constructor(stride, lift, duty = 0.5) {
    Object.assign(this, { stride, lift, duty });
    this.feet = [0, 0.5].map((off) => ({ off, at: V(), from: V(), swing: 1, up: 0, yaw: 0, down: true }));
  }

  /** Puts them down at once. stand: where each belongs, seen from the figure. */
  place(root, yaw, stand) {
    this.feet.forEach((f, i) => { f.at.copy(this.#spot(root, yaw, stand[i])); f.from.copy(f.at); f.swing = 1; f.up = 0; f.yaw = yaw; f.down = true; });
  }

  #spot(root, yaw, [x, z], ahead = 0, dir = null) {
    const s = Math.sin(yaw), c = Math.cos(yaw), out = V(root.x + x * c + z * s, 0, root.z - x * s + z * c);
    return dir ? out.addScaledVector(dir, ahead) : out;
  }

  update(dt, root, yaw, stand, velocity) {
    const speed = Math.hypot(velocity.x, velocity.z), walking = speed > 0.25, { duty } = this;
    this.going = mix(this.going, walking ? 1 : 0, 1 - Math.exp(-dt * 14));
    if (walking) {
      this.phase += (speed * dt) / this.stride;
      const dir = V(velocity.x / speed, 0, velocity.z / speed);
      for (const [i, f] of this.feet.entries()) {
        const u = (this.phase + f.off) % 1;
        if (u < duty) { if (!f.down) { f.down = true; f.from.copy(f.at); } f.up = 0; f.swing = 1; continue; }
        if (f.down) { f.down = false; f.from.copy(f.at); }
        const s = (u - duty) / (1 - duty), left = ((1 - s) * (1 - duty) * this.stride) / speed;
        const to = this.#spot({ x: root.x + velocity.x * left, z: root.z + velocity.z * left }, yaw, [stand[i][0] * 0.62, 0], 0.5 * duty * this.stride, dir);
        f.at.lerpVectors(f.from, to, ease(s));
        f.up = Math.sin(Math.PI * s) * this.lift;
        f.yaw = yaw;
        f.swing = s;
      }
      return;
    }
    // standing: whichever foot is furthest from its place steps there
    const busy = this.feet.some((f) => f.swing < 1);
    for (const [i, f] of this.feet.entries()) {
      const to = this.#spot(root, yaw, stand[i]);
      if (f.swing < 1) {
        f.down = true;
        f.swing = Math.min(f.swing + dt / 0.16, 1);
        f.at.lerpVectors(f.from, to, ease(f.swing));
        f.up = Math.sin(Math.PI * f.swing) * this.lift * 0.5;
        f.yaw = yaw;
      } else if (!busy || !f.down) {
        f.up = 0;
        if (f.at.distanceTo(to) > 0.045) { f.from.copy(f.at); f.swing = 0; f.down = true; if (f.at.distanceTo(to) > 0.16) continue; break; }
      }
    }
  }
}
