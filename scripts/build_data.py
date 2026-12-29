import json, os, re, shutil, sys

SCRATCH = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("XINXIN_SCRATCH", "")
if not SCRATCH or not os.path.isdir(SCRATCH):
    raise SystemExit("Usage: python scripts/build_data.py <path-to-xinxin-sim-scratch-dir>")
sys.path.insert(0, SCRATCH)
import sim

OUT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "data"))
os.makedirs(OUT_DIR, exist_ok=True)

SHOP_NPCS = {
    ("main0", 3, 2): "keyShop",
    ("main3", 4, 8): "moneyShop3F",
    ("main7", 3, 10): "expShop7F",
    ("base5", 10, 8): "moneyShopB5F",
    ("base7", 3, 4): "expShopB7F",
    ("base14", 7, 11): "doorShop",
}

SHOP_NAMES = {
    "moneyShop3F": "3F 金币商店",
    "moneyShopB5F": "B5F 金币商店",
    "expShop7F": "7F 经验商店",
    "expShopB7F": "B7F 经验商店",
    "keyShop": "盗贼钥匙店",
    "keyAcquirer": "钥匙收购商",
    "doorShop": "B14F 随意门商店",
}

SHOP_CHOICE_NAMES = {
    "moneyShop3F": {0: "体力+500", 1: "攻击+3", 2: "防御+3"},
    "moneyShopB5F": {0: "体力+800", 1: "攻击+6", 2: "防御+6"},
    "expShop7F": {0: "等级+1", 1: "攻击+1", 2: "防御+2"},
    "expShopB7F": {0: "等级+3", 1: "攻击+3", 2: "防御+5"},
    "keyShop": {0: "黄钥匙", 1: "蓝钥匙"},
    "keyAcquirer": {0: "卖黄钥匙", 1: "卖蓝钥匙", 2: "卖红钥匙"},
    "doorShop": {0: "随意门"},
}

DOOR_NAMES = {
    "yellowDoor": "黄门",
    "blueDoor": "蓝门",
    "redDoor": "红门",
    "greenDoor": "绿花门",
    "steelDoor": "铁门",
    "specialDoor": "机关门",
}

MAJOR_ITEMS = {
    "sword1", "sword2", "sword3", "sword4", "sword5",
    "shield1", "shield2", "shield3", "shield4", "shield5",
    "pickaxe", "fly", "magicKey", "shoes", "magic_amulet",
    "knife", "superPotion", "proof_sage", "proof_brave", "proof_tyrant",
    "Lvupfly", "greenGem", "greenKey", "bigKey",
}

MAJOR_ENEMIES = {
    "badPrincess", "octopus", "badHero", "magicDragon",
    "redKing", "blackMagician", "E336", "vamp",
    "yellowKing", "soldier", "redKnight", "whiteGhost",
    "redSwordsman", "redGuard", "poisonBat", "poisonZombie", "darkKnight",
}


def clean_mota_text(text: str) -> str:
    # Replace ${flags.臸娥语==1?'...':'CLEAN'} -> CLEAN
    text = re.sub(r"\$\{flags\.[^}]*?'[^']*'\s*:\s*'([^']*)'\}", r"\1", text)
    text = re.sub(r"\t\[[^\]]*\]", "", text)
    return text.strip()


def extract_npc_hints():
    hints = {}
    for fid in sim.FLOOR_IDS:
        fl = sim.RAW_FLOORS[fid]
        for k, ev in (fl.get("events") or {}).items():
            if not isinstance(ev, list):
                continue
            lines = []
            for item in ev:
                if isinstance(item, str):
                    c = clean_mota_text(item)
                    if c:
                        lines.append(c)
                elif isinstance(item, dict) and isinstance(item.get("text"), str):
                    c = clean_mota_text(item["text"])
                    if c:
                        lines.append(c)
            if lines:
                hints[f"{fid}:{k}"] = "\n".join(lines[:3])
    return hints


def apply_shop_choice(s: sim.GameState, sid: str, ch: int):
    if sid == "moneyShop3F":
        cost = 20 + s.shop_3f_times
        assert s.money >= cost
        s.money -= cost
        s.shop_3f_times += 1
        if ch == 0: s.hp += 500
        elif ch == 1: s.atk += 3
        elif ch == 2: s.def_ += 3
    elif sid == "moneyShopB5F":
        cost = 50 + 2 * s.shop_b5f_times
        assert s.money >= cost
        s.money -= cost
        s.shop_b5f_times += 1
        if ch == 0: s.hp += 800
        elif ch == 1: s.atk += 6
        elif ch == 2: s.def_ += 6
    elif sid == "expShop7F":
        if ch == 0:
            assert s.exp >= 70; s.exp -= 70; s.lv += 1; s.hp += 250; s.atk += 3; s.def_ += 3
        elif ch == 1:
            assert s.exp >= 20; s.exp -= 20; s.atk += 1
        elif ch == 2:
            assert s.exp >= 20; s.exp -= 20; s.def_ += 2
    elif sid == "expShopB7F":
        if ch == 0:
            assert s.exp >= 190; s.exp -= 190; s.lv += 3; s.hp += 600; s.atk += 10; s.def_ += 10
        elif ch == 1:
            assert s.exp >= 50; s.exp -= 50; s.atk += 3
        elif ch == 2:
            assert s.exp >= 50; s.exp -= 50; s.def_ += 5
    elif sid == "keyShop":
        if ch == 0:
            assert s.money >= 20; s.money -= 20; s.items["yellowKey"] += 1
        elif ch == 1:
            assert s.money >= 80; s.money -= 80; s.items["blueKey"] += 1
    elif sid == "keyAcquirer":
        if ch == 0:
            assert s.items["yellowKey"] >= 1; s.items["yellowKey"] -= 1; s.money += 10
        elif ch == 1:
            assert s.items["blueKey"] >= 1; s.items["blueKey"] -= 1; s.money += 40
        elif ch == 2:
            assert s.items["redKey"] >= 1; s.items["redKey"] -= 1; s.money += 500
    elif sid == "doorShop":
        if ch == 0:
            assert s.money >= 150; s.money -= 150; s.items["keydoor"] += 1
    else:
        raise RuntimeError(f"Unknown shop {sid}")


def shop_leave_choice(sid: str) -> int:
    if sid == "keyAcquirer": return 3
    if sid == "doorShop": return 1
    return -1


def compact_stats(s: sim.GameState):
    return {
        "lv": s.lv,
        "hp": s.hp,
        "atk": s.atk,
        "def": s.def_,
        "agi": s.agi,
        "ac": s.atkCritical,
        "dc": s.defCritical,
        "money": s.money,
        "exp": s.exp,
        "yk": s.items["yellowKey"],
        "bk": s.items["blueKey"],
        "rk": s.items["redKey"],
        "gk": s.items["greenKey"],
        "kd": s.items["keydoor"],
        "kn": s.items["knife"],
        "plv": s.proof_lv,
        "poison": s.poison,
        "weak": s.weak,
    }


def floor_title(fid: str) -> str:
    return sim.RAW_FLOORS[fid].get("title", fid).replace("  ", " ").strip()


def npc_desc(fid: str, x: int, y: int, s_before: sim.GameState, s_after: sim.GameState) -> str:
    if fid == "main2" and (x, y) == (6, 2) and s_before.items["pickaxe"] > 0:
        return "交还锄头给盗贼 → 开启 main0 (2,2) 地下通道"
    if fid == "main4" and (x, y) == (7, 4):
        return "花 $15 回复 +200 体力"
    if fid == "main5" and (x, y) == (6, 11):
        return "与 5F 神秘老人对话"
    if fid == "main5" and (x, y) == (8, 1):
        return "花 $40 购买两颗红宝石 (+4 攻击)"
    if fid == "main8" and (x, y) == (10, 8):
        return "领取黄金色羽根 (楼层传送器)"
    if fid == "main14" and (x, y) == (2, 1):
        if s_after.proof_lv == 1:
            return "鉴定【贤者之证 Lv1】(敏捷 +5 → 10)"
        return "与 14F 鉴定老人初次对话"
    if fid == "main15" and (x, y) == (9, 1) and s_after.proof_lv == 3:
        return "升级【贤者之证 Lv3】(LV≥35 达成！)"
    if fid == "MOTA5" and (x, y) == (6, 10):
        return "触发魔塔5F【自己】Boss 战"
    if fid == "base2" and (x, y) == (6, 6):
        if s_after.npcb2times == 1:
            return "向 B2F 仙子领取【神秘之钥】"
        return "向 B2F 仙子展示贤者之证 → 开启 B3F 阶梯"
    if fid == "base7" and (x, y) == (4, 8):
        return "向 B7F 老人领取【10×随意门】"
    if fid == "base7" and (x, y) == (11, 9) and s_after.proof_lv == 2:
        return "升级【贤者之证 Lv2】(LV≥20)"
    if fid == "base9" and (x, y) == (1, 1):
        return "向 B9F 医生花 $100 解毒"
    if fid == "base16" and (x, y) == (1, 7):
        return "购买魔法护符 ($700)"
    if fid == "base17" and (x, y) == (1, 11):
        return "向 B17F 商人打听 10F 密道"
    if fid == "base18" and (x, y) == (4, 8):
        return "向 B18F 商人确认 10F 密道开关"
    if fid == "MOTA8" and (x, y) == (6, 1):
        return "救出真公主 → 贤者之证（最高血量）通关！"
    if fid == "MOTA7" and (x, y) == (11, 1):
        return "拾取【加速之翼】(敏捷 +3 → 14)"
    if fid == "base24" and (x, y) == (1, 11):
        return "拾取【加速之翼】(敏捷 +3 → 19)"
    return f"与 {floor_title(fid)} ({x},{y}) NPC 对话"


def export_game_data():
    used_blocks = set()
    floors_out = {}
    for fid in sim.FLOOR_IDS:
        fl = sim.RAW_FLOORS[fid]
        grid = [list(row) for row in fl["map"]]
        if fid == "base13":
            grid[1][1] = 33  # Speedy mode: cross -> greenPotion
        for row in grid:
            for b in row:
                if b != 0:
                    used_blocks.add(b)
        disabled = []
        for k, ev in (fl.get("events") or {}).items():
            if isinstance(ev, dict) and ev.get("enable") is False:
                x, y = map(int, k.split(","))
                disabled.append([x, y])
        floors_out[fid] = {
            "id": fid,
            "title": floor_title(fid),
            "name": fl.get("name", fid),
            "map": grid,
            "disabled": disabled,
            "canFlyFrom": bool(fl.get("canFlyFrom", True)),
            "canFlyTo": bool(fl.get("canFlyTo", True)),
            "canUseQuickShop": fl.get("canUseQuickShop", True) is not False,
            "underGround": bool(fl.get("underGround", False)),
            "upFloor": fl.get("upFloor"),
            "downFloor": fl.get("downFloor"),
            "flyPoint": fl.get("flyPoint"),
            "changeFloor": fl.get("changeFloor") or {},
        }

    # Add dynamically spawned block numbers
    used_blocks.update([16, 21, 22, 27, 28, 31, 33, 47, 88, 168, 201, 212, 225, 241, 251])

    blocks_out = {}
    used_enemies = set()
    used_items = set()
    for b in sorted(used_blocks):
        info = sim.BLOCK_INFO.get(b)
        if not info:
            continue
        blocks_out[str(b)] = {
            "id": info["id"],
            "cls": info["cls"],
            "canPass": bool(info.get("canPass", False)),
            "name": info.get("name", ""),
        }
        if info["cls"] == "enemys":
            used_enemies.add(info["id"])
        elif info["cls"] == "items":
            used_items.add(info["id"])

    # Include inventory items that don't sit on map tiles directly
    used_items.update(["book", "fly", "magicKey", "keydoor", "I337", "magic_amulet", "cross", "knife",
                       "yellowKey", "blueKey", "redKey", "greenKey", "pickaxe", "shoes",
                       "proof_sage", "proof_brave", "proof_tyrant"])

    enemies_out = {}
    for eid in sorted(used_enemies):
        e = sim.ENEMYS[eid]
        enemies_out[eid] = {
            "id": eid,
            "name": e.get("name") or eid,
            "hp": int(e["hp"]),
            "atk": int(e["atk"]),
            "def": int(e["def"]),
            "money": int(e.get("money", 0)),
            "exp": int(e.get("exp", 0)),
            "agi": int(e.get("agi", 0)),
            "cri": int(e.get("cri", 0)),
            "special": e.get("special"),
            "n": e.get("n"),
            "value": e.get("value"),
            "damage": e.get("damage"),
            "notBomb": bool(e.get("notBomb", False)),
            "bigImage": bool(e.get("bigImage")),
        }

    items_out = {}
    for iid in sorted(used_items):
        it = sim.ITEMS.get(iid, {})
        items_out[iid] = {
            "id": iid,
            "name": it.get("name", iid),
            "cls": it.get("cls", "items"),
            "text": it.get("text", ""),
        }

    game_data = {
        "floorIds": sim.FLOOR_IDS,
        "floors": floors_out,
        "blocks": blocks_out,
        "enemies": enemies_out,
        "items": items_out,
        "values": sim.VALUES,
        "npcHints": extract_npc_hints(),
    }

    out_path = os.path.join(OUT_DIR, "game_data.json")
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(game_data, f, ensure_ascii=False, separators=(",", ":"))
    print(f"Wrote {out_path} ({os.path.getsize(out_path):,d} bytes)")
    return game_data


# Phase definitions anchored by exact action indices in route_optimal.json
PHASE_DEFS = [
    {
        "id": 0,
        "startAction": 1,
        "title": "阶段 1 · 主塔开荒与假公主",
        "shortTitle": "主塔开荒",
        "subtitle": "main0 → main20 假公主 & 锄头",
        "summary": "速通 15F 解锁钥匙收购商，优先拉高防御无伤清红蝙蝠，取 18F 长剑，击败 20F 假公主夺回锄头。",
        "guardrail": "0 次 7F 经验买攻；全程压攻 ≤ 246 保留后期贤者吸蓝骑士空间",
        "rules": {"maxAtk": 246},
    },
    {
        "id": 1,
        "startAction": 3539,
        "title": "阶段 2 · 密道取证：贤者 Lv1",
        "shortTitle": "贤者 Lv1",
        "subtitle": "B2F 神秘之钥 → 魔塔 5F 贤者之证",
        "summary": "归还锄头开启地下通道，拿神秘之钥，击败 15F 大章鱼并解除衰弱，闯过魔塔 1~5F 取【贤者之证】，14F 鉴定达成 Lv1（敏捷=10）。",
        "guardrail": "取证与打自己前压攻 ≤ 246，确保地下铁骑士可零伤吸血",
        "rules": {"maxAtk": 246},
    },
    {
        "id": 2,
        "startAction": 4197,
        "title": "阶段 3 · 地下速攀：B5F/B7F 与贤者 Lv2",
        "shortTitle": "贤者 Lv2",
        "subtitle": "解锁 B5F/B7F 商店 → 宝石剑 → 贤者 Lv2",
        "summary": "解锁 B5F 金币商店与 B7F 经验商店（190 EXP 换 3 级 +10攻/+10防/+600血），取 B7F 宝石剑与 10×随意门，进魔塔 6F 提速至敏捷 11，升至 20 级以上在 B7F 升级贤者 Lv2。",
        "guardrail": "经验集中用于 B7F 升 3 级；尽量保留红钥匙与高收益蓝门",
        "rules": {"maxAtk": 501},
    },
    {
        "id": 3,
        "startAction": 6177,
        "title": "阶段 4 · 贤者 Lv3 与灵骷髅兵大收割",
        "shortTitle": "灵骷髅收割",
        "subtitle": "升级贤者 Lv3 → 13 只灵骷髅兵 → 魔塔 7F (AGI=15)",
        "summary": "抵达 B14F 随意门商店并冲到 LV=35，在清 B15F 灵骷髅兵前先回 15F 升级【贤者 Lv3】！随后以攻 ≤ 561、防 601~622 窗口收割全部 13 只灵骷髅兵（每只回血 +25,298！），取灵光剑并进魔塔 7F 提速至敏捷 15。",
        "guardrail": "严守攻 ≤ 561、防 ∈ [601, 622] 直至 13 只灵骷髅兵全部吸完（取灵光剑后解锁）",
        "rules": {"maxAtkBeforeSword4": 561, "minDefSoldier": 601, "maxDefSoldier": 622},
    },
    {
        "id": 4,
        "startAction": 6965,
        "title": "阶段 5 · 近卫骑士 · 水银人 · 巨龙与神剑",
        "shortTitle": "巨龙与神剑",
        "subtitle": "近卫骑士 → 水银人 → B10F 巨龙 → 5×神剑之证",
        "summary": "先在攻 ≤ 650、防 737~757 窗口收割近卫骑士，再调至攻 ≤ 668、防 802~822 狂吸 28 只水银人，最后拉防至 891（保持攻 ≤ 668）吸干 B10F 巨龙，夺取 5 把【神剑之证】！",
        "guardrail": "严守攻 ≤ 668 直至 B10F 巨龙阵亡，保证巨龙 1 伤长回合巨量回血！",
        "rules": {"maxAtk": 668},
    },
    {
        "id": 5,
        "startAction": 7584,
        "title": "阶段 6 · 剑王 · 高级守卫与 B24 提速",
        "shortTitle": "剑王与提速",
        "subtitle": "5×神剑破关 → AGI=16 剑王/高守 → 圣光盾 → AGI=19",
        "summary": "巧用 5 次神剑之证打通 B20~B22 关键阻挡怪；精确控攻 760~770、防 893~914，先拿 B14F 绿宝石到敏捷 16，一举收割 15 只剑王与 14 只高级守卫（暴涨 340 万血！），再取 B15F 圣光十字盾与 B24F 加速之翼达成敏捷 19。",
        "guardrail": "剑王/高守阶段严守攻 ∈ [760, 770]、防 ∈ [893, 914]；过 B23 铁怪后攻 ≤ 930",
        "rules": {"maxAtk": 930},
    },
    {
        "id": 6,
        "startAction": 8767,
        "title": "阶段 7 · 毒怪 · 灵武士 · 魔塔 10F 与毒龙",
        "shortTitle": "毒龙收割",
        "subtitle": "毒蝙蝠 → 毒丧尸 → 攻=931 灵武士 → 勇者盾 → 毒龙 & 勇者剑",
        "summary": "利用“中毒免疫衰弱”机制全收毒蝙蝠与毒丧尸；用 B7F+3F 精确对齐 攻=931（0 次 7F 买攻！），拿 B23 绿宝石满敏捷 20，收割全部灵武士与大魔王；闯魔塔 10F 取勇者之盾，拉防至 1400 后在攻=931 下狂吸魔塔 9F【毒龙 (+18.2万)】并夺取勇者之剑！",
        "guardrail": "拿勇者之剑前必须死锁 攻 = 931（防先 1118 灵武士，再 1400 毒龙），切勿提前吃多余红宝石！",
        "rules": {"exactAtkBeforeSword5": 931},
    },
    {
        "id": 7,
        "startAction": 10505,
        "title": "阶段 8 · 双倍圣水 ×4 · 魔王格勒第 · 真结局",
        "shortTitle": "终局 3893万",
        "subtitle": "清尾与边际最优加点 → 双圣水 ×4 → 魔王格勒第 → 魔塔 8F 通关",
        "summary": "清空全塔残余资源与红钥匙变现，按 3F(161次)/B5F(156次) 边际平衡买足攻防与体力，在喝圣水前榨干最后一块金币！连续喝下 B18F 与魔塔 7F 两瓶圣水血量 ×4（突破 3,841 万！），直闯 B25F 吸干魔王·格勒第（+51.7万），用残余神剑+随意门踏入魔塔 8F 达成 38,931,109 HP 真结局！",
        "guardrail": "双圣水必须留到全部加点买血之后再喝；战魔王前保持 攻 ∈ [1050, 1198]、防 ≤ 1503",
        "rules": {"minAtk": 1049, "maxAtk": 1198, "maxDef": 1503},
    },
]


def get_phase_for_action(act_idx: int) -> int:
    pid = 0
    for p in PHASE_DEFS:
        if act_idx >= p["startAction"]:
            pid = p["id"]
    return pid


def compile_guide():
    route_src = os.path.join(SCRATCH, "route_optimal.json")
    h5_src = os.path.join(SCRATCH, "route_optimal.h5route")
    shutil.copyfile(route_src, os.path.join(OUT_DIR, "route_optimal.json"))
    shutil.copyfile(h5_src, os.path.join(OUT_DIR, "route_optimal.h5route"))

    route = json.load(open(route_src, "r", encoding="utf-8"))
    s = sim.GameState()
    assert route[0] == "choices:1"

    steps = []
    cur_step_start = 1
    i = 1

    # Helper: format a shop batch
    def summarize_shop_ops(ops):
        # ops: list of (shop_id, choice_idx)
        from collections import Counter, OrderedDict
        by_shop = OrderedDict()
        for sid, ch in ops:
            by_shop.setdefault(sid, Counter())[ch] += 1
        parts = []
        for sid, cnt in by_shop.items():
            cnames = SHOP_CHOICE_NAMES[sid]
            sub = "、".join(f"{n}×{cnames[ch]}" for ch, n in cnt.items())
            parts.append(f"{SHOP_NAMES[sid]}：{sub}")
        return "；".join(parts)

    pending_shop_ops = []
    pending_shop_start = None
    pending_shop_floor = None
    pending_shop_hp_before = None
    pending_shop_stats_before = None

    def flush_shop(end_idx):
        nonlocal pending_shop_ops, pending_shop_start, cur_step_start
        if not pending_shop_ops:
            return
        label = summarize_shop_ops(pending_shop_ops)
        hp_delta = s.hp - pending_shop_hp_before
        atk_d = s.atk - pending_shop_stats_before["atk"]
        def_d = s.def_ - pending_shop_stats_before["def"]
        lv_d = s.lv - pending_shop_stats_before["lv"]
        detail_parts = []
        if lv_d: detail_parts.append(f"LV+{lv_d}")
        if atk_d: detail_parts.append(f"ATK+{atk_d}")
        if def_d: detail_parts.append(f"DEF+{def_d}")
        if hp_delta: detail_parts.append(f"HP{hp_delta:+,d}")
        steps.append({
            "id": len(steps),
            "phase": get_phase_for_action(pending_shop_start),
            "kind": "shop",
            "major": len(pending_shop_ops) >= 3 or lv_d > 0 or any(sid == "doorShop" for sid, _ in pending_shop_ops),
            "startIdx": pending_shop_start,
            "endIdx": end_idx,
            "floor": pending_shop_floor,
            "x": s.x,
            "y": s.y,
            "title": label,
            "detail": " · ".join(detail_parts) if detail_parts else "交易完成",
            "hpDelta": hp_delta,
            "stats": compact_stats(s),
            "shopOps": [[sid, ch] for sid, ch in pending_shop_ops],
        })
        pending_shop_ops = []
        pending_shop_start = None
        cur_step_start = end_idx

    while i < len(route):
        a = route[i]

        # If a quickShop transaction continues back-to-back, merge into pending_shop_ops
        if a.startswith("shop:"):
            sid = a[5:]
            j = i + 1
            leave = f"choices:{shop_leave_choice(sid)}"
            if not pending_shop_ops:
                pending_shop_start = cur_step_start
                pending_shop_floor = s.floor
                pending_shop_hp_before = s.hp
                pending_shop_stats_before = compact_stats(s)
            while route[j] != leave:
                ch = int(route[j].split(":")[1])
                apply_shop_choice(s, sid, ch)
                pending_shop_ops.append((sid, ch))
                j += 1
            i = j + 1
            # Peek if next action is also shop: — if not, flush!
            if i >= len(route) or not route[i].startswith("shop:"):
                flush_shop(i)
            continue

        # Flush any shop if somehow still pending
        if pending_shop_ops:
            flush_shop(i)

        if a.startswith("fly:"):
            s.fly_to(a[4:])
            i += 1
            continue

        if a.startswith("turn:"):
            s.turn(a[5:])
            i += 1
            continue

        if a == "key:49":
            dx, dy = sim.DIRS[s.dir]
            tx, ty = s.x + dx, s.y + dy
            cur_f = s.floor
            s.use_keydoor(s.dir)
            i += 1
            steps.append({
                "id": len(steps),
                "phase": get_phase_for_action(cur_step_start),
                "kind": "tool",
                "major": True,
                "startIdx": cur_step_start,
                "endIdx": i,
                "floor": cur_f,
                "x": tx,
                "y": ty,
                "tool": "keydoor",
                "title": f"使用【随意门】→ {floor_title(cur_f)} ({tx},{ty})",
                "detail": f"将暗墙/熔岩转为黄门（剩余 {s.items['keydoor']} 个）",
                "hpDelta": 0,
                "stats": compact_stats(s),
            })
            cur_step_start = i
            continue

        if a == "key:50":
            dx, dy = sim.DIRS[s.dir]
            tx, ty = s.x + dx, s.y + dy
            cur_f = s.floor
            b = s.get_block(cur_f, tx, ty)
            bid = sim.BLOCK_INFO.get(b, {}).get("id", "enemy")
            ename = sim.ENEMYS[bid]["name"] if bid in sim.ENEMYS else "假公主"
            s.use_knife(s.dir)
            i += 1
            steps.append({
                "id": len(steps),
                "phase": get_phase_for_action(cur_step_start),
                "kind": "tool",
                "major": True,
                "startIdx": cur_step_start,
                "endIdx": i,
                "floor": cur_f,
                "x": tx,
                "y": ty,
                "tool": "knife",
                "title": f"使用【神剑之证】→ {ename} ({floor_title(cur_f)} {tx},{ty})",
                "detail": f"将其变为绿色史莱姆（剩余神剑 {s.items['knife']}）",
                "hpDelta": 0,
                "stats": compact_stats(s),
            })
            cur_step_start = i
            continue

        if a in ("up", "down", "left", "right"):
            dx, dy = sim.DIRS[a]
            nx, ny = s.x + dx, s.y + dy
            cur_f = s.floor
            b = s.get_block(cur_f, nx, ny)
            info = sim.BLOCK_INFO.get(b, {"cls": "terrains", "id": "none"})
            bid = info["id"]
            cls = info["cls"]

            # Direct shop NPC bump
            shop_npc = SHOP_NPCS.get((cur_f, nx, ny))
            if cur_f == "main2" and (nx, ny) == (6, 2) and s.items["pickaxe"] == 0:
                shop_npc = "keyShop"
            if cur_f == "main15" and (nx, ny) == (9, 1) and not (s.proof_type == "sage" and s.proof_lv == 2 and s.lv >= 35):
                shop_npc = "keyAcquirer"

            if shop_npc:
                hp_before = s.hp
                first_visit = shop_npc not in s.shops_visited
                s.dir = a
                s.shops_visited.add(shop_npc)
                j = i + 1
                leave = f"choices:{shop_leave_choice(shop_npc)}"
                ops = []
                while route[j] != leave:
                    ch = int(route[j].split(":")[1])
                    apply_shop_choice(s, shop_npc, ch)
                    ops.append((shop_npc, ch))
                    j += 1
                i = j + 1
                title = f"解锁 {SHOP_NAMES[shop_npc]}" if first_visit and not ops else (
                    f"访问 {SHOP_NAMES[shop_npc]}：{summarize_shop_ops(ops)}" if ops else f"访问 {SHOP_NAMES[shop_npc]}"
                )
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "shop",
                    "major": True,
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "title": title,
                    "detail": f"{floor_title(cur_f)} ({nx},{ny}) · 开启快捷商店" if first_visit else f"{floor_title(cur_f)} ({nx},{ny})",
                    "hpDelta": s.hp - hp_before,
                    "stats": compact_stats(s),
                    "shopOps": [[sid, ch] for sid, ch in ops],
                })
                cur_step_start = i
                continue

            hp_before = s.hp
            s_before_copy = s.clone() if cls == "npcs" else None
            ignore_stairs = (i + 1 < len(route) and route[i + 1] == "no")
            pre_rlen = len(s.route)
            s._step_cost_and_trigger(nx, ny, a, ignore_stairs=ignore_stairs)
            added = s.route[pre_rlen:]
            for k, act in enumerate(added):
                assert route[i + k] == act, f"Replay mismatch at {i+k}"
            i += len(added)

            # Decide if this step terminates a macro-step
            if cls == "enemys":
                e = sim.ENEMYS[bid]
                hp_d = s.hp - hp_before
                ename = e.get("name") or bid
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "battle",
                    "major": bid in MAJOR_ENEMIES or abs(hp_d) >= 5000,
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "enemyId": bid,
                    "title": f"击杀【{ename}】",
                    "detail": f"{floor_title(cur_f)} ({nx},{ny}) · HP {hp_d:+,d} · +${e.get('money',0)} / +{e.get('exp',0)} EXP",
                    "hpDelta": hp_d,
                    "stats": compact_stats(s),
                })
                cur_step_start = i
            elif cls == "items":
                iname = sim.ITEMS.get(bid, {}).get("name", bid)
                hp_d = s.hp - hp_before
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "item",
                    "major": bid in MAJOR_ITEMS,
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "itemId": bid,
                    "title": f"拾取【{iname}】",
                    "detail": f"{floor_title(cur_f)} ({nx},{ny})" + (f" · HP {hp_d:+,d}" if hp_d else ""),
                    "hpDelta": hp_d,
                    "stats": compact_stats(s),
                })
                cur_step_start = i
            elif bid in DOOR_NAMES:
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "door",
                    "major": bid in ("redDoor", "greenDoor", "specialDoor"),
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "doorId": bid,
                    "title": f"开启【{DOOR_NAMES[bid]}】",
                    "detail": f"{floor_title(cur_f)} ({nx},{ny})",
                    "hpDelta": s.hp - hp_before,
                    "stats": compact_stats(s),
                })
                cur_step_start = i
            elif cls == "npcs":
                desc = npc_desc(cur_f, nx, ny, s_before_copy, s)
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "victory" if s.won else "npc",
                    "major": True,
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "title": desc,
                    "detail": f"{floor_title(cur_f)} ({nx},{ny})",
                    "hpDelta": s.hp - hp_before,
                    "stats": compact_stats(s),
                })
                cur_step_start = i
            elif cur_f == "main20" and (nx, ny) == (6, 2) and (cur_f, 6, 2) in s.removed_events:
                steps.append({
                    "id": len(steps),
                    "phase": get_phase_for_action(cur_step_start),
                    "kind": "npc",
                    "major": True,
                    "startIdx": cur_step_start,
                    "endIdx": i,
                    "floor": cur_f,
                    "x": nx,
                    "y": ny,
                    "title": "触发 20F 假公主剧情",
                    "detail": "主塔 20F (6,2) → 假公主现身！",
                    "hpDelta": s.hp - hp_before,
                    "stats": compact_stats(s),
                })
                cur_step_start = i
            # Empty walk / stair / flower portal continues accumulating into the next meaningful interaction!
            continue

        raise RuntimeError(f"Unexpected action {a} at {i}")

    assert s.hp == 38931109 and s.lv == 72 and s.atk == 1052 and s.def_ == 1465 and s.agi == 20 and s.won

    # Compute phase startStep / endStep and exact startActionIdx
    phases_out = []
    for p in PHASE_DEFS:
        p_steps = [st for st in steps if st["phase"] == p["id"]]
        start_step = p_steps[0]["id"]
        end_step = p_steps[-1]["id"]
        # startActionIdx is the exact action index at the start of start_step!
        start_action = steps[start_step]["startIdx"]
        start_hp = 1000 if start_step == 0 else steps[start_step - 1]["stats"]["hp"]
        end_hp = steps[end_step]["stats"]["hp"]
        phases_out.append({
            "id": p["id"],
            "title": p["title"],
            "shortTitle": p["shortTitle"],
            "subtitle": p["subtitle"],
            "summary": p["summary"],
            "guardrail": p["guardrail"],
            "rules": p["rules"],
            "startStep": start_step,
            "endStep": end_step,
            "startAction": start_action,
            "startHp": start_hp,
            "endHp": end_hp,
            "stepCount": len(p_steps),
        })

    SHOP_IDS = ["moneyShop3F", "moneyShopB5F", "expShop7F", "expShopB7F", "keyShop", "keyAcquirer", "doorShop"]
    SHOP_IDX = {sid: idx for idx, sid in enumerate(SHOP_IDS)}
    KIND_IDS = ["battle", "item", "shop", "door", "tool", "npc", "victory"]
    KIND_IDX = {k: idx for idx, k in enumerate(KIND_IDS)}
    DIR_CHAR = {"up": "u", "down": "d", "left": "l", "right": "r"}

    # Encode route_optimal.json into ultra-compact RLE string (~14 KB vs 96.6 KB!)
    tokens = []
    ri = 0
    while ri < len(route):
        act = route[ri]
        if act in DIR_CHAR:
            ch = DIR_CHAR[act]
            run = 1
            while ri + run < len(route) and route[ri + run] == act:
                run += 1
            tokens.append(ch if run == 1 else f"{ch}{run}")
            ri += run
            continue
        if act.startswith("choices:"):
            tokens.append("c" + act[8:])
        elif act.startswith("fly:"):
            tokens.append("f" + str(sim.FLOOR_IDX[act[4:]]))
        elif act.startswith("shop:"):
            tokens.append("s" + str(SHOP_IDX[act[5:]]))
        elif act.startswith("turn:"):
            tokens.append("t" + DIR_CHAR[act[5:]])
        elif act == "key:49":
            tokens.append("k1")
        elif act == "key:50":
            tokens.append("k2")
        elif act == "no":
            tokens.append("n")
        else:
            raise RuntimeError(f"Unknown action for RLE: {act}")
        ri += 1
    rle_route = ",".join(tokens)

    # Compact step tuples:
    # [phase, kindIdx, major01, startIdx, endIdx, floorIdx, x, y, hpDelta, title, refId, [hp, lv, atk, def, agi, money, exp, plv, yk, bk, rk, kd]]
    compact_steps = []
    for st in steps:
        es = st["stats"]
        ref_id = st.get("enemyId") or st.get("itemId") or st.get("doorId") or st.get("tool") or (
            "1" if st.get("shopOps") else ""
        )
        compact_steps.append([
            st["phase"],
            KIND_IDX[st["kind"]],
            1 if st["major"] else 0,
            st["startIdx"],
            st["endIdx"],
            sim.FLOOR_IDX[st["floor"]],
            st["x"],
            st["y"],
            st["hpDelta"],
            st["title"],
            ref_id,
            [es["hp"], es["lv"], es["atk"], es["def"], es["agi"], es["money"], es["exp"], es["plv"], es["yk"], es["bk"], es["rk"], es["kd"]],
        ])

    guide_data = {
        "v": 2,
        "meta": {
            "finalHp": s.hp,
            "finalLv": s.lv,
            "finalAtk": s.atk,
            "finalDef": s.def_,
            "finalAgi": s.agi,
            "finalMoney": s.money,
            "finalExp": s.exp,
            "routeLen": len(route),
            "stepCount": len(steps),
            "majorCount": sum(1 for st in steps if st["major"]),
        },
        "shopIds": SHOP_IDS,
        "kindIds": KIND_IDS,
        "rleRoute": rle_route,
        "phases": phases_out,
        "steps": compact_steps,
    }

    out_path = os.path.join(OUT_DIR, "guide_steps.json")
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(guide_data, f, ensure_ascii=False, separators=(",", ":"))
    print(f"Wrote {out_path} ({os.path.getsize(out_path):,d} bytes, rleRoute={len(rle_route):,d} bytes)")
    print(f"Total macro-steps: {len(steps)} (major milestones: {guide_data['meta']['majorCount']})")
    for p in phases_out:
        print(f"  P{p['id']+1} [{p['startStep']:4d}..{p['endStep']:4d}] ({p['stepCount']:3d} steps, act={p['startAction']:5d}) | {p['startHp']:10,d} -> {p['endHp']:10,d} HP | {p['title']}")


if __name__ == "__main__":
    export_game_data()
    compile_guide()
