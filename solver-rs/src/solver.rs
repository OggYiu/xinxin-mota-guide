// Ultra-Fast Multi-Emblem Strategy Engine & 24-Core Evolutionary + Coordinate-Ascent Optimizer
// Supports 勇者之证 (Brave) & 霸者之证 (Tyrant) with Adaptive Marginal-ROI Stat Buying,
// Optimal 5x Knife Allocation, and Exact Joint Endgame (vamp + superPotion x4) Resource DP!

use crate::combat::{has_special, js_round, CombatEngine, PROOF_BRAVE, PROOF_TYRANT, UNBREAKABLE};
use crate::data::*;
use crate::path::*;
use crate::state::*;

/// Parametric strategy genome for Brave (勇者之证) and Tyrant (霸者之证).
/// Every genome produces a 100% constructive, legal h5mota route!
#[derive(Clone, Debug)]
pub struct Genome {
    pub emblem: u8, // PROOF_BRAVE or PROOF_TYRANT

    // Phase 1 (main0..main20 -> MOTA5) curve & HP thresholds
    pub p1_a1: i32,
    pub p1_d1: i32,
    pub p1_a2: i32,
    pub p1_d2: i32,
    pub p1_hp_thresh: i32,
    pub p1_exp_def_cap: i32,
    pub p1_max_lv: i32,
    pub p1_post_acq_def: i32,
    pub p1_post_acq_atk: i32,

    // Mid-game (base3..base17) stat balance & rush flags
    pub b5_atk_ratio: i32,     // 30..85 (% weight on ATK vs DEF during marginal ROI buying)
    pub b14_atk_ratio: i32,    // 30..85 (% weight in base10..base17)
    pub b20_atk_ratio: i32,    // 30..85 (% weight in base18..base24)
    pub buy_amulet: bool,      // $700 base16 magic_amulet
    pub buy_shield4: bool,     // base15 (11,3) redDoor -> shield4 (+35 DEF, -5 dc)
    pub open_mota6_atk: bool,  // MOTA6 (8,7) redDoor (+16 ATK)
    pub open_mota6_def: bool,  // MOTA6 (4,7) redDoor (+16 DEF)
    pub rush_mota10_pre_e336: bool, // grab MOTA10 shield5 before E336 vs after sword5
    pub use_b7f_lv_post35: bool,    // buy B7F +3 LV (+10/+10/+600) vs B7F +5 DEF (50 EXP) after Lv35
    pub atk_cap_late: i32,          // cap pre-sword5 ATK so gold/EXP build DEF wall (1465..1506) instead of dead 1055..1200 zone!
    pub roi_farm_thresh: i32,  // kill optional enemies if dmg <= money*roi/10 + exp*roi/10
    pub max_extra_b7f_lv: i32, // cap extra B7F LV buys after Lv35 (0..25)

    // Boss readiness damage-to-HP margin targets (lower = save gold for later / x4!)
    pub dragon_max_dmg: i32,
    pub b20_max_dmg: i32,
    pub redking_max_dmg: i32,
    pub e336_max_dmg: i32,
    pub blackmag_max_dmg: i32,

    // Optional low-ROI doors & extra cleanup sweeps
    pub grab_b15_shoes: bool,
    pub open_b9_shortcut: bool, // bypass base9 yellowKing via walldoor vs fight
    pub clear_b24_extra: bool,  // harvest base24 Lvupfly/gems?
    pub skip_mota10: bool,      // skip MOTA10 entirely (saves 7 keydoors + 8 YK + 2 RK = $2210!)
    pub skip_mota9: bool,       // skip MOTA9 E336+sword5? (usually false, let optimizer test!)
}

impl Genome {
    pub fn default_brave() -> Self {
        Genome {
            emblem: PROOF_BRAVE,
            p1_a1: 85, p1_d1: 65, p1_a2: 145, p1_d2: 120,
            p1_hp_thresh: 260, p1_exp_def_cap: 0, p1_max_lv: 4,
            p1_post_acq_def: 185, p1_post_acq_atk: 170,
            b5_atk_ratio: 48, b14_atk_ratio: 46, b20_atk_ratio: 36,
            buy_amulet: false, buy_shield4: true,
            open_mota6_atk: true, open_mota6_def: true,
            rush_mota10_pre_e336: true,
            use_b7f_lv_post35: false, atk_cap_late: 1002, roi_farm_thresh: 26, max_extra_b7f_lv: 24,
            dragon_max_dmg: 2500, b20_max_dmg: 2200, redking_max_dmg: 3500,
            e336_max_dmg: 4500, blackmag_max_dmg: 6000,
            grab_b15_shoes: true, open_b9_shortcut: false,
            clear_b24_extra: true, skip_mota10: false, skip_mota9: false,
        }
    }

    pub fn default_tyrant() -> Self {
        let mut g = Self::default_brave();
        g.emblem = PROOF_TYRANT;
        g.b5_atk_ratio = 46;
        g.b14_atk_ratio = 44;
        g.b20_atk_ratio = 35;
        g.dragon_max_dmg = 3000;
        g.e336_max_dmg = 5000;
        g
    }

    pub fn mutate(&self, rng: &mut XorShift64, temp: f64) -> Self {
        let mut g = self.clone();
        let n_muts = if temp > 0.6 { 4 } else if temp > 0.25 { 2 } else { 1 };
        for _ in 0..n_muts {
            let pick = (rng.next() % 27) as usize;
            let sgn = if (rng.next() & 1) == 0 { 1 } else { -1 };
            let scale = (temp * 1.5).max(0.35);
            match pick {
                0 => g.p1_a1 = (g.p1_a1 + sgn * (10.0 * scale) as i32).clamp(55, 130),
                1 => g.p1_d1 = (g.p1_d1 + sgn * (10.0 * scale) as i32).clamp(40, 110),
                2 => g.p1_a2 = (g.p1_a2 + sgn * (12.0 * scale) as i32).clamp(115, 190),
                3 => g.p1_d2 = (g.p1_d2 + sgn * (12.0 * scale) as i32).clamp(90, 175),
                4 => g.p1_hp_thresh = (g.p1_hp_thresh + sgn * 40).clamp(120, 460),
                5 => g.p1_exp_def_cap = if rng.next() % 3 == 0 { 0 } else { (g.p1_exp_def_cap + sgn * 25).clamp(0, 120) },
                6 => g.p1_max_lv = (g.p1_max_lv + sgn).clamp(1, 8),
                7 => g.p1_post_acq_def = (g.p1_post_acq_def + sgn * 15).clamp(155, 225),
                8 => g.p1_post_acq_atk = (g.p1_post_acq_atk + sgn * 15).clamp(150, 225),
                9 => g.b5_atk_ratio = (g.b5_atk_ratio + sgn * 8).clamp(25, 85),
                10 => g.b14_atk_ratio = (g.b14_atk_ratio + sgn * 8).clamp(25, 85),
                11 => g.b20_atk_ratio = (g.b20_atk_ratio + sgn * 8).clamp(25, 85),
                12 => g.buy_amulet = !g.buy_amulet,
                13 => g.buy_shield4 = !g.buy_shield4,
                14 => g.open_mota6_atk = !g.open_mota6_atk,
                15 => g.open_mota6_def = !g.open_mota6_def,
                16 => g.rush_mota10_pre_e336 = !g.rush_mota10_pre_e336,
                17 => g.use_b7f_lv_post35 = !g.use_b7f_lv_post35,
                18 => g.roi_farm_thresh = (g.roi_farm_thresh + sgn * 8).clamp(0, 80),
                19 => g.max_extra_b7f_lv = (g.max_extra_b7f_lv + sgn * 3).clamp(0, 30),
                20 => g.dragon_max_dmg = (g.dragon_max_dmg + sgn * 800).clamp(200, 14000),
                21 => g.b20_max_dmg = (g.b20_max_dmg + sgn * 600).clamp(200, 12000),
                22 => g.redking_max_dmg = (g.redking_max_dmg + sgn * 900).clamp(200, 18000),
                23 => g.e336_max_dmg = (g.e336_max_dmg + sgn * 1200).clamp(300, 28000),
                24 => g.blackmag_max_dmg = (g.blackmag_max_dmg + sgn * 1500).clamp(500, 32000),
                25 => g.skip_mota10 = !g.skip_mota10,
                _ => {
                    match rng.next() % 5 {
                        0 => g.open_b9_shortcut = !g.open_b9_shortcut,
                        1 => g.clear_b24_extra = !g.clear_b24_extra,
                        2 => g.skip_mota9 = !g.skip_mota9,
                        3 => g.grab_b15_shoes = !g.grab_b15_shoes,
                        _ => g.atk_cap_late = (g.atk_cap_late + sgn * 25).clamp(935, 1360),
                    }
                }
            }
        }
        g
    }
}

pub struct XorShift64(pub u64);
impl XorShift64 {
    #[inline(always)]
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Seal strictly wasted doors to prevent wasted keys/walldoors during automated search.
fn seal_wasted(s: &mut GameState, wd: &WorldData, emblem: u8, open_b9_shortcut: bool) -> Vec<(usize, usize, usize, u16)> {
    let mut coords: Vec<(usize, usize, usize)> = vec![
        (wd.f_base23, 6, 3), (wd.f_base23, 8, 5), (wd.f_base23, 10, 5),
        (wd.f_base12, 4, 2), (wd.f_base12, 5, 1), (wd.f_base12, 6, 1),
        (wd.f_base14, 5, 1), (wd.f_base16, 1, 8),
        (wd.f_base19, 3, 11), (wd.f_base19, 4, 11),
        (wd.f_base20, 2, 1), (wd.f_base20, 11, 2), (wd.f_base20, 1, 10), (wd.f_base20, 11, 10),
        (wd.f_base24, 2, 11), (wd.f_base24, 3, 11), (wd.f_base24, 4, 11), (wd.f_base24, 5, 11),
        (wd.f_base15, 6, 5),
        (wd.f_main18, 9, 5), (wd.f_main18, 4, 6),
        (wd.f_base12, 2, 6),
        (wd.f_base4, 2, 7), (wd.f_base4, 2, 8),
        (wd.f_base9, 2, 9), (wd.f_base9, 10, 9), (wd.f_base9, 10, 6),
        (wd.f_base23, 4, 1),
    ];
    if !open_b9_shortcut {
        coords.push((wd.f_base9, 8, 1));
        coords.push((wd.f_base9, 9, 2));
    }
    // Seal the two unused MOTA5 emblem blueDoors!
    match emblem {
        PROOF_BRAVE => { coords.push((wd.f_mota5, 5, 7)); coords.push((wd.f_mota5, 6, 6)); }
        PROOF_TYRANT => { coords.push((wd.f_mota5, 5, 7)); coords.push((wd.f_mota5, 7, 7)); }
        _ => { coords.push((wd.f_mota5, 6, 6)); coords.push((wd.f_mota5, 7, 7)); }
    }

    let mut saved = Vec::with_capacity(coords.len());
    for (f, x, y) in coords {
        let orig = s.maps[pack_cell(f, x, y)];
        saved.push((f, x, y, orig));
        s.maps[pack_cell(f, x, y)] = 3; // blueWall
    }
    saved
}

fn unseal_wasted(s: &mut GameState, saved: &[(usize, usize, usize, u16)]) {
    for &(f, x, y, orig) in saved {
        s.maps[pack_cell(f, x, y)] = orig;
    }
}

fn step_to_shop_ready(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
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
                if goto_and_act(s, wd, ce, sc, wd.f_main10, sx, sy, MODE_AUTO, true) {
                    if s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0)) {
                        return true;
                    }
                }
            }
        }
    } else if f == wd.f_base24 {
        if goto_and_act(s, wd, ce, sc, wd.f_base24, 1, 1, MODE_AUTO, true) {
            return s.can_use_quick_shop(wd);
        }
    } else if f == wd.f_main20 {
        for (sx, sy) in [(1, 5), (11, 5)] {
            if s.get_block(wd.f_main20, sx, sy) == 88 {
                if goto_and_act(s, wd, ce, sc, wd.f_main20, sx, sy, MODE_AUTO, true) {
                    return s.can_use_quick_shop(wd);
                }
            }
        }
    }
    false
}

/// Collect all reachable matching item block numbers (bitmask up to 360 via helper fn)
fn harvest_items(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    wanted: fn(u16) -> bool,
    allow_yellow: bool,
    allow_blue: bool,
    allow_red: bool,
    allow_lava: bool,
    max_enemy_dmg: i32,
    skip_cells: &[usize],
) -> i32 {
    let mut got = 0;
    let mut skipped = skip_cells.to_vec();
    // Never walk through weak-inflicting monsters (poisonSkeleton / redKing) just to pick up optional loot!
    let mut weak_mask: u64 = 0;
    for eid in 0..wd.enemies.len() {
        if (wd.enemies[eid].sp_mask & (1u64 << 13)) != 0 {
            weak_mask |= 1u64 << eid;
        }
    }
    loop {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                let b = s.get_block_cell(c);
                if b != 0 && wd.block_cls[b as usize] == CLS_ITEM && wanted(b) && !skipped.contains(&c) {
                    tbits[c >> 6] |= 1u64 << (c & 63);
                    any = true;
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts {
            allow_yellow,
            allow_blue,
            allow_red,
            allow_keydoor: false,
            allow_lava,
            max_enemy_dmg,
            protected_mask: weak_mask,
            hard_protect: true,
            step_protect_items: (1 << 0) | (1 << 1) | (1 << 2),
            ..Default::default()
        };
        let hit = match find_nearest_target(s, wd, ce, sc, &tbits, false, opts) {
            Some(c) => c,
            None => break,
        };
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
            got += 1;
        } else {
            skipped.push(hit);
        }
    }
    got
}

/// Kill reachable enemies whose damage <= max_dmg OR whose net ROI (money*w + exp*w - dmg) >= 0!
fn sweep_profitable_enemies(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    roi_tenths: i32, // e.g. 28 => willing to take up to 2.8 HP per ($ + EXP)
    max_abs_dmg: i32,
    allow_yellow: bool,
    allow_blue: bool,
    allow_lava: bool,
    max_count: usize,
    avoid_debuffs: bool,
    min_keep_hp: i64,
) -> usize {
    let mut killed = 0;
    let mut skipped: Vec<usize> = Vec::new();
    let e_sr = wd.enemy_idx("steelRock");
    // Only filter tiny slimes once B7F shop is visited (Phase 2+), never in Phase 1!
    let in_late = (s.shops_visited & (1u8 << SHOP_B7F)) != 0;
    let min_val = if !in_late { 0 } else if allow_blue && max_count >= 50 { 55 } else if allow_yellow && max_count >= 50 { 18 } else { 0 };
    while killed < max_count {
        let mut tbits = [0u64; 151];
        let mut any = false;
        let mut ok_enemy = [false; 64];
        let eff_max = max_abs_dmg.min((s.hp - min_keep_hp).max(0) as i32);
        for eid in 0..wd.enemies.len() {
            let e = wd.enemies[eid];
            if e.not_bomb { continue; } // never accidentally sweep bosses
            if eid == e_sr && s.items[IT_KNIFE] > 0 { continue; } // preserve steelRocks for 5x knife!
            // NEVER sweep weak-inflicting monsters (weakWine is finite!); respect avoid_debuffs for poison!
            if (e.sp_mask & (1u64 << 13)) != 0 { continue; }
            if avoid_debuffs && ((e.sp_mask & (1u64 << 12)) != 0) { continue; }
            if e.money + e.exp * 2 < min_val { continue; }
            let dmg = s.enemy_damage(wd, ce, eid);
            if dmg == UNBREAKABLE || (dmg as i64) >= s.hp - 10 || (dmg > 0 && dmg > eff_max) { continue; }
            let val = ((e.money + e.exp) * roi_tenths) / 10;
            if dmg <= val {
                ok_enemy[eid] = true;
            }
        }
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                let b = s.get_block_cell(c) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                    let eid = wd.block_enemy[b] as usize;
                    if ok_enemy[eid] && !skipped.contains(&c) {
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts {
            allow_yellow,
            allow_blue,
            allow_red: false,
            allow_keydoor: false,
            allow_lava,
            max_enemy_dmg: max_abs_dmg.min((s.hp - 10).max(0) as i32),
            adjacent_goal: true,
            ..Default::default()
        };
        let hit = match find_nearest_target(s, wd, ce, sc, &tbits, true, opts) {
            Some(c) => c,
            None => break,
        };
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
            let b = s.get_block(hf, hx, hy) as usize;
            if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                let eid = wd.block_enemy[b] as usize;
                if s.can_battle(wd, ce, eid) && goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, allow_lava) {
                    killed += 1;
                    if s.weak { let _ = cure_weak(s, wd, ce, sc, 0); }
                    continue;
                }
            }
        }
        skipped.push(hit);
    }
    killed
}

/// Marginal-ROI stat buyer: evaluates EXACT HP saved per gold/EXP across a weighted basket of upcoming enemies!
fn buy_marginal_optimal(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    basket: &[(usize, i32)], // (enemy_idx, weight)
    atk_bias: i32,           // 25..85
    keep_gold: i32,
    keep_red: i16,
    allow_b7f_lv: bool,
    lv_target: i32,
    max_buys: usize,
    stop_when_basket_dmg_le: i32,
    atk_cap: i32,
) {
    if s.poison || !step_to_shop_ready(s, wd, ce, sc) { return; }

    let eval_basket = |st: &GameState, ce: &mut CombatEngine| -> i64 {
        let mut tot: i64 = 0;
        for &(eid, w) in basket {
            let d = st.enemy_damage(wd, ce, eid);
            let e = &wd.enemies[eid];
            let eff_mdef = if has_special(e.sp_mask, 30) && st.items[IT_AMULET] > 0 && !has_special(e.sp_mask, 37) {
                e.def - e.def.min(js_round(st.def as f64 / 3.0))
            } else {
                e.def
            };
            if d == UNBREAKABLE {
                // Smooth gradient toward breaking enemy DEF (avoids zero-gradient plateau!)
                let gap = (eff_mdef + 1 - st.atk).max(1) as i64;
                tot += (40_000 + gap * 600) * (w as i64);
            } else if d > 1200 && st.atk <= eff_mdef && !has_special(e.sp_mask, 3) && !has_special(e.sp_mask, 31) && e.hp >= 150 {
                // Cap temporary 400-turn heroBase==1 damage so +DEF doesn't drown out breaking mDef with +ATK!
                let gap = (eff_mdef + 1 - st.atk) as i64;
                tot += (d.min(2500).max(0) as i64 + gap * 600) * (w as i64);
            } else {
                tot += (d.max(0) as i64) * (w as i64);
            }
        }
        tot
    };

    let has3 = (s.shops_visited & (1u8 << SHOP_3F)) != 0;
    let hasb = (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
    let has7 = (s.shops_visited & (1u8 << SHOP_7F)) != 0;
    let hasb7 = (s.shops_visited & (1u8 << SHOP_B7F)) != 0;
    let has_acq = (s.shops_visited & (1u8 << SHOP_ACQ)) != 0;

    for _ in 0..max_buys {
        // Reserve 100 EXP for Tyrant Lv3 upgrade once lv >= 35!
        let exp_keep = if s.proof_type == PROOF_TYRANT && s.proof_lv < 3 && s.lv >= 35 { 100 } else { 0 };

        // Priority 0: Level up cleanly to lv_target (20 / 35) using B7F +3 LV!
        if hasb7 && s.exp >= 190 + exp_keep && (s.lv < lv_target || (allow_b7f_lv && s.atk < atk_cap)) {
            if s.lv < lv_target || s.hp < 5000 || eval_basket(s, ce) > stop_when_basket_dmg_le as i64 {
                if shop_action(s, wd, ce, sc, SHOP_B7F, &[0]) { continue; }
            }
        }
        if s.lv < lv_target && has7 && s.lv == lv_target - 1 && s.exp >= 70 + exp_keep {
            if shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { continue; }
        }

        let cur_dmg = eval_basket(s, ce);
        if cur_dmg <= stop_when_basket_dmg_le as i64 && s.lv >= lv_target {
            break;
        }

        // Compare marginal ROI (damage reduction per dollar/EXP-eq) across 3F, B5F, and post-Lv35 EXP DEF shops!
        let mut best_score: f64 = 0.0;
        let mut best_op: Option<(usize, i8)> = None;

        let c3 = 20 + s.shop_3f_times;
        let cb = 50 + 2 * s.shop_b5f_times;

        // Test candidate stat deltas
        let mut cands: [(usize, i8, i32, i32, i32, f64); 8] = [(0, 0, 0, 0, 0, 0.0); 8];
        let mut nc = 0usize;
        if hasb && s.money >= cb + keep_gold {
            if s.atk < atk_cap { cands[nc] = (SHOP_B5F, 1, 6, 0, 0, cb as f64); nc += 1; }
            cands[nc] = (SHOP_B5F, 2, 0, 6, 0, cb as f64); nc += 1;
        }
        if has3 && s.money >= c3 + keep_gold {
            if s.atk < atk_cap { cands[nc] = (SHOP_3F, 1, 3, 0, 0, c3 as f64); nc += 1; }
            cands[nc] = (SHOP_3F, 2, 0, 3, 0, c3 as f64); nc += 1;
        }
        // Post-Lv35 EXP -> DEF (50 EXP = +5 DEF = 10 EXP/DEF vs B7F LV 19 EXP/DEF!) when DEF-walling!
        if s.lv >= 35 && !allow_b7f_lv {
            if hasb7 && s.exp >= 50 + exp_keep {
                cands[nc] = (SHOP_B7F, 2, 0, 5, 0, 120.0); nc += 1;
            } else if has7 && s.exp >= 20 + exp_keep {
                cands[nc] = (SHOP_7F, 2, 0, 2, 0, 50.0); nc += 1;
            }
        }

        let atk_mult = (atk_bias as f64) / 50.0;
        let def_mult = ((100 - atk_bias) as f64) / 50.0;

        for i in 0..nc {
            let (sid, ch, da, dd, dhp, cost_eq) = cands[i];
            s.atk += da; s.def += dd;
            let nd = eval_basket(s, ce);
            s.atk -= da; s.def -= dd;
            let saved = (cur_dmg - nd) as f64 + (dhp as f64);
            let bias = if da > 0 && dd == 0 { atk_mult } else if dd > 0 && da == 0 { def_mult } else { 1.0 };
            let score = (saved * bias) / cost_eq;
            if score > best_score {
                best_score = score;
                best_op = Some((sid, ch));
            }
        }

        // Buy if marginal ROI across upcoming enemies beats holding gold for x4 HP!
        // Note: $1 held to x4 buys ~3.3 * 4 = ~13.2 final HP -> 3.3 pre-x4 HP.
        // Basket weights approximate real remaining enemy counts, so threshold 2.5..3.0 is exact!
        if let Some((sid, ch)) = best_op {
            if best_score >= 2.2 || cur_dmg >= 15_000 {
                if shop_action(s, wd, ce, sc, sid, &[ch]) {
                    continue;
                }
            }
        }

        // If basket is still lethal / unbreakable and we have spare redKeys, sell 1!
        if cur_dmg >= (s.hp - 100).max(0) && has_acq && s.items[IT_RED_KEY] > keep_red {
            if shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) {
                continue;
            }
        }
        break;
    }
}

/// Exact Joint Endgame Optimizer: before superPotion x4, searches exact (extra_3f_atk, extra_b5f_atk,
/// extra_3f_def, extra_b5f_def, extra_b7f_lv, extra_b7f_def, extra_7f_def) + exact HP dump
/// maximizing: (HP + HP_dumped) * 4 - vamp_dmg(atk + 2, def + 2) + 800!
fn optimize_endgame_pre_x4(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) {
    if s.poison || !step_to_shop_ready(s, wd, ce, sc) { return; }
    let e_vamp = wd.enemy_idx("vamp");

    // Helper: given remaining (money, exp, t3, tb), compute exact maximum HP buyable from 3F/B5F/7F/B7F
    let max_hp_from_leftovers = |mut m: i32, mut ex: i32, mut t3: i32, mut tb: i32, mut atk: i32, mut def: i32| -> (i64, i32, i32) {
        let mut add_hp: i64 = 0;
        // B7F LV (+600 HP +10/+10 for 190 EXP) vs 7F LV (+250 HP +3/+3 for 70 EXP):
        // Note: 3.16 HP/EXP vs 3.57 HP/EXP -> 7F LV gives MORE raw HP per EXP, while B7F LV gives +10/+10 stats too!
        // We already test extra B7F LV in outer loop; dump remaining EXP into 7F LV (+250 HP / 70 EXP)!
        while ex >= 70 {
            ex -= 70; add_hp += 250; atk += 3; def += 3;
        }
        loop {
            let c3 = 20 + t3;
            let cb = 50 + 2 * tb;
            if 500 * cb >= 800 * c3 && m >= c3 {
                m -= c3; t3 += 1; add_hp += 500;
            } else if m >= cb {
                m -= cb; tb += 1; add_hp += 800;
            } else if m >= c3 {
                m -= c3; t3 += 1; add_hp += 500;
            } else {
                break;
            }
        }
        (add_hp, atk, def)
    };

    // Coordinate-greedy + local neighborhood search over (b7f_lv, b7f_def, b7f_atk, gold_atk_buys, gold_def_buys)
    // First find best (n_b7f_lv, n_b7f_def, n_b7f_atk, n_gold_atk, n_gold_def)
    let mut best_final: i64 = i64::MIN;
    let mut best_plan = (0i32, 0i32, 0i32, 0i32, 0i32); // (b7f_lv, b7f_def, b7f_atk, g_atk_steps, g_def_steps)

    let max_lv_buys = (s.exp / 190).min(12);
    let max_d_exp = (s.exp / 50).min(40);
    let eval_state = |s: &GameState, ce: &mut CombatEngine, lv_b: i32, d_exp: i32, a_exp: i32, ga: i32, gd: i32| -> i64 {
        let ex0 = s.exp - lv_b * 190 - d_exp * 50 - a_exp * 50;
        if ex0 < 0 { return i64::MIN; }
        let mut atk = s.atk + lv_b * 10 + a_exp * 3;
        let mut def = s.def + lv_b * 10 + d_exp * 5;
        let mut hp = s.hp + (lv_b as i64) * 600;
        let mut m = s.money;
        let mut t3 = s.shop_3f_times;
        let mut tb = s.shop_b5f_times;
        // Buy ga units of +3 ATK (choosing cheapest between 3F and B5F)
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
        let (dump_hp, fin_a, fin_d) = max_hp_from_leftovers(m, ex0, t3, tb, atk, def);
        hp += dump_hp;
        // Exact vamp damage at base25 (after picking base25 redGem +2 ATK, blueGem +2 DEF, 2x bluePotion +800 HP!)
        let vdmg = ce.calc_damage_cached(
            e_vamp, &wd.enemies[e_vamp],
            fin_a + 2, fin_d + 2, s.agi, s.cri,
            s.atk_critical, s.def_critical,
            s.proof_type, s.proof_lv,
            s.items[IT_AMULET] > 0, s.mdef,
        );
        if vdmg == UNBREAKABLE { return i64::MIN; }
        let hp_x4 = hp * 4;
        if (vdmg as i64) >= hp_x4 + 800 { return i64::MIN; }
        hp_x4 + 800 - (vdmg as i64)
    };

    // Fast coarse-to-fine grid + coordinate ascent over the 5 endgame stat knobs!
    // Probe BOTH: (a) ATK-break build (A > 1200) AND (b) DEF-wall build (D = 1465..1506 -> 0..4k dmg vamp!!)!
    let ga_break = ((1206 - s.atk).max(0) + 2) / 3;
    let ga_max = (ga_break + 36).min(100);
    let gd_wall = ((1506 + s.def_critical - s.def).max(0) + 2) / 3;
    let gd_max = (gd_wall + 6).clamp(64, 180);
    for lv_b in (0..=max_lv_buys).step_by(2) {
        for ga in (0..=ga_max).step_by(6) {
            for gd in (0..=gd_max).step_by(6) {
                let sc_v = eval_state(s, ce, lv_b, 0, 0, ga, gd);
                if sc_v > best_final {
                    best_final = sc_v;
                    best_plan = (lv_b, 0, 0, ga, gd);
                }
            }
        }
    }
    // Probe DEF-wall with ALL EXP dumped into B7F +5 DEF (d_exp) + gold into DEF (gd)!
    for de in (0..=max_d_exp).step_by(2) {
        for gd in (0..=gd_max).step_by(4) {
            let sc_v = eval_state(s, ce, 0, de, 0, 0, gd);
            if sc_v > best_final {
                best_final = sc_v;
                best_plan = (0, de, 0, 0, gd);
            }
        }
    }
    // Probe specifically around ga_break AND around gd_wall cliffs!
    for lv_b in 0..=max_lv_buys {
        for ga in ga_break.saturating_sub(2)..=(ga_break + 16).min(100) {
            for gd in (0..=gd_max).step_by(8) {
                let sc_v = eval_state(s, ce, lv_b, 0, 0, ga, gd);
                if sc_v > best_final {
                    best_final = sc_v;
                    best_plan = (lv_b, 0, 0, ga, gd);
                }
            }
        }
    }
    for de in 0..=max_d_exp {
        let rem_d = ((1506 + s.def_critical - (s.def + de * 5)).max(0) + 2) / 3;
        for gd in rem_d.saturating_sub(20)..=(rem_d + 4).min(180) {
            let sc_v = eval_state(s, ce, 0, de, 0, 0, gd);
            if sc_v > best_final {
                best_final = sc_v;
                best_plan = (0, de, 0, 0, gd);
            }
        }
    }
    // Fine local hill-climbing around best_plan
    let mut improved = true;
    while improved {
        improved = false;
        let (lv_b, de, ae, ga, gd) = best_plan;
        for (dl, dd, da, dga, dgd) in [
            (1,0,0,0,0), (-1,0,0,0,0),
            (0,1,0,0,0), (0,-1,0,0,0),
            (0,0,1,0,0), (0,0,-1,0,0),
            (0,0,0,1,0), (0,0,0,-1,0), (0,0,0,2,0), (0,0,0,-2,0),
            (0,0,0,0,1), (0,0,0,0,-1), (0,0,0,0,2), (0,0,0,0,-2),
        ] {
            let nl = lv_b + dl; let nd = de + dd; let na = ae + da;
            let nga = ga + dga; let ngd = gd + dgd;
            if nl < 0 || nd < 0 || na < 0 || nga < 0 || ngd < 0 { continue; }
            let sc_v = eval_state(s, ce, nl, nd, na, nga, ngd);
            if sc_v > best_final {
                best_final = sc_v;
                best_plan = (nl, nd, na, nga, ngd);
                improved = true;
            }
        }
    }

    // Execute best_plan constructively!
    let (lv_b, de, ae, ga, gd) = best_plan;
    if lv_b > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![0i8; lv_b as usize]); }
    if de > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![2i8; de as usize]); }
    if ae > 0 { let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &vec![1i8; ae as usize]); }
    let mut rem_a = ga * 3;
    while rem_a > 0 {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if rem_a >= 6 && cb <= 2 * c3 + 1 && s.money >= cb {
            let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6;
        } else if s.money >= c3 {
            let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[1]); rem_a -= 3;
        } else if s.money >= cb {
            let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6;
        } else { break; }
    }
    let mut rem_d = gd * 3;
    while rem_d > 0 {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if rem_d >= 6 && cb <= 2 * c3 + 1 && s.money >= cb {
            let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6;
        } else if s.money >= c3 {
            let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[2]); rem_d -= 3;
        } else if s.money >= cb {
            let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6;
        } else { break; }
    }
    // Dump remaining EXP into 7F LV (+250 HP / 70 EXP -> highest HP/EXP!)
    while s.exp >= 70 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
        if !shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { break; }
    }
    // Dump ALL remaining gold into 3F / B5F HP!
    loop {
        let c3 = 20 + s.shop_3f_times;
        let cb = 50 + 2 * s.shop_b5f_times;
        if 500 * cb >= 800 * c3 && s.money >= c3 {
            if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
        } else if s.money >= cb {
            if !shop_action(s, wd, ce, sc, SHOP_B5F, &[0]) { break; }
        } else if s.money >= c3 {
            if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
        } else {
            break;
        }
    }
}

fn is_early_item(b: u16) -> bool {
    matches!(b, 21|22|23|24|26|27|28|29|31|32|33|35|36|37|38|40|63|320)
}
fn is_loot_item(b: u16) -> bool {
    matches!(b, 21|22|23|24|26|27|28|29|31|32|33|63|320)
}
fn is_potion_item(b: u16) -> bool {
    matches!(b, 31|32|33)
}

fn ensure_reach_early(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    g: &Genome,
    tf: usize,
    tx: usize,
    ty: usize,
    adjacent: bool,
    allow_red: bool,
) -> bool {
    let mut dmg_lim = 60;
    for _ in 0..90 {
        let opts = ClearOpts {
            allow_red,
            allow_blue: true,
            allow_yellow: true,
            allow_keydoor: true,
            allow_lava: true,
            adjacent_goal: adjacent,
            max_enemy_dmg: (s.hp - 1).max(1) as i32,
            ..Default::default()
        };
        if clear_path_to(s, wd, ce, sc, tf, tx, ty, opts) {
            return true;
        }
        let sig = (s.hp, s.atk, s.def, s.money, s.exp, s.items[IT_YELLOW_KEY], s.items[IT_BLUE_KEY]);
        harvest_items(s, wd, ce, sc, is_early_item, true, false, false, true, 0, &[]);
        harvest_items(s, wd, ce, sc, is_early_item, true, true, false, true, 80.min((s.hp - 160).max(0) as i32), &[]);

        let mut bought = false;
        let can_shop = step_to_shop_ready(s, wd, ce, sc);
        let key_res = if (s.shops_visited & (1u8 << SHOP_KEY)) != 0 && s.items[IT_YELLOW_KEY] == 0 { 20 } else { 0 };
        if can_shop && (s.shops_visited & (1u8 << SHOP_3F)) != 0 {
            let c3 = 20 + s.shop_3f_times;
            if s.hp < g.p1_hp_thresh as i64 && s.def < 120 && s.money >= c3 + key_res {
                bought = shop_action(s, wd, ce, sc, SHOP_3F, &[0]);
            } else if s.money >= c3 + key_res {
                let prefer_atk = if s.atk < g.p1_a1 { true }
                    else if s.def < g.p1_d1 { false }
                    else if s.atk < g.p1_a2 { true }
                    else if s.def < g.p1_d2 { false }
                    else { s.atk <= s.def + 10 };
                bought = shop_action(s, wd, ce, sc, SHOP_3F, &[if prefer_atk { 1 } else { 2 }]);
            }
        }
        if !bought && can_shop && (s.shops_visited & (1u8 << SHOP_7F)) != 0 && s.exp >= 70 && s.lv < g.p1_max_lv {
            bought = shop_action(s, wd, ce, sc, SHOP_7F, &[0]);
        }
        if !bought && can_shop && (s.shops_visited & (1u8 << SHOP_7F)) != 0 && s.exp >= 20 && s.def < g.p1_exp_def_cap {
            bought = shop_action(s, wd, ce, sc, SHOP_7F, &[2]);
        }
        if bought { continue; }

        let k = sweep_profitable_enemies(s, wd, ce, sc, 1000, dmg_lim.min((s.hp - 30).max(0) as i32), true, true, true, 1, true, 25);
        if k == 0 && dmg_lim < 3500 {
            dmg_lim = (dmg_lim * 2).min(3500);
            continue;
        }
        let nsig = (s.hp, s.atk, s.def, s.money, s.exp, s.items[IT_YELLOW_KEY], s.items[IT_BLUE_KEY]);
        if nsig == sig {
            if can_shop && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 && s.items[IT_RED_KEY] > 2 {
                if shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { continue; }
            }
            if harvest_items(s, wd, ce, sc, is_potion_item, true, true, false, true, (s.hp - 20).max(0) as i32, &[]) > 0 { continue; }
            if can_shop && (s.shops_visited & (1u8 << SHOP_3F)) != 0 && s.money >= 20 + s.shop_3f_times {
                if shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { continue; }
            }
            break;
        }
    }
    false
}

fn prepare_for_boss(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    boss_eid: usize,
    keep_red: i16,
    margin: i64,
    allow_b7f: bool,
) -> bool {
    let skip_sp = [pack_cell(wd.f_mota7, 6, 1), pack_cell(wd.f_base18, 6, 1), pack_cell(wd.f_base24, 6, 11)];
    for _ in 0..60 {
        let d = s.enemy_damage(wd, ce, boss_eid);
        if d != UNBREAKABLE && (d as i64) < s.hp - margin {
            return true;
        }
        let sig = (s.hp, s.atk, s.def, s.money, s.exp, s.items[IT_RED_KEY]);
        harvest_items(s, wd, ce, sc, is_loot_item, true, true, false, true, 120.min((s.hp - 60).max(0) as i32), &skip_sp);
        let d_now = s.enemy_damage(wd, ce, boss_eid);
        if d_now != UNBREAKABLE && (d_now as i64) < s.hp - margin { return true; }

        if step_to_shop_ready(s, wd, ce, sc) {
            let has3 = (s.shops_visited & (1u8 << SHOP_3F)) != 0;
            let hasb = (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
            let hasb7 = allow_b7f && (s.shops_visited & (1u8 << SHOP_B7F)) != 0;
            let c3 = 20 + s.shop_3f_times;
            let cb = 50 + 2 * s.shop_b5f_times;
            let cur_m = if d_now == UNBREAKABLE { -1_000_000_000i64 } else { s.hp - (d_now as i64) };
            let mut best_score = 0.0f64;
            let mut best_op: Option<(usize, i8)> = None;
            let boss_def = wd.enemies[boss_eid].def;

            // If stuck inside heroBase==1 plateau (atk <= boss_def) with huge boss damage, push ATK past boss_def first!
            if (d_now == UNBREAKABLE || d_now > 2500) && s.atk <= boss_def + 6 {
                if hasb && s.money >= cb && cb <= 2 * c3 + 1 {
                    if shop_action(s, wd, ce, sc, SHOP_B5F, &[1]) { continue; }
                } else if has3 && s.money >= c3 {
                    if shop_action(s, wd, ce, sc, SHOP_3F, &[1]) { continue; }
                } else if hasb && s.money >= cb {
                    if shop_action(s, wd, ce, sc, SHOP_B5F, &[1]) { continue; }
                }
            }

            if has3 && s.money >= c3 {
                for (ch, da, dd, dh) in [(1i8, 3, 0, 0i64), (2, 0, 3, 0), (0, 0, 0, 500)] {
                    s.atk += da; s.def += dd;
                    let nd = s.enemy_damage(wd, ce, boss_eid);
                    s.atk -= da; s.def -= dd;
                    if nd != UNBREAKABLE {
                        let gain = ((s.hp + dh) - (nd as i64) - cur_m) as f64;
                        let sc_v = gain / (c3 as f64);
                        if sc_v > best_score { best_score = sc_v; best_op = Some((SHOP_3F, ch)); }
                    }
                }
            }
            if hasb && s.money >= cb {
                for (ch, da, dd, dh) in [(1i8, 6, 0, 0i64), (2, 0, 6, 0), (0, 0, 0, 800)] {
                    s.atk += da; s.def += dd;
                    let nd = s.enemy_damage(wd, ce, boss_eid);
                    s.atk -= da; s.def -= dd;
                    if nd != UNBREAKABLE {
                        let gain = ((s.hp + dh) - (nd as i64) - cur_m) as f64;
                        let sc_v = gain / (cb as f64);
                        if sc_v > best_score { best_score = sc_v; best_op = Some((SHOP_B5F, ch)); }
                    }
                }
            }
            let exp_k = if s.proof_type == PROOF_TYRANT && s.proof_lv < 3 && s.lv >= 35 { 100 } else { 0 };
            if hasb7 && s.exp >= 190 + exp_k {
                s.atk += 10; s.def += 10;
                let nd = s.enemy_damage(wd, ce, boss_eid);
                s.atk -= 10; s.def -= 10;
                if nd != UNBREAKABLE {
                    let gain = ((s.hp + 600) - (nd as i64) - cur_m) as f64;
                    let sc_v = gain / 400.0;
                    if sc_v > best_score { best_op = Some((SHOP_B7F, 0)); }
                }
            }
            if let Some((sid, ch)) = best_op {
                if shop_action(s, wd, ce, sc, sid, &[ch]) { continue; }
            }
            if s.money >= cb && hasb && cb <= 2 * c3 + 1 {
                if shop_action(s, wd, ce, sc, SHOP_B5F, &[1]) { continue; }
            } else if s.money >= c3 && has3 {
                if shop_action(s, wd, ce, sc, SHOP_3F, &[1]) { continue; }
            }
            // If out of cash for next shop buy, sell spare redKeys immediately instead of fighting damage enemies!
            if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 && s.items[IT_RED_KEY] > keep_red {
                if shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { continue; }
            }
        }
        // Only sweep 0-damage freebies inside prepare_for_boss so we NEVER lose HP preparing for a boss!
        let k = sweep_profitable_enemies(s, wd, ce, sc, 1000, 0, true, false, true, 5, true, 40);
        if k > 0 { continue; }
        if (s.hp, s.atk, s.def, s.money, s.exp, s.items[IT_RED_KEY]) == sig {
            if harvest_items(s, wd, ce, sc, is_potion_item, true, false, false, true, 0, &skip_sp) > 0 { continue; }
            if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 && s.items[IT_RED_KEY] > keep_red && step_to_shop_ready(s, wd, ce, sc) {
                if shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { continue; }
            }
            if (s.shops_visited & (1u8 << SHOP_7F)) != 0 && s.exp >= 70 && step_to_shop_ready(s, wd, ce, sc) {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { continue; }
            }
            break;
        }
    }
    let d = s.enemy_damage(wd, ce, boss_eid);
    d != UNBREAKABLE && (d as i64) < s.hp
}

/// Complete constructive 57-floor game solver for Brave (勇者之证) and Tyrant (霸者之证).
/// Returns Ok(GameState) if won with legal route, or Err(stage_code) if a genome failed.
pub fn solve_combat_emblem(
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    g: &Genome,
    record_route: bool,
) -> Result<GameState, u8> {
    let mut s = GameState::new(wd, record_route);
    let saved_doors = seal_wasted(&mut s, wd, g.emblem, g.open_b9_shortcut);
    macro_rules! fail {
        ($code:expr) => {{
            if record_route {
                eprintln!(
                    "STAGE {} FAIL: floor={} ({},{}) hp={} lv={} atk={}({}) def={}({}) agi={} $={} exp={} K={}/{}/{}/{} kd={} kn={} P={}:{} pois={} weak={}",
                    $code, wd.floor_ids[s.floor as usize], s.x, s.y, s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical,
                    s.agi, s.money, s.exp, s.items[0], s.items[1], s.items[2], s.items[3], s.items[IT_KEYDOOR], s.items[IT_KNIFE],
                    s.proof_type, s.proof_lv, s.poison, s.weak
                );
            }
            return Err($code);
        }};
    }

    let e_bad_p = wd.enemy_idx("badPrincess");
    let e_bad_h = wd.enemy_idx("badHero");
    let e_dragon = wd.enemy_idx("magicDragon");
    let e_rk = wd.enemy_idx("redKnight");
    let e_wg = wd.enemy_idx("whiteGhost");
    let e_rs = wd.enemy_idx("redSwordsman");
    let e_rg = wd.enemy_idx("redGuard");
    let e_pb = wd.enemy_idx("poisonBat");
    let e_pz = wd.enemy_idx("poisonZombie");
    let e_dk = wd.enemy_idx("darkKnight");
    let e_redking = wd.enemy_idx("redKing");
    let e_e336 = wd.enemy_idx("E336");
    let e_bmag = wd.enemy_idx("blackMagician");
    let e_vamp = wd.enemy_idx("vamp");
    let e_sol = wd.enemy_idx("soldier");
    let e_yk = wd.enemy_idx("yellowKing");
    let e_rw = wd.enemy_idx("redWizard");
    let e_zk = wd.enemy_idx("zombieKnight");
    let e_bk = wd.enemy_idx("blueKnight");
    let e_gs = wd.enemy_idx("ghostSkeleton");
    let e_bg = wd.enemy_idx("blueGuard");
    let e_gk = wd.enemy_idx("greenKing");
    let e_wk = wd.enemy_idx("whiteKing");
    let e_bw = wd.enemy_idx("brownWizard");
    let e_sw = wd.enemy_idx("swordsman");
    let e_sr = wd.enemy_idx("steelRock");
    let sr_mask = 1u64 << e_sr;

    let skip_late_sp = [
        pack_cell(wd.f_mota7, 6, 1),
        pack_cell(wd.f_base18, 6, 1),
        pack_cell(wd.f_base24, 6, 11),
    ];

    // Helper for bumping a shop NPC to register it cleanly
    let visit_shop_npc = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, f: usize, x: usize, y: usize, sid: usize| -> bool {
        if !goto_and_act(s, wd, ce, sc, f, x, y, MODE_AUTO, true) { return false; }
        let leave: i8 = match sid { SHOP_ACQ => 3, SHOP_DOOR => 1, _ => -1 };
        if s.active_shop == sid as u8 {
            return s.apply_shop_choice(sid as u8, leave);
        }
        true
    };

    // =========================================================================
    // PHASE 1: MAIN0 -> MAIN20 (badPrincess) -> MOTA5 (Brave/Tyrant) -> Lv1!
    // =========================================================================
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_main3, 4, 8, ClearOpts { allow_blue: false, adjacent_goal: true, ..Default::default() }) { return Err(1); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_main3, 4, 8, SHOP_3F) { return Err(2); }
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main3, 3, 10, ClearOpts { allow_blue: false, ..Default::default() });
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main2, 10, 9, ClearOpts { allow_blue: false, ..Default::default() });
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main1, 2, 10, ClearOpts::default());
    harvest_items(&mut s, wd, ce, sc, is_early_item, true, false, false, true, 60, &[]);
    while s.money >= 20 + s.shop_3f_times && s.atk < 18 {
        if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[1]) { break; }
    }
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_main4, 4, 6, ClearOpts::default()) { return Err(3); } // sword1
    harvest_items(&mut s, wd, ce, sc, is_early_item, true, true, false, true, 120, &[]);
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main4, 8, 4, ClearOpts::default()); // Lvupfly
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main4, 2, 4, ClearOpts::default());
    if clear_path_to(&mut s, wd, ce, sc, wd.f_main4, 7, 4, ClearOpts { adjacent_goal: true, ..Default::default() }) && s.money >= 15 {
        if goto_and_act(&mut s, wd, ce, sc, wd.f_main4, 7, 4, MODE_AUTO, true) && s.active_dialog == 1 {
            s.apply_dialog_choice(wd, 0);
        }
    }
    let _ = ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main5, 6, 6, false, false);
    let _ = ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main6, 6, 1, false, false);
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main7, 3, 10, true, false) { return Err(4); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_main7, 3, 10, SHOP_7F) { return Err(5); }
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main5, 3, 10, ClearOpts { allow_blue: false, ..Default::default() });
    if clear_path_to(&mut s, wd, ce, sc, wd.f_main5, 8, 1, ClearOpts { allow_blue: false, adjacent_goal: true, ..Default::default() }) && s.money >= 40 {
        if goto_and_act(&mut s, wd, ce, sc, wd.f_main5, 8, 1, MODE_AUTO, true) && s.active_dialog == 2 {
            s.apply_dialog_choice(wd, 0);
        }
    }
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main8, 10, 8, true, false) { return Err(6); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main8, 10, 8, MODE_AUTO, true) { return Err(7); } // FLY!
    for (mx, my) in [(11, 8), (10, 9), (11, 9)] {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main8, mx, my, ClearOpts { allow_blue: false, ..Default::default() });
    }
    let _ = ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main9, 11, 6, false, false);
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main6, 1, 1, false, false) { return Err(8); } // shield3
    // Buy surplus DEF before climbing main10 -> main11 so main10 isn't lethal!
    if step_to_shop_ready(&mut s, wd, ce, sc) {
        while s.def < g.p1_d1 && s.money >= 20 + s.shop_3f_times {
            if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[2]) { break; }
        }
        if s.hp < g.p1_hp_thresh as i64 && s.money >= 20 + s.shop_3f_times {
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_3F, &[0]);
        }
    }
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main11, 11, 1, false, false) { return Err(9); }
    for fid in [wd.f_main12, wd.f_main13, wd.f_main14] {
        let (dx, dy) = wd.down_floor[fid];
        if dx != 255 {
            if !ensure_reach_early(&mut s, wd, ce, sc, g, fid, dx as usize, dy as usize, false, false) { return Err(10); }
        }
    }
    let _ = ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main15, 6, 11, false, false);
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main15, 9, 1, true, false) { fail!(11); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_main15, 9, 1, SHOP_ACQ) { return Err(12); }

    // Raise DEF & ATK smoothly to sweep main2 keyShop + main14 appraiser + main18 sword2 + main20 badPrincess!
    if step_to_shop_ready(&mut s, wd, ce, sc) {
        while s.items[IT_RED_KEY] > 2 && s.def < g.p1_post_acq_def {
            if !shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
            while s.def < g.p1_post_acq_def && s.money >= 20 + s.shop_3f_times {
                if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[2]) { break; }
            }
        }
        while s.atk < g.p1_post_acq_atk && s.money >= 20 + s.shop_3f_times {
            if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[1]) { break; }
        }
    }
    harvest_items(&mut s, wd, ce, sc, is_early_item, true, true, false, true, 0, &[]);
    sweep_profitable_enemies(&mut s, wd, ce, sc, 100, 0, true, false, true, 60, true, 20);
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main2, 6, 2, true, true) { return Err(13); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_main2, 6, 2, SHOP_KEY) { return Err(14); }
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main14, 2, 1, true, false) { return Err(15); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, true) { return Err(16); } // Appraiser talk #1
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main14, 11, 3, ClearOpts::default()); // Lvupfly
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, 6, 8, ClearOpts { allow_blue: false, ..Default::default() }); // bigKey

    for (fid, tx, ty) in [
        (wd.f_main15, 1, 1), (wd.f_main16, 10, 11), (wd.f_main17, 6, 4), (wd.f_main17, 8, 1),
        (wd.f_main18, 6, 1), (wd.f_main18, 1, 10), // sword2!
        (wd.f_main19, 9, 3), (wd.f_main19, 2, 11), (wd.f_main19, 10, 11),
    ] {
        let _ = ensure_reach_early(&mut s, wd, ce, sc, g, fid, tx, ty, false, false);
    }
    // Clear main12 redDoor room (net 0 redKey + shield1 + $200 + bigKey!)
    if s.items[IT_RED_KEY] >= 1 && s.get_block(wd.f_main12, 11, 7) == 19 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_main12, 11, 10, ClearOpts { allow_red: true, ..Default::default() }) {
            for (rx, ry) in [(10, 8), (11, 8), (10, 9), (11, 9), (8, 8), (10, 10)] {
                let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, rx, ry, ClearOpts { allow_red: true, ..Default::default() });
            }
        }
    }
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main17, 6, 11, ClearOpts::default()); // shield2!
    sweep_profitable_enemies(&mut s, wd, ce, sc, 100, 0, true, true, true, 60, true, 20);
    harvest_items(&mut s, wd, ce, sc, is_early_item, true, true, false, true, 0, &[]);
    prepare_for_boss(&mut s, wd, ce, sc, e_bad_p, 1, 120, false);
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main20, 6, 2, false, false) { fail!(17); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true) { fail!(18); } // badPrincess!
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true) { fail!(19); } // pickaxe!
    harvest_items(&mut s, wd, ce, sc, is_early_item, true, false, false, true, 0, &[]);

    // Return pickaxe to main2 thief -> open base1/base2 -> get magicKey -> octopus -> MOTA1..5!
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main2, 6, 2, MODE_AUTO, true) { fail!(20); }
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_base2, 6, 6, true, false) { fail!(21); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, true) { fail!(22); } // magicKey!
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main15, 6, 4, false, true) { fail!(23); } // octopus!
    if !cure_weak(&mut s, wd, ce, sc, 0) { fail!(24); }
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_main17, 3, 1, false, true) { fail!(25); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 3, 1, MODE_AUTO, true) { fail!(26); } // enter MOTA1!

    for (mf, mx, my) in [(wd.f_mota2, 6, 11), (wd.f_mota3, 10, 11), (wd.f_mota3, 6, 1), (wd.f_mota4, 6, 11), (wd.f_mota5, 11, 11)] {
        if !ensure_reach_early(&mut s, wd, ce, sc, g, mf, mx, my, false, true) { fail!(27); }
    }
    prepare_for_boss(&mut s, wd, ce, sc, e_bad_h, 1, 60, false);

    // Pick Brave (11,1) or Tyrant (6,1) on MOTA5!
    let (px, py) = if g.emblem == PROOF_BRAVE { (11, 1) } else { (6, 1) };
    if !ensure_reach_early(&mut s, wd, ce, sc, g, wd.f_mota5, px, py, false, true) { fail!(28); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, true) { fail!(29); } // trigger badHero
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, true) { fail!(30); } // beat badHero!
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, true) { fail!(31); } // Appraise Lv1!
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, true) { fail!(32); } // Open base2 (1,1)!
    if record_route { eprintln!("  [P1 DONE] hp={} lv={} A={} D={} $={} exp={} P={}:{} t3={}", s.hp, s.lv, s.atk, s.def, s.money, s.exp, s.proof_type, s.proof_lv, s.shop_3f_times); }

    // =========================================================================
    // PHASE 2: B5F/B7F SHOPS -> SWORD3 -> MOTA6 -> LV=20 -> EMBLEM LV2!
    // =========================================================================
    let base_early_basket = [(e_wk, 6), (e_sw, 6), (e_zk, 8), (e_bk, 8), (e_gs, 8), (e_gk, 6), (e_bw, 6), (e_bg, 6)];
    let base_mid_basket = [(e_gs, 6), (e_bg, 6), (e_gk, 6), (e_bw, 6), (e_yk, 10)];

    let try_upgrade_emblem = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch| {
        if s.proof_lv == 1 && s.lv >= 20 {
            if g.emblem == PROOF_BRAVE {
                if s.money < 500 && s.items[IT_RED_KEY] >= 2 && step_to_shop_ready(s, wd, ce, sc) {
                    let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]);
                }
                if s.money >= 500 && clear_path_to(s, wd, ce, sc, wd.f_main0, 9, 2, ClearOpts { adjacent_goal: true, ..Default::default() }) {
                    if goto_and_act(s, wd, ce, sc, wd.f_main0, 9, 2, MODE_AUTO, true) && s.active_dialog == 5 {
                        s.apply_dialog_choice(wd, 0);
                    }
                }
            } else if g.emblem == PROOF_TYRANT {
                if clear_path_to(s, wd, ce, sc, wd.f_main1, 2, 2, ClearOpts { adjacent_goal: true, ..Default::default() }) {
                    let _ = goto_and_act(s, wd, ce, sc, wd.f_main1, 2, 2, MODE_AUTO, true);
                }
            }
        }
        if s.proof_lv == 2 && s.lv >= 35 {
            if g.emblem == PROOF_BRAVE && s.items[IT_RED_KEY] >= 1 && s.atk > 760 {
                if clear_path_to(s, wd, ce, sc, wd.f_base14, 3, 11, ClearOpts { allow_red: true, adjacent_goal: true, max_enemy_dmg: 8000, ..Default::default() }) {
                    let _ = goto_and_act(s, wd, ce, sc, wd.f_base14, 3, 11, MODE_AUTO, true);
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_base14, 1, 10, ClearOpts { allow_red: true, max_enemy_dmg: 4000, ..Default::default() });
                }
            } else if g.emblem == PROOF_TYRANT && s.exp >= 100 {
                if clear_path_to(s, wd, ce, sc, wd.f_main19, 5, 1, ClearOpts { adjacent_goal: true, max_enemy_dmg: 15000, ..Default::default() }) {
                    if goto_and_act(s, wd, ce, sc, wd.f_main19, 5, 1, MODE_AUTO, true) && s.active_dialog == 6 {
                        s.apply_dialog_choice(wd, 0);
                    }
                }
            }
        }
    };

    let reach_mid = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch,
                     fid: usize, tx: usize, ty: usize, adj: bool, allow_red: bool,
                     basket: &[(usize, i32)], atk_ratio: i32, keep_red: i16, lv_t: i32, max_ed: i32, prot_mask: u64| -> bool {
        let hp_min: i64 = if lv_t <= 1 { 1050 } else if lv_t <= 20 { 1400 } else { 1800 };
        for _ in 0..24 {
            if s.poison { let _ = cure_poison(s, wd, ce, sc, 0); }
            if s.weak { let _ = cure_weak(s, wd, ce, sc, 0); }
            try_upgrade_emblem(s, ce, sc);
            let opts = ClearOpts {
                allow_red,
                allow_blue: true,
                allow_yellow: true,
                allow_keydoor: true,
                allow_lava: true,
                adjacent_goal: adj,
                max_enemy_dmg: max_ed.min((s.hp - 1).max(1) as i32),
                protected_mask: prot_mask,
                hard_protect: prot_mask != 0,
                ..Default::default()
            };
            if clear_path_to(s, wd, ce, sc, fid, tx, ty, opts) { return true; }
            let can_blue_free = s.items[IT_BLUE_KEY] > 1;
            harvest_items(s, wd, ce, sc, is_loot_item, true, can_blue_free, false, true, ((s.hp / 3).min(450)).max(0) as i32, &skip_late_sp);
            if s.hp < hp_min {
                harvest_items(s, wd, ce, sc, is_potion_item, true, false, false, true, ((s.hp / 2).min(200)).max(0) as i32, &skip_late_sp);
            }
            // Only buy HP if genuinely below low hp_min AND prefer whichever shop gives MORE HP/$!
            if s.hp < hp_min && step_to_shop_ready(s, wd, ce, sc) {
                while s.hp < hp_min {
                    let c3 = 20 + s.shop_3f_times;
                    let cb = 50 + 2 * s.shop_b5f_times;
                    if (s.shops_visited & (1u8 << SHOP_B7F)) != 0 && s.exp >= 190 + if s.proof_type == PROOF_TYRANT && s.proof_lv < 3 && s.lv >= 35 { 100 } else { 0 } {
                        if !shop_action(s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                    } else if s.money >= c3 && ((s.shops_visited & (1u8 << SHOP_B5F)) == 0 || 500 * cb >= 800 * c3) {
                        if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
                    } else if (s.shops_visited & (1u8 << SHOP_B5F)) != 0 && s.money >= cb {
                        if !shop_action(s, wd, ce, sc, SHOP_B5F, &[0]) { break; }
                    } else if s.money >= c3 {
                        if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
                    } else {
                        break;
                    }
                }
            }
            let key_res = if (s.shops_visited & (1u8 << SHOP_KEY)) != 0 {
                (if s.items[IT_YELLOW_KEY] < 1 { 20 } else { 0 }) + (if lv_t >= 35 && s.items[IT_BLUE_KEY] < 1 { 80 } else { 0 })
            } else { 0 };
            let keep_g = key_res;
            let acap = if lv_t < 35 { 9999 } else if s.atk_critical >= 150 { g.atk_cap_late + 50 } else { g.atk_cap_late };
            buy_marginal_optimal(s, wd, ce, sc, basket, atk_ratio, keep_g, keep_red, g.use_b7f_lv_post35 || s.lv < lv_t, lv_t, 25, 150, acap);
            try_upgrade_emblem(s, ce, sc);
            let safe_dmg = ((s.hp / 2).min(1800)).max(0) as i32;
            let k = sweep_profitable_enemies(s, wd, ce, sc, g.roi_farm_thresh.min(35), safe_dmg, true, s.items[IT_BLUE_KEY] > 1, true, 16, true, (hp_min / 2).min(900));
            if k == 0 && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 && s.items[IT_RED_KEY] > keep_red && step_to_shop_ready(s, wd, ce, sc) {
                let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]);
            } else if k == 0 && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 && s.money < (20 + s.shop_3f_times).max(key_res) && s.items[IT_YELLOW_KEY] > 3 && step_to_shop_ready(s, wd, ce, sc) {
                let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &[0]);
            } else if k == 0 && step_to_shop_ready(s, wd, ce, sc) {
                // Force an unstick buy: if any basket enemy is UNBREAKABLE or stuck in heroBase==1 -> ATK, else DEF if < max mAtk!
                let c3 = 20 + s.shop_3f_times;
                let cb = 50 + 2 * s.shop_b5f_times;
                let need_atk = basket.iter().any(|&(eid, _)| {
                    let d = s.enemy_damage(wd, ce, eid);
                    d == UNBREAKABLE || (s.atk < acap && d > 250 && s.atk <= wd.enemies[eid].def && !has_special(wd.enemies[eid].sp_mask, 3) && !has_special(wd.enemies[eid].sp_mask, 31))
                });
                let max_matk = basket.iter().map(|&(eid, _)| if has_special(wd.enemies[eid].sp_mask, 30) { 0 } else { wd.enemies[eid].atk }).max().unwrap_or(0);
                let choice: i8 = if s.hp < hp_min { 0 } else if need_atk { 1 } else if s.def < max_matk || s.atk >= acap { 2 } else { 1 };
                let exp_k = if s.proof_type == PROOF_TYRANT && s.proof_lv < 3 && s.lv >= 35 { 100 } else { 0 };
                if (s.shops_visited & (1u8 << SHOP_B5F)) != 0 && s.money >= cb + key_res && cb <= 2 * c3 + 1 {
                    let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[choice]);
                } else if s.money >= c3 + key_res {
                    let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[choice]);
                } else if (s.shops_visited & (1u8 << SHOP_B5F)) != 0 && s.money >= cb + key_res {
                    let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[choice]);
                } else if (s.shops_visited & (1u8 << SHOP_B7F)) != 0 && s.exp >= 190 + exp_k {
                    let _ = shop_action(s, wd, ce, sc, SHOP_B7F, &[0]);
                } else if (s.shops_visited & (1u8 << SHOP_7F)) != 0 && s.exp >= 70 + exp_k && (s.lv == 19 || s.lv == 34) {
                    let _ = shop_action(s, wd, ce, sc, SHOP_7F, &[0]);
                } else if s.hp < 3500 && s.money >= c3 {
                    // Last-resort HP buy if stats can't unstick a tight fight
                    let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[0]);
                }
            }
        }
        false
    };

    for (fid, tx, ty) in [(wd.f_base3, 1, 1), (wd.f_base4, 11, 11), (wd.f_base5, 6, 1)] {
        if !reach_mid(&mut s, ce, sc, fid, tx, ty, false, false, &base_early_basket, g.b5_atk_ratio, 1, 1, 8000, 0) { fail!(33); }
    }
    if !reach_mid(&mut s, ce, sc, wd.f_base5, 10, 8, true, false, &base_early_basket, g.b5_atk_ratio, 1, 1, 8000, 0) { fail!(33); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_base5, 10, 8, SHOP_B5F) { fail!(34); }
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 120, &skip_late_sp);
    buy_marginal_optimal(&mut s, wd, ce, sc, &base_early_basket, g.b5_atk_ratio, 0, 1, false, 1, 30, 150, 9999);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh, 250, true, true, true, 40, true, 700);

    for (fid, tx, ty) in [(wd.f_base6, 11, 1), (wd.f_base7, 1, 1)] {
        if !reach_mid(&mut s, ce, sc, fid, tx, ty, false, false, &base_early_basket, g.b5_atk_ratio, 1, 1, 10000, 0) { fail!(35); }
    }
    if !reach_mid(&mut s, ce, sc, wd.f_base7, 3, 4, true, false, &base_early_basket, g.b5_atk_ratio, 1, 1, 10000, 0) { fail!(35); }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_base7, 3, 4, SHOP_B7F) { fail!(36); }
    if !reach_mid(&mut s, ce, sc, wd.f_base7, 4, 8, true, false, &base_early_basket, g.b5_atk_ratio, 1, 20, 10000, 0) { fail!(37); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 4, 8, MODE_AUTO, true) { fail!(38); } // +10 keydoors!
    if !reach_mid(&mut s, ce, sc, wd.f_base7, 1, 8, false, false, &base_early_basket, g.b5_atk_ratio, 1, 20, 12000, 0) { fail!(39); } // sword3!

    // Grab base8 Lvupfly + base9 MOTA6 + main11 Lvupfly & greenKey!
    let _ = reach_mid(&mut s, ce, sc, wd.f_base8, 3, 5, false, false, &base_mid_basket, g.b5_atk_ratio, 3, 20, 12000, 0);
    if reach_mid(&mut s, ce, sc, wd.f_base9, 5, 1, false, false, &base_mid_basket, g.b5_atk_ratio, 3, 20, 12000, 0) {
        if goto_and_act(&mut s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, true) {
            for (tx, ty) in [(6, 3), (6, 2), (6, 1)] {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota6, tx, ty, MODE_AUTO, true);
            }
            if g.open_mota6_def && s.items[IT_RED_KEY] >= 4 {
                if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, ClearOpts { allow_red: true, ..Default::default() }) {
                    harvest_items(&mut s, wd, ce, sc, |b| b == 28, false, false, false, false, 0, &skip_late_sp);
                }
            }
            if g.open_mota6_atk && s.items[IT_RED_KEY] >= 3 {
                if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, ClearOpts { allow_red: true, ..Default::default() }) {
                    harvest_items(&mut s, wd, ce, sc, |b| b == 27, false, false, false, false, 0, &skip_late_sp);
                }
            }
        }
    }
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main11, 1, 4, ClearOpts { allow_red: true, ..Default::default() });
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main11, 1, 7, ClearOpts { allow_red: true, ..Default::default() });

    let lv2_gold_res = if g.emblem == PROOF_BRAVE { 500 } else { 0 };
    for _ in 0..8 {
        buy_marginal_optimal(&mut s, wd, ce, sc, &base_mid_basket, g.b5_atk_ratio, lv2_gold_res, 2, true, 20, 25, 100, 9999);
        try_upgrade_emblem(&mut s, ce, sc);
        if s.proof_lv >= 2 { break; }
        sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh.max(45), 600, true, true, true, 30, true, 1200);
        harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 150, &skip_late_sp);
    }
    try_upgrade_emblem(&mut s, ce, sc);
    // Guarantee shield1 (main12 8,8: +13 DEF, -5 dc -> dc=5 endgame!) + free redKey/bigKey/$200!
    if s.get_block(wd.f_main12, 8, 8) == 36 && (s.get_block(wd.f_main12, 11, 7) == 0 || s.items[IT_RED_KEY] >= 1) {
        for (rx, ry) in [(11, 10), (10, 8), (11, 8), (10, 9), (11, 9), (10, 10), (8, 8)] {
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, rx, ry, ClearOpts { allow_red: true, ..Default::default() });
        }
    }
    if record_route { eprintln!("  [P2 DONE] hp={} lv={} A={} D={} $={} exp={} P={}:{} t3={} tb={}", s.hp, s.lv, s.atk, s.def, s.money, s.exp, s.proof_type, s.proof_lv, s.shop_3f_times, s.shop_b5f_times); }

    // =========================================================================
    // PHASE 3: BASE10..BASE17 -> DOORSHOP -> SWORD4 -> MOTA7 -> LV=35 EMBLEM LV3 -> DRAGON + KNIFE x5!
    // =========================================================================
    let b14_basket = [(e_yk, 6), (e_rw, 2), (e_sol, 8)];
    for (fid, tx, ty, adj, ared) in [
        (wd.f_base10, 5, 1, false, false), (wd.f_base11, 7, 11, false, false), (wd.f_base12, 11, 1, false, false),
        (wd.f_base13, 11, 5, false, false), (wd.f_base14, 11, 11, false, false), (wd.f_base14, 9, 11, false, false),
        (wd.f_base14, 7, 11, true, true),
    ] {
        if !reach_mid(&mut s, ce, sc, fid, tx, ty, adj, ared, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0) { fail!(40); }
    }
    if !visit_shop_npc(&mut s, ce, sc, wd.f_base14, 7, 11, SHOP_DOOR) { fail!(40); }

    if g.grab_b15_shoes {
        let _ = reach_mid(&mut s, ce, sc, wd.f_base15, 2, 2, false, false, &b14_basket, g.b14_atk_ratio, 2, 35, 18000, 0);
    }
    let _ = reach_mid(&mut s, ce, sc, wd.f_base15, 9, 7, false, false, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0);
    if g.buy_amulet {
        if reach_mid(&mut s, ce, sc, wd.f_base16, 1, 7, true, false, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0) {
            if s.money < 700 && s.items[IT_RED_KEY] >= 2 { let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &[2]); }
            if s.money >= 700 && goto_and_act(&mut s, wd, ce, sc, wd.f_base16, 1, 7, MODE_AUTO, true) && s.active_dialog == 4 {
                s.apply_dialog_choice(wd, 0);
            }
        }
    } else {
        let _ = reach_mid(&mut s, ce, sc, wd.f_base16, 9, 11, false, false, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0);
    }

    // Grab base17 sword4 (11,11) -> MOTA7 AGI+4!
    if !reach_mid(&mut s, ce, sc, wd.f_base17, 9, 11, false, false, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0) { fail!(41); }
    if !reach_mid(&mut s, ce, sc, wd.f_base17, 11, 11, false, false, &b14_basket, g.b14_atk_ratio, 2, 35, 25000, 0) { fail!(41); }
    if goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 11, 11, MODE_AUTO, true) && s.floor as usize == wd.f_mota7 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 11, 1, ClearOpts { adjacent_goal: true, ..Default::default() }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota7, 11, 1, MODE_AUTO, true);
        }
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 8, 11, ClearOpts::default());
        harvest_items(&mut s, wd, ce, sc, |b| b == 63 || b == 27 || b == 28, true, true, false, false, 0, &skip_late_sp);
    }
    if record_route { eprintln!("  [MOTA7  ] hp={} lv={} A={} D={} $={} exp={} P={}:{} t3={} tb={}", s.hp, s.lv, s.atk, s.def, s.money, s.exp, s.proof_type, s.proof_lv, s.shop_3f_times, s.shop_b5f_times); }

    // Reach Lv35 + Emblem Lv3 (Tyrant) & sweep ALL free/cheap main0..base17 enemies BEFORE base18 / Dragon!
    let b18_basket = [(e_rk, 12), (e_wg, 12)];
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, false, false, true, 200, &skip_late_sp);
    sweep_profitable_enemies(&mut s, wd, ce, sc, 1000, 0, false, false, true, 300, true, 400);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh, 500, true, false, true, 250, true, 1600);
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 300, &skip_late_sp);
    for _ in 0..8 {
        buy_marginal_optimal(&mut s, wd, ce, sc, &b18_basket, g.b14_atk_ratio, 100, 4, true, 35, 35, 300, g.atk_cap_late);
        try_upgrade_emblem(&mut s, ce, sc);
        if s.lv >= 35 && (g.emblem != PROOF_TYRANT || s.proof_lv == 3) { break; }
        sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh.max(30), 800, true, false, true, 40, true, 1400);
        harvest_items(&mut s, wd, ce, sc, is_loot_item, true, false, false, true, 300, &skip_late_sp);
    }
    try_upgrade_emblem(&mut s, ce, sc);

    // Enter base18 (6,9) + optional shield4 BEFORE magicDragon for huge free keys/gems/EXP!
    if !reach_mid(&mut s, ce, sc, wd.f_base18, 6, 9, false, false, &b18_basket, g.b20_atk_ratio, 4, 35, 30000, 0) { fail!(44); }
    if g.buy_shield4 && s.items[IT_RED_KEY] >= 4 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base15, 11, 3, ClearOpts { allow_red: true, max_enemy_dmg: 15000, ..Default::default() });
    }
    try_upgrade_emblem(&mut s, ce, sc);

    prepare_for_boss(&mut s, wd, ce, sc, e_dragon, 4, 500, true);
    try_upgrade_emblem(&mut s, ce, sc);
    if !reach_mid(&mut s, ce, sc, wd.f_base10, 6, 9, true, true, &[(e_dragon, 6)], g.b14_atk_ratio, 4, 35, 40000, 0) { fail!(42); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base10, 6, 9, MODE_AUTO, true) { fail!(42); } // magicDragon!
    if !reach_mid(&mut s, ce, sc, wd.f_base10, 6, 3, false, true, &b18_basket, g.b14_atk_ratio, 4, 35, 30000, 0) { fail!(43); } // knife x5!

    // =========================================================================
    // PHASE 4: BASE19..24 (5x KNIFE -> I337) -> MOTA9 SWORD5 -> MOTA10 SHIELD5 -> BASE18 4 CORNERS!
    // =========================================================================
    let b20_basket = [(e_rk, 8), (e_wg, 12)];
    let b21_basket = [(e_wg, 8), (e_rs, 14), (e_rg, 8)];
    let b23_basket = [(e_rs, 8), (e_rg, 10), (e_pb, 8), (e_pz, 8)];
    let b24_basket = [(e_dk, 8), (e_redking, 4), (e_vamp, 2)];

    // Harvest all reachable low-cost gold/EXP/gems/potions from main0..base18 now that we have sword4 + Lv3!
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, false, false, true, 200, &skip_late_sp);
    sweep_profitable_enemies(&mut s, wd, ce, sc, 1000, 0, false, false, true, 300, true, 400);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh, 450, true, false, true, 250, true, 1600);
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 250, &skip_late_sp);

    if !g.skip_mota10 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_base17, 1, 11, ClearOpts { adjacent_goal: true, max_enemy_dmg: 20000, ..Default::default() }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 1, 11, MODE_AUTO, true);
        }
        if clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 4, 8, ClearOpts { adjacent_goal: true, max_enemy_dmg: 20000, ..Default::default() }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 4, 8, MODE_AUTO, true);
        }
    }

    buy_marginal_optimal(&mut s, wd, ce, sc, &b20_basket, g.b20_atk_ratio, 100, 4, g.use_b7f_lv_post35, 35, 45, 300, g.atk_cap_late);
    try_upgrade_emblem(&mut s, ce, sc);

    // Enter base19 (8,4) -> base20 (8,1) -> base20 (4,8)! (Split waypoints so HP & gold flow smoothly!)
    let _ = reach_mid(&mut s, ce, sc, wd.f_base19, 8, 4, false, false, &b20_basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask);
    let _ = reach_mid(&mut s, ce, sc, wd.f_base20, 8, 1, false, false, &b20_basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask);
    // Helper: reach adjacent to a steelRock WITHOUT killing it with Tyrant Lv3 armor-pierce, then knife + clear!
    let use_knife_on = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch,
                        fid: usize, tx: usize, ty: usize, basket: &[(usize, i32)]| -> bool {
        if s.get_block(fid, tx, ty) == 0 { return true; }
        if !reach_mid(s, ce, sc, fid, tx, ty, true, false, basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask) { return false; }
        if s.get_block(fid, tx, ty) == 0 { return true; }
        if !goto_and_act(s, wd, ce, sc, fid, tx, ty, MODE_KNIFE, true) { return false; }
        goto_and_act(s, wd, ce, sc, fid, tx, ty, MODE_AUTO, true)
    };

    if !use_knife_on(&mut s, ce, sc, wd.f_base20, 4, 8, &b20_basket) { fail!(47); }
    // Base20 (3,8..10) & (5,8..10) guard 6 FREE redKeys ($3,000!!): fight all 3 left + 3 right while weak -> ONLY 1 weakWine!
    for py in [8, 9, 10] {
        let _ = reach_mid(&mut s, ce, sc, wd.f_base20, 2, py, false, false, &b21_basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask);
    }
    for py in [8, 9, 10] {
        let _ = reach_mid(&mut s, ce, sc, wd.f_base20, 6, py, false, false, &b21_basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask);
    }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    if !use_knife_on(&mut s, ce, sc, wd.f_base20, 4, 10, &b21_basket) { fail!(48); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base20, 4, 11, MODE_AUTO, true) { fail!(49); }

    if !use_knife_on(&mut s, ce, sc, wd.f_base21, 11, 7, &b21_basket) { fail!(51); }
    if !reach_mid(&mut s, ce, sc, wd.f_base21, 6, 7, false, false, &b21_basket, g.b20_atk_ratio, 4, 35, 35000, sr_mask) { fail!(52); }

    if !use_knife_on(&mut s, ce, sc, wd.f_base22, 10, 7, &b23_basket) { fail!(54); }
    if !use_knife_on(&mut s, ce, sc, wd.f_base22, 11, 9, &b23_basket) { fail!(56); }
    if !reach_mid(&mut s, ce, sc, wd.f_base22, 11, 11, false, false, &b23_basket, g.b20_atk_ratio, 4, 35, 40000, sr_mask) { fail!(57); }
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    // Ensure all 5 knives are spent so I337 is guaranteed!
    while s.items[IT_KNIFE] > 0 {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                let b = s.get_block_cell(c) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY && !wd.enemies[wd.block_enemy[b] as usize].not_bomb {
                    tbits[c >> 6] |= 1u64 << (c & 63);
                    any = true;
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts { allow_yellow: true, allow_blue: true, allow_lava: true, adjacent_goal: true, max_enemy_dmg: 2000, ..Default::default() };
        if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, opts) {
            let (hf, hx, hy) = unpack_cell(hit);
            if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, opts) && goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_KNIFE, true) {
                let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                continue;
            }
        }
        break;
    }
    if record_route { eprintln!("  [B22DONE] hp={} lv={} A={} D={} $={} exp={} K={}/{}/{}/{} kn={} I337={} P={}:{}", s.hp, s.lv, s.atk, s.def, s.money, s.exp, s.items[0], s.items[1], s.items[2], s.items[3], s.items[IT_KNIFE], s.items[IT_I337], s.proof_type, s.proof_lv); }

    // Immediately spend spare redKeys (above 4 reserved for MOTA9+MOTA10) on the ultra-high-ROI stat rooms:
    // shield4 (+35 DEF, dc-=5 = $1800+ value!), MOTA6 (4,7) (+16 DEF = $750), MOTA6 (8,7) (+16 ATK = $750)!
    // Do this RIGHT HERE while K_red = 7..8 BEFORE reach_mid sells redKeys for $500!
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 5 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base15, 11, 3, ClearOpts { allow_red: true, max_enemy_dmg: 15000, ..Default::default() });
    }
    if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 5 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 28, false, false, false, false, 0, &skip_late_sp);
        }
    }
    if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 5 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 27, false, false, false, false, 0, &skip_late_sp);
        }
    }

    // Spend stockpiled gold/EXP from base20..22 (keeping $1400 cash reserve for MOTA10/MOTA9!)
    harvest_items(&mut s, wd, ce, sc, is_potion_item, false, false, false, true, 0, &skip_late_sp);
    buy_marginal_optimal(&mut s, wd, ce, sc, &b23_basket, g.b20_atk_ratio, 1400, 4, g.use_b7f_lv_post35, 35, 50, 300, g.atk_cap_late);
    if s.hp < 2500 && step_to_shop_ready(&mut s, wd, ce, sc) {
        while s.hp < 2500 {
            let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
            if s.money >= c3 && 500 * cb >= 800 * c3 { if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
            else if s.money >= cb { if !shop_action(&mut s, wd, ce, sc, SHOP_B5F, &[0]) { break; } }
            else if s.money >= c3 { if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
            else { break; }
        }
    }
    try_upgrade_emblem(&mut s, ce, sc);

    // Grab AGI items, greenKeys, AND base24 pre-clear (for the 3 redKeys + $1500 + clean path to base25!) BEFORE MOTA9/MOTA10!
    if s.items[IT_RED_KEY] >= 1 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base14, 1, 10, ClearOpts { allow_red: true, max_enemy_dmg: 15000, ..Default::default() });
    }
    let _ = reach_mid(&mut s, ce, sc, wd.f_base20, 10, 9, false, false, &b23_basket, g.b20_atk_ratio, 4, 35, 20000, 0);
    let _ = reach_mid(&mut s, ce, sc, wd.f_base23, 3, 5, false, false, &b23_basket, g.b20_atk_ratio, 4, 35, 25000, 0);
    if reach_mid(&mut s, ce, sc, wd.f_base24, 1, 11, true, false, &b23_basket, g.b20_atk_ratio, 4, 35, 30000, 0) {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 1, 11, MODE_AUTO, true); // +3 AGI!
    }
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base23, 1, 1, ClearOpts { max_enemy_dmg: 25000, ..Default::default() });
    let _ = reach_mid(&mut s, ce, sc, wd.f_base23, 3, 3, false, false, &b24_basket, g.b20_atk_ratio, 4, 35, 25000, 0); // +1 AGI!
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }

    // Clear all 4 corners of base18 (door_b18 == 4) + sweep reachable loot BEFORE MOTA9/MOTA10 so we have FULL gold/EXP for E336 & blackMagician!
    for (cx, cy) in [(1, 1), (11, 1), (1, 11), (11, 11)] {
        if !reach_mid(&mut s, ce, sc, wd.f_base18, cx, cy, false, false, &b18_basket, g.b20_atk_ratio, 4, 35, 45000, 0) { fail!(58); }
    }
    if s.door_b18 != 4 { fail!(59); }

    // FULL-TOWER SWEEP before MOTA9/MOTA10: harvest ALL 0-dmg & strictly profitable gold/EXP/gems/redKeys across main0..base23!
    sweep_profitable_enemies(&mut s, wd, ce, sc, 1000, 0, false, false, true, 400, false, 300);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 250, &skip_late_sp);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh.min(28), 450, true, false, true, 350, false, 2000);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 250, &skip_late_sp);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    // Convert stockpiled EXP + gold into STATS (ATK -> atk_cap_late, rest -> DEF wall!) BEFORE MOTA10/MOTA9!
    // This eliminates spending $4,000+ on raw HP to face-tank blackMagician & E336 at low stats!
    if step_to_shop_ready(&mut s, wd, ce, sc) {
        if g.use_b7f_lv_post35 {
            let mut bought_lv = 0;
            while s.exp >= 190 && bought_lv < g.max_extra_b7f_lv {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                bought_lv += 1;
            }
        } else {
            while s.exp >= 50 && s.def < 1490 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[2]) { break; }
            }
        }
        // Keep $1400 cash reserve for MOTA10 keydoors/keys + small boss HP buffer; convert ALL surplus cash into stats!
        let pre_m_res = if g.skip_mota10 { 600 } else { 1450 };
        loop {
            let c3 = 20 + s.shop_3f_times;
            let cb = 50 + 2 * s.shop_b5f_times;
            let ch: i8 = if s.atk < g.atk_cap_late { 1 } else if s.def < 1440 { 2 } else { break; };
            if cb <= 2 * c3 + 1 && s.money >= cb + pre_m_res {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B5F, &[ch]) { break; }
            } else if s.money >= c3 + pre_m_res {
                if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[ch]) { break; }
            } else if s.money >= cb + pre_m_res {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B5F, &[ch]) { break; }
            } else {
                break;
            }
        }
    }
    try_upgrade_emblem(&mut s, ce, sc);

    // Open MOTA6 (4,7) (+16 DEF) and (8,7) (+16 ATK) + base15 (11,3) (shield4: +35 DEF, dc-=5!) if we have spare redKeys!
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 5 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base15, 11, 3, ClearOpts { allow_red: true, max_enemy_dmg: 15000, ..Default::default() });
    }
    if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 5 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 28, false, false, false, false, 0, &skip_late_sp);
        }
    }
    if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 5 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 27, false, false, false, false, 0, &skip_late_sp);
        }
    }
    // Also check shield1 (main12 8,8) if still uncollected!
    if s.get_block(wd.f_main12, 8, 8) == 36 && (s.get_block(wd.f_main12, 11, 7) == 0 || s.items[IT_RED_KEY] >= 1) {
        for (rx, ry) in [(11, 10), (10, 8), (11, 8), (10, 9), (11, 9), (10, 10), (8, 8)] {
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, rx, ry, ClearOpts { allow_red: true, ..Default::default() });
        }
    }

    // Ensure MOTA10 flag (base17 1,11 -> base18 4,8) is unlocked now that we have late-game stats!
    if !g.skip_mota10 && !s.flag_10f {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_base17, 1, 11, ClearOpts { adjacent_goal: true, max_enemy_dmg: 25000, ..Default::default() }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 1, 11, MODE_AUTO, true);
        }
        if clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 4, 8, ClearOpts { adjacent_goal: true, max_enemy_dmg: 25000, ..Default::default() }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 4, 8, MODE_AUTO, true);
        }
    }
    if record_route { eprintln!("  [PRE-M9 ] hp={} lv={} A={} D={} agi={} $={} exp={} K={}/{}/{}/{} f10={}", s.hp, s.lv, s.atk, s.def, s.agi, s.money, s.exp, s.items[0], s.items[1], s.items[2], s.items[3], s.flag_10f); }

    let do_mota10 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, keep_rk: i16| {
        if g.skip_mota10 || !s.flag_10f || s.items[IT_RED_KEY] < keep_rk.max(2) || s.get_block(wd.f_mota10, 6, 1) == 0 { return; }
        if s.poison { let _ = cure_poison(s, wd, ce, sc, 0); }
        if s.weak { let _ = cure_weak(s, wd, ce, sc, 0); }
        let need_m10_g = ((7 - s.items[IT_KEYDOOR]).max(0) as i32) * 150 + ((8 - s.items[IT_YELLOW_KEY]).max(0) as i32) * 20;
        if record_route { eprintln!("    [M10-PRE] hp={} A={} D={} $={} rk={} needG={} d_bmag={}", s.hp, s.atk, s.def, s.money, s.items[IT_RED_KEY], need_m10_g, s.enemy_damage(wd, ce, e_bmag)); }
        // Buy required 7 keydoors + 8 yellowKeys FIRST if affordable, so prepare_for_boss can't spend that cash!
        if s.money < need_m10_g && s.items[IT_RED_KEY] > keep_rk && step_to_shop_ready(s, wd, ce, sc) {
            while s.money < need_m10_g && s.items[IT_RED_KEY] > keep_rk {
                if !shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
            }
        }
        if s.money < need_m10_g { return; }
        let _ = ensure_keydoor(s, wd, ce, sc, 7);
        let _ = ensure_keys(s, wd, ce, sc, 8, 0);
        if s.items[IT_KEYDOOR] < 7 || s.items[IT_YELLOW_KEY] < 8 { return; }
        if !prepare_for_boss(s, wd, ce, sc, e_bmag, keep_rk, 300, g.use_b7f_lv_post35) { return; }
        if !s.can_battle(wd, ce, e_bmag) { return; }
        if clear_path_to(s, wd, ce, sc, wd.f_main10, 1, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20000, ..Default::default() }) {
            if goto_and_act(s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true) && s.floor as usize == wd.f_mota10 {
                let _ = clear_path_to(s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, max_enemy_dmg: 80000, ..Default::default() });
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                // Step off main10 via (5,1) upFloor -> main9 so quickShop & fly work immediately!
                let _ = clear_path_to(s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20000, ..Default::default() });
                if s.floor as usize == wd.f_main10 {
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_main10, 10, 8, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20000, ..Default::default() });
                }
            }
        }
    };

    let do_mota9 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, keep_rk: i16| {
        if g.skip_mota9 || s.items[IT_RED_KEY] < 2 || s.items[IT_GREEN_KEY] < 4 || s.atk_critical >= 150 { return; }
        if s.poison { let _ = cure_poison(s, wd, ce, sc, 0); }
        if s.weak { let _ = cure_weak(s, wd, ce, sc, 0); }
        if record_route { eprintln!("    [M9 -PRE] hp={} A={} D={} $={} rk={} gk={} d_e336={}", s.hp, s.atk, s.def, s.money, s.items[IT_RED_KEY], s.items[IT_GREEN_KEY], s.enemy_damage(wd, ce, e_e336)); }
        if !prepare_for_boss(s, wd, ce, sc, e_e336, keep_rk, 300, g.use_b7f_lv_post35) {
            if !prepare_for_boss(s, wd, ce, sc, e_e336, 2, 150, g.use_b7f_lv_post35) {
                if record_route { eprintln!("    [M9-FAIL] hp={} A={} D={} $={} rk={} d_e336={}", s.hp, s.atk, s.def, s.money, s.items[IT_RED_KEY], s.enemy_damage(wd, ce, e_e336)); }
                return;
            }
        }
        if !s.can_battle(wd, ce, e_e336) { return; }
        if clear_path_to(s, wd, ce, sc, wd.f_base22, 11, 1, ClearOpts { allow_green: true, max_enemy_dmg: 35000, ..Default::default() }) {
            if goto_and_act(s, wd, ce, sc, wd.f_base22, 11, 1, MODE_AUTO, true) && s.floor as usize == wd.f_mota9 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota9, 6, 6, MODE_AUTO, true);
                let _ = clear_path_to(s, wd, ce, sc, wd.f_mota9, 6, 1, ClearOpts { allow_red: true, max_enemy_dmg: 50000, ..Default::default() });
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota9, 6, 11, MODE_AUTO, true);
                if s.poison { let _ = cure_poison(s, wd, ce, sc, 0); }
            }
        }
    };

    if g.rush_mota10_pre_e336 {
        do_mota10(&mut s, ce, sc, if g.skip_mota9 { 2 } else { 4 });
        do_mota9(&mut s, ce, sc, 2);
    } else {
        do_mota9(&mut s, ce, sc, if g.skip_mota10 { 2 } else { 4 });
        do_mota10(&mut s, ce, sc, 2);
    }
    if record_route { eprintln!("  [POST-M9] hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={} K={}/{}/{}/{}", s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp, s.items[0], s.items[1], s.items[2], s.items[3]); }

    // Clear base24 row 6 (darkKnight + 2x PZ + 2x PS + 2x PB + redKing + Lvupfly) BEFORE x4 so Stage 64 is 0-damage & 0-poison!
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    let rk_b24: i16 = if s.atk_critical < 150 { 2 } else { 0 };
    let acap_b24 = if s.atk_critical >= 150 { g.atk_cap_late + 50 } else { g.atk_cap_late };
    buy_marginal_optimal(&mut s, wd, ce, sc, &b24_basket, g.b20_atk_ratio, 0, rk_b24, g.use_b7f_lv_post35, 35, 25, g.redking_max_dmg, acap_b24);
    // Step cleanly across base24 row 6 (keep HP >= 2000 so poison steps never kill us!)
    if reach_mid(&mut s, ce, sc, wd.f_base24, 4, 6, false, false, &b24_basket, g.b20_atk_ratio, rk_b24, 35, 40000, 0) {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base23, 1, 1, ClearOpts { max_enemy_dmg: 25000, ..Default::default() });
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    }
    if reach_mid(&mut s, ce, sc, wd.f_base24, 6, 6, false, false, &b24_basket, g.b20_atk_ratio, rk_b24, 35, 40000, 0) {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base23, 1, 1, ClearOpts { max_enemy_dmg: 25000, ..Default::default() });
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    }
    if reach_mid(&mut s, ce, sc, wd.f_base24, 11, 6, false, false, &b24_basket, g.b20_atk_ratio, rk_b24, 35, 60000, 0) {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base23, 1, 1, ClearOpts { max_enemy_dmg: 25000, ..Default::default() });
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    }
    // Sweep any newly 0-dmg enemies & loot BEFORE retrying MOTA9 / MOTA10!
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 300, &skip_late_sp);
    sweep_profitable_enemies(&mut s, wd, ce, sc, 1000, 0, false, false, true, 300, false, 300);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh.min(25), 400, true, true, true, 250, false, 1500);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }

    // Retry MOTA9 (sword5!) and MOTA10 (shield5!) now that base18 + base24 + full sweep cash/EXP are in hand!
    do_mota9(&mut s, ce, sc, 2);
    do_mota10(&mut s, ce, sc, 2);
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 1 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base15, 11, 3, ClearOpts { allow_red: true, max_enemy_dmg: 15000, ..Default::default() });
    }
    if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 1 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 28, false, false, false, false, 0, &skip_late_sp);
        }
    }
    if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 1 {
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, ClearOpts { allow_red: true, ..Default::default() }) {
            harvest_items(&mut s, wd, ce, sc, |b| b == 27, false, false, false, false, 0, &skip_late_sp);
        }
    }
    if s.hp <= 0 { fail!(58); }

    // Final full-tower sweep of ALL remaining profitable monsters & items (now that we have sword5 + shield4 + shield5!)
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 300, &skip_late_sp);
    sweep_profitable_enemies(&mut s, wd, ce, sc, 1000, 0, true, true, true, 300, false, 300);
    sweep_profitable_enemies(&mut s, wd, ce, sc, g.roi_farm_thresh.max(35), 900, true, true, true, 200, false, 800);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    harvest_items(&mut s, wd, ce, sc, is_loot_item, true, true, false, true, 250, &skip_late_sp);
    harvest_items(&mut s, wd, ce, sc, is_potion_item, false, false, false, true, 0, &skip_late_sp);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }

    if step_to_shop_ready(&mut s, wd, ce, sc) {
        if s.items[IT_RED_KEY] > 0 {
            let nr = s.items[IT_RED_KEY] as usize;
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; nr]);
        }
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
        let need_b = if s.get_block(wd.f_mota7, 6, 5) == 18 { 1 } else { 0 };
        let need_y = 1 + if s.get_block(wd.f_mota7, 6, 7) == 16 { 1 } else { 0 };
        let _ = ensure_keys(&mut s, wd, ce, sc, need_y, need_b);
        if s.items[IT_BLUE_KEY] > need_b {
            let nb = (s.items[IT_BLUE_KEY] - need_b) as usize;
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; nb]);
        }
        if s.items[IT_YELLOW_KEY] > need_y {
            let ny = (s.items[IT_YELLOW_KEY] - need_y) as usize;
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; ny]);
        }
    }

    if record_route {
        let (mut rem_en, mut rem_g, mut rem_e, mut rem_rg, mut rem_bg, mut rem_rk, mut _rem_mp) = (0, 0, 0, 0, 0, 0, 0);
        for f in 0..NUM_FLOORS {
            if f == wd.f_base25 || f == wd.f_mota8 { continue; }
            for i in 0..FLOOR_CELLS {
                let b = s.get_block_cell(f * FLOOR_CELLS + i) as usize;
                if b == 0 { continue; }
                if wd.block_cls[b] == CLS_ENEMY {
                    let e = wd.enemies[wd.block_enemy[b] as usize];
                    if !e.not_bomb { rem_en += 1; rem_g += e.money; rem_e += e.exp; }
                } else if b == 27 { rem_rg += 1; }
                else if b == 28 { rem_bg += 1; }
                else if b == 23 || b == 26 { rem_rk += 1; }
                else if b == 63 { _rem_mp += 1; }
            }
        }
        let vd0 = s.enemy_damage(wd, ce, e_vamp);
        let vd_p = ce.calc_damage_cached(e_vamp, &wd.enemies[e_vamp], 1250, 1050, s.agi, s.cri, s.atk_critical, s.def_critical, s.proof_type, s.proof_lv, s.items[IT_AMULET] > 0, 0);
        eprintln!("  [PRE-X4 ] hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={} t3={} tb={} vd={} vd(1250,1050)={}", s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp, s.shop_3f_times, s.shop_b5f_times, vd0, vd_p);
        let mut sh = String::new();
        for (lbl, f, x, y, bid) in [
            ("sh1", wd.f_main12, 8, 8, 36u16), ("sh2", wd.f_main17, 6, 11, 38),
            ("sh3", wd.f_main6, 1, 1, 40), ("sh4", wd.f_base15, 11, 3, 42), ("sh5", wd.f_mota10, 6, 1, 44),
        ] {
            if s.get_block(f, x, y) == bid { sh.push_str(lbl); sh.push(' '); }
        }
        let (mut hp3, mut st3, mut hpb, mut stb, mut lvb, mut defb) = (0, 0, 0, 0, 0, 0);
        let mut cur_sh = 255u8;
        for act in &s.route {
            match *act {
                Action::Shop(sid) => cur_sh = sid,
                Action::Choice(ch) => {
                    if cur_sh == SHOP_3F as u8 { if ch == 0 { hp3 += 1; } else if ch > 0 { st3 += 1; } else { cur_sh = 255; } }
                    else if cur_sh == SHOP_B5F as u8 { if ch == 0 { hpb += 1; } else if ch > 0 { stb += 1; } else { cur_sh = 255; } }
                    else if cur_sh == SHOP_B7F as u8 { if ch == 0 { lvb += 1; } else if ch == 2 { defb += 1; } else if ch < 0 { cur_sh = 255; } }
                }
                _ => {}
            }
        }
        eprintln!("  [AUDIT  ] rem_en={} ($={}, exp={}) rg={} bg={} rk={} | missed_sh=[{}] | 3F(hp={},st={}) B5F(hp={},st={}) B7F(lv={},def={})", rem_en, rem_g, rem_e, rem_rg, rem_bg, rem_rk, sh.trim(), hp3, st3, hpb, stb, lvb, defb);
    }
    optimize_endgame_pre_x4(&mut s, wd, ce, sc);
    harvest_items(&mut s, wd, ce, sc, is_potion_item, false, false, false, true, 0, &skip_late_sp);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if record_route { eprintln!("  [POSTOPT] hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={} pois={}", s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp, s.poison); }

    // =========================================================================
    // PHASE 5: SUPER POTION x4 -> BASE25 -> VAMP -> MOTA8 VICTORY!
    // =========================================================================
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 2, ClearOpts { adjacent_goal: true, ..Default::default() }) { fail!(60); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 6, 2, MODE_AUTO, true) { fail!(61); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 6, 1, MODE_AUTO, true) { fail!(62); }
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 6, 1, ClearOpts { step_protect_items: 0, ..Default::default() }) { fail!(63); }

    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 6, 1, ClearOpts { max_enemy_dmg: 100000, ..Default::default() }) { fail!(64); }
    if s.floor as usize != wd.f_base25 { fail!(65); }
    for (bx, by) in [(5, 1), (4, 1), (7, 1), (8, 1), (4, 4), (8, 4), (5, 5), (7, 5)] {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) { fail!(66); }
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 6, MODE_AUTO, true) { fail!(67); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 7, MODE_AUTO, true) { fail!(68); } // VAMP!
    for (bx, by) in [(5, 7), (7, 7), (6, 9)] {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) { fail!(69); }
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 10, MODE_KNIFE, true) { fail!(70); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_KEYDOOR, true) { fail!(71); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_AUTO, true) { fail!(72); }
    if s.floor as usize != wd.f_mota8 { fail!(73); }
    for my in (1..=10).rev() {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota8, 6, my, MODE_AUTO, true) { fail!(74); }
    }
    if s.active_dialog == 7 {
        s.apply_dialog_choice(wd, 1);
    }
    unseal_wasted(&mut s, &saved_doors);
    if !s.won { fail!(75); }
    Ok(s)
}
