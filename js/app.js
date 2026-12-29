// Main UI Controller for 新新魔塔 Ver 1.1 Playable HTML5 Recreation + Optimal Path Guide

import { MagicTowerEngine, SHOP_META } from './engine.js';
import { getEnemySpecialTags } from './combat.js';
import { GameRenderer, formatCompactNum } from './renderer.js';
import { OptimalPathGuide } from './guide.js';

const CHAMPION_HP = 38931109;

// Lightweight zero-dependency Web Audio retro SFX synthesizer
class RetroSfx {
  constructor() {
    this.enabled = false;
    this.ctx = null;
  }
  play(kind) {
    if (!this.enabled) return;
    try {
      if (!this.ctx) this.ctx = new (window.AudioContext || window.webkitAudioContext)();
      const ctx = this.ctx;
      const now = ctx.currentTime;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.connect(gain);
      gain.connect(ctx.destination);
      const presets = {
        battle: ['square', 220, 110, 0.08, 0.06],
        heal: ['sine', 520, 880, 0.11, 0.06],
        item: ['triangle', 660, 990, 0.09, 0.07],
        door: ['sawtooth', 160, 260, 0.09, 0.05],
        shop: ['triangle', 440, 660, 0.07, 0.06],
        fly: ['sine', 330, 880, 0.14, 0.06],
        warn: ['sawtooth', 150, 110, 0.11, 0.06],
      };
      const [wave, f1, f2, dur, vol] = presets[kind] || presets.item;
      osc.type = wave;
      osc.frequency.setValueAtTime(f1, now);
      osc.frequency.exponentialRampToValueAtTime(f2, now + dur);
      gain.gain.setValueAtTime(vol, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + dur);
      osc.start(now);
      osc.stop(now + dur);
    } catch {
      // ignore autoplay blocks
    }
  }
}

async function boot() {
  const [gameData, guideData, routeActions, h5routeText] = await Promise.all([
    fetch('data/game_data.json').then((r) => r.json()),
    fetch('data/guide_steps.json').then((r) => r.json()),
    fetch('data/route_optimal.json').then((r) => r.json()),
    fetch('data/route_optimal.h5route').then((r) => r.text()),
  ]);

  const engine = new MagicTowerEngine(gameData);
  const guide = new OptimalPathGuide(engine, guideData, routeActions);
  const canvas = document.getElementById('game-canvas');
  const renderer = new GameRenderer(canvas, engine, guide);
  const sfx = new RetroSfx();

  // Expose debug handle for inspection & Playwright verification
  window.__mota = { engine, guide, renderer, gameData, guideData, routeActions };

  let walkQueue = [];
  let walkTimer = null;
  let lastRenderedPhaseId = -1;
  let victoryShown = false;

  const $ = (id) => document.getElementById(id);

  function showToast(msg) {
    const t = $('toast');
    t.textContent = msg;
    t.classList.remove('hidden');
    clearTimeout(t._timer);
    t._timer = setTimeout(() => t.classList.add('hidden'), 2400);
  }

  function stopWalkQueue() {
    walkQueue = [];
    clearTimeout(walkTimer);
    walkTimer = null;
  }

  // Subscribe to engine events for floating popups, SFX, and modals
  engine.onEvent = (ev) => {
    if (ev.type === 'battle') {
      sfx.play(ev.hpDelta >= 0 ? 'heal' : 'battle');
      if (ev.hpDelta !== undefined && ev.hpDelta !== 0) {
        const txt = ev.hpDelta > 0 ? `+${formatCompactNum(ev.hpDelta)}` : formatCompactNum(ev.hpDelta);
        renderer.addPopup(ev.x, ev.y, txt, ev.hpDelta > 0 ? '#4ade80' : '#fb923c');
      }
    } else if (ev.type === 'item') {
      sfx.play('item');
      if (ev.hpDelta && ev.hpDelta > 0) {
        renderer.addPopup(ev.x, ev.y, `+${formatCompactNum(ev.hpDelta)}`, '#38bdf8');
      }
    } else if (ev.type === 'door') {
      sfx.play('door');
    } else if (ev.type === 'shop') {
      sfx.play('shop');
    } else if (ev.type === 'fly') {
      sfx.play('fly');
    } else if (ev.type === 'warn') {
      sfx.play('warn');
    } else if (ev.type === 'damage') {
      sfx.play('battle');
      renderer.addPopup(ev.x, ev.y, `${ev.hpDelta}`, '#f87171');
    }
  };

  function updateHUD() {
    const e = engine;
    const fl = gameData.floors[e.floor];
    const zoneTag = $('floor-zone');
    if (e.floor.startsWith('MOTA')) {
      zoneTag.textContent = '魔塔隐藏层';
      zoneTag.className = 'zone-tag mota';
    } else if (e.floor.startsWith('base')) {
      zoneTag.textContent = '地下层';
      zoneTag.className = 'zone-tag base';
    } else {
      zoneTag.textContent = '主塔';
      zoneTag.className = 'zone-tag';
    }

    $('floor-title').textContent = fl.title;
    $('hero-coords').textContent = `(${e.x}, ${e.y})`;

    // Proof badge
    const pb = $('proof-badge');
    if (e.proof && e.proofType) {
      const names = { sage: '贤者之证', brave: '勇者之证', tyrant: '霸者之证' };
      pb.textContent = `✦ ${names[e.proofType]} Lv${e.proofLv}`;
      pb.className = `proof-badge ${e.proofType}`;
    } else if (e.items.proof_sage || e.items.proof_brave || e.items.proof_tyrant) {
      pb.textContent = '待鉴定神秘徽章';
      pb.className = 'proof-badge none';
    } else {
      pb.textContent = '未鉴定徽章';
      pb.className = 'proof-badge none';
    }

    const db = $('debuff-badge');
    if (e.poison) {
      db.textContent = '☠️ 中毒 (-5/步)';
      db.className = 'debuff-badge poison';
    } else if (e.weak) {
      db.textContent = '⚡ 衰弱 (属性减半)';
      db.className = 'debuff-badge weak';
    } else {
      db.className = 'debuff-badge hidden';
    }

    $('stat-hp').textContent = e.hp.toLocaleString();
    const pct = Math.min(100, (e.hp / CHAMPION_HP) * 100);
    $('hp-target-pct').textContent = `${pct.toFixed(pct >= 10 ? 1 : 2)}%`;
    $('hp-bar-fill').style.width = `${Math.max(1.5, Math.min(100, Math.pow(e.hp / CHAMPION_HP, 0.32) * 100))}%`;

    $('stat-lv').textContent = e.lv;
    $('stat-agi').textContent = e.agi;
    $('stat-cri').textContent = e.cri;
    $('stat-atk').textContent = e.atk;
    $('stat-def').textContent = e.def;
    $('stat-ac').textContent = `临界 ${e.atkCritical}`;
    $('stat-dc').textContent = `临界 ${e.defCritical}`;
    $('stat-money').textContent = e.money.toLocaleString();
    $('stat-exp').textContent = e.exp.toLocaleString();

    $('key-yellow').textContent = e.items.yellowKey;
    $('key-blue').textContent = e.items.blueKey;
    $('key-red').textContent = e.items.redKey;
    $('key-green').textContent = e.items.greenKey;
    $('item-keydoor').textContent = e.items.keydoor;
    $('item-knife').textContent = e.items.knife;

    const setRelic = (id, on) => $(id).classList.toggle('off', !on);
    setRelic('relic-fly', e.items.fly > 0);
    setRelic('relic-magicKey', e.items.magicKey > 0);
    setRelic('relic-pickaxe', e.items.pickaxe > 0);
    setRelic('relic-shoes', e.items.shoes > 0);
    setRelic('relic-amulet', e.items.magic_amulet > 0);
    setRelic('relic-i337', e.items.I337 > 0);

    $('meta-3f').textContent = e.shop3fTimes;
    $('meta-b5f').textContent = e.shopB5fTimes;
    $('event-log').textContent = e.lastMessage;

    $('btn-fly').disabled = !e.canFlyFrom(e.floor);
    $('btn-shop').disabled = !e.canUseQuickShop() || e.shopsVisited.size === 0;
    $('btn-undo').disabled = e.undoStack.length === 0;

    // Fly hint banner on canvas when target is on another flyable floor
    const ct = renderer.showGuideOverlay ? guide.getCanvasTarget() : null;
    const fb = $('fly-banner');
    if (ct && ct.isFlyHint && ct.targetFloor) {
      $('fly-banner-text').textContent = `攻略目标在 ${gameData.floors[ct.targetFloor].title}`;
      $('btn-quick-fly-target').dataset.floor = ct.targetFloor;
      fb.classList.remove('hidden');
    } else {
      fb.classList.add('hidden');
    }

    // Open NPC/Shop modals automatically during manual play (not during Auto-Play)
    if (!guide.autoPlaying) {
      if (e.activeShop) {
        renderShopModal();
        $('modal-shop').classList.remove('hidden');
      } else if (e.activeDialog) {
        renderDialogModal();
        $('modal-dialog').classList.remove('hidden');
      }
    }

    if (e.won && !victoryShown) {
      victoryShown = true;
      showVictoryModal();
    } else if (!e.won) {
      victoryShown = false;
    }
  }

  function updateGuidePanel() {
    const st = guide.currentStep;
    const phase = guide.currentPhase;

    $('guide-progress-text').textContent =
      `步骤 ${Math.min(guide.stepIdx + 1, guideData.steps.length)} / ${guideData.steps.length.toLocaleString()} · 动作 ${guide.actionIdx.toLocaleString()} / ${routeActions.length.toLocaleString()}`;

    $('btn-sync-step').classList.toggle('hidden', guide.synced);

    const apBtn = $('btn-autoplay');
    apBtn.textContent = guide.autoPlaying ? '⏸ 暂停演示' : '▶ 自动演示';
    apBtn.classList.toggle('playing', guide.autoPlaying);

    // Guardrail card
    const gr = guide.evaluateGuardrail();
    const gcard = $('guardrail-card');
    gcard.className = `guardrail-card ${gr.status}`;
    $('guardrail-headline').textContent = gr.headline;
    $('guardrail-detail').textContent = gr.detail;

    // Current step card
    if (st) {
      const kb = $('step-kind-badge');
      const kindMap = {
        battle: '战斗', item: '拾取', shop: '商店', door: '开门',
        tool: '道具', npc: '事件', victory: '通关',
      };
      kb.textContent = kindMap[st.kind] || st.kind;
      kb.className = `kind-badge ${st.kind}`;
      $('step-num-label').textContent = `#${st.id + 1} · ${gameData.floors[st.floor]?.title || st.floor}`;
      const hd = $('step-hp-delta');
      if (st.hpDelta > 0) {
        hd.textContent = `+${st.hpDelta.toLocaleString()} HP`;
        hd.className = 'hp-delta pos';
      } else if (st.hpDelta < 0) {
        hd.textContent = `${st.hpDelta.toLocaleString()} HP`;
        hd.className = 'hp-delta neg';
      } else {
        hd.textContent = '';
        hd.className = 'hp-delta';
      }
      $('step-title').textContent = st.title;
      $('step-detail').textContent = st.detail;
      const es = st.stats;
      $('step-expected-stats').innerHTML =
        `<span>预期：HP <b>${es.hp.toLocaleString()}</b></span>` +
        `<span>LV ${es.lv}</span>` +
        `<span>ATK ${es.atk}</span>` +
        `<span>DEF ${es.def}</span>` +
        `<span>AGI ${es.agi}</span>` +
        `<span>$${es.money}</span>`;
    } else {
      $('step-title').textContent = '🎉 全部 1,682 步最优路线已完成！';
      $('step-detail').textContent = '已达成 38,931,109 HP 贤者之证（最高血量）真结局。';
      $('step-hp-delta').textContent = '38,931,109 HP';
      $('step-hp-delta').className = 'hp-delta pos';
      $('step-expected-stats').innerHTML = '';
    }

    // Highlight active phase chip
    document.querySelectorAll('.phase-chip').forEach((el) => {
      el.classList.toggle('active', Number(el.dataset.phase) === phase.id);
    });
    $('phase-summary').textContent = `${phase.title}：${phase.summary}`;

    // Re-render phase step list when phase changes or filter changes
    if (lastRenderedPhaseId !== phase.id) {
      lastRenderedPhaseId = phase.id;
      renderStepList(phase);
    } else {
      // Lightweight active-row highlight update
      document.querySelectorAll('.step-row').forEach((row) => {
        const sid = Number(row.dataset.step);
        row.classList.toggle('done', sid < guide.stepIdx);
        row.classList.toggle('current', sid === guide.stepIdx);
      });
      const curRow = document.querySelector('.step-row.current');
      if (curRow && !guide.autoPlaying) {
        curRow.scrollIntoView({ block: 'nearest' });
      }
    }
  }

  function renderPhaseGrid() {
    const grid = $('phase-grid');
    grid.innerHTML = '';
    for (const p of guideData.phases) {
      const btn = document.createElement('button');
      btn.className = 'phase-chip';
      btn.dataset.phase = String(p.id);
      btn.title = `${p.title}\n${p.startHp.toLocaleString()} → ${p.endHp.toLocaleString()} HP (${p.stepCount} 步)`;
      btn.innerHTML = `<span class="pnum">P${p.id + 1}</span><span class="pname">${p.shortTitle}</span>`;
      btn.addEventListener('click', () => {
        stopWalkQueue();
        closeAllModals();
        guide.jumpToPhase(p.id);
      });
      grid.appendChild(btn);
    }
  }

  function renderStepList(phase) {
    const list = $('step-list');
    const frag = document.createDocumentFragment();
    for (let id = phase.startStep; id <= phase.endStep; id++) {
      const st = guideData.steps[id];
      if (guide.filterMajorOnly && !st.major && id !== guide.stepIdx) continue;
      const row = document.createElement('div');
      row.className = `step-row${st.major ? ' major' : ''}${id < guide.stepIdx ? ' done' : ''}${id === guide.stepIdx ? ' current' : ''}`;
      row.dataset.step = String(id);
      const hpTxt = st.hpDelta > 0 ? `+${formatCompactNum(st.hpDelta)}` : st.hpDelta < 0 ? formatCompactNum(st.hpDelta) : '';
      const hpCls = st.hpDelta > 0 ? 'pos' : st.hpDelta < 0 ? 'neg' : '';
      row.innerHTML = `<span class="s-idx">#${id + 1}</span><span class="s-title">${st.title}</span><span class="s-hp ${hpCls}">${hpTxt}</span>`;
      row.addEventListener('click', () => {
        stopWalkQueue();
        closeAllModals();
        guide.jumpToStep(id);
      });
      frag.appendChild(row);
    }
    list.innerHTML = '';
    list.appendChild(frag);
    const curRow = list.querySelector('.step-row.current');
    if (curRow) curRow.scrollIntoView({ block: 'nearest' });
  }

  function refreshAll() {
    updateHUD();
    updateGuidePanel();
  }

  guide.setUpdateCallback(refreshAll);

  // Modals
  function closeAllModals() {
    if (engine.activeShop) {
      const leave = SHOP_META[engine.activeShop].leaveChoice;
      engine.chooseShopOption(leave);
    }
    if (engine.activeDialog) {
      // Choose last (cancel/leave) option if user closes modal manually
      const last = engine.activeDialog.choices[engine.activeDialog.choices.length - 1];
      if (last) engine.chooseDialogOption(last.idx);
    }
    document.querySelectorAll('.modal').forEach((m) => m.classList.add('hidden'));
    refreshAll();
  }

  function renderShopModal() {
    const sid = engine.activeShop;
    if (!sid) return;
    const meta = SHOP_META[sid];
    $('shop-modal-title').textContent = `🏪 ${meta.name}（${meta.npc}）`;

    // Tabs for quick switching if player is using quickShop
    const tabs = $('shop-tabs');
    tabs.innerHTML = '';
    if (engine.canUseQuickShop()) {
      for (const visitedId of engine.shopsVisited) {
        const sm = SHOP_META[visitedId];
        if (!sm) continue;
        const b = document.createElement('button');
        b.className = `shop-tab${visitedId === sid ? ' active' : ''}`;
        b.textContent = sm.name;
        b.addEventListener('click', () => {
          if (visitedId === engine.activeShop) return;
          engine.chooseShopOption(SHOP_META[engine.activeShop].leaveChoice);
          engine.openQuickShop(visitedId);
          renderShopModal();
        });
        tabs.appendChild(b);
      }
    }

    // Guide recommended shop hint
    const st = guide.currentStep;
    const hintEl = $('shop-guide-hint');
    if (st && st.kind === 'shop') {
      hintEl.textContent = `🧭 本步攻略推荐：${st.title}`;
      hintEl.classList.remove('hidden');
    } else {
      hintEl.classList.add('hidden');
    }

    $('shop-status-strip').innerHTML =
      `<span>💰 $${engine.money.toLocaleString()}</span>` +
      `<span>✨ EXP ${engine.exp.toLocaleString()}</span>` +
      `<span>❤️ ${engine.hp.toLocaleString()}</span>` +
      `<span>⚔️ ${engine.atk}</span>` +
      `<span>🛡️ ${engine.def}</span>` +
      `<span>LV ${engine.lv}</span>`;

    const opts = $('shop-options');
    opts.innerHTML = '';
    for (const ch of meta.getChoices(engine)) {
      const btn = document.createElement('button');
      btn.className = 'shop-opt-btn';
      btn.disabled = !ch.canAfford;
      btn.innerHTML = `<span>${ch.label}</span><span class="cost">${ch.cost}</span>`;
      btn.addEventListener('click', () => {
        if (engine.chooseShopOption(ch.idx)) {
          guide.onManualAction();
          renderShopModal();
          updateHUD();
        }
      });
      opts.appendChild(btn);
    }
  }

  function openFlyModal() {
    if (!engine.canFlyFrom(engine.floor)) {
      showToast('当前无法使用楼层传送（需要 8F 黄金色羽根且本层允许飞出）');
      return;
    }
    stopWalkQueue();
    const body = $('fly-body');
    body.innerHTML = '';
    const targetFloor = guide.currentStep?.floor;
    const groups = [
      { label: '主塔 (0F – 20F)', filter: (f) => f.startsWith('main') },
      { label: '地下层 (B1F – B25F)', filter: (f) => f.startsWith('base') },
      { label: '魔塔隐藏层 (M1 – M10)', filter: (f) => f.startsWith('MOTA') },
    ];
    for (const g of groups) {
      const fids = gameData.floorIds.filter(g.filter);
      const h = document.createElement('div');
      h.className = 'fly-group-title';
      h.textContent = g.label;
      body.appendChild(h);
      const grid = document.createElement('div');
      grid.className = 'fly-grid';
      for (const fid of fids) {
        const canTo = engine.canFlyTo(fid);
        const btn = document.createElement('button');
        btn.className = `fly-btn${fid === engine.floor ? ' current' : ''}${fid === targetFloor ? ' target' : ''}`;
        btn.disabled = !canTo;
        btn.textContent = gameData.floors[fid].title.replace('主塔 ', '').replace('地下 ', 'B').replace('魔塔 ', 'M');
        btn.addEventListener('click', () => {
          if (engine.flyTo(fid)) {
            $('modal-fly').classList.add('hidden');
            guide.onManualAction();
          }
        });
        grid.appendChild(btn);
      }
      body.appendChild(grid);
    }
    $('modal-fly').classList.remove('hidden');
  }

  function openBookModal() {
    const fl = gameData.floors[engine.floor];
    $('book-title').textContent = `📖 心镜 · ${fl.title} 怪物图鉴`;
    const enemies = engine.getFloorEnemies();
    const body = $('book-body');
    if (enemies.length === 0) {
      body.innerHTML = '<p style="color:var(--muted);text-align:center;padding:24px;">本层已无存活怪物。</p>';
    } else {
      let html = '<table class="book-table"><thead><tr><th>怪物</th><th>数量</th><th>生命</th><th>攻击</th><th>防御</th><th>敏/暴</th><th>金/经</th><th>特殊能力</th><th>预计损血</th></tr></thead><tbody>';
      for (const en of enemies) {
        const tags = getEnemySpecialTags(en)
          .map((t) => `<span class="book-tag" style="color:${t.color}" title="${t.desc}">${t.name}</span>`)
          .join('');
        let dmgStr, dmgColor;
        if (en.damage === null) { dmgStr = '无法破防'; dmgColor = '#94a3b8'; }
        else if (en.damage < 0) { dmgStr = `+${(-en.damage).toLocaleString()} HP`; dmgColor = '#4ade80'; }
        else if (en.damage === 0) { dmgStr = '0 (无伤)'; dmgColor = '#6ee7b7'; }
        else if (en.damage >= engine.hp) { dmgStr = `-${en.damage.toLocaleString()} (致命)`; dmgColor = '#f87171'; }
        else { dmgStr = `-${en.damage.toLocaleString()}`; dmgColor = '#fde047'; }
        html += `<tr><td><strong>${en.name}</strong></td><td>×${en.count}</td><td>${en.hp}</td><td>${en.atk}</td><td>${en.def}</td><td>${en.agi}/${en.cri}%</td><td>$${en.money}/${en.exp}</td><td>${tags || '-'}</td><td style="color:${dmgColor};font-weight:800;font-family:var(--mono)">${dmgStr}</td></tr>`;
      }
      html += '</tbody></table>';
      body.innerHTML = html;
    }
    $('modal-book').classList.remove('hidden');
  }

  function renderDialogModal() {
    const dlg = engine.activeDialog;
    if (!dlg) return;
    $('dialog-title').textContent = dlg.title;
    $('dialog-text').textContent = dlg.text;
    const box = $('dialog-choices');
    box.innerHTML = '';
    for (const ch of dlg.choices) {
      const btn = document.createElement('button');
      btn.className = 'btn btn-primary';
      btn.disabled = !ch.enabled;
      btn.textContent = ch.label;
      btn.addEventListener('click', () => {
        engine.chooseDialogOption(ch.idx);
        $('modal-dialog').classList.add('hidden');
        guide.onManualAction();
      });
      box.appendChild(btn);
    }
  }

  function showVictoryModal() {
    $('victory-ending').textContent = engine.ending || '贤者之证（最高血量）';
    $('victory-hp').textContent = `${engine.hp.toLocaleString()} HP`;
    $('victory-stats').innerHTML = [
      `LV ${engine.lv}`,
      `ATK ${engine.atk} (ac ${engine.atkCritical})`,
      `DEF ${engine.def} (dc ${engine.defCritical})`,
      `AGI ${engine.agi}`,
      `Gold $${engine.money}`,
      `EXP ${engine.exp}`,
    ]
      .map((s) => `<div class="victory-stat">${s}</div>`)
      .join('');
    $('modal-victory').classList.remove('hidden');
  }

  function copyH5Route() {
    navigator.clipboard
      .writeText(h5routeText.trim())
      .then(() => showToast(`已复制官方 6,708 字 .h5route 录像串！（38,931,109 HP）`))
      .catch(() => {
        const ta = document.createElement('textarea');
        ta.value = h5routeText.trim();
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
        showToast('已复制官方 .h5route 录像串！');
      });
  }

  // Manual directional step
  function doManualStep(dir) {
    if (guide.autoPlaying) guide.stopAutoPlay();
    stopWalkQueue();
    if (engine.step(dir)) {
      guide.onManualAction();
    } else {
      updateHUD();
    }
  }

  // Click-to-move animated BFS walk
  function startClickWalk(tx, ty) {
    if (guide.autoPlaying) guide.stopAutoPlay();
    stopWalkQueue();
    if (engine.activeShop || engine.activeDialog || engine.won) return;

    // Clicking adjacent tile directly bumps/interacts
    const dx = tx - engine.x;
    const dy = ty - engine.y;
    if (Math.abs(dx) + Math.abs(dy) === 1) {
      const dir = dx === 1 ? 'right' : dx === -1 ? 'left' : dy === 1 ? 'down' : 'up';
      doManualStep(dir);
      return;
    }

    const path = engine.findFloorPath(tx, ty, true);
    if (!path || path.length === 0) {
      showToast('无法直接寻路到该位置');
      return;
    }
    walkQueue = path.map((p) => p.dir);
    const stepNext = () => {
      if (walkQueue.length === 0 || engine.activeShop || engine.activeDialog || engine.won) {
        stopWalkQueue();
        return;
      }
      const prevFloor = engine.floor;
      const dir = walkQueue.shift();
      const ok = engine.step(dir);
      guide.onManualAction();
      if (!ok || engine.floor !== prevFloor || engine.activeShop || engine.activeDialog) {
        stopWalkQueue();
        return;
      }
      if (walkQueue.length > 0) {
        walkTimer = setTimeout(stepNext, 42);
      }
    };
    stepNext();
  }

  // Canvas pointer events
  canvas.addEventListener('mousemove', (ev) => {
    const tile = renderer.getTileFromEvent(ev);
    renderer.hoverTile = tile;
    if (!tile) return;
    const b = engine.getBlock(engine.floor, tile.x, tile.y);
    const info = engine.getBlockInfo(b);
    const hi = $('hover-info');
    if (b === 0) {
      hi.textContent = `空地 (${tile.x}, ${tile.y}) · 点击自动寻路至此`;
    } else if (info.cls === 'enemys') {
      const en = gameData.enemies[info.id];
      const dmg = engine.enemyDamage(info.id);
      const dmgTxt =
        dmg === null ? '无法破防' :
        dmg < 0 ? `贤者回血 +${(-dmg).toLocaleString()} HP` :
        dmg === 0 ? '无伤 (0)' : `预计损血 -${dmg.toLocaleString()} HP`;
      const tags = getEnemySpecialTags(en).map((t) => `[${t.name}]`).join(' ');
      hi.textContent = `【${en.name}】HP:${en.hp} 攻:${en.atk} 防:${en.def} 敏:${en.agi} 暴:${en.cri}% · $${en.money}/${en.exp}EXP · ${dmgTxt} ${tags}`;
    } else if (info.cls === 'items') {
      const it = gameData.items[info.id];
      hi.textContent = `【${it?.name || info.id}】(${tile.x}, ${tile.y}) ${it?.text || ''}`;
    } else if (info.cls === 'npcs') {
      const hint = gameData.npcHints[`${engine.floor}:${tile.x},${tile.y}`];
      hi.textContent = `NPC (${tile.x}, ${tile.y}) ${hint ? '· ' + hint.replace(/\n/g, ' ') : ''}`;
    } else {
      hi.textContent = `${info.name || info.id} (${tile.x}, ${tile.y})`;
    }
  });

  canvas.addEventListener('mouseleave', () => {
    renderer.hoverTile = null;
  });

  canvas.addEventListener('click', (ev) => {
    const tile = renderer.getTileFromEvent(ev);
    if (tile) startClickWalk(tile.x, tile.y);
  });

  // Keyboard bindings
  window.addEventListener('keydown', (ev) => {
    if (ev.target.tagName === 'INPUT' || ev.target.tagName === 'TEXTAREA') return;

    const k = ev.key;
    if (k === 'Escape') {
      closeAllModals();
      return;
    }

    const anyModalOpen = !document.querySelector('.modal:not(.hidden)') ? false : true;
    if (anyModalOpen) return;

    if (k === 'ArrowUp' || k === 'w' || k === 'W') { ev.preventDefault(); doManualStep('up'); }
    else if (k === 'ArrowDown' || k === 's' || k === 'S') { ev.preventDefault(); doManualStep('down'); }
    else if (k === 'ArrowLeft' || k === 'a' || k === 'A') { ev.preventDefault(); doManualStep('left'); }
    else if (k === 'ArrowRight' || k === 'd' || k === 'D') { ev.preventDefault(); doManualStep('right'); }
    else if (k === ' ') { ev.preventDefault(); stopWalkQueue(); guide.executeNextStep(); }
    else if (k === 'f' || k === 'F') { ev.preventDefault(); openFlyModal(); }
    else if (k === 'x' || k === 'X') { ev.preventDefault(); openBookModal(); }
    else if (k === 'g' || k === 'G') {
      ev.preventDefault();
      if (engine.shopsVisited.size > 0 && engine.canUseQuickShop()) {
        const first = Array.from(engine.shopsVisited)[0];
        if (engine.openQuickShop(first)) { renderShopModal(); $('modal-shop').classList.remove('hidden'); }
      } else {
        showToast('当前无法开启快捷商店');
      }
    } else if (k === '1') {
      ev.preventDefault();
      if (engine.useKeydoor(engine.dir)) guide.onManualAction();
      else updateHUD();
    } else if (k === '2') {
      ev.preventDefault();
      if (engine.useKnife(engine.dir)) guide.onManualAction();
      else updateHUD();
    } else if (k === 'z' || k === 'Z') {
      ev.preventDefault();
      stopWalkQueue();
      if (engine.undo()) { guide.synced = false; refreshAll(); }
    } else if (k === 'r' || k === 'R') {
      ev.preventDefault();
      stopWalkQueue();
      engine.reset();
      guide.reset();
      showToast('已重置至开局 (main0)');
    }
  });

  // UI Button Listeners
  $('toggle-dmg').addEventListener('change', (e) => { renderer.showDamage = e.target.checked; });
  $('toggle-guide').addEventListener('change', (e) => { renderer.showGuideOverlay = e.target.checked; updateHUD(); });
  $('toggle-sfx').addEventListener('change', (e) => { sfx.enabled = e.target.checked; });
  $('btn-copy-h5route').addEventListener('click', copyH5Route);
  $('btn-victory-copy').addEventListener('click', copyH5Route);
  $('btn-victory-replay').addEventListener('click', () => {
    $('modal-victory').classList.add('hidden');
    stopWalkQueue();
    engine.reset();
    guide.reset();
  });

  $('btn-book').addEventListener('click', openBookModal);
  $('btn-fly').addEventListener('click', openFlyModal);
  $('btn-shop').addEventListener('click', () => {
    if (engine.shopsVisited.size > 0 && engine.canUseQuickShop()) {
      const first = Array.from(engine.shopsVisited)[0];
      if (engine.openQuickShop(first)) { renderShopModal(); $('modal-shop').classList.remove('hidden'); }
    }
  });
  $('btn-undo').addEventListener('click', () => {
    stopWalkQueue();
    if (engine.undo()) { guide.synced = false; refreshAll(); }
  });
  $('btn-reset').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    engine.reset();
    guide.reset();
    showToast('已重置至开局 (main0)');
  });
  $('btn-step-left').addEventListener('click', () => { stopWalkQueue(); guide.executeNextStep(); });
  $('btn-next-step').addEventListener('click', () => { stopWalkQueue(); guide.executeNextStep(); });
  $('btn-autoplay').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    if (guide.autoPlaying) guide.stopAutoPlay();
    else guide.startAutoPlay();
  });
  $('btn-sync-step').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    guide.jumpToStep(guide.stepIdx);
    showToast(`已同步至第 ${guide.stepIdx + 1} 步标准状态`);
  });

  $('btn-quick-fly-target').addEventListener('click', (e) => {
    const tf = e.currentTarget.dataset.floor;
    if (tf && engine.flyTo(tf)) guide.onManualAction();
  });

  $('btn-tool-keydoor').addEventListener('click', () => {
    if (engine.useKeydoor(engine.dir)) guide.onManualAction();
    else updateHUD();
  });
  $('btn-tool-knife').addEventListener('click', () => {
    if (engine.useKnife(engine.dir)) guide.onManualAction();
    else updateHUD();
  });

  document.querySelectorAll('.speed-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      document.querySelectorAll('.speed-btn').forEach((b) => b.classList.remove('active'));
      btn.classList.add('active');
      const sp = btn.dataset.speed === 'max' ? 'max' : Number(btn.dataset.speed);
      guide.setSpeed(sp);
    });
  });

  $('toggle-major-only').addEventListener('change', (e) => {
    guide.filterMajorOnly = e.target.checked;
    renderStepList(guide.currentPhase);
  });

  document.querySelectorAll('.dpad-btn').forEach((btn) => {
    btn.addEventListener('click', () => doManualStep(btn.dataset.dir));
  });

  document.querySelectorAll('.modal-close, [data-close]').forEach((btn) => {
    btn.addEventListener('click', closeAllModals);
  });
  $('btn-shop-close').addEventListener('click', closeAllModals);

  // Initial render
  renderPhaseGrid();
  refreshAll();

  // 60fps animation loop
  function frame(now) {
    renderer.render(now);
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

boot().catch((err) => {
  console.error('Boot failed:', err);
  document.getElementById('event-log').textContent = `加载失败：${err.message}`;
});
