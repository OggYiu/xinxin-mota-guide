/** Every word on the page, in Chinese and in English. */
export const TEXT = {
  zh: {
    title: "新新魔塔", under: "木刻版画 · 立体版", tale: ["恶魔踏平了半个王国，又附身于公主，逃进孤岛上的一座高塔。", "许多人进去过，没有一个人回来。", "这一天，来了一个异国的战士。"],
    enter: "进入魔塔", resume: "继续冒险", anew: "重新开始", loading: "正在刻版", other: "EN", otherTitle: "Switch to English",
    how: ["点击地面行走；点击怪物、门和物品即可战斗、开门、拾取", "也可以用方向键或 WASD；滚轮缩放，Tab 看全图，Z 撤销一步"], howTouch: ["轻点地面行走；轻点怪物、门和物品即可战斗、开门、拾取", "双指缩放"],
    floors: { main0: "主塔 入口", main1: "主塔 一层", main2: "主塔 二层" }, plate: { main0: "第一图", main1: "第二图" }, goal: { main0: "推开铁门，找到上楼的楼梯", main1: "找到通往二层的楼梯" },
    hp: "体力", exp: "经验", lv: "等级", atk: "攻击", def: "防御", agi: "敏捷", cri: "暴击", gold: "金币", keys: { yellow: "黄钥匙", blue: "蓝钥匙", red: "红钥匙" },
    enemies: { greenSlime: "绿色史莱姆", redSlime: "红色史莱姆", bat: "蝙蝠", skeleton: "骷髅人", zombie: "僵尸" },
    items: { yellowKey: "黄钥匙", blueKey: "蓝钥匙", redKey: "红钥匙", redGem: "红宝石", blueGem: "蓝宝石", redPotion: "伤药", bluePotion: "高级伤药" },
    gives: { yellowKey: "可开一扇黄门", blueKey: "可开一扇蓝门", redKey: "可开一扇红门", redGem: (n) => `攻击 +${n}`, blueGem: (n) => `防御 +${n}`, redPotion: (n) => `体力 +${n}`, bluePotion: (n) => `体力 +${n}` },
    doors: { yellow: "黄门", blue: "蓝门", red: "红门", gate: "铁门" }, needs: { yellow: "需要一把黄钥匙", blue: "需要一把蓝钥匙", red: "需要一把红钥匙", gate: "推一下就开" }, lacks: { yellow: "没有黄钥匙了", blue: "没有蓝钥匙了", red: "没有红钥匙了" },
    npcs: { man: "老人", woman: "商人" }, talk: "点击交谈", up: "上楼", down: "下楼", upTo: (f) => `上楼：${f}`, downTo: (f) => `下楼：${f}`,
    foe: (e) => `体力 ${e.hp}　攻击 ${e.atk}　防御 ${e.def}`, costs: (n) => (n === 0 ? "打败它不会受伤" : `打败它要失去 ${n} 点体力`), deadly: (n) => `打败它要失去 ${n} 点体力——你会死`, never: "你伤不了它", pays: (g, x) => `金币 +${g}　经验 +${x}`,
    won: (e, n) => `打败了${e}${n ? `，体力 -${n}` : ""}`, got: (i, s) => `得到${i}：${s}`, opened: (d) => `打开了${d}`, weak: "体力不够，现在打不过它", nowhere: "走不过去", undone: "退回了一步", nothing: "没有可以退回的了",
    says: { "main0:6,10": ["勇士", "就是这里了……攻进去！"], "main0:9,2": ["奸商", "又是挑战者吗？希望你能活着回去，嘻嘻嘻嘻……"], "main1:2,2": ["老人", "听说这座塔不止二十层……但是最高只能去到第二十层。真叫人头痛……"], "main1:8,9": ["商人", "你知道什么是“章”吗？塔里有几枚不同的“章”，拿到就能得到有利于战斗的能力。不过要先找懂行的人鉴定！"] },
    next: "继续", map: "全图", undo: "撤销", sound: "声音", again: "重来", full: "全屏", sure: "从头再来？", yes: "重来", no: "算了", flat: "2D 攻略版",
    end: "第一层到此为止", endUnder: "楼梯还在往上，但这几块版只刻到这里。", left: "剩余体力", slain: "打败怪物", steps: "行动次数", moreFlat: "在 2D 版里继续爬塔", broken: "这台设备的浏览器画不出这一页（需要 WebGL 2）。", lost: "有文件没能载入，请刷新再试。",
  },
  en: {
    title: "The Tower", under: "Xinxin Mota as a wood engraving in 3D", tale: ["Demons laid waste to half the kingdom, took hold of the princess and fled into a tower on a lonely island.", "Many went in after her. None came back.", "Then, one day, a warrior came from a foreign land."],
    enter: "Enter the tower", resume: "Go on", anew: "Start again", loading: "Cutting the block", other: "中文", otherTitle: "切换到中文",
    how: ["Click the ground to walk. Click monsters, doors and things to fight, open and take them.", "Or use the arrow keys or WASD. Wheel: zoom. Tab: the whole floor. Z: take a step back."], howTouch: ["Tap the ground to walk. Tap monsters, doors and things to fight, open and take them.", "Pinch to zoom."],
    floors: { main0: "The Gate", main1: "First Floor", main2: "Second Floor" }, plate: { main0: "Plate I", main1: "Plate II" }, goal: { main0: "Open the iron gate and find the stairs.", main1: "Find the stairs to the second floor." },
    hp: "Life", exp: "Experience", lv: "Level", atk: "Attack", def: "Defence", agi: "Agility", cri: "Critical", gold: "Gold", keys: { yellow: "Yellow keys", blue: "Blue keys", red: "Red keys" },
    enemies: { greenSlime: "Green Slime", redSlime: "Red Slime", bat: "Bat", skeleton: "Skeleton", zombie: "Zombie" },
    items: { yellowKey: "Yellow Key", blueKey: "Blue Key", redKey: "Red Key", redGem: "Red Gem", blueGem: "Blue Gem", redPotion: "Red Potion", bluePotion: "Blue Potion" },
    gives: { yellowKey: "opens one yellow door", blueKey: "opens one blue door", redKey: "opens one red door", redGem: (n) => `attack +${n}`, blueGem: (n) => `defence +${n}`, redPotion: (n) => `life +${n}`, bluePotion: (n) => `life +${n}` },
    doors: { yellow: "Yellow Door", blue: "Blue Door", red: "Red Door", gate: "Iron Gate" }, needs: { yellow: "takes one yellow key", blue: "takes one blue key", red: "takes one red key", gate: "not locked" }, lacks: { yellow: "You have no yellow key left.", blue: "You have no blue key left.", red: "You have no red key left." },
    npcs: { man: "Old Man", woman: "Merchant" }, talk: "click to talk", up: "up", down: "down", upTo: (f) => `Up to: ${f}`, downTo: (f) => `Down to: ${f}`,
    foe: (e) => `Life ${e.hp} · Attack ${e.atk} · Defence ${e.def}`, costs: (n) => (n === 0 ? "It cannot hurt you." : `Beating it costs you ${n} life.`), deadly: (n) => `Beating it costs ${n} life. You would die.`, never: "You cannot hurt it.", pays: (g, x) => `Gold +${g} · Experience +${x}`,
    won: (e, n) => `${e} beaten${n ? `, life -${n}` : ""}.`, got: (i, s) => `${i}: ${s}.`, opened: (d) => `${d} opened.`, weak: "You are too weak to beat it now.", nowhere: "There is no way there.", undone: "One step back.", nothing: "Nothing to take back.",
    says: { "main0:6,10": ["Warrior", "So this is the place… In we go!"], "main0:9,2": ["Merchant", "Another challenger? I do hope you come back alive. Hee hee hee hee…"], "main1:2,2": ["Old Man", "They say this tower has more than twenty floors… yet nobody can get beyond the twentieth. It makes my head ache…"], "main1:8,9": ["Merchant", "Do you know what an emblem is? There are several in this tower, and each gives you a power for battle. But first, somebody who knows about them has to look at it!"] },
    next: "Go on", map: "Map", undo: "Undo", sound: "Sound", again: "Restart", full: "Full screen", sure: "Start all over again?", yes: "Start again", no: "Never mind", flat: "2D guide",
    end: "Here ends the first floor", endUnder: "The stairs go on, but no more plates have been cut yet.", left: "Life left", slain: "Monsters beaten", steps: "Moves made", moreFlat: "Climb on in the 2D version", broken: "This browser cannot draw this page (it needs WebGL 2).", lost: "Something could not be loaded. Please reload the page.",
  },
};

let now = "zh";
try { now = localStorage.getItem("tower-language") ?? (navigator.language?.startsWith("zh") ? "zh" : "en"); } catch { /* private window */ }
const asked = new URLSearchParams(location.search).get("lang");
if (asked in TEXT) now = asked;

export const language = () => now;
export const say = () => TEXT[now];
export function speak(which) {
  now = which;
  try { localStorage.setItem("tower-language", which); } catch { /* private window */ }
  document.documentElement.lang = which === "zh" ? "zh-CN" : "en";
}
