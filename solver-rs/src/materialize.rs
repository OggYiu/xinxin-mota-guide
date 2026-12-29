// Exact 0-HP Grid Materializer
// Replays a winning abstract GraphAct plan (discovered on the 577-region Region-Event Graph at 6,600+ games/sec!)
// onto the exact 57-floor 2D Grid GameState (0-HP parity with Node.js js/engine.js & real h5mota Chromium),
// emitting a 100% legal step-by-step route.json!

#![allow(dead_code)]

use crate::combat::{CombatEngine, PROOF_BRAVE, PROOF_TYRANT, UNBREAKABLE};
use crate::data::*;
use crate::graph::*;
use crate::graph_opt::GraphAct;
use crate::path::*;
use crate::state::*;

#[inline(always)]
fn dir_between(x1: usize, y1: usize, x2: usize, y2: usize) -> Option<u8> {
    match (x2 as i32 - x1 as i32, y2 as i32 - y1 as i32) {
        (0, -1) => Some(DIR_UP),
        (0, 1) => Some(DIR_DOWN),
        (-1, 0) => Some(DIR_LEFT),
        (1, 0) => Some(DIR_RIGHT),
        _ => None,
    }
}

/// Free-only ClearOpts: allows empty tiles, steelDoors (68), stairs, fly, and lava ONLY if shoes owned!
/// Never spends keys or fights any enemies (max_enemy_dmg = -1).
fn free_opts(s: &GameState, adjacent: bool) -> ClearOpts {
    ClearOpts {
        protected_mask: 0,
        step_protect_items: (1 << 0) | (1 << 1) | (1 << 2), // protect superPotion, poisonWine, weakWine
        allow_red: false,
        allow_blue: false,
        allow_yellow: false,
        allow_keydoor: false,
        allow_lava: s.items[IT_SHOES] > 0,
        allow_green: false,
        max_enemy_dmg: -1,
        adjacent_goal: adjacent,
        hard_protect: false,
    }
}

/// Move hero to a tile (or adjacent to it) using ONLY free tiles + steelDoors + stairs + fly (ZERO keys/damage).
/// Prefers find_world_path (which properly ignores bidirectional stairs!) and falls back to clear_path_to for steelDoors (68).
fn move_free(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    f: usize,
    x: usize,
    y: usize,
    adjacent: bool,
) -> bool {
    let allow_lava_free = s.items[IT_SHOES] > 0;
    if let Some(acts) = find_world_path(s, wd, sc, f, x, y, adjacent, allow_lava_free) {
        if execute_world_path(s, wd, ce, &acts) {
            if !adjacent || (s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some()) {
                return true;
            }
        }
    }
    if clear_path_to(s, wd, ce, sc, f, x, y, free_opts(s, adjacent)) {
        if !adjacent || (s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some()) {
            return true;
        }
        // If clear_path_to stepped onto an adjacent stair and changed floor, re-approach via find_world_path (now steelDoors are open!)
        if let Some(acts) = find_world_path(s, wd, sc, f, x, y, adjacent, true) {
            if execute_world_path(s, wd, ce, &acts) {
                if s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some() {
                    return true;
                }
            }
        }
    }
    // Fallback: allow stepping over lava if hero is on a lava-gated tile (e.g. base15/base24) and has HP!
    if let Some(acts) = find_world_path(s, wd, sc, f, x, y, adjacent, true) {
        if execute_world_path(s, wd, ce, &acts) {
            if !adjacent || (s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some()) {
                return true;
            }
        }
    }
    let mut o = free_opts(s, adjacent);
    o.allow_lava = true;
    if clear_path_to(s, wd, ce, sc, f, x, y, o) {
        if !adjacent || (s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some()) {
            return true;
        }
        if let Some(acts) = find_world_path(s, wd, sc, f, x, y, adjacent, true) {
            if execute_world_path(s, wd, ce, &acts) {
                return s.floor as usize == f && dir_between(s.x as usize, s.y as usize, x, y).is_some();
            }
        }
    }
    false
}

/// Safely move adjacent to (f, x, y) and return the direction to bump it (never panics!).
fn reach_adj_dir(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    f: usize,
    x: usize,
    y: usize,
) -> Option<u8> {
    if s.floor as usize == f {
        if let Some(d) = dir_between(s.x as usize, s.y as usize, x, y) {
            return Some(d);
        }
    }
    if !move_free(s, wd, ce, sc, f, x, y, true) {
        return None;
    }
    if s.floor as usize != f {
        return None;
    }
    dir_between(s.x as usize, s.y as usize, x, y)
}

/// Ensure hero is on a floor where quickShop is allowed (fly to main0 or step off main10/base24/main20).
fn step_to_shop_ready_mat(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
    if s.poison { return false; }
    if s.items[IT_FLY] <= 0 { return true; }
    if s.can_use_quick_shop(wd) { return true; }
    let f = s.floor as usize;
    if s.can_fly_from(wd, f) && s.can_fly_to(wd, wd.f_main0) {
        return s.fly_to(wd, wd.f_main0);
    }
    if f == wd.f_main10 {
        for (sx, sy) in [(5, 1), (10, 8), (11, 1)] {
            let b = s.get_block(wd.f_main10, sx, sy);
            if b == 87 || b == 88 {
                if move_free(s, wd, ce, sc, wd.f_main10, sx, sy, false) {
                    if s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0)) {
                        return true;
                    }
                }
            }
        }
    } else if f == wd.f_base24 {
        if move_free(s, wd, ce, sc, wd.f_base24, 1, 1, false) {
            return s.can_use_quick_shop(wd);
        }
    } else if f == wd.f_main20 {
        for (sx, sy) in [(1, 5), (11, 5)] {
            if s.get_block(wd.f_main20, sx, sy) == 88 {
                if move_free(s, wd, ce, sc, wd.f_main20, sx, sy, false) {
                    return s.can_use_quick_shop(wd);
                }
            }
        }
    } else if f == wd.f_mota9 || f == wd.f_mota10 || f == wd.f_mota6 || f == wd.f_mota7 {
        if move_free(s, wd, ce, sc, f, 6, 11, false) {
            if s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0)) {
                return true;
            }
        }
    }
    false
}

/// Automatically pick up ALL zero-cost auto-free items inside newly unlocked regions!
fn harvest_region_loot(
    s: &mut GameState,
    wd: &WorldData,
    wg: &WorldGraph,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    harvested_items: &mut [u64; 151],
    unlocked_regions: &[u64; REG_WORDS],
    allow_lava_override: bool,
) {
    // CRITICAL: Never wander across floors harvesting optional items while poisoned (would burn poison-step HP!).
    if s.poison { return; }
    // Repeat until a full pass picks up nothing (opening steelDoors inside a region may expose more items!)
    loop {
        let mut got_any = false;
        // Collect candidate cells from unlocked regions
        for w in 0..REG_WORDS {
            let mut bits = unlocked_regions[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let rid = w * 64 + tz;
                if rid >= wg.regions.len() { continue; }
                for &(packed_c, _bid) in &wg.regions[rid].item_cells {
                    let cu = packed_c as usize;
                    if ((harvested_items[cu >> 6] >> (cu & 63)) & 1) != 0 { continue; }
                    let (f, x, y) = unpack_cell(cu);
                    if f == wd.f_main20 { continue; } // main20 is a one-way boss room until badPrincess is defeated!
                    let cur_b = s.get_block(f, x, y);
                    if cur_b == 0 {
                        harvested_items[cu >> 6] |= 1u64 << (cu & 63);
                        continue;
                    }
                    let mut opts = free_opts(s, false);
                    if allow_lava_override { opts.allow_lava = true; }
                    if clear_path_to(s, wd, ce, sc, f, x, y, opts) {
                        if s.get_block(f, x, y) == 0 {
                            harvested_items[cu >> 6] |= 1u64 << (cu & 63);
                            got_any = true;
                        }
                    }
                }
            }
        }
        if !got_any { break; }
    }
}

/// Execute shop batch safely (stepping out of no-shop floors first!).
fn do_shop_batch(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    sid: usize,
    choices: &[i8],
) -> bool {
    if choices.is_empty() { return true; }
    if s.poison { return false; }
    let _ = step_to_shop_ready_mat(s, wd, ce, sc);
    shop_action(s, wd, ce, sc, sid, choices)
}

/// Exact joint endgame optimizer directly on the true 2D grid GameState right before superPotion x4!
fn optimize_grid_endgame_pre_x4(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
) -> bool {
    if s.poison || !step_to_shop_ready_mat(s, wd, ce, sc) { return false; }
    let e_vamp = wd.enemy_idx("vamp");

    // Reserve exact keys needed for base25 (1 kd + 1 yk) + any unopened MOTA7 doors!
    let _ = ensure_keydoor(s, wd, ce, sc, 1);
    let need_b = if s.get_block(wd.f_mota7, 6, 5) == 18 { 1 } else { 0 };
    let need_y = 1 + if s.get_block(wd.f_mota7, 6, 7) == 16 { 1 } else { 0 };
    let _ = ensure_keys(s, wd, ce, sc, need_y, need_b);

    // Sell ALL strictly surplus keys at SHOP_ACQ!
    if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
        if s.items[IT_RED_KEY] > 0 {
            let n = s.items[IT_RED_KEY] as usize;
            let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]);
        }
        if s.items[IT_BLUE_KEY] > need_b {
            let n = (s.items[IT_BLUE_KEY] - need_b) as usize;
            let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]);
        }
        if s.items[IT_YELLOW_KEY] > need_y {
            let n = (s.items[IT_YELLOW_KEY] - need_y) as usize;
            let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]);
        }
    }

    let max_hp_left = |mut m: i32, mut ex: i32, mut t3: i32, mut tb: i32, mut atk: i32, mut def: i32| -> (i64, i32, i32) {
        let mut add_hp: i64 = 0;
        while ex >= 70 { ex -= 70; add_hp += 250; atk += 3; def += 3; }
        loop {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if 500 * cb >= 800 * c3 && m >= c3 { m -= c3; t3 += 1; add_hp += 500; }
            else if m >= cb { m -= cb; tb += 1; add_hp += 800; }
            else if m >= c3 { m -= c3; t3 += 1; add_hp += 500; }
            else { break; }
        }
        (add_hp, atk, def)
    };

    let eval_end = |st: &GameState, ce: &mut CombatEngine, lv_b: i32, de: i32, ae: i32, ga: i32, gd: i32| -> i64 {
        let ex0 = st.exp - lv_b * 190 - de * 50 - ae * 50;
        if ex0 < 0 { return i64::MIN; }
        let mut atk = st.atk + lv_b * 10 + ae * 3;
        let mut def = st.def + lv_b * 10 + de * 5;
        let mut hp = st.hp + (lv_b as i64) * 600;
        let mut m = st.money;
        let mut t3 = st.shop_3f_times;
        let mut tb = st.shop_b5f_times;
        let mut rem_a = ga * 3;
        while rem_a > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_a >= 6 && cb <= 2 * c3 + 1 && m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; atk += 3; rem_a -= 3; }
            else if m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else { return i64::MIN; }
        }
        let mut rem_d = gd * 3;
        while rem_d > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_d >= 6 && cb <= 2 * c3 + 1 && m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; def += 3; rem_d -= 3; }
            else if m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else { return i64::MIN; }
        }
        let (dhp, fa, fd) = max_hp_left(m, ex0, t3, tb, atk, def);
        hp += dhp;
        let vd = ce.calc_damage_cached(
            e_vamp, &wd.enemies[e_vamp],
            fa + 2, fd + 2, st.agi, st.cri,
            st.atk_critical, st.def_critical,
            st.proof_type, st.proof_lv, st.items[IT_AMULET] > 0, st.mdef,
        );
        if vd == UNBREAKABLE { return i64::MIN; }
        let hp4 = hp * 4 + 800;
        if (vd as i64) >= hp4 { return i64::MIN; }
        hp4 - vd as i64
    };

    let mut best_final = i64::MIN;
    let mut best_plan = (0i32, 0i32, 0i32, 0i32, 0i32);
    let max_lv = (s.exp / 190).min(20);
    let max_de = (s.exp / 50).min(80);
    let max_ae = (s.exp / 50).min(60);
    let ga_cri = ((1203 - s.atk_critical - s.atk).max(0) + 2) / 3;
    let ga_br = ((1206 - s.atk).max(0) + 2) / 3;
    let gd_wl = ((1506 + s.def_critical - s.def).max(0) + 2) / 3;
    let gd_mx = (gd_wl + 6).clamp(60, 220);

    for de in (0..=max_de).step_by(2) {
        for ga in [0, ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(4) {
                let v = eval_end(s, ce, 0, de, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, de, 0, ga, gd); }
            }
        }
    }
    for lv_b in (0..=max_lv).step_by(2) {
        for ga in (0..=(ga_br + 90).min(180)).step_by(6) {
            for gd in (0..=gd_mx).step_by(8) {
                let v = eval_end(s, ce, lv_b, 0, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (lv_b, 0, 0, ga, gd); }
            }
        }
    }
    for ae in (0..=max_ae).step_by(2) {
        for ga in [0, ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(6) {
                let v = eval_end(s, ce, 0, 0, ae, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, 0, ae, ga, gd); }
            }
        }
        for ga in (0..=(ga_br + 80).min(160)).step_by(8) {
            for gd in (0..=gd_mx).step_by(12) {
                let v = eval_end(s, ce, 0, 0, ae, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, 0, ae, ga, gd); }
            }
        }
    }
    if best_final > i64::MIN {
        let mut imp = true;
        while imp {
            imp = false;
            let (l, de, ae, ga, gd) = best_plan;
            for (dl, dde, dae, dga, dgd) in [
                (1,0,0,0,0),(-1,0,0,0,0),(0,1,0,0,0),(0,-1,0,0,0),(0,0,1,0,0),(0,0,-1,0,0),
                (0,0,0,1,0),(0,0,0,-1,0),(0,0,0,2,0),(0,0,0,-2,0),
                (0,0,0,0,1),(0,0,0,0,-1),(0,0,0,0,2),(0,0,0,0,-2),
            ] {
                let (nl, nde, nae, nga, ngd) = (l+dl, de+dde, ae+dae, ga+dga, gd+dgd);
                if nl < 0 || nde < 0 || nae < 0 || nga < 0 || ngd < 0 { continue; }
                let v = eval_end(s, ce, nl, nde, nae, nga, ngd);
                if v > best_final { best_final = v; best_plan = (nl, nde, nae, nga, ngd); imp = true; }
            }
        }
    }
    if best_final == i64::MIN { return false; }

    let (lv_b, de, ae, ga, gd) = best_plan;
    if lv_b > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![0i8; lv_b as usize]); }
    if de > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![2i8; de as usize]); }
    if ae > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![1i8; ae as usize]); }
    let mut rem_a = ga * 3;
    while rem_a > 0 {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if rem_a >= 6 && cb <= 2 * c3 + 1 && s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6; }
        else if s.money >= c3 { let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[1]); rem_a -= 3; }
        else if s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6; }
        else { break; }
    }
    let mut rem_d = gd * 3;
    while rem_d > 0 {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if rem_d >= 6 && cb <= 2 * c3 + 1 && s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6; }
        else if s.money >= c3 { let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[2]); rem_d -= 3; }
        else if s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6; }
        else { break; }
    }
    while s.exp >= 70 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
        if !shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { break; }
    }
    loop {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if 500 * cb >= 800 * c3 && s.money >= c3 { if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
        else if s.money >= cb { if !shop_action(s, wd, ce, sc, SHOP_B5F, &[0]) { break; } }
        else if s.money >= c3 { if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
        else { break; }
    }
    true
}

/// Replay a winning GraphAct sequence onto the exact 57-floor 2D Grid GameState!
pub fn materialize_graph_plan(
    wd: &WorldData,
    wg: &WorldGraph,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    acts: &[GraphAct],
) -> Result<GameState, String> {
    let mut s = GameState::new(wd, true);
    let mut unlocked_reg = [0u64; REG_WORDS];
    let mut harvested_items = [0u64; 151];

    let mark_reg = |ur: &mut [u64; REG_WORDS], rid: u16| {
        if rid != u16::MAX {
            let r = rid as usize;
            ur[r >> 6] |= 1u64 << (r & 63);
        }
    };
    mark_reg(&mut unlocked_reg, wg.start_region);
    harvest_region_loot(&mut s, wd, wg, ce, sc, &mut harvested_items, &unlocked_reg, false);

    let mut i = 0usize;
    let mut in_endgame = false;

    while i < acts.len() {
        match acts[i] {
            GraphAct::BeginEndgameOpt => {
                in_endgame = true;
                // Final free loot sweep before Phase 5 DP!
                harvest_region_loot(&mut s, wd, wg, ce, sc, &mut harvested_items, &unlocked_reg, true);
                if s.poison {
                    return Err("Still poisoned at BeginEndgameOpt".to_string());
                }
                if !optimize_grid_endgame_pre_x4(&mut s, wd, ce, sc) {
                    return Err(format!(
                        "Grid endgame DP failed: hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={}",
                        s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp
                    ));
                }
                i += 1;
                continue;
            }
            GraphAct::ShopBuy(sid, ch) => {
                // Skip graph's Phase 5 shop buys (already replaced by exact true-grid DP above!)
                if in_endgame {
                    i += 1;
                    continue;
                }
                // Batch consecutive buys from the same shop!
                let mut batch = vec![ch];
                let mut j = i + 1;
                while j < acts.len() {
                    if let GraphAct::ShopBuy(nsid, nch) = acts[j] {
                        if nsid == sid {
                            batch.push(nch);
                            j += 1;
                            continue;
                        }
                    }
                    break;
                }
                if !do_shop_batch(&mut s, wd, ce, sc, sid as usize, &batch) {
                    return Err(format!(
                        "ShopBuy failed at act {}: sid={} batch={:?} hp={} $={} exp={} t3={} tb={} cur={}({},{}) pois={}",
                        i, sid, batch, s.hp, s.money, s.exp, s.shop_3f_times, s.shop_b5f_times,
                        wd.floor_ids[s.floor as usize], s.x, s.y, s.poison
                    ));
                }
                i = j;
                continue;
            }
            GraphAct::OpenNode(nid) => {
                let n = &wg.nodes[nid as usize];
                let (f, x, y) = unpack_cell(n.cell as usize);
                match n.kind {
                    NodeKind::YellowDoor | NodeKind::BlueDoor | NodeKind::RedDoor | NodeKind::GreenDoor => {
                        if s.get_block(f, x, y) != 0 {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach door {} at act {}", wg.node_label(wd, nid), i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Cannot open door {} at act {} K={:?}", wg.node_label(wd, nid), i, &s.items[0..4]));
                            }
                        }
                    }
                    NodeKind::KeyDoor => {
                        if s.get_block(f, x, y) != 0 {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach KeyDoor {} at act {}", wg.node_label(wd, nid), i)),
                            };
                            if s.get_block(f, x, y) == 330 || s.get_block(f, x, y) == 331 {
                                if !s.use_keydoor(wd, d) {
                                    return Err(format!("use_keydoor failed {} at act {} kd={}", wg.node_label(wd, nid), i, s.items[IT_KEYDOOR]));
                                }
                            }
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("open yellowDoor after keydoor failed {} at act {}", wg.node_label(wd, nid), i));
                            }
                        }
                    }
                    NodeKind::Lava => {
                        if s.get_block(f, x, y) == 11 {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach Lava {} at act {}", wg.node_label(wd, nid), i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Step on Lava {} failed at act {} hp={}", wg.node_label(wd, nid), i, s.hp));
                            }
                        }
                    }
                    NodeKind::SpecialDoor(tag) => {
                        if tag == 4 && s.get_block(f, x, y) == 67 {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach SpecialDoor#4 at act {}", i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Open SpecialDoor#4 failed at act {} door_b18={}", i, s.door_b18));
                            }
                        }
                    }
                    NodeKind::Enemy { .. } => {
                        for _r in 0..4 {
                            let cur_b = s.get_block(f, x, y);
                            if cur_b == 0 || wd.block_cls[cur_b as usize] != CLS_ENEMY { break; }
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach Enemy {} at act {} cur={}({},{})", wg.node_label(wd, nid), i, wd.floor_ids[s.floor as usize], s.x, s.y)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!(
                                    "Battle failed {} at act {} hp={} A={} D={} P={}:{}",
                                    wg.node_label(wd, nid), i, s.hp, s.atk, s.def, s.proof_type, s.proof_lv
                                ));
                            }
                        }
                    }
                    NodeKind::Special(ev) => match ev {
                        SpecialEvent::Shop(sid) => {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach Shop {} at act {}", wg.node_label(wd, nid), i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Interact Shop {} failed at act {}", wg.node_label(wd, nid), i));
                            }
                            if s.active_shop == sid {
                                let leave: i8 = match sid as usize { SHOP_ACQ => 3, SHOP_DOOR => 1, _ => -1 };
                                s.apply_shop_choice(sid, leave);
                            } else if sid == SHOP_KEY as u8 && s.get_block(wd.f_main0, 2, 2) == 88 {
                                // Pickaxe was returned -> base1 unlocked!
                                mark_reg(&mut unlocked_reg, wg.start_node_base1);
                            }
                        }
                        SpecialEvent::NpcMain4Hp | SpecialEvent::NpcMain5Atk | SpecialEvent::NpcBase16Amulet
                        | SpecialEvent::UpgradeLv2(PROOF_BRAVE) | SpecialEvent::UpgradeLv3(PROOF_TYRANT) => {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!(
                                    "Cannot reach Dialog NPC {} at act {} | cur={}({},{}) fly={} pois={} hp={} blk(9,5)={}",
                                    wg.node_label(wd, nid), i, wd.floor_ids[s.floor as usize], s.x, s.y,
                                    s.items[IT_FLY], s.poison as u8, s.hp, s.get_block(wd.f_main5, 9, 5)
                                )),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Interact Dialog NPC {} failed at act {}", wg.node_label(wd, nid), i));
                            }
                            if s.active_dialog != 0 {
                                s.apply_dialog_choice(wd, 0);
                            }
                        }
                        SpecialEvent::NpcMain5FreePass | SpecialEvent::NpcMain8Fly | SpecialEvent::NpcBase7Keydoors
                        | SpecialEvent::NpcAgi3 | SpecialEvent::NpcBase17Flag10 | SpecialEvent::NpcBase18Flag10
                        | SpecialEvent::NpcMain14Appraise | SpecialEvent::UpgradeLv2(_) | SpecialEvent::UpgradeLv3(_) => {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach NPC {} at act {}", wg.node_label(wd, nid), i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Interact NPC {} failed at act {}", wg.node_label(wd, nid), i));
                            }
                        }
                        SpecialEvent::NpcBase2MagicKey => {
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                Some(d) => d,
                                None => return Err(format!("Cannot reach base2 (6,6) at act {}", i)),
                            };
                            if !s.step(wd, ce, d, false) {
                                return Err(format!("Interact base2 (6,6) failed at act {}", i));
                            }
                            if s.npcb2times == 2 {
                                mark_reg(&mut unlocked_reg, wg.region_base3);
                            }
                        }
                        SpecialEvent::OneWayMain9To10 => {
                            if !move_free(&mut s, wd, ce, sc, wd.f_main9, 2, 7, false) {
                                return Err(format!("Cannot drop main9(2,7) -> main10 at act {}", i));
                            }
                            mark_reg(&mut unlocked_reg, wg.region_main10_drop);
                        }
                        SpecialEvent::PortalMain17Mota1 | SpecialEvent::PortalBase9Mota6 | SpecialEvent::PortalBase22Mota9 => {
                            if s.get_block(f, x, y) != 168 {
                                if ev == SpecialEvent::PortalBase9Mota6 {
                                    let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
                                    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
                                }
                                let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                    Some(d) => d,
                                    None => return Err(format!("Cannot reach Portal door {} at act {}", wg.node_label(wd, nid), i)),
                                };
                                let cur_b = s.get_block(f, x, y);
                                if cur_b == 330 || cur_b == 331 {
                                    if !s.use_keydoor(wd, d) {
                                        return Err(format!("Portal keydoor failed {} at act {} kd={}", wg.node_label(wd, nid), i, s.items[IT_KEYDOOR]));
                                    }
                                }
                                if !s.step(wd, ce, d, false) {
                                    return Err(format!("Open Portal door {} failed at act {}", wg.node_label(wd, nid), i));
                                }
                            }
                            if !move_free(&mut s, wd, ce, sc, f, x, y, false) {
                                return Err(format!("Enter Portal flower {} failed at act {}", wg.node_label(wd, nid), i));
                            }
                            let dest_reg = match ev {
                                SpecialEvent::PortalMain17Mota1 => wg.region_mota1,
                                SpecialEvent::PortalBase9Mota6 => wg.region_mota6,
                                _ => wg.region_mota9,
                            };
                            mark_reg(&mut unlocked_reg, dest_reg);
                        }
                        SpecialEvent::PortalMain10Mota10 => {
                            if s.get_block(f, x, y) != 168 {
                                let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                                    Some(d) => d,
                                    None => return Err(format!("Cannot reach main10(1,1) at act {}", i)),
                                };
                                if s.get_block(f, x, y) == 330 || s.get_block(f, x, y) == 331 {
                                    if !s.use_keydoor(wd, d) { return Err("main10(1,1) keydoor failed".to_string()); }
                                }
                                if !s.step(wd, ce, d, false) { return Err("main10(1,1) open failed".to_string()); }
                            }
                            if !move_free(&mut s, wd, ce, sc, f, x, y, false) {
                                return Err("Enter MOTA10 flower failed".to_string());
                            }
                            mark_reg(&mut unlocked_reg, wg.region_mota10);
                        }
                        SpecialEvent::PortalBase17Mota7 => {
                            // Step onto base17(11,11) -> picks up sword4 & spawns flower 168!
                            if !move_free(&mut s, wd, ce, sc, wd.f_base17, 11, 11, false) {
                                return Err(format!("Cannot reach base17(11,11) sword4 at act {}", i));
                            }
                            // Step off and back onto (11,11) to enter MOTA7!
                            if !goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 11, 11, MODE_AUTO, true) {
                                return Err(format!("Cannot enter MOTA7 from base17(11,11) at act {}", i));
                            }
                            mark_reg(&mut unlocked_reg, wg.region_mota7);
                        }
                        SpecialEvent::BossMain20Princess => {
                            if !move_free(&mut s, wd, ce, sc, wd.f_main20, 6, 2, false) {
                                return Err(format!("Cannot reach main20(6,2) trigger at act {}", i));
                            }
                            if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true) {
                                return Err(format!("Battle badPrincess failed at act {} hp={}", i, s.hp));
                            }
                            if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true) {
                                return Err(format!("Pickup pickaxe failed at act {}", i));
                            }
                            // Collect ALL spawned main20 rewards!
                            for &(rx, ry) in &[
                                (1,1), (11,1), (1,2), (11,2),
                                (2,1), (3,1), (4,1), (8,1), (9,1), (10,1),
                                (8,2), (9,2), (10,2), (2,2), (3,2), (4,2),
                            ] {
                                if s.get_block(wd.f_main20, rx, ry) != 0 {
                                    let _ = move_free(&mut s, wd, ce, sc, wd.f_main20, rx, ry, false);
                                }
                            }
                            // Step off main20 (no-fly floor) via (1,5) downFloor!
                            let _ = move_free(&mut s, wd, ce, sc, wd.f_main20, 1, 5, false);
                        }
                        SpecialEvent::EmblemPickup(_et) => {
                            if !move_free(&mut s, wd, ce, sc, wd.f_mota5, x, y, false) {
                                return Err(format!("Cannot pick emblem MOTA5({},{}) at act {}", x, y, i));
                            }
                            // Talk to spawned badHero at MOTA5(6,10) -> turns into enemy 241 -> kill!
                            let d = match reach_adj_dir(&mut s, wd, ce, sc, wd.f_mota5, 6, 10) {
                                Some(d) => d,
                                None => return Err("Cannot reach MOTA5(6,10) badHero".to_string()),
                            };
                            if !s.step(wd, ce, d, false) { return Err("Talk badHero failed".to_string()); }
                            if !s.step(wd, ce, d, false) { return Err(format!("Kill badHero failed hp={}", s.hp)); }
                        }
                        _ => {}
                    },
                    _ => {}
                }
                // Unlock adjacent regions for passable nodes and harvest their free loot!
                let passable = !matches!(n.kind, NodeKind::Special(
                    SpecialEvent::Shop(_) | SpecialEvent::NpcMain14Appraise | SpecialEvent::NpcBase2MagicKey
                    | SpecialEvent::NpcBase9Doctor | SpecialEvent::NpcBase17Flag10 | SpecialEvent::NpcBase18Flag10
                    | SpecialEvent::UpgradeLv2(_) | SpecialEvent::UpgradeLv3(_) | SpecialEvent::EmblemPickup(_)
                    | SpecialEvent::OneWayMain9To10 | SpecialEvent::PortalBase24To25
                ));
                if passable {
                    for &rid in &n.adj_regions { mark_reg(&mut unlocked_reg, rid); }
                }
                harvest_region_loot(&mut s, wd, wg, ce, sc, &mut harvested_items, &unlocked_reg, false);
            }
            GraphAct::KnifeNode(nid) => {
                let n = &wg.nodes[nid as usize];
                let (f, x, y) = unpack_cell(n.cell as usize);
                let d = match reach_adj_dir(&mut s, wd, ce, sc, f, x, y) {
                    Some(d) => d,
                    None => return Err(format!("Cannot reach KnifeNode {} at act {}", wg.node_label(wd, nid), i)),
                };
                if !s.use_knife(wd, d) {
                    return Err(format!("use_knife failed {} at act {} kn={}", wg.node_label(wd, nid), i, s.items[IT_KNIFE]));
                }
                if !s.step(wd, ce, d, false) {
                    return Err(format!("Kill greenSlime after knife failed {} at act {}", wg.node_label(wd, nid), i));
                }
                for &rid in &n.adj_regions { mark_reg(&mut unlocked_reg, rid); }
                harvest_region_loot(&mut s, wd, wg, ce, sc, &mut harvested_items, &unlocked_reg, false);
            }
            GraphAct::CurePoisonWine(nid) | GraphAct::CureWeakWine(nid) => {
                let n = &wg.nodes[nid as usize];
                let (f, x, y) = unpack_cell(n.cell as usize);
                // Prefer find_world_path (shortest 0-key + fly path minimizing poison walking steps!)
                let mut ok_wine = false;
                if let Some(acts) = find_world_path(&s, wd, sc, f, x, y, false, s.items[IT_SHOES] > 0) {
                    if execute_world_path(&mut s, wd, ce, &acts) {
                        ok_wine = true;
                    }
                }
                if !ok_wine {
                    let mut o = free_opts(&s, false);
                    o.step_protect_items = 1 << 0; // allow stepping onto poisonWine/weakWine!
                    if !clear_path_to(&mut s, wd, ce, sc, f, x, y, o) {
                        o.allow_lava = true;
                        if !clear_path_to(&mut s, wd, ce, sc, f, x, y, o) {
                            return Err(format!("Cannot reach Wine {} at act {} hp={}", wg.node_label(wd, nid), i, s.hp));
                        }
                    }
                }
                for &rid in &n.adj_regions { mark_reg(&mut unlocked_reg, rid); }
                harvest_region_loot(&mut s, wd, wg, ce, sc, &mut harvested_items, &unlocked_reg, false);
            }
            GraphAct::CurePoisonDoctor => {
                let d = match reach_adj_dir(&mut s, wd, ce, sc, wd.f_base9, 1, 1) {
                    Some(d) => d,
                    None => return Err(format!("Cannot reach base9(1,1) Doctor at act {} hp={}", i, s.hp)),
                };
                if !s.step(wd, ce, d, false) { return Err("Bump base9 Doctor failed".to_string()); }
                if s.active_dialog == 3 { s.apply_dialog_choice(wd, 0); }
            }
            GraphAct::TakeSuperPotion(_) => {
                // Handled in exact order inside WinBase25!
            }
            GraphAct::WinBase25 => {
                // Exact Phase 5 sequence: base18 superPotion -> MOTA7 superPotion -> base24(6,1) -> base25 -> Vamp -> MOTA8 Victory!
                if s.get_block(wd.f_base18, 6, 2) == 67 {
                    let d = match reach_adj_dir(&mut s, wd, ce, sc, wd.f_base18, 6, 2) {
                        Some(d) => d,
                        None => return Err("Reach base18(6,2) failed".to_string()),
                    };
                    if !s.step(wd, ce, d, false) { return Err("Open base18(6,2) failed".to_string()); }
                }
                if s.get_block(wd.f_base18, 6, 1) == 56 {
                    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 1, ClearOpts { step_protect_items: 0, max_enemy_dmg: 0, ..Default::default() }) {
                        return Err("Pickup base18 superPotion failed".to_string());
                    }
                }
                if s.get_block(wd.f_mota7, 6, 1) == 56 {
                    if !clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 6, 1, ClearOpts { step_protect_items: 0, ..Default::default() }) {
                        return Err("Pickup MOTA7 superPotion failed".to_string());
                    }
                }
                // Enter base25 via base24(6,1)
                if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 6, 1, ClearOpts { max_enemy_dmg: 0, allow_lava: true, ..Default::default() }) {
                    return Err("Reach base24(6,1) -> base25 failed".to_string());
                }
                if s.floor as usize != wd.f_base25 { return Err("Did not arrive on base25".to_string()); }
                for (bx, by) in [(5, 1), (4, 1), (7, 1), (8, 1), (4, 4), (8, 4), (5, 5), (7, 5)] {
                    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) {
                        return Err(format!("base25 ({},{}) failed", bx, by));
                    }
                }
                if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 6, MODE_AUTO, true) { return Err("base25(6,6) failed".to_string()); }
                if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 7, MODE_AUTO, true) {
                    return Err(format!("VAMP failed! hp={} A={}({}) D={}({})", s.hp, s.atk, s.atk_critical, s.def, s.def_critical));
                }
                for (bx, by) in [(5, 7), (7, 7), (6, 9)] {
                    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) {
                        return Err(format!("base25 post-vamp ({},{}) failed", bx, by));
                    }
                }
                if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 10, MODE_KNIFE, true) { return Err("base25(6,10) knife failed".to_string()); }
                if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_KEYDOOR, true) { return Err("base25(6,11) keydoor failed".to_string()); }
                if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_AUTO, true) { return Err("base25(6,11) portal failed".to_string()); }
                if s.floor as usize != wd.f_mota8 { return Err("Did not enter MOTA8".to_string()); }
                for my in (1..=10).rev() {
                    if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota8, 6, my, MODE_AUTO, true) {
                        return Err(format!("MOTA8 (6,{}) failed", my));
                    }
                }
                if s.active_dialog == 7 { s.apply_dialog_choice(wd, 1); }
                if !s.won { return Err("Game did not mark won=true".to_string()); }
            }
        }
        i += 1;
    }

    if !s.won {
        return Err("Materialization finished without victory".to_string());
    }
    Ok(s)
}
