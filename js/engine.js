// Exact 1:1 JS port of 新新魔塔 Ver 1.1 Speedy Mode Game Engine (sim.py)
// Supports interactive play, click-to-move BFS, undo/redo, quick-shops, floor-fly,
// and bit-exact replay of route_optimal.json (38,931,109 HP, 0-HP discrepancy).

import { calcDamage, hasSpecial, jsRound } from './combat.js';

export const DIRS = {
  up: [0, -1],
  down: [0, 1],
  left: [-1, 0],
  right: [1, 0],
};

export const SHOP_META = {
  moneyShop3F: {
    id: 'moneyShop3F',
    name: '3F 金币商店',
    npc: '贪婪之神',
    leaveChoice: -1,
    getCostText: (e) => `${20 + e.shop3fTimes} 金币`,
    getChoices: (e) => {
      const cost = 20 + e.shop3fTimes;
      return [
        { idx: 0, label: '体力 +500', cost: `$${cost}`, canAfford: e.money >= cost },
        { idx: 1, label: '攻击 +3', cost: `$${cost}`, canAfford: e.money >= cost },
        { idx: 2, label: '防御 +3', cost: `$${cost}`, canAfford: e.money >= cost },
      ];
    },
  },
  moneyShopB5F: {
    id: 'moneyShopB5F',
    name: 'B5F 金币商店',
    npc: '贪婪之神',
    leaveChoice: -1,
    getCostText: (e) => `${50 + 2 * e.shopB5fTimes} 金币`,
    getChoices: (e) => {
      const cost = 50 + 2 * e.shopB5fTimes;
      return [
        { idx: 0, label: '体力 +800', cost: `$${cost}`, canAfford: e.money >= cost },
        { idx: 1, label: '攻击 +6', cost: `$${cost}`, canAfford: e.money >= cost },
        { idx: 2, label: '防御 +6', cost: `$${cost}`, canAfford: e.money >= cost },
      ];
    },
  },
  expShop7F: {
    id: 'expShop7F',
    name: '7F 经验商店',
    npc: '战斗之神',
    leaveChoice: -1,
    getCostText: () => '经验兑换',
    getChoices: (e) => [
      { idx: 0, label: '等级 +1 (+250血/+3攻/+3防)', cost: '70 EXP', canAfford: e.exp >= 70 },
      { idx: 1, label: '攻击 +1', cost: '20 EXP', canAfford: e.exp >= 20 },
      { idx: 2, label: '防御 +2', cost: '20 EXP', canAfford: e.exp >= 20 },
    ],
  },
  expShopB7F: {
    id: 'expShopB7F',
    name: 'B7F 经验商店',
    npc: '战斗之神',
    leaveChoice: -1,
    getCostText: () => '高级经验兑换',
    getChoices: (e) => [
      { idx: 0, label: '等级 +3 (+600血/+10攻/+10防)', cost: '190 EXP', canAfford: e.exp >= 190 },
      { idx: 1, label: '攻击 +3', cost: '50 EXP', canAfford: e.exp >= 50 },
      { idx: 2, label: '防御 +5', cost: '50 EXP', canAfford: e.exp >= 50 },
    ],
  },
  keyShop: {
    id: 'keyShop',
    name: '盗贼钥匙店',
    npc: '盗贼',
    leaveChoice: -1,
    getCostText: () => '购买钥匙',
    getChoices: (e) => [
      { idx: 0, label: '黄钥匙 +1', cost: '$20', canAfford: e.money >= 20 },
      { idx: 1, label: '蓝钥匙 +1', cost: '$80', canAfford: e.money >= 80 },
    ],
  },
  keyAcquirer: {
    id: 'keyAcquirer',
    name: '钥匙收购商',
    npc: '钥匙商人',
    leaveChoice: 3,
    getCostText: () => '出售钥匙',
    getChoices: (e) => [
      { idx: 0, label: '出售 黄钥匙 (+$10)', cost: '1 黄', canAfford: e.items.yellowKey >= 1 },
      { idx: 1, label: '出售 蓝钥匙 (+$40)', cost: '1 蓝', canAfford: e.items.blueKey >= 1 },
      { idx: 2, label: '出售 红钥匙 (+$500)', cost: '1 红', canAfford: e.items.redKey >= 1 },
    ],
  },
  doorShop: {
    id: 'doorShop',
    name: 'B14F 随意门商店',
    npc: '随意门商人',
    leaveChoice: 1,
    getCostText: () => '$150 / 个',
    getChoices: (e) => [
      { idx: 0, label: '随意门 +1', cost: '$150', canAfford: e.money >= 150 },
    ],
  },
};

const QUICK_SHOP_CHECK_FLOORS = new Set([
  'base7', 'base10', 'base13', 'base15', 'base16', 'base17', 'base18', 'base19',
]);

export class MagicTowerEngine {
  constructor(gameData) {
    this.data = gameData;
    this.floorIdx = {};
    gameData.floorIds.forEach((fid, idx) => {
      this.floorIdx[fid] = idx;
    });
    this.dmgCache = new Map();
    this.recordUndo = true;
    this.undoStack = [];
    this.onEvent = null; // optional callback ({ type, text, hpDelta, x, y, floor })
    this.mapVersion = 0;
    this._cowMaps = new Set();
    this._cowDisabled = new Set();
    // Reusable typed buffers for zero-allocation BFS
    this._bfsPrev = new Int16Array(169);
    this._bfsDir = new Uint8Array(169);
    this._bfsQueue = new Uint8Array(169);
    this._bfsVis = new Uint8Array(169);
    this.reset();
  }

  reset() {
    this.maps = {};
    this.disabled = {};
    this.canFlyFromMap = {};
    this.canFlyToMap = {};
    this.canUseQuickShopMap = {};

    for (const fid of this.data.floorIds) {
      const fl = this.data.floors[fid];
      this.maps[fid] = fl.map.map((row) => row.slice());
      this.disabled[fid] = new Set(fl.disabled.map(([x, y]) => `${x},${y}`));
      this.canFlyFromMap[fid] = !!fl.canFlyFrom;
      this.canFlyToMap[fid] = !!fl.canFlyTo;
      this.canUseQuickShopMap[fid] = fl.canUseQuickShop !== false;
    }

    this.main0IntroDone = false;
    this.removedEvents = new Set();

    this.floor = 'main0';
    this.x = 6;
    this.y = 11;
    this.dir = 'up';
    this.visited = new Set(['main0']);

    // Hero stats
    this.lv = 1;
    this.hp = 1000;
    this.atk = 10;
    this.def = 10;
    this.mdef = 0;
    this.agi = 2;
    this.cri = 5;
    this.atkCritical = 0;
    this.defCritical = 30;
    this.atkTimes = 1;
    this.money = 0;
    this.exp = 0;
    this.steps = 0;

    // Items
    this.items = {
      yellowKey: 1,
      blueKey: 1,
      redKey: 1,
      greenKey: 0,
      book: 1,
      fly: 0,
      magicKey: 0,
      pickaxe: 0,
      shoes: 0,
      magic_amulet: 0,
      knife: 0,
      I337: 0,
      keydoor: 0,
      cross: 0,
      proof_brave: 0,
      proof_sage: 0,
      proof_tyrant: 0,
    };

    // Flags
    this.proof = false;
    this.proofType = null; // null | 'sage' | 'brave' | 'tyrant'
    this.proofLv = 0;
    this.poison = false;
    this.weak = false;
    this.weakAtk = 0;
    this.weakDef = 0;
    this.weakAgi = 0;

    this.npcb2times = 0;
    this.npc13Times = 0;
    this.npcb17times = 0;
    this.flag10f = false;
    this.door = 0;
    this.doorB11 = 0;
    this.doorB12 = 0;
    this.doorB18 = 0;
    this.base25VampTalked = false;

    this.shopsVisited = new Set();
    this.shop3fTimes = 0;
    this.shopB5fTimes = 0;
    this.won = false;
    this.ending = null;

    this.activeShop = null;
    this.activeDialog = null;
    this.lastMessage = '欢迎来到新新魔塔 Ver 1.1（极速模式）！按方向键/WASD 或点击格子移动。';
    this.route = ['choices:1'];
    this.undoStack = [];
    this._cowMaps.clear();
    this._cowDisabled.clear();
    this.mapVersion += 1;
  }

  _ensureMutableMap(fid) {
    if (this._cowMaps.has(fid)) {
      this.maps[fid] = this.maps[fid].map((r) => r.slice());
      this._cowMaps.delete(fid);
    }
  }

  _ensureMutableDisabled(fid) {
    if (this._cowDisabled.has(fid)) {
      this.disabled[fid] = new Set(this.disabled[fid]);
      this._cowDisabled.delete(fid);
    }
  }

  snapshot() {
    // Copy-on-Write: share unchanged floor grids & disabled sets (O(57) refs instead of cloning 741 arrays!)
    for (const fid of this.data.floorIds) {
      this._cowMaps.add(fid);
      this._cowDisabled.add(fid);
    }
    return {
      maps: { ...this.maps },
      disabled: { ...this.disabled },
      canFlyFromMap: { ...this.canFlyFromMap },
      canFlyToMap: { ...this.canFlyToMap },
      canUseQuickShopMap: { ...this.canUseQuickShopMap },
      main0IntroDone: this.main0IntroDone,
      removedEvents: Array.from(this.removedEvents),
      floor: this.floor,
      x: this.x,
      y: this.y,
      dir: this.dir,
      visited: Array.from(this.visited),
      lv: this.lv,
      hp: this.hp,
      atk: this.atk,
      def: this.def,
      mdef: this.mdef,
      agi: this.agi,
      cri: this.cri,
      atkCritical: this.atkCritical,
      defCritical: this.defCritical,
      atkTimes: this.atkTimes,
      money: this.money,
      exp: this.exp,
      steps: this.steps,
      items: { ...this.items },
      proof: this.proof,
      proofType: this.proofType,
      proofLv: this.proofLv,
      poison: this.poison,
      weak: this.weak,
      weakAtk: this.weakAtk,
      weakDef: this.weakDef,
      weakAgi: this.weakAgi,
      npcb2times: this.npcb2times,
      npc13Times: this.npc13Times,
      npcb17times: this.npcb17times,
      flag10f: this.flag10f,
      door: this.door,
      doorB11: this.doorB11,
      doorB12: this.doorB12,
      doorB18: this.doorB18,
      base25VampTalked: this.base25VampTalked,
      shopsVisited: Array.from(this.shopsVisited),
      shop3fTimes: this.shop3fTimes,
      shopB5fTimes: this.shopB5fTimes,
      won: this.won,
      ending: this.ending,
      lastMessage: this.lastMessage,
      routeLen: this.route.length,
    };
  }

  restore(snap) {
    this.maps = { ...snap.maps };
    this.disabled = { ...snap.disabled };
    for (const fid of this.data.floorIds) {
      this._cowMaps.add(fid);
      this._cowDisabled.add(fid);
    }
    this.canFlyFromMap = { ...snap.canFlyFromMap };
    this.canFlyToMap = { ...snap.canFlyToMap };
    this.canUseQuickShopMap = { ...snap.canUseQuickShopMap };
    this.main0IntroDone = snap.main0IntroDone;
    this.removedEvents = new Set(snap.removedEvents);
    this.floor = snap.floor;
    this.x = snap.x;
    this.y = snap.y;
    this.dir = snap.dir;
    this.visited = new Set(snap.visited);
    this.lv = snap.lv;
    this.hp = snap.hp;
    this.atk = snap.atk;
    this.def = snap.def;
    this.mdef = snap.mdef;
    this.agi = snap.agi;
    this.cri = snap.cri;
    this.atkCritical = snap.atkCritical;
    this.defCritical = snap.defCritical;
    this.atkTimes = snap.atkTimes;
    this.money = snap.money;
    this.exp = snap.exp;
    this.steps = snap.steps;
    this.items = { ...snap.items };
    this.proof = snap.proof;
    this.proofType = snap.proofType;
    this.proofLv = snap.proofLv;
    this.poison = snap.poison;
    this.weak = snap.weak;
    this.weakAtk = snap.weakAtk;
    this.weakDef = snap.weakDef;
    this.weakAgi = snap.weakAgi;
    this.npcb2times = snap.npcb2times;
    this.npc13Times = snap.npc13Times;
    this.npcb17times = snap.npcb17times;
    this.flag10f = snap.flag10f;
    this.door = snap.door;
    this.doorB11 = snap.doorB11;
    this.doorB12 = snap.doorB12;
    this.doorB18 = snap.doorB18;
    this.base25VampTalked = snap.base25VampTalked;
    this.shopsVisited = new Set(snap.shopsVisited);
    this.shop3fTimes = snap.shop3fTimes;
    this.shopB5fTimes = snap.shopB5fTimes;
    this.won = snap.won;
    this.ending = snap.ending;
    this.activeShop = null;
    this.activeDialog = null;
    this.lastMessage = snap.lastMessage || '';
    this.route = this.route.slice(0, snap.routeLen);
    this.mapVersion += 1;
  }

  pushUndo() {
    if (!this.recordUndo) return;
    this.undoStack.push(this.snapshot());
    if (this.undoStack.length > 150) this.undoStack.shift();
  }

  undo() {
    if (this.undoStack.length === 0) return false;
    const snap = this.undoStack.pop();
    this.restore(snap);
    this._emit('undo', '已撤销上一步操作');
    return true;
  }

  _emit(type, text, extra = {}) {
    if (text) this.lastMessage = text;
    if (this.onEvent) {
      this.onEvent({ type, text, floor: this.floor, x: this.x, y: this.y, ...extra });
    }
  }

  getBlock(fid, x, y) {
    if (x < 0 || x >= 13 || y < 0 || y >= 13) return 17;
    if (this.disabled[fid].has(`${x},${y}`)) return 0;
    return this.maps[fid][y][x];
  }

  getBlockInfo(num) {
    if (num === 0) return { id: 'none', cls: 'terrains', canPass: true, name: '' };
    return this.data.blocks[String(num)] || { id: 'airwall', cls: 'terrains', canPass: false, name: '' };
  }

  setBlock(fid, x, y, num) {
    this._ensureMutableMap(fid);
    this.maps[fid][y][x] = num;
    if (this.disabled[fid].size > 0) {
      this._ensureMutableDisabled(fid);
      this.disabled[fid].delete(`${x},${y}`);
    }
    this.mapVersion += 1;
  }

  removeBlock(fid, x, y) {
    this._ensureMutableMap(fid);
    this.maps[fid][y][x] = 0;
    if (this.disabled[fid].size > 0) {
      this._ensureMutableDisabled(fid);
      this.disabled[fid].delete(`${x},${y}`);
    }
    this.mapVersion += 1;
  }

  showBlock(fid, x, y) {
    if (this.disabled[fid].size > 0) {
      this._ensureMutableDisabled(fid);
      this.disabled[fid].delete(`${x},${y}`);
    }
    this.mapVersion += 1;
  }

  hideBlock(fid, x, y) {
    this._ensureMutableMap(fid);
    this.maps[fid][y][x] = 0;
    if (this.disabled[fid].size > 0) {
      this._ensureMutableDisabled(fid);
      this.disabled[fid].delete(`${x},${y}`);
    }
    this.mapVersion += 1;
  }

  enemyDamage(eid) {
    const enemy = this.data.enemies[eid];
    if (!enemy) return null;
    const pt = this.proof ? this.proofType : '';
    const plv = this.proof ? this.proofLv : 0;
    const am = this.items.magic_amulet ? 1 : 0;
    const key = `${eid}|${this.atk}|${this.def}|${this.agi}|${this.cri}|${this.atkCritical}|${this.defCritical}|${pt}|${plv}|${am}|${this.mdef}`;
    if (this.dmgCache.has(key)) return this.dmgCache.get(key);
    const val = calcDamage(
      enemy,
      this.atk,
      this.def,
      this.agi,
      this.cri,
      this.atkCritical,
      this.defCritical,
      this.proof ? this.proofType : null,
      plv,
      Boolean(this.items.magic_amulet),
      this.mdef
    );
    if (this.dmgCache.size > 40000) this.dmgCache.clear();
    this.dmgCache.set(key, val);
    return val;
  }

  canBattle(eid) {
    const dmg = this.enemyDamage(eid);
    return dmg !== null && dmg < this.hp + this.items.cross * 2000;
  }

  triggerDebuff(action, dtype) {
    if (action === 'get') {
      if (dtype === 'poison' && !this.poison && !this.weak) {
        this.poison = true;
        this._emit('debuff', '中毒了！每走一步扣除 5 体力（同时可免疫衰弱）', {
          debuff: 'poison',
          title: '☠️ 中毒！',
          summary: '-5 HP/步',
          deltas: { poison: 1 },
        });
      } else if (dtype === 'weak' && !this.weak && !this.poison) {
        this.weak = true;
        this.weakAtk = jsRound(this.atk / 2.0);
        this.weakDef = jsRound(this.def / 2.0);
        this.weakAgi = jsRound(this.agi / 2.0);
        this.atk -= this.weakAtk;
        this.def -= this.weakDef;
        this.agi -= this.weakAgi;
        this._emit('debuff', `衰弱了！攻 -${this.weakAtk} / 防 -${this.weakDef} / 敏 -${this.weakAgi}`, {
          debuff: 'weak',
          title: '💫 衰弱！',
          summary: `攻-${this.weakAtk} 防-${this.weakDef} 敏-${this.weakAgi}`,
          deltas: { atk: -this.weakAtk, def: -this.weakDef, agi: -this.weakAgi, weak: 1 },
        });
      }
    } else if (action === 'remove') {
      if (dtype === 'poison' && this.poison) {
        this.poison = false;
        this._emit('cure', '解除了中毒状态！', {
          debuff: 'poison',
          title: '💚 解除中毒',
          summary: '不再扣血',
          deltas: { poison: -1 },
        });
      } else if (dtype === 'weak' && this.weak) {
        const wa = this.weakAtk;
        const wd = this.weakDef;
        const wag = this.weakAgi;
        this.weak = false;
        this.atk += wa;
        this.def += wd;
        this.agi += wag;
        this.weakAtk = 0;
        this.weakDef = 0;
        this.weakAgi = 0;
        this._emit('cure', `解除了衰弱状态！（攻 +${wa} / 防 +${wd} / 敏 +${wag}）`, {
          debuff: 'weak',
          title: '✨ 解除衰弱',
          summary: `攻+${wa} 防+${wd} 敏+${wag}`,
          deltas: { atk: wa, def: wd, agi: wag, weak: -1 },
        });
      }
    }
  }

  _canWalkFree(fid, start, target) {
    if (!start || !target) return false;
    const [sx, sy] = start;
    const [tx, ty] = target;
    const vis = new Set([`${sx},${sy}`]);
    const q = [[sx, sy]];
    while (q.length > 0) {
      const [x, y] = q.shift();
      if (x === tx && y === ty) return true;
      for (const [dx, dy] of Object.values(DIRS)) {
        const nx = x + dx;
        const ny = y + dy;
        const k = `${nx},${ny}`;
        if (nx >= 0 && nx < 13 && ny >= 0 && ny < 13 && !vis.has(k)) {
          const b = this.getBlock(fid, nx, ny);
          let ok = false;
          if (b === 0) ok = true;
          else {
            const info = this.getBlockInfo(b);
            ok = Boolean(info.canPass || info.cls === 'items');
          }
          if (ok) {
            vis.add(k);
            q.push([nx, ny]);
          }
        }
      }
    }
    return false;
  }

  _isSpecialFlyAllowed(fid) {
    if (fid === 'MOTA10') {
      return this._canWalkFree('main10', [1, 1], this.data.floors.main10.upFloor);
    }
    if (fid === 'main10') {
      const fl = this.data.floors.main10;
      return this._canWalkFree('main10', fl.downFloor, fl.upFloor);
    }
    return null;
  }

  canFlyFrom(fid = this.floor) {
    if (!this.items.fly) return false;
    if (this.poison && (fid === 'main10' || fid === 'main20' || fid.startsWith('MOTA'))) {
      return false;
    }
    const sp = this._isSpecialFlyAllowed(fid);
    if (sp !== null) return sp;
    return this.canFlyFromMap[fid];
  }

  canFlyTo(fid) {
    if (!this.visited.has(fid)) return false;
    if (this.poison && fid.startsWith('MOTA')) return false;
    const sp = this._isSpecialFlyAllowed(fid);
    if (sp !== null) return sp;
    return this.canFlyToMap[fid];
  }

  _resolveStairLoc(fid, stair) {
    const fl = this.data.floors[fid];
    if (fl[stair]) return fl[stair];
    const tnum = stair === 'upFloor' ? 87 : 88;
    for (let y = 0; y < 13; y++) {
      for (let x = 0; x < 13; x++) {
        if (this.getBlock(fid, x, y) === tnum) return [x, y];
      }
    }
    throw new Error(`Cannot resolve ${stair} on ${fid}`);
  }

  flyTo(toFid) {
    if (!this.canFlyFrom(this.floor) || !this.canFlyTo(toFid)) {
      this._emit('warn', `当前无法传送至 ${this.data.floors[toFid]?.title || toFid}`);
      return false;
    }
    this.pushUndo();
    const fromFloor = this.floor;
    const fromTitle = this.data.floors[fromFloor]?.title || fromFloor;
    const fl = this.data.floors[toFid];
    let tx, ty;
    if (fl.flyPoint) {
      [tx, ty] = fl.flyPoint;
    } else {
      const fi = this.floorIdx[this.floor];
      const ti = this.floorIdx[toFid];
      let stair = fi <= ti ? 'downFloor' : 'upFloor';
      if (fi === ti && fl.underGround) stair = 'upFloor';
      [tx, ty] = this._resolveStairLoc(toFid, stair);
    }
    this.floor = toFid;
    this.x = tx;
    this.y = ty;
    this.visited.add(toFid);
    this.activeShop = null;
    this.activeDialog = null;
    this.mapVersion += 1;
    this.route.push(`fly:${toFid}`);
    this._emit('fly', `使用【黄金色羽根】传送：${fromTitle} → ${fl.title}`, {
      cause: 'fly',
      fromFloor,
      toFloor: toFid,
      fromTitle,
      toTitle: fl.title,
    });
    return true;
  }

  canUseQuickShop() {
    if (!this.canUseQuickShopMap[this.floor]) return false;
    if (!this.canFlyFrom(this.floor)) return false;
    if (this.poison) return false;
    if (!this.items.fly) return false;
    if (!QUICK_SHOP_CHECK_FLOORS.has(this.floor)) return true;

    const curB = this.getBlock(this.floor, this.x, this.y);
    if (curB !== 0 && curB !== 87 && curB !== 88) return false;

    const targets = new Set();
    for (const st of ['upFloor', 'downFloor']) {
      try {
        const [sx, sy] = this._resolveStairLoc(this.floor, st);
        for (const [dx, dy] of Object.values(DIRS)) {
          const nx = sx + dx;
          const ny = sy + dy;
          if (nx >= 0 && nx < 13 && ny >= 0 && ny < 13 && this.getBlock(this.floor, nx, ny) === 0) {
            targets.add(`${nx},${ny}`);
          }
        }
      } catch {
        // stair may not exist on floor
      }
    }
    const vis = new Set([`${this.x},${this.y}`]);
    const q = [[this.x, this.y]];
    while (q.length > 0) {
      const [x, y] = q.shift();
      if (targets.has(`${x},${y}`)) return true;
      for (const [dx, dy] of Object.values(DIRS)) {
        const nx = x + dx;
        const ny = y + dy;
        const k = `${nx},${ny}`;
        if (nx >= 0 && nx < 13 && ny >= 0 && ny < 13 && !vis.has(k) && this.getBlock(this.floor, nx, ny) === 0) {
          vis.add(k);
          q.push([nx, ny]);
        }
      }
    }
    return false;
  }

  openQuickShop(shopId) {
    if (!this.shopsVisited.has(shopId)) {
      this._emit('warn', '尚未访问过该商店');
      return false;
    }
    if (!this.canUseQuickShop()) {
      this._emit('warn', '当前位置无法使用快捷商店（需无毒且拥有羽根且可达楼梯）');
      return false;
    }
    this.activeShop = shopId;
    this.route.push(`shop:${shopId}`);
    this._emit('shop_open', `开启快捷商店：${SHOP_META[shopId].name}`, {
      shopId,
      shopName: SHOP_META[shopId].name,
    });
    return true;
  }

  chooseShopOption(ch) {
    const sid = this.activeShop;
    if (!sid) return false;
    const meta = SHOP_META[sid];
    const leave = meta.leaveChoice;
    if (ch === leave) {
      this.activeShop = null;
      this.route.push(`choices:${ch}`);
      this._emit('shop_close', `离开 ${meta.name}`, { shopId: sid, shopName: meta.name });
      return true;
    }
    this.pushUndo();
    let msg = '';
    let label = '';
    let costText = '';
    let gainText = '';
    const deltas = {};
    if (sid === 'moneyShop3F') {
      const cost = 20 + this.shop3fTimes;
      if (this.money < cost) { this.undoStack.pop(); this._emit('warn', '金币不足'); return false; }
      this.money -= cost;
      this.shop3fTimes += 1;
      deltas.money = -cost;
      costText = `-$${cost} 金币`;
      if (ch === 0) { this.hp += 500; deltas.hp = 500; label = '体力 +500'; gainText = '+500 HP'; msg = `3F商店：体力 +500 (-$${cost})`; }
      else if (ch === 1) { this.atk += 3; deltas.atk = 3; label = '攻击 +3'; gainText = '+3 攻击'; msg = `3F商店：攻击 +3 (-$${cost})`; }
      else if (ch === 2) { this.def += 3; deltas.def = 3; label = '防御 +3'; gainText = '+3 防御'; msg = `3F商店：防御 +3 (-$${cost})`; }
    } else if (sid === 'moneyShopB5F') {
      const cost = 50 + 2 * this.shopB5fTimes;
      if (this.money < cost) { this.undoStack.pop(); this._emit('warn', '金币不足'); return false; }
      this.money -= cost;
      this.shopB5fTimes += 1;
      deltas.money = -cost;
      costText = `-$${cost} 金币`;
      if (ch === 0) { this.hp += 800; deltas.hp = 800; label = '体力 +800'; gainText = '+800 HP'; msg = `B5F商店：体力 +800 (-$${cost})`; }
      else if (ch === 1) { this.atk += 6; deltas.atk = 6; label = '攻击 +6'; gainText = '+6 攻击'; msg = `B5F商店：攻击 +6 (-$${cost})`; }
      else if (ch === 2) { this.def += 6; deltas.def = 6; label = '防御 +6'; gainText = '+6 防御'; msg = `B5F商店：防御 +6 (-$${cost})`; }
    } else if (sid === 'expShop7F') {
      if (ch === 0) {
        if (this.exp < 70) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 70; this.lv += 1; this.hp += 250; this.atk += 3; this.def += 3;
        deltas.exp = -70; deltas.lv = 1; deltas.hp = 250; deltas.atk = 3; deltas.def = 3;
        label = '升级 +1'; costText = '-70 EXP'; gainText = '+1 LV · +250 HP · +3 攻 · +3 防';
        msg = '7F经验店：等级 +1 (+250血/+3攻/+3防, -70 EXP)';
      } else if (ch === 1) {
        if (this.exp < 20) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 20; this.atk += 1;
        deltas.exp = -20; deltas.atk = 1;
        label = '攻击 +1'; costText = '-20 EXP'; gainText = '+1 攻击';
        msg = '7F经验店：攻击 +1 (-20 EXP)';
      } else if (ch === 2) {
        if (this.exp < 20) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 20; this.def += 2;
        deltas.exp = -20; deltas.def = 2;
        label = '防御 +2'; costText = '-20 EXP'; gainText = '+2 防御';
        msg = '7F经验店：防御 +2 (-20 EXP)';
      }
    } else if (sid === 'expShopB7F') {
      if (ch === 0) {
        if (this.exp < 190) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 190; this.lv += 3; this.hp += 600; this.atk += 10; this.def += 10;
        deltas.exp = -190; deltas.lv = 3; deltas.hp = 600; deltas.atk = 10; deltas.def = 10;
        label = '升级 +3'; costText = '-190 EXP'; gainText = '+3 LV · +600 HP · +10 攻 · +10 防';
        msg = 'B7F经验店：等级 +3 (+600血/+10攻/+10防, -190 EXP)';
      } else if (ch === 1) {
        if (this.exp < 50) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 50; this.atk += 3;
        deltas.exp = -50; deltas.atk = 3;
        label = '攻击 +3'; costText = '-50 EXP'; gainText = '+3 攻击';
        msg = 'B7F经验店：攻击 +3 (-50 EXP)';
      } else if (ch === 2) {
        if (this.exp < 50) { this.undoStack.pop(); this._emit('warn', '经验不足'); return false; }
        this.exp -= 50; this.def += 5;
        deltas.exp = -50; deltas.def = 5;
        label = '防御 +5'; costText = '-50 EXP'; gainText = '+5 防御';
        msg = 'B7F经验店：防御 +5 (-50 EXP)';
      }
    } else if (sid === 'keyShop') {
      if (ch === 0) {
        if (this.money < 20) { this.undoStack.pop(); this._emit('warn', '金币不足'); return false; }
        this.money -= 20; this.items.yellowKey += 1;
        deltas.money = -20; deltas.yellowKey = 1;
        label = '买黄钥匙'; costText = '-$20 金币'; gainText = '+1 黄钥匙';
        msg = '盗贼钥匙店：购买黄钥匙 +1 (-$20)';
      } else if (ch === 1) {
        if (this.money < 80) { this.undoStack.pop(); this._emit('warn', '金币不足'); return false; }
        this.money -= 80; this.items.blueKey += 1;
        deltas.money = -80; deltas.blueKey = 1;
        label = '买蓝钥匙'; costText = '-$80 金币'; gainText = '+1 蓝钥匙';
        msg = '盗贼钥匙店：购买蓝钥匙 +1 (-$80)';
      }
    } else if (sid === 'keyAcquirer') {
      if (ch === 0) {
        if (this.items.yellowKey < 1) { this.undoStack.pop(); this._emit('warn', '没有黄钥匙'); return false; }
        this.items.yellowKey -= 1; this.money += 10;
        deltas.yellowKey = -1; deltas.money = 10;
        label = '卖黄钥匙'; costText = '-1 黄钥匙'; gainText = '+$10 金币';
        msg = '钥匙收购商：出售黄钥匙 (+$10)';
      } else if (ch === 1) {
        if (this.items.blueKey < 1) { this.undoStack.pop(); this._emit('warn', '没有蓝钥匙'); return false; }
        this.items.blueKey -= 1; this.money += 40;
        deltas.blueKey = -1; deltas.money = 40;
        label = '卖蓝钥匙'; costText = '-1 蓝钥匙'; gainText = '+$40 金币';
        msg = '钥匙收购商：出售蓝钥匙 (+$40)';
      } else if (ch === 2) {
        if (this.items.redKey < 1) { this.undoStack.pop(); this._emit('warn', '没有红钥匙'); return false; }
        this.items.redKey -= 1; this.money += 500;
        deltas.redKey = -1; deltas.money = 500;
        label = '卖红钥匙'; costText = '-1 红钥匙'; gainText = '+$500 金币';
        msg = '钥匙收购商：出售红钥匙 (+$500)';
      }
    } else if (sid === 'doorShop') {
      if (ch === 0) {
        if (this.money < 150) { this.undoStack.pop(); this._emit('warn', '金币不足'); return false; }
        this.money -= 150; this.items.keydoor += 1;
        deltas.money = -150; deltas.keydoor = 1;
        label = '买随意门'; costText = '-$150 金币'; gainText = '+1 随意门';
        msg = 'B14F随意门商店：购买随意门 +1 (-$150)';
      }
    }
    this.route.push(`choices:${ch}`);
    this._emit('shop', msg, {
      shopId: sid,
      shopName: meta.name,
      npcName: meta.npc,
      choiceIdx: ch,
      label,
      costText,
      gainText,
      deltas,
    });
    return true;
  }

  chooseDialogOption(ch) {
    if (!this.activeDialog) return false;
    const dlg = this.activeDialog;
    this.activeDialog = null;
    this.route.push(`choices:${ch}`);
    if (dlg.onChoice) dlg.onChoice(ch);
    return true;
  }

  turn(direction) {
    if (!DIRS[direction]) return false;
    if (this.dir === direction) return true;
    this.dir = direction;
    this.route.push(`turn:${direction}`);
    return true;
  }

  useKeydoor(direction = this.dir) {
    if (this.items.keydoor <= 0) {
      this._emit('warn', '没有随意门！');
      return false;
    }
    this.pushUndo();
    if (direction !== this.dir) {
      this.dir = direction;
      this.route.push(`turn:${direction}`);
    }
    const [dx, dy] = DIRS[this.dir];
    const nx = this.x + dx;
    const ny = this.y + dy;
    const b = this.getBlock(this.floor, nx, ny);
    const bid = this.getBlockInfo(b).id;
    if (bid !== 'walldoor' && bid !== 'walldoor3' && bid !== 'lavaNet') {
      this.undoStack.pop();
      this._emit('warn', '随意门只能对着脆弱暗墙或血网使用！');
      return false;
    }
    this.items.keydoor -= 1;
    this.setBlock(this.floor, nx, ny, 16); // yellowDoor
    this.route.push('key:49');
    this._emit('tool', `使用随意门 → (${nx},${ny}) 变为黄门！（剩余 ${this.items.keydoor}）`, {
      tool: 'keydoor',
      title: '使用【随意门】',
      summary: `→ 黄门 (-1 随意门)`,
      deltas: { keydoor: -1 },
      x: nx,
      y: ny,
    });
    return true;
  }

  useKnife(direction = this.dir) {
    if (this.floor === 'MOTA8') {
      this._emit('warn', '魔塔 8F 无法使用神剑之证');
      return false;
    }
    this.pushUndo();
    if (direction !== this.dir) {
      this.dir = direction;
      this.route.push(`turn:${direction}`);
    }
    const [dx, dy] = DIRS[this.dir];
    const nx = this.x + dx;
    const ny = this.y + dy;
    const b = this.getBlock(this.floor, nx, ny);
    const info = this.getBlockInfo(b);
    const bid = info.id;
    const targetName = bid === 'princess' ? '公主' : (this.data.enemies[bid]?.name || bid);
    if (bid !== 'princess') {
      if (info.cls !== 'enemys') {
        this.undoStack.pop();
        this._emit('warn', '神剑之证只能对面前怪物使用！');
        return false;
      }
      if (this.data.enemies[bid]?.notBomb) {
        this.undoStack.pop();
        this._emit('warn', `神剑之证对【${this.data.enemies[bid].name}】无效！`);
        return false;
      }
    }
    const beforeKnife = this.items.knife;
    const beforeI337 = this.items.I337;
    if (this.items.knife > 0) {
      if (this.floor !== 'base25') {
        this.items.knife -= 1;
        if (this.items.knife === 0) {
          this.items.I337 += 1;
        }
      }
    } else if (this.items.I337 > 0 && this.floor === 'base25') {
      // Reusable on base25!
    } else {
      this.undoStack.pop();
      this._emit('warn', '没有可用的神剑之证！');
      return false;
    }
    this.setBlock(this.floor, nx, ny, 201); // greenSlime
    this.route.push('key:50');
    const knifeDiff = this.items.knife - beforeKnife;
    const deltas = {};
    if (knifeDiff) deltas.knife = knifeDiff;
    if (this.items.I337 !== beforeI337) deltas.I337 = this.items.I337 - beforeI337;
    this._emit('tool', `使用神剑之证：【${targetName}】→ 绿色史莱姆！（${knifeDiff ? `剩 ${this.items.knife}` : 'B25F 不消耗'}）`, {
      tool: 'knife',
      title: '使用【神剑之证】',
      summary: `${targetName} → 绿史莱姆${knifeDiff ? ' (-1)' : ' (不消耗)'}`,
      deltas,
      x: nx,
      y: ny,
    });
    return true;
  }

  step(direction, ignoreStairs = false) {
    if (this.won || this.activeShop || this.activeDialog) return false;
    const d = DIRS[direction];
    if (!d) return false;
    const nx = this.x + d[0];
    const ny = this.y + d[1];
    if (nx < 0 || nx >= 13 || ny < 0 || ny >= 13) return false;

    this.dir = direction;
    const fid = this.floor;
    const b = this.getBlock(fid, nx, ny);
    const info = this.getBlockInfo(b);
    const cls = info.cls;
    const bid = info.id;

    // Special case: base18 (6,2) specialDoor
    if (fid === 'base18' && nx === 6 && ny === 2 && b === 67) {
      if (this.doorB18 === 4) {
        this.pushUndo();
        this.route.push(direction);
        this.removeBlock(fid, 6, 2);
        this._emit('door', '四个角落守卫已全灭，B18F 机关门开启！', {
          doorId: 'specialDoor',
          doorName: '机关门',
          keyCostText: '机关解除',
          deltas: {},
          x: 6,
          y: 2,
        });
        return true;
      }
      this._emit('warn', `请先击败本层四个角落的怪物（当前 ${this.doorB18}/4）`);
      return false;
    }

    // Special case: main20 (6,2) trigger badPrincess
    if (fid === 'main20' && nx === 6 && ny === 2 && !this.removedEvents.has('main20:6,2')) {
      this.pushUndo();
      if (!this._moveToTile(nx, ny, direction)) { this.undoStack.pop(); return false; }
      this.removedEvents.add('main20:6,2');
      this.setBlock('main20', 6, 4, 2);
      this.setBlock('main20', 6, 1, 251); // badPrincess
      this._emit('event', '20F 公主竟然是假公主！后路被封锁了！', { x: 6, y: 1 });
      return true;
    }

    // Special case: main0 (6,10) intro monologue
    if (fid === 'main0' && nx === 6 && ny === 10 && !this.main0IntroDone) {
      this.pushUndo();
      if (!this._moveToTile(nx, ny, direction)) { this.undoStack.pop(); return false; }
      this.main0IntroDone = true;
      return true;
    }

    const noPass = b !== 0 && !info.canPass;
    if (noPass) {
      if (bid === 'yellowDoor' || bid === 'blueDoor' || bid === 'redDoor' || bid === 'greenDoor' || bid === 'steelDoor') {
        return this._openDoor(fid, nx, ny, bid, direction);
      }
      if (cls === 'enemys') {
        return this._battle(fid, nx, ny, bid, direction);
      }
      if (cls === 'items') {
        this.pushUndo();
        this.route.push(direction);
        this._pickupItem(fid, nx, ny, bid);
        return true;
      }
      if (cls === 'npcs') {
        return this._interactNpc(fid, nx, ny, bid, direction);
      }
      return false;
    }

    // Passable tile
    this.pushUndo();
    if (!this._moveToTile(nx, ny, direction)) {
      this.undoStack.pop();
      return false;
    }

    if (cls === 'items') {
      this._pickupItem(fid, nx, ny, bid);
      return true;
    }

    if (bid === 'lavaNet') {
      if (this.items.shoes) {
        this.removeBlock(fid, nx, ny);
        this._emit('tool', '冰之护符消除了血网！', {
          tool: 'shoes',
          title: '冰之护符破血网',
          summary: '❄️ 消除血网 (0伤)',
          deltas: {},
          x: nx,
          y: ny,
        });
      } else {
        const ld = this.data.values.lavaDamage;
        if (this.hp <= ld) {
          this.undo();
          this._emit('warn', '体力不足，无法硬踩血网！');
          return false;
        }
        this.hp -= ld;
        this._emit('damage', `踏过血网 -${ld} HP`, {
          cause: 'lavaNet',
          title: '🔥 血网灼伤',
          hpDelta: -ld,
          deltas: { hp: -ld },
          x: nx,
          y: ny,
        });
      }
      return true;
    }

    if (bid === 'flower') {
      if (fid === 'main17' && nx === 3 && ny === 1 && this.items.magicKey) {
        this._changeFloor('MOTA1', 6, 11, 'portal');
      } else if (fid === 'base9' && nx === 5 && ny === 1) {
        this._changeFloor('MOTA6', 6, 11, 'portal');
      } else if (fid === 'base17' && nx === 11 && ny === 11) {
        this._changeFloor('MOTA7', 6, 11, 'portal');
      } else if (fid === 'base22' && nx === 11 && ny === 1) {
        this._changeFloor('MOTA9', 6, 11, 'portal');
      } else if (fid === 'main10' && nx === 1 && ny === 1 && this.flag10f) {
        this._changeFloor('MOTA10', 6, 11, 'portal');
      } else if (fid === 'base25' && nx === 6 && ny === 11) {
        this._changeFloor('MOTA8', 6, 11, 'portal');
      }
      return true;
    }

    if (bid === 'upFloor' || bid === 'downFloor' || bid === 'downPortal') {
      if (ignoreStairs) {
        if (this.poison) {
          this.undo();
          this._emit('warn', '中毒状态下无法忽略楼梯');
          return false;
        }
        this.route.push('no');
        return true;
      }
      const cause = bid === 'upFloor' ? 'stair_up' : bid === 'downPortal' ? 'portal' : 'stair_down';
      if (fid === 'main0' && nx === 2 && ny === 2 && b === 88) {
        this._changeFloor('base1', 2, 2, 'stair_down');
        return true;
      }
      const cf = this.data.floors[fid].changeFloor[`${nx},${ny}`];
      if (cf && cf.floorId) {
        let tf = cf.floorId;
        if (tf === ':before') tf = this.data.floorIds[this.floorIdx[fid] - 1];
        else if (tf === ':next') tf = this.data.floorIds[this.floorIdx[fid] + 1];
        let tx, ty;
        if (cf.loc) [tx, ty] = cf.loc;
        else if (cf.stair) [tx, ty] = this._resolveStairLoc(tf, cf.stair);
        else { tx = nx; ty = ny; }
        this._changeFloor(tf, tx, ty, cause);
      }
      return true;
    }

    return true;
  }

  _moveToTile(nx, ny, direction) {
    if (this.poison && this.hp <= this.data.values.poisonDamage) {
      this._emit('warn', '中毒体力耗尽！请先解毒或回血。');
      return false;
    }
    this.x = nx;
    this.y = ny;
    this.steps += 1;
    this.route.push(direction);
    if (this.poison) {
      const pd = this.data.values.poisonDamage;
      this.hp -= pd;
      this._emit('poison_tick', `中毒扣血 -${pd} HP`, {
        hpDelta: -pd,
        deltas: { hp: -pd },
        x: nx,
        y: ny,
      });
    }
    return true;
  }

  _changeFloor(tf, tx, ty, cause = 'stair_up') {
    const fromFloor = this.floor;
    const fromTitle = this.data.floors[fromFloor]?.title || fromFloor;
    const toTitle = this.data.floors[tf]?.title || tf;
    this.floor = tf;
    this.x = tx;
    this.y = ty;
    this.visited.add(tf);
    this.mapVersion += 1;
    const verb = cause === 'portal' ? '传送' : cause === 'stair_down' ? '下楼' : '上楼';
    this._emit('floor', `${verb}：${fromTitle} → ${toTitle}`, {
      cause,
      fromFloor,
      toFloor: tf,
      fromTitle,
      toTitle,
    });
  }

  _openDoor(fid, x, y, bid, direction) {
    const keyMap = {
      yellowDoor: 'yellowKey',
      blueDoor: 'blueKey',
      redDoor: 'redKey',
      greenDoor: 'greenKey',
    };
    const doorNames = {
      yellowDoor: '黄门',
      blueDoor: '蓝门',
      redDoor: '红门',
      greenDoor: '花门',
      steelDoor: '铁门',
      specialDoor: '机关门',
    };
    const keyLabels = {
      yellowKey: '黄钥匙',
      blueKey: '蓝钥匙',
      redKey: '红钥匙',
      greenKey: '花钥匙',
    };
    const k = keyMap[bid];
    if (k && this.items[k] < 1) {
      const kname = this.data.items[k]?.name || k;
      this._emit('warn', `缺少【${kname}】！`);
      return false;
    }
    this.pushUndo();
    this.route.push(direction);
    if (k) this.items[k] -= 1;
    this.removeBlock(fid, x, y);

    if (fid === 'main17' && x === 3 && y === 1) this.setBlock(fid, 3, 1, 168);
    else if (fid === 'main10' && x === 1 && y === 1) this.setBlock(fid, 1, 1, 168);
    else if (fid === 'base9' && x === 5 && y === 1) this.setBlock(fid, 5, 1, 168);
    else if (fid === 'base22' && x === 11 && y === 1) this.setBlock(fid, 11, 1, 168);
    else if (fid === 'base25' && x === 6 && y === 11) this.setBlock(fid, 6, 11, 168);
    else if (fid === 'base25' && x === 6 && y === 6) {
      this.base25VampTalked = true;
      this._emit('event', '魔王·格勒第：看来你的运气挺不错，一决雌雄吧！', { x, y });
      return true;
    }
    const doorName = doorNames[bid] || '门';
    const keyCostText = k ? `-1 ${keyLabels[k]}` : '免费开启';
    const deltas = k ? { [k]: -1 } : {};
    this._emit('door', `开启【${doorName}】(${keyCostText})`, {
      doorId: bid,
      doorName,
      keyId: k || null,
      keyCostText,
      deltas,
      x,
      y,
    });
    return true;
  }

  _battle(fid, x, y, eid, direction) {
    const dmg = this.enemyDamage(eid);
    const e = this.data.enemies[eid];
    if (dmg === null || dmg >= this.hp + this.items.cross * 2000) {
      this._emit('warn', `无法战胜【${e.name}】(${dmg === null ? '破防不足' : `预计受伤 ${dmg.toLocaleString()}`})`);
      return false;
    }
    this.pushUndo();
    this.route.push(direction);
    this.hp -= dmg;
    const sp = e.special;
    if (hasSpecial(sp, 12)) this.triggerDebuff('get', 'poison');
    if (hasSpecial(sp, 13)) this.triggerDebuff('get', 'weak');

    this.removeBlock(fid, x, y);
    this.money += e.money || 0;
    this.exp += e.exp || 0;

    if (hasSpecial(sp, 34) && e.value) {
      this.setBlock(fid, x, y, e.value);
    }

    // afterBattle events
    if (fid === 'main12' && ((x === 10 || x === 11) && (y === 8 || y === 9))) {
      this.door += 1;
      if (this.door === 4) this.removeBlock('main12', 9, 8);
    } else if (fid === 'main20' && x === 6 && y === 1) {
      this.removeBlock('main20', 6, 4);
      this.setBlock('main20', 6, 1, 47); // pickaxe
      for (const [lx, ly] of [[1, 1], [11, 1]]) this.setBlock('main20', lx, ly, 21);
      for (const [lx, ly] of [[1, 2], [11, 2]]) this.setBlock('main20', lx, ly, 22);
      for (const lx of [2, 3, 4, 8, 9, 10]) this.setBlock('main20', lx, 1, 31);
      for (const lx of [8, 9, 10]) this.setBlock('main20', lx, 2, 27);
      for (const lx of [2, 3, 4]) this.setBlock('main20', lx, 2, 28);
      this.showBlock('main20', 1, 5);
      this.showBlock('main20', 11, 5);
    } else if (fid === 'MOTA5' && x === 6 && y === 10) {
      this.canFlyToMap.MOTA5 = true;
      this.canFlyFromMap.MOTA5 = true;
      this.canUseQuickShopMap.MOTA5 = true;
    } else if (fid === 'base11' && y === 5 && (x === 11 || x === 9)) {
      this.doorB11 += 1;
      if (this.doorB11 === 2) this.removeBlock('base11', 10, 4);
    } else if (fid === 'base12' && y === 4 && (x === 7 || x === 9)) {
      this.doorB12 += 1;
      if (this.doorB12 === 2) this.removeBlock('base12', 8, 3);
    } else if (fid === 'base18' && ((x === 1 || x === 11) && (y === 1 || y === 11))) {
      this.doorB18 += 1;
    } else if (fid === 'base25' && x === 6 && y === 10) {
      this.showBlock('base25', 6, 1);
    }

    const hpDelta = -dmg;
    const sign = hpDelta >= 0 ? `+${hpDelta.toLocaleString()}` : hpDelta.toLocaleString();
    const moneyGain = e.money || 0;
    const expGain = e.exp || 0;
    const deltas = {};
    if (hpDelta) deltas.hp = hpDelta;
    if (moneyGain) deltas.money = moneyGain;
    if (expGain) deltas.exp = expGain;
    this._emit('battle', `击败【${e.name}】HP ${sign} · +$${moneyGain} / +${expGain} EXP`, {
      hpDelta,
      enemyId: eid,
      enemyName: e.name,
      moneyGain,
      expGain,
      deltas,
      x,
      y,
    });
    return true;
  }

  _pickupItem(fid, x, y, bid) {
    const V = this.data.values;
    const before = {
      hp: this.hp, lv: this.lv, atk: this.atk, ac: this.atkCritical,
      def: this.def, dc: this.defCritical, agi: this.agi, money: this.money,
      yellowKey: this.items.yellowKey, blueKey: this.items.blueKey,
      redKey: this.items.redKey, greenKey: this.items.greenKey,
      keydoor: this.items.keydoor, knife: this.items.knife,
    };
    this.removeBlock(fid, x, y);

    if ([
      'yellowKey', 'blueKey', 'redKey', 'greenKey', 'pickaxe', 'shoes',
      'magic_amulet', 'fly', 'magicKey', 'keydoor', 'knife',
      'proof_sage', 'proof_brave', 'proof_tyrant',
    ].includes(bid)) {
      this.items[bid] += 1;
    } else if (bid === 'bigKey') {
      this.items.yellowKey += 1;
      this.items.blueKey += 1;
      this.items.redKey += 1;
    } else if (bid === 'redGem') {
      this.atk += V.redGem;
    } else if (bid === 'blueGem') {
      this.def += V.blueGem;
    } else if (bid === 'greenGem') {
      this.agi += V.greenGem;
    } else if (bid === 'redPotion') {
      this.hp += V.redPotion;
    } else if (bid === 'bluePotion') {
      this.hp += V.bluePotion;
    } else if (bid === 'greenPotion') {
      this.hp += V.greenPotion;
    } else if (bid === 'superPotion') {
      this.hp *= 2;
    } else if (bid === 'moneyPocket') {
      this.money += V.moneyPocket;
    } else if (bid === 'Lvupfly') {
      this.lv += 1;
      this.hp += 400;
      this.atk += 5;
      this.def += 5;
    } else if (bid === 'poisonWine') {
      this.triggerDebuff('remove', 'poison');
    } else if (bid === 'weakWine') {
      this.triggerDebuff('remove', 'weak');
    } else if (bid.startsWith('sword')) {
      const idx = parseInt(bid.slice(5), 10);
      this.atk += V[bid];
      this.atkCritical += idx * 10;
    } else if (bid.startsWith('shield')) {
      this.def += V[bid];
      this.defCritical -= 5;
    }

    // afterGetItem events
    if (fid === 'base10' && x === 6 && y === 3) {
      this.items.knife += 4; // total 5
    } else if (fid === 'base17' && x === 11 && y === 11) {
      this.setBlock('base17', 11, 11, 168);
    } else if (fid === 'MOTA5' && y === 1 && (x === 1 || x === 6 || x === 11)) {
      this.canFlyToMap.MOTA5 = false;
      this.canFlyFromMap.MOTA5 = false;
      this.canUseQuickShopMap.MOTA5 = false;
      if (x === 1) {
        for (const [bx, by] of [[6, 6], [6, 2], [7, 7], [11, 2]]) this.setBlock('MOTA5', bx, by, 3);
      } else if (x === 11) {
        for (const [bx, by] of [[6, 6], [6, 2], [1, 2], [5, 7]]) this.setBlock('MOTA5', bx, by, 3);
      } else if (x === 6) {
        for (const [bx, by] of [[1, 2], [5, 7], [11, 2], [7, 7]]) this.setBlock('MOTA5', bx, by, 3);
      }
      this.showBlock('MOTA5', 6, 10);
    }

    const iname = this.data.items[bid]?.name || bid;
    const deltas = {};
    const hpDelta = this.hp - before.hp;
    if (hpDelta) deltas.hp = hpDelta;
    if (this.lv !== before.lv) deltas.lv = this.lv - before.lv;
    if (this.atk !== before.atk) deltas.atk = this.atk - before.atk;
    if (this.atkCritical !== before.ac) deltas.ac = this.atkCritical - before.ac;
    if (this.def !== before.def) deltas.def = this.def - before.def;
    if (this.defCritical !== before.dc) deltas.dc = this.defCritical - before.dc;
    if (this.agi !== before.agi) deltas.agi = this.agi - before.agi;
    if (this.money !== before.money) deltas.money = this.money - before.money;
    if (this.items.yellowKey !== before.yellowKey) deltas.yellowKey = this.items.yellowKey - before.yellowKey;
    if (this.items.blueKey !== before.blueKey) deltas.blueKey = this.items.blueKey - before.blueKey;
    if (this.items.redKey !== before.redKey) deltas.redKey = this.items.redKey - before.redKey;
    if (this.items.greenKey !== before.greenKey) deltas.greenKey = this.items.greenKey - before.greenKey;
    if (this.items.keydoor !== before.keydoor) deltas.keydoor = this.items.keydoor - before.keydoor;
    if (this.items.knife !== before.knife) deltas.knife = this.items.knife - before.knife;

    const parts = [];
    if (deltas.lv) parts.push(`+${deltas.lv} LV`);
    if (deltas.hp) parts.push(bid === 'superPotion' ? `HP ×2 (+${hpDelta.toLocaleString()})` : `+${hpDelta.toLocaleString()} HP`);
    if (deltas.atk) parts.push(`+${deltas.atk} 攻击${deltas.ac ? ` (+${deltas.ac}临界)` : ''}`);
    if (deltas.def) parts.push(`+${deltas.def} 防御${deltas.dc ? ` (${deltas.dc}临界)` : ''}`);
    if (deltas.agi) parts.push(`+${deltas.agi} 敏捷`);
    if (deltas.money) parts.push(`+$${deltas.money} 金币`);
    if (bid === 'bigKey') parts.push('黄/蓝/红钥匙 各+1');
    else {
      if (deltas.yellowKey) parts.push(`+${deltas.yellowKey} 黄钥匙`);
      if (deltas.blueKey) parts.push(`+${deltas.blueKey} 蓝钥匙`);
      if (deltas.redKey) parts.push(`+${deltas.redKey} 红钥匙`);
      if (deltas.greenKey) parts.push(`+${deltas.greenKey} 花钥匙`);
    }
    if (deltas.keydoor) parts.push(`+${deltas.keydoor} 随意门`);
    if (deltas.knife) parts.push(`+${deltas.knife} 神剑之证`);
    if (bid === 'poisonWine') parts.push('解毒');
    if (bid === 'weakWine') parts.push('解衰弱');
    if (bid === 'shoes') parts.push('免疫血网');
    if (bid === 'pickaxe') parts.push('交盗贼开地下室');
    if (bid === 'magic_amulet') parts.push('削弱法师防御');
    if (bid === 'proof_sage' || bid === 'proof_brave' || bid === 'proof_tyrant') parts.push('待 14F 鉴定');
    const summary = parts.join(' · ');

    this._emit('item', `获得【${iname}】${summary ? ` (${summary})` : ''}`, {
      hpDelta,
      itemId: bid,
      itemName: iname,
      summary,
      deltas,
      x,
      y,
    });
  }

  _interactNpc(fid, x, y, bid, direction) {
    // N354 (+3 AGI)
    if (bid === 'N354') {
      this.pushUndo();
      this.route.push(direction);
      this.agi += 3;
      this.removeBlock(fid, x, y);
      this._emit('item', `获得【加速之翼】敏捷 +3 → ${this.agi}`, {
        itemId: 'agi_fly',
        itemName: '加速之翼',
        summary: '+3 敏捷',
        deltas: { agi: 3 },
        x,
        y,
      });
      return true;
    }

    // Direct shop NPCs
    const openNpcShop = (shopId) => {
      this.route.push(direction);
      this.shopsVisited.add(shopId);
      this.activeShop = shopId;
      this._emit('shop_open', `进入 ${SHOP_META[shopId].name}`, {
        shopId,
        shopName: SHOP_META[shopId].name,
        x,
        y,
      });
      return true;
    };

    if (fid === 'main0' && x === 3 && y === 2) return openNpcShop('keyShop');
    if (fid === 'main3' && x === 4 && y === 8) return openNpcShop('moneyShop3F');
    if (fid === 'main7' && x === 3 && y === 10) return openNpcShop('expShop7F');
    if (fid === 'base5' && x === 10 && y === 8) return openNpcShop('moneyShopB5F');
    if (fid === 'base7' && x === 3 && y === 4) return openNpcShop('expShopB7F');
    if (fid === 'base14' && x === 7 && y === 11) return openNpcShop('doorShop');

    if (fid === 'main2' && x === 6 && y === 2) {
      if (this.items.pickaxe > 0) {
        this.pushUndo();
        this.route.push(direction);
        this.items.pickaxe = 0;
        this.hideBlock('main2', 6, 2);
        this.setBlock('main0', 2, 2, 88);
        this.showBlock('main0', 3, 2);
        this._emit('event', '盗贼接过锄头，打通了 main0 (2,2) 通往地下 1F 的暗道！', { x, y });
        return true;
      }
      return openNpcShop('keyShop');
    }

    if (fid === 'main15' && x === 9 && y === 1) {
      if (this.proofType === 'sage' && this.proofLv === 2 && this.lv >= 35) {
        this.pushUndo();
        this.route.push(direction);
        this.proofLv = 3;
        this._emit('event', '恭喜！【贤者之证】升级为 Lv3（最高级）！', { x, y });
        return true;
      }
      return openNpcShop('keyAcquirer');
    }

    // Choice-based NPCs
    if (fid === 'main4' && x === 7 && y === 4) {
      this.route.push(direction);
      this.activeDialog = {
        title: '4F 商人',
        text: '$15 就可以恢复 200 体力，需要吗？',
        choices: [
          { idx: 0, label: '要！（-$15 → +200 HP）', enabled: this.money >= 15 },
          { idx: 1, label: '暂不需要', enabled: true },
        ],
        onChoice: (ch) => {
          if (ch === 0 && this.money >= 15) {
            this.money -= 15;
            this.hp += 200;
            this.hideBlock('main4', 7, 4);
            this._emit('item', '4F商人：花 $15 回复 +200 HP！', {
              itemId: 'redPotion',
              itemName: '4F商人回血',
              summary: '+200 HP (-$15)',
              hpDelta: 200,
              deltas: { hp: 200, money: -15 },
              x,
              y,
            });
          }
        },
      };
      return true;
    }

    if (fid === 'main5' && x === 8 && y === 1) {
      this.route.push(direction);
      this.activeDialog = {
        title: '5F 宝石商人',
        text: '我这里有两颗红宝石（攻击 +4），$40 卖给你吧？',
        choices: [
          { idx: 0, label: '要！（-$40 → 攻击 +4）', enabled: this.money >= 40 },
          { idx: 1, label: '离开', enabled: true },
        ],
        onChoice: (ch) => {
          if (ch === 0 && this.money >= 40) {
            this.money -= 40;
            this.atk += 4;
            this.hideBlock('main5', 8, 1);
            this._emit('item', '5F商人：花 $40 买下两颗红宝石（+4 攻击）！', {
              itemId: 'redGem',
              itemName: '红宝石 ×2',
              summary: '+4 攻击 (-$40)',
              deltas: { atk: 4, money: -40 },
              x,
              y,
            });
          }
        },
      };
      return true;
    }

    if (fid === 'base9' && x === 1 && y === 1) {
      this.route.push(direction);
      this.activeDialog = {
        title: 'B9F 医生老人',
        text: '你的面色不太好…要不要替你解毒？（金币 ≥ $70 即可治疗，扣除 $100）',
        choices: [
          { idx: 0, label: '解毒（-$100）', enabled: this.poison && this.money >= 70 },
          { idx: 1, label: '不需要', enabled: true },
        ],
        onChoice: (ch) => {
          if (ch === 0 && this.poison && this.money >= 70) {
            this.money -= 100;
            this.triggerDebuff('remove', 'poison');
            this._emit('event', 'B9F医生：花费 $100 成功解毒！', {
              summary: '解毒 (-$100)',
              deltas: { money: -100 },
              x,
              y,
            });
          }
        },
      };
      return true;
    }

    if (fid === 'base16' && x === 1 && y === 7) {
      this.route.push(direction);
      this.activeDialog = {
        title: 'B16F 商人',
        text: '魔法护符只售 $700！对魔法师减防有奇效。',
        choices: [
          { idx: 0, label: '买！（-$700）', enabled: this.money >= 700 },
          { idx: 1, label: '离开', enabled: true },
        ],
        onChoice: (ch) => {
          if (ch === 0 && this.money >= 700) {
            this.money -= 700;
            this.items.magic_amulet += 1;
            this.hideBlock('base16', 1, 7);
            this._emit('item', '购买了【魔法护符】(-$700)！', {
              itemId: 'magic_amulet',
              itemName: '魔法护符',
              summary: '削弱法师防御 (-$700)',
              deltas: { money: -700, magic_amulet: 1 },
              x,
              y,
            });
          }
        },
      };
      return true;
    }

    if (fid === 'main0' && x === 9 && y === 2) {
      this.route.push(direction);
      if (this.lv >= 20 && this.proofType === 'brave' && this.proofLv === 1 && this.money >= 500) {
        this.activeDialog = {
          title: '入口奸商',
          text: '是勇者之证呢~ $500 卖给你增幅器（勇者 Lv2）？',
          choices: [
            { idx: 0, label: '买！（-$500）', enabled: true },
            { idx: 1, label: '离开', enabled: true },
          ],
          onChoice: (ch) => {
            if (ch === 0) {
              this.money -= 500;
              this.proofLv = 2;
              this.atkTimes += 1;
              this._emit('event', '勇者之证升级为 Lv2！（-$500）', {
                summary: '勇者 Lv2 (-$500)',
                deltas: { money: -500 },
                x,
                y,
              });
            }
          },
        };
      } else {
        this._emit('npc', this.data.npcHints['main0:9,2'] || '入口商人：带着勇者之证来找我吧。');
      }
      return true;
    }

    if (fid === 'main19' && x === 5 && y === 1) {
      this.route.push(direction);
      if (this.proofType === 'tyrant' && this.proofLv === 2 && this.lv >= 35 && this.exp >= 100) {
        this.activeDialog = {
          title: '19F 老人',
          text: '100 经验值换霸者之证增幅器（Lv3），怎样？',
          choices: [
            { idx: 0, label: '换！（-100 EXP）', enabled: true },
            { idx: 1, label: '算了', enabled: true },
          ],
          onChoice: (ch) => {
            if (ch === 0) {
              this.exp -= 100;
              this.proofLv = 3;
              this._emit('event', '霸者之证升级为 Lv3！（-100 EXP）', {
                summary: '霸者 Lv3 (-100 EXP)',
                deltas: { exp: -100 },
                x,
                y,
              });
            }
          },
        };
      } else {
        this._emit('npc', '19F 老人：若持有霸者之证 Lv2 且达到 35 级再来找我。');
      }
      return true;
    }

    if (fid === 'MOTA8' && x === 6 && y === 1) {
      this.route.push(direction);
      this.triggerDebuff('remove', 'weak');
      const proofName =
        this.proofType === 'sage' ? '贤者之证' :
        this.proofType === 'brave' ? '勇者之证' :
        this.proofType === 'tyrant' ? '霸者之证' : '无章';
      this.activeDialog = {
        title: '真公主 · 通关抉择',
        text: `终于获救了！当前体力 ${this.hp.toLocaleString()} HP。选择提交榜单类型：`,
        choices: [
          { idx: 0, label: `${proofName}（普通通关）`, enabled: true },
          { idx: 1, label: `${proofName}（最高血量）`, enabled: true },
        ],
        onChoice: (ch) => {
          this.won = true;
          this.ending = ch === 1 ? `${proofName}（最高血量）` : `${proofName}（普通通关）`;
          this._emit('victory', `恭喜通关！【${this.ending}】最终血量 ${this.hp.toLocaleString()} HP！`);
        },
      };
      return true;
    }

    // Immediate-effect NPCs
    this.pushUndo();
    this.route.push(direction);

    if (fid === 'main1' && x === 2 && y === 2) {
      if (this.lv >= 20 && this.proofType === 'tyrant' && this.proofLv === 1) {
        this.proofLv = 2;
        this._emit('event', '霸者之证升级为 Lv2！');
        return true;
      }
    } else if (fid === 'main5' && x === 6 && y === 11) {
      this.hideBlock('main5', 6, 11);
      this._emit('npc', '神秘老人：用心镜（按 X）可以随时查看本层怪物信息！');
      return true;
    } else if (fid === 'main8' && x === 10 && y === 8) {
      this.items.fly += 1;
      this.hideBlock('main8', 10, 8);
      this._emit('item', '获得【黄金色羽根】！按 F 可自由传送已探索楼层，按 G 可打开快捷商店！', {
        itemId: 'fly',
        itemName: '黄金色羽根',
        summary: '解锁传送 & 快捷商店',
        deltas: { fly: 1 },
        x,
        y,
      });
      return true;
    } else if (fid === 'main14' && x === 2 && y === 1) {
      if (this.npc13Times === 0) {
        this.npc13Times = 1;
        this._emit('npc', '14F 鉴定老人：你的剑与盾都是古董！若找到魔塔 5F 的神秘徽章，拿来给我鉴定！');
        return true;
      }
      if (this.npc13Times === 1 && !this.proof) {
        if (this.items.proof_brave) {
          this.cri += 5; this.proof = true; this.proofType = 'brave'; this.proofLv = 1; this.npc13Times = 2;
          this._emit('event', '鉴定成功！【勇者之证 Lv1】暴击 +5%！', { summary: '勇者 Lv1 (+5%暴击)', deltas: { cri: 5 }, x, y });
          return true;
        }
        if (this.items.proof_tyrant) {
          this.atk += 15; this.def += 15; this.proof = true; this.proofType = 'tyrant'; this.proofLv = 1; this.npc13Times = 2;
          this._emit('event', '鉴定成功！【霸者之证 Lv1】攻防各 +15！', { summary: '霸者 Lv1 (+15攻/+15防)', deltas: { atk: 15, def: 15 }, x, y });
          return true;
        }
        if (this.items.proof_sage) {
          this.agi += 5; this.proof = true; this.proofType = 'sage'; this.proofLv = 1; this.npc13Times = 2;
          this._emit('event', '鉴定成功！【贤者之证 Lv1】敏捷 +5 → 战斗闪避可回复生命！', { summary: '贤者 Lv1 (+5敏捷)', deltas: { agi: 5 }, x, y });
          return true;
        }
      }
    } else if (fid === 'MOTA5' && x === 6 && y === 10) {
      this.setBlock('MOTA5', 6, 10, 241); // badHero
      this._emit('event', '黑暗中的身影竟是【自己】！击败他才能离开魔塔 5F！', { summary: 'Boss 出现！', x, y });
      return true;
    } else if (fid === 'base2' && x === 6 && y === 6) {
      if (this.npcb2times === 0) {
        this.items.magicKey += 1;
        this.npcb2times = 1;
        this._emit('item', 'B2F 仙子赠予【神秘之钥】！可前往主塔 17F (3,1) 开启魔塔 1F 密道！', {
          itemId: 'magicKey',
          itemName: '神秘之钥',
          summary: '开启 17F 魔塔密道',
          deltas: { magicKey: 1 },
          x,
          y,
        });
        return true;
      }
      if (this.npcb2times === 1 && (this.items.proof_brave || this.items.proof_tyrant || this.items.proof_sage)) {
        this.showBlock('base2', 1, 1);
        this.npcb2times = 2;
        this._emit('event', 'B2F 仙子看到了你的徽章，开启了通往 B3F 的楼梯 (1,1)！', { summary: '开启 B3F 楼梯', x, y });
        return true;
      }
    } else if (fid === 'base7' && x === 4 && y === 8) {
      this.items.keydoor += 10;
      this.hideBlock('base7', 4, 8);
      this._emit('item', '获得【10×随意门】！（按 1 对暗墙/血网使用）', {
        itemId: 'keydoor',
        itemName: '随意门 ×10',
        summary: '+10 随意门',
        deltas: { keydoor: 10 },
        x,
        y,
      });
      return true;
    } else if (fid === 'base7' && x === 11 && y === 9) {
      if (this.lv >= 20 && this.proofType === 'sage' && this.proofLv === 1) {
        this.proofLv = 2;
        this._emit('event', '恭喜！【贤者之证】升级为 Lv2！', { summary: '贤者 Lv2！', x, y });
        return true;
      }
    } else if (fid === 'base14' && x === 3 && y === 11) {
      if (this.proofType === 'brave' && this.proofLv === 2 && this.lv >= 35) {
        this.proofLv = 3;
        this._emit('event', '勇者之证升级为 Lv3！', { summary: '勇者 Lv3！', x, y });
        return true;
      }
    } else if (fid === 'base17' && x === 1 && y === 11) {
      this.npcb17times += 1;
      this._emit('npc', 'B17F 商人：听说 10F 有密道，快去问我在 B18F 的哥哥吧！');
      return true;
    } else if (fid === 'base18' && x === 4 && y === 8) {
      if (this.npcb17times > 0) {
        this.flag10f = true;
        this._emit('event', 'B18F 商人：10F (1,1) 确实有通往魔塔 10F 的密道（需要多把随意门）！');
        return true;
      }
    }

    const hint = this.data.npcHints[`${fid}:${x},${y}`];
    if (hint) this._emit('npc', hint);
    return true;
  }

  /**
   * Execute one atomic action from a recorded h5mota route array.
   * Returns how many route elements were consumed (1, or 2 if stair-ignore 'no' was consumed).
   */
  applyRouteAction(route, idx) {
    const a = route[idx];
    if (!a) return 0;

    if (a === 'up' || a === 'down' || a === 'left' || a === 'right') {
      const ignoreStairs = idx + 1 < route.length && route[idx + 1] === 'no';
      const ok = this.step(a, ignoreStairs);
      if (!ok) {
        throw new Error(`Replay step '${a}' failed at idx=${idx} on ${this.floor} (${this.x},${this.y})`);
      }
      return ignoreStairs ? 2 : 1;
    }
    if (a.startsWith('choices:')) {
      const ch = parseInt(a.slice(8), 10);
      if (idx === 0) return 1; // Speedy mode init already applied
      if (this.activeShop) {
        if (!this.chooseShopOption(ch)) {
          throw new Error(`Replay shop choice ${ch} failed at idx=${idx} in ${this.activeShop}`);
        }
        return 1;
      }
      if (this.activeDialog) {
        this.chooseDialogOption(ch);
        return 1;
      }
      throw new Error(`Unexpected choices:${ch} with no active shop/dialog at idx=${idx}`);
    }
    if (a.startsWith('fly:')) {
      if (!this.flyTo(a.slice(4))) {
        throw new Error(`Replay fly:${a.slice(4)} failed at idx=${idx}`);
      }
      return 1;
    }
    if (a.startsWith('shop:')) {
      if (!this.openQuickShop(a.slice(5))) {
        throw new Error(`Replay shop:${a.slice(5)} failed at idx=${idx}`);
      }
      return 1;
    }
    if (a.startsWith('turn:')) {
      this.turn(a.slice(5));
      return 1;
    }
    if (a === 'key:49') {
      if (!this.useKeydoor(this.dir)) {
        throw new Error(`Replay key:49 failed at idx=${idx} on ${this.floor} (${this.x},${this.y}) dir=${this.dir}`);
      }
      return 1;
    }
    if (a === 'key:50') {
      if (!this.useKnife(this.dir)) {
        throw new Error(`Replay key:50 failed at idx=${idx} on ${this.floor} (${this.x},${this.y}) dir=${this.dir}`);
      }
      return 1;
    }
    throw new Error(`Unknown route action '${a}' at idx=${idx}`);
  }

  /**
   * Replay route from start up to (not including) targetIdx silently & fast!
   */
  replayToAction(route, targetIdx) {
    const prevRecord = this.recordUndo;
    const prevCb = this.onEvent;
    this.recordUndo = false;
    this.onEvent = null;
    try {
      this.reset();
      let i = 1; // skip route[0] === 'choices:1'
      const end = Math.min(targetIdx, route.length);
      while (i < end) {
        const consumed = this.applyRouteAction(route, i);
        if (consumed <= 0) break;
        i += consumed;
      }
      return i;
    } finally {
      this.recordUndo = prevRecord;
      this.onEvent = prevCb;
    }
  }

  /**
   * Zero-allocation flat Int16Array/Uint8Array BFS on current floor from (this.x, this.y) to (tx, ty).
   * Returns array of { x, y, dir } steps, or null if unreachable.
   */
  findFloorPath(tx, ty, allowLava = true) {
    if (tx === this.x && ty === this.y) return [];
    const fid = this.floor;
    const startIdx = this.y * 13 + this.x;
    const goalIdx = ty * 13 + tx;
    const prev = this._bfsPrev;
    const pdir = this._bfsDir;
    const q = this._bfsQueue;
    prev.fill(-1);
    prev[startIdx] = startIdx;

    const dxArr = [0, 0, -1, 1];
    const dyArr = [-1, 1, 0, 0];
    const dirNames = ['up', 'down', 'left', 'right'];
    const canLava = Boolean(this.items.shoes || allowLava);
    const guardMain20 = fid === 'main20' && !this.removedEvents.has('main20:6,2');

    let head = 0;
    let tail = 0;
    q[tail++] = startIdx;
    let found = false;

    while (head < tail) {
      const cur = q[head++];
      const cx = cur % 13;
      const cy = (cur - cx) / 13;
      for (let d = 0; d < 4; d++) {
        const nx = cx + dxArr[d];
        const ny = cy + dyArr[d];
        if (nx < 0 || nx >= 13 || ny < 0 || ny >= 13) continue;
        const nIdx = ny * 13 + nx;
        if (nIdx === goalIdx) {
          prev[nIdx] = cur;
          pdir[nIdx] = d;
          found = true;
          head = tail;
          break;
        }
        if (prev[nIdx] !== -1) continue;
        const b = this.getBlock(fid, nx, ny);
        if (b === 0) {
          if (guardMain20 && nx === 6 && ny === 2) continue;
        } else if (!(b === 11 && canLava)) {
          continue;
        }
        prev[nIdx] = cur;
        pdir[nIdx] = d;
        q[tail++] = nIdx;
      }
    }

    if (!found) return null;
    const path = [];
    let cur = goalIdx;
    while (cur !== startIdx) {
      const x = cur % 13;
      const y = (cur - x) / 13;
      path.push({ x, y, dir: dirNames[pdir[cur]] });
      cur = prev[cur];
    }
    path.reverse();
    return path;
  }

  /**
   * Find the stair/flower tile on current floor that leads closest to targetFloor (for pre-Fly visual hint).
   */
  findStairTowardFloor(targetFloor) {
    if (this.floor === targetFloor) return null;
    const vis = new Set([this.floor]);
    const q = [{ fid: this.floor, firstStair: null }];

    while (q.length > 0) {
      const { fid, firstStair } = q.shift();
      const fl = this.data.floors[fid];
      const links = [];
      for (const [k, cf] of Object.entries(fl.changeFloor || {})) {
        if (!cf || !cf.floorId) continue;
        const [sx, sy] = k.split(',').map(Number);
        if (this.getBlock(fid, sx, sy) === 0) continue;
        let tf = cf.floorId;
        if (tf === ':before') tf = this.data.floorIds[this.floorIdx[fid] - 1];
        else if (tf === ':next') tf = this.data.floorIds[this.floorIdx[fid] + 1];
        links.push({ tf, sx, sy });
      }
      if (fid === 'main0' && this.getBlock('main0', 2, 2) === 88) {
        links.push({ tf: 'base1', sx: 2, sy: 2 });
      }
      // Flower portals
      const flowers = [
        ['main17', 3, 1, 'MOTA1', this.items.magicKey > 0],
        ['base9', 5, 1, 'MOTA6', true],
        ['base17', 11, 11, 'MOTA7', true],
        ['base22', 11, 1, 'MOTA9', true],
        ['main10', 1, 1, 'MOTA10', this.flag10f],
        ['base25', 6, 11, 'MOTA8', true],
      ];
      for (const [ff, fx, fy, tf, cond] of flowers) {
        if (fid === ff && cond && this.getBlock(ff, fx, fy) === 168) {
          links.push({ tf, sx: fx, sy: fy });
        }
      }

      for (const lk of links) {
        const fs = firstStair || { x: lk.sx, y: lk.sy, toFloor: lk.tf };
        if (lk.tf === targetFloor) return fs;
        if (!vis.has(lk.tf)) {
          vis.add(lk.tf);
          q.push({ fid: lk.tf, firstStair: fs });
        }
      }
    }
    return null;
  }

  /**
   * Collect unique live enemies on the current floor for the Bestiary (心镜).
   */
  getFloorEnemies(fid = this.floor) {
    const counts = new Map();
    for (let y = 0; y < 13; y++) {
      for (let x = 0; x < 13; x++) {
        const b = this.getBlock(fid, x, y);
        const info = this.getBlockInfo(b);
        if (info.cls === 'enemys') {
          counts.set(info.id, (counts.get(info.id) || 0) + 1);
        }
      }
    }
    const list = [];
    for (const [eid, count] of counts.entries()) {
      const e = this.data.enemies[eid];
      const dmg = this.enemyDamage(eid);
      list.push({ ...e, count, damage: dmg });
    }
    list.sort((a, b) => {
      if (a.damage === null && b.damage === null) return a.hp - b.hp;
      if (a.damage === null) return 1;
      if (b.damage === null) return -1;
      return a.damage - b.damage;
    });
    return list;
  }
}
