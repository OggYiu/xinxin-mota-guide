// High-Performance 60fps HTML5 Canvas Renderer for 新新魔塔 Ver 1.1
// Features:
// - Crisp nearest-neighbor original pixel-art sprite sheets (with automatic procedural fallback)
// - Pre-composited static map layer + animated tiles/NPCs/enemies/3x3 giant bosses
// - Smooth tile-to-tile hero glide interpolation & 4-direction walk animation frames
// - Staggered multi-line pill popups, on-canvas Shop Transaction Card, and Floor/Fly Transition Callouts

import { SpriteAtlas, TILE_SIZE } from './sprites.js';
import { hasSpecial } from './combat.js';

export function formatCompactNum(n) {
  const abs = Math.abs(n);
  const sign = n < 0 ? '-' : '';
  if (abs >= 1000000) return `${sign}${(abs / 1000000).toFixed(2)}M`;
  if (abs >= 1000) return `${sign}${(abs / 1000).toFixed(1)}k`;
  return `${n}`;
}

function drawRoundedPill(ctx, x, y, w, h, r) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

function formatShopTotals(deltas) {
  const gains = [];
  const costs = [];
  if (deltas.lv > 0) gains.push(`+${deltas.lv} LV`);
  if (deltas.hp > 0) gains.push(`+${deltas.hp.toLocaleString()} HP`);
  if (deltas.atk > 0) gains.push(`+${deltas.atk} 攻击`);
  if (deltas.def > 0) gains.push(`+${deltas.def} 防御`);
  if (deltas.agi > 0) gains.push(`+${deltas.agi} 敏捷`);
  if (deltas.yellowKey > 0) gains.push(`+${deltas.yellowKey} 黄钥匙`);
  if (deltas.blueKey > 0) gains.push(`+${deltas.blueKey} 蓝钥匙`);
  if (deltas.redKey > 0) gains.push(`+${deltas.redKey} 红钥匙`);
  if (deltas.keydoor > 0) gains.push(`+${deltas.keydoor} 随意门`);
  if (deltas.money > 0) gains.push(`+$${deltas.money.toLocaleString()} 金币`);

  if (deltas.money < 0) costs.push(`-$${Math.abs(deltas.money).toLocaleString()} 金币`);
  if (deltas.exp < 0) costs.push(`-${Math.abs(deltas.exp).toLocaleString()} EXP`);
  if (deltas.yellowKey < 0) costs.push(`-${Math.abs(deltas.yellowKey)} 黄钥匙`);
  if (deltas.blueKey < 0) costs.push(`-${Math.abs(deltas.blueKey)} 蓝钥匙`);
  if (deltas.redKey < 0) costs.push(`-${Math.abs(deltas.redKey)} 红钥匙`);

  return {
    gainStr: gains.join(' · '),
    costStr: costs.join(' · '),
  };
}

export class GameRenderer {
  constructor(canvas, engine, guide) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d');
    this.engine = engine;
    this.guide = guide;
    this.atlas = new SpriteAtlas();

    this.showDamage = true;
    this.showGuideOverlay = true;
    this.smoothMove = true;
    this.heroStepDurationMs = 85;
    this.hoverTile = null; // { x, y }
    this.popups = [];      // { x, y, text, color, born, duration, yOffset }

    // On-canvas Shop Transaction Card & Floor Transition Callout
    this.shopBanner = null;
    this.transition = null;
    this.hitFlashes = [];  // brief impact rings on battle / tool / pickup

    // Smooth hero tile-to-tile glide state
    this._lastHeroPos = { floor: engine.floor, x: engine.x, y: engine.y };
    this._heroAnim = {
      fromX: engine.x,
      fromY: engine.y,
      toX: engine.x,
      toY: engine.y,
      visX: engine.x,
      visY: engine.y,
      startTime: 0,
      durationMs: 85,
      stepParity: 0,
    };

    // Offscreen pre-composited static map layer (624x624)
    const logical = TILE_SIZE * 13;
    this.staticCanvas = document.createElement('canvas');
    this.staticCanvas.width = logical;
    this.staticCanvas.height = logical;
    this.staticCtx = this.staticCanvas.getContext('2d');
    this._staticKey = '';
    this._animTiles = [];
    this._npcs = [];
    this._enemies = [];
    this._bigBosses = [];

    // Cached badge formatting per stat signature
    this._badgeStatSig = '';
    this._badgeStyleCache = new Map();

    this._setupDpi();
  }

  _setupDpi() {
    const logical = TILE_SIZE * 13; // 624
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.canvas.width = logical * dpr;
    this.canvas.height = logical * dpr;
    this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    this.ctx.imageSmoothingEnabled = false;
  }

  invalidateStatic() {
    this._staticKey = '';
  }

  snapHero() {
    const e = this.engine;
    this._lastHeroPos = { floor: e.floor, x: e.x, y: e.y };
    this._heroAnim.fromX = e.x;
    this._heroAnim.fromY = e.y;
    this._heroAnim.toX = e.x;
    this._heroAnim.toY = e.y;
    this._heroAnim.visX = e.x;
    this._heroAnim.visY = e.y;
    this._heroAnim.startTime = 0;
  }

  clearOverlays() {
    this.popups = [];
    this.shopBanner = null;
    this.transition = null;
    this.hitFlashes = [];
    this.snapHero();
  }

  addHitFlash(x, y, color = '#fbbf24') {
    this.hitFlashes.push({ x, y, color, born: performance.now(), duration: 280 });
    if (this.hitFlashes.length > 10) this.hitFlashes.shift();
  }

  addPopup(x, y, text, color = '#4ade80', opts = {}) {
    const now = performance.now();
    const duration = opts.duration || 1350;
    // Stagger vertically when another recent popup occupies the same area
    let stagger = 0;
    for (let i = 0; i < this.popups.length; i++) {
      const p = this.popups[i];
      if (now - p.born < 600 && Math.abs(p.x - x) <= 1.3 && Math.abs(p.y - y) <= 1.3) {
        stagger += 1;
      }
    }
    this.popups.push({
      x,
      y,
      text,
      color,
      born: now,
      duration,
      yOffset: stagger * 22,
    });
    if (this.popups.length > 28) this.popups.shift();
  }

  showShopBanner(ev) {
    const now = performance.now();
    const deltas = ev.deltas || {};
    const cur = this.shopBanner;
    if (
      cur &&
      now - cur.updated < 2600 &&
      cur.shopId === ev.shopId &&
      cur.choiceIdx === ev.choiceIdx
    ) {
      cur.count += 1;
      for (const [k, v] of Object.entries(deltas)) {
        if (typeof v === 'number') cur.deltas[k] = (cur.deltas[k] || 0) + v;
      }
      cur.lastGainText = ev.gainText || '';
      cur.lastCostText = ev.costText || '';
      cur.updated = now;
      return;
    }
    this.shopBanner = {
      shopId: ev.shopId,
      shopName: ev.shopName || '商店',
      choiceIdx: ev.choiceIdx,
      label: ev.label || ev.text || '',
      count: 1,
      deltas: { ...deltas },
      lastGainText: ev.gainText || '',
      lastCostText: ev.costText || '',
      born: now,
      updated: now,
      durationMs: 1850,
    };
  }

  showTransition(ev) {
    const now = performance.now();
    const cause = ev.cause || (ev.type === 'fly' ? 'fly' : 'stair_up');
    const isFly = cause === 'fly';
    const isPortal = cause === 'portal';
    // Drop previous-floor floating popups so they never linger over the new floor map
    this.popups = [];
    this.hitFlashes = [];
    this.transition = {
      cause,
      fromTitle: ev.fromTitle || ev.fromFloor || '',
      toTitle: ev.toTitle || ev.toFloor || '',
      x: this.engine.x,
      y: this.engine.y,
      born: now,
      durationMs: isFly ? 1550 : isPortal ? 1400 : 1050,
    };
    this.snapHero();
  }

  getTileFromEvent(ev) {
    const rect = this.canvas.getBoundingClientRect();
    const rx = ((ev.clientX - rect.left) / rect.width) * 13;
    const ry = ((ev.clientY - rect.top) / rect.height) * 13;
    const x = Math.floor(rx);
    const y = Math.floor(ry);
    if (x < 0 || x >= 13 || y < 0 || y >= 13) return null;
    return { x, y };
  }

  _rebuildStaticLayer(fid) {
    const e = this.engine;
    const sctx = this.staticCtx;
    sctx.imageSmoothingEnabled = false;
    const zone = fid.startsWith('MOTA') ? 'mota' : fid.startsWith('base') ? 'base' : 'main';

    // 1 single drawImage for all 169 floor tiles!
    sctx.drawImage(this.atlas.getFloorSheet(zone), 0, 0);

    const animTiles = [];
    const npcs = [];
    const enemies = [];
    const bigBosses = [];
    const topLeftWall = e.getBlock(fid, 4, 0);

    for (let y = 0; y < 13; y++) {
      for (let x = 0; x < 13; x++) {
        let b = e.getBlock(fid, x, y);
        if (b === 0) continue;
        // Seamlessly match top-border airwall (17) to adjacent outer wall masonry
        if (b === 17 && y === 0 && (topLeftWall === 1 || topLeftWall === 2 || topLeftWall === 3)) {
          b = topLeftWall;
        }
        const info = e.getBlockInfo(b);
        if (info.cls === 'enemys') {
          const ed = e.data.enemies[info.id];
          if (ed && ed.bigImage) {
            bigBosses.push({ x, y, id: info.id, ed });
          } else {
            enemies.push({ x, y, b, info, id: info.id, ed });
          }
        } else if (info.cls === 'npcs') {
          npcs.push({ x, y, b, info });
        } else if (this.atlas.isAnimatedBlock(info)) {
          animTiles.push({ x, y, b, info });
        } else {
          sctx.drawImage(this.atlas.getBlock(b, info, null, 0), x * TILE_SIZE, y * TILE_SIZE);
        }
      }
    }

    this._animTiles = animTiles;
    this._npcs = npcs;
    this._enemies = enemies;
    this._bigBosses = bigBosses;
    this._staticKey = `${fid}:${e.mapVersion}:${this.atlas.useOriginal ? 1 : 0}:${this.atlas.assetsReady ? 1 : 0}`;
  }

  _updateHeroVisual(now) {
    const e = this.engine;
    const prev = this._lastHeroPos;
    const anim = this._heroAnim;

    if (e.floor !== prev.floor) {
      this.snapHero();
    } else if (e.x !== prev.x || e.y !== prev.y) {
      const dist = Math.abs(e.x - prev.x) + Math.abs(e.y - prev.y);
      if (this.smoothMove && dist === 1) {
        // Start from current interpolated position if close, else previous tile
        const curT = anim.durationMs > 0 && anim.startTime > 0
          ? Math.min(1, (now - anim.startTime) / anim.durationMs)
          : 1;
        const curX = anim.fromX + (anim.toX - anim.fromX) * curT;
        const curY = anim.fromY + (anim.toY - anim.fromY) * curT;
        const lagDist = Math.abs(curX - prev.x) + Math.abs(curY - prev.y);
        anim.fromX = lagDist <= 1.05 ? curX : prev.x;
        anim.fromY = lagDist <= 1.05 ? curY : prev.y;
        anim.toX = e.x;
        anim.toY = e.y;
        anim.startTime = now;
        anim.durationMs = Math.max(16, this.heroStepDurationMs);
        anim.stepParity ^= 1;
      } else {
        anim.fromX = e.x;
        anim.fromY = e.y;
        anim.toX = e.x;
        anim.toY = e.y;
        anim.startTime = 0;
      }
      prev.x = e.x;
      prev.y = e.y;
    }

    if (anim.startTime > 0) {
      const elapsed = now - anim.startTime;
      const t = Math.min(1, elapsed / anim.durationMs);
      anim.visX = anim.fromX + (anim.toX - anim.fromX) * t;
      anim.visY = anim.fromY + (anim.toY - anim.fromY) * t;
      if (t >= 1) {
        anim.visX = anim.toX;
        anim.visY = anim.toY;
      }
      // Show walking foot frame during stride, return to neutral stop frame shortly after arrival
      const frame = elapsed < anim.durationMs * 0.85 ? (anim.stepParity ? 1 : 3) : 0;
      return { x: anim.visX, y: anim.visY, frame, moving: t < 1 };
    }
    return { x: e.x, y: e.y, frame: 0, moving: false };
  }

  render(now = performance.now()) {
    const ctx = this.ctx;
    const e = this.engine;
    const fid = e.floor;

    // 1. Rebuild offscreen static map ONLY when floor/blocks/theme mutated!
    const skey = `${fid}:${e.mapVersion}:${this.atlas.useOriginal ? 1 : 0}:${this.atlas.assetsReady ? 1 : 0}`;
    if (this._staticKey !== skey) {
      this._rebuildStaticLayer(fid);
    }

    // 2. Blit entire 13x13 floor + walls + doors + items in ONE drawImage!
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(this.staticCanvas, 0, 0);

    const frame2 = Math.floor(now / 360) % 2;
    const npcFrame2 = Math.floor(now / 440) % 2;
    const frame4 = Math.floor(now / 280) % 4;
    const useOrig = this.atlas.useOriginal && this.atlas.assetsReady;

    // 3a. Animated environment tiles (lava, stars, lavaNet, secret portals)
    for (let i = 0; i < this._animTiles.length; i++) {
      const at = this._animTiles[i];
      const spr = this.atlas.getBlock(at.b, at.info, null, frame4);
      ctx.drawImage(spr, at.x * TILE_SIZE, at.y * TILE_SIZE);
    }

    // 3b. Animated NPCs
    for (let i = 0; i < this._npcs.length; i++) {
      const np = this._npcs[i];
      const spr = this.atlas.getBlock(np.b, np.info, null, npcFrame2);
      ctx.drawImage(spr, np.x * TILE_SIZE, np.y * TILE_SIZE);
    }

    // 3c. Animated enemies & 3x3 giant bosses
    for (let i = 0; i < this._enemies.length; i++) {
      const en = this._enemies[i];
      const spr = this.atlas.getBlock(en.b, en.info, en.ed, frame2);
      const bob = useOrig ? 0 : Math.sin(now / 360 + en.x * 0.7 + en.y * 1.1) * 1.2;
      ctx.drawImage(spr, en.x * TILE_SIZE, en.y * TILE_SIZE + bob);
    }
    for (let i = 0; i < this._bigBosses.length; i++) {
      const bb = this._bigBosses[i];
      const spr = this.atlas.getBigBoss(bb.id, frame4);
      const bob = useOrig ? 0 : Math.sin(now / 420) * 2;
      ctx.drawImage(spr, (bb.x - 1) * TILE_SIZE, (bb.y - 2) * TILE_SIZE + bob);
    }

    // Update hero glide visual coordinates
    const hv = this._updateHeroVisual(now);

    // 4. On-Canvas Optimal Path Guide (anchored to smooth hero position)
    if (this.showGuideOverlay && this.guide && !e.won) {
      this._drawGuideOverlay(ctx, now, hv.x, hv.y);
    }

    // 5. Brief impact flashes (battle / tool / door)
    if (this.hitFlashes.length > 0) {
      this._drawHitFlashes(ctx, now);
    }

    // 6. Hero sprite (smoothly interpolated + authentic emblem costume + walk frames)
    const heroProof = e.proof ? e.proofType : null;
    const heroSpr = this.atlas.getHero(e.dir, hv.frame, heroProof);
    const heroBob = useOrig || hv.moving ? 0 : Math.sin(now / 260) * 0.8;
    ctx.drawImage(heroSpr, hv.x * TILE_SIZE, hv.y * TILE_SIZE + heroBob);

    if (e.poison || e.weak) {
      ctx.strokeStyle = e.poison ? 'rgba(74, 222, 128, 0.9)' : 'rgba(192, 132, 252, 0.9)';
      ctx.lineWidth = 2.5;
      ctx.strokeRect(hv.x * TILE_SIZE + 2, hv.y * TILE_SIZE + 2, TILE_SIZE - 4, TILE_SIZE - 4);
    }

    // 7. Enemy damage / heal badges
    if (this.showDamage && (this._enemies.length > 0 || this._bigBosses.length > 0)) {
      this._drawEnemyBadges(ctx);
    }

    // 8. Hover highlight
    if (this.hoverTile) {
      const { x, y } = this.hoverTile;
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.72)';
      ctx.lineWidth = 2;
      ctx.strokeRect(x * TILE_SIZE + 1, y * TILE_SIZE + 1, TILE_SIZE - 2, TILE_SIZE - 2);
    }

    // 9. Floor Transition / Fly-Wing Callout & Landing Ring
    if (this.transition) {
      this._drawTransition(ctx, now);
    }

    // 10. Floating action/stat popups (crisp non-overlapping pills)
    if (this.popups.length > 0) {
      this._drawPopups(ctx, now);
    }

    // 11. On-Canvas Shop Transaction Card
    if (this.shopBanner) {
      this._drawShopBanner(ctx, now, hv.y);
    }
  }

  _drawHitFlashes(ctx, now) {
    const alive = [];
    ctx.save();
    for (let i = 0; i < this.hitFlashes.length; i++) {
      const f = this.hitFlashes[i];
      const age = now - f.born;
      if (age >= f.duration) continue;
      alive.push(f);
      const t = age / f.duration;
      const cx = f.x * TILE_SIZE + TILE_SIZE / 2;
      const cy = f.y * TILE_SIZE + TILE_SIZE / 2;
      ctx.globalAlpha = (1 - t) * 0.75;
      ctx.strokeStyle = f.color;
      ctx.lineWidth = 3 * (1 - t) + 1;
      ctx.beginPath();
      ctx.arc(cx, cy, 8 + t * 20, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.restore();
    this.hitFlashes = alive;
  }

  _getBadgeStyle(id) {
    const e = this.engine;
    const sig = `${e.atk}|${e.def}|${e.agi}|${e.cri}|${e.atkCritical}|${e.defCritical}|${e.proof ? e.proofType : ''}|${e.proofLv}|${e.items.magic_amulet}|${e.hp}|${e.items.cross}`;
    if (this._badgeStatSig !== sig) {
      this._badgeStatSig = sig;
      this._badgeStyleCache.clear();
    }
    let st = this._badgeStyleCache.get(id);
    if (st) return st;

    const dmg = e.enemyDamage(id);
    let label, bg, fg;
    if (dmg === null) {
      label = '∞';
      bg = 'rgba(15, 23, 42, 0.92)';
      fg = '#94a3b8';
    } else if (dmg < 0) {
      label = `+${formatCompactNum(-dmg)}`;
      bg = 'rgba(6, 78, 59, 0.94)';
      fg = '#4ade80';
    } else if (dmg === 0) {
      label = '0';
      bg = 'rgba(6, 78, 59, 0.9)';
      fg = '#6ee7b7';
    } else if (dmg >= e.hp + e.items.cross * 2000) {
      label = formatCompactNum(dmg);
      bg = 'rgba(127, 29, 29, 0.95)';
      fg = '#fca5a5';
    } else {
      label = `-${formatCompactNum(dmg)}`;
      bg = 'rgba(15, 23, 42, 0.9)';
      fg = dmg > e.hp * 0.4 ? '#fb923c' : '#fde047';
    }
    const pw = Math.min(TILE_SIZE - 2, Math.max(24, label.length * 6.6 + 8));
    st = { label, bg, fg, pw };
    this._badgeStyleCache.set(id, st);
    return st;
  }

  _drawBadgeList(ctx, list) {
    for (let i = 0; i < list.length; i++) {
      const { x, y, id, ed } = list[i];
      const st = this._getBadgeStyle(id);
      const px = x * TILE_SIZE;
      const py = y * TILE_SIZE;
      const ph = 14;
      const bx = px + (TILE_SIZE - st.pw) / 2;
      const by = py + TILE_SIZE - ph - 1;

      ctx.fillStyle = st.bg;
      ctx.fillRect(bx, by, st.pw, ph);
      ctx.fillStyle = st.fg;
      ctx.fillText(st.label, px + TILE_SIZE / 2, by + ph / 2 + 0.5);

      const sp = ed.special;
      if (sp) {
        let dotX = px + TILE_SIZE - 6;
        const dotY = py + 6;
        const drawDot = (col) => {
          ctx.fillStyle = col;
          ctx.beginPath();
          ctx.arc(dotX, dotY, 3.2, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = '#0f172a';
          ctx.lineWidth = 1;
          ctx.stroke();
          dotX -= 7;
        };
        if (hasSpecial(sp, 12)) drawDot('#22c55e');
        if (hasSpecial(sp, 13)) drawDot('#c084fc');
        if (hasSpecial(sp, 30)) drawDot('#38bdf8');
        if (hasSpecial(sp, 34)) drawDot('#f472b6');
      }
    }
  }

  _drawEnemyBadges(ctx) {
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = 'bold 10px ui-monospace, SFMono-Regular, Menlo, monospace';
    this._drawBadgeList(ctx, this._enemies);
    this._drawBadgeList(ctx, this._bigBosses);
  }

  _drawGuideOverlay(ctx, now, heroX, heroY) {
    const target = this.guide.getCanvasTarget();
    if (!target) return;

    const pulse = 0.5 + 0.5 * Math.sin(now / 220);

    // Draw BFS dotted path on current floor
    if (target.path && target.path.length > 0) {
      ctx.save();
      ctx.strokeStyle = target.color || '#fbbf24';
      ctx.lineWidth = 3.2;
      ctx.setLineDash([7, 6]);
      ctx.lineDashOffset = -(now / 35) % 26;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.beginPath();
      ctx.moveTo(heroX * TILE_SIZE + TILE_SIZE / 2, heroY * TILE_SIZE + TILE_SIZE / 2);
      for (let i = 0; i < target.path.length; i++) {
        const p = target.path[i];
        ctx.lineTo(p.x * TILE_SIZE + TILE_SIZE / 2, p.y * TILE_SIZE + TILE_SIZE / 2);
      }
      ctx.stroke();
      ctx.restore();
    }

    // Pulsing target reticle
    if (target.x !== null && target.y !== null) {
      const tx = target.x * TILE_SIZE;
      const ty = target.y * TILE_SIZE;
      const pad = 2 + pulse * 3;
      const col = target.color || '#fbbf24';

      ctx.save();
      ctx.globalAlpha = 0.25 + pulse * 0.2;
      ctx.strokeStyle = col;
      ctx.lineWidth = 7;
      ctx.strokeRect(tx + pad, ty + pad, TILE_SIZE - pad * 2, TILE_SIZE - pad * 2);

      ctx.globalAlpha = 1;
      ctx.lineWidth = 2.6;
      ctx.strokeRect(tx + pad, ty + pad, TILE_SIZE - pad * 2, TILE_SIZE - pad * 2);

      ctx.fillStyle = col;
      const b = 8;
      ctx.fillRect(tx + 1, ty + 1, b, 3);
      ctx.fillRect(tx + 1, ty + 1, 3, b);
      ctx.fillRect(tx + TILE_SIZE - b - 1, ty + 1, b, 3);
      ctx.fillRect(tx + TILE_SIZE - 4, ty + 1, 3, b);

      if (target.badge) {
        ctx.font = 'bold 10.5px -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif';
        const tw = ctx.measureText(target.badge).width;
        const bw = Math.max(32, tw + 12);
        const bx = Math.max(2, Math.min(13 * TILE_SIZE - bw - 2, tx + (TILE_SIZE - bw) / 2));
        const by = ty > 20 ? ty - 17 : ty + TILE_SIZE + 2;
        ctx.fillStyle = 'rgba(11, 15, 25, 0.92)';
        ctx.fillRect(bx, by, bw, 16);
        ctx.strokeStyle = col;
        ctx.lineWidth = 1.2;
        ctx.strokeRect(bx, by, bw, 16);
        ctx.fillStyle = col;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(target.badge, bx + bw / 2, by + 8);
      }
      ctx.restore();
    }
  }

  _drawTransition(ctx, now) {
    const tr = this.transition;
    const age = now - tr.born;
    if (age >= tr.durationMs) {
      this.transition = null;
      return;
    }

    const styles = {
      fly: {
        border: '#fbbf24',
        text: '#fef08a',
        veil: 'rgba(251, 191, 36, 0.16)',
        tag: '🪶 黄金色羽根传送',
        ringMs: 560,
        veilMs: 240,
      },
      portal: {
        border: '#c084fc',
        text: '#f5d0fe',
        veil: 'rgba(168, 85, 247, 0.18)',
        tag: '🌀 隐藏传送门',
        ringMs: 520,
        veilMs: 220,
      },
      stair_up: {
        border: '#34d399',
        text: '#a7f3d0',
        veil: 'rgba(11, 15, 25, 0.28)',
        tag: '▲ 上楼',
        ringMs: 420,
        veilMs: 170,
      },
      stair_down: {
        border: '#fb923c',
        text: '#fed7aa',
        veil: 'rgba(11, 15, 25, 0.28)',
        tag: '▼ 下楼',
        ringMs: 420,
        veilMs: 170,
      },
    };
    const st = styles[tr.cause] || styles.stair_up;

    ctx.save();
    // 1. Brief smooth transition veil
    if (age < st.veilMs) {
      const vt = 1 - age / st.veilMs;
      ctx.globalAlpha = vt;
      ctx.fillStyle = st.veil;
      ctx.fillRect(0, 0, TILE_SIZE * 13, TILE_SIZE * 13);
    }

    // 2. Landing pulse ring centered on hero arrival tile
    if (age < st.ringMs) {
      const rt = age / st.ringMs;
      const cx = tr.x * TILE_SIZE + TILE_SIZE / 2;
      const cy = tr.y * TILE_SIZE + TILE_SIZE / 2;
      ctx.globalAlpha = (1 - rt) * 0.9;
      ctx.strokeStyle = st.border;
      ctx.lineWidth = 3.5 * (1 - rt) + 1;
      ctx.beginPath();
      ctx.arc(cx, cy, 12 + rt * 38, 0, Math.PI * 2);
      ctx.stroke();

      if (tr.cause === 'fly' || tr.cause === 'portal') {
        ctx.globalAlpha = (1 - rt) * 0.45;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(cx, cy, 6 + rt * 22, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    // 3. Top-center crisp callout pill
    const fadeIn = Math.min(1, age / 100);
    const fadeOut = Math.min(1, (tr.durationMs - age) / 280);
    ctx.globalAlpha = Math.max(0, Math.min(fadeIn, fadeOut));

    const label = tr.fromTitle && tr.toTitle
      ? `${st.tag} · ${tr.fromTitle} → ${tr.toTitle}`
      : `${st.tag} · ${tr.toTitle}`;
    ctx.font = 'bold 12.5px -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif';
    const tw = ctx.measureText(label).width;
    const pw = Math.min(TILE_SIZE * 13 - 24, tw + 26);
    const ph = 30;
    const px = (TILE_SIZE * 13 - pw) / 2;
    const py = 12;

    drawRoundedPill(ctx, px, py, pw, ph, 15);
    ctx.fillStyle = 'rgba(11, 15, 25, 0.92)';
    ctx.fill();
    ctx.strokeStyle = st.border;
    ctx.lineWidth = 1.6;
    ctx.stroke();

    ctx.fillStyle = st.text;
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(label, px + pw / 2, py + ph / 2 + 0.5);
    ctx.restore();
  }

  _drawShopBanner(ctx, now, heroY) {
    const sb = this.shopBanner;
    const idleAge = now - sb.updated;
    if (idleAge >= sb.durationMs) {
      this.shopBanner = null;
      return;
    }

    const fadeIn = Math.min(1, (now - sb.born) / 90);
    const fadeOut = Math.min(1, (sb.durationMs - idleAge) / 340);
    const alpha = Math.max(0, Math.min(fadeIn, fadeOut));

    const { gainStr, costStr } = formatShopTotals(sb.deltas);
    const headTxt = `🏪 ${sb.shopName} · ${sb.label}`;
    const countTxt = sb.count > 1 ? `×${sb.count}` : '';
    const detailGain = gainStr || sb.lastGainText || '';
    const detailCost = costStr || sb.lastCostText || '';
    const bodyTxt = detailGain && detailCost
      ? `${detailGain}   (${detailCost})`
      : (detailGain || detailCost);

    ctx.save();
    ctx.globalAlpha = alpha;

    ctx.font = 'bold 12.5px -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif';
    const wHead = ctx.measureText(headTxt).width + (countTxt ? ctx.measureText(countTxt).width + 22 : 0);
    ctx.font = 'bold 12px ui-monospace, SFMono-Regular, Menlo, "PingFang SC", sans-serif';
    const wBody = ctx.measureText(bodyTxt).width;

    const cardW = Math.min(TILE_SIZE * 13 - 24, Math.max(230, Math.max(wHead, wBody) + 32));
    const cardH = 54;
    const cx = (TILE_SIZE * 13 - cardW) / 2;
    // Place at bottom-center normally, or top-center (below transition area) if hero is at bottom rows
    const cy = heroY >= 10 ? 50 : TILE_SIZE * 13 - cardH - 12;

    // Card background
    drawRoundedPill(ctx, cx, cy, cardW, cardH, 12);
    ctx.fillStyle = 'rgba(13, 19, 34, 0.94)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(251, 191, 36, 0.85)';
    ctx.lineWidth = 1.6;
    ctx.stroke();

    // Accent left strip
    ctx.fillStyle = '#fbbf24';
    drawRoundedPill(ctx, cx + 6, cy + 8, 4, cardH - 16, 2);
    ctx.fill();

    // Row 1: Shop name + action + optional xN counter pill
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    ctx.font = 'bold 12.5px -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif';
    ctx.fillStyle = '#fef08a';
    ctx.fillText(headTxt, cx + 18, cy + 18);

    if (countTxt) {
      ctx.font = 'bold 11.5px ui-monospace, SFMono-Regular, Menlo, monospace';
      const cw = ctx.measureText(countTxt).width + 12;
      const bx = cx + cardW - cw - 12;
      const by = cy + 9;
      drawRoundedPill(ctx, bx, by, cw, 18, 9);
      ctx.fillStyle = 'rgba(251, 191, 36, 0.24)';
      ctx.fill();
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 1;
      ctx.stroke();
      ctx.fillStyle = '#fde047';
      ctx.textAlign = 'center';
      ctx.fillText(countTxt, bx + cw / 2, by + 9.5);
    }

    // Row 2: Cumulative gains & cost
    ctx.textAlign = 'left';
    ctx.font = 'bold 12px ui-monospace, SFMono-Regular, Menlo, "PingFang SC", sans-serif';
    if (detailGain) {
      ctx.fillStyle = '#4ade80';
      ctx.fillText(detailGain, cx + 18, cy + 38);
      if (detailCost) {
        const gw = ctx.measureText(detailGain).width;
        ctx.fillStyle = '#fda4af';
        ctx.fillText(`  ${detailCost}`, cx + 18 + gw, cy + 38);
      }
    } else if (detailCost) {
      ctx.fillStyle = '#fda4af';
      ctx.fillText(detailCost, cx + 18, cy + 38);
    }

    ctx.restore();
  }

  _drawPopups(ctx, now) {
    const alive = [];
    const maxW = TILE_SIZE * 13;
    ctx.save();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = 'bold 11.5px ui-monospace, SFMono-Regular, Menlo, "PingFang SC", sans-serif';

    for (let i = 0; i < this.popups.length; i++) {
      const p = this.popups[i];
      const age = now - p.born;
      if (age > p.duration) continue;
      alive.push(p);

      const t = age / p.duration;
      const alpha = t < 0.72 ? 1 : Math.max(0, 1 - (t - 0.72) / 0.28);
      const tw = ctx.measureText(p.text).width;
      const pw = tw + 14;
      const ph = 20;

      const rawX = p.x * TILE_SIZE + TILE_SIZE / 2;
      const cx = Math.max(pw / 2 + 6, Math.min(maxW - pw / 2 - 6, rawX));
      const rawY = p.y * TILE_SIZE + 4 - p.yOffset - t * 28;
      const cy = Math.max(ph / 2 + 6, Math.min(maxW - ph / 2 - 6, rawY));

      ctx.globalAlpha = alpha;
      drawRoundedPill(ctx, cx - pw / 2, cy - ph / 2, pw, ph, 10);
      ctx.fillStyle = 'rgba(11, 15, 25, 0.90)';
      ctx.fill();
      ctx.strokeStyle = p.color;
      ctx.lineWidth = 1.25;
      ctx.stroke();

      ctx.fillStyle = p.color;
      ctx.fillText(p.text, cx, cy + 0.5);
    }
    ctx.restore();
    this.popups = alive;
  }
}
