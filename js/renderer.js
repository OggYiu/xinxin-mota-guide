// High-Performance 60fps HTML5 Canvas Renderer for 新新魔塔 Ver 1.1
// Uses an offscreen pre-composited static map layer (floor + all static walls/doors/items/NPCs)
// so each frame blits the static map in 1 drawImage, drawing only live animated enemies, hero, badges & guide overlay.

import { SpriteAtlas, TILE_SIZE } from './sprites.js';
import { hasSpecial } from './combat.js';

export function formatCompactNum(n) {
  const abs = Math.abs(n);
  const sign = n < 0 ? '-' : '';
  if (abs >= 1000000) return `${sign}${(abs / 1000000).toFixed(2)}M`;
  if (abs >= 1000) return `${sign}${(abs / 1000).toFixed(1)}k`;
  return `${n}`;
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
    this.hoverTile = null; // { x, y }
    this.popups = [];      // { x, y, text, color, born }

    // Offscreen pre-composited static map layer (624x624)
    const logical = TILE_SIZE * 13;
    this.staticCanvas = document.createElement('canvas');
    this.staticCanvas.width = logical;
    this.staticCanvas.height = logical;
    this.staticCtx = this.staticCanvas.getContext('2d');
    this._staticKey = '';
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
  }

  addPopup(x, y, text, color = '#4ade80') {
    this.popups.push({ x, y, text, color, born: performance.now() });
    if (this.popups.length > 24) this.popups.shift();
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
    const zone = fid.startsWith('MOTA') ? 'mota' : fid.startsWith('base') ? 'base' : 'main';

    // 1 single drawImage for all 169 floor tiles!
    sctx.drawImage(this.atlas.getFloorSheet(zone), 0, 0);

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
            bigBosses.push({ x, y, id: info.id, ed, spr: this.atlas.getBigBoss(info.id) });
          } else {
            enemies.push({ x, y, id: info.id, ed, spr: this.atlas.getBlock(b, info, ed) });
          }
        } else {
          sctx.drawImage(this.atlas.getBlock(b, info, null), x * TILE_SIZE, y * TILE_SIZE);
        }
      }
    }

    this._enemies = enemies;
    this._bigBosses = bigBosses;
    this._staticKey = `${fid}:${e.mapVersion}`;
  }

  render(now = performance.now()) {
    const ctx = this.ctx;
    const e = this.engine;
    const fid = e.floor;

    // 1. Rebuild offscreen static map ONLY when floor or blocks actually mutated!
    const skey = `${fid}:${e.mapVersion}`;
    if (this._staticKey !== skey) {
      this._rebuildStaticLayer(fid);
    }

    // 2. Blit entire 13x13 floor + walls + doors + items + NPCs in ONE drawImage!
    ctx.drawImage(this.staticCanvas, 0, 0);

    // 3. Draw only live animated enemies & 3x3 giant bosses
    for (let i = 0; i < this._enemies.length; i++) {
      const en = this._enemies[i];
      const bob = Math.sin(now / 360 + en.x * 0.7 + en.y * 1.1) * 1.2;
      ctx.drawImage(en.spr, en.x * TILE_SIZE, en.y * TILE_SIZE + bob);
    }
    for (let i = 0; i < this._bigBosses.length; i++) {
      const bb = this._bigBosses[i];
      const bob = Math.sin(now / 420) * 2;
      ctx.drawImage(bb.spr, (bb.x - 1) * TILE_SIZE, (bb.y - 2) * TILE_SIZE + bob);
    }

    // 4. On-Canvas Optimal Path Guide (cached BFS target + fast non-shadowBlur halo!)
    if (this.showGuideOverlay && this.guide && !e.won) {
      this._drawGuideOverlay(ctx, now);
    }

    // 5. Hero sprite
    const heroSpr = this.atlas.getHero(e.dir);
    const heroBob = Math.sin(now / 260) * 1.1;
    ctx.drawImage(heroSpr, e.x * TILE_SIZE, e.y * TILE_SIZE + heroBob);

    if (e.poison || e.weak) {
      ctx.strokeStyle = e.poison ? 'rgba(74, 222, 128, 0.85)' : 'rgba(192, 132, 252, 0.85)';
      ctx.lineWidth = 2.5;
      ctx.strokeRect(e.x * TILE_SIZE + 3, e.y * TILE_SIZE + 3, TILE_SIZE - 6, TILE_SIZE - 6);
    }

    // 6. Enemy damage / heal badges
    if (this.showDamage && (this._enemies.length > 0 || this._bigBosses.length > 0)) {
      this._drawEnemyBadges(ctx);
    }

    // 7. Hover highlight
    if (this.hoverTile) {
      const { x, y } = this.hoverTile;
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.65)';
      ctx.lineWidth = 2;
      ctx.strokeRect(x * TILE_SIZE + 1, y * TILE_SIZE + 1, TILE_SIZE - 2, TILE_SIZE - 2);
    }

    // 8. Floating HP popups
    if (this.popups.length > 0) {
      this._drawPopups(ctx, now);
    }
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
      bg = 'rgba(30, 41, 59, 0.9)';
      fg = '#94a3b8';
    } else if (dmg < 0) {
      label = `+${formatCompactNum(-dmg)}`;
      bg = 'rgba(6, 78, 59, 0.92)';
      fg = '#4ade80';
    } else if (dmg === 0) {
      label = '0';
      bg = 'rgba(6, 78, 59, 0.86)';
      fg = '#6ee7b7';
    } else if (dmg >= e.hp + e.items.cross * 2000) {
      label = formatCompactNum(dmg);
      bg = 'rgba(127, 29, 29, 0.94)';
      fg = '#fca5a5';
    } else {
      label = `-${formatCompactNum(dmg)}`;
      bg = 'rgba(15, 23, 42, 0.88)';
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

  _drawGuideOverlay(ctx, now) {
    const e = this.engine;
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
      ctx.moveTo(e.x * TILE_SIZE + TILE_SIZE / 2, e.y * TILE_SIZE + TILE_SIZE / 2);
      for (let i = 0; i < target.path.length; i++) {
        const p = target.path[i];
        ctx.lineTo(p.x * TILE_SIZE + TILE_SIZE / 2, p.y * TILE_SIZE + TILE_SIZE / 2);
      }
      ctx.stroke();
      ctx.restore();
    }

    // Pulsing target reticle (fast double-stroke halo instead of slow Gaussian shadowBlur!)
    if (target.x !== null && target.y !== null) {
      const tx = target.x * TILE_SIZE;
      const ty = target.y * TILE_SIZE;
      const pad = 2 + pulse * 3;
      const col = target.color || '#fbbf24';

      ctx.save();
      // Soft outer glow ring (zero shadowBlur!)
      ctx.globalAlpha = 0.25 + pulse * 0.2;
      ctx.strokeStyle = col;
      ctx.lineWidth = 7;
      ctx.strokeRect(tx + pad, ty + pad, TILE_SIZE - pad * 2, TILE_SIZE - pad * 2);

      // Crisp inner reticle
      ctx.globalAlpha = 1;
      ctx.lineWidth = 2.6;
      ctx.strokeRect(tx + pad, ty + pad, TILE_SIZE - pad * 2, TILE_SIZE - pad * 2);

      // Corner chevrons
      ctx.fillStyle = col;
      const b = 8;
      ctx.fillRect(tx + 1, ty + 1, b, 3);
      ctx.fillRect(tx + 1, ty + 1, 3, b);
      ctx.fillRect(tx + TILE_SIZE - b - 1, ty + 1, b, 3);
      ctx.fillRect(tx + TILE_SIZE - 4, ty + 1, 3, b);

      if (target.badge) {
        const bw = Math.max(30, target.badge.length * 10 + 10);
        const bx = Math.max(2, Math.min(13 * TILE_SIZE - bw - 2, tx + (TILE_SIZE - bw) / 2));
        const by = Math.max(2, ty - 16);
        ctx.fillStyle = 'rgba(15, 23, 42, 0.92)';
        ctx.fillRect(bx, by, bw, 15);
        ctx.strokeStyle = col;
        ctx.lineWidth = 1.2;
        ctx.strokeRect(bx, by, bw, 15);
        ctx.fillStyle = col;
        ctx.font = 'bold 10px sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText(target.badge, bx + bw / 2, by + 7.5);
      }
      ctx.restore();
    }
  }

  _drawPopups(ctx, now) {
    const alive = [];
    ctx.save();
    ctx.textAlign = 'center';
    ctx.font = 'bold 13px ui-monospace, SFMono-Regular, Menlo, monospace';
    for (let i = 0; i < this.popups.length; i++) {
      const p = this.popups[i];
      const age = now - p.born;
      if (age > 1100) continue;
      alive.push(p);
      const t = age / 1100;
      const alpha = 1 - t * t;
      const px = p.x * TILE_SIZE + TILE_SIZE / 2;
      const py = p.y * TILE_SIZE + 8 - t * 28;
      ctx.globalAlpha = alpha;
      ctx.fillStyle = '#0f172a';
      ctx.fillText(p.text, px + 1, py + 1);
      ctx.fillStyle = p.color;
      ctx.fillText(p.text, px, py);
    }
    ctx.restore();
    this.popups = alive;
  }
}
