"""Exports data/game_data.json into a compact line-oriented solver-rs/world.dat
so the pure-Rust 24-core optimizer compiles offline with zero external crates
while staying 100% single-source-of-truth with data/game_data.json."""
import json, os

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
GD = json.load(open(os.path.join(ROOT, "data", "game_data.json"), "r", encoding="utf-8"))
OUT = os.path.join(ROOT, "solver-rs", "world.dat")

floor_ids = GD["floorIds"]
floor_idx = {fid: i for i, fid in enumerate(floor_ids)}
enemies_list = sorted(GD["enemies"].keys())
enemy_idx = {eid: i for i, eid in enumerate(enemies_list)}
items_list = sorted(GD["items"].keys())
item_idx = {iid: i for i, iid in enumerate(items_list)}

# Precompute stair destinations and fly destinations identically to sim.py / engine.js!
def resolve_stair(fid, stair_name):
    fl = GD["floors"][fid]
    if fl.get(stair_name):
        return fl[stair_name][0], fl[stair_name][1]
    if fid == "main0" and stair_name == "downFloor":
        return 2, 2
    tnum = 87 if stair_name == "upFloor" else 88
    grid = fl["map"]
    for y in range(13):
        for x in range(13):
            if grid[y][x] == tnum:
                return x, y
    return 255, 255

lines = []
# Header: num_floors num_enemies num_items
lines.append(f"{len(floor_ids)} {len(enemies_list)} {len(items_list)}")

# Values (exact order)
V = GD["values"]
val_keys = [
    "lavaDamage", "poisonDamage", "redPotion", "bluePotion", "greenPotion",
    "redGem", "blueGem", "greenGem", "moneyPocket",
    "sword1", "sword2", "sword3", "sword4", "sword5",
    "shield1", "shield2", "shield3", "shield4", "shield5",
]
lines.append(" ".join(str(int(V[k])) for k in val_keys))

# Floor IDs
lines.append(" ".join(floor_ids))

# Enemies: id hp atk def money exp agi cri sp_mask n value damage notBomb
for eid in enemies_list:
    e = GD["enemies"][eid]
    sp = e.get("special")
    sp_mask = 0
    if isinstance(sp, int) and sp > 0:
        sp_mask |= (1 << sp)
    elif isinstance(sp, list):
        for code in sp:
            if code > 0:
                sp_mask |= (1 << code)
    n_val = int(e.get("n") or 0)
    val = int(e.get("value") or 0)
    dmg = int(e.get("damage") or 0)
    nb = 1 if e.get("notBomb") else 0
    lines.append(
        f"{eid} {e['hp']} {e['atk']} {e['def']} {e['money']} {e['exp']} "
        f"{e['agi']} {e['cri']} {sp_mask} {n_val} {val} {dmg} {nb}"
    )

# Items list
lines.append(" ".join(items_list))

# Blocks (0..359): cls_code (0=empty/terrain, 1=anim, 2=item, 3=npc, 4=enemy) canPass sub_idx id_str
CLS_CODE = {"terrains": 0, "animates": 1, "items": 2, "npcs": 3, "enemys": 4}
lines.append(str(len(GD["blocks"])))
for bnum_s, binfo in sorted(GD["blocks"].items(), key=lambda kv: int(kv[0])):
    bnum = int(bnum_s)
    cls_c = CLS_CODE[binfo["cls"]]
    cp = 1 if binfo["canPass"] else 0
    bid = binfo["id"]
    sub = enemy_idx[bid] if cls_c == 4 else (item_idx[bid] if cls_c == 2 else 65535)
    lines.append(f"{bnum} {cls_c} {cp} {sub} {bid}")

# Floors: canFlyFrom canFlyTo canQuickShop underGround upX upY downX downY flyX flyY
#         then 169 map ints
#         then disabled coords count + pairs
#         then changeFloor count + (x y dest_fid dest_x dest_y)
for fid in floor_ids:
    fl = GD["floors"][fid]
    cff = 1 if fl["canFlyFrom"] else 0
    cft = 1 if fl["canFlyTo"] else 0
    cqs = 1 if fl["canUseQuickShop"] else 0
    ug = 1 if fl["underGround"] else 0
    ux, uy = resolve_stair(fid, "upFloor")
    dx, dy = resolve_stair(fid, "downFloor")
    fp = fl.get("flyPoint")
    fx, fy = (fp[0], fp[1]) if fp else (255, 255)
    lines.append(f"{cff} {cft} {cqs} {ug} {ux} {uy} {dx} {dy} {fx} {fy}")
    flat = [str(fl["map"][y][x]) for y in range(13) for x in range(13)]
    lines.append(" ".join(flat))
    dis = fl.get("disabled") or []
    lines.append(str(len(dis)) + (" " + " ".join(f"{x} {y}" for x, y in dis) if dis else ""))
    cf_entries = []
    for k, cf in (fl.get("changeFloor") or {}).items():
        if not cf or not cf.get("floorId"):
            continue
        sx, sy = map(int, k.split(","))
        tf = cf["floorId"]
        if tf == ":before":
            tf = floor_ids[floor_idx[fid] - 1]
        elif tf == ":next":
            tf = floor_ids[floor_idx[fid] + 1]
        if cf.get("loc"):
            tx, ty = cf["loc"]
        elif cf.get("stair"):
            tx, ty = resolve_stair(tf, cf["stair"])
        else:
            tx, ty = sx, sy
        cf_entries.append(f"{sx} {sy} {floor_idx[tf]} {tx} {ty}")
    lines.append(str(len(cf_entries)) + (" " + " ".join(cf_entries) if cf_entries else ""))

os.makedirs(os.path.dirname(OUT), exist_ok=True)
with open(OUT, "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(lines) + "\n")
print(f"Exported {OUT} ({os.path.getsize(OUT):,d} bytes, {len(floor_ids)} floors, {len(enemies_list)} enemies)")
