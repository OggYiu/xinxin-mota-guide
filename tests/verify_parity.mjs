import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { MagicTowerEngine } from '../js/engine.js';
import { expandGuideData, OptimalPathGuide } from '../js/guide.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const dataDir = path.resolve(__dirname, '..', 'data');

const gameData = JSON.parse(fs.readFileSync(path.join(dataDir, 'game_data.json'), 'utf8'));
const rawRoute = JSON.parse(fs.readFileSync(path.join(dataDir, 'route_optimal.json'), 'utf8'));
const rawGuide = JSON.parse(fs.readFileSync(path.join(dataDir, 'guide_steps.json'), 'utf8'));

const { guideData: guide, routeActions: decodedRoute } = expandGuideData(rawGuide, gameData);
assert.deepEqual(decodedRoute, rawRoute, 'Compact RLE route must decode 100% identically to route_optimal.json!');

console.log(`Loaded game_data (${gameData.floorIds.length} floors), RLE route (${decodedRoute.length} actions), guide (${guide.steps.length} macro-steps, ${guide.phases.length} phases).`);

const t0 = performance.now();
const engine = new MagicTowerEngine(gameData);
engine.recordUndo = false;

let i = 1;
let stepIdx = 0;
while (i < decodedRoute.length) {
  const consumed = engine.applyRouteAction(decodedRoute, i);
  assert(consumed > 0, `Stalled at action ${i}`);
  i += consumed;

  while (stepIdx < guide.steps.length && guide.steps[stepIdx].endIdx === i) {
    const st = guide.steps[stepIdx];
    const exp = st.stats;
    assert.equal(engine.hp, exp.hp, `HP mismatch at step ${stepIdx} (${st.title}) act=${i}`);
    assert.equal(engine.lv, exp.lv, `LV mismatch at step ${stepIdx}`);
    assert.equal(engine.atk, exp.atk, `ATK mismatch at step ${stepIdx}`);
    assert.equal(engine.def, exp.def, `DEF mismatch at step ${stepIdx}`);
    assert.equal(engine.agi, exp.agi, `AGI mismatch at step ${stepIdx}`);
    assert.equal(engine.money, exp.money, `Money mismatch at step ${stepIdx}`);
    assert.equal(engine.exp, exp.exp, `EXP mismatch at step ${stepIdx}`);
    assert.equal(engine.proofLv, exp.plv, `ProofLv mismatch at step ${stepIdx}`);
    stepIdx += 1;
  }
}
const dt = (performance.now() - t0).toFixed(1);

assert.equal(stepIdx, guide.steps.length, 'Did not validate every guide step');
assert.equal(engine.hp, 41688615, `Expected 41,688,615 HP, got ${engine.hp}`);
assert.equal(engine.lv, 75, `Expected LV 75, got ${engine.lv}`);
assert.equal(engine.atk, 1051, `Expected ATK 1051, got ${engine.atk}`);
assert.equal(engine.def, 1492, `Expected DEF 1492, got ${engine.def}`);
assert.equal(engine.agi, 20, `Expected AGI 20, got ${engine.agi}`);
assert.equal(engine.money, 45, `Expected Money 45, got ${engine.money}`);
assert.equal(engine.exp, 10, `Expected EXP 10, got ${engine.exp}`);
assert.equal(engine.won, true, 'Expected won === true');
assert.equal(engine.ending, '贤者之证（最高血量）');
assert.equal(engine.shop3fTimes, 163, 'Expected 3F shop times === 163');
assert.equal(engine.shopB5fTimes, 156, 'Expected B5F shop times === 156');

// Verify cached Phase jumps (cold + warm), 0 false-alarm guardrails, AND Copy-on-Write snapshot immutability!
const gCtrl = new OptimalPathGuide(engine, guide, decodedRoute);
const tCold0 = performance.now();
for (const p of guide.phases) {
  gCtrl.jumpToPhase(p.id);
  assert.equal(engine.hp, p.startHp, `Cold Phase ${p.id + 1} jump HP mismatch`);
  const gr = gCtrl.evaluateGuardrail();
  assert.equal(gr.status, 'ok', `Guardrail false alarm at Phase ${p.id + 1} start: ${gr.detail}`);
}
const dtCold = (performance.now() - tCold0).toFixed(2);

const tWarm0 = performance.now();
for (const p of guide.phases) {
  gCtrl.jumpToPhase(p.id);
  assert.equal(engine.hp, p.startHp, `Warm Phase ${p.id + 1} jump HP mismatch`);
}
const dtWarm = (performance.now() - tWarm0).toFixed(2);

// Verify zero guardrail false alarms across EVERY macro-step of the Sage champion route!
gCtrl.jumpToPhase(0);
for (let si = 0; si < guide.steps.length; si++) {
  const gr = gCtrl.evaluateGuardrail();
  assert.equal(gr.status, 'ok', `Guardrail false alarm before Sage step ${si + 1} (${guide.steps[si].title}): ${gr.detail}`);
  gCtrl.executeNextStep();
}
assert.equal(engine.hp, 41688615, 'executeNextStep full walkthrough HP mismatch');

// Verify Copy-on-Write snapshot does NOT mutate cached Phase 1 when hero plays & mutates tiles!
gCtrl.jumpToPhase(0);
assert.equal(engine.getBlock('main0', 6, 7), 68);
gCtrl.executeNextStep(); // opens steelDoor at main0(6,7)
assert.equal(engine.getBlock('main0', 6, 7), 0);
gCtrl.jumpToPhase(0); // restore Phase 1 -> steelDoor MUST be back!
assert.equal(engine.getBlock('main0', 6, 7), 68, 'CoW snapshot was mutated!');

console.log(`PASS! 0-HP discrepancy verified across all ${decodedRoute.length} actions & ${guide.steps.length} macro-steps in ${dt} ms!`);
console.log(`  Final: HP=${engine.replayToAction(decodedRoute, decodedRoute.length) && engine.hp.toLocaleString()} | LV=${engine.lv} | ATK=${engine.atk} | DEF=${engine.def} | AGI=${engine.agi} | $${engine.money} | EXP=${engine.exp} | Ending=${engine.ending}`);
console.log(`  All 8 Phase jumps: cold=${dtCold} ms total, warm=${dtWarm} ms total (~${(dtWarm / 8).toFixed(3)} ms/jump)!`);

// Verify Brave (勇者之证) & Tyrant (霸者之证) compact GUI guides + 8-phase jumps + exact 0-HP parity!
for (const cfg of [
  { key: 'brave', routeFile: 'route_brave.json', guideFile: 'guide_brave.json', hp: 125675, lv: 81, atk: 1087, def: 1161, agi: 15, money: 172, exp: 20, ending: '勇者之证（最高血量）' },
  { key: 'tyrant', routeFile: 'route_tyrant.json', guideFile: 'guide_tyrant.json', hp: 46862, lv: 79, atk: 1313, def: 1031, agi: 15, money: 100, exp: 13, ending: '霸者之证（最高血量）' },
]) {
  const rp = path.join(dataDir, cfg.routeFile);
  const gp = path.join(dataDir, cfg.guideFile);
  if (!fs.existsSync(rp) || !fs.existsSync(gp)) continue;
  const rawR = JSON.parse(fs.readFileSync(rp, 'utf8'));
  const rawG = JSON.parse(fs.readFileSync(gp, 'utf8'));
  const { guideData: gd, routeActions: decR } = expandGuideData(rawG, gameData);
  assert.deepEqual(decR, rawR, `${cfg.guideFile}: RLE route mismatch vs ${cfg.routeFile}`);

  const t1 = performance.now();
  const eng = new MagicTowerEngine(gameData);
  eng.recordUndo = false;
  let k = 1;
  let sIdx = 0;
  while (k < decR.length) {
    const c = eng.applyRouteAction(decR, k);
    assert(c > 0, `${cfg.routeFile}: stalled at action ${k} (${decR[k]})`);
    k += c;
    while (sIdx < gd.steps.length && gd.steps[sIdx].endIdx === k) {
      const exp = gd.steps[sIdx].stats;
      assert.equal(eng.hp, exp.hp, `${cfg.guideFile}: HP mismatch at step ${sIdx}`);
      assert.equal(eng.lv, exp.lv, `${cfg.guideFile}: LV mismatch at step ${sIdx}`);
      assert.equal(eng.atk, exp.atk, `${cfg.guideFile}: ATK mismatch at step ${sIdx}`);
      assert.equal(eng.def, exp.def, `${cfg.guideFile}: DEF mismatch at step ${sIdx}`);
      assert.equal(eng.agi, exp.agi, `${cfg.guideFile}: AGI mismatch at step ${sIdx}`);
      sIdx += 1;
    }
  }
  const ms = (performance.now() - t1).toFixed(1);
  assert.equal(sIdx, gd.steps.length, `${cfg.guideFile}: did not validate all macro-steps`);
  assert.equal(eng.won, true, `${cfg.routeFile}: expected won === true`);
  assert.equal(eng.hp, cfg.hp, `${cfg.routeFile}: HP mismatch (got ${eng.hp}, expected ${cfg.hp})`);
  assert.equal(eng.lv, cfg.lv, `${cfg.routeFile}: LV mismatch`);
  assert.equal(eng.atk, cfg.atk, `${cfg.routeFile}: ATK mismatch`);
  assert.equal(eng.def, cfg.def, `${cfg.routeFile}: DEF mismatch`);
  assert.equal(eng.agi, cfg.agi, `${cfg.routeFile}: AGI mismatch`);
  assert.equal(eng.money, cfg.money, `${cfg.routeFile}: money mismatch`);
  assert.equal(eng.exp, cfg.exp, `${cfg.routeFile}: EXP mismatch`);
  assert.equal(eng.ending, cfg.ending, `${cfg.routeFile}: ending mismatch (got ${eng.ending})`);

  // Verify hot-swap loadRoute + all 8 Phase jumps!
  gCtrl.loadRoute(gd, decR, cfg.key);
  for (const p of gd.phases) {
    gCtrl.jumpToPhase(p.id);
    assert.equal(engine.hp, p.startHp, `${cfg.guideFile}: Phase ${p.id + 1} jump HP mismatch`);
  }
  console.log(`PASS! ${cfg.guideFile} (${decR.length} actions, ${gd.steps.length} steps, 8 phases) verified in ${ms} ms -> HP=${eng.hp.toLocaleString()} | LV=${eng.lv} | ATK=${eng.atk} | DEF=${eng.def} | Ending=${eng.ending}`);
}
