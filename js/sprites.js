// Original Pixel-Art Sprite Sheet Loader + Procedural 48x48 Canvas Fallback for 新新魔塔 Ver 1.1
// Loads authentic h5mota PNG sheets from assets/materials/ & assets/images/ with crisp nearest-neighbor scaling,
// 2-frame / 4-frame idle & walk animations, emblem hero costumes (hero/hero1/hero2/hero3), and 3x3 animated bosses.

export const TILE_SIZE = 48;

// Exact sprite row indices from original 新新魔塔 Ver 1.1 project/icons.js
const ORIGINAL_ICONS = {
  hero: { down: 0, left: 1, right: 2, up: 3 },
  terrains: {
    ground: 0, grass: 1, grass2: 2, yellowWall: 3, whiteWall: 4, blueWall: 5,
    snowGround: 6, ground2: 7, ground3: 8, ground4: 9, sand: 10, ground5: 11,
    yellowWall2: 12, whiteWall2: 13, blueWall2: 14, blockWall: 15, grayWall: 16,
    white: 17, ground6: 18, soil: 19, star: 20, lava: 21, ice: 22,
    downFloor: 23, upFloor: 24, yellowDoor: 25, blueDoor: 26, redDoor: 27,
    greenDoor: 28, specialDoor: 29, steelDoor: 30,
    'blueShop-left': 31, 'blueShop-right': 32, 'pinkShop-left': 33, 'pinkShop-right': 34,
    arrowUp: 35, arrowDown: 36, arrowLeft: 37, arrowRight: 38,
    light: 39, darkLight: 40, ski: 41, flower: 42, box: 43, boxed: 44,
    walldoor: 7, walldoor3: 6, black: 1,
  },
  animates: {
    star: 0, lava: 1, waterWall: 2, yellowDoor: 3, blueDoor: 4, redDoor: 5,
    greenDoor: 6, specialDoor: 7, blueWallDoor: 8, yellowWallDoor: 9, whiteWallDoor: 10,
    steelDoor: 11, lavaDoor: 12, grayLavaDoor: 13, starDoor: 14,
    mockBlueWallDoor: 15, mockYellowWallDoor: 16, mockWhiteWallDoor: 17, iceYellowWallDoor: 18,
    starPortal: 19, exclamation: 20, portal: 21, switch: 22,
    lavaNet: 23, poisonNet: 24, weakNet: 25, curseNet: 26,
    downPortal: 27, leftPortal: 28, rightPortal: 29, upPortal: 30, water: 31,
    walldoor1: 10, walldoor2: 9,
  },
  npcs: {
    man: 0, woman: 1, thief: 2, fairy: 3, magician: 4, womanMagician: 5,
    oldMan: 6, realPrincess: 7, wood: 8, pinkShop: 9, blueShop: 10, princess: 11,
    N300: 12, N301: 13, N302: 14, N303: 15, N304: 16, N305: 17, N306: 18, N307: 19,
    N308: 20, N309: 21, N310: 22, N311: 23, N312: 24, N313: 25, N314: 26, N315: 27,
    N316: 28, N317: 29, N318: 30, N319: 31, N332: 32, N333: 33, N334: 34, N335: 35,
    N353: 36, N354: 37,
  },
  items: {
    yellowKey: 0, blueKey: 1, redKey: 2, greenKey: 3, steelKey: 4, magicKey: 5,
    bigKey: 6, keydoor: 7, earthquake: 8, book1: 9, magic_amulet: 10, coin: 11,
    fly1: 12, centerFly: 13, downFly: 14, upFly: 15,
    redGem: 16, blueGem: 17, greenGem: 18, yellowGem: 19,
    redPotion: 20, bluePotion: 21, greenPotion: 22, yellowPotion: 23,
    poisonWine: 24, weakWine: 25, I341: 26, curseWine: 27, superWine: 28, superPotion: 29,
    proof_brave: 30, proof_sage: 31, I343: 32, I344: 33, proof_tyrant: 34, Lvupfly: 35,
    lvBoost: 36, I345: 37, agi_fly: 38, I346: 39, cross: 40, snow: 41, knife: 42,
    bomb: 43, icePickaxe: 44, pickaxe: 45, moneyPocket: 46, shoes: 47, hammer: 48,
    I347: 49, sword1: 50, sword2: 51, sword3: 52, sword4: 53, sword5: 54,
    shield1: 55, shield2: 56, shield3: 57, shield4: 58, shield5: 59,
    sword0: 60, shield0: 61, book: 62, fly: 63, I337: 64,
  },
  enemys: {
    greenSlime: 0, redSlime: 1, blackSlime: 2, slimelord: 3,
    bat: 4, bigBat: 5, redBat: 6, vampire: 7,
    skeleton: 8, skeletonSoilder: 9, skeletonCaptain: 10, ghostSkeleton: 11,
    zombie: 12, zombieKnight: 13, rock: 14, slimeMan: 15,
    bluePriest: 16, redPriest: 17, brownWizard: 18, redWizard: 19,
    yellowGuard: 20, blueGuard: 21, redGuard: 22, swordsman: 23,
    soldier: 24, yellowKnight: 25, redKnight: 26, darkKnight: 27,
    blackKing: 28, yellowKing: 29, greenKing: 30, blueKnight: 31,
    goldSlime: 32, poisonSkeleton: 33, poisonBat: 34, steelRock: 35,
    skeletonPriest: 36, skeletonKing: 37, skeletonWizard: 38, redSkeletonCaption: 39,
    badHero: 40, demon: 41, demonPriest: 42, goldHornSlime: 43,
    redKing: 44, whiteKing: 45, blackMagician: 46, silverSlime: 47,
    swordEmperor: 48, whiteHornSlime: 49, badPrincess: 50, badFairy: 51,
    grayPriest: 52, redSwordsman: 53, whiteGhost: 54, poisonZombie: 55,
    magicDragon: 56, octopus: 57, darkFairy: 58, greenKnight: 59,
    E336: 60, vamp: 61,
  },
  bigBoss: {
    magicDragon: 0,
    octopus: 1,
    E336: 3,
  },
};

// animates.png rows that genuinely loop 4 frames (doors stay static at frame 0 closed!)
const LOOPING_ANIMATES = new Set([
  'star', 'lava', 'waterWall', 'starPortal', 'portal', 'lavaNet',
  'poisonNet', 'weakNet', 'curseNet', 'leftPortal', 'rightPortal', 'upPortal', 'water',
]);

const ASSET_MANIFEST = {
  terrains: 'assets/materials/terrains.png',
  animates: 'assets/materials/animates.png',
  npcs: 'assets/materials/npcs.png',
  items: 'assets/materials/items.png',
  enemys: 'assets/materials/enemys.png',
  dragon: 'assets/images/dragon.png',
  hero: 'assets/images/hero.png',
  hero_brave: 'assets/images/hero1.png',
  hero_sage: 'assets/images/hero2.png',
  hero_tyrant: 'assets/images/hero3.png',
};

function makeCanvas(w = TILE_SIZE, h = TILE_SIZE) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

function roundRect(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

function loadImage(src) {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.decoding = 'async';
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error(`Failed to load ${src}`));
    img.src = src;
  });
}

export class SpriteAtlas {
  constructor() {
    this.cache = new Map();
    this.floorSheetCache = new Map();
    this.bigBossCache = new Map();
    this.heroCache = new Map();

    this.useOriginal = true;
    this.sheets = {};
    this.assetsReady = false;
  }

  clearCaches() {
    this.cache.clear();
    this.floorSheetCache.clear();
    this.bigBossCache.clear();
    this.heroCache.clear();
  }

  setUseOriginal(enabled) {
    const next = Boolean(enabled);
    if (this.useOriginal !== next) {
      this.useOriginal = next;
      this.clearCaches();
    }
  }

  async loadOriginalAssets() {
    const entries = Object.entries(ASSET_MANIFEST);
    const results = await Promise.allSettled(
      entries.map(([key, url]) => loadImage(url).then((img) => [key, img]))
    );
    let loaded = 0;
    const failed = [];
    for (let i = 0; i < results.length; i++) {
      const r = results[i];
      if (r.status === 'fulfilled') {
        const [key, img] = r.value;
        this.sheets[key] = img;
        loaded += 1;
      } else {
        failed.push(entries[i][1]);
      }
    }
    this.assetsReady = loaded > 0;
    this.clearCaches();
    return { loaded, total: entries.length, failed };
  }

  isAnimatedBlock(blockInfo) {
    if (!blockInfo) return false;
    const { cls, id } = blockInfo;
    if (cls === 'enemys' || cls === 'npcs') return true;
    if (id === 'flower' || id === 'downPortal') return true;
    if (cls === 'animates' && LOOPING_ANIMATES.has(id)) return true;
    return false;
  }

  _sliceSheet(img, sx, sy, sw, sh, dw = TILE_SIZE, dh = TILE_SIZE) {
    const c = makeCanvas(dw, dh);
    const ctx = c.getContext('2d');
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(img, sx, sy, sw, sh, 0, 0, dw, dh);
    return c;
  }

  /**
   * Pre-baked 624x624 full 13x13 floor canvas per zone (1 drawImage instead of 169!).
   */
  getFloorSheet(zone) {
    const cacheKey = `${this.useOriginal && this.sheets.terrains ? 'orig' : 'proc'}:${zone}`;
    if (this.floorSheetCache.has(cacheKey)) return this.floorSheetCache.get(cacheKey);
    const c = makeCanvas(TILE_SIZE * 13, TILE_SIZE * 13);
    const ctx = c.getContext('2d');
    ctx.imageSmoothingEnabled = false;
    if (this.useOriginal && this.sheets.terrains) {
      const gTile = this._sliceSheet(this.sheets.terrains, 0, 0, 32, 32, TILE_SIZE, TILE_SIZE);
      for (let y = 0; y < 13; y++) {
        for (let x = 0; x < 13; x++) {
          ctx.drawImage(gTile, x * TILE_SIZE, y * TILE_SIZE);
        }
      }
    } else {
      const t0 = this.getFloorTile(zone, 0);
      const t1 = this.getFloorTile(zone, 1);
      for (let y = 0; y < 13; y++) {
        for (let x = 0; x < 13; x++) {
          ctx.drawImage((x + y) & 1 ? t1 : t0, x * TILE_SIZE, y * TILE_SIZE);
        }
      }
    }
    this.floorSheetCache.set(cacheKey, c);
    return c;
  }

  getFloorTile(zone, parity) {
    const key = `floor:${zone}:${parity}`;
    if (this.cache.has(key)) return this.cache.get(key);
    const c = makeCanvas();
    const ctx = c.getContext('2d');
    const palettes = {
      main: parity ? ['#242b3d', '#293246', '#1b2130'] : ['#212838', '#262e41', '#181e2c'],
      base: parity ? ['#1c1e2e', '#222538', '#141623'] : ['#191b29', '#1f2233', '#12131f'],
      mota: parity ? ['#231b38', '#2a2144', '#181228'] : ['#1f1732', '#261d3d', '#151023'],
    };
    const [base, hi, lo] = palettes[zone] || palettes.main;
    ctx.fillStyle = base;
    ctx.fillRect(0, 0, 48, 48);
    // Subtle stone flagstone seams
    ctx.strokeStyle = lo;
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, 0.5, 47, 47);
    ctx.fillStyle = hi;
    ctx.fillRect(2, 2, 44, 2);
    ctx.fillRect(2, 2, 2, 44);
    // Subtle stone speckles
    ctx.fillStyle = 'rgba(255,255,255,0.03)';
    ctx.fillRect(10, 12, 6, 4);
    ctx.fillRect(30, 28, 8, 4);
    if (zone === 'mota') {
      ctx.strokeStyle = 'rgba(167,139,250,0.08)';
      ctx.strokeRect(6.5, 6.5, 35, 35);
    }
    this.cache.set(key, c);
    return c;
  }

  getHero(dir = 'down', frame = 0, proofType = null) {
    if (this.useOriginal) {
      const sheetKey = proofType ? `hero_${proofType}` : 'hero';
      const img = this.sheets[sheetKey] || this.sheets.hero;
      if (img) {
        const f = ((frame % 4) + 4) % 4;
        const row = ORIGINAL_ICONS.hero[dir] ?? 0;
        const key = `orig:${sheetKey}:${dir}:${f}`;
        if (this.heroCache.has(key)) return this.heroCache.get(key);
        const c = this._sliceSheet(img, f * 32, row * 32, 32, 32, TILE_SIZE, TILE_SIZE);
        this.heroCache.set(key, c);
        return c;
      }
    }

    const pKey = `proc:${dir}`;
    if (this.heroCache.has(pKey)) return this.heroCache.get(pKey);
    const c = makeCanvas();
    const ctx = c.getContext('2d');

    // Ground shadow
    ctx.fillStyle = 'rgba(0,0,0,0.42)';
    ctx.beginPath();
    ctx.ellipse(24, 42, 13, 4.5, 0, 0, Math.PI * 2);
    ctx.fill();

    // Cape
    ctx.fillStyle = '#dc2626';
    roundRect(ctx, 13, 18, 22, 18, 5);
    ctx.fill();

    // Armored torso
    ctx.fillStyle = '#38bdf8';
    roundRect(ctx, 15, 20, 18, 15, 4);
    ctx.fill();
    ctx.fillStyle = '#e0f2fe';
    ctx.fillRect(22, 21, 4, 12);
    // Belt
    ctx.fillStyle = '#fbbf24';
    ctx.fillRect(15, 31, 18, 3);

    // Boots
    ctx.fillStyle = '#334155';
    ctx.fillRect(16, 35, 6, 6);
    ctx.fillRect(26, 35, 6, 6);

    // Head & Hair
    ctx.fillStyle = '#fde68a';
    ctx.beginPath();
    ctx.arc(24, 15, 9, 0, Math.PI * 2);
    ctx.fill();

    // Spiky adventurer helmet / hair
    ctx.fillStyle = '#0284c7';
    ctx.beginPath();
    ctx.arc(24, 13, 9.5, Math.PI, Math.PI * 2);
    ctx.fill();
    // Gold crown band
    ctx.fillStyle = '#fbbf24';
    ctx.fillRect(15, 11, 18, 3);
    // Plume
    ctx.fillStyle = '#f87171';
    ctx.beginPath();
    ctx.moveTo(24, 2);
    ctx.lineTo(29, 8);
    ctx.lineTo(20, 8);
    ctx.closePath();
    ctx.fill();

    // Eyes based on facing direction
    ctx.fillStyle = '#0f172a';
    if (dir === 'down') {
      ctx.fillRect(20, 15, 2.5, 3);
      ctx.fillRect(26, 15, 2.5, 3);
    } else if (dir === 'left') {
      ctx.fillRect(17, 15, 2.5, 3);
      ctx.fillRect(22, 15, 2.5, 3);
    } else if (dir === 'right') {
      ctx.fillRect(24, 15, 2.5, 3);
      ctx.fillRect(29, 15, 2.5, 3);
    } else {
      // Back of head (up)
      ctx.fillStyle = '#0369a1';
      ctx.beginPath();
      ctx.arc(24, 15, 9, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#fbbf24';
      ctx.fillRect(15, 11, 18, 3);
    }

    // Sword & Shield
    if (dir !== 'up') {
      // Shield on left/right
      ctx.fillStyle = '#fbbf24';
      roundRect(ctx, dir === 'left' ? 8 : 33, 21, 7, 11, 3);
      ctx.fill();
      ctx.fillStyle = '#0ea5e9';
      ctx.fillRect(dir === 'left' ? 10 : 35, 23, 3, 7);
      // Sword blade
      ctx.strokeStyle = '#f8fafc';
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      if (dir === 'left') {
        ctx.moveTo(35, 28); ctx.lineTo(42, 14);
      } else {
        ctx.moveTo(12, 28); ctx.lineTo(7, 13);
      }
      ctx.stroke();
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 3;
      ctx.beginPath();
      if (dir === 'left') {
        ctx.moveTo(33, 26); ctx.lineTo(39, 28);
      } else {
        ctx.moveTo(9, 26); ctx.lineTo(15, 28);
      }
      ctx.stroke();
    }

    this.heroCache.set(pKey, c);
    return c;
  }

  getBigBoss(eid, frame = 0) {
    if (this.useOriginal && this.sheets.dragon) {
      const row = ORIGINAL_ICONS.bigBoss[eid];
      if (row !== undefined) {
        const f = ((frame % 4) + 4) % 4;
        const key = `orig:${eid}:${f}`;
        if (this.bigBossCache.has(key)) return this.bigBossCache.get(key);
        const c = this._sliceSheet(this.sheets.dragon, f * 96, row * 96, 96, 96, TILE_SIZE * 3, TILE_SIZE * 3);
        this.bigBossCache.set(key, c);
        return c;
      }
    }

    const pKey = `proc:${eid}`;
    if (this.bigBossCache.has(pKey)) return this.bigBossCache.get(pKey);
    const c = makeCanvas(144, 144);
    const ctx = c.getContext('2d');

    if (eid === 'octopus') {
      // Giant Kraken / Octopus
      const grad = ctx.createRadialGradient(72, 62, 12, 72, 72, 68);
      grad.addColorStop(0, '#c084fc');
      grad.addColorStop(0.55, '#7e22ce');
      grad.addColorStop(1, '#3b0764');
      // Tentacles
      ctx.strokeStyle = '#6b21a8';
      ctx.lineWidth = 11;
      ctx.lineCap = 'round';
      for (const [cx, cy, ex, ey] of [
        [44, 88, 16, 126], [56, 94, 38, 132], [88, 94, 106, 132], [100, 88, 128, 126],
        [32, 78, 12, 98], [112, 78, 132, 98],
      ]) {
        ctx.beginPath();
        ctx.moveTo(72, 84);
        ctx.quadraticCurveTo(cx, cy, ex, ey);
        ctx.stroke();
      }
      // Mantle head
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.ellipse(72, 56, 44, 42, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.strokeStyle = '#e9d5ff';
      ctx.lineWidth = 2;
      ctx.stroke();
      // Glowing amber eyes
      ctx.fillStyle = '#fef08a';
      ctx.beginPath();
      ctx.ellipse(54, 62, 10, 7, 0.25, 0, Math.PI * 2);
      ctx.ellipse(90, 62, 10, 7, -0.25, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = '#0f172a';
      ctx.fillRect(52, 58, 4, 9);
      ctx.fillRect(88, 58, 4, 9);
    } else {
      // magicDragon (crimson-gold) or E336 (toxic emerald poison dragon)
      const isPoison = eid === 'E336';
      const cMain = isPoison ? '#16a34a' : '#dc2626';
      const cDark = isPoison ? '#14532d' : '#7f1d1d';
      const cLight = isPoison ? '#86efac' : '#fca5a5';
      const cAccent = isPoison ? '#a3e635' : '#fbbf24';

      // Spread dragon wings
      ctx.fillStyle = cDark;
      ctx.beginPath();
      ctx.moveTo(72, 56); ctx.lineTo(8, 20); ctx.lineTo(14, 90); ctx.lineTo(48, 86); ctx.closePath();
      ctx.moveTo(72, 56); ctx.lineTo(136, 20); ctx.lineTo(130, 90); ctx.lineTo(96, 86); ctx.closePath();
      ctx.fill();
      ctx.strokeStyle = cLight;
      ctx.lineWidth = 2.5;
      ctx.stroke();

      // Dragon body & scales
      ctx.fillStyle = cMain;
      ctx.beginPath();
      ctx.ellipse(72, 84, 34, 44, 0, 0, Math.PI * 2);
      ctx.fill();
      // Belly plates
      ctx.fillStyle = cAccent;
      for (let i = 0; i < 4; i++) {
        ctx.beginPath();
        ctx.ellipse(72, 72 + i * 14, 18 - i * 2, 6, 0, 0, Math.PI * 2);
        ctx.fill();
      }

      // Fierce Dragon Head & Horns
      ctx.fillStyle = cMain;
      ctx.beginPath();
      ctx.moveTo(46, 36); ctx.lineTo(98, 36); ctx.lineTo(90, 74); ctx.lineTo(54, 74); ctx.closePath();
      ctx.fill();
      ctx.strokeStyle = cDark;
      ctx.lineWidth = 2;
      ctx.stroke();

      // Curved Horns
      ctx.strokeStyle = '#f8fafc';
      ctx.lineWidth = 6;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(52, 38); ctx.quadraticCurveTo(34, 22, 40, 8);
      ctx.moveTo(92, 38); ctx.quadraticCurveTo(110, 22, 104, 8);
      ctx.stroke();

      // Glowing eyes & fangs
      ctx.fillStyle = isPoison ? '#fde047' : '#fef08a';
      ctx.beginPath();
      ctx.moveTo(54, 48); ctx.lineTo(66, 52); ctx.lineTo(56, 57); ctx.closePath();
      ctx.moveTo(90, 48); ctx.lineTo(78, 52); ctx.lineTo(88, 57); ctx.closePath();
      ctx.fill();

      ctx.fillStyle = '#ffffff';
      ctx.beginPath();
      ctx.moveTo(60, 68); ctx.lineTo(64, 78); ctx.lineTo(68, 68);
      ctx.moveTo(76, 68); ctx.lineTo(80, 78); ctx.lineTo(84, 68);
      ctx.fill();
    }

    this.bigBossCache.set(pKey, c);
    return c;
  }

  _getPortalIndicator(bid, frame) {
    const f = ((frame % 4) + 4) % 4;
    const key = `portal_ind:${bid}:${f}`;
    if (this.cache.has(key)) return this.cache.get(key);
    const c = makeCanvas();
    const ctx = c.getContext('2d');
    const isFlower = bid === 'flower';
    const pulse = [0, 1.5, 2.5, 1.5][f];
    const g = ctx.createRadialGradient(24, 24, 3, 24, 24, 18 + pulse);
    if (isFlower) {
      g.addColorStop(0, 'rgba(254, 240, 138, 0.72)');
      g.addColorStop(0.55, 'rgba(192, 132, 252, 0.42)');
      g.addColorStop(1, 'rgba(139, 92, 246, 0)');
    } else {
      g.addColorStop(0, 'rgba(125, 211, 252, 0.65)');
      g.addColorStop(0.55, 'rgba(56, 189, 248, 0.35)');
      g.addColorStop(1, 'rgba(14, 165, 233, 0)');
    }
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(24, 24, 19 + pulse, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = isFlower ? 'rgba(245, 208, 254, 0.85)' : 'rgba(186, 230, 253, 0.85)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(24, 24, 12 + pulse * 0.6, 0, Math.PI * 2);
    ctx.stroke();

    ctx.fillStyle = isFlower ? '#fef08a' : '#e0f2fe';
    ctx.font = 'bold 11px sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText(isFlower ? '传' : '出', 24, 24.5);

    this.cache.set(key, c);
    return c;
  }

  getBlock(blockNum, blockInfo, enemyData, frame = 0) {
    const bid = blockInfo.id;
    const cls = blockInfo.cls;

    // Original flower (terrains[42]) and downPortal (animates[27]) are blank transparent floor tiles;
    // render a subtle glowing portal ring so hidden entrances/exits stay readable!
    if (this.useOriginal && (bid === 'flower' || bid === 'downPortal')) {
      return this._getPortalIndicator(bid, frame);
    }

    if (this.useOriginal) {
      const sheet = this.sheets[cls];
      const row = ORIGINAL_ICONS[cls]?.[bid];
      if (sheet && row !== undefined) {
        let srcFrame = 0;
        if (cls === 'npcs' || cls === 'enemys') {
          srcFrame = ((frame % 2) + 2) % 2;
        } else if (cls === 'animates' && LOOPING_ANIMATES.has(bid)) {
          srcFrame = ((frame % 4) + 4) % 4;
        }
        const oKey = `orig:${cls}:${bid}:${srcFrame}`;
        if (this.cache.has(oKey)) return this.cache.get(oKey);
        const c = this._sliceSheet(sheet, srcFrame * 32, row * 32, 32, 32, TILE_SIZE, TILE_SIZE);
        this.cache.set(oKey, c);
        return c;
      }
    }

    const key = `proc:${blockNum}`;
    if (this.cache.has(key)) return this.cache.get(key);
    const c = makeCanvas();
    const ctx = c.getContext('2d');

    if (cls === 'terrains' || cls === 'animates') {
      this._drawTerrainOrDoor(ctx, bid);
    } else if (cls === 'items') {
      this._drawItem(ctx, bid);
    } else if (cls === 'npcs') {
      this._drawNpc(ctx, bid);
    } else if (cls === 'enemys') {
      this._drawEnemy(ctx, bid, enemyData);
    }

    this.cache.set(key, c);
    return c;
  }

  _drawBrickWall(ctx, base, light, dark, crack = false) {
    ctx.fillStyle = base;
    ctx.fillRect(0, 0, 48, 48);
    // 3 rows of beveled masonry bricks
    const rows = [
      [0, 16, [0, 24]],
      [16, 16, [-12, 12, 36]],
      [32, 16, [0, 24]],
    ];
    for (const [y, h, xs] of rows) {
      for (const x of xs) {
        ctx.fillStyle = base;
        ctx.fillRect(x + 1, y + 1, 22, h - 2);
        ctx.fillStyle = light;
        ctx.fillRect(x + 1, y + 1, 22, 2);
        ctx.fillRect(x + 1, y + 1, 2, h - 2);
        ctx.fillStyle = dark;
        ctx.fillRect(x + 1, y + h - 3, 22, 2);
        ctx.fillRect(x + 21, y + 1, 2, h - 2);
      }
    }
    if (crack) {
      ctx.strokeStyle = '#fef08a';
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(14, 6); ctx.lineTo(22, 18); ctx.lineTo(18, 28); ctx.lineTo(30, 40);
      ctx.moveTo(22, 18); ctx.lineTo(34, 20);
      ctx.stroke();
      ctx.strokeStyle = 'rgba(0,0,0,0.65)';
      ctx.lineWidth = 1;
      ctx.stroke();
    }
  }

  _drawDoor(ctx, frameCol, bodyCol, keyCol, style = 'normal') {
    // Stone doorframe
    ctx.fillStyle = '#334155';
    ctx.fillRect(2, 2, 44, 44);
    ctx.fillStyle = frameCol;
    roundRect(ctx, 5, 4, 38, 42, 4);
    ctx.fill();
    ctx.fillStyle = bodyCol;
    roundRect(ctx, 9, 8, 30, 36, 2);
    ctx.fill();

    if (style === 'steel') {
      ctx.fillStyle = '#1e293b';
      for (let x = 12; x <= 34; x += 6) ctx.fillRect(x, 8, 3, 36);
      ctx.fillStyle = '#94a3b8';
      ctx.fillRect(9, 18, 30, 3);
      ctx.fillRect(9, 32, 30, 3);
    } else if (style === 'special') {
      ctx.strokeStyle = '#fbbf24';
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      ctx.arc(24, 24, 9, 0, Math.PI * 2);
      ctx.stroke();
      ctx.fillStyle = '#fbbf24';
      ctx.beginPath();
      ctx.moveTo(24, 16); ctx.lineTo(30, 24); ctx.lineTo(24, 32); ctx.lineTo(18, 24); ctx.closePath();
      ctx.fill();
    } else {
      // Cross bands & keyhole
      ctx.fillStyle = frameCol;
      ctx.fillRect(9, 15, 30, 3);
      ctx.fillRect(9, 33, 30, 3);
      ctx.fillStyle = '#0f172a';
      ctx.beginPath();
      ctx.arc(24, 23, 3.8, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillRect(22.2, 25, 3.6, 6);
      // Key sparkle rim
      ctx.strokeStyle = keyCol;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(24, 23, 5, 0, Math.PI * 2);
      ctx.stroke();
    }
  }

  _drawTerrainOrDoor(ctx, bid) {
    switch (bid) {
      case 'yellowWall':
        this._drawBrickWall(ctx, '#785a32', '#a8824c', '#4a3519');
        break;
      case 'whiteWall':
      case 'whiteWallDoor':
        this._drawBrickWall(ctx, '#64748b', '#94a3b8', '#334155');
        break;
      case 'blueWall':
        this._drawBrickWall(ctx, '#28456c', '#456fa3', '#162842');
        break;
      case 'walldoor':
        this._drawBrickWall(ctx, '#64748b', '#94a3b8', '#334155', true);
        break;
      case 'walldoor3':
        this._drawBrickWall(ctx, '#2f527d', '#5884ba', '#172b47', true);
        break;
      case 'star':
        ctx.fillStyle = '#070916';
        ctx.fillRect(0, 0, 48, 48);
        ctx.fillStyle = '#e0e7ff';
        for (const [x, y, r] of [[8, 10, 1.3], [28, 7, 1.8], [39, 18, 1.2], [15, 30, 1.6], [34, 38, 1.4], [22, 22, 1]]) {
          ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2); ctx.fill();
        }
        ctx.fillStyle = '#818cf8';
        ctx.beginPath(); ctx.arc(10, 38, 1.5, 0, Math.PI * 2); ctx.fill();
        break;
      case 'lava': {
        const g = ctx.createLinearGradient(0, 0, 48, 48);
        g.addColorStop(0, '#dc2626');
        g.addColorStop(0.5, '#f97316');
        g.addColorStop(1, '#b91c1c');
        ctx.fillStyle = g;
        ctx.fillRect(0, 0, 48, 48);
        ctx.strokeStyle = '#fde047';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(4, 14); ctx.quadraticCurveTo(18, 6, 30, 16); ctx.quadraticCurveTo(40, 22, 46, 12);
        ctx.moveTo(2, 34); ctx.quadraticCurveTo(16, 26, 28, 36); ctx.quadraticCurveTo(38, 42, 46, 32);
        ctx.stroke();
        break;
      }
      case 'lavaNet':
        ctx.strokeStyle = 'rgba(239,68,68,0.85)';
        ctx.lineWidth = 2.2;
        for (let i = 6; i < 48; i += 10) {
          ctx.beginPath(); ctx.moveTo(i, 4); ctx.lineTo(48 - i, 44); ctx.stroke();
          ctx.beginPath(); ctx.moveTo(4, i); ctx.lineTo(44, 48 - i); ctx.stroke();
        }
        ctx.fillStyle = 'rgba(251,146,60,0.28)';
        ctx.fillRect(4, 4, 40, 40);
        ctx.fillStyle = '#fef08a';
        ctx.font = 'bold 10px sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText('炎', 24, 28);
        break;
      case 'yellowDoor':
        this._drawDoor(ctx, '#eab308', '#a16207', '#fef08a');
        break;
      case 'blueDoor':
        this._drawDoor(ctx, '#38bdf8', '#0369a1', '#bae6fd');
        break;
      case 'redDoor':
        this._drawDoor(ctx, '#f87171', '#991b1b', '#fecaca');
        break;
      case 'greenDoor':
        this._drawDoor(ctx, '#34d399', '#065f46', '#a7f3d0');
        break;
      case 'steelDoor':
        this._drawDoor(ctx, '#94a3b8', '#475569', '#e2e8f0', 'steel');
        break;
      case 'specialDoor':
        this._drawDoor(ctx, '#c084fc', '#4c1d95', '#fde047', 'special');
        break;
      case 'upFloor':
      case 'downFloor':
      case 'downPortal': {
        const up = bid === 'upFloor';
        ctx.fillStyle = '#1e293b';
        roundRect(ctx, 4, 4, 40, 40, 5);
        ctx.fill();
        ctx.strokeStyle = up ? '#34d399' : '#fb923c';
        ctx.lineWidth = 2;
        ctx.stroke();
        // Steps
        for (let s = 0; s < 5; s++) {
          ctx.fillStyle = s % 2 === 0 ? '#64748b' : '#475569';
          const sx = up ? 8 + s * 6 : 32 - s * 6;
          const sy = 34 - s * 6;
          ctx.fillRect(up ? sx : 8, sy, up ? 32 - s * 6 : 32 - (4 - s) * 6, 5);
        }
        // Clear directional badge
        ctx.fillStyle = up ? '#34d399' : '#fb923c';
        ctx.beginPath();
        if (up) {
          ctx.moveTo(15, 11); ctx.lineTo(22, 20); ctx.lineTo(8, 20);
        } else {
          ctx.moveTo(33, 37); ctx.lineTo(40, 28); ctx.lineTo(26, 28);
        }
        ctx.closePath();
        ctx.fill();
        break;
      }
      case 'flower': {
        // Mystic Lotus Teleport
        const g = ctx.createRadialGradient(24, 24, 3, 24, 24, 20);
        g.addColorStop(0, '#fef08a');
        g.addColorStop(0.5, '#c084fc');
        g.addColorStop(1, 'rgba(139,92,246,0)');
        ctx.fillStyle = g;
        ctx.beginPath(); ctx.arc(24, 24, 21, 0, Math.PI * 2); ctx.fill();
        ctx.strokeStyle = '#f5d0fe';
        ctx.lineWidth = 2;
        for (let a = 0; a < 6; a++) {
          const ang = (a * Math.PI) / 3;
          ctx.beginPath();
          ctx.ellipse(24 + Math.cos(ang) * 8, 24 + Math.sin(ang) * 8, 6, 3.5, ang, 0, Math.PI * 2);
          ctx.stroke();
        }
        break;
      }
      case 'blueShop-left':
      case 'blueShop-right':
      case 'pinkShop-left':
      case 'pinkShop-right': {
        const pink = bid.startsWith('pink');
        const left = bid.endsWith('left');
        ctx.fillStyle = pink ? '#581c87' : '#1e3a8a';
        ctx.fillRect(0, 4, 48, 40);
        ctx.fillStyle = pink ? '#a855f7' : '#3b82f6';
        ctx.fillRect(left ? 6 : 0, 8, 42, 32);
        ctx.fillStyle = '#fbbf24';
        ctx.fillRect(left ? 6 : 0, 8, 42, 3);
        ctx.fillRect(left ? 6 : 0, 37, 42, 3);
        // Pillar accent
        ctx.fillStyle = '#e2e8f0';
        ctx.fillRect(left ? 12 : 28, 12, 8, 24);
        break;
      }
      default:
        // airwall or unknown solid
        ctx.fillStyle = '#0f172a';
        ctx.fillRect(0, 0, 48, 48);
        break;
    }
  }

  _drawKey(ctx, color, hi, label) {
    ctx.strokeStyle = color;
    ctx.fillStyle = color;
    ctx.lineWidth = 3.5;
    ctx.beginPath();
    ctx.arc(17, 17, 7, 0, Math.PI * 2);
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(22, 22); ctx.lineTo(36, 36);
    ctx.moveTo(30, 30); ctx.lineTo(26, 34);
    ctx.moveTo(34, 34); ctx.lineTo(30, 38);
    ctx.stroke();
    ctx.fillStyle = hi;
    ctx.beginPath(); ctx.arc(15, 15, 2, 0, Math.PI * 2); ctx.fill();
    if (label) {
      ctx.fillStyle = '#fff';
      ctx.font = 'bold 9px sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(label, 36, 15);
    }
  }

  _drawGem(ctx, main, hi, dark) {
    ctx.beginPath();
    ctx.moveTo(24, 7); ctx.lineTo(38, 21); ctx.lineTo(24, 41); ctx.lineTo(10, 21); ctx.closePath();
    ctx.fillStyle = main;
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(24, 7); ctx.lineTo(38, 21); ctx.lineTo(24, 23); ctx.closePath();
    ctx.fillStyle = hi;
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(24, 23); ctx.lineTo(38, 21); ctx.lineTo(24, 41); ctx.closePath();
    ctx.fillStyle = dark;
    ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.65)';
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }

  _drawPotion(ctx, liquid, glow, tag) {
    // Flask neck
    ctx.fillStyle = '#cbd5e1';
    ctx.fillRect(19, 8, 10, 7);
    ctx.fillStyle = '#92400e';
    ctx.fillRect(20, 5, 8, 4);
    // Flask body
    ctx.beginPath();
    ctx.arc(24, 28, 13, 0, Math.PI * 2);
    ctx.fillStyle = '#1e293b';
    ctx.fill();
    ctx.beginPath();
    ctx.arc(24, 28, 11, 0.15, Math.PI - 0.15);
    ctx.lineTo(13, 25);
    ctx.lineTo(35, 25);
    ctx.closePath();
    ctx.fillStyle = liquid;
    ctx.fill();
    ctx.beginPath();
    ctx.arc(24, 28, 12.5, 0, Math.PI * 2);
    ctx.strokeStyle = glow;
    ctx.lineWidth = 2;
    ctx.stroke();
    // Highlight
    ctx.fillStyle = 'rgba(255,255,255,0.6)';
    ctx.beginPath(); ctx.ellipse(19, 23, 2.5, 4, -0.4, 0, Math.PI * 2); ctx.fill();
    if (tag) {
      ctx.fillStyle = '#fef08a';
      ctx.font = 'bold 11px sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(tag, 24, 33);
    }
  }

  _drawSword(ctx, tier) {
    const cols = ['#94a3b8', '#e2e8f0', '#38bdf8', '#fde047', '#f43f5e'];
    const glow = cols[tier - 1] || '#fff';
    ctx.save();
    ctx.translate(24, 24);
    ctx.rotate(-Math.PI / 4);
    // Blade
    ctx.fillStyle = glow;
    ctx.beginPath();
    ctx.moveTo(0, -19); ctx.lineTo(5, -12); ctx.lineTo(4, 8); ctx.lineTo(-4, 8); ctx.lineTo(-5, -12); ctx.closePath();
    ctx.fill();
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(-1, -15, 2, 22);
    // Guard & Hilt
    ctx.fillStyle = '#fbbf24';
    ctx.fillRect(-9, 7, 18, 4);
    ctx.fillStyle = '#78350f';
    ctx.fillRect(-2.5, 11, 5, 7);
    ctx.restore();
    // Tier badge
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(32, 32, 13, 13);
    ctx.fillStyle = glow;
    ctx.font = 'bold 10px monospace';
    ctx.textAlign = 'center';
    ctx.fillText(`S${tier}`, 38.5, 42);
  }

  _drawShield(ctx, tier) {
    const cols = ['#94a3b8', '#38bdf8', '#d97706', '#fde047', '#f43f5e'];
    const c = cols[tier - 1] || '#fff';
    ctx.beginPath();
    ctx.moveTo(24, 7); ctx.lineTo(39, 13); ctx.lineTo(37, 29); ctx.lineTo(24, 41); ctx.lineTo(11, 29); ctx.lineTo(9, 13); ctx.closePath();
    ctx.fillStyle = c;
    ctx.fill();
    ctx.strokeStyle = '#ffffff';
    ctx.lineWidth = 2;
    ctx.stroke();
    // Cross emblem
    ctx.fillStyle = 'rgba(15,23,42,0.45)';
    ctx.fillRect(22, 12, 4, 22);
    ctx.fillRect(14, 20, 20, 4);
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(32, 32, 13, 13);
    ctx.fillStyle = c;
    ctx.font = 'bold 10px monospace';
    ctx.textAlign = 'center';
    ctx.fillText(`D${tier}`, 38.5, 42);
  }

  _drawItem(ctx, bid) {
    switch (bid) {
      case 'yellowKey': this._drawKey(ctx, '#facc15', '#fef9c3'); break;
      case 'blueKey': this._drawKey(ctx, '#38bdf8', '#e0f2fe'); break;
      case 'redKey': this._drawKey(ctx, '#f87171', '#fee2e2'); break;
      case 'greenKey': this._drawKey(ctx, '#34d399', '#d1fae5', '花'); break;
      case 'bigKey':
        this._drawKey(ctx, '#facc15', '#fff', '×3');
        ctx.strokeStyle = '#38bdf8'; ctx.lineWidth = 2;
        ctx.beginPath(); ctx.arc(17, 17, 10, 0, Math.PI * 2); ctx.stroke();
        break;
      case 'redGem': this._drawGem(ctx, '#ef4444', '#fca5a5', '#991b1b'); break;
      case 'blueGem': this._drawGem(ctx, '#3b82f6', '#93c5fd', '#1d4ed8'); break;
      case 'greenGem': this._drawGem(ctx, '#10b981', '#6ee7b7', '#047857'); break;
      case 'redPotion': this._drawPotion(ctx, '#ef4444', '#fca5a5'); break;
      case 'bluePotion': this._drawPotion(ctx, '#3b82f6', '#93c5fd'); break;
      case 'greenPotion': this._drawPotion(ctx, '#10b981', '#6ee7b7', '+2k'); break;
      case 'superPotion': this._drawPotion(ctx, '#d946ef', '#fde047', '×2'); break;
      case 'poisonWine': this._drawPotion(ctx, '#22c55e', '#bbf7d0', '毒'); break;
      case 'weakWine': this._drawPotion(ctx, '#f59e0b', '#fde68a', '衰'); break;
      case 'sword1': this._drawSword(ctx, 1); break;
      case 'sword2': this._drawSword(ctx, 2); break;
      case 'sword3': this._drawSword(ctx, 3); break;
      case 'sword4': this._drawSword(ctx, 4); break;
      case 'sword5': this._drawSword(ctx, 5); break;
      case 'shield1': this._drawShield(ctx, 1); break;
      case 'shield2': this._drawShield(ctx, 2); break;
      case 'shield3': this._drawShield(ctx, 3); break;
      case 'shield4': this._drawShield(ctx, 4); break;
      case 'shield5': this._drawShield(ctx, 5); break;
      case 'moneyPocket':
        ctx.fillStyle = '#ca8a04';
        roundRect(ctx, 10, 16, 28, 22, 8); ctx.fill();
        ctx.fillStyle = '#fde047';
        ctx.font = 'bold 16px sans-serif'; ctx.textAlign = 'center';
        ctx.fillText('$', 24, 33);
        ctx.fillStyle = '#facc15';
        ctx.fillRect(17, 11, 14, 6);
        break;
      case 'Lvupfly':
        ctx.fillStyle = '#fbbf24';
        ctx.beginPath();
        ctx.moveTo(24, 10); ctx.lineTo(42, 16); ctx.lineTo(36, 30); ctx.lineTo(24, 24);
        ctx.lineTo(12, 30); ctx.lineTo(6, 16); ctx.closePath();
        ctx.fill();
        ctx.fillStyle = '#0f172a';
        ctx.font = 'bold 11px sans-serif'; ctx.textAlign = 'center';
        ctx.fillText('LV+', 24, 38);
        break;
      case 'pickaxe':
        ctx.strokeStyle = '#a16207'; ctx.lineWidth = 4;
        ctx.beginPath(); ctx.moveTo(12, 38); ctx.lineTo(34, 14); ctx.stroke();
        ctx.strokeStyle = '#cbd5e1'; ctx.lineWidth = 5;
        ctx.beginPath(); ctx.arc(28, 20, 12, -2.3, -0.4); ctx.stroke();
        break;
      case 'shoes':
        ctx.fillStyle = '#38bdf8';
        ctx.beginPath(); ctx.arc(24, 24, 14, 0, Math.PI * 2); ctx.fill();
        ctx.strokeStyle = '#e0f2fe'; ctx.lineWidth = 2.5;
        for (let a = 0; a < 3; a++) {
          const ang = (a * Math.PI) / 3;
          ctx.beginPath();
          ctx.moveTo(24 - Math.cos(ang) * 10, 24 - Math.sin(ang) * 10);
          ctx.lineTo(24 + Math.cos(ang) * 10, 24 + Math.sin(ang) * 10);
          ctx.stroke();
        }
        break;
      case 'knife':
        ctx.fillStyle = '#fde047';
        ctx.beginPath(); ctx.arc(24, 24, 16, 0, Math.PI * 2); ctx.fill();
        ctx.fillStyle = '#0f172a';
        ctx.font = 'bold 14px sans-serif'; ctx.textAlign = 'center';
        ctx.fillText('神剑', 24, 29);
        break;
      case 'proof_sage':
      case 'proof_brave':
      case 'proof_tyrant': {
        const col = bid === 'proof_sage' ? '#38bdf8' : bid === 'proof_brave' ? '#f43f5e' : '#a855f7';
        const ch = bid === 'proof_sage' ? '贤' : bid === 'proof_brave' ? '勇' : '霸';
        ctx.fillStyle = '#fbbf24';
        ctx.beginPath(); ctx.arc(24, 24, 16, 0, Math.PI * 2); ctx.fill();
        ctx.fillStyle = col;
        ctx.beginPath(); ctx.arc(24, 24, 12, 0, Math.PI * 2); ctx.fill();
        ctx.fillStyle = '#fff';
        ctx.font = 'bold 14px sans-serif'; ctx.textAlign = 'center';
        ctx.fillText(ch, 24, 29);
        break;
      }
      default:
        ctx.fillStyle = '#fbbf24';
        ctx.beginPath(); ctx.arc(24, 24, 12, 0, Math.PI * 2); ctx.fill();
        ctx.fillStyle = '#0f172a';
        ctx.font = 'bold 10px sans-serif'; ctx.textAlign = 'center';
        ctx.fillText('物', 24, 28);
        break;
    }
  }

  _drawNpc(ctx, bid) {
    if (bid === 'blueShop' || bid === 'pinkShop') {
      const pink = bid === 'pinkShop';
      ctx.fillStyle = pink ? '#581c87' : '#1e3a8a';
      ctx.fillRect(0, 4, 48, 40);
      ctx.fillStyle = pink ? '#c084fc' : '#60a5fa';
      ctx.beginPath(); ctx.arc(24, 24, 14, 0, Math.PI * 2); ctx.fill();
      ctx.fillStyle = '#fef08a';
      ctx.font = 'bold 13px sans-serif'; ctx.textAlign = 'center';
      ctx.fillText(pink ? '经' : '金', 24, 29);
      return;
    }
    if (bid === 'N354') {
      // Speed Wings (+3 AGI)
      ctx.fillStyle = '#2dd4bf';
      ctx.beginPath();
      ctx.moveTo(24, 10); ctx.lineTo(44, 14); ctx.lineTo(36, 32); ctx.lineTo(24, 24);
      ctx.lineTo(12, 32); ctx.lineTo(4, 14); ctx.closePath();
      ctx.fill();
      ctx.fillStyle = '#0f172a';
      ctx.font = 'bold 10px sans-serif'; ctx.textAlign = 'center';
      ctx.fillText('+3敏', 24, 39);
      return;
    }

    // Character NPC silhouette
    const styleMap = {
      man: { robe: '#64748b', hat: '#e2e8f0', tag: '老' },
      woman: { robe: '#ec4899', hat: '#fbcfe8', tag: '商' },
      thief: { robe: '#334155', hat: '#eab308', tag: '贼' },
      fairy: { robe: '#06b6d4', hat: '#fde047', tag: '仙' },
      womanMagician: { robe: '#7c3aed', hat: '#c4b5fd', tag: '巫' },
      realPrincess: { robe: '#f472b6', hat: '#fde047', tag: '真' },
      princess: { robe: '#fb7185', hat: '#fde047', tag: '公' },
      N353: { robe: '#fb7185', hat: '#fde047', tag: '公' },
    };
    const st = styleMap[bid] || { robe: '#6366f1', hat: '#e0e7ff', tag: 'NPC' };

    ctx.fillStyle = 'rgba(0,0,0,0.35)';
    ctx.beginPath(); ctx.ellipse(24, 42, 12, 4, 0, 0, Math.PI * 2); ctx.fill();
    ctx.fillStyle = st.robe;
    roundRect(ctx, 13, 21, 22, 19, 6); ctx.fill();
    ctx.fillStyle = '#fde68a';
    ctx.beginPath(); ctx.arc(24, 15, 8.5, 0, Math.PI * 2); ctx.fill();
    ctx.fillStyle = st.hat;
    ctx.beginPath(); ctx.arc(24, 11, 8.5, Math.PI, Math.PI * 2); ctx.fill();
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(20, 14, 2, 2.5);
    ctx.fillRect(26, 14, 2, 2.5);
    // Crisp mini badge
    ctx.fillStyle = '#0f172a';
    roundRect(ctx, 16, 26, 16, 12, 3); ctx.fill();
    ctx.fillStyle = '#f8fafc';
    ctx.font = 'bold 10px sans-serif'; ctx.textAlign = 'center';
    ctx.fillText(st.tag, 24, 35.5);
  }

  _drawEnemy(ctx, bid, enemyData) {
    // Ground shadow
    ctx.fillStyle = 'rgba(0,0,0,0.38)';
    ctx.beginPath(); ctx.ellipse(24, 41, 14, 4.5, 0, 0, Math.PI * 2); ctx.fill();

    // Archetype dispatch for crisp, recognizable RPG monster silhouettes
    if (bid.includes('Slime') || bid === 'slimelord' || bid === 'slimeMan') {
      const colMap = {
        greenSlime: ['#22c55e', '#86efac'],
        redSlime: ['#ef4444', '#fca5a5'],
        blackSlime: ['#475569', '#94a3b8'],
        slimelord: ['#eab308', '#fef08a'],
        slimeMan: ['#06b6d4', '#a5f3fc'],
        silverSlime: ['#cbd5e1', '#ffffff'],
        goldSlime: ['#f59e0b', '#fef08a'],
      };
      const [c1, c2] = colMap[bid] || ['#22c55e', '#86efac'];
      ctx.fillStyle = c1;
      ctx.beginPath();
      ctx.arc(24, 28, 13, Math.PI, Math.PI * 2);
      ctx.lineTo(37, 36);
      ctx.quadraticCurveTo(24, 41, 11, 36);
      ctx.closePath();
      ctx.fill();
      ctx.fillStyle = c2;
      ctx.beginPath(); ctx.ellipse(19, 22, 4, 2.5, -0.4, 0, Math.PI * 2); ctx.fill();
      // Eyes
      ctx.fillStyle = '#0f172a';
      ctx.fillRect(18, 26, 3, 4); ctx.fillRect(27, 26, 3, 4);
      if (bid === 'slimelord' || bid === 'goldSlime') {
        ctx.fillStyle = '#fde047';
        ctx.beginPath();
        ctx.moveTo(16, 15); ctx.lineTo(19, 9); ctx.lineTo(24, 13); ctx.lineTo(29, 9); ctx.lineTo(32, 15); ctx.closePath();
        ctx.fill();
      }
      return;
    }

    if (bid.toLowerCase().includes('bat')) {
      const colMap = {
        bat: '#8b5cf6',
        bigBat: '#6366f1',
        redBat: '#ef4444',
        poisonBat: '#22c55e',
      };
      const col = colMap[bid] || '#8b5cf6';
      ctx.fillStyle = col;
      // Wings
      ctx.beginPath();
      ctx.moveTo(24, 22); ctx.lineTo(5, 11); ctx.lineTo(9, 28); ctx.lineTo(18, 26); ctx.closePath();
      ctx.moveTo(24, 22); ctx.lineTo(43, 11); ctx.lineTo(39, 28); ctx.lineTo(30, 26); ctx.closePath();
      ctx.fill();
      // Body
      ctx.beginPath(); ctx.ellipse(24, 24, 7, 8, 0, 0, Math.PI * 2); ctx.fill();
      ctx.fillStyle = '#fef08a';
      ctx.fillRect(20, 21, 2.5, 2.5); ctx.fillRect(25.5, 21, 2.5, 2.5);
      return;
    }

    if (bid.includes('skeleton') || bid.includes('Skeleton') || bid === 'soldier' || bid === 'darkKnight') {
      const spectral = bid === 'ghostSkeleton' || bid === 'soldier' || bid === 'darkKnight';
      const poison = bid === 'poisonSkeleton';
      const bodyCol = bid === 'darkKnight' ? '#312e81' : spectral ? '#7c3aed' : poison ? '#15803d' : '#cbd5e1';
      const skullCol = poison ? '#bbf7d0' : spectral ? '#e9d5ff' : '#f8fafc';
      // Body/armor
      ctx.fillStyle = bodyCol;
      roundRect(ctx, 14, 23, 20, 15, 4); ctx.fill();
      // Skull
      ctx.fillStyle = skullCol;
      ctx.beginPath(); ctx.arc(24, 15, 8.5, 0, Math.PI * 2); ctx.fill();
      ctx.fillRect(19, 20, 10, 4);
      // Hollow eyes
      ctx.fillStyle = spectral ? '#38bdf8' : poison ? '#a3e635' : '#0f172a';
      ctx.fillRect(19, 14, 3.5, 3.5); ctx.fillRect(25.5, 14, 3.5, 3.5);
      // Blade
      ctx.strokeStyle = bid === 'darkKnight' ? '#c084fc' : '#e2e8f0';
      ctx.lineWidth = 2.5;
      ctx.beginPath(); ctx.moveTo(35, 33); ctx.lineTo(41, 10); ctx.stroke();
      return;
    }

    if (bid.includes('Priest') || bid.includes('Wizard') || bid === 'whiteKing' || bid === 'greenKing' || bid === 'blackMagician') {
      const colMap = {
        bluePriest: '#3b82f6',
        grayPriest: '#94a3b8',
        redPriest: '#ef4444',
        whiteKing: '#e2e8f0',
        greenKing: '#10b981',
        brownWizard: '#d97706',
        redWizard: '#dc2626',
        blackMagician: '#4c1d95',
      };
      const robe = colMap[bid] || '#6366f1';
      // Hooded cloak
      ctx.fillStyle = robe;
      ctx.beginPath();
      ctx.moveTo(24, 6); ctx.lineTo(38, 38); ctx.lineTo(10, 38); ctx.closePath();
      ctx.fill();
      // Face shadow & glowing eyes
      ctx.fillStyle = '#0f172a';
      ctx.beginPath(); ctx.arc(24, 17, 6, 0, Math.PI * 2); ctx.fill();
      ctx.fillStyle = '#fde047';
      ctx.fillRect(21, 16, 2, 2); ctx.fillRect(25, 16, 2, 2);
      // Staff
      ctx.strokeStyle = '#fbbf24'; ctx.lineWidth = 2.5;
      ctx.beginPath(); ctx.moveTo(38, 38); ctx.lineTo(38, 12); ctx.stroke();
      ctx.fillStyle = '#38bdf8';
      ctx.beginPath(); ctx.arc(38, 10, 3.5, 0, Math.PI * 2); ctx.fill();
      return;
    }

    if (bid.includes('Guard') || bid.includes('Knight') || bid.includes('swordsman') || bid.includes('Swordsman') || bid === 'badHero') {
      const colMap = {
        yellowGuard: '#eab308',
        blueGuard: '#3b82f6',
        redGuard: '#ef4444',
        yellowKnight: '#f59e0b',
        blueKnight: '#0284c7',
        redKnight: '#dc2626',
        swordsman: '#14b8a6',
        redSwordsman: '#f43f5e',
        badHero: '#6366f1',
      };
      const armor = colMap[bid] || '#94a3b8';
      // Armor body
      ctx.fillStyle = armor;
      roundRect(ctx, 13, 20, 22, 18, 4); ctx.fill();
      // Helmet
      ctx.beginPath(); ctx.arc(24, 14, 8.5, 0, Math.PI * 2); ctx.fill();
      ctx.fillStyle = '#0f172a';
      ctx.fillRect(18, 13, 12, 3.5);
      // Visor glow
      ctx.fillStyle = '#fef08a';
      ctx.fillRect(20, 14, 2.5, 1.8); ctx.fillRect(25.5, 14, 2.5, 1.8);
      // Sword
      ctx.strokeStyle = '#f8fafc'; ctx.lineWidth = 2.8;
      ctx.beginPath(); ctx.moveTo(9, 34); ctx.lineTo(6, 10); ctx.stroke();
      if (bid.includes('swordsman') || bid.includes('Swordsman')) {
        ctx.beginPath(); ctx.moveTo(39, 34); ctx.lineTo(42, 10); ctx.stroke();
      } else {
        // Shield
        ctx.fillStyle = '#fbbf24';
        roundRect(ctx, 33, 21, 8, 13, 3); ctx.fill();
      }
      return;
    }

    if (bid === 'rock' || bid === 'steelRock') {
      ctx.fillStyle = bid === 'steelRock' ? '#64748b' : '#78716c';
      ctx.beginPath();
      ctx.moveTo(14, 10); ctx.lineTo(34, 10); ctx.lineTo(41, 24); ctx.lineTo(36, 38); ctx.lineTo(12, 38); ctx.lineTo(7, 24); ctx.closePath();
      ctx.fill();
      ctx.strokeStyle = bid === 'steelRock' ? '#e2e8f0' : '#a8a29e';
      ctx.lineWidth = 2; ctx.stroke();
      ctx.fillStyle = '#f97316';
      ctx.fillRect(16, 20, 5, 3); ctx.fillRect(27, 20, 5, 3);
      return;
    }

    if (bid === 'whiteGhost') {
      // Mercury Ghost (水银人)
      const g = ctx.createRadialGradient(22, 16, 3, 24, 24, 18);
      g.addColorStop(0, '#ffffff');
      g.addColorStop(0.6, '#cbd5e1');
      g.addColorStop(1, '#64748b');
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(24, 16, 9, Math.PI, Math.PI * 2);
      ctx.lineTo(34, 37); ctx.lineTo(28, 33); ctx.lineTo(24, 38); ctx.lineTo(20, 33); ctx.lineTo(14, 37); ctx.closePath();
      ctx.fill();
      ctx.fillStyle = '#0ea5e9';
      ctx.fillRect(19, 15, 3, 3); ctx.fillRect(26, 15, 3, 3);
      return;
    }

    if (bid.includes('zombie') || bid.includes('Zombie')) {
      const col = bid === 'poisonZombie' ? '#16a34a' : bid === 'zombieKnight' ? '#4d7c0f' : '#65a30d';
      ctx.fillStyle = '#334155';
      roundRect(ctx, 14, 22, 20, 16, 4); ctx.fill();
      ctx.fillStyle = col;
      ctx.beginPath(); ctx.arc(24, 15, 8.5, 0, Math.PI * 2); ctx.fill();
      ctx.fillStyle = '#ef4444';
      ctx.fillRect(19, 14, 3, 2.5); ctx.fillRect(26, 14, 3, 2.5);
      return;
    }

    // Bosses & Demon Lords (yellowKing, redKing, vamp, badPrincess, etc.)
    const isVamp = bid === 'vamp';
    const isPrincess = bid === 'badPrincess';
    ctx.fillStyle = isVamp ? '#7f1d1d' : isPrincess ? '#be185d' : bid === 'redKing' ? '#991b1b' : '#b45309';
    if (isVamp) {
      // Vampire Overlord cape wings
      ctx.beginPath();
      ctx.moveTo(24, 16); ctx.lineTo(3, 8); ctx.lineTo(6, 36); ctx.lineTo(24, 32);
      ctx.lineTo(42, 36); ctx.lineTo(45, 8); ctx.closePath();
      ctx.fill();
    }
    roundRect(ctx, 12, 18, 24, 20, 5); ctx.fill();
    ctx.fillStyle = isVamp ? '#fecdd3' : isPrincess ? '#fde68a' : '#fbbf24';
    ctx.beginPath(); ctx.arc(24, 14, 8, 0, Math.PI * 2); ctx.fill();
    // Demon horns / crown
    ctx.fillStyle = isVamp ? '#f43f5e' : '#fde047';
    ctx.beginPath();
    ctx.moveTo(15, 11); ctx.lineTo(11, 3); ctx.lineTo(20, 9);
    ctx.moveTo(33, 11); ctx.lineTo(37, 3); ctx.lineTo(28, 9);
    ctx.fill();
    ctx.fillStyle = '#ef4444';
    ctx.fillRect(19, 13, 3, 3); ctx.fillRect(26, 13, 3, 3);
  }
}
