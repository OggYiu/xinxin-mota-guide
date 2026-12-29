import * as T from "../vendor/three.min.js";
import { Feet, Rig, between, clamp, ease, mix, rise, through } from "./rig.js";
import { WASH, chance } from "./floor.js";
import { EYE_FRAGMENT, EYE_VERTEX } from "./glsl.js";

const V = (...a) => new T.Vector3(...a);
const wave = (t, k = 1, o = 0) => Math.sin(t * k + o);
/** Turns an angle towards another the short way round. */
export const towards = (a, b, t) => a + Math.atan2(Math.sin(b - a), Math.cos(b - a)) * t;

/**
 * Anybody who stands in the tower. It is moved by a pose that is worked out anew for every frame: breathing and swaying go on by
 * themselves, and whatever it does is laid over that.
 */
class Figure {
  group = new T.Group();
  yaw = 0;
  action = null;
  dead = 0;
  struck = 0;   // seconds since the last blow
  seed = Math.random() * 100;
  high = 1.3;
  /** Where you can point at it: from which height to which, and half its width. */
  get body() { return [-0.06, this.high, this.wide ?? 0.24]; }

  constructor(file, engraving, { wash = "none", light = 1, scale = 1 } = {}) {
    this.model = T.cloneSkinned(file.scene);
    this.group.add(this.model);
    this.model.scale.setScalar(scale);
    this.scale = scale;
    this.uniforms = { uFigure: { value: 0.5 }, uTold: { value: 0 }, uHurt: { value: V() }, uLook: { value: new T.Vector4(0, light, ...WASH[wash]) } };
    this.material = engraving.material({}, this.uniforms);
    this.model.traverse((o) => { if (o.isMesh) { o.material = this.material; o.frustumCulled = false; o.renderOrder = -4; this.mesh = o; } });
    this.rig = new Rig(this.mesh);
    this.struck = 9;
  }

  place(x, z, yaw = this.yaw) {
    this.group.position.set(x, 0, z);
    this.yaw = yaw;
    this.group.rotation.y = yaw;
  }

  /** Does something for a while. The promise is kept when it is over. */
  act(name, seconds, more = {}) {
    this.action?.done();
    return new Promise((done) => (this.action = { name, seconds, t: 0, done, ...more }));
  }

  /** A blow lands on it. */
  hit() { this.struck = 0; }
  die() { this.dead = 1e-6; return new Promise((done) => setTimeout(done, 700)); }

  update(dt, t, eye) {
    if (this.action && (this.action.t += dt) >= this.action.seconds) { const a = this.action; this.action = null; a.done(); }
    if (this.dead) this.dead += dt;
    this.struck += dt;
    this.uniforms.uHurt.value.x = Math.max(1 - this.struck / 0.13, 0);
    this.group.rotation.y = this.yaw;
    this.pose(dt, t + this.seed, eye);
    this.rig.done();
  }

  /** How far it has to turn its head to look at a spot: to its left, and down. */
  glance(eye, most = 0.9) {
    if (!eye) return [0, 0];
    const d = eye.clone().sub(this.group.position), side = Math.atan2(d.x, d.z) - this.yaw, turn = Math.atan2(Math.sin(side), Math.cos(side));
    return [clamp(turn, -most, most) * (Math.abs(turn) > 2.3 ? 0 : 1), 0];
  }

  dispose() { this.material.dispose(); }
}

// ---------------------------------------------------------------- on two legs

/**
 * A pose of somebody with two arms: how the hips are moved and turned, how the back, chest and head are turned, where the hands are (from
 * the shoulder, seen from the chest), where the elbows point, and how far each foot is from where it usually stands.
 */
const POSE = {
  hips: [0, 0, 0, 0, 0, 0], spine: [0, 0, 0], chest: [0, 0, 0], head: [0, 0, 0], jaw: 0, claw: 0,
  R: [-0.08, -0.30, 0.05], L: [0.08, -0.30, 0.05], Rk: [-0.6, -0.5, -0.6], Lk: [0.6, -0.5, -0.6],
  blade: [-0.28, 0.8, 0.53], guard: [0.3, 0.05, 0.95], feet: [0, 0, 0, 0],
};
const pose = (more, from = POSE) => ({ ...from, ...more });

class Walker extends Figure {
  stand = [[0.12, 0.05], [-0.12, -0.05]];
  velocity = V();
  feet = new Feet(0.92, 0.09);
  #put = false;

  place(x, z, yaw) { super.place(x, z, yaw); this.#put = false; }

  /** Bends the whole body as the pose says, with its feet on the ground. */
  bend(p, dt) {
    const { rig } = this, s = this.scale, pos = this.group.position;
    const stand = this.stand.map(([x, z], i) => [(x + p.feet[2 * i]) * s, (z + p.feet[2 * i + 1]) * s]);
    if (!this.#put) { this.feet.place(pos, this.yaw, stand); this.#put = true; }
    this.feet.update(dt, pos, this.yaw, stand, this.velocity);
    rig.root("hips", ...p.hips);
    rig.spin("spine", ...p.spine);
    rig.spin("chest", ...p.chest);
    rig.spin("neck", 0.4 * p.head[0], 0.4 * p.head[1], 0.4 * p.head[2]);
    rig.spin("head", 0.6 * p.head[0], 0.6 * p.head[1], 0.6 * p.head[2]);
    if (rig.has("jaw")) rig.spin("jaw", p.jaw);
    const chest = rig.turn.chest, knee = V(0, 0, 1).applyQuaternion(rig.turn.hips), c = Math.cos(this.yaw), sn = Math.sin(this.yaw);
    for (const [k, side] of ["L", "R"].entries()) {
      const from = rig.offset["arm" + side].clone().applyQuaternion(chest).add(rig.at.chest);
      rig.reach("arm" + side, "fore" + side, V(...p[side]).applyQuaternion(chest).add(from), V(...p[side + "k"]).applyQuaternion(chest));
      rig.spin("hand" + side, 0);
      if (rig.has("claw" + side)) rig.spin("claw" + side, -p.claw, 0, 0);
      const f = this.feet.feet[k], dx = (f.at.x - pos.x) / s, dz = (f.at.z - pos.z) / s, ankle = rig.rest["foot" + side].y;
      const to = V(dx * c - dz * sn, ankle + f.up / s, dx * sn + dz * c - 0.05), out = side === "L" ? 0.16 : -0.16;
      rig.reach("leg" + side, "shin" + side, to, V(knee.x + out, 0.1, knee.z));
      rig.at["foot" + side].copy(rig.offset["foot" + side]).applyQuaternion(rig.turn["shin" + side]).add(rig.at["shin" + side]);
      rig.turn["foot" + side].setFromEuler(new T.Euler(f.up > 0 ? 0.5 * Math.sin(f.swing * Math.PI * 1.6) * this.feet.going : 0, out * 0.6 + towards(this.yaw, f.yaw, 1) - this.yaw, 0, "YXZ"));
    }
  }

  /** The body falls over on its back, or on its face. */
  fall(p, way = -1) {
    const d = this.dead, down = rise(d, 0.05, 0.62), give = rise(d, 0, 0.35);
    this.model.rotation.x = way * 1.50 * down * down;
    this.model.position.set(0, 0.10 * down, way * -0.25 * down);
    return between(p, pose({ hips: [0, -0.10, -0.02, 0.1 * way, 0, 0.1], spine: [-0.15 * way, 0.1, 0], chest: [0.1, 0, 0.1], head: [0.3 * way, 0.5, 0.1], jaw: 0.4, R: [-0.30, -0.10, 0.12], L: [0.26, -0.24, 0.05], feet: [0.03, 0, -0.04, 0] }, p), give);
  }
}

const READY = pose({ hips: [0, -0.02, 0, 0.04, -0.28, 0], spine: [0.04, -0.05, 0], chest: [0.03, -0.08, 0], head: [-0.14, 0.36, 0], R: [-0.10, -0.22, 0.14], blade: [-0.30, 0.92, 0.22], L: [0.02, -0.19, 0.19], Lk: [0.8, -0.5, -0.3] });
const STROLL = pose({ hips: [0, -0.025, 0, 0.07, -0.08, 0], spine: [0.05, -0.02, 0], chest: [0.05, 0, 0], head: [-0.08, 0.08, 0], R: [-0.11, -0.27, 0.10], L: [0.05, -0.24, 0.16], blade: [-0.22, 0.52, 0.82], guard: [0.75, 0, 0.66] });
const BLOWS = [
  // down from the right shoulder
  [[0.17, pose({ hips: [0, -0.03, -0.06, -0.05, -0.55, 0], spine: [-0.05, -0.25, 0], chest: [-0.10, -0.30, 0.05], head: [0.05, 0.9, 0], R: [-0.15, 0.15, -0.09], blade: [0.10, 0.62, -0.78], L: [0.0, -0.13, 0.25] }, READY)],
    [0.27, pose({ hips: [0, -0.07, 0.22, 0.14, 0.18, 0], spine: [0.12, 0.22, 0], chest: [0.12, 0.30, 0], head: [0.0, -0.6, 0], R: [0.06, -0.04, 0.34], blade: [0.22, 0.12, 0.97], L: [0.12, -0.24, 0.05], feet: [0, 0.22, 0, 0.02] }, READY)],
    [0.36, pose({ hips: [0, -0.09, 0.24, 0.20, 0.34, 0], spine: [0.16, 0.30, 0], chest: [0.16, 0.36, 0], head: [-0.1, -0.85, 0], R: [0.20, -0.24, 0.20], blade: [0.86, -0.42, 0.28], L: [0.16, -0.26, -0.02], feet: [0, 0.22, 0, 0.02] }, READY)]],
  // back up from the left
  [[0.15, pose({ hips: [0, -0.08, 0.02, 0.10, 0.25, 0], spine: [0.12, 0.30, 0], chest: [0.10, 0.38, 0], head: [0, -0.8, 0], R: [0.20, -0.20, 0.18], blade: [0.90, -0.15, -0.20], L: [0.10, -0.22, 0.10] }, READY)],
    [0.26, pose({ hips: [0, -0.06, 0.20, 0.10, -0.10, 0], spine: [0.08, -0.05, 0], chest: [0.05, -0.08, 0], head: [0, 0.2, 0], R: [0.0, -0.02, 0.35], blade: [0.10, 0.20, 0.97], L: [0.12, -0.24, 0.05], feet: [0, 0.20, 0, 0.02] }, READY)],
    [0.36, pose({ hips: [0, -0.03, 0.20, 0.02, -0.45, 0], spine: [0, -0.22, 0], chest: [-0.05, -0.28, 0], head: [0, 0.85, 0], R: [-0.20, 0.10, 0.18], blade: [-0.72, 0.62, 0.30], L: [0.10, -0.22, 0.12], feet: [0, 0.20, 0, 0.02] }, READY)]],
  // straight through
  [[0.17, pose({ hips: [0, -0.06, -0.08, 0.04, -0.60, 0], spine: [0.02, -0.25, 0], chest: [0, -0.28, 0], head: [0, 0.95, 0], R: [-0.10, -0.10, -0.12], blade: [0.25, 0.05, 0.97], L: [0.0, -0.10, 0.26] }, READY)],
    [0.27, pose({ hips: [0, -0.10, 0.28, 0.18, 0.10, 0], spine: [0.14, 0.20, 0], chest: [0.10, 0.30, 0], head: [-0.1, -0.5, 0], R: [0.05, 0.0, 0.36], blade: [0.10, 0.02, 1.0], L: [0.16, -0.22, -0.05], feet: [0, 0.28, 0, 0.0] }, READY)],
    [0.37, pose({ hips: [0, -0.09, 0.26, 0.16, 0.08, 0], spine: [0.12, 0.18, 0], chest: [0.08, 0.26, 0], head: [-0.1, -0.4, 0], R: [0.03, -0.03, 0.34], blade: [0.10, 0.0, 1.0], L: [0.16, -0.22, -0.05], feet: [0, 0.28, 0, 0.0] }, READY)]],
];
const FLINCH = pose({ hips: [0, -0.03, -0.10, -0.12, -0.3, 0.03], spine: [-0.16, 0, 0], chest: [-0.12, 0.05, 0.06], head: [-0.25, 0.2, 0.1], L: [0.0, -0.08, 0.24], R: [-0.16, -0.22, 0.02], guard: [0.1, 0.1, 1] }, READY);
const STOOP = pose({ hips: [0, -0.20, 0.03, 0.30, -0.1, 0], spine: [0.38, 0, 0], chest: [0.32, 0.1, 0], head: [-0.15, 0.1, 0], L: [-0.04, -0.24, 0.26], R: [-0.16, -0.18, -0.10], blade: [-0.35, 0.5, -0.7], guard: [0.9, 0.3, 0.2] }, READY);
const PUSH = pose({ hips: [0, -0.04, 0.12, 0.14, 0.2, 0], spine: [0.08, 0.1, 0], chest: [0.05, 0.15, 0], head: [0, -0.3, 0], R: [0.04, 0.02, 0.34], blade: [-0.6, 0.75, 0.1], L: [0.02, -0.16, 0.20], feet: [0, 0.14, 0, 0] }, READY);
const CHEER = pose({ hips: [0, 0, 0, -0.04, 0, 0], spine: [-0.06, 0, 0], chest: [-0.08, 0, 0], head: [-0.22, 0, 0], R: [-0.10, 0.32, 0.08], blade: [-0.05, 0.98, 0.1], L: [0.14, -0.26, 0.05], Rk: [-0.8, 0.1, 0.1] }, READY);

export class Hero extends Walker {
  constructor(file, engraving, kit) {
    super(file, engraving, { light: 0.92 });
    this.high = 1.36;
    this.feet = new Feet(1.42, 0.15, 0.40);
    this.sword = new T.Mesh(kit.get("sword"), this.material);
    this.shieldMaterial = engraving.material({}, { ...this.uniforms, uLook: { value: new T.Vector4(0, 1, 0, 0) } });
    this.shield = new T.Mesh(kit.get("shield"), this.shieldMaterial);
    for (const o of [this.sword, this.shield]) { o.frustumCulled = false; o.renderOrder = -4; this.model.add(o); }
    this.sword.scale.setScalar(1.06);
    this.blow = 0;
    this.trail = [];
  }

  /** One blow. It lands after 0.27 seconds. */
  strike() { this.act("strike", 0.52, { keys: BLOWS[this.blow++ % BLOWS.length] }); }

  pose(dt, t, eye) {
    const go = this.feet.going, step = this.feet.phase * 2 * Math.PI, bob = -Math.cos(2 * (step - Math.PI * this.feet.duty)), breath = wave(t, 1.9), a = this.action;
    let p = between(READY, STROLL, go);
    const [side] = this.glance(eye);
    p = pose({
      hips: [p.hips[0] + 0.008 * wave(t, 0.7) * (1 - go), p.hips[1] + 0.004 * breath * (1 - go) + go * 0.026 * bob, p.hips[2], p.hips[3], p.hips[4] + go * 0.10 * Math.sin(step), p.hips[5] + go * 0.03 * Math.sin(step)],
      chest: [p.chest[0] - 0.018 * breath * (1 - go), p.chest[1] - go * 0.26 * Math.sin(step), p.chest[2]],
      head: [p.head[0], mix(p.head[1] + clamp(side, -0.8, 0.8), p.head[1] + go * 0.12 * Math.sin(step), go), 0],
      R: [p.R[0], p.R[1] + 0.006 * breath, p.R[2] - go * 0.07 * Math.sin(step)],
      L: [p.L[0], p.L[1] + 0.005 * breath, p.L[2] + go * 0.04 * Math.sin(step)],
    }, p);
    if (a?.name === "strike") p = through([[0, p], ...a.keys, [0.52, p]], a.t);
    if (a?.name === "stoop") p = through([[0, p], [0.14, STOOP], [0.22, STOOP], [0.40, p]], a.t);
    if (a?.name === "push") p = through([[0, p], [0.16, PUSH], [0.30, PUSH], [0.46, p]], a.t);
    if (a?.name === "cheer") p = through([[0, p], [0.35, CHEER], [a.seconds - 0.4, CHEER], [a.seconds, p]], a.t);
    const hurt = Math.max(rise(this.struck, 0, 0.05) - rise(this.struck, 0.10, 0.34), 0);
    if (hurt > 0 && a?.name !== "strike") p = between(p, FLINCH, hurt);
    if (this.dead) p = this.fall(p);
    this.bend(p, dt);
    this.#arm(p);
  }

  #arm(p) {
    const { rig } = this, chest = rig.turn.chest;
    // the sword turns the hand that holds it
    const dir = V(...p.blade).normalize().applyQuaternion(chest), grip = V(0, 0.86, 0.5).applyQuaternion(rig.turn.foreR);
    rig.turn.handR.setFromUnitVectors(grip.normalize(), dir).multiply(rig.turn.foreR);
    const at = V().copy(rig.at.foreR).add(rig.offset.handR.clone().applyQuaternion(rig.turn.foreR));
    this.sword.position.copy(at).add(rig.end.handR.clone().sub(rig.rest.handR).multiplyScalar(0.62).applyQuaternion(rig.turn.handR));
    let flat = V(0, 0, 1).applyQuaternion(chest).cross(dir);
    if (flat.lengthSq() < 0.04) flat = V(1, 0, 0).applyQuaternion(chest).cross(dir);
    flat.normalize();
    this.sword.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(V().crossVectors(dir, flat), dir, flat));
    // the shield hangs on his forearm but looks where he holds it
    const face = V(...p.guard).normalize().applyQuaternion(chest), up = V(0, 1, 0), right = up.clone().cross(face).normalize();
    this.shield.quaternion.setFromRotationMatrix(new T.Matrix4().makeBasis(right, V().crossVectors(face, right), face));
    this.shield.position.copy(rig.at.foreL).lerp(rig.at.handL, 0.62).addScaledVector(face, 0.045).add(V(0, 0.02, 0));
  }
}

// ---------------------------------------------------------------- the dead

const SHAMBLE = pose({ hips: [0, -0.03, 0, 0.06, 0, 0], spine: [0.12, 0, 0], chest: [0.12, 0, 0], head: [-0.16, 0, 0], jaw: 0.12, claw: 0.1, R: [-0.10, -0.35, 0.16], L: [0.12, -0.33, 0.20], Rk: [-0.8, -0.2, -0.5], Lk: [0.8, -0.2, -0.5] });
const REAR = pose({ hips: [0, -0.02, -0.07, -0.10, 0, 0], spine: [-0.16, 0, 0], chest: [-0.18, 0, 0], head: [0.05, 0, 0], jaw: 0.55, claw: 0.4, R: [-0.10, 0.20, 0.18], L: [0.12, 0.24, 0.16], Rk: [-1, 0, -0.2], Lk: [1, 0, -0.2] }, SHAMBLE);
const POUNCE = pose({ hips: [0, -0.12, 0.26, 0.28, 0, 0], spine: [0.22, 0, 0], chest: [0.22, 0, 0], head: [-0.42, 0, 0], jaw: 0.7, claw: 0.9, R: [0.02, -0.10, 0.40], L: [0.0, -0.05, 0.41], feet: [0, 0.24, 0, 0.02] }, SHAMBLE);
const RATTLE = pose({ hips: [0, -0.02, 0, 0.02, 0, 0], spine: [0.05, 0, 0], chest: [0.05, 0, 0], head: [0, 0, 0], jaw: 0.05, claw: 0.15, R: [-0.16, -0.30, 0.14], L: [0.14, -0.26, 0.20], Rk: [-0.8, -0.3, -0.5], Lk: [0.8, -0.3, -0.5] });
const CLAW = [pose({ hips: [0, -0.02, -0.06, -0.02, -0.5, 0], spine: [-0.05, -0.2, 0], chest: [-0.05, -0.3, 0], head: [0, 0.7, 0], jaw: 0.5, claw: 0.2, R: [-0.24, 0.20, -0.02], L: [0.10, -0.12, 0.28] }, RATTLE),
  pose({ hips: [0, -0.09, 0.26, 0.20, 0.3, 0], spine: [0.12, 0.2, 0], chest: [0.12, 0.35, 0], head: [-0.2, -0.6, 0], jaw: 0.6, claw: 0.7, R: [0.10, -0.12, 0.40], L: [0.22, -0.20, -0.02], feet: [0, 0.24, 0, 0.02] }, RATTLE)];

export class Zombie extends Walker {
  constructor(file, engraving) {
    super(file, engraving, { wash: "zombie", light: 1 });
    this.high = 1.34;
    this.stand = [[0.15, 0.03], [-0.17, -0.02]];
  }
  strike() { this.act("strike", 0.7); }
  pose(dt, t, eye) {
    const [side] = this.glance(eye), a = this.action, twitch = Math.max(wave(t, 0.9) * wave(t, 2.3, 1) - 0.55, 0) * 2;
    let p = pose({
      hips: [0.03 * wave(t, 0.8), -0.03 + 0.006 * wave(t, 1.6), 0, 0.06, 0.06 * wave(t, 0.5), 0.05 * wave(t, 0.8, 0.4)],
      spine: [0.12 + 0.03 * wave(t, 1.1), 0.05 * wave(t, 0.6), -0.05 * wave(t, 0.8)], chest: [0.12 + 0.02 * wave(t, 1.1, 1), 0.04 * wave(t, 0.9), -0.03 * wave(t, 0.8)],
      head: [-0.88 + 0.05 * wave(t, 0.7), 0.8 * side + 0.08 * wave(t, 0.4), 0.16 * wave(t, 0.45) + 0.5 * twitch], jaw: 0.14 + 0.08 * wave(t, 1.3) + 0.2 * twitch, claw: 0.15 + 0.15 * wave(t, 1.7),
      R: [-0.10 + 0.02 * wave(t, 0.9), -0.35 + 0.015 * wave(t, 1.3), 0.16 + 0.03 * wave(t, 0.8, 2)], L: [0.12, -0.33 + 0.02 * wave(t, 1.1, 1), 0.20 + 0.03 * wave(t, 0.7)],
    }, SHAMBLE);
    if (a?.name === "strike") p = through([[0, p], [0.24, REAR], [0.36, POUNCE], [0.46, POUNCE], [0.7, p]], a.t);
    const hurt = Math.max(rise(this.struck, 0, 0.05) - rise(this.struck, 0.12, 0.4), 0);
    if (hurt > 0) p = between(p, pose({ hips: [0.02, -0.04, -0.12, -0.2, 0.2, 0.05], spine: [-0.2, 0.1, 0], chest: [-0.15, 0.1, 0.1], head: [-0.3, 0.3, 0.3], jaw: 0.6, R: [-0.24, -0.2, 0.05], L: [0.26, -0.15, 0.1] }, SHAMBLE), hurt);
    if (this.dead) p = this.fall(p, -1);
    this.bend(p, dt);
  }
}

export class Skeleton extends Walker {
  constructor(file, engraving) {
    super(file, engraving);
    this.high = 1.34;
    this.stand = [[0.13, 0.04], [-0.13, -0.03]];
  }
  strike() { this.act("strike", 0.62); }
  die() {
    // every bone falls by itself
    const { rig } = this;
    this.heap = rig.order.map(([name], i) => {
      const long = rig.long[name] ?? 0.1, way = chance(i, 3, 1) * 6.28, far = 0.06 + 0.26 * chance(i, 5, 2) * (name === "head" ? 1.5 : 1), from = rig.at[name].clone();
      const lies = new T.Quaternion().setFromUnitVectors(rig.way[name], V(Math.cos(way * 2.7), 0.06 * chance(i, 7, 3), Math.sin(way * 2.7)));
      const to = V(from.x * 0.55 + far * Math.cos(way), name === "head" ? 0.045 : name === "chest" ? 0.07 : 0.022 + 0.05 * chance(i, 8, 4), from.z * 0.55 + far * Math.sin(way) - 0.05);
      return { name, from, to, a: rig.turn[name].clone(), b: name === "head" ? new T.Quaternion().setFromEuler(new T.Euler(-0.5, way, 0.7)) : name === "chest" ? new T.Quaternion().setFromEuler(new T.Euler(1.35, way, 0.2)) : lies, wait: 0.02 + 0.22 * (1 - from.y / 1.3) * chance(i, 9, 5), long };
    });
    return super.die();
  }
  pose(dt, t, eye) {
    if (this.heap) {
      for (const h of this.heap) {
        const s = Math.max(this.dead - h.wait, 0), drop = Math.max(h.from.y - h.to.y, 0.01), fall = Math.sqrt((2 * drop) / 7.5), k = clamp(s / fall);
        const after = Math.max(s - fall, 0), hop = after > 0 && after < 0.22 ? 0.05 * Math.sin((after / 0.22) * Math.PI) * Math.min(drop, 1) : 0, slide = ease(Math.min(s / (fall + 0.18), 1));
        const at = V(mix(h.from.x, h.to.x, slide), h.from.y - drop * k * k + hop, mix(h.from.z, h.to.z, slide));
        this.rig.loose(h.name, at, h.a.clone().slerp(h.b, slide));
      }
      return;
    }
    const [side] = this.glance(eye), a = this.action, tilt = wave(t, 0.6) > 0.75 ? 0.3 : 0;
    this.tilt = mix(this.tilt ?? 0, tilt, 1 - Math.exp(-dt * 9));
    let p = pose({
      hips: [0.018 * wave(t, 1.1), -0.02 + 0.008 * Math.abs(wave(t, 1.1)), 0, 0.02, 0.10 * wave(t, 0.55), 0.03 * wave(t, 1.1)],
      spine: [0.05, 0.05 * wave(t, 0.55, 1), -0.03 * wave(t, 1.1)], chest: [0.05 + 0.02 * wave(t, 1.3), 0.06 * wave(t, 0.7), -0.03 * wave(t, 1.1, 0.5)],
      head: [-0.16, 0.85 * side, this.tilt], jaw: 0.05 + 0.16 * Math.max(wave(t, 17), 0) * (wave(t, 0.7) > 0.6 ? 1 : 0), claw: 0.15 + 0.12 * wave(t, 2.1),
      R: [-0.16, -0.30 + 0.02 * wave(t, 1.1), 0.14 + 0.03 * wave(t, 0.8)], L: [0.14, -0.26 + 0.02 * wave(t, 1.1, 1), 0.20 + 0.03 * wave(t, 0.9, 1)],
    }, RATTLE);
    if (a?.name === "strike") p = through([[0, p], [0.22, CLAW[0]], [0.33, CLAW[1]], [0.42, CLAW[1]], [0.62, p]], a.t);
    const hurt = Math.max(rise(this.struck, 0, 0.04) - rise(this.struck, 0.10, 0.36), 0);
    if (hurt > 0) p = between(p, pose({ hips: [0, -0.03, -0.12, -0.15, -0.2, 0.05], spine: [-0.2, -0.1, 0], chest: [-0.2, -0.2, 0.12], head: [-0.4, 0.4, 0.4], jaw: 0.7, R: [-0.32, -0.08, 0.02], L: [0.30, -0.12, 0.05] }, RATTLE), hurt);
    this.bend(p, dt);
  }
}

// ---------------------------------------------------------------- the others

const EYEBALL = new T.SphereGeometry(1, 32, 24);

export class Bat extends Figure {
  constructor(file, engraving) {
    super(file, engraving, { light: 1.25, scale: 0.86 });
    this.high = 1.12;
    this.up = 0.52;
  }
  get body() { return [0.20, 1.04, 0.38]; }
  strike() { this.act("strike", 0.6); }
  pose(dt, t, eye) {
    const { rig, model } = this, a = this.action, s = a?.name === "strike" ? a.t : -1;
    const dive = s < 0 ? 0 : rise(s, 0.10, 0.30) - rise(s, 0.36, 0.6), back = s < 0 ? 0 : rise(s, 0, 0.1) - rise(s, 0.12, 0.24), hurt = Math.max(1 - this.struck / 0.45, 0);
    const down = this.dead ? Math.min(this.dead / 0.42, 1) ** 2 : 0, beat = t * 17.5, flap = this.dead ? mix(Math.sin(beat), -0.7, down) : Math.sin(beat), late = this.dead ? -0.6 : Math.sin(beat - 1.1);
    model.position.set(0.05 * wave(t, 1.3) * (1 - down), mix(this.up + 0.05 * wave(t, 2.1) - 0.035 * flap + 0.10 * back - 0.12 * dive, 0.09, down), 0.52 * dive - 0.10 * back - 0.22 * hurt * (1 - down));
    model.rotation.set(mix(-0.10 - 0.35 * back + 0.5 * dive - 0.5 * hurt, -1.45, down), this.dead ? 2.6 * down : 0.05 * wave(t, 0.9), 0.06 * wave(t, 1.3, 1) + 0.3 * hurt);
    rig.root("body", 0, 0, 0);
    const [side] = this.glance(eye, 0.6), open = mix(0.12 + 0.10 * Math.max(wave(t, 3.1), 0), 0.75, Math.max(dive, back, hurt));
    rig.spin("head", 0.12 - 0.3 * dive, 0.7 * side, 0.08 * wave(t, 1.7));
    rig.spin("jaw", open - 0.25);
    for (const [k, n] of [[1, "L"], [-1, "R"]]) {
      rig.spin("ear" + n, 0.10 * wave(t, 5.3, k), 0, k * 0.08 * wave(t, 4.1, 1 + k));
      rig.spin("wing" + n, 0.12 * late, k * (0.25 * late + 0.5 * down), k * (0.12 + 0.62 * flap));
      rig.spin("wing2" + n, 0, k * (-0.15 + 0.25 * late - 1.0 * down), k * (0.05 + 0.55 * late));
      rig.spin("foot" + n, 0.5 + 0.2 * wave(t, 3, k) - 0.6 * dive, 0, 0);
    }
  }
}

export class Slime extends Figure {
  constructor(file, engraving, red = false) {
    super(file, engraving, { wash: red ? "red" : "green", light: red ? 0.70 : 0.72, scale: red ? 1.10 : 1.0 });
    this.high = red ? 0.66 : 0.60;
    this.wide = red ? 0.36 : 0.32;
    this.red = red;
    // the eyes of the ogre, set over the blank ones of the sculpture
    this.lids = { uFace: { value: V(0, 0, 1) }, uShut: { value: 0 } };
    this.eyes = [[0.095, 0.352, 0.143], [-0.099, 0.350, 0.143]].map(([x, y, z]) => {
      const ball = new T.Mesh(EYEBALL, engraving.shader(EYE_VERTEX, EYE_FRAGMENT, {}, { ...this.uniforms, ...this.lids }));
      ball.position.set(x, y, z).sub(this.rig.rest.top);
      ball.scale.setScalar(0.0905);
      ball.frustumCulled = false;
      this.rig.bones.top.add(ball);
      return ball;
    });
  }
  strike() { this.act("strike", 0.62); }
  pose(dt, t, eye) {
    const { rig, model } = this, a = this.action, s = a?.name === "strike" ? a.t : -1;
    // it squats, leaps and lands; whatever it loses in height it gains in width
    let tall = 1 + 0.045 * wave(t, 2.6) + 0.015 * wave(t, 5.9), hop = 0, on = 0;
    if (s >= 0) {
      tall *= mix(1, 0.66, rise(s, 0, 0.13) - rise(s, 0.13, 0.20)) * mix(1, 1.30, rise(s, 0.14, 0.24) - rise(s, 0.28, 0.36)) * mix(1, 0.72, rise(s, 0.46, 0.52) - rise(s, 0.52, 0.62));
      on = rise(s, 0.15, 0.32) - rise(s, 0.34, 0.50);
      hop = Math.sin(Math.PI * clamp((s - 0.14) / 0.36)) * 0.30;
    }
    if (this.struck < 0.8) tall *= 1 - 0.30 * Math.exp(-this.struck * 6) * Math.cos(this.struck * 24);
    if (this.dead) {
      const d = this.dead;
      tall = mix(mix(1.25, 0.10, rise(d, 0.04, 0.30)), 0.07, rise(d, 0.3, 1));
    }
    const wide = this.dead ? mix(1, 1.5, rise(this.dead, 0.04, 0.4)) : 1 / Math.sqrt(tall);
    model.scale.set(this.scale * wide, this.scale * tall, this.scale * wide);
    model.position.set(0, hop, 0.52 * on);
    const [side] = this.glance(eye, 1.2);
    rig.root("base", 0, 0, 0, 0, 0.35 * side, 0);
    rig.spin("top", 0.06 * wave(t, 1.7) + 0.35 * on, 0.45 * side, 0.07 * wave(t, 2.2, 1));
    // they follow whoever comes near, and dart about when nobody does
    const near = eye && eye.distanceTo(this.group.position) < 4.5, dart = Math.floor(t * 0.7), blink = (t * 0.31) % 1 > 0.965 ? 1 : 0;
    const to = near ? [0.45 * side, 0.02] : [0.7 * (chance(dart, 1, 5) - 0.5), 0.4 * (chance(dart, 2, 5) - 0.5)];
    this.gaze = (this.gaze ?? [0, 0]).map((g, i) => mix(g, to[i], 1 - Math.exp(-dt * 12)));
    this.eyes.forEach((e, i) => { e.rotation.set(this.gaze[1] - 0.12, this.gaze[0] + (i ? 0.10 : -0.10), 0, "YXZ"); e.visible = !this.dead || this.dead < 0.16; });
    this.lids.uShut.value = blink;
    const s2 = Math.sin(this.yaw + 0.8 * side), c2 = Math.cos(this.yaw + 0.8 * side);
    this.lids.uFace.value.set(s2, 0.10, c2).normalize();
  }
}

export class Elder extends Figure {
  constructor(file, engraving) {
    super(file, engraving, { light: 1.05 });
    this.high = 1.22;
  }
  pose(dt, t, eye) {
    const { rig } = this, [side] = this.glance(eye, 0.75), breath = wave(t, 1.5), talk = this.talking ? 1 : 0;
    this.side = mix(this.side ?? 0, side, 1 - Math.exp(-dt * 2.5));
    rig.root("base", 0, 0, 0);
    rig.spin("spine", 0.03 + 0.015 * breath, 0.10 * this.side, 0.015 * wave(t, 0.6));
    rig.spin("chest", 0.02 * breath, 0.12 * this.side, 0);
    rig.spin("head", 0.08 + 0.04 * wave(t, 0.8) + talk * 0.06 * wave(t, 7), 0.75 * this.side, 0.05 * wave(t, 0.5) + talk * 0.04 * wave(t, 3.1));
    rig.spin("beard", -0.04 * wave(t, 0.8, -0.8) + talk * 0.10 * Math.max(wave(t, 9), 0), -0.10 * this.side, 0.04 * wave(t, 0.9));
    rig.root("staff", 0, 0, 0);
  }
}

export class Merchant extends Figure {
  constructor(file, engraving) {
    super(file, engraving, { light: 0.88 });
    this.high = 1.18;
    this.wide = 0.34;
  }
  pose(dt, t, eye) {
    const { rig } = this, [side] = this.glance(eye, 0.8), rub = Math.max(wave(t, 0.55), -0.2) + 0.2, talk = this.talking ? 1 : 0;
    this.side = mix(this.side ?? 0, side, 1 - Math.exp(-dt * 3.5));
    rig.root("base", 0, 0, 0);
    rig.spin("spine", 0.02 * wave(t, 1.8), 0.12 * this.side, 0.03 * wave(t, 0.9));
    rig.spin("chest", 0.03 + 0.025 * wave(t, 1.8, 0.5), 0.10 * this.side, -0.02 * wave(t, 0.9));
    rig.spin("head", 0.05 + 0.05 * wave(t, 1.1) + talk * 0.08 * wave(t, 8), 0.8 * this.side + 0.10 * wave(t, 0.5), 0.10 * wave(t, 0.8));
    rig.spin("hands", 0.05 * wave(t, 6.4) * rub, 0.16 * wave(t, 6.4, 0.6) * rub, 0.14 * wave(t, 6.4) * rub);
    rig.spin("sack", 0.04 * wave(t, 0.9, -1), 0, 0.05 * wave(t, 0.9, -0.8));
    rig.spin("keys", 0.05 * wave(t, 1.8, 1), 0, 0.10 * wave(t, 1.9));
  }
}

/** Who stands behind which name of the game: the sculpture, and how it behaves. */
export const KINDS = { greenSlime: ["slime", (f, e) => new Slime(f, e)], redSlime: ["slime", (f, e) => new Slime(f, e, true)], bat: ["bat", (f, e) => new Bat(f, e)], skeleton: ["skeleton", (f, e) => new Skeleton(f, e)], zombie: ["zombie", (f, e) => new Zombie(f, e)], man: ["oldman", (f, e) => new Elder(f, e)], woman: ["merchant", (f, e) => new Merchant(f, e)] };
