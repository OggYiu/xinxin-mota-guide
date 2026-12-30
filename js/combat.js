// Exact 1:1 port of 新新魔塔 Ver 1.1 Speedy Mode deterministic Markov-chain combat simulator
// Verified 0-HP discrepancy across all 57 floors (41,688,615 HP champion route).

export function jsRound(x) {
  return Math.floor(x + 0.5);
}

export function calcBase(atk, defense, thresh) {
  if (atk > defense) return atk - defense;
  if (atk >= defense - thresh && atk <= defense) return 1;
  return 0;
}

export function hasSpecial(sp, code) {
  if (sp === null || sp === undefined) return false;
  if (typeof sp === 'number') return sp === code;
  if (Array.isArray(sp)) return sp.includes(code);
  return false;
}

export const SPECIAL_LABELS = {
  3: { name: '坚固', desc: '防御不低于勇士攻击-1', color: '#94a3b8' },
  4: { name: '2连击', desc: '每回合攻击2次', color: '#f97316' },
  5: { name: '3连击', desc: '每回合攻击3次', color: '#f97316' },
  6: { name: '多连击', desc: '每回合多次攻击', color: '#ef4444' },
  12: { name: '中毒', desc: '战后中毒（每步-5血，且阻止衰弱）', color: '#22c55e' },
  13: { name: '衰弱', desc: '战后衰弱（攻防敏减半）', color: '#a855f7' },
  28: { name: '高暴击', desc: '拥有极高暴击概率', color: '#eab308' },
  29: { name: '先攻', desc: '战斗开始时怪物先手攻击', color: '#f43f5e' },
  30: { name: '魔攻', desc: '无视勇士防御力（魔法护符可减其防御）', color: '#38bdf8' },
  31: { name: '铁壁', desc: '防御不低于勇士攻击', color: '#94a3b8' },
  32: { name: '免疫反伤', desc: '免疫霸者反伤效果', color: '#fb7185' },
  33: { name: '免疫破防', desc: '免疫霸者破防效果', color: '#fb7185' },
  34: { name: '重生', desc: '击败后会复活为更低阶灵体', color: '#c084fc' },
  35: { name: '模仿', desc: '攻击力不低于勇士攻击力', color: '#f59e0b' },
  36: { name: '秒杀', desc: '0伤害直接击杀', color: '#34d399' },
  37: { name: '暗黑魔盾', desc: '魔攻且免疫魔法护符减防', color: '#818cf8' },
};

export function getEnemySpecialTags(enemy) {
  const sp = enemy.special;
  const codes = Array.isArray(sp) ? sp : (typeof sp === 'number' && sp > 0 ? [sp] : []);
  const tags = [];
  for (const c of codes) {
    if (c === 6 && enemy.n) {
      tags.push({ name: `${enemy.n}连击`, desc: `每回合攻击${enemy.n}次`, color: '#ef4444' });
    } else if (SPECIAL_LABELS[c]) {
      tags.push(SPECIAL_LABELS[c]);
    }
  }
  return tags;
}

/**
 * Exact expected HP loss in Speedy Mode (negative value = net HP GAIN via Sage emblem!).
 * Returns null if the hero cannot damage the monster (unbreakable).
 */
export function calcDamage(
  enemy,
  hAtk,
  hDef,
  hAgi,
  hCri,
  atkCrit,
  defCrit,
  emblemType,
  emblemLevel,
  hasAmulet = false,
  hMdef = 0
) {
  hAtk = Math.max(0, Math.trunc(hAtk));
  hDef = Math.max(0, Math.trunc(hDef));
  hMdef = Math.max(0, Math.trunc(hMdef));
  hAgi = Math.max(0, Math.trunc(hAgi));
  hCri = Math.max(0, Math.trunc(hCri));
  atkCrit = Math.max(0, Math.trunc(atkCrit));
  defCrit = Math.max(0, Math.trunc(defCrit));

  const sp = enemy.special;
  if (hasSpecial(sp, 36)) return 0;

  const mHp = Math.trunc(enemy.hp);
  let mAtk = Math.trunc(enemy.atk);
  let mDef = Math.trunc(enemy.def);

  if (hasSpecial(sp, 3) && mDef < hAtk) mDef = hAtk - 1;
  if (hasSpecial(sp, 31) && mDef < hAtk) mDef = hAtk;
  if (hasSpecial(sp, 35)) mAtk = Math.max(mAtk, hAtk);

  const isMagic = hasSpecial(sp, 30);
  const isSolid = hasSpecial(sp, 31);
  const isBoss1 = hasSpecial(sp, 32);
  const isBoss2 = hasSpecial(sp, 33);
  const isBoss3 = hasSpecial(sp, 37);
  const isFirst = hasSpecial(sp, 29);

  if (isMagic && hasAmulet && !isBoss3) {
    mDef -= Math.min(mDef, jsRound(hDef / 3.0));
  }

  let K = 1;
  if (hasSpecial(sp, 4)) K = 2;
  if (hasSpecial(sp, 5)) K = 3;
  if (hasSpecial(sp, 6)) K = Math.trunc(enemy.n || 4);

  const p = Math.min(1.0, Math.max(0.0, ((enemy.agi || 0) + 1) / 100.0));
  const q = Math.min(1.0, Math.max(0.0, ((enemy.cri || 0) + 1) / 100.0));
  const u = Math.min(1.0, Math.max(0.0, (hAgi + 1) / 100.0));
  const v = Math.min(1.0, Math.max(0.0, (hCri + 1) / 100.0));

  const H = mHp;
  let expDmg = 0.0;

  if (!emblemType || (emblemType === 'brave' && emblemLevel === 1)) {
    const heroBase = calcBase(hAtk, mDef, atkCrit);
    if (heroBase <= 0) return null;
    const M = Math.ceil(H / heroBase);
    const effHDef = isMagic ? 0 : hDef;
    const monsterBase = calcBase(mAtk, effHDef, defCrit);
    const monsterDmgPerTurn = K * monsterBase * (1.0 - u) * (1.0 + q);
    const expectedTurns =
      (1.0 / ((1.0 - p) * (1.0 + v) * (1.0 + v))) *
        (M * (1.0 + v) + v * (1.0 - Math.pow(-v, M))) -
      1.0;
    expDmg = monsterDmgPerTurn * expectedTurns;
  } else if (emblemType === 'sage') {
    const heroBase = calcBase(hAtk, mDef, atkCrit);
    if (heroBase <= 0) return null;
    const M = Math.ceil(H / heroBase);
    const effHDef = isMagic ? 0 : hDef;
    const monsterBase = calcBase(mAtk, effHDef, defCrit);

    if (!isMagic && monsterBase === 0 && hAtk > mDef) {
      const p1 = 1.0 - 0.16 * (1.0 - u);
      let heal;
      if (emblemLevel === 1) heal = 0.61 * u * jsRound(mAtk / 5.0);
      else if (emblemLevel === 2) heal = 0.81 * u * jsRound(mAtk / 5.0);
      else heal = u * jsRound(mAtk / 5.0);

      const dmgPerTurn = -heal / p1;
      const F = new Float64Array(M + 1);
      const p1K = Math.pow(p1, K);
      const c1 = p1 / (1.0 - p1);
      for (let m = 1; m <= M; m++) {
        const A = p * p1K;
        let B = p * (p1K * -c1 + c1);
        if (m >= 2) {
          B += (1.0 - p) * (1.0 - v) * (p1K * (F[m - 1] - c1) + c1);
        }
        if (m >= 3) {
          B += (1.0 - p) * v * (p1K * (F[m - 2] - c1) + c1);
        }
        F[m] = B / (1.0 - A);
      }
      expDmg = dmgPerTurn * F[M];
    } else {
      let dmgPerTurn = monsterBase * (1.0 - u) * (1.0 + q);
      let evHeal = 0.0;
      let enHeal = 0.0;
      if (emblemLevel === 1) {
        evHeal = 0.61 * u * jsRound(mAtk / 5.0);
      } else if (emblemLevel === 2) {
        evHeal = 0.81 * u * jsRound(mAtk / 5.0);
        if (monsterBase > 0 && !isMagic) {
          enHeal = (1.0 - u) * 0.11 * (50.0 * (1.0 + q) + 14.5);
        }
      } else {
        evHeal = u * jsRound(mAtk / 5.0);
        if (monsterBase > 0 && !isMagic) {
          enHeal = (1.0 - u) * 0.31 * (50.0 * (1.0 + q) + 14.5);
        } else if (isMagic) {
          enHeal = (1.0 - u) * 0.21 * (100.0 * (1.0 + q) + mAtk + 9.5);
        }
      }
      dmgPerTurn = (dmgPerTurn - evHeal - enHeal) * K;
      const expectedTurns =
        (1.0 / ((1.0 - p) * (1.0 + v) * (1.0 + v))) *
          (M * (1.0 + v) + v * (1.0 - Math.pow(-v, M))) -
        1.0;
      expDmg = dmgPerTurn * expectedTurns;
    }
  } else if (emblemType === 'brave') {
    const heroBase = calcBase(hAtk, mDef, atkCrit);
    if (heroBase <= 0) return null;
    const effHDef = isMagic ? 0 : hDef;
    const monsterBase = calcBase(mAtk, effHDef, defCrit);
    const monsterDmgPerTurn = K * monsterBase * (1.0 - u) * (1.0 + q);
    const qq = [0, 0, 0, 0, 0];
    const mm = [0, 0, 0, 0, 0];
    if (emblemLevel === 3 && hDef < mAtk && !isSolid) {
      const extra = jsRound(hDef / 4.0);
      qq[0] = p; mm[0] = 0;
      qq[1] = (1.0 - p) * (1.0 - v) * 0.84; mm[1] = heroBase;
      qq[2] = (1.0 - p) * (1.0 - v) * 0.16; mm[2] = heroBase + extra;
      qq[3] = (1.0 - p) * v * 0.84; mm[3] = heroBase * 2;
      qq[4] = (1.0 - p) * v * 0.16; mm[4] = (heroBase + extra) * 2;
    } else {
      qq[0] = p; mm[0] = 0;
      qq[1] = (1.0 - p) * (1.0 - v); mm[1] = heroBase;
      qq[2] = (1.0 - p) * v; mm[2] = heroBase * 2;
    }
    const F = new Float64Array(H + 1);
    const G = new Float64Array(H + 1);
    for (let h = 1; h <= H; h++) {
      let A = 0.0, B = 1.0, C = 0.0, D = 1.0;
      for (let i = 0; i < 5; i++) {
        if (mm[i] === 0) {
          A += qq[i];
          C -= qq[i];
        } else {
          const nh = h > mm[i] ? h - mm[i] : 0;
          B += qq[i] * F[nh];
          D -= qq[i] * G[nh];
        }
      }
      F[h] = B / (1.0 - A);
      G[h] = D / (1.0 - C);
    }
    const expectedTurns = (F[H] + G[H]) / 2.0 - 1.0;
    expDmg = monsterDmgPerTurn * expectedTurns;
  } else if (emblemType === 'tyrant') {
    const lvl = emblemLevel;
    const qq = [0, 0, 0, 0, 0];
    const mm = [0, 0, 0, 0, 0];
    if (lvl === 3 && !isBoss2) {
      const ddp = 0.11;
      const reduction = jsRound(mDef / 1.3);
      const b0 = calcBase(hAtk, mDef, atkCrit);
      const b1 = calcBase(hAtk, mDef - reduction, atkCrit);
      qq[0] = p; mm[0] = 0;
      qq[1] = (1.0 - p) * (1.0 - v) * (1.0 - ddp); mm[1] = b0;
      qq[2] = (1.0 - p) * (1.0 - v) * ddp; mm[2] = b1;
      qq[3] = (1.0 - p) * v * (1.0 - ddp); mm[3] = b0 * 2;
      qq[4] = (1.0 - p) * v * ddp; mm[4] = b1 * 2;
    } else {
      const b0 = calcBase(hAtk, mDef, atkCrit);
      qq[0] = p; mm[0] = 0;
      qq[1] = (1.0 - p) * (1.0 - v); mm[1] = b0;
      qq[2] = (1.0 - p) * v; mm[2] = b0 * 2;
    }
    const orig = calcBase(mAtk, hDef, defCrit);
    let counterProb, overBodyProb, counter, counterBig, nnCounter;
    if (lvl === 1) {
      counterProb = 0.06; overBodyProb = 0.0;
      counter = jsRound(orig / 2.0); counterBig = counter; nnCounter = orig;
    } else if (lvl === 2) {
      counterProb = 0.11; overBodyProb = 0.11;
      counter = orig; counterBig = orig; nnCounter = jsRound(orig / 2.0);
    } else {
      counterProb = 0.16; overBodyProb = 0.16;
      if (isBoss1) {
        counter = 0; counterBig = 0; nnCounter = 0;
      } else {
        counter = jsRound(mAtk / 3.0);
        counterBig = jsRound(mAtk / 2.0);
        nnCounter = jsRound(orig / 3.0);
      }
    }
    if (mm.every((x) => x === 0) && (counter === 0 || isMagic)) return null;

    if (!isMagic) {
      const pp = [0, 0, 0, 0, 0, 0];
      const nn = [0, 0, 0, 0, 0, 0];
      pp[0] = u; nn[0] = 0;
      pp[1] = (1.0 - u) * counterProb; nn[1] = nnCounter;
      pp[2] = (1.0 - u) * (1.0 - q) * (1.0 - counterProb) * (1.0 - overBodyProb); nn[2] = orig;
      pp[3] = (1.0 - u) * (1.0 - q) * (1.0 - counterProb) * overBodyProb; nn[3] = calcBase(mAtk, hDef * 2, defCrit);
      pp[4] = (1.0 - u) * q * (1.0 - counterProb) * (1.0 - overBodyProb); nn[4] = orig * 2;
      pp[5] = (1.0 - u) * q * (1.0 - counterProb) * overBodyProb; nn[5] = nn[3] * 2;

      const E_no = (pp[0] * nn[0] + pp[2] * nn[2] + pp[3] * nn[3] + pp[4] * nn[4] + pp[5] * nn[5]) / (1.0 - pp[1]);
      const E_co = nn[1];
      const F = Array.from({ length: K + 2 }, () => new Float64Array(H + 1));
      const G = Array.from({ length: K + 2 }, () => new Float64Array(H + 1));
      const A = new Float64Array(K + 2);
      const B = new Float64Array(K + 2);
      const C = new Float64Array(K + 2);
      const D = new Float64Array(K + 2);

      for (let h = 1; h <= H; h++) {
        A.fill(0); B.fill(0);
        for (let j = 0; j < 5; j++) {
          if (mm[j] === 0) A[1] += qq[j];
          else B[1] += qq[j] * F[1][h > mm[j] ? h - mm[j] : 0];
        }
        for (let i = 1; i <= K; i++) {
          if (h > counterBig) {
            if (counter === 0) {
              A[i + 1] += pp[1] * A[i];
              B[i + 1] += pp[1] * A[i];
            } else {
              B[i + 1] += pp[1] * A[i] * (F[i + 1][h - counter] + 1.0);
            }
          }
          A[i + 1] += (1.0 - pp[1]) * A[i];
          B[i + 1] += B[i];
        }
        F[0][h] = B[K + 1] / (1.0 - A[K + 1]);
        F[K + 1][h] = F[0][h];
        for (let i = K; i >= 1; i--) {
          if (h > counterBig) {
            F[i][h] = pp[1] * (F[i + 1][h - counter] + 1.0) + (1.0 - pp[1]) * F[i + 1][h];
          } else {
            F[i][h] = (1.0 - pp[1]) * F[i + 1][h];
          }
        }

        C.fill(0); D.fill(0);
        for (let j = 0; j < 5; j++) {
          if (mm[j] === 0) C[1] += qq[j];
          else D[1] += qq[j] * G[1][h > mm[j] ? h - mm[j] : 0];
        }
        for (let i = 1; i <= K; i++) {
          if (h > counterBig) {
            if (counter === 0) C[i + 1] += pp[1] * C[i];
            else D[i + 1] += pp[1] * C[i] * G[i + 1][h - counter];
          }
          C[i + 1] += (1.0 - pp[1]) * C[i];
          D[i + 1] += D[i] + (1.0 - pp[1]) * C[i];
        }
        G[0][h] = D[K + 1] / (1.0 - C[K + 1]);
        G[K + 1][h] = G[0][h];
        for (let i = K; i >= 1; i--) {
          if (h > counterBig) {
            G[i][h] = pp[1] * G[i + 1][h - counter] + (1.0 - pp[1]) * (G[i + 1][h] + 1.0);
          } else {
            G[i][h] = (1.0 - pp[1]) * (G[i + 1][h] + 1.0);
          }
        }
      }
      expDmg = isFirst ? (E_no * G[1][H] + E_co * F[1][H]) : (E_no * G[0][H] + E_co * F[0][H]);
    } else {
      const monsterBase = calcBase(mAtk, 0, defCrit);
      const monsterDmgPerTurn = monsterBase * (1.0 - u) * (1.0 + q) * K;
      const F = new Float64Array(H + 1);
      for (let h = 1; h <= H; h++) {
        let A = 0.0, B = 1.0;
        for (let i = 0; i < 5; i++) {
          if (mm[i] === 0) A += qq[i];
          else B += qq[i] * F[h > mm[i] ? h - mm[i] : 0];
        }
        F[h] = B / (1.0 - A);
      }
      expDmg = monsterDmgPerTurn * (F[H] - 1.0);
    }
  }

  let damage = expDmg - hMdef;
  if (hasSpecial(sp, 22)) damage += enemy.damage || 0;
  return jsRound(damage);
}
