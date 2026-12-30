// Main UI Controller for 新新魔塔 Ver 1.1 Playable HTML5 Recreation + Optimal Path Guide
// Performance-optimized:
// - 2-fetch compact boot (game_data.json + compact guide_steps.json w/ RLE route; lazy .h5route fetch)
// - Dirty-checked HUD & Guide DOM updates (cached refs, zero redundant DOM writes on empty walk ticks)
// - Virtualized recycled-pool Step List (O(1) visible rows, zero 534-node rebuilds or scans!)

import { MagicTowerEngine, SHOP_META } from './engine.js';
import { getEnemySpecialTags } from './combat.js';
import { GameRenderer, formatCompactNum } from './renderer.js';
import { OptimalPathGuide, expandGuideData } from './guide.js';

const EMBLEM_ROUTES = {
  sage: {
    key: 'sage',
    label: '贤者之证',
    icon: '✦',
    hp: 41688615,
    ending: '贤者之证（最高血量）',
    guideFile: 'data/guide_steps.json',
    h5routeFile: 'data/route_optimal.h5route',
    h5chars: 6724,
  },
  brave: {
    key: 'brave',
    label: '勇者之证',
    icon: '⚔️',
    hp: 125675,
    ending: '勇者之证（最高血量）',
    guideFile: 'data/guide_brave.json',
    h5routeFile: 'data/route_brave.h5route',
    h5chars: 6488,
  },
  tyrant: {
    key: 'tyrant',
    label: '霸者之证',
    icon: '👑',
    hp: 46862,
    ending: '霸者之证（最高血量）',
    guideFile: 'data/guide_tyrant.json',
    h5routeFile: 'data/route_tyrant.h5route',
    h5chars: 6488,
  },
};
const STEP_ROW_STRIDE = 33; // 29px row + 4px vertical gap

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
  const hashKey = (location.hash || '').replace(/^#/, '').toLowerCase();
  let activeEmblemKey = EMBLEM_ROUTES[hashKey] ? hashKey : 'sage';
  let activeRouteCfg = EMBLEM_ROUTES[activeEmblemKey];

  const guideCache = new Map();
  const h5routeCache = new Map();

  // Only 2 compact fetches at startup (lazy-fetch other emblems & .h5route on demand!)
  const [gameData, rawGuide] = await Promise.all([
    fetch('data/game_data.json').then((r) => r.json()),
    fetch(activeRouteCfg.guideFile).then((r) => r.json()),
  ]);
  let { guideData, routeActions } = expandGuideData(rawGuide, gameData);
  guideCache.set(activeEmblemKey, { guideData, routeActions });

  const engine = new MagicTowerEngine(gameData);
  const guide = new OptimalPathGuide(engine, guideData, routeActions);
  guide.emblemKey = activeEmblemKey;
  const canvas = document.getElementById('game-canvas');
  const renderer = new GameRenderer(canvas, engine, guide);
  const sfx = new RetroSfx();

  // Load authentic original pixel-art PNG sprite sheets before first frame (never rejects!)
  await renderer.atlas.loadOriginalAssets();
  renderer.invalidateStatic();

  window.__mota = { engine, guide, renderer, gameData, guideData, routeActions };

  let walkQueue = [];
  let walkTimer = null;
  let victoryShown = false;
  let suppressHudFlash = true;

  // Cache all hot DOM references once at startup!
  const $ = (id) => document.getElementById(id);
  const els = {
    toast: $('toast'),
    floorZone: $('floor-zone'),
    floorTitle: $('floor-title'),
    heroCoords: $('hero-coords'),
    proofBadge: $('proof-badge'),
    debuffBadge: $('debuff-badge'),
    boxHp: $('box-hp'),
    boxLv: $('box-lv'),
    boxAgi: $('box-agi'),
    boxAtk: $('box-atk'),
    boxDef: $('box-def'),
    boxMoney: $('box-money'),
    boxExp: $('box-exp'),
    pillYellow: $('pill-yellow'),
    pillBlue: $('pill-blue'),
    pillRed: $('pill-red'),
    pillGreen: $('pill-green'),
    btnToolKeydoor: $('btn-tool-keydoor'),
    btnToolKnife: $('btn-tool-knife'),
    statHp: $('stat-hp'),
    hpPct: $('hp-target-pct'),
    hpBarFill: $('hp-bar-fill'),
    statLv: $('stat-lv'),
    statAgi: $('stat-agi'),
    statCri: $('stat-cri'),
    statAtk: $('stat-atk'),
    statDef: $('stat-def'),
    statAc: $('stat-ac'),
    statDc: $('stat-dc'),
    statMoney: $('stat-money'),
    statExp: $('stat-exp'),
    keyYellow: $('key-yellow'),
    keyBlue: $('key-blue'),
    keyRed: $('key-red'),
    keyGreen: $('key-green'),
    itemKeydoor: $('item-keydoor'),
    itemKnife: $('item-knife'),
    relicFly: $('relic-fly'),
    relicMagicKey: $('relic-magicKey'),
    relicPickaxe: $('relic-pickaxe'),
    relicShoes: $('relic-shoes'),
    relicAmulet: $('relic-amulet'),
    relicI337: $('relic-i337'),
    meta3f: $('meta-3f'),
    metaB5f: $('meta-b5f'),
    eventLog: $('event-log'),
    actionFeed: $('action-feed'),
    hoverInfo: $('hover-info'),
    btnFly: $('btn-fly'),
    btnShop: $('btn-shop'),
    btnUndo: $('btn-undo'),
    flyBanner: $('fly-banner'),
    flyBannerText: $('fly-banner-text'),
    btnQuickFlyTarget: $('btn-quick-fly-target'),
    guideHeading: $('guide-heading'),
    guideProgress: $('guide-progress-text'),
    btnSyncStep: $('btn-sync-step'),
    btnAutoplay: $('btn-autoplay'),
    guardrailCard: $('guardrail-card'),
    guardrailHeadline: $('guardrail-headline'),
    guardrailDetail: $('guardrail-detail'),
    stepKindBadge: $('step-kind-badge'),
    stepNumLabel: $('step-num-label'),
    stepHpDelta: $('step-hp-delta'),
    stepTitle: $('step-title'),
    stepDetail: $('step-detail'),
    stepExpectedStats: $('step-expected-stats'),
    phaseGrid: $('phase-grid'),
    phaseSummary: $('phase-summary'),
    stepList: $('step-list'),
    modalShop: $('modal-shop'),
    modalFly: $('modal-fly'),
    modalBook: $('modal-book'),
    modalDialog: $('modal-dialog'),
    modalVictory: $('modal-victory'),
  };

  // Dirty-checking snapshots so idle/walk ticks do near-zero DOM work
  const prevHud = {};
  const prevGuide = {
    stepIdx: -2,
    actionIdx: -2,
    synced: null,
    autoPlaying: null,
    phaseId: -1,
    guardSig: '',
  };
  let phaseChipEls = [];

  // Virtualized Step List State (recycled fixed pool of ~22 rows!)
  const vList = {
    phaseId: -1,
    filterMajor: false,
    ids: [],          // step indices shown in current phase
    spacer: null,
    pool: [],         // recycled DOM row objects { el, idxEl, titleEl, hpEl, stepId }
    scrollRaf: 0,
  };

  function initVirtualStepList() {
    const spacer = document.createElement('div');
    spacer.className = 'step-list-spacer';
    els.stepList.innerHTML = '';
    els.stepList.appendChild(spacer);
    vList.spacer = spacer;

    // Single delegated click listener for all steps (zero per-row listeners!)
    els.stepList.addEventListener('click', (ev) => {
      const row = ev.target.closest('.step-row');
      if (!row || row.dataset.step === undefined) return;
      const id = Number(row.dataset.step);
      stopWalkQueue();
      closeAllModals();
      suppressHudFlash = true;
      guide.jumpToStep(id);
      renderer.clearOverlays();
      pushFeed({
        kind: 'event',
        badge: '跳转',
        floor: engine.floor,
        main: `跳至 #${id + 1} ${guideData.steps[id]?.title || ''}`,
        detail: `HP ${engine.hp.toLocaleString()}`,
        detailTone: 'gold',
      });
      suppressHudFlash = false;
    });

    els.stepList.addEventListener('scroll', () => {
      if (!vList.scrollRaf) {
        vList.scrollRaf = requestAnimationFrame(() => {
          vList.scrollRaf = 0;
          paintVirtualRows();
        });
      }
    }, { passive: true });
  }

  function ensureVirtualPool(needed) {
    while (vList.pool.length < needed) {
      const el = document.createElement('div');
      el.className = 'step-row';
      const idxEl = document.createElement('span');
      idxEl.className = 's-idx';
      const titleEl = document.createElement('span');
      titleEl.className = 's-title';
      const hpEl = document.createElement('span');
      hpEl.className = 's-hp';
      el.append(idxEl, titleEl, hpEl);
      vList.spacer.appendChild(el);
      vList.pool.push({ el, idxEl, titleEl, hpEl, stepId: -1 });
    }
  }

  function rebuildVirtualIds(phase) {
    const ids = [];
    const majorOnly = guide.filterMajorOnly;
    for (let id = phase.startStep; id <= phase.endStep; id++) {
      if (!majorOnly || guideData.steps[id].major || id === guide.stepIdx) {
        ids.push(id);
      }
    }
    vList.phaseId = phase.id;
    vList.filterMajor = majorOnly;
    vList.ids = ids;
    vList.spacer.style.height = `${ids.length * STEP_ROW_STRIDE}px`;
  }

  function scrollVirtualToCurrentStep() {
    const pos = vList.ids.indexOf(guide.stepIdx);
    if (pos < 0) return;
    const viewH = els.stepList.clientHeight || 260;
    const top = pos * STEP_ROW_STRIDE;
    const curScroll = els.stepList.scrollTop;
    if (top < curScroll) {
      els.stepList.scrollTop = Math.max(0, top - STEP_ROW_STRIDE);
    } else if (top + STEP_ROW_STRIDE > curScroll + viewH) {
      els.stepList.scrollTop = Math.max(0, top - viewH + STEP_ROW_STRIDE * 2);
    }
  }

  function paintVirtualRows() {
    const total = vList.ids.length;
    const viewH = els.stepList.clientHeight || 260;
    const scrollTop = els.stepList.scrollTop;
    const overscan = 3;
    const first = Math.max(0, Math.floor(scrollTop / STEP_ROW_STRIDE) - overscan);
    const visibleCount = Math.ceil(viewH / STEP_ROW_STRIDE) + overscan * 2 + 1;
    const last = Math.min(total, first + visibleCount);
    const count = last - first;

    ensureVirtualPool(count);

    const curStep = guide.stepIdx;
    for (let i = 0; i < count; i++) {
      const rowPos = first + i;
      const stepId = vList.ids[rowPos];
      const st = guideData.steps[stepId];
      const slot = vList.pool[i];

      slot.el.style.display = 'flex';
      slot.el.style.transform = `translateY(${rowPos * STEP_ROW_STRIDE}px)`;

      const cls = `step-row${st.major ? ' major' : ''}${stepId < curStep ? ' done' : ''}${stepId === curStep ? ' current' : ''}`;
      if (slot.el.className !== cls) slot.el.className = cls;

      if (slot.stepId !== stepId) {
        slot.stepId = stepId;
        slot.el.dataset.step = String(stepId);
        slot.idxEl.textContent = `#${stepId + 1}`;
        slot.titleEl.textContent = st.title;
        if (st.hpDelta > 0) {
          slot.hpEl.textContent = `+${formatCompactNum(st.hpDelta)}`;
          slot.hpEl.className = 's-hp pos';
        } else if (st.hpDelta < 0) {
          slot.hpEl.textContent = formatCompactNum(st.hpDelta);
          slot.hpEl.className = 's-hp neg';
        } else {
          slot.hpEl.textContent = '';
          slot.hpEl.className = 's-hp';
        }
      }
    }

    for (let i = count; i < vList.pool.length; i++) {
      vList.pool[i].el.style.display = 'none';
    }
  }

  function showToast(msg) {
    els.toast.textContent = msg;
    els.toast.classList.remove('hidden');
    clearTimeout(els.toast._timer);
    els.toast._timer = setTimeout(() => els.toast.classList.add('hidden'), 2400);
  }

  function stopWalkQueue() {
    walkQueue = [];
    clearTimeout(walkTimer);
    walkTimer = null;
  }

  // Live Scrolling Action Feed (newest at top, smart merging for repeated shop/poison events)
  const MAX_FEED_ITEMS = 32;
  const feedItems = [];

  function shortFloorTag(fid) {
    if (!fid) return '';
    if (fid.startsWith('main')) return fid === 'main0' ? '入口' : `${fid.slice(4)}F`;
    if (fid.startsWith('base')) return `B${fid.slice(4)}F`;
    if (fid.startsWith('MOTA')) return `M${fid.slice(4)}`;
    return fid;
  }

  function formatShopDeltaSummary(deltas) {
    const g = [];
    const c = [];
    if (deltas.lv > 0) g.push(`+${deltas.lv}LV`);
    if (deltas.hp > 0) g.push(`+${formatCompactNum(deltas.hp)}HP`);
    if (deltas.atk > 0) g.push(`+${deltas.atk}攻`);
    if (deltas.def > 0) g.push(`+${deltas.def}防`);
    if (deltas.yellowKey > 0) g.push(`+${deltas.yellowKey}黄`);
    if (deltas.blueKey > 0) g.push(`+${deltas.blueKey}蓝`);
    if (deltas.redKey > 0) g.push(`+${deltas.redKey}红`);
    if (deltas.keydoor > 0) g.push(`+${deltas.keydoor}门`);
    if (deltas.money > 0) g.push(`+$${deltas.money.toLocaleString()}`);
    if (deltas.money < 0) c.push(`-$${Math.abs(deltas.money).toLocaleString()}`);
    if (deltas.exp < 0) c.push(`-${Math.abs(deltas.exp).toLocaleString()}E`);
    if (deltas.yellowKey < 0) c.push(`-${Math.abs(deltas.yellowKey)}黄`);
    if (deltas.blueKey < 0) c.push(`-${Math.abs(deltas.blueKey)}蓝`);
    if (deltas.redKey < 0) c.push(`-${Math.abs(deltas.redKey)}红`);
    return `${g.join(' ')}${g.length && c.length ? ' / ' : ''}${c.join(' ')}`;
  }

  function renderFeedDOM() {
    if (!els.actionFeed) return;
    const frag = document.createDocumentFragment();
    for (let i = 0; i < feedItems.length; i++) {
      const it = feedItems[i];
      const row = document.createElement('div');
      row.className = `feed-row ${it.kind}${i === 0 ? ' newest' : ''}`;
      const badge = document.createElement('span');
      badge.className = `feed-badge ${it.kind}`;
      badge.textContent = it.badge;
      const fl = document.createElement('span');
      fl.className = 'feed-floor';
      fl.textContent = it.floorTag;
      const main = document.createElement('span');
      main.className = 'feed-main';
      main.textContent = it.main;
      row.append(badge, fl, main);
      if (it.count > 1) {
        const cnt = document.createElement('span');
        cnt.className = 'feed-count';
        cnt.textContent = `×${it.count}`;
        row.appendChild(cnt);
      }
      if (it.detail) {
        const det = document.createElement('span');
        det.className = `feed-detail ${it.detailTone || ''}`;
        det.textContent = it.detail;
        row.appendChild(det);
      }
      frag.appendChild(row);
    }
    els.actionFeed.innerHTML = '';
    els.actionFeed.appendChild(frag);
  }

  function pushFeed(entry) {
    const now = performance.now();
    const top = feedItems[0];
    if (
      entry.mergeKey &&
      top &&
      top.mergeKey === entry.mergeKey &&
      now - top.updated < 4000
    ) {
      top.count += 1;
      top.updated = now;
      if (entry.deltas && top.deltas) {
        for (const [k, v] of Object.entries(entry.deltas)) {
          if (typeof v === 'number') top.deltas[k] = (top.deltas[k] || 0) + v;
        }
        if (entry.kind === 'shop') {
          top.detail = formatShopDeltaSummary(top.deltas);
        } else if (entry.mergeKey === 'poison_tick') {
          top.detail = `${top.deltas.hp} HP`;
        }
      }
      renderFeedDOM();
      return;
    }

    feedItems.unshift({
      kind: entry.kind || 'event',
      badge: entry.badge || '事件',
      floorTag: shortFloorTag(entry.floor || engine.floor),
      main: entry.main || '',
      detail: entry.detail || '',
      detailTone: entry.detailTone || '',
      mergeKey: entry.mergeKey || null,
      deltas: entry.deltas ? { ...entry.deltas } : null,
      count: 1,
      updated: now,
    });
    if (feedItems.length > MAX_FEED_ITEMS) feedItems.length = MAX_FEED_ITEMS;
    renderFeedDOM();
  }

  function clearFeed() {
    feedItems.length = 0;
    renderFeedDOM();
  }

  // HUD Stat Delta Flash helper
  function flashStatDelta(hostEl, diff, formatter) {
    if (suppressHudFlash || !hostEl || !diff) return;
    const isPos = diff > 0;
    const cls = isPos ? 'flash-pos' : 'flash-neg';
    hostEl.classList.remove('flash-pos', 'flash-neg');
    void hostEl.offsetWidth;
    hostEl.classList.add(cls);
    clearTimeout(hostEl._flashTimer);
    hostEl._flashTimer = setTimeout(() => hostEl.classList.remove('flash-pos', 'flash-neg'), 620);

    // Replace any previous chip on this box so rapid shop buys stay crisp
    const prevChip = hostEl.querySelector('.hud-delta');
    if (prevChip) prevChip.remove();
    const chip = document.createElement('span');
    chip.className = `hud-delta ${isPos ? 'pos' : 'neg'}`;
    chip.textContent = formatter ? formatter(diff) : (isPos ? `+${diff}` : `${diff}`);
    hostEl.appendChild(chip);
    setTimeout(() => chip.remove(), 900);
  }

  engine.onEvent = (ev) => {
    const px = ev.x ?? engine.x;
    const py = ev.y ?? engine.y;

    if (ev.type === 'battle') {
      const hpD = ev.hpDelta || 0;
      sfx.play(hpD >= 0 ? 'heal' : 'battle');
      renderer.addHitFlash(px, py, hpD > 0 ? '#4ade80' : hpD === 0 ? '#6ee7b7' : '#fb923c');
      const rewParts = [];
      if (ev.moneyGain) rewParts.push(`+$${ev.moneyGain}`);
      if (ev.expGain) rewParts.push(`+${ev.expGain}E`);
      const rewStr = rewParts.join(' ');
      if (hpD > 0) {
        renderer.addPopup(px, py, `✦ +${formatCompactNum(hpD)} HP`, '#4ade80', { duration: 1450 });
        if (rewStr) renderer.addPopup(px, py, rewStr, '#fde047', { duration: 1150 });
      } else if (hpD === 0) {
        renderer.addPopup(px, py, rewStr ? `⚔️ 无伤 · ${rewStr}` : '⚔️ 无伤击杀', '#6ee7b7');
      } else {
        renderer.addPopup(px, py, rewStr ? `⚔️ ${formatCompactNum(hpD)} · ${rewStr}` : `⚔️ ${formatCompactNum(hpD)} HP`, '#fb923c');
      }
      const hpStr = hpD > 0 ? `+${formatCompactNum(hpD)} HP` : hpD === 0 ? '无伤' : `${formatCompactNum(hpD)} HP`;
      pushFeed({
        kind: 'battle',
        badge: '战斗',
        floor: ev.floor,
        main: `击败【${ev.enemyName || ev.enemyId}】`,
        detail: `${hpStr}${rewStr ? ' · ' + rewStr : ''}`,
        detailTone: hpD >= 0 ? 'pos' : 'neg',
      });
    } else if (ev.type === 'item') {
      const bid = ev.itemId || '';
      const d = ev.deltas || {};
      const isKey = bid === 'yellowKey' || bid === 'blueKey' || bid === 'redKey' || bid === 'greenKey' || bid === 'bigKey';
      sfx.play((ev.hpDelta || 0) > 0 ? 'heal' : 'item');

      let popText = `✨ ${ev.itemName || bid}`;
      let popColor = '#7dd3fc';
      let popDur = 1300;
      if (bid === 'yellowKey') { popText = '🗝️ +1 黄钥匙'; popColor = '#facc15'; }
      else if (bid === 'blueKey') { popText = '🗝️ +1 蓝钥匙'; popColor = '#38bdf8'; }
      else if (bid === 'redKey') { popText = '🗝️ +1 红钥匙'; popColor = '#f87171'; }
      else if (bid === 'greenKey') { popText = '⛏️ +1 花钥匙'; popColor = '#34d399'; }
      else if (bid === 'bigKey') { popText = '🗝️ 全钥匙 +1'; popColor = '#fde047'; }
      else if (bid === 'redGem') { popText = `💎 +${d.atk || 2} 攻击`; popColor = '#fca5a5'; }
      else if (bid === 'blueGem') { popText = `💎 +${d.def || 2} 防御`; popColor = '#93c5fd'; }
      else if (bid === 'greenGem') { popText = `💎 +${d.agi || 1} 敏捷`; popColor = '#6ee7b7'; }
      else if (bid === 'redPotion' || bid === 'bluePotion' || bid === 'greenPotion') {
        popText = `🧪 +${formatCompactNum(ev.hpDelta || 0)} HP`;
        popColor = '#4ade80';
      } else if (bid === 'superPotion') {
        popText = `✨ 圣水 HP ×2 (+${formatCompactNum(ev.hpDelta || 0)})!`;
        popColor = '#f0abfc';
        popDur = 1750;
        renderer.addHitFlash(px, py, '#f0abfc');
      } else if (bid.startsWith('sword')) {
        popText = `⚔️ ${ev.itemName} +${d.atk || 0}攻`;
        popColor = '#fda4af';
        popDur = 1550;
        renderer.addHitFlash(px, py, '#fda4af');
      } else if (bid.startsWith('shield')) {
        popText = `🛡️ ${ev.itemName} +${d.def || 0}防`;
        popColor = '#93c5fd';
        popDur = 1550;
        renderer.addHitFlash(px, py, '#93c5fd');
      } else if (bid === 'moneyPocket') {
        popText = `💰 +$${d.money || 200} 金币`;
        popColor = '#fde047';
      } else if (bid === 'Lvupfly') {
        popText = '🪶 跃进 +1LV (+400血 +5攻防)';
        popColor = '#fbbf24';
        popDur = 1600;
      } else if (bid === 'poisonWine') {
        popText = '🍶 抗毒剂 · 解毒!';
        popColor = '#86efac';
      } else if (bid === 'weakWine') {
        popText = '🍶 火酒 · 解衰弱!';
        popColor = '#fde68a';
      } else if (bid === 'knife') {
        popText = `🗡️ 神剑 +${d.knife || 1}`;
        popColor = '#fde047';
      } else if (bid === 'keydoor') {
        popText = `🚪 随意门 +${d.keydoor || 1}`;
        popColor = '#e879f9';
      } else if (bid === 'agi_fly') {
        popText = '🪶 加速之翼 +3 敏捷';
        popColor = '#2dd4bf';
      } else if (ev.summary) {
        popText = `✨ ${ev.itemName} (${ev.summary})`;
      }
      renderer.addPopup(px, py, popText, popColor, { duration: popDur });
      pushFeed({
        kind: isKey ? 'key' : 'item',
        badge: isKey ? '钥匙' : '拾取',
        floor: ev.floor,
        main: `获得【${ev.itemName || bid}】`,
        detail: ev.summary || '',
        detailTone: isKey ? 'gold' : 'pos',
      });
    } else if (ev.type === 'door') {
      sfx.play('door');
      const doorColors = {
        yellowDoor: '#facc15',
        blueDoor: '#38bdf8',
        redDoor: '#f87171',
        greenDoor: '#34d399',
        steelDoor: '#cbd5e1',
        specialDoor: '#c084fc',
      };
      const col = doorColors[ev.doorId] || '#fbbf24';
      renderer.addHitFlash(px, py, col);
      renderer.addPopup(px, py, `🚪 ${ev.doorName || '开门'} (${ev.keyCostText || ''})`, col, { duration: 1150 });
      pushFeed({
        kind: 'door',
        badge: '开门',
        floor: ev.floor,
        main: `开启【${ev.doorName || '门'}】`,
        detail: ev.keyCostText || '',
        detailTone: ev.keyId ? 'neg' : '',
      });
    } else if (ev.type === 'shop') {
      sfx.play('shop');
      renderer.showShopBanner(ev);
      const popLabel = ev.gainText ? `🏪 ${ev.gainText}` : `🏪 ${ev.label || '交易'}`;
      renderer.addPopup(engine.x, engine.y, popLabel, '#fde047', { duration: 1100 });
      pushFeed({
        kind: 'shop',
        badge: '商店',
        floor: ev.floor,
        main: `${ev.shopName} · ${ev.label}`,
        detail: formatShopDeltaSummary(ev.deltas || {}),
        detailTone: 'gold',
        mergeKey: `shop:${ev.shopId}:${ev.choiceIdx}`,
        deltas: ev.deltas || {},
      });
    } else if (ev.type === 'tool') {
      sfx.play('item');
      const col = ev.tool === 'shoes' ? '#38bdf8' : '#e879f9';
      renderer.addHitFlash(px, py, col);
      const pop = ev.tool === 'keydoor'
        ? '🚪 随意门 → 黄门 (-1)'
        : ev.tool === 'knife'
          ? `🗡️ 神剑 → 绿史莱姆`
          : '❄️ 消除血网 (0伤)';
      renderer.addPopup(px, py, pop, col, { duration: 1350 });
      pushFeed({
        kind: 'tool',
        badge: '道具',
        floor: ev.floor,
        main: ev.title || '使用道具',
        detail: ev.summary || '',
      });
    } else if (ev.type === 'fly') {
      sfx.play('fly');
      renderer.showTransition(ev);
      pushFeed({
        kind: 'fly',
        badge: '传送',
        floor: ev.toFloor || ev.floor,
        main: `黄金色羽根：${ev.fromTitle} → ${ev.toTitle}`,
        detail: '羽毛传送',
        detailTone: 'gold',
      });
    } else if (ev.type === 'floor') {
      renderer.showTransition(ev);
      const isPortal = ev.cause === 'portal';
      pushFeed({
        kind: isPortal ? 'fly' : 'floor',
        badge: isPortal ? '传送门' : ev.cause === 'stair_down' ? '下楼' : '上楼',
        floor: ev.toFloor || ev.floor,
        main: `${ev.fromTitle} → ${ev.toTitle}`,
      });
    } else if (ev.type === 'damage') {
      sfx.play('battle');
      renderer.addHitFlash(px, py, '#f87171');
      renderer.addPopup(px, py, `🔥 血网 ${ev.hpDelta} HP`, '#f87171');
      pushFeed({
        kind: 'damage',
        badge: '受伤',
        floor: ev.floor,
        main: ev.title || '环境扣血',
        detail: `${ev.hpDelta} HP`,
        detailTone: 'neg',
      });
    } else if (ev.type === 'poison_tick') {
      renderer.addPopup(px, py, `☠️ ${ev.hpDelta} 毒`, '#86efac', { duration: 750 });
      pushFeed({
        kind: 'damage',
        badge: '中毒',
        floor: ev.floor,
        main: '中毒步损',
        detail: `${ev.hpDelta} HP`,
        detailTone: 'neg',
        mergeKey: 'poison_tick',
        deltas: { hp: ev.hpDelta },
      });
    } else if (ev.type === 'debuff' || ev.type === 'cure') {
      sfx.play(ev.type === 'debuff' ? 'warn' : 'heal');
      const col = ev.type === 'cure' ? '#86efac' : ev.debuff === 'poison' ? '#4ade80' : '#c084fc';
      renderer.addPopup(px, py, ev.title || ev.text, col, { duration: 1500 });
      pushFeed({
        kind: ev.type === 'debuff' ? 'damage' : 'event',
        badge: ev.type === 'debuff' ? '异常' : '恢复',
        floor: ev.floor,
        main: ev.title || ev.text,
        detail: ev.summary || '',
        detailTone: ev.type === 'cure' ? 'pos' : 'neg',
      });
    } else if (ev.type === 'event' || ev.type === 'victory') {
      if (ev.summary || ev.type === 'victory') {
        renderer.addPopup(px, py, `✦ ${ev.summary || '通关胜利！'}`, '#fde047', { duration: 1650 });
      }
      pushFeed({
        kind: 'event',
        badge: ev.type === 'victory' ? '通关' : '事件',
        floor: ev.floor,
        main: ev.text,
        detail: ev.summary || '',
        detailTone: 'gold',
      });
    } else if (ev.type === 'npc') {
      pushFeed({
        kind: 'event',
        badge: 'NPC',
        floor: ev.floor,
        main: ev.text,
      });
    } else if (ev.type === 'warn') {
      sfx.play('warn');
    }
  };

  function setIfChanged(key, val, apply) {
    if (prevHud[key] !== val) {
      prevHud[key] = val;
      apply(val);
    }
  }

  function updateHUD() {
    const e = engine;

    setIfChanged('floor', e.floor, (fid) => {
      const fl = gameData.floors[fid];
      if (fid.startsWith('MOTA')) {
        els.floorZone.textContent = '魔塔隐藏层';
        els.floorZone.className = 'zone-tag mota';
      } else if (fid.startsWith('base')) {
        els.floorZone.textContent = '地下层';
        els.floorZone.className = 'zone-tag base';
      } else {
        els.floorZone.textContent = '主塔';
        els.floorZone.className = 'zone-tag';
      }
      els.floorTitle.textContent = fl.title;
    });

    const coordStr = `(${e.x}, ${e.y})`;
    setIfChanged('coords', coordStr, (v) => { els.heroCoords.textContent = v; });

    const proofKey = e.proof ? `${e.proofType}:${e.proofLv}` :
      (e.items.proof_sage || e.items.proof_brave || e.items.proof_tyrant ? 'pending' : 'none');
    setIfChanged('proof', proofKey, () => {
      if (e.proof && e.proofType) {
        const names = { sage: '贤者之证', brave: '勇者之证', tyrant: '霸者之证' };
        els.proofBadge.textContent = `✦ ${names[e.proofType]} Lv${e.proofLv}`;
        els.proofBadge.className = `proof-badge ${e.proofType}`;
      } else if (proofKey === 'pending') {
        els.proofBadge.textContent = '待鉴定神秘徽章';
        els.proofBadge.className = 'proof-badge none';
      } else {
        els.proofBadge.textContent = '未鉴定徽章';
        els.proofBadge.className = 'proof-badge none';
      }
    });

    const debuffKey = e.poison ? 'poison' : e.weak ? 'weak' : 'none';
    setIfChanged('debuff', debuffKey, (dk) => {
      if (dk === 'poison') {
        els.debuffBadge.textContent = '☠️ 中毒 (-5/步)';
        els.debuffBadge.className = 'debuff-badge poison';
      } else if (dk === 'weak') {
        els.debuffBadge.textContent = '⚡ 衰弱 (属性减半)';
        els.debuffBadge.className = 'debuff-badge weak';
      } else {
        els.debuffBadge.className = 'debuff-badge hidden';
      }
    });

    const targetHp = activeRouteCfg.hp;
    const prevHpVal = prevHud.hpRaw;
    setIfChanged('hp', `${activeEmblemKey}:${e.hp}`, () => {
      const hp = e.hp;
      if (typeof prevHpVal === 'number' && prevHpVal !== hp) {
        flashStatDelta(els.boxHp, hp - prevHpVal, (d) => `${d > 0 ? '+' : ''}${formatCompactNum(d)}`);
      }
      prevHud.hpRaw = hp;
      els.statHp.textContent = hp.toLocaleString();
      const pct = Math.min(100, (hp / targetHp) * 100);
      els.hpPct.textContent = `${pct.toFixed(pct >= 10 ? 1 : 2)}%`;
      els.hpBarFill.style.width = `${Math.max(1.5, Math.min(100, Math.pow(Math.max(0, hp) / targetHp, 0.32) * 100))}%`;
    });

    const flashNum = (key, val, hostEl, apply, fmt) => {
      const old = prevHud[key];
      if (old !== val) {
        prevHud[key] = val;
        apply(val);
        if (typeof old === 'number') flashStatDelta(hostEl, val - old, fmt);
      }
    };

    flashNum('lv', e.lv, els.boxLv, (v) => { els.statLv.textContent = v; });
    flashNum('agi', e.agi, els.boxAgi, (v) => { els.statAgi.textContent = v; });
    setIfChanged('cri', e.cri, (v) => { els.statCri.textContent = v; });
    flashNum('atk', e.atk, els.boxAtk, (v) => { els.statAtk.textContent = v; });
    flashNum('def', e.def, els.boxDef, (v) => { els.statDef.textContent = v; });
    setIfChanged('ac', e.atkCritical, (v) => { els.statAc.textContent = `临界 ${v}`; });
    setIfChanged('dc', e.defCritical, (v) => { els.statDc.textContent = `临界 ${v}`; });
    flashNum('money', e.money, els.boxMoney, (v) => { els.statMoney.textContent = v.toLocaleString(); }, (d) => `${d > 0 ? '+' : '-'}$${Math.abs(d).toLocaleString()}`);
    flashNum('exp', e.exp, els.boxExp, (v) => { els.statExp.textContent = v.toLocaleString(); }, (d) => `${d > 0 ? '+' : ''}${d.toLocaleString()}`);

    flashNum('yk', e.items.yellowKey, els.pillYellow, (v) => { els.keyYellow.textContent = v; });
    flashNum('bk', e.items.blueKey, els.pillBlue, (v) => { els.keyBlue.textContent = v; });
    flashNum('rk', e.items.redKey, els.pillRed, (v) => { els.keyRed.textContent = v; });
    flashNum('gk', e.items.greenKey, els.pillGreen, (v) => { els.keyGreen.textContent = v; });
    flashNum('kd', e.items.keydoor, els.btnToolKeydoor, (v) => { els.itemKeydoor.textContent = v; });
    flashNum('kn', e.items.knife, els.btnToolKnife, (v) => { els.itemKnife.textContent = v; });

    const relicBits =
      (e.items.fly > 0 ? 1 : 0) |
      (e.items.magicKey > 0 ? 2 : 0) |
      (e.items.pickaxe > 0 ? 4 : 0) |
      (e.items.shoes > 0 ? 8 : 0) |
      (e.items.magic_amulet > 0 ? 16 : 0) |
      (e.items.I337 > 0 ? 32 : 0);
    setIfChanged('relics', relicBits, (bits) => {
      els.relicFly.classList.toggle('off', !(bits & 1));
      els.relicMagicKey.classList.toggle('off', !(bits & 2));
      els.relicPickaxe.classList.toggle('off', !(bits & 4));
      els.relicShoes.classList.toggle('off', !(bits & 8));
      els.relicAmulet.classList.toggle('off', !(bits & 16));
      els.relicI337.classList.toggle('off', !(bits & 32));
    });

    setIfChanged('s3f', e.shop3fTimes, (v) => { els.meta3f.textContent = v; });
    setIfChanged('sb5f', e.shopB5fTimes, (v) => { els.metaB5f.textContent = v; });
    setIfChanged('msg', e.lastMessage, (v) => { els.eventLog.textContent = v; });

    const canFly = e.canFlyFrom(e.floor);
    setIfChanged('canFly', canFly, (v) => { els.btnFly.disabled = !v; });
    const canShop = e.canUseQuickShop() && e.shopsVisited.size > 0;
    setIfChanged('canShop', canShop, (v) => { els.btnShop.disabled = !v; });
    const canUndo = e.undoStack.length > 0;
    setIfChanged('canUndo', canUndo, (v) => { els.btnUndo.disabled = !v; });

    // Fly hint banner on canvas (hide during automated playback so transition banner stays clean!)
    const ct = renderer.showGuideOverlay && !guide.autoPlaying && !guide.stepAnimating
      ? guide.getCanvasTarget()
      : null;
    const flyTargetFloor = ct && ct.isFlyHint && ct.targetFloor ? ct.targetFloor : '';
    setIfChanged('flyBanner', flyTargetFloor, (tf) => {
      if (tf) {
        els.flyBannerText.textContent = `攻略目标在 ${gameData.floors[tf].title}`;
        els.btnQuickFlyTarget.dataset.floor = tf;
        els.flyBanner.classList.remove('hidden');
      } else {
        els.flyBanner.classList.add('hidden');
      }
    });

    if (!e.activeShop) {
      els.modalShop.classList.add('hidden');
    }
    if (!e.activeDialog) {
      els.modalDialog.classList.add('hidden');
    }
    if (!guide.autoPlaying && !guide.stepAnimating && !guide.synced) {
      if (e.activeShop) {
        renderShopModal();
        els.modalShop.classList.remove('hidden');
      } else if (e.activeDialog) {
        renderDialogModal();
        els.modalDialog.classList.remove('hidden');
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

    if (prevGuide.stepIdx !== guide.stepIdx || prevGuide.actionIdx !== guide.actionIdx) {
      els.guideProgress.textContent =
        `步骤 ${Math.min(guide.stepIdx + 1, guideData.steps.length)} / ${guideData.steps.length.toLocaleString()} · 动作 ${guide.actionIdx.toLocaleString()} / ${routeActions.length.toLocaleString()}`;
      prevGuide.actionIdx = guide.actionIdx;
    }

    if (prevGuide.synced !== guide.synced) {
      prevGuide.synced = guide.synced;
      els.btnSyncStep.classList.toggle('hidden', guide.synced);
    }

    if (prevGuide.autoPlaying !== guide.autoPlaying) {
      prevGuide.autoPlaying = guide.autoPlaying;
      els.btnAutoplay.textContent = guide.autoPlaying ? '⏸ 暂停演示' : '▶ 自动演示';
      els.btnAutoplay.classList.toggle('playing', guide.autoPlaying);
    }

    // Guardrail card (dirty-checked!)
    const gr = guide.evaluateGuardrail();
    const gSig = `${gr.status}|${gr.headline}|${gr.detail}`;
    if (prevGuide.guardSig !== gSig) {
      prevGuide.guardSig = gSig;
      els.guardrailCard.className = `guardrail-card ${gr.status}`;
      els.guardrailHeadline.textContent = gr.headline;
      els.guardrailDetail.textContent = gr.detail;
    }

    // Current step card + Virtual step list (ONLY update when stepIdx or phase actually changes!)
    const stepChanged = prevGuide.stepIdx !== guide.stepIdx;
    const phaseChanged = prevGuide.phaseId !== phase.id;

    if (stepChanged) {
      prevGuide.stepIdx = guide.stepIdx;
      if (st) {
        const kindMap = {
          battle: '战斗', item: '拾取', shop: '商店', door: '开门',
          tool: '道具', npc: '事件', victory: '通关',
        };
        els.stepKindBadge.textContent = kindMap[st.kind] || st.kind;
        els.stepKindBadge.className = `kind-badge ${st.kind}`;
        els.stepNumLabel.textContent = `#${st.id + 1} · ${gameData.floors[st.floor]?.title || st.floor}`;
        if (st.hpDelta > 0) {
          els.stepHpDelta.textContent = `+${st.hpDelta.toLocaleString()} HP`;
          els.stepHpDelta.className = 'hp-delta pos';
        } else if (st.hpDelta < 0) {
          els.stepHpDelta.textContent = `${st.hpDelta.toLocaleString()} HP`;
          els.stepHpDelta.className = 'hp-delta neg';
        } else {
          els.stepHpDelta.textContent = '';
          els.stepHpDelta.className = 'hp-delta';
        }
        els.stepTitle.textContent = st.title;
        els.stepDetail.textContent = st.detail;
        const es = st.stats;
        els.stepExpectedStats.textContent =
          `预期：HP ${es.hp.toLocaleString()} · LV ${es.lv} · ATK ${es.atk} · DEF ${es.def} · AGI ${es.agi} · $${es.money}`;
      } else {
        els.stepTitle.textContent = `🎉 全部 ${guideData.steps.length.toLocaleString()} 步最优路线已完成！`;
        els.stepDetail.textContent = `已达成 ${activeRouteCfg.hp.toLocaleString()} HP ${activeRouteCfg.ending} 真结局。`;
        els.stepHpDelta.textContent = `${activeRouteCfg.hp.toLocaleString()} HP`;
        els.stepHpDelta.className = 'hp-delta pos';
        els.stepExpectedStats.textContent = '';
      }
    }

    if (phaseChanged) {
      if (prevGuide.phaseId >= 0 && phaseChipEls[prevGuide.phaseId]) {
        phaseChipEls[prevGuide.phaseId].classList.remove('active');
      }
      if (phaseChipEls[phase.id]) {
        phaseChipEls[phase.id].classList.add('active');
      }
      prevGuide.phaseId = phase.id;
      els.phaseSummary.textContent = `${phase.title}：${phase.summary}`;
      rebuildVirtualIds(phase);
    } else if (vList.filterMajor !== guide.filterMajorOnly) {
      rebuildVirtualIds(phase);
    }

    if (stepChanged || phaseChanged) {
      if (!guide.autoPlaying || phaseChanged) {
        scrollVirtualToCurrentStep();
      }
      paintVirtualRows();
    }
  }

  function renderPhaseGrid() {
    els.phaseGrid.innerHTML = '';
    phaseChipEls = [];
    for (const p of guideData.phases) {
      const btn = document.createElement('button');
      btn.className = 'phase-chip';
      btn.dataset.phase = String(p.id);
      btn.title = `${p.title}\n${p.startHp.toLocaleString()} → ${p.endHp.toLocaleString()} HP (${p.stepCount} 步)`;
      btn.innerHTML = `<span class="pnum">P${p.id + 1}</span><span class="pname">${p.shortTitle}</span>`;
      btn.addEventListener('click', () => {
        stopWalkQueue();
        closeAllModals();
        suppressHudFlash = true;
        guide.jumpToPhase(p.id);
        renderer.clearOverlays();
        clearFeed();
        pushFeed({
          kind: 'event',
          badge: `P${p.id + 1}`,
          floor: engine.floor,
          main: `已跳转至 ${p.title}`,
          detail: `HP ${engine.hp.toLocaleString()}`,
          detailTone: 'gold',
        });
        suppressHudFlash = false;
      });
      els.phaseGrid.appendChild(btn);
      phaseChipEls.push(btn);
    }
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
            els.modalFly.classList.add('hidden');
            guide.onManualAction();
          }
        });
        grid.appendChild(btn);
      }
      body.appendChild(grid);
    }
    els.modalFly.classList.remove('hidden');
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
    els.modalBook.classList.remove('hidden');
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
        els.modalDialog.classList.add('hidden');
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
    els.modalVictory.classList.remove('hidden');
  }

  async function copyH5Route() {
    const cfg = activeRouteCfg;
    try {
      let text = h5routeCache.get(cfg.key);
      if (!text) {
        text = (await fetch(cfg.h5routeFile).then((r) => r.text())).trim();
        h5routeCache.set(cfg.key, text);
      }
      await navigator.clipboard.writeText(text);
      showToast(`已复制【${cfg.label}】官方 ${text.length.toLocaleString()} 字 .h5route 录像串！（${cfg.hp.toLocaleString()} HP）`);
    } catch {
      const text = h5routeCache.get(cfg.key);
      if (text) {
        const ta = document.createElement('textarea');
        ta.value = text;
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
        showToast(`已复制【${cfg.label}】官方 .h5route 录像串！`);
      }
    }
  }

  let switchingEmblem = false;
  function updateEmblemChrome() {
    const cfg = activeRouteCfg;
    document.querySelectorAll('.emblem-switch-btn').forEach((btn) => {
      const on = btn.dataset.emblem === cfg.key;
      btn.classList.toggle('active', on);
      if (btn.getAttribute('role') === 'tab') btn.setAttribute('aria-selected', on ? 'true' : 'false');
    });
    if (els.guideHeading) {
      els.guideHeading.textContent = `${cfg.icon} ${cfg.label} · 最优攻略`;
    }
    const copyBtn = $('btn-copy-h5route');
    if (copyBtn) {
      copyBtn.title = `复制【${cfg.label}】可在原版 h5mota.com/games/xinxin 导入回放的官方 ${cfg.h5chars.toLocaleString()} 字录像串`;
    }
  }

  async function switchEmblem(targetKey) {
    const cfg = EMBLEM_ROUTES[targetKey];
    if (!cfg || switchingEmblem) return;
    if (targetKey === activeEmblemKey && guideCache.has(targetKey)) return;
    switchingEmblem = true;
    try {
      stopWalkQueue();
      guide.stopAutoPlay();
      closeAllModals();

      let loaded = guideCache.get(targetKey);
      if (!loaded) {
        showToast(`正在加载【${cfg.label}】最优路线...`);
        const raw = await fetch(cfg.guideFile).then((r) => r.json());
        loaded = expandGuideData(raw, gameData);
        guideCache.set(targetKey, loaded);
      }

      activeEmblemKey = targetKey;
      activeRouteCfg = cfg;
      guideData = loaded.guideData;
      routeActions = loaded.routeActions;
      window.__mota.guideData = guideData;
      window.__mota.routeActions = routeActions;

      engine.reset();
      victoryShown = false;
      suppressHudFlash = true;
      renderer.clearOverlays();
      clearFeed();
      Object.keys(prevHud).forEach((k) => delete prevHud[k]);
      prevGuide.stepIdx = -2;
      prevGuide.actionIdx = -2;
      prevGuide.synced = null;
      prevGuide.autoPlaying = null;
      prevGuide.phaseId = -1;
      prevGuide.guardSig = '';
      vList.phaseId = -1;
      for (const slot of vList.pool) slot.stepId = -1;

      updateEmblemChrome();
      renderPhaseGrid();
      guide.loadRoute(guideData, routeActions, targetKey);
      suppressHudFlash = false;
      els.stepList.scrollTop = 0;
      if (location.hash !== `#${targetKey}`) {
        history.replaceState(null, '', `#${targetKey}`);
      }
      showToast(`已切换至【${cfg.label}】${cfg.hp.toLocaleString()} HP 最优路线（${guideData.steps.length.toLocaleString()} 步）`);
    } catch (err) {
      console.error('Switch emblem failed:', err);
      showToast(`切换【${cfg.label}】失败：${err.message}`);
    } finally {
      switchingEmblem = false;
    }
  }

  function doManualStep(dir) {
    if (guide.autoPlaying || guide.stepAnimating) guide.stopAutoPlay();
    stopWalkQueue();
    renderer.heroStepDurationMs = 82;
    if (engine.step(dir)) {
      guide.onManualAction();
    } else {
      updateHUD();
    }
  }

  function startClickWalk(tx, ty) {
    if (guide.autoPlaying || guide.stepAnimating) guide.stopAutoPlay();
    stopWalkQueue();
    if (engine.activeShop || engine.activeDialog || engine.won) return;
    renderer.heroStepDurationMs = 56;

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
        walkTimer = setTimeout(stepNext, 58);
      }
    };
    stepNext();
  }

  // Canvas pointer events (skip redundant hover text updates when tile unchanged)
  let lastHoverKey = '';
  canvas.addEventListener('mousemove', (ev) => {
    const tile = renderer.getTileFromEvent(ev);
    renderer.hoverTile = tile;
    if (!tile) return;
    const hKey = `${engine.floor}:${engine.mapVersion}:${tile.x},${tile.y}`;
    if (hKey === lastHoverKey) return;
    lastHoverKey = hKey;

    const b = engine.getBlock(engine.floor, tile.x, tile.y);
    const info = engine.getBlockInfo(b);
    if (b === 0) {
      els.hoverInfo.textContent = `空地 (${tile.x}, ${tile.y}) · 点击自动寻路至此`;
    } else if (info.cls === 'enemys') {
      const en = gameData.enemies[info.id];
      const dmg = engine.enemyDamage(info.id);
      const dmgTxt =
        dmg === null ? '无法破防' :
        dmg < 0 ? `贤者回血 +${(-dmg).toLocaleString()} HP` :
        dmg === 0 ? '无伤 (0)' : `预计损血 -${dmg.toLocaleString()} HP`;
      const tags = getEnemySpecialTags(en).map((t) => `[${t.name}]`).join(' ');
      els.hoverInfo.textContent = `【${en.name}】HP:${en.hp} 攻:${en.atk} 防:${en.def} 敏:${en.agi} 暴:${en.cri}% · $${en.money}/${en.exp}EXP · ${dmgTxt} ${tags}`;
    } else if (info.cls === 'items') {
      const it = gameData.items[info.id];
      els.hoverInfo.textContent = `【${it?.name || info.id}】(${tile.x}, ${tile.y}) ${it?.text || ''}`;
    } else if (info.cls === 'npcs') {
      const hint = gameData.npcHints[`${engine.floor}:${tile.x},${tile.y}`];
      els.hoverInfo.textContent = `NPC (${tile.x}, ${tile.y}) ${hint ? '· ' + hint.replace(/\n/g, ' ') : ''}`;
    } else {
      els.hoverInfo.textContent = `${info.name || info.id} (${tile.x}, ${tile.y})`;
    }
  });

  canvas.addEventListener('mouseleave', () => {
    renderer.hoverTile = null;
    lastHoverKey = '';
  });

  canvas.addEventListener('click', (ev) => {
    const tile = renderer.getTileFromEvent(ev);
    if (tile) startClickWalk(tile.x, tile.y);
  });

  window.addEventListener('keydown', (ev) => {
    if (ev.target.tagName === 'INPUT' || ev.target.tagName === 'TEXTAREA') return;
    const k = ev.key;
    if (k === 'Escape') {
      closeAllModals();
      return;
    }
    if (document.querySelector('.modal:not(.hidden)')) return;

    if (k === 'ArrowUp' || k === 'w' || k === 'W') { ev.preventDefault(); doManualStep('up'); }
    else if (k === 'ArrowDown' || k === 's' || k === 'S') { ev.preventDefault(); doManualStep('down'); }
    else if (k === 'ArrowLeft' || k === 'a' || k === 'A') { ev.preventDefault(); doManualStep('left'); }
    else if (k === 'ArrowRight' || k === 'd' || k === 'D') { ev.preventDefault(); doManualStep('right'); }
    else if (k === ' ') {
      ev.preventDefault();
      stopWalkQueue();
      renderer.heroStepDurationMs = guide.getWalkDurationMs();
      guide.animateNextStep();
    }
    else if (k === 'f' || k === 'F') { ev.preventDefault(); openFlyModal(); }
    else if (k === 'x' || k === 'X') { ev.preventDefault(); openBookModal(); }
    else if (k === 'g' || k === 'G') {
      ev.preventDefault();
      if (engine.shopsVisited.size > 0 && engine.canUseQuickShop()) {
        const first = Array.from(engine.shopsVisited)[0];
        if (engine.openQuickShop(first)) { renderShopModal(); els.modalShop.classList.remove('hidden'); }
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
      guide.stopAutoPlay();
      suppressHudFlash = true;
      if (engine.undo()) { guide.synced = false; renderer.snapHero(); refreshAll(); }
      suppressHudFlash = false;
    } else if (k === 'r' || k === 'R') {
      ev.preventDefault();
      stopWalkQueue();
      suppressHudFlash = true;
      engine.reset();
      guide.reset();
      renderer.clearOverlays();
      clearFeed();
      suppressHudFlash = false;
      showToast('已重置至开局 (main0)');
    }
  });

  // UI Button Listeners
  $('toggle-original').addEventListener('change', (e) => {
    renderer.atlas.setUseOriginal(e.target.checked);
    renderer.invalidateStatic();
  });
  $('toggle-smooth').addEventListener('change', (e) => {
    const on = e.target.checked;
    guide.smoothPlayback = on;
    renderer.smoothMove = on;
    if (!on) renderer.snapHero();
  });
  $('toggle-dmg').addEventListener('change', (e) => { renderer.showDamage = e.target.checked; });
  $('toggle-guide').addEventListener('change', (e) => { renderer.showGuideOverlay = e.target.checked; updateHUD(); });
  $('toggle-sfx').addEventListener('change', (e) => { sfx.enabled = e.target.checked; });
  $('btn-clear-feed').addEventListener('click', clearFeed);
  $('btn-copy-h5route').addEventListener('click', copyH5Route);
  $('btn-victory-copy').addEventListener('click', copyH5Route);
  $('btn-victory-replay').addEventListener('click', () => {
    els.modalVictory.classList.add('hidden');
    stopWalkQueue();
    suppressHudFlash = true;
    engine.reset();
    guide.reset();
    renderer.clearOverlays();
    clearFeed();
    suppressHudFlash = false;
  });

  $('btn-book').addEventListener('click', openBookModal);
  $('btn-fly').addEventListener('click', openFlyModal);
  $('btn-shop').addEventListener('click', () => {
    if (engine.shopsVisited.size > 0 && engine.canUseQuickShop()) {
      const first = Array.from(engine.shopsVisited)[0];
      if (engine.openQuickShop(first)) { renderShopModal(); els.modalShop.classList.remove('hidden'); }
    }
  });
  $('btn-undo').addEventListener('click', () => {
    stopWalkQueue();
    guide.stopAutoPlay();
    suppressHudFlash = true;
    if (engine.undo()) { guide.synced = false; renderer.snapHero(); refreshAll(); }
    suppressHudFlash = false;
  });
  $('btn-reset').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    suppressHudFlash = true;
    engine.reset();
    guide.reset();
    renderer.clearOverlays();
    clearFeed();
    suppressHudFlash = false;
    showToast('已重置至开局 (main0)');
  });
  $('btn-step-left').addEventListener('click', () => {
    stopWalkQueue();
    renderer.heroStepDurationMs = guide.getWalkDurationMs();
    guide.animateNextStep();
  });
  $('btn-next-step').addEventListener('click', () => {
    stopWalkQueue();
    renderer.heroStepDurationMs = guide.getWalkDurationMs();
    guide.animateNextStep();
  });
  $('btn-autoplay').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    if (guide.autoPlaying) guide.stopAutoPlay();
    else {
      renderer.heroStepDurationMs = guide.getWalkDurationMs();
      guide.startAutoPlay();
    }
  });
  $('btn-sync-step').addEventListener('click', () => {
    stopWalkQueue();
    closeAllModals();
    suppressHudFlash = true;
    guide.jumpToStep(guide.stepIdx);
    renderer.clearOverlays();
    suppressHudFlash = false;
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
      guide.setSpeed(Number(btn.dataset.speed));
      renderer.heroStepDurationMs = guide.getWalkDurationMs();
    });
  });

  $('toggle-major-only').addEventListener('change', (e) => {
    guide.filterMajorOnly = e.target.checked;
    rebuildVirtualIds(guide.currentPhase);
    scrollVirtualToCurrentStep();
    paintVirtualRows();
  });

  document.querySelectorAll('.dpad-btn').forEach((btn) => {
    btn.addEventListener('click', () => doManualStep(btn.dataset.dir));
  });

  document.querySelectorAll('.modal-close, [data-close]').forEach((btn) => {
    btn.addEventListener('click', closeAllModals);
  });
  $('btn-shop-close').addEventListener('click', closeAllModals);

  document.querySelectorAll('.emblem-switch-btn').forEach((btn) => {
    btn.addEventListener('click', () => switchEmblem(btn.dataset.emblem));
  });

  // Initial render
  updateEmblemChrome();
  initVirtualStepList();
  renderPhaseGrid();
  refreshAll();
  suppressHudFlash = false;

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
