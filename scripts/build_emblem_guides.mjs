// Generates compact v2 GUI guide files (data/guide_brave.json & data/guide_tyrant.json)
// directly using js/engine.js so every macro-step and phase snapshot has 100% 0-HP parity!

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { MagicTowerEngine, DIRS, SHOP_META } from '../js/engine.js';
import { decodeRleRoute } from '../js/guide.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const dataDir = path.resolve(__dirname, '..', 'data');
const gameData = JSON.parse(fs.readFileSync(path.join(dataDir, 'game_data.json'), 'utf8'));

const FLOOR_IDX = new Map(gameData.floorIds.map((f, i) => [f, i]));
const SHOP_IDS = ['moneyShop3F', 'moneyShopB5F', 'expShop7F', 'expShopB7F', 'keyShop', 'keyAcquirer', 'doorShop'];
const SHOP_IDX = new Map(SHOP_IDS.map((s, i) => [s, i]));
const KIND_IDS = ['battle', 'item', 'shop', 'door', 'tool', 'npc', 'victory'];
const KIND_IDX = new Map(KIND_IDS.map((k, i) => [k, i]));
const DIR_CHAR = { up: 'u', down: 'd', left: 'l', right: 'r' };

const SHOP_NAMES = {
  moneyShop3F: '3F 金币商店',
  moneyShopB5F: 'B5F 金币商店',
  expShop7F: '7F 经验商店',
  expShopB7F: 'B7F 经验商店',
  keyShop: '2F 钥匙商店',
  keyAcquirer: '15F 钥匙收购商',
  doorShop: 'B14F 随意门商店',
};

const SHOP_CHOICE_LABELS = {
  moneyShop3F: { 0: '体力+500', 1: '攻击+3', 2: '防御+3' },
  moneyShopB5F: { 0: '体力+800', 1: '攻击+6', 2: '防御+6' },
  expShop7F: { 0: '升级+1', 1: '攻击+1', 2: '防御+2' },
  expShopB7F: { 0: '升级+3', 1: '攻击+3', 2: '防御+5' },
  keyShop: { 0: '买黄钥匙', 1: '买蓝钥匙' },
  keyAcquirer: { 0: '卖黄钥匙', 1: '卖蓝钥匙', 2: '卖红钥匙' },
  doorShop: { 0: '买随意门' },
};

const DOOR_NAMES = {
  yellowDoor: '黄门',
  blueDoor: '蓝门',
  redDoor: '红门',
  greenDoor: '花门',
  specialDoor: '机关门',
  steelDoor: '铁门',
};

const MAJOR_ITEMS = new Set([
  'sword1', 'sword2', 'sword3', 'sword4', 'sword5',
  'shield1', 'shield2', 'shield3', 'shield4', 'shield5',
  'superPotion', 'poisonWine', 'weakWine', 'shoes', 'cross', 'pickaxe',
  'knife', 'greenKey', 'greenGem', 'bigKey', 'proof_sage', 'proof_brave', 'proof_tyrant', 'Lvupfly',
]);

const MAJOR_ENEMIES = new Set([
  'badPrincess', 'badHero', 'vamp', 'E336', 'blackMagician',
  'redKing', 'magicDragon', 'redSwordsman', 'octopus', 'steelRock',
]);

const LZ_B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=';
function lzCompressToBase64(input) {
  if (input == null) return '';
  let dict = {}, dictToCreate = {}, c = '', wc = '', w = '';
  let enlargeIn = 2, dictSize = 3, numBits = 2, data = [], dataVal = 0, dataPos = 0;
  const writeBits = (val, n) => {
    for (let k = 0; k < n; k++) {
      dataVal = (dataVal << 1) | (val & 1);
      if (dataPos === 5) { dataPos = 0; data.push(LZ_B64.charAt(dataVal)); dataVal = 0; }
      else dataPos++;
      val >>= 1;
    }
  };
  const emitW = () => {
    if (Object.prototype.hasOwnProperty.call(dictToCreate, w)) {
      if (w.charCodeAt(0) < 256) { writeBits(0, numBits); writeBits(w.charCodeAt(0), 8); }
      else { writeBits(1, numBits); writeBits(w.charCodeAt(0), 16); }
      if (--enlargeIn === 0) { enlargeIn = 1 << numBits; numBits++; }
      delete dictToCreate[w];
    } else {
      writeBits(dict[w], numBits);
    }
    if (--enlargeIn === 0) { enlargeIn = 1 << numBits; numBits++; }
  };
  for (let ii = 0; ii < input.length; ii++) {
    c = input.charAt(ii);
    if (!Object.prototype.hasOwnProperty.call(dict, c)) { dict[c] = dictSize++; dictToCreate[c] = true; }
    wc = w + c;
    if (Object.prototype.hasOwnProperty.call(dict, wc)) w = wc;
    else { emitW(); dict[wc] = dictSize++; w = String(c); }
  }
  if (w !== '') emitW();
  writeBits(2, numBits);
  while (true) {
    dataVal <<= 1;
    if (dataPos === 5) { data.push(LZ_B64.charAt(dataVal)); break; }
    else dataPos++;
  }
  const res = data.join('');
  return res + ['', '===', '==', '='][res.length % 4];
}

const H5_DIR = { up: 'U', down: 'D', left: 'L', right: 'R' };
function encodeH5Route(route) {
  let out = '';
  let i = 0;
  while (i < route.length) {
    const a = route[i];
    if (H5_DIR[a]) {
      let run = 1;
      while (i + run < route.length && route[i + run] === a) run++;
      out += run === 1 ? H5_DIR[a] : `${H5_DIR[a]}${run}`;
      i += run;
      continue;
    }
    if (a.startsWith('choices:')) out += 'C' + a.slice(8);
    else if (a === 'no') out += 'N';
    else if (a.startsWith('fly:')) out += 'F' + a.slice(4) + ':';
    else if (a.startsWith('shop:')) out += 'S' + a.slice(5) + ':';
    else if (a.startsWith('turn:')) out += 't' + H5_DIR[a.slice(5)] + ':';
    else if (a.startsWith('key:')) out += 'K' + a.slice(4);
    else throw new Error(`Unknown action for h5route: ${a}`);
    i++;
  }
  return lzCompressToBase64(out);
}

const SHOP_NPC_COORDS = new Map([
  ['main0:3,2', 'keyShop'],
  ['main3:4,8', 'moneyShop3F'],
  ['main7:3,10', 'expShop7F'],
  ['base5:10,8', 'moneyShopB5F'],
  ['base7:3,4', 'expShopB7F'],
  ['base14:7,11', 'doorShop'],
]);

function summarizeShopOps(ops) {
  const counts = new Map();
  const order = [];
  for (const [sid, ch] of ops) {
    const key = `${sid}:${ch}`;
    if (!counts.has(key)) {
      counts.set(key, 0);
      order.push([sid, ch, key]);
    }
    counts.set(key, counts.get(key) + 1);
  }
  const byShop = new Map();
  for (const [sid, ch, key] of order) {
    if (!byShop.has(sid)) byShop.set(sid, []);
    const lbl = SHOP_CHOICE_LABELS[sid]?.[ch] || `选项${ch}`;
    byShop.get(sid).push(`${counts.get(key)}×${lbl}`);
  }
  const parts = [];
  for (const [sid, arr] of byShop.entries()) {
    parts.push(`${SHOP_NAMES[sid]}：${arr.join('、')}`);
  }
  return parts.join('；');
}

function compactStats(e) {
  return [
    e.hp, e.lv, e.atk, e.def, e.agi, e.money, e.exp, e.proofLv,
    e.items.yellowKey, e.items.blueKey, e.items.redKey, e.items.keydoor,
  ];
}

function encodeRleRoute(route) {
  const tokens = [];
  let ri = 0;
  while (ri < route.length) {
    const act = route[ri];
    if (DIR_CHAR[act]) {
      const ch = DIR_CHAR[act];
      let run = 1;
      while (ri + run < route.length && route[ri + run] === act) run++;
      tokens.push(run === 1 ? ch : `${ch}${run}`);
      ri += run;
      continue;
    }
    if (act.startsWith('choices:')) tokens.push('c' + act.slice(8));
    else if (act.startsWith('fly:')) tokens.push('f' + FLOOR_IDX.get(act.slice(4)));
    else if (act.startsWith('shop:')) tokens.push('s' + SHOP_IDX.get(act.slice(5)));
    else if (act.startsWith('turn:')) tokens.push('t' + DIR_CHAR[act.slice(5)]);
    else if (act === 'key:49') tokens.push('k1');
    else if (act === 'key:50') tokens.push('k2');
    else if (act === 'no') tokens.push('n');
    else throw new Error(`Unknown action for RLE: ${act}`);
    ri++;
  }
  return tokens.join(',');
}

function npcTitle(f, x, y, before, after) {
  if (after.won) return `通关胜利！达成【${after.ending}】`;
  if (f === 'main2' && x === 6 && y === 2) {
    if (before.items.pickaxe > 0 && after.items.pickaxe === 0) return '交还锄头给盗贼 → 开启 main0 (2,2) 地下通道';
    return '访问 2F 盗贼（钥匙商店）';
  }
  if (f === 'main4' && x === 7 && y === 4) return 'main4 老人：$15 换 +200 HP';
  if (f === 'main5' && x === 8 && y === 1) return 'main5 老人：$40 换 +4 ATK';
  if (f === 'main5' && x === 6 && y === 11) return 'main5 老人对话（清路）';
  if (f === 'main8' && x === 10 && y === 8) return '获取【黄金色羽根】（开启全塔传送）';
  if (f === 'main14' && x === 2 && y === 1) {
    if (after.proof && !before.proof) {
      const nm = { sage: '贤者之证', brave: '勇者之证', tyrant: '霸者之证' }[after.proofType] || '徽章';
      return `鉴定【${nm} Lv1】！`;
    }
    return '与 14F 鉴定师对话';
  }
  if (f === 'main0' && x === 9 && y === 2) return '升级【勇者之证 Lv2】（花费 $500）';
  if (f === 'main1' && x === 2 && y === 2) return '升级【霸者之证 Lv2】！';
  if (f === 'main15' && x === 9 && y === 1) return '升级【贤者之证 Lv3】（最高级）！';
  if (f === 'main19' && x === 5 && y === 1) return '升级【霸者之证 Lv3】（花费 100 EXP）！';
  if (f === 'base2' && x === 6 && y === 6) {
    if (after.npcb2times === 1) return '获取【神秘之钥】→ 开启 main17 魔塔入口';
    return '交验徽章 → 开启 B3F 阶梯';
  }
  if (f === 'base7' && x === 4 && y === 8) return 'B7F 老人：获取 10×随意门！';
  if (f === 'base7' && x === 11 && y === 9) return '升级【贤者之证 Lv2】！';
  if (f === 'base9' && x === 1 && y === 1) return 'B9F 医生：解毒 ($100)';
  if (f === 'base14' && (x === 2 || x === 3) && y === 11) return '升级【勇者之证 Lv3】！';
  if (f === 'base16' && x === 1 && y === 7) return '购买【魔法护符】($700)';
  if (f === 'base17' && x === 1 && y === 11) return 'B17F 老人：打听 10F 密道';
  if (f === 'base18' && x === 4 && y === 8) return 'B18F 老人：开启 10F 密道开关（MOTA10）';
  if (f === 'MOTA5' && x === 6 && y === 10) return '与镜像自己对话 → 触发 Boss 战';
  if (after.agi > before.agi) return `获取【加速之翼】（敏捷 +${after.agi - before.agi} → ${after.agi}）`;
  return `NPC 事件 (${f} ${x},${y})`;
}

const EMBLEM_CONFIGS = [
  {
    key: 'sage',
    name: '贤者之证',
    ending: '贤者之证（最高血量）',
    routeFile: 'route_optimal.json',
    outFile: 'guide_steps.json',
    h5routeFile: 'route_optimal.h5route',
    writeH5Route: true,
    expected: { hp: 41688615, lv: 75, atk: 1051, def: 1492, agi: 20, money: 45, exp: 10 },
    phaseDefs: [
      {
        id: 0, title: '阶段 1 · 主塔极限开荒与假公主', shortTitle: '主塔开荒',
        subtitle: 'Beam-DP 仅 2 血瓶 → main20 假公主 & 锄头',
        summary: '采用 Exact Beam-DP 极限开荒，仅买 2 次前期血瓶并延后拿铁盾（保留 25 防御临界！），速通 15F 钥匙收购商与 18F 长剑，击败 20F 假公主取回锄头。',
        guardrail: '保留主塔低盾临界（dc=25）并压攻 ≤ 246，为后期贤者多轮高防临界吸血腾出巨大空间！',
      },
      {
        id: 1, title: '阶段 2 · 密道取证：贤者 Lv1', shortTitle: '贤者 Lv1',
        subtitle: 'B2F 神秘之钥 → 魔塔 5F 贤者之证',
        summary: '归还锄头开启地下通道，拿神秘之钥，击败 15F 大章鱼并解除衰弱，闯过魔塔 1~5F 取【贤者之证】，14F 鉴定达成 Lv1（敏捷=10）。',
        guardrail: '取证与打自己前压攻 ≤ 246，确保地下铁骑士可零伤长回合吸血！',
      },
      {
        id: 2, title: '阶段 3 · 地下滚雪球：B5F/B7F 与贤者 Lv2→Lv3', shortTitle: '贤者 Lv2/3',
        subtitle: '蓝骑士/灵骨架/蓝卫吸血 → B7F → 贤者 Lv3',
        summary: '解锁 B5F 金币商店与 B7F 经验商店，依次压攻吸完蓝骑士、灵骨架与蓝卫，拿宝石剑与 10×随意门，进魔塔 6F 提速至敏捷 11，一路冲至 LV 35 回 15F 觉醒【贤者 Lv3】！',
        guardrail: '经验集中投给 B7F 升 3 级；尽量保留黄金骑士留待后期衰弱窗口收割！',
      },
      {
        id: 3, title: '阶段 4 · 灵骷髅大收割与魔塔 7F (AGI=15)', shortTitle: '灵骷髅收割',
        subtitle: 'ATK≤561 / DEF 602~627 → 13 灵骷髅 → 灵光剑',
        summary: '凭借保留的 25 防御临界，在攻 ≤ 561、防 602~627 黄金窗口狂吸 13 只灵骷髅兵（每只回血 +25,298！），随后夺取 B17F【灵光剑】并进魔塔 7F 提速至敏捷 15。',
        guardrail: '严守攻 ≤ 561、防 ≤ 602+dc 直至 13 只灵骷髅兵全部吸完（取灵光剑后解锁）！',
      },
      {
        id: 4, title: '阶段 5 · 近卫骑士 · 水银人 · 巨龙与神剑', shortTitle: '巨龙与神剑',
        subtitle: '预留 B15/B20 近卫 → 水银人 → B10F 巨龙 → 5 神剑',
        summary: '在攻 ≤ 677、防 737~762 收割必经近卫骑士（刻意保留 B15F/B20F 7 只近卫留作终局二次衰弱大餐！），再以攻 ≤ 668 扫荡水银人与 B10F 巨龙，夺取 5 把【神剑之证】！',
        guardrail: '严守攻 ≤ 668 直至 B10F 巨龙阵亡，保证巨龙 1 伤长回合狂回 +6.1 万血！',
      },
      {
        id: 5, title: '阶段 6 · 剑王狂吸与 B24F 提速 (AGI=19)', shortTitle: '剑王与提速',
        subtitle: '5×神剑破关 → AGI=16 剑王/高守 → AGI=19',
        summary: '巧用 5 次神剑破关 B20~B22，先取 B14F 绿宝石至敏捷 16，精确控攻 760~770 收割 15 只剑王与全部高级守卫（单段暴涨 340 万血！），再闯 B24F 拿加速之翼达敏捷 19。',
        guardrail: '剑王阶段严守攻 ≤ 770；拿 B24F 加速之翼后严守攻 ≤ 931 对齐后期毒龙窗口！',
      },
      {
        id: 6, title: '阶段 7 · 毒龙 · 首次衰弱收割与趁毒白嫖', shortTitle: '毒龙与衰弱1',
        subtitle: '满敏 20 → 灵武士留兵 → 衰弱1 → 毒龙 & 勇者剑',
        summary: '高防收毒蝙蝠并延后 3 只富余毒骷髅；拿 B23 绿宝石满敏捷 20 吸完毒丧尸与灵武士（单击留重生灵骷髅！）；触发【首次衰弱】收割 7 只重生灵骷髅 + 7 只黄金骑士；先开 B10(5,5) 蓝门拿免费蓝钥实现 0 蓝钥损耗，随后拿勇者盾、吸干魔塔 9F 毒龙 (+18.2万) 取勇者剑，并趁毒在 1400 高防下白嫖延后的毒骷髅（每只反回 +105 血！）！',
        guardrail: '拿勇者之剑前必须死锁攻 ≤ 931、防 1399~1410，并保留 7 只预留近卫等待二次衰弱！',
      },
      {
        id: 7, title: '阶段 8 · 二次衰弱近卫 · 双圣水 ×4 与决战魔王', shortTitle: '衰弱2/决战',
        subtitle: '衰弱2 收 7 近卫 → 圣光盾 → ×4 破 4,078 万 → 魔王',
        summary: '拿到勇者剑后立即触发【二次衰弱】（实攻 527 / 实防 737）一举收割全部 7 只预留近卫骑士（+27 万原始血量 = 终局 +109 万血！）；再收 B15F 圣光盾，按 3F(163)/B5F(156) 精确对齐 攻=1049、防=1490，连喝双圣水血量 ×4 突破 4,078 万！直闯 B25F 吸干魔王·格勒第，达成 41,688,615 HP 冠军真结局！',
        guardrail: '最终以 41,688,615 HP（LV 75 · ATK 1051 · DEF 1492 · 0 蓝钥浪费）达成极速模式 0-HP 校验新纪录！',
      },
    ],
  },
  {
    key: 'brave',
    name: '勇者之证',
    ending: '勇者之证（最高血量）',
    routeFile: 'route_brave.json',
    outFile: 'guide_brave.json',
    h5routeFile: 'route_brave.h5route',
    writeH5Route: true,
    expected: { hp: 183879, lv: 76, atk: 1066, def: 1159, agi: 15, money: 91, exp: 12 },
    phaseDefs: [
      {
        id: 0, title: '阶段 1 · 主塔极限开荒与假公主', shortTitle: '主塔开荒',
        subtitle: 'main0 → main20 假公主 & 锄头',
        summary: '复用极限开荒前段并按未拾装备动态扣减 3F 攻防上限，速拿长剑与铁盾，零冗余买点击败 20F 假公主取锄头。',
        guardrail: '进 B5F 前严格控制 3F 买点总数（仅买最低达标攻防），把全部后期 3F 廉价次数留给终局 +500 HP！',
      },
      {
        id: 1, title: '阶段 2 · 勇者之证鉴定与地下商店', shortTitle: '勇者/B7F',
        subtitle: 'MOTA5 勇者之证 → B1F–B7F',
        summary: '交锄头下地下拿神秘之钥，速取 MOTA5【勇者之证】并鉴定 Lv1，解锁 B5F 金币商店、B7F 经验商店与 10×随意门。',
        guardrail: '解锁 B5F 后严格遵守拉格朗日分工律：B5F 只买攻防、3F 只留给终局买血！Lv20 时回 main0(9,2) 升勇者 Lv2！',
      },
      {
        id: 2, title: '阶段 3 · 地下推图与直取灵光剑', shortTitle: 'B8F–B17F',
        subtitle: 'B8F–B16F → 跳过护符 → B17F 灵光剑 & MOTA7',
        summary: 'B7F +3 LV 与 B5F 高防滚雪球横扫 B8F–B16F，战略跳过昂贵的 B16F 魔法护符（净省 $700 + 岩浆！），速夺 B17F【灵光剑】（ac=100）并开启 MOTA7。',
        guardrail: '优先堆防至 895+ 实现白衣武士/红剑士零伤清图，拿到灵光剑后立刻滚起 B18F–B19F 大波金币经验！',
      },
      {
        id: 3, title: '阶段 4 · 勇者 Lv3 觉醒 · 圣光盾与五神剑', shortTitle: 'Lv3/五神剑',
        subtitle: 'B14F 勇者 Lv3 → B15F 圣光盾 → B10F 巨龙五神剑',
        summary: '升至 Lv35 赴 B14F(2,11) 觉醒【勇者之证 Lv3】（16% 附带 DEF/4 真实伤害！），拿 B15F 圣光十字盾、清 B18F 四角机关并斩杀 B10F 魔龙夺取 5 把【神剑之证】。',
        guardrail: '务必跳过 B15F 冰护符与 MOTA10（省下 6 红钥 + 7 随意门 + 暗黑魔法师战损！），保留两瓶【圣水】至终局 ×4！',
      },
      {
        id: 4, title: '阶段 5 · 零神剑通 B20–B24 与三免费随意门', shortTitle: 'B20–B24',
        subtitle: '满攻零伤扫 23 铁怪 → 3×免费随意门蓝宝石 → 4 花钥匙',
        summary: '凭高攻零伤硬清全部 23 只铁怪（不浪费一把神剑！净赚 $3,036 + 322 EXP），将省下的 3 把免费随意门全换为 B14F/B20F 蓝宝石（+6 DEF），集齐 4 把花钥匙并在战前扫光零伤毒蝙蝠/毒丧尸。',
        guardrail: '绝不把神剑浪费在铁怪或高价值后期怪上！保留 1 把随意门供 B25F 终点门使用。',
      },
      {
        id: 5, title: '阶段 6 · 魔塔 9F 毒龙与 MOTA1 零损化剑', shortTitle: '毒龙/化剑',
        subtitle: 'MOTA9 勇者之剑 → MOTA1 5×史莱姆零损合成残剑',
        summary: '开启 B22F 四花门击杀 MOTA9 毒龙夺取【勇者之剑】（ac=150），补收 MOTA6 八红血瓶，并将全部 5 把【神剑之证】精准消耗在 MOTA1 预留的 $2/$5 低价值史莱姆上，仅耗 -$40 等效血量即合成残剑（I337）！',
        guardrail: '把 5 把神剑留给 MOTA1 史莱姆而非毒骷髅/黑骑士，保住全部高掉落后期怪净赚 +16,000+ 终局血量！',
      },
      {
        id: 6, title: '阶段 7 · 毒免连斩 · 零伤黑骑士与终局 DP 灌血', shortTitle: '连斩/灌血',
        subtitle: '毒免扫毒骷髅 → B7F 升防零伤收 7 黑骑士 → 终局联合 DP',
        summary: '趁中毒免疫衰弱一举连斩全塔毒骷髅，立刻用 B7F +3 LV 将防御推至 1130+ 实现 7 只黑骑士零伤收割，随后卖光全部富余钥匙并由终局联合 DP 锁定最优 ATK 1066 / DEF 1159，余钱全梭哈 3F 买血！',
        guardrail: '在进入 B24F 与清黑骑士前先花掉 B7F 经验提防至 1130+，终局前仅保留 1 随意门 + 1 黄钥！',
      },
      {
        id: 7, title: '阶段 8 · 双圣水 ×4 破 23.5 万血与决战魔王', shortTitle: '决战通关',
        subtitle: 'B18F/MOTA7 ×4 → B24F 岩浆 → B25F 魔王 → MOTA8',
        summary: '先喝两瓶圣水使体力 ×4 突破 23.5 万血，再过 B24F 岩浆（战损仅 -450 而非 -1,800！），直闯 B25F 击杀魔王·格勒第，残剑开路进入 MOTA8 达成 183,879 HP 勇者世界纪录真结局！',
        guardrail: '最终以 183,879 HP（LV 76 · ATK 1066 · DEF 1159 · 3F=185 · B5F=148）达成官方 0-HP 校验勇者之证新纪录！',
      },
    ],
  },
  {
    key: 'tyrant',
    name: '霸者之证',
    ending: '霸者之证（最高血量）',
    routeFile: 'route_tyrant.json',
    outFile: 'guide_tyrant.json',
    h5routeFile: 'route_tyrant.h5route',
    expected: { hp: 46862, lv: 79, atk: 1313, def: 1031, agi: 15, money: 100, exp: 13 },
    phaseDefs: [
      {
        id: 0, title: '阶段 1 · 主塔速攻与假公主', shortTitle: '主塔开荒',
        subtitle: 'main0 → main20 假公主',
        summary: '高效推进主塔 0F–20F，开全商店与羽根，快速拿长剑击败假公主获取锄头。',
        guardrail: '主塔优先拿装备与高性价比红钥匙，尽量少买前期血瓶，把商店次数留给后期爆发。',
      },
      {
        id: 1, title: '阶段 2 · 霸者之证鉴定与地下商店', shortTitle: '霸者/B7F',
        subtitle: 'MOTA5 霸者之证 → B1F–B7F',
        summary: '交锄头下 B2F 拿神秘之钥，速取 MOTA5【霸者之证】并鉴定 Lv1（免费 +15 攻防！），解锁 B5F/B7F 商店与 10×随意门。',
        guardrail: '霸者 Lv1 自带 +15 ATK/+15 DEF 强势开局；Lv20 免费回 main1(2,2) 升霸者 Lv2！',
      },
      {
        id: 2, title: '阶段 3 · 地下推进与夺取灵光剑', shortTitle: 'B8F–B17F',
        subtitle: 'B7F +3 LV → B8F–B17F 灵光剑',
        summary: '全程 B7F +3 LV（每次 +10 攻/+10 防/+600 血！）强势推进 B8F–B16F，速拿 B17F【灵光剑】（ac=100）并开启 MOTA7。',
        guardrail: '霸者跳过昂贵的 B15F 圣光十字盾与 B16F 护符，省下金币全部投入高攻与后期灌血！',
      },
      {
        id: 3, title: '阶段 4 · 霸者 Lv3 觉醒与 B18F 机关', shortTitle: 'Lv3/B18F',
        subtitle: 'main19 霸者 Lv3 → B15F 冰护符 & B18F–B19F',
        summary: '升 Lv35 留 100 EXP 回 main19(5,1) 觉醒【霸者之证 Lv3】（11% 破甲 + 16% 反伤/霸体），收 B15F 冰护符并清 B18–B19。',
        guardrail: '到 Lv35 时务必预留 100 EXP 给 main19(5,1) 觉醒霸者 Lv3！留住两瓶圣水到最后再喝。',
      },
      {
        id: 4, title: '阶段 5 · 毒免连斩与五把神剑残剑', shortTitle: '神剑/花门',
        subtitle: 'B20F–B23F 收集 5 神剑与 4 花钥匙',
        summary: '用 5 把神剑清铁怪合成残剑（I337），集齐 4 把花钥匙，并趁中毒免疫衰弱连斩同层毒骷髅与红魔王。',
        guardrail: '保持高攻与 B7F +3 LV 持续补血，避免无谓跨层毒步损耗。',
      },
      {
        id: 5, title: '阶段 6 · 击杀毒龙夺取勇者之剑', shortTitle: 'M9 勇者剑',
        subtitle: 'B22F 四花门 → MOTA9 毒龙',
        summary: '开启 B22F(11,1) 四花门进入 MOTA9，凭借霸者超高攻击速杀毒龙夺取【勇者之剑】（+50 ATK, ac=150）。',
        guardrail: '霸者直奔 MOTA9 勇者之剑，跳过 MOTA10 省下 7 把随意门 + 2 把红钥匙与暗黑魔法师巨额魔伤！',
      },
      {
        id: 6, title: '阶段 7 · 终局破防魔王 1310 ATK 与灌血', shortTitle: '破防灌血',
        subtitle: '卖余钥 → ATK 1308 + 42×3F 买血',
        summary: '卖光全部富余钥匙，终局联合 DP 将攻击推至 1310（强破魔王 1200 防御壁垒，将魔王损血从 473 万压至 4.6 万！），余钱全梭哈买血。',
        guardrail: '魔王免疫霸者反伤与破甲，因此必须靠 ATK ≥ 1300 强力硬破 + 圣水 ×4 稳稳吃下 4.6 万战损！',
      },
      {
        id: 7, title: '阶段 8 · 双圣水 ×4 与决战魔王', shortTitle: '决战通关',
        subtitle: 'B18F/MOTA7 ×4 → B25F 魔王 → MOTA8',
        summary: '连喝两瓶圣水使体力 ×4（超 9 万血），直闯 B25F 强杀魔王·格勒第，进入 MOTA8 达成 46,862 HP 霸者真结局！',
        guardrail: '最终以 46,862 HP（LV 79 · ATK 1313 · DEF 1031）达成官方 0-HP 校验霸者之证真结局！',
      },
    ],
  },
];

function buildGuide(cfg) {
  const route = JSON.parse(fs.readFileSync(path.join(dataDir, cfg.routeFile), 'utf8'));
  let h5route;
  if (cfg.writeH5Route) {
    h5route = encodeH5Route(route);
    fs.writeFileSync(path.join(dataDir, cfg.h5routeFile), h5route, 'utf8');
    console.log(`Wrote ${cfg.h5routeFile} (${h5route.length.toLocaleString()} chars)`);
  } else {
    h5route = fs.readFileSync(path.join(dataDir, cfg.h5routeFile), 'utf8').trim();
  }
  const e = new MagicTowerEngine(gameData);
  e.recordUndo = false;

  const rawSteps = [];
  let i = 1;
  let curStepStart = 1;
  let pendingShopOps = [];
  let pendingShopStart = null;
  let pendingShopFloor = null;
  let pendingShopHpBefore = 0;

  // Dynamic milestone trackers for clean 8-phase boundaries
  let phaseCur = 0;
  let sawSuperPotion = false;
  let sawMota9Sword5 = false;

  function computePhase() {
    if (cfg.key === 'sage') {
      if (sawMota9Sword5 || sawSuperPotion || e.floor === 'base25' || e.floor === 'MOTA8') return 7;
      if (e.agi >= 19) return 6;
      if (e.items.knife > 0 || e.items.I337 > 0) return 5;
      if (e.atkCritical >= 100) return 4;
      if (e.proofLv >= 3) return 3;
      if (e.proof) return 2;
      if (e.items.pickaxe > 0 || e.floor.startsWith('base') || e.floor.startsWith('MOTA')) return 1;
      return 0;
    }
    if (cfg.key === 'brave') {
      if (sawSuperPotion || e.floor === 'base25' || e.floor === 'MOTA8') return 7;
      if (e.items.I337 > 0) return 6;
      if (sawMota9Sword5 || e.floor === 'MOTA9') return 5;
      if (e.items.knife > 0 || e.floor === 'base20' || e.floor === 'base21' || e.floor === 'base22') return 4;
      if (e.atkCritical >= 100) return 3;
      if (e.shopsVisited.has('expShopB7F')) return 2;
      if (e.items.pickaxe > 0 || e.floor.startsWith('base') || e.floor.startsWith('MOTA') || e.proof) return 1;
      return 0;
    }
    if (sawSuperPotion) return 7;
    if (e.floor === 'base25' || e.floor === 'MOTA8') return 7;
    if (sawMota9Sword5) return 6;
    if (e.items.I337 > 0) return 5;
    if (e.items.knife > 0 || e.floor === 'base20' || e.floor === 'base21' || e.floor === 'base22') return 4;
    if (e.atkCritical >= 100) return 3;
    if (e.shopsVisited.has('expShopB7F')) return 2;
    if (e.items.pickaxe > 0 || e.floor.startsWith('base') || e.floor.startsWith('MOTA') || e.proof) return 1;
    return 0;
  }

  function advancePhase() {
    const p = computePhase();
    if (p > phaseCur) phaseCur = p;
    return phaseCur;
  }

  function flushShop(endIdx) {
    if (pendingShopOps.length === 0) return;
    const hpDelta = e.hp - pendingShopHpBefore;
    rawSteps.push({
      phase: advancePhase(),
      kind: 'shop',
      major: true,
      startIdx: pendingShopStart,
      endIdx,
      floor: pendingShopFloor,
      x: e.x,
      y: e.y,
      hpDelta,
      title: summarizeShopOps(pendingShopOps),
      refId: '1',
      stats: compactStats(e),
    });
    pendingShopOps = [];
    pendingShopStart = null;
    curStepStart = endIdx;
  }

  while (i < route.length) {
    const a = route[i];

    if (a.startsWith('shop:')) {
      const sid = a.slice(5);
      const leave = `choices:${SHOP_META[sid].leaveChoice}`;
      if (pendingShopOps.length === 0) {
        pendingShopStart = curStepStart;
        pendingShopFloor = e.floor;
        pendingShopHpBefore = e.hp;
      }
      assert(e.openQuickShop(sid), `${cfg.key}: openQuickShop(${sid}) failed at ${i}`);
      let j = i + 1;
      while (route[j] !== leave) {
        const ch = parseInt(route[j].slice(8), 10);
        assert(e.chooseShopOption(ch), `${cfg.key}: shop choice ${ch} failed at ${j}`);
        pendingShopOps.push([sid, ch]);
        j++;
      }
      e.chooseShopOption(SHOP_META[sid].leaveChoice);
      i = j + 1;
      if (i >= route.length || !route[i].startsWith('shop:')) {
        flushShop(i);
      }
      continue;
    }

    if (pendingShopOps.length > 0) flushShop(i);

    if (a.startsWith('fly:')) {
      assert(e.flyTo(a.slice(4)), `${cfg.key}: fly failed at ${i}`);
      i++;
      continue;
    }
    if (a.startsWith('turn:')) {
      e.turn(a.slice(5));
      i++;
      continue;
    }
    if (a === 'key:49') {
      const [dx, dy] = DIRS[e.dir];
      const tx = e.x + dx, ty = e.y + dy, cf = e.floor;
      assert(e.useKeydoor(e.dir), `${cfg.key}: key:49 failed at ${i}`);
      i++;
      rawSteps.push({
        phase: advancePhase(),
        kind: 'tool',
        major: true,
        startIdx: curStepStart,
        endIdx: i,
        floor: cf,
        x: tx,
        y: ty,
        hpDelta: 0,
        title: `使用【随意门】→ ${gameData.floors[cf].title} (${tx},${ty})`,
        refId: 'keydoor',
        stats: compactStats(e),
      });
      curStepStart = i;
      continue;
    }
    if (a === 'key:50') {
      const [dx, dy] = DIRS[e.dir];
      const tx = e.x + dx, ty = e.y + dy, cf = e.floor;
      const b = e.getBlock(cf, tx, ty);
      const info = e.getBlockInfo(b);
      const ename = gameData.enemies[info.id]?.name || '假公主';
      assert(e.useKnife(e.dir), `${cfg.key}: key:50 failed at ${i}`);
      i++;
      rawSteps.push({
        phase: advancePhase(),
        kind: 'tool',
        major: true,
        startIdx: curStepStart,
        endIdx: i,
        floor: cf,
        x: tx,
        y: ty,
        hpDelta: 0,
        title: `使用【神剑之证】→ ${ename} (${gameData.floors[cf].title} ${tx},${ty})`,
        refId: 'knife',
        stats: compactStats(e),
      });
      curStepStart = i;
      continue;
    }

    if (DIRS[a]) {
      const [dx, dy] = DIRS[a];
      const nx = e.x + dx, ny = e.y + dy, cf = e.floor;
      const b = e.getBlock(cf, nx, ny);
      const info = e.getBlockInfo(b);
      const bid = info.id;
      const cls = info.cls;

      // Check direct NPC shop bump (note: main15(9,1) upgrades Sage Lv2 -> Lv3 at LV>=35 instead of opening keyAcquirer!)
      let shopNpc = SHOP_NPC_COORDS.get(`${cf}:${nx},${ny}`) || null;
      if (cf === 'main2' && nx === 6 && ny === 2 && e.items.pickaxe === 0) shopNpc = 'keyShop';
      if (cf === 'main15' && nx === 9 && ny === 1 && !(e.proofType === 'sage' && e.proofLv === 2 && e.lv >= 35)) shopNpc = 'keyAcquirer';

      if (shopNpc) {
        const hpBefore = e.hp;
        const firstVisit = !e.shopsVisited.has(shopNpc);
        const consumed0 = e.applyRouteAction(route, i);
        assert(consumed0 > 0, `${cfg.key}: shop bump failed at ${i}`);
        i += consumed0;
        const ops = [];
        const leave = `choices:${SHOP_META[shopNpc].leaveChoice}`;
        while (e.activeShop && i < route.length) {
          const tok = route[i];
          const ch = parseInt(tok.slice(8), 10);
          if (tok !== leave) ops.push([shopNpc, ch]);
          const c = e.applyRouteAction(route, i);
          assert(c > 0, `${cfg.key}: shop choice failed at ${i}`);
          i += c;
        }
        const title = firstVisit && ops.length === 0
          ? `解锁 ${SHOP_NAMES[shopNpc]}`
          : (ops.length > 0 ? `访问 ${SHOP_NAMES[shopNpc]}：${summarizeShopOps(ops)}` : `访问 ${SHOP_NAMES[shopNpc]}`);
        rawSteps.push({
          phase: advancePhase(),
          kind: 'shop',
          major: true,
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: e.hp - hpBefore,
          title,
          refId: ops.length > 0 ? '1' : '',
          stats: compactStats(e),
        });
        curStepStart = i;
        continue;
      }

      const hpBefore = e.hp;
      const beforeSnap = cls === 'npcs' ? {
        proof: e.proof, proofType: e.proofType, agi: e.agi,
        items: { pickaxe: e.items.pickaxe }, npcb2times: e.npcb2times,
      } : null;

      const consumed = e.applyRouteAction(route, i);
      assert(consumed > 0, `${cfg.key}: step ${a} failed at ${i} (${cf} ${e.x},${e.y})`);
      i += consumed;
      // Consume immediate dialog choice if triggered
      while (e.activeDialog && i < route.length && route[i].startsWith('choices:')) {
        const dc = e.applyRouteAction(route, i);
        assert(dc > 0, `${cfg.key}: dialog choice failed at ${i}`);
        i += dc;
      }

      if (cls === 'enemys') {
        const en = gameData.enemies[bid];
        const hpD = e.hp - hpBefore;
        rawSteps.push({
          phase: advancePhase(),
          kind: 'battle',
          major: MAJOR_ENEMIES.has(bid) || Math.abs(hpD) >= 2000,
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: hpD,
          title: `击杀【${en?.name || bid}】`,
          refId: bid,
          stats: compactStats(e),
        });
        curStepStart = i;
      } else if (cls === 'items') {
        if (bid === 'superPotion') sawSuperPotion = true;
        if (bid === 'sword5') sawMota9Sword5 = true;
        const iname = gameData.items[bid]?.name || bid;
        const hpD = e.hp - hpBefore;
        rawSteps.push({
          phase: advancePhase(),
          kind: 'item',
          major: MAJOR_ITEMS.has(bid),
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: hpD,
          title: `拾取【${iname}】`,
          refId: bid,
          stats: compactStats(e),
        });
        curStepStart = i;
      } else if (DOOR_NAMES[bid]) {
        rawSteps.push({
          phase: advancePhase(),
          kind: 'door',
          major: bid === 'redDoor' || bid === 'greenDoor' || bid === 'specialDoor',
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: e.hp - hpBefore,
          title: `开启【${DOOR_NAMES[bid]}】`,
          refId: bid,
          stats: compactStats(e),
        });
        curStepStart = i;
      } else if (cls === 'npcs') {
        const title = npcTitle(cf, nx, ny, beforeSnap, e);
        rawSteps.push({
          phase: advancePhase(),
          kind: e.won ? 'victory' : 'npc',
          major: true,
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: e.hp - hpBefore,
          title,
          refId: '',
          stats: compactStats(e),
        });
        curStepStart = i;
      } else if (cf === 'main20' && nx === 6 && ny === 2 && e.removedEvents.has('main20:6,2')) {
        rawSteps.push({
          phase: advancePhase(),
          kind: 'npc',
          major: true,
          startIdx: curStepStart,
          endIdx: i,
          floor: cf,
          x: nx,
          y: ny,
          hpDelta: e.hp - hpBefore,
          title: '触发 20F 假公主剧情',
          refId: '',
          stats: compactStats(e),
        });
        curStepStart = i;
      }
      continue;
    }

    throw new Error(`${cfg.key}: unexpected action ${a} at ${i}`);
  }

  assert.equal(e.won, true, `${cfg.key}: expected won=true`);
  assert.equal(e.hp, cfg.expected.hp, `${cfg.key}: HP mismatch`);
  assert.equal(e.lv, cfg.expected.lv, `${cfg.key}: LV mismatch`);
  assert.equal(e.atk, cfg.expected.atk, `${cfg.key}: ATK mismatch`);
  assert.equal(e.def, cfg.expected.def, `${cfg.key}: DEF mismatch`);
  assert.equal(e.agi, cfg.expected.agi, `${cfg.key}: AGI mismatch`);
  assert.equal(e.ending, cfg.ending, `${cfg.key}: ending mismatch`);

  // Ensure every phase 0..7 has at least 1 step; split phase 6/7 cleanly right before first superPotion if needed
  const phasesOut = [];
  for (const pd of cfg.phaseDefs) {
    const pSteps = rawSteps
      .map((st, idx) => ({ st, idx }))
      .filter((o) => o.st.phase === pd.id);
    assert(pSteps.length > 0, `${cfg.key}: Phase ${pd.id} (${pd.shortTitle}) has 0 steps!`);
    const startStep = pSteps[0].idx;
    const endStep = pSteps[pSteps.length - 1].idx;
    const startAction = rawSteps[startStep].startIdx;
    const startHp = startStep === 0 ? 1000 : rawSteps[startStep - 1].stats[0];
    const endHp = rawSteps[endStep].stats[0];
    phasesOut.push({
      id: pd.id,
      title: pd.title,
      shortTitle: pd.shortTitle,
      subtitle: pd.subtitle,
      summary: pd.summary,
      guardrail: pd.guardrail,
      rules: [],
      startStep,
      endStep,
      startAction,
      startHp,
      endHp,
      stepCount: pSteps.length,
    });
  }

  const rleRoute = encodeRleRoute(route);
  const decoded = decodeRleRoute(rleRoute, gameData.floorIds, SHOP_IDS);
  assert.deepEqual(decoded, route, `${cfg.key}: RLE round-trip failed!`);

  const compactSteps = rawSteps.map((st) => [
    st.phase,
    KIND_IDX.get(st.kind),
    st.major ? 1 : 0,
    st.startIdx,
    st.endIdx,
    FLOOR_IDX.get(st.floor),
    st.x,
    st.y,
    st.hpDelta,
    st.title,
    st.refId,
    st.stats,
  ]);

  const outObj = {
    v: 2,
    meta: {
      emblem: cfg.key,
      emblemName: cfg.name,
      ending: cfg.ending,
      finalHp: e.hp,
      finalLv: e.lv,
      finalAtk: e.atk,
      finalDef: e.def,
      finalAgi: e.agi,
      finalMoney: e.money,
      finalExp: e.exp,
      totalActions: route.length,
      totalSteps: compactSteps.length,
      h5routeChars: h5route.length,
    },
    kindIds: KIND_IDS,
    shopIds: SHOP_IDS,
    rleRoute,
    phases: phasesOut,
    steps: compactSteps,
  };

  const outPath = path.join(dataDir, cfg.outFile);
  const json = JSON.stringify(outObj);
  fs.writeFileSync(outPath, json, 'utf8');
  console.log(`Built ${cfg.outFile} (${(json.length / 1024).toFixed(1)} KB) | ${compactSteps.length} macro-steps | 8 phases | HP=${e.hp.toLocaleString()} | Ending=${e.ending}`);
  for (const p of phasesOut) {
    console.log(`  P${p.id + 1} ${p.shortTitle}: steps ${p.startStep + 1}..${p.endStep + 1} (${p.stepCount}) | HP ${p.startHp.toLocaleString()} -> ${p.endHp.toLocaleString()}`);
  }
}

for (const cfg of EMBLEM_CONFIGS) {
  buildGuide(cfg);
}
