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
assert.equal(engine.hp, 38931109, `Expected 38,931,109 HP, got ${engine.hp}`);
assert.equal(engine.lv, 72, `Expected LV 72, got ${engine.lv}`);
assert.equal(engine.atk, 1052, `Expected ATK 1052, got ${engine.atk}`);
assert.equal(engine.def, 1465, `Expected DEF 1465, got ${engine.def}`);
assert.equal(engine.agi, 20, `Expected AGI 20, got ${engine.agi}`);
assert.equal(engine.money, 48, `Expected Money 48, got ${engine.money}`);
assert.equal(engine.exp, 10, `Expected EXP 10, got ${engine.exp}`);
assert.equal(engine.won, true, 'Expected won === true');
assert.equal(engine.ending, '贤者之证（最高血量）');
assert.equal(engine.shop3fTimes, 161, 'Expected 3F shop times === 161');
assert.equal(engine.shopB5fTimes, 156, 'Expected B5F shop times === 156');

// Verify cached Phase jumps (cold + warm) AND Copy-on-Write snapshot immutability!
const gCtrl = new OptimalPathGuide(engine, guide, decodedRoute);
const tCold0 = performance.now();
for (const p of guide.phases) {
  gCtrl.jumpToPhase(p.id);
  assert.equal(engine.hp, p.startHp, `Cold Phase ${p.id + 1} jump HP mismatch`);
}
const dtCold = (performance.now() - tCold0).toFixed(2);

const tWarm0 = performance.now();
for (const p of guide.phases) {
  gCtrl.jumpToPhase(p.id);
  assert.equal(engine.hp, p.startHp, `Warm Phase ${p.id + 1} jump HP mismatch`);
}
const dtWarm = (performance.now() - tWarm0).toFixed(2);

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

// Verify Brave (勇者之证) & Tyrant (霸者之证) exact 0-HP parity routes!
for (const cfg of [
  { file: 'route_brave.json', hp: 120360, lv: 78, atk: 1077, def: 1156, agi: 15, money: 91, exp: 10, ending: '勇者之证（最高血量）' },
  { file: 'route_tyrant.json', hp: 40825, lv: 78, atk: 1310, def: 1021, agi: 15, money: 29, exp: 13, ending: '霸者之证（最高血量）' },
]) {
  const fp = path.join(dataDir, cfg.file);
  if (!fs.existsSync(fp)) continue;
  const r = JSON.parse(fs.readFileSync(fp, 'utf8'));
  const t1 = performance.now();
  const eng = new MagicTowerEngine(gameData);
  eng.recordUndo = false;
  let k = 1;
  while (k < r.length) {
    const c = eng.applyRouteAction(r, k);
    assert(c > 0, `${cfg.file}: stalled at action ${k} (${r[k]})`);
    k += c;
  }
  const ms = (performance.now() - t1).toFixed(1);
  assert.equal(eng.won, true, `${cfg.file}: expected won === true`);
  assert.equal(eng.hp, cfg.hp, `${cfg.file}: HP mismatch (got ${eng.hp}, expected ${cfg.hp})`);
  assert.equal(eng.lv, cfg.lv, `${cfg.file}: LV mismatch`);
  assert.equal(eng.atk, cfg.atk, `${cfg.file}: ATK mismatch`);
  assert.equal(eng.def, cfg.def, `${cfg.file}: DEF mismatch`);
  assert.equal(eng.agi, cfg.agi, `${cfg.file}: AGI mismatch`);
  assert.equal(eng.money, cfg.money, `${cfg.file}: money mismatch`);
  assert.equal(eng.exp, cfg.exp, `${cfg.file}: EXP mismatch`);
  assert.equal(eng.ending, cfg.ending, `${cfg.file}: ending mismatch (got ${eng.ending})`);
  console.log(`PASS! ${cfg.file} (${r.length} actions) verified in ${ms} ms -> HP=${eng.hp.toLocaleString()} | LV=${eng.lv} | ATK=${eng.atk} | DEF=${eng.def} | AGI=${eng.agi} | Ending=${eng.ending}`);
}
