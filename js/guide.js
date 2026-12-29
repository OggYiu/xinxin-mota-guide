// Interactive Optimal Path Guide Controller (38,931,109 HP Sage Lv3 Champion Route)
// Handles macro-step tracking, manual completion auto-advance, live Stat Window Guardrails,
// Step Forward, Auto-Play (1x / 5x / 20x / Max), and instant Jump-to-Phase (1-8) or Jump-to-Step.

export class OptimalPathGuide {
  constructor(engine, guideData, routeActions) {
    this.engine = engine;
    this.guide = guideData;
    this.route = routeActions;

    this.stepIdx = 0;       // current macro-step index in guide.steps
    this.actionIdx = 1;     // current atomic action cursor in route_optimal.json
    this.synced = true;     // true when engine state matches route[0..actionIdx]
    this.autoPlaying = false;
    this.speed = 5;         // 1 | 5 | 20 | 'max'
    this.filterMajorOnly = false;
    this._autoTimer = null;
    this._onUpdate = null;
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
    this.notify();
  }

  /**
   * Jump immediately (<5ms) to the start of any Phase (0..7).
   */
  jumpToPhase(phaseId) {
    const phase = this.guide.phases[phaseId];
    if (!phase) return;
    this.jumpToStep(phase.startStep);
  }

  /**
   * Jump immediately (<5ms) to the exact verified state right before macro-step `targetStepIdx`.
   */
  jumpToStep(targetStepIdx) {
    this.stopAutoPlay();
    const clamped = Math.max(0, Math.min(this.guide.steps.length - 1, targetStepIdx));
    const step = this.guide.steps[clamped];
    this.engine.replayToAction(this.route, step.startIdx);
    this.stepIdx = clamped;
    this.actionIdx = step.startIdx;
    this.synced = true;
    this.engine.lastMessage = `已跳转至 ${this.currentPhase.shortTitle} · 第 ${clamped + 1} 步：${step.title}`;
    this.notify();
  }

  /**
   * Execute exactly 1 macro-step from the optimal route!
   * If player drifted off-route, syncs cleanly to current step start first if needed.
   */
  executeNextStep() {
    if (this.engine.won || this.stepIdx >= this.guide.steps.length) {
      this.stopAutoPlay();
      return false;
    }
    const step = this.guide.steps[this.stepIdx];
    if (!this.synced) {
      // Sync seamlessly to start of current step before executing it
      this.engine.replayToAction(this.route, step.startIdx);
      this.actionIdx = step.startIdx;
      this.synced = true;
    }
    const prevRecord = this.engine.recordUndo;
    // Record a single undo checkpoint for the entire macro-step!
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
    this.notify();
    return true;
  }

  /**
   * Execute a slice of atomic actions for smooth Auto-Play animation.
   */
  _autoTick() {
    if (!this.autoPlaying) return;
    if (this.engine.won || this.actionIdx >= this.route.length) {
      this.stopAutoPlay();
      this.notify();
      return;
    }
    if (!this.synced) {
      const step = this.guide.steps[this.stepIdx] || this.guide.steps[this.guide.steps.length - 1];
      this.engine.replayToAction(this.route, step.startIdx);
      this.actionIdx = step.startIdx;
      this.synced = true;
    }

    const batch = this.speed === 'max' ? 180 : this.speed === 20 ? 18 : this.speed === 5 ? 4 : 1;
    const prevRecord = this.engine.recordUndo;
    this.engine.recordUndo = false;
    try {
      let count = 0;
      while (count < batch && this.actionIdx < this.route.length && !this.engine.won) {
        const consumed = this.engine.applyRouteAction(this.route, this.actionIdx);
        if (consumed <= 0) break;
        this.actionIdx += consumed;
        count++;
        while (this.stepIdx < this.guide.steps.length && this.actionIdx >= this.guide.steps[this.stepIdx].endIdx) {
          this.stepIdx++;
        }
      }
    } finally {
      this.engine.recordUndo = prevRecord;
    }

    this.notify();

    if (this.engine.won || this.actionIdx >= this.route.length) {
      this.stopAutoPlay();
      this.notify();
      return;
    }

    const delayMs = this.speed === 'max' ? 16 : this.speed === 20 ? 28 : this.speed === 5 ? 45 : 95;
    this._autoTimer = setTimeout(() => this._autoTick(), delayMs);
  }

  startAutoPlay(speed = this.speed) {
    this.speed = speed;
    if (this.engine.won) return;
    this.autoPlaying = true;
    clearTimeout(this._autoTimer);
    this._autoTick();
    this.notify();
  }

  stopAutoPlay() {
    this.autoPlaying = false;
    clearTimeout(this._autoTimer);
    this._autoTimer = null;
    this.notify();
  }

  setSpeed(speed) {
    this.speed = speed;
    this.notify();
  }

  /**
   * Called after every manual player action so we can auto-advance when the player completes the current step!
   */
  onManualAction() {
    this.synced = false;
    const st = this.currentStep;
    if (!st) {
      this.notify();
      return;
    }

    // Check if the player manually completed the current step's objective
    let completed = false;
    const e = this.engine;
    if (st.kind === 'battle' || st.kind === 'item' || st.kind === 'door') {
      const b = e.getBlock(st.floor, st.x, st.y);
      const info = e.getBlockInfo(b);
      if (st.kind === 'battle') {
        completed = info.id !== st.enemyId;
      } else if (st.kind === 'item') {
        completed = info.id !== st.itemId;
      } else if (st.kind === 'door') {
        completed = info.id !== st.doorId;
      }
    } else if (st.kind === 'tool') {
      const b = e.getBlock(st.floor, st.x, st.y);
      const info = e.getBlockInfo(b);
      if (st.tool === 'keydoor') completed = info.id === 'yellowDoor' || b === 0;
      if (st.tool === 'knife') completed = info.id === 'greenSlime' || b === 0;
    } else if (st.kind === 'shop') {
      if (st.shopOps && st.shopOps.length === 0) {
        // Just unlocking the shop!
        const firstShop = st.title.includes('3F') ? 'moneyShop3F' :
          st.title.includes('B5F') ? 'moneyShopB5F' :
          st.title.includes('7F') ? 'expShop7F' :
          st.title.includes('B7F') ? 'expShopB7F' :
          st.title.includes('收购') ? 'keyAcquirer' :
          st.title.includes('随意门') ? 'doorShop' : 'keyShop';
        completed = e.shopsVisited.has(firstShop);
      } else {
        // Check if stats reached or passed the target stats of this shop step
        completed =
          e.atk >= st.stats.atk &&
          e.def >= st.stats.def &&
          e.lv >= st.stats.lv &&
          e.items.keydoor >= st.stats.kd &&
          e.items.yellowKey >= st.stats.yk &&
          e.items.blueKey >= st.stats.bk;
      }
    } else if (st.kind === 'npc') {
      // Check key milestone state progression
      if (st.stats.plv > 0 && e.proofLv >= st.stats.plv && st.title.includes('贤者')) completed = true;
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
   * Compute On-Canvas Target (x, y, path, badge, color) for the current guide step.
   */
  getCanvasTarget() {
    const st = this.currentStep;
    if (!st) return null;
    const e = this.engine;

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

    // Quick-shop step with no need to walk to shop tile
    if (st.kind === 'shop' && st.shopOps && st.shopOps.length > 0 && e.canUseQuickShop()) {
      return {
        x: e.x,
        y: e.y,
        path: [],
        badge: '按G快捷商店',
        color: '#fbbf24',
        isFlyHint: false,
      };
    }

    // Target is on the CURRENT floor!
    if (st.floor === e.floor) {
      const path = e.findFloorPath(st.x, st.y, true);
      return {
        x: st.x,
        y: st.y,
        path: path || [],
        badge: kindBadges[st.kind] || '目标',
        color: kindColors[st.kind] || '#fbbf24',
        isFlyHint: false,
      };
    }

    // Target is on ANOTHER floor!
    const canFlyDirectly = e.canFlyFrom(e.floor) && e.canFlyTo(st.floor);
    if (canFlyDirectly) {
      return {
        x: e.x,
        y: e.y,
        path: [],
        badge: `按F飞往 ${e.data.floors[st.floor]?.title || st.floor}`,
        color: '#38bdf8',
        isFlyHint: true,
        targetFloor: st.floor,
      };
    }

    // Otherwise highlight the stair/flower on current floor leading toward target floor!
    const stair = e.findStairTowardFloor(st.floor);
    if (stair) {
      const path = e.findFloorPath(stair.x, stair.y, true);
      return {
        x: stair.x,
        y: stair.y,
        path: path || [],
        badge: `前往 ${e.data.floors[stair.toFloor]?.title || stair.toFloor}`,
        color: '#fb923c',
        isFlyHint: false,
      };
    }
    return null;
  }

  /**
   * Evaluate live Stat Window Guardrail for the current Phase & Step.
   * Returns { status: 'ok' | 'warn' | 'danger', headline, detail }
   */
  evaluateGuardrail() {
    const e = this.engine;
    const phase = this.currentPhase;
    const st = this.currentStep;
    if (!phase || !st) {
      return { status: 'ok', headline: '冠军路线已完成！', detail: '38,931,109 HP · 贤者之证（最高血量）' };
    }

    // Compute dynamic warnings based on exact Sage Lv3 windows
    const warnings = [];
    const pid = phase.id;

    if (pid === 0 || pid === 1) {
      if (e.atk > 246 && !e.proof) {
        warnings.push(`当前攻击 ${e.atk} > 246，会提前打破铁骑士吸血窗口！`);
      }
    } else if (pid === 3) {
      // Before sword4 (ac < 100), soldier window requires atk <= 561 and def <= 622
      const hasSword4 = e.atkCritical >= 100;
      if (!hasSword4 && e.proofLv === 3) {
        if (e.atk > 561) warnings.push(`攻击 ${e.atk} > 561！超过灵骷髅兵 1 伤吸血上限！`);
        if (e.def > 622) warnings.push(`防御 ${e.def} > 622！灵骷髅兵防御超出最优窗口！`);
      }
    } else if (pid === 4) {
      const dragonAlive = e.getBlock('base10', 6, 9) === 257;
      if (dragonAlive && e.atk > 668) {
        warnings.push(`攻击 ${e.atk} > 668！会破坏 B10F 巨龙 1 伤长回合吸血！`);
      }
    } else if (pid === 5) {
      const hasAgi19 = e.agi >= 19;
      if (!hasAgi19 && e.atk > 930) {
        warnings.push(`攻击 ${e.atk} > 930！将破坏后期毒龙 931 精确窗口！`);
      }
    } else if (pid === 6) {
      const e336Alive = e.getBlock('MOTA9', 6, 6) === 336;
      if (e336Alive && e.atk > 931) {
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

    // Also detect notable HP drift if player manually diverged
    if (warnings.length > 0) {
      return {
        status: 'danger',
        headline: '偏离属性窗口！',
        detail: warnings.join(' '),
      };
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
      headline: this.synced ? '完美贴合冠军路线' : '窗口安全（自由操作中）',
      detail: phase.guardrail,
    };
  }
}
