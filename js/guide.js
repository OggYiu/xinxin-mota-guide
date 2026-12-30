// Interactive Optimal Path Guide Controller (41,688,615 HP Sage Lv3 Champion Route)
// Features:
// - Compact v2 guide_steps.json + RLE route decoder (<1ms startup, 3.5x smaller download)
// - Lazy-cached Phase 1-8 state snapshots (<0.1ms instant Phase jump & step seek!)
// - Memoized getCanvasTarget() (0 BFS allocations during 60fps idle rendering!)
// - Live Stat Window Guardrails, Step Forward, Auto-Play (1x / 2x / 5x)

const RLE_DIR = { u: 'up', d: 'down', l: 'left', r: 'right' };

export function decodeRleRoute(rleStr, floorIds, shopIds) {
  const out = [];
  const parts = rleStr.split(',');
  for (let i = 0; i < parts.length; i++) {
    const tok = parts[i];
    if (!tok) continue;
    const c0 = tok[0];
    if (c0 === 'u' || c0 === 'd' || c0 === 'l' || c0 === 'r') {
      const dir = RLE_DIR[c0];
      const n = tok.length > 1 ? parseInt(tok.slice(1), 10) : 1;
      for (let k = 0; k < n; k++) out.push(dir);
    } else if (c0 === 'c') {
      out.push(`choices:${tok.slice(1)}`);
    } else if (c0 === 'f') {
      out.push(`fly:${floorIds[parseInt(tok.slice(1), 10)]}`);
    } else if (c0 === 's') {
      out.push(`shop:${shopIds[parseInt(tok.slice(1), 10)]}`);
    } else if (c0 === 't') {
      out.push(`turn:${RLE_DIR[tok[1]]}`);
    } else if (tok === 'k1') {
      out.push('key:49');
    } else if (tok === 'k2') {
      out.push('key:50');
    } else if (tok === 'n') {
      out.push('no');
    }
  }
  return out;
}

export function expandGuideData(raw, gameData) {
  if (raw.v !== 2) {
    return { guideData: raw, routeActions: null };
  }
  const floorIds = gameData.floorIds;
  const kindIds = raw.kindIds;
  const routeActions = decodeRleRoute(raw.rleRoute, floorIds, raw.shopIds);
  const steps = new Array(raw.steps.length);

  for (let i = 0; i < raw.steps.length; i++) {
    const t = raw.steps[i];
    const kind = kindIds[t[1]];
    const floor = floorIds[t[5]];
    const x = t[6];
    const y = t[7];
    const hpDelta = t[8];
    const title = t[9];
    const refId = t[10];
    const st = t[11];
    const ftitle = gameData.floors[floor]?.title || floor;

    let detail = `${ftitle} (${x},${y})`;
    if (kind === 'battle' && refId && gameData.enemies[refId]) {
      const en = gameData.enemies[refId];
      const sgn = hpDelta >= 0 ? `+${hpDelta.toLocaleString()}` : hpDelta.toLocaleString();
      detail = `${ftitle} (${x},${y}) · HP ${sgn} · +$${en.money} / +${en.exp} EXP`;
    } else if (kind === 'item' && hpDelta) {
      detail = `${ftitle} (${x},${y}) · HP ${hpDelta > 0 ? '+' : ''}${hpDelta.toLocaleString()}`;
    } else if (kind === 'shop') {
      detail = refId === '1'
        ? `目标 LV ${st[1]} · ATK ${st[2]} · DEF ${st[3]}`
        : `${ftitle} (${x},${y}) · 开启快捷商店`;
    } else if (kind === 'tool') {
      detail = refId === 'keydoor'
        ? `${ftitle} (${x},${y}) · 暗墙/血网转黄门（剩余 ${st[11]}）`
        : `${ftitle} (${x},${y}) · 怪物变为绿色史莱姆`;
    }

    steps[i] = {
      id: i,
      phase: t[0],
      kind,
      major: t[2] === 1,
      startIdx: t[3],
      endIdx: t[4],
      floor,
      x,
      y,
      hpDelta,
      title,
      detail,
      enemyId: kind === 'battle' ? refId : undefined,
      itemId: kind === 'item' ? refId : undefined,
      doorId: kind === 'door' ? refId : undefined,
      tool: kind === 'tool' ? refId : undefined,
      hasShopOps: kind === 'shop' && refId === '1',
      stats: {
        hp: st[0],
        lv: st[1],
        atk: st[2],
        def: st[3],
        agi: st[4],
        money: st[5],
        exp: st[6],
        plv: st[7],
        yk: st[8],
        bk: st[9],
        rk: st[10],
        kd: st[11],
      },
    };
  }

  return {
    guideData: { meta: raw.meta, phases: raw.phases, steps },
    routeActions,
  };
}

export class OptimalPathGuide {
  constructor(engine, guideData, routeActions) {
    this.engine = engine;
    this.guide = guideData;
    this.route = routeActions;
    this.emblemKey = guideData?.meta?.emblem || 'sage';

    this.stepIdx = 0;       // current macro-step index in guide.steps
    this.actionIdx = 1;     // current atomic action cursor in route actions
    this.synced = true;     // true when engine state matches route[0..actionIdx]
    this.autoPlaying = false;
    this.stepAnimating = false;
    this.smoothPlayback = true;
    this.speed = 1;         // 1 | 2 | 5
    this.filterMajorOnly = false;
    this._autoTimer = null;
    this._stepTimer = null;
    this._stepTargetEndIdx = null;
    this._lastShopSig = '';
    this._onUpdate = null;

    // Lazy-cached exact snapshots for Phases 0..7 (<0.1ms instant Phase jump!)
    this._phaseSnapCache = new Map();
    // Memoized getCanvasTarget() result to avoid 60fps BFS recomputation
    this._targetCacheKey = '';
    this._targetCacheVal = null;
  }

  loadRoute(guideData, routeActions, emblemKey = null) {
    this.autoPlaying = false;
    this.stepAnimating = false;
    clearTimeout(this._autoTimer);
    clearTimeout(this._stepTimer);
    this._autoTimer = null;
    this._stepTimer = null;
    this._stepTargetEndIdx = null;
    this._lastShopSig = '';
    this.guide = guideData;
    this.route = routeActions;
    this.emblemKey = emblemKey || guideData?.meta?.emblem || 'sage';
    this.stepIdx = 0;
    this.actionIdx = 1;
    this.synced = true;
    this._phaseSnapCache.clear();
    this._targetCacheKey = '';
    this._targetCacheVal = null;
    this.notify();
  }

  setUpdateCallback(fn) {
    this._onUpdate = fn;
  }

  notify() {
    if (this._onUpdate) this._onUpdate();
  }

  get currentStep() {
    return this.guide.steps[this.stepIdx] || null;
  }

  get currentPhase() {
    const st = this.currentStep;
    const pid = st ? st.phase : this.guide.phases.length - 1;
    return this.guide.phases[pid];
  }

  reset() {
    this.stopAutoPlay();
    this.stepIdx = 0;
    this.actionIdx = 1;
    this.synced = true;
    this._targetCacheKey = '';
    this.notify();
  }

  /**
   * Populate phase snapshot cache up to targetPhaseId in ONE forward replay pass (~5ms total once).
   */
  _ensurePhaseCached(targetPhaseId) {
    if (this._phaseSnapCache.has(targetPhaseId)) return;
    const prevRecord = this.engine.recordUndo;
    const prevCb = this.engine.onEvent;
    this.engine.recordUndo = false;
    this.engine.onEvent = null;
    try {
      // Resume from highest already-cached phase <= targetPhaseId!
      let highestCached = -1;
      for (let p = targetPhaseId - 1; p >= 0; p--) {
        if (this._phaseSnapCache.has(p)) {
          highestCached = p;
          break;
        }
      }
      let curAction;
      if (highestCached >= 0) {
        this.engine.restore(this._phaseSnapCache.get(highestCached));
        curAction = this.guide.phases[highestCached].startAction;
      } else {
        this.engine.reset();
        curAction = 1;
        this._phaseSnapCache.set(0, this.engine.snapshot());
      }

      for (let p = Math.max(1, highestCached + 1); p <= targetPhaseId; p++) {
        const stopAt = this.guide.phases[p].startAction;
        while (curAction < stopAt) {
          const consumed = this.engine.applyRouteAction(this.route, curAction);
          if (consumed <= 0) break;
          curAction += consumed;
        }
        this._phaseSnapCache.set(p, this.engine.snapshot());
      }
    } finally {
      this.engine.recordUndo = prevRecord;
      this.engine.onEvent = prevCb;
    }
  }

  /**
   * Jump immediately (<0.1ms warm!) to the start of any Phase (0..7).
   */
  jumpToPhase(phaseId) {
    const phase = this.guide.phases[phaseId];
    if (!phase) return;
    this.stopAutoPlay();
    this._ensurePhaseCached(phaseId);
    this.engine.restore(this._phaseSnapCache.get(phaseId));
    this.stepIdx = phase.startStep;
    this.actionIdx = phase.startAction;
    this.synced = true;
    this._targetCacheKey = '';
    this.engine.lastMessage = `已跳转至 ${phase.shortTitle} · 第 ${phase.startStep + 1} 步：${this.currentStep.title}`;
    this.notify();
  }

  /**
   * Jump to the exact verified state right before macro-step `targetStepIdx`,
   * resuming from the nearest cached Phase snapshot instead of action 1!
   */
  jumpToStep(targetStepIdx) {
    this.stopAutoPlay();
    const clamped = Math.max(0, Math.min(this.guide.steps.length - 1, targetStepIdx));
    const step = this.guide.steps[clamped];
    const phase = this.guide.phases[step.phase];

    this._ensurePhaseCached(step.phase);
    this.engine.restore(this._phaseSnapCache.get(step.phase));

    let curAction = phase.startAction;
    if (curAction < step.startIdx) {
      const prevRecord = this.engine.recordUndo;
      const prevCb = this.engine.onEvent;
      this.engine.recordUndo = false;
      this.engine.onEvent = null;
      try {
        while (curAction < step.startIdx) {
          const consumed = this.engine.applyRouteAction(this.route, curAction);
          if (consumed <= 0) break;
          curAction += consumed;
        }
      } finally {
        this.engine.recordUndo = prevRecord;
        this.engine.onEvent = prevCb;
      }
    }

    this.stepIdx = clamped;
    this.actionIdx = step.startIdx;
    this.synced = true;
    this._targetCacheKey = '';
    this.engine.lastMessage = `已跳转至 ${phase.shortTitle} · 第 ${clamped + 1} 步：${step.title}`;
    this.notify();
  }

  executeNextStep() {
    this.stopStepAnimation();
    if (this.engine.won || this.stepIdx >= this.guide.steps.length) {
      this.stopAutoPlay();
      return false;
    }
    const step = this.guide.steps[this.stepIdx];
    if (!this.synced) {
      this.jumpToStep(this.stepIdx);
    }
    const prevRecord = this.engine.recordUndo;
    this.engine.pushUndo();
    this.engine.recordUndo = false;
    try {
      while (this.actionIdx < step.endIdx) {
        const consumed = this.engine.applyRouteAction(this.route, this.actionIdx);
        if (consumed <= 0) break;
        this.actionIdx += consumed;
      }
    } finally {
      this.engine.recordUndo = prevRecord;
    }
    this.stepIdx = Math.min(this.guide.steps.length, this.stepIdx + 1);
    this._targetCacheKey = '';
    this.notify();
    return true;
  }

  _runOneAtomicAction() {
    const e = this.engine;
    const rawAct = this.route[this.actionIdx];
    const prevFloor = e.floor;
    const prevShop = e.activeShop;
    const prevMoney = e.money;
    const prevExp = e.exp;
    const prevHp = e.hp;
    const prevItemsSum =
      e.items.yellowKey + e.items.blueKey + e.items.redKey + e.items.greenKey +
      e.items.keydoor + e.items.knife;

    const prevRecord = e.recordUndo;
    e.recordUndo = false;
    let consumed = 0;
    try {
      consumed = e.applyRouteAction(this.route, this.actionIdx);
      if (consumed > 0) {
        this.actionIdx += consumed;
        while (this.stepIdx < this.guide.steps.length && this.actionIdx >= this.guide.steps[this.stepIdx].endIdx) {
          this.stepIdx++;
        }
      }
    } finally {
      e.recordUndo = prevRecord;
    }
    if (consumed <= 0) return { consumed: 0, beat: 'walk' };

    // Classify atomic action for crisp, readable beat pauses (no skipped tiles!)
    let beat = 'walk';
    if (rawAct.startsWith('fly:')) {
      this._lastShopSig = '';
      beat = 'fly';
    } else if (e.floor !== prevFloor) {
      this._lastShopSig = '';
      const isPortal = e.floor.startsWith('MOTA') || prevFloor.startsWith('MOTA');
      beat = isPortal ? 'portal' : 'stair';
    } else if (prevShop && rawAct.startsWith('choices:')) {
      if (e.activeShop === prevShop) {
        const sig = `${prevShop}:${rawAct}`;
        beat = sig === this._lastShopSig ? 'shop_buy_repeat' : 'shop_buy_first';
        this._lastShopSig = sig;
      } else {
        this._lastShopSig = '';
        beat = 'instant'; // leaving shop
      }
    } else if (rawAct.startsWith('turn:') || rawAct.startsWith('shop:')) {
      beat = 'instant';
    } else if (rawAct === 'key:49' || rawAct === 'key:50') {
      this._lastShopSig = '';
      beat = 'tool';
    } else {
      this._lastShopSig = '';
      const curItemsSum =
        e.items.yellowKey + e.items.blueKey + e.items.redKey + e.items.greenKey +
        e.items.keydoor + e.items.knife;
      if (e.money > prevMoney || e.exp > prevExp) {
        beat = 'battle';
      } else if (e.hp > prevHp + 500 || curItemsSum !== prevItemsSum) {
        beat = 'item';
      }
    }
    return { consumed, beat };
  }

  _delayForBeat(beat) {
    const s = this.speed;
    if (!this.smoothPlayback) {
      if (beat === 'instant') return 12;
      return s === 5 ? 16 : s === 2 ? 36 : 75;
    }
    switch (beat) {
      case 'instant': return 16;
      case 'fly': return s === 5 ? 150 : s === 2 ? 300 : 540;
      case 'portal': return s === 5 ? 130 : s === 2 ? 250 : 440;
      case 'stair': return s === 5 ? 70 : s === 2 ? 140 : 260;
      case 'shop_buy_first': return s === 5 ? 72 : s === 2 ? 150 : 270;
      case 'shop_buy_repeat': return s === 5 ? 20 : s === 2 ? 48 : 95;
      case 'tool': return s === 5 ? 55 : s === 2 ? 115 : 210;
      case 'battle': return s === 5 ? 28 : s === 2 ? 68 : 135;
      case 'item': return s === 5 ? 24 : s === 2 ? 56 : 110;
      default: return s === 5 ? 20 : s === 2 ? 48 : 95;
    }
  }

  getWalkDurationMs() {
    return this.speed === 5 ? 20 : this.speed === 2 ? 46 : 88;
  }

  /**
   * Smoothly walk tile-by-tile through the current macro-step (for Space / "下一步" button).
   * Pressing again while animating fast-finishes the remainder of that step immediately!
   */
  animateNextStep() {
    if (this.autoPlaying) this.stopAutoPlay();
    if (!this.smoothPlayback) return this.executeNextStep();

    // Second tap while already animating -> cleanly fast-finish the active macro-step
    if (this.stepAnimating && this._stepTargetEndIdx !== null) {
      clearTimeout(this._stepTimer);
      this._stepTimer = null;
      const targetEnd = this._stepTargetEndIdx;
      this.stepAnimating = false;
      this._stepTargetEndIdx = null;
      const prevRecord = this.engine.recordUndo;
      this.engine.recordUndo = false;
      try {
        while (this.actionIdx < targetEnd && this.actionIdx < this.route.length && !this.engine.won) {
          const consumed = this.engine.applyRouteAction(this.route, this.actionIdx);
          if (consumed <= 0) break;
          this.actionIdx += consumed;
          while (this.stepIdx < this.guide.steps.length && this.actionIdx >= this.guide.steps[this.stepIdx].endIdx) {
            this.stepIdx++;
          }
        }
      } finally {
        this.engine.recordUndo = prevRecord;
      }
      this._targetCacheKey = '';
      this.notify();
      return true;
    }

    if (this.engine.won || this.stepIdx >= this.guide.steps.length) return false;
    if (!this.synced) {
      this.jumpToStep(this.stepIdx);
    }

    const step = this.guide.steps[this.stepIdx];
    this.engine.pushUndo();
    this.stepAnimating = true;
    this._stepTargetEndIdx = step.endIdx;
    this._lastShopSig = '';
    this._stepTick();
    return true;
  }

  _stepTick() {
    if (!this.stepAnimating) return;
    const targetEnd = this._stepTargetEndIdx;
    if (this.engine.won || targetEnd === null || this.actionIdx >= targetEnd || this.actionIdx >= this.route.length) {
      this.stepAnimating = false;
      this._stepTargetEndIdx = null;
      this._targetCacheKey = '';
      this.notify();
      return;
    }

    const { consumed, beat } = this._runOneAtomicAction();
    this._targetCacheKey = '';
    this.notify();

    if (consumed <= 0 || this.engine.won || this.actionIdx >= targetEnd || this.actionIdx >= this.route.length) {
      this.stepAnimating = false;
      this._stepTargetEndIdx = null;
      this.notify();
      return;
    }

    const delayMs = this._delayForBeat(beat);
    this._stepTimer = setTimeout(() => this._stepTick(), delayMs);
  }

  stopStepAnimation() {
    this.stepAnimating = false;
    this._stepTargetEndIdx = null;
    clearTimeout(this._stepTimer);
    this._stepTimer = null;
  }

  _autoTick() {
    if (!this.autoPlaying) return;
    if (this.engine.won || this.actionIdx >= this.route.length) {
      this.stopAutoPlay();
      this.notify();
      return;
    }
    if (!this.synced) {
      const target = Math.min(this.stepIdx, this.guide.steps.length - 1);
      this.jumpToStep(target);
      this.autoPlaying = true;
    }

    // Strictly 1 atomic action per tick (even at 5x) so hero NEVER skips tiles!
    const { consumed, beat } = this._runOneAtomicAction();
    this._targetCacheKey = '';
    this.notify();

    if (consumed <= 0 || this.engine.won || this.actionIdx >= this.route.length) {
      this.stopAutoPlay();
      this.notify();
      return;
    }

    const delayMs = this._delayForBeat(beat);
    this._autoTimer = setTimeout(() => this._autoTick(), delayMs);
  }

  startAutoPlay(speed = this.speed) {
    this.stopStepAnimation();
    this.speed = speed;
    if (this.engine.won) return;
    this.autoPlaying = true;
    this._lastShopSig = '';
    clearTimeout(this._autoTimer);
    this._autoTick();
    this.notify();
  }

  stopAutoPlay() {
    this.autoPlaying = false;
    clearTimeout(this._autoTimer);
    this._autoTimer = null;
    this.stopStepAnimation();
    this.notify();
  }

  setSpeed(speed) {
    this.speed = speed;
    this.notify();
  }

  onManualAction() {
    this.stopStepAnimation();
    this.synced = false;
    this._targetCacheKey = '';
    const st = this.currentStep;
    if (!st) {
      this.notify();
      return;
    }

    let completed = false;
    const e = this.engine;
    if (st.kind === 'battle' || st.kind === 'item' || st.kind === 'door') {
      const b = e.getBlock(st.floor, st.x, st.y);
      const info = e.getBlockInfo(b);
      if (st.kind === 'battle') completed = info.id !== st.enemyId;
      else if (st.kind === 'item') completed = info.id !== st.itemId;
      else if (st.kind === 'door') completed = info.id !== st.doorId;
    } else if (st.kind === 'tool') {
      const b = e.getBlock(st.floor, st.x, st.y);
      const info = e.getBlockInfo(b);
      if (st.tool === 'keydoor') completed = info.id === 'yellowDoor' || b === 0;
      if (st.tool === 'knife') completed = info.id === 'greenSlime' || b === 0;
    } else if (st.kind === 'shop') {
      if (!st.hasShopOps) {
        const firstShop = st.title.includes('3F') ? 'moneyShop3F' :
          st.title.includes('B5F') ? 'moneyShopB5F' :
          st.title.includes('7F') ? 'expShop7F' :
          st.title.includes('B7F') ? 'expShopB7F' :
          st.title.includes('收购') ? 'keyAcquirer' :
          st.title.includes('随意门') ? 'doorShop' : 'keyShop';
        completed = e.shopsVisited.has(firstShop);
      } else {
        completed =
          e.atk >= st.stats.atk &&
          e.def >= st.stats.def &&
          e.lv >= st.stats.lv &&
          e.items.keydoor >= st.stats.kd &&
          e.items.yellowKey >= st.stats.yk &&
          e.items.blueKey >= st.stats.bk;
      }
    } else if (st.kind === 'npc') {
      if (st.stats.plv > 0 && e.proofLv >= st.stats.plv && (st.title.includes('贤者') || st.title.includes('勇者') || st.title.includes('霸者'))) completed = true;
      else if (st.title.includes('黄金色羽根') && e.items.fly > 0) completed = true;
      else if (st.title.includes('神秘之钥') && e.items.magicKey > 0) completed = true;
      else if (st.title.includes('B3F 阶梯') && e.npcb2times >= 2) completed = true;
      else if (st.title.includes('10×随意门') && e.getBlock('base7', 4, 8) === 0) completed = true;
      else if (st.title.includes('加速之翼') && e.getBlock(st.floor, st.x, st.y) === 0) completed = true;
      else if (st.title.includes('锄头') && e.items.pickaxe === 0 && e.getBlock('main2', 6, 2) === 0) completed = true;
      else if (st.title.includes('解毒') && !e.poison) completed = true;
      else if (st.title.includes('10F 密道开关') && e.flag10f) completed = true;
      else if (st.title.includes('打听 10F') && e.npcb17times > 0) completed = true;
      else if (st.title.includes('假公主剧情') && e.removedEvents.has('main20:6,2')) completed = true;
      else if (st.title.includes('自己') && e.getBlock('MOTA5', 6, 10) !== 126) completed = true;
      else if (e.getBlock(st.floor, st.x, st.y) === 0) completed = true;
    } else if (st.kind === 'victory') {
      completed = e.won;
    }

    if (completed && this.stepIdx < this.guide.steps.length - 1) {
      this.stepIdx += 1;
    }
    this.notify();
  }

  /**
   * Memoized On-Canvas Target (x, y, path, badge, color) — ZERO BFS cost on repeated 60fps frames!
   */
  getCanvasTarget() {
    const st = this.currentStep;
    if (!st) return null;
    const e = this.engine;
    const cacheKey = `${e.floor}|${e.x},${e.y}|${this.stepIdx}|${e.mapVersion}|${e.items.fly}|${e.poison}`;
    if (this._targetCacheKey === cacheKey) {
      return this._targetCacheVal;
    }

    const kindColors = {
      battle: '#4ade80',
      item: '#38bdf8',
      shop: '#fbbf24',
      door: '#f59e0b',
      tool: '#e879f9',
      npc: '#f472b6',
      victory: '#fde047',
    };
    const kindBadges = {
      battle: st.hpDelta > 0 ? '贤者吸血' : '击杀',
      item: '拾取',
      shop: '商店',
      door: '开门',
      tool: st.tool === 'keydoor' ? '随意门(1)' : '神剑(2)',
      npc: '对话',
      victory: '通关！',
    };

    let result = null;
    if (st.kind === 'shop' && st.hasShopOps && e.canUseQuickShop()) {
      result = { x: e.x, y: e.y, path: [], badge: '按G快捷商店', color: '#fbbf24', isFlyHint: false };
    } else if (st.floor === e.floor) {
      const path = e.findFloorPath(st.x, st.y, true);
      result = {
        x: st.x,
        y: st.y,
        path: path || [],
        badge: kindBadges[st.kind] || '目标',
        color: kindColors[st.kind] || '#fbbf24',
        isFlyHint: false,
      };
    } else if (e.canFlyFrom(e.floor) && e.canFlyTo(st.floor)) {
      result = {
        x: e.x,
        y: e.y,
        path: [],
        badge: `按F飞往 ${e.data.floors[st.floor]?.title || st.floor}`,
        color: '#38bdf8',
        isFlyHint: true,
        targetFloor: st.floor,
      };
    } else {
      const stair = e.findStairTowardFloor(st.floor);
      if (stair) {
        const path = e.findFloorPath(stair.x, stair.y, true);
        result = {
          x: stair.x,
          y: stair.y,
          path: path || [],
          badge: `前往 ${e.data.floors[stair.toFloor]?.title || stair.toFloor}`,
          color: '#fb923c',
          isFlyHint: false,
        };
      }
    }

    this._targetCacheKey = cacheKey;
    this._targetCacheVal = result;
    return result;
  }

  evaluateGuardrail() {
    const e = this.engine;
    const phase = this.currentPhase;
    const st = this.currentStep;
    if (!phase || !st) {
      const m = this.guide.meta || {};
      const fhp = (m.finalHp || e.hp).toLocaleString();
      const end = m.ending || e.ending || '通关胜利';
      return { status: 'ok', headline: '最优路线已完成！', detail: `${fhp} HP · ${end}` };
    }

    const warnings = [];
    const pid = phase.id;

    if (this.emblemKey === 'sage') {
      if (pid === 0 || pid === 1) {
        if (e.atk > 246 && !e.proof) {
          warnings.push(`当前攻击 ${e.atk} > 246，会提前打破铁骑士吸血窗口！`);
        }
      } else if (pid === 3) {
        const soldiersPending = e.getBlock('base14', 2, 4) !== 0 || e.getBlock('base14', 6, 4) !== 0;
        if (e.atkCritical < 100 && e.proofLv === 3 && soldiersPending) {
          if (e.atk > 561) warnings.push(`攻击 ${e.atk} > 561！超过灵骷髅兵 1 伤吸血上限！`);
          if (e.def > 602 + e.defCritical) warnings.push(`防御 ${e.def} > ${602 + e.defCritical}！灵骷髅兵防御超出最优窗口！`);
        }
      } else if (pid === 4) {
        if (e.getBlock('base10', 6, 9) === 257 && e.atk > 668) {
          warnings.push(`攻击 ${e.atk} > 668！会破坏 B10F 巨龙 1 伤长回合吸血！`);
        }
      } else if (pid === 5) {
        if (e.agi < 19 && e.atk > 931) {
          warnings.push(`攻击 ${e.atk} > 931！将破坏后期毒龙 931 精确窗口！`);
        }
      } else if (pid === 6) {
        if (e.getBlock('MOTA9', 6, 6) === 336 && e.atk > 931) {
          warnings.push(`严重偏离：攻击 ${e.atk} > 931！魔塔 9F 毒龙无法保持 1 伤吸满 18.2 万血！`);
        }
      } else if (pid === 7) {
        const vampAlive = e.getBlock('base25', 6, 7) === 350;
        if (vampAlive && e.def > 1503) {
          warnings.push(`防御 ${e.def} > 1503！魔王·格勒第将变为 0 伤，损失 50 万+ 回血！`);
        }
        if (vampAlive && e.atk > 1198) {
          warnings.push(`攻击 ${e.atk} > 1198！魔王回血回合数大幅减少！`);
        }
      }
    } else if (this.emblemKey === 'brave') {
      if (e.proof && e.proofType !== 'brave') {
        warnings.push('当前已鉴定非【勇者之证】徽章，请点击同步状态或切换路线！');
      }
      if (pid < 7 && (e.getBlock('base18', 6, 1) === 0 || e.getBlock('MOTA7', 6, 1) === 0)) {
        warnings.push('过早饮用圣水！应留到阶段 8 终局灌血后再连喝 ×4！');
      }
      if (pid === 7 && e.getBlock('base25', 6, 7) === 350 && e.atk + e.atkCritical <= 1200) {
        warnings.push(`攻击+临界 (${e.atk + e.atkCritical}) ≤ 1200，无法破防魔王！`);
      }
    } else if (this.emblemKey === 'tyrant') {
      if (e.proof && e.proofType !== 'tyrant') {
        warnings.push('当前已鉴定非【霸者之证】徽章，请点击同步状态或切换路线！');
      }
      if (pid < 7 && (e.getBlock('base18', 6, 1) === 0 || e.getBlock('MOTA7', 6, 1) === 0)) {
        warnings.push('过早饮用圣水！应留到阶段 8 终局灌血后再连喝 ×4！');
      }
      if (pid === 7 && e.getBlock('base25', 6, 7) === 350 && e.atk <= 1200) {
        warnings.push(`当前攻击 ${e.atk} ≤ 1200！魔王免疫霸者破甲/反伤，需推攻至 1300+！`);
      }
    }

    if (warnings.length > 0) {
      return { status: 'danger', headline: '偏离关键条件！', detail: warnings.join(' ') };
    }

    if (!this.synced) {
      const refHp = this.stepIdx > 0 ? this.guide.steps[this.stepIdx - 1].stats.hp : 1000;
      const diff = e.hp - refHp;
      if (diff < -Math.max(1000, refHp * 0.05)) {
        return {
          status: 'warn',
          headline: `自由操作中（HP 落后路线 ${Math.abs(diff).toLocaleString()}）`,
          detail: phase.guardrail,
        };
      }
    }

    return {
      status: 'ok',
      headline: this.synced ? '完美贴合最优路线' : '窗口安全（自由操作中）',
      detail: phase.guardrail,
    };
  }
}
