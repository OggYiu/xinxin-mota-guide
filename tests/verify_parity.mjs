import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { MagicTowerEngine } from '../js/engine.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const dataDir = path.resolve(__dirname, '..', 'data');

const gameData = JSON.parse(fs.readFileSync(path.join(dataDir, 'game_data.json'), 'utf8'));
const route = JSON.parse(fs.readFileSync(path.join(dataDir, 'route_optimal.json'), 'utf8'));
const guide = JSON.parse(fs.readFileSync(path.join(dataDir, 'guide_steps.json'), 'utf8'));

console.log(`Loaded game_data (${gameData.floorIds.length} floors), route (${route.length} actions), guide (${guide.steps.length} macro-steps, ${guide.phases.length} phases).`);

const t0 = performance.now();
const engine = new MagicTowerEngine(gameData);
engine.recordUndo = false;

let i = 1;
let stepIdx = 0;
while (i < route.length) {
  const consumed = engine.applyRouteAction(route, i);
  assert(consumed > 0, `Stalled at action ${i}`);
  i += consumed;

  // Verify guide step boundary snapshots match JS engine bit-for-bit!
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

// Also test Jump-to-Phase replayToAction speed & accuracy for all 8 phases
const tJump0 = performance.now();
for (const p of guide.phases) {
  engine.replayToAction(route, p.startAction);
  assert.equal(engine.hp, p.startHp, `Phase ${p.id + 1} jump HP mismatch: got ${engine.hp}, expected ${p.startHp}`);
}
const dtJump = (performance.now() - tJump0).toFixed(1);

console.log(`PASS! 0-HP discrepancy verified across all ${route.length} actions & ${guide.steps.length} macro-steps in ${dt} ms!`);
console.log(`  Final: HP=${engine.replayToAction(route, route.length) && engine.hp.toLocaleString()} | LV=${engine.lv} | ATK=${engine.atk} | DEF=${engine.def} | AGI=${engine.agi} | $${engine.money} | EXP=${engine.exp} | Ending=${engine.ending}`);
console.log(`  All 8 Phase jumps verified in ${dtJump} ms total (~${(dtJump / 8).toFixed(1)} ms/jump)!`);
