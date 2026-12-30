// World-Record Sage (贤者之证) 0-HP Exact 2D-Grid Optimizer
// Attacks H5Mota #1 Record (41,923,732 HP) directly on the exact 57-floor 2D grid GameState:
//   1. Exact non-overshooting tier stat controller (never breaks golden (A<=mDEF, mATK<=D<=mATK+dc) windows!)
//   2. Unbundled gem/equipment deferral (redGem/blueGem/Lvupfly/shields held until safe)
//   3. Early sword4 + MOTA7 (+4 AGI -> 15) at A<=500/560 (yellowKing + soldier at AGI=15!)
//   4. Complete base15(6..8,1) lavaNet backdoor + base16(7,4..5) + base17(1,4) redKnight harvest (+891k HP)
//   5. Optional magicDragon @ D=820 sacrifice -> 7x base21 whiteGhost @ D=802 (+375k HP net)
//   6. Early base14(1,10) greenGem (AGI=16) before ALL redSwordsman (+205k each)
//   7. Single-hit darkKnight strikes preserving rebirth soldiers + WEAK Sweep #1 @ D=1204 (+784k+ HP)
//   8. Post-sword5 WEAK Sweep #2 @ live(A=528,D=737) for spared base20 redKnights (+317k+ HP)
//   9. Exact Vamp D=1500..1505 golden window (+1,001,135 vs +516,871 = +484k HP)
//  10. 24-Core Evolutionary + Coordinate-Ascent Optimization (100% 0-HP legal h5mota routes!)

#![allow(dead_code)]

use std::fs;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::combat::{CombatEngine, PROOF_SAGE, UNBREAKABLE};
use crate::data::*;
use crate::path::*;
use crate::solver::XorShift64;
use crate::state::*;

/// Strategy parameters explored by 24-core search directly on the exact 0-HP 2D grid.
#[derive(Clone, Debug)]
pub struct SageWrGenome {
    pub prefix_act: usize,         // 6177 (base7 plv=2) or 5149 (base7 plv=1)
    pub buy_amulet: bool,          // $700 base16 magic_amulet (enables A<=460 pre-sword4!)
    pub early_mota7_mode: u8,      // 0=before yellowKing (A<=500), 1=after YK before soldier (A<=560), 2=after soldier
    pub early_dragon_at_820: bool, // kill magicDragon @ D=820 to farm 7x base21 whiteGhost @ D=802!
    pub save_b20_rk_for_weak: bool,// leave non-blocking base20 redKnights for WEAK Sweep #2 (+39k vs +23k!)
    pub save_b15_rk_for_weak: bool,// leave base15(6,1),(7,1) redKnights for WEAK Sweep #2 (+110k net vs 2x RG!)
    pub buy_shield4_at_pb: bool,   // grab shield4 before poisonBat vs before E336
    pub early_gg23_at_1083: bool,  // kill DK(3,2) @ D=1083 to get AGI=20 before all poisonZombies!
    pub weak_sweep1_soldiers: bool,// WEAK Sweep #1 @ D=1204..1214 for darkKnight-rebirth soldiers + spared YKs!
    pub weak_sweep2_rks: bool,     // WEAK Sweep #2 @ live(A=528,D=737) after E336+sword5 for spared RKs!
    pub skip_mota10: bool,         // skip MOTA10 shield5 vs take it
    pub grab_mota6_def: bool,      // MOTA6 (4,7) redDoor (+16 DEF)
    pub grab_mota6_atk: bool,      // MOTA6 (8,7) redDoor (+16 ATK)
    pub grab_shield2_late: bool,   // delay main17 shield2 until pre-E336 (keeps dc=20 longer!)
    pub use_b7f_lv_mid: u8,        // how many extra B7F +3 LV buys after Lv35 (0..18)
    pub atk_rk_target: i32,        // ATK during redKnight tier (580..677)
    pub atk_wg_target: i32,        // ATK during whiteGhost tier (655..753)
    pub atk_rs_target: i32,        // ATK during redSwordsman tier (760..770)
    pub atk_pb_target: i32,        // ATK during poisonBat tier (891..930)
    pub def_vamp_target: i32,      // target DEF before Vamp (1500..1505)
    pub b24_early_dk_at_pb: bool,  // test sacrificing base24(2,6) DK at D=986 vs normal D=1118
    pub grab_b24_lvup: bool,       // spend 4 keydoors for base24(6,11) Lvupfly (+5A/+5D)
    pub bg_at_lv3: bool,           // wait until Sage Lv3 (LV=35, A<=310) before sweeping 20x blueGuard (+4.2k vs +3.1k!)
    pub yk_all_at_lv3: bool,       // when reaching LV=35 at A<=500, sweep all 11 yellowKings @ L3 (+22,296 > WEAK#1 +20,609!)
    pub s0_3f_def_target: i32,     // Stage 0 (act#3686): cap pre-MOTA5 3F DEF buys (225=ZERO 3F buys, saves $2,739!)
    pub gs_at_lv2: bool,           // Stage 0: hold A<=282 & tank base7(8,9) BW (-39k) so 20x ghostSkeleton heal L2 (+3,893)!
    pub s0_pre_b6_lv: i32,         // Stage 0: target LV via 7F before base6 (6=0 EXP waste, 11/14=keeps A<=310 @ Sage Lv2!)
    pub s_neg1_max_hp: u8,         // Stage -1 (act#573/1390): max 3F HP buys before main15 (0..5 vs OPT's 7 -> saves up to +21 DEF!)
    pub s_neg1_atk_lead: i32,      // Stage -1: target (ATK - DEF) lead during main7..main15 climb (6..50)
    pub s_neg1_use_7f_lv: u8,      // Stage -1: max extra 7F +1 LV buys before main15 (0..3 vs OPT's 3)
    pub s_neg1_7f_def_max: u8,     // Stage -1: max 7F +2 DEF buys (20 EXP -> +2 DEF, 100% commutative with late B7F +5 DEF!)
    pub defer_mota10_after_s5: bool,// Defer MOTA10 (blackMagician) until A=1050(150) after sword5 (+76,504 HP & keeps dc=15 for E336+WK2!)
    pub defer_ps_to_1341: bool,    // Defer optional poisonSkeletons until D>=1400 post-E336 (+0 dmg vs -779 -> +25k..+30k HP!)
    pub weak_rs_superchain: bool,  // WEAK Super-Chain: kill E336 (+MOTA10) at (A_tr,D_tr), leave sword5/shield5, trigger WEAK, sweep SO/YK/RK/WG + 2x late RS @ live(621,894)!
    pub weak_rs_atrig: i32,        // ATK before E336+WEAK in Super-Chain (935..985)
    pub weak_rs_dtrig: i32,        // DEF before WEAK in Super-Chain (1118..1222)
    pub late_mota6_atk: bool,      // Defer MOTA6 ATK (+16) until Stage J/K so Stages B-F absorb +2 more B7F +3 LV (+2 stats + $1200 gold before E336!)
    pub defer_wk_s0: bool,         // Defer whiteKing (+greenKing) in Stage 0 Step 0.5-0.6 (A=224: -278) to Step 0.7/s0p (A=449: -71 -> +15,732 HP FREE!)
    pub defer_rw_sd: bool,         // Defer optional redWizards in Stage D (A=766: -168) to Stage K (A=1048: -62 -> +5,088 HP FREE!)
    pub early_b21_in_c: bool,      // Grab 5 knives via base10(5,5) BD (skip base10(6,10) RD -> +$420!) & sweep base21(4,2),(8,1) WGs @ D=827 (-65,718!) before magicDragon!
    pub stage_f_ps_for_lv68: bool, // Kill 2-4 poisonSkeletons @ D=1108 (380 dmg) when Stage F EXP is 530..569 to unlock 3rd B7F +3 LV (+2 net stats = +28k HP!)
    pub bypass_b9_yk: bool,        // Bypass base9(7,2) yellowKing via (8,1)&(9,2) 2 walldoors ($340) -> harvest in WEAK #1 (+55.3k HP when D_vamp=1499 has surplus gold!)
    pub b15_split_c: bool,         // Repurposed: when true, hold A=930 (not 931) before E336 so weak_atk=490 -> Stage K hits A=1048 EXACT (+1 DEF = +14,243 HP!)
}

impl SageWrGenome {
    pub fn default_wr() -> Self {
        SageWrGenome {
            prefix_act: 1178,
            buy_amulet: false,
            early_mota7_mode: 2,
            early_dragon_at_820: false,
            save_b20_rk_for_weak: true,
            save_b15_rk_for_weak: true,
            buy_shield4_at_pb: false,
            early_gg23_at_1083: true,
            weak_sweep1_soldiers: true,
            weak_sweep2_rks: true,
            skip_mota10: false,
            grab_mota6_def: true,
            grab_mota6_atk: true,
            grab_shield2_late: true,
            use_b7f_lv_mid: 26,
            atk_rk_target: 602,
            atk_wg_target: 667,
            atk_rs_target: 762,
            atk_pb_target: 891,
            def_vamp_target: 1499,
            b24_early_dk_at_pb: true,
            grab_b24_lvup: false,
            bg_at_lv3: false,
            yk_all_at_lv3: false,
            s0_3f_def_target: 240,
            gs_at_lv2: false,
            s0_pre_b6_lv: 3,
            s_neg1_max_hp: 5,
            s_neg1_atk_lead: 12,
            s_neg1_use_7f_lv: 0,
            s_neg1_7f_def_max: 18,
            defer_mota10_after_s5: false,
            defer_ps_to_1341: false,
            weak_rs_superchain: false,
            weak_rs_atrig: 945,
            weak_rs_dtrig: 1118,
            late_mota6_atk: false,
            defer_wk_s0: true,
            defer_rw_sd: false,
            early_b21_in_c: false,
            stage_f_ps_for_lv68: false,
            bypass_b9_yk: false,
            b15_split_c: false,
        }
    }

    pub fn mutate(&self, rng: &mut XorShift64, temp: f64) -> Self {
        let mut g = self.clone();
        let n_muts = if temp > 0.6 { 3 } else if temp > 0.25 { 2 } else { 1 };
        for _ in 0..n_muts {
            let sgn = if (rng.next() & 1) == 0 { 1 } else { -1 };
            match rng.next() % 44 {
                0 => g.buy_amulet = !g.buy_amulet,
                1 => g.early_mota7_mode = (rng.next() % 3) as u8,
                2 => g.early_dragon_at_820 = !g.early_dragon_at_820,
                3 => g.save_b20_rk_for_weak = !g.save_b20_rk_for_weak,
                4 => g.buy_shield4_at_pb = !g.buy_shield4_at_pb,
                5 => g.early_gg23_at_1083 = !g.early_gg23_at_1083,
                6 => g.weak_sweep1_soldiers = !g.weak_sweep1_soldiers,
                7 => g.weak_sweep2_rks = !g.weak_sweep2_rks,
                8 => g.skip_mota10 = !g.skip_mota10,
                9 => g.grab_mota6_def = !g.grab_mota6_def,
                10 => g.grab_mota6_atk = !g.grab_mota6_atk,
                11 => g.grab_shield2_late = !g.grab_shield2_late,
                12 => g.use_b7f_lv_mid = ((g.use_b7f_lv_mid as i32) + sgn * 1).clamp(16, 26) as u8,
                13 => g.atk_rk_target = (g.atk_rk_target + sgn * 15).clamp(578, 677),
                14 => g.atk_wg_target = (g.atk_wg_target + sgn * 12).clamp(653, 668),
                15 => g.atk_rs_target = (g.atk_rs_target + sgn * 2).clamp(760, 770),
                16 => g.atk_pb_target = if rng.next() % 2 == 0 { 891 } else { 930 },
                17 => g.b24_early_dk_at_pb = !g.b24_early_dk_at_pb,
                18 => g.save_b15_rk_for_weak = !g.save_b15_rk_for_weak,
                19 => g.grab_b24_lvup = !g.grab_b24_lvup,
                20 => g.bg_at_lv3 = !g.bg_at_lv3,
                21 => g.yk_all_at_lv3 = !g.yk_all_at_lv3,
                22 => g.s0_3f_def_target = (g.s0_3f_def_target + sgn * 6).clamp(240, 270),
                23 => g.gs_at_lv2 = !g.gs_at_lv2,
                24 => g.s0_pre_b6_lv = match rng.next() % 3 { 0 => 0, 1 => 3, _ => 11 },
                25 => g.s_neg1_max_hp = ((g.s_neg1_max_hp as i32) + sgn).clamp(0, 6) as u8,
                26 => g.s_neg1_atk_lead = (g.s_neg1_atk_lead + sgn * 6).clamp(-24, 48),
                27 => g.s_neg1_use_7f_lv = ((g.s_neg1_use_7f_lv as i32) + sgn).clamp(0, 4) as u8,
                28 => g.s_neg1_7f_def_max = ((g.s_neg1_7f_def_max as i32) + sgn * 2).clamp(0, 26) as u8,
                29 => g.defer_mota10_after_s5 = !g.defer_mota10_after_s5,
                30 => g.defer_ps_to_1341 = !g.defer_ps_to_1341,
                31 => g.late_mota6_atk = !g.late_mota6_atk,
                32 => g.early_b21_in_c = !g.early_b21_in_c,
                33 => g.defer_wk_s0 = !g.defer_wk_s0,
                34 => g.defer_rw_sd = !g.defer_rw_sd,
                35 => g.late_mota6_atk = !g.late_mota6_atk,
                36 => g.grab_b24_lvup = !g.grab_b24_lvup,
                37 => g.bypass_b9_yk = !g.bypass_b9_yk,
                38 => g.stage_f_ps_for_lv68 = !g.stage_f_ps_for_lv68,
                39 => g.defer_mota10_after_s5 = !g.defer_mota10_after_s5,
                40 => g.weak_rs_superchain = !g.weak_rs_superchain,
                41 => g.weak_rs_atrig = (g.weak_rs_atrig + sgn * 5).clamp(935, 1005),
                42 => g.weak_rs_dtrig = (g.weak_rs_dtrig + sgn * 8).clamp(1126, 1214),
                43 => g.b15_split_c = !g.b15_split_c,
                _ => g.prefix_act = match rng.next() % 5 { 0 => 573, 1 => 1178, 2 => 1390, 3 => 3686, _ => 6177 },
            }
        }
        g
    }
}

/// Parse route JSON strings once so prefix replay is zero-I/O and <0.1 ms per trial!
pub fn load_route_tokens(path: &str) -> Vec<String> {
    let raw = fs::read_to_string(path).expect("Failed to read prefix route JSON");
    let mut actions = Vec::with_capacity(12000);
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' { i += 1; }
            actions.push(raw[start..i].to_string());
        }
        i += 1;
    }
    actions
}

/// Replay prefix tokens [1..stop_idx) into a fresh GameState (with record_route preserved!).
pub fn build_prefix_state(wd: &WorldData, tokens: &[String], stop_idx: usize, record_route: bool) -> GameState {
    let mut ce = CombatEngine::new();
    let mut s = GameState::new(wd, record_route);
    let mut idx = 1usize;
    let lim = stop_idx.min(tokens.len());
    while idx < lim {
        let a = tokens[idx].as_str();
        match a {
            "up" | "down" | "left" | "right" => {
                let d = match a { "up" => DIR_UP, "down" => DIR_DOWN, "left" => DIR_LEFT, _ => DIR_RIGHT };
                let ign = idx + 1 < tokens.len() && tokens[idx + 1] == "no";
                assert!(s.step(wd, &mut ce, d, ign), "Prefix replay failed at {}", idx);
                idx += if ign { 2 } else { 1 };
            }
            "key:49" => { assert!(s.use_keydoor(wd, s.dir)); idx += 1; }
            "key:50" => { assert!(s.use_knife(wd, s.dir)); idx += 1; }
            _ if a.starts_with("fly:") => {
                let f = *wd.floor_map.get(&a[4..]).unwrap();
                assert!(s.fly_to(wd, f));
                idx += 1;
            }
            _ if a.starts_with("turn:") => {
                let d = match &a[5..] { "up" => DIR_UP, "down" => DIR_DOWN, "left" => DIR_LEFT, _ => DIR_RIGHT };
                s.turn(d);
                idx += 1;
            }
            _ if a.starts_with("shop:") => {
                let sid = SHOP_NAMES.iter().position(|&n| n == &a[5..]).unwrap();
                s.active_shop = sid as u8;
                s.push_act(Action::Shop(sid as u8));
                idx += 1;
            }
            _ if a.starts_with("choices:") => {
                let ch: i8 = a[8..].parse().unwrap();
                if s.active_shop != 255 {
                    assert!(s.apply_shop_choice(s.active_shop, ch));
                } else {
                    assert!(s.apply_dialog_choice(wd, ch));
                }
                idx += 1;
            }
            _ => panic!("Unknown prefix token {}", a),
        }
    }
    s
}

/// Ensure hero is on a shop-ready floor (steps off base24/main10/MOTA floors cleanly).
fn ensure_shop_floor(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
    if s.poison {
        if s.can_use_quick_shop(wd) { return true; }
        let f = s.floor as usize;
        if s.items[IT_FLY] > 0 && s.can_fly_from(wd, f) && s.can_fly_to(wd, wd.f_main0) {
            return s.fly_to(wd, wd.f_main0);
        }
        return false;
    }
    if s.items[IT_FLY] == 0 { return s.floor as usize != wd.f_main10; }
    if s.can_use_quick_shop(wd) { return true; }
    let f = s.floor as usize;
    if s.can_fly_from(wd, f) && s.can_fly_to(wd, wd.f_main0) {
        return s.fly_to(wd, wd.f_main0);
    }
    if f == wd.f_base24 {
        if clear_path_to(s, wd, ce, sc, wd.f_base24, 1, 1, ClearOpts { max_enemy_dmg: -1, allow_yellow: false, allow_blue: false, allow_keydoor: false, allow_lava: true, ..Default::default() }) {
            return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
        }
    } else if f == wd.f_main10 {
        for (sx, sy) in [(5, 1), (2, 7), (10, 8)] {
            if clear_path_to(s, wd, ce, sc, wd.f_main10, sx, sy, ClearOpts { max_enemy_dmg: -1, allow_yellow: false, allow_blue: false, allow_keydoor: false, allow_lava: true, ..Default::default() }) {
                return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
            }
        }
    } else if f == wd.f_mota7 || f == wd.f_mota9 || f == wd.f_mota10 || f == wd.f_mota6 {
        if clear_path_to(s, wd, ce, sc, f, 6, 11, ClearOpts { max_enemy_dmg: -1, allow_yellow: false, allow_blue: false, allow_keydoor: false, allow_lava: true, ..Default::default() }) {
            return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
        }
    }
    s.can_use_quick_shop(wd)
}

/// Exact non-overshooting shop buyer: buys cheapest stat upgrades to reach [min_a..=max_a] and [min_d..=max_d].
/// When `allow_exp_def` is false, EXP is NEVER burned on inefficient B7F +5 DEF / 7F +2 DEF — saved for B7F +3 LV (+10A/+10D/+750 HP)!
fn tune_stats(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    min_a: i32,
    max_a: i32,
    min_d: i32,
    max_d: i32,
    want_lv_target: i32,
    keep_gold: i32,
    keep_rk: i16,
) -> bool {
    tune_stats_ex(s, wd, ce, sc, min_a, max_a, min_d, max_d, want_lv_target, keep_gold, keep_rk, true)
}

fn tune_stats_ex(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    min_a: i32,
    max_a: i32,
    min_d: i32,
    max_d: i32,
    want_lv_target: i32,
    keep_gold: i32,
    keep_rk: i16,
    allow_exp_def: bool,
) -> bool {
    if !ensure_shop_floor(s, wd, ce, sc) { return false; }

    // Helper: sell surplus redKeys if gold runs short
    let maybe_sell_rk = |s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch, need_g: i32| {
        if s.money < need_g && s.items[IT_RED_KEY] > keep_rk && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            let _ = shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]);
        }
    };

    for _ in 0..400 {
        let need_lv_pre35 = s.lv < 35 && s.lv < want_lv_target;
        let need_a = s.atk < min_a;
        let need_d = s.def < min_d;
        let want_b7f_mid = s.lv >= 35
            && s.lv < want_lv_target
            && s.exp >= 190
            && s.atk + 10 <= max_a
            && s.def + 10 <= max_d
            && (need_a || (need_d && max_a - s.atk >= 10 && s.atk < 928))
            && (s.shops_visited & (1u8 << SHOP_B7F)) != 0;
        if !need_lv_pre35 && !need_a && !need_d && !want_b7f_mid { return true; }

        let mut bought = false;

        // 1. EXP -> LV (ALWAYS prefer B7F +3 LV [9.5 EXP/stat + 750 HP!] — NEVER waste EXP on 7F +1 LV once B7F is visited!)
        if need_lv_pre35 {
            if (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if s.exp >= 190 && s.atk + 10 <= max_a && s.def + 10 <= max_d {
                    bought = shop_action(s, wd, ce, sc, SHOP_B7F, &[0]);
                }
            } else if s.exp >= 70 && s.atk + 3 <= max_a && s.def + 3 <= max_d && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                bought = shop_action(s, wd, ce, sc, SHOP_7F, &[0]);
            }
            if bought { continue; }
        } else if want_b7f_mid {
            if shop_action(s, wd, ce, sc, SHOP_B7F, &[0]) { continue; }
        }

        // 2. EXP -> fine-tune ATK ONLY when gold +3 would overshoot max_a (NEVER burn EXP on B7F +5 DEF while we still have gold — save EXP for B7F +3 LV!)
        if s.lv >= 35 && need_a {
            let rem = min_a - s.atk;
            if (rem <= 2 || s.atk + 3 > max_a) && s.atk + 1 <= max_a && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if s.atk + 3 > max_a && (s.atk + 10 > max_a || s.lv >= want_lv_target) {
                    if shop_action(s, wd, ce, sc, SHOP_7F, &[1]) { continue; }
                }
            }
        }

        // 3. Gold -> cheapest non-overshooting ATK FIRST (breakability is mandatory!), then DEF (B5F +6 vs 3F +3)
        let c3 = 20 + s.shop_3f_times;
        let cb = 50 + 2 * s.shop_b5f_times;
        if need_a {
            let can_b5 = s.atk + 6 <= max_a && (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
            let can_3f = s.atk + 3 <= max_a && (s.shops_visited & (1u8 << SHOP_3F)) != 0;
            let prefer_b5 = can_b5 && (!can_3f || cb <= 2 * c3 + 1);
            if prefer_b5 {
                maybe_sell_rk(s, wd, ce, sc, cb + keep_gold);
                if s.money >= cb + keep_gold && shop_action(s, wd, ce, sc, SHOP_B5F, &[1]) { continue; }
            }
            if can_3f {
                maybe_sell_rk(s, wd, ce, sc, c3 + keep_gold);
                if s.money >= c3 + keep_gold && shop_action(s, wd, ce, sc, SHOP_3F, &[1]) { continue; }
            }
            if can_b5 {
                maybe_sell_rk(s, wd, ce, sc, cb + keep_gold);
                if s.money >= cb + keep_gold && shop_action(s, wd, ce, sc, SHOP_B5F, &[1]) { continue; }
            }
            // ONLY spend 20 EXP on 7F +1 ATK when gold +3 would overshoot max_a (never waste EXP at 0.05 stats/EXP when gold can buy it later!)
            if s.lv >= 35 && (s.atk + 3 > max_a || (s.atk >= 1045 && s.money < c3)) && s.atk + 1 <= max_a && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[1]) { continue; }
            }
        }
        if need_d {
            let can_b5 = s.def + 6 <= max_d && (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
            let can_3f = s.def + 3 <= max_d && (s.shops_visited & (1u8 << SHOP_3F)) != 0;
            let prefer_b5 = can_b5 && (!can_3f || cb <= 2 * c3 + 1);
            if prefer_b5 {
                maybe_sell_rk(s, wd, ce, sc, cb + keep_gold);
                if s.money >= cb + keep_gold && shop_action(s, wd, ce, sc, SHOP_B5F, &[2]) { continue; }
            }
            if can_3f {
                maybe_sell_rk(s, wd, ce, sc, c3 + keep_gold);
                if s.money >= c3 + keep_gold && shop_action(s, wd, ce, sc, SHOP_3F, &[2]) { continue; }
            }
            if can_b5 {
                maybe_sell_rk(s, wd, ce, sc, cb + keep_gold);
                if s.money >= cb + keep_gold && shop_action(s, wd, ce, sc, SHOP_B5F, &[2]) { continue; }
            }
            if allow_exp_def && s.lv >= 35 && s.def + 5 <= max_d && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if shop_action(s, wd, ce, sc, SHOP_B7F, &[2]) { continue; }
            }
            if allow_exp_def && s.lv >= 35 && s.def + 2 <= max_d && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[2]) { continue; }
            }
        }
        break;
    }
    s.atk >= min_a && s.def >= min_d && s.lv >= want_lv_target
}

/// Build item protection bitmask for ClearOpts based on current stat caps!
/// bit 0=superPotion(56), 1=poisonWine(58), 2=weakWine(59), 3=redGem(27), 4=blueGem(28), 5=Lvupfly(320), 6=sword5(43), 7=shield5(44)
#[inline]
fn safe_item_mask(s: &GameState, max_a: i32, max_d: i32) -> u64 {
    let mut m: u64 = (1 << 0) | (1 << 1) | (1 << 2) | (1 << 6) | (1 << 7);
    let eff_a = if s.weak && max_a >= 800 { s.atk + s.weak_atk } else { s.atk };
    let eff_d = if s.weak && max_d >= 1000 { s.def + s.weak_def } else { s.def };
    if eff_a + 2 > max_a { m |= 1 << 3; }
    if eff_d + 2 > max_d { m |= 1 << 4; }
    if eff_a + 5 > max_a || eff_d + 5 > max_d { m |= 1 << 5; }
    m
}

/// Harvest all reachable safe items:
///   Pass 1 (allow_blue=false): grab all free/yellow-door items (keys, potions, gold, gems, Lvupflies).
///   Pass 2 (allow_blue=true): ONLY open $80 BlueDoors for high-value loot (>= $120: redKey, greenKey, bigKey, gems, moneyPocket, Lvupfly)!
fn sweep_safe_loot(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    allow_yellow: bool,
    allow_blue: bool,
    max_dmg: i32,
) {
    sweep_safe_loot_ex(s, wd, ce, sc, max_a, max_d, prot_mask, allow_yellow, false, false, max_dmg);
    if allow_blue && !s.poison {
        for _ in 0..80 {
            let mut tbits = [0u64; 151];
            let mut any = false;
            let eff_a = if s.weak && max_a >= 800 { s.atk + s.weak_atk } else { s.atk };
            let eff_d = if s.weak && max_d >= 1000 { s.def + s.weak_def } else { s.def };
            let can_rg = eff_a + 2 <= max_a;
            let can_bg = eff_d + 2 <= max_d;
            let can_lv = eff_a + 5 <= max_a && eff_d + 5 <= max_d;
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                let base = f * FLOOR_CELLS;
                for i in 0..FLOOR_CELLS {
                    let c = base + i;
                    let b = s.get_block_cell(c);
                    let want = match b {
                        23 | 24 | 26 | 29 | 63 | 64 => true, // redKey($500), greenKey, bigKey($600), greenGem, moneyPocket($400), shoes (lava immunity!)
                        27 => can_rg,
                        28 => can_bg,
                        320 => can_lv,
                        _ => false,
                    };
                    if want {
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
            if !any { break; }
            let opts = ClearOpts {
                protected_mask: prot_mask,
                step_protect_items: safe_item_mask(s, max_a, max_d),
                allow_red: false,
                allow_blue: true,
                allow_yellow,
                allow_keydoor: false,
                allow_lava: true,
                allow_green: false,
                max_enemy_dmg: max_dmg,
                adjacent_goal: false,
                hard_protect: true,
            };
            let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) else { break; };
            let (hf, hx, hy) = unpack_cell(hit);
            if !clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) { break; }
        }
    }
}

fn sweep_safe_loot_ex(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    allow_yellow: bool,
    allow_blue: bool,
    allow_keydoor: bool,
    max_dmg: i32,
) {
    if s.poison { return; }
    // Pass 1 (allow_lava=false): grab ALL zero-lava loot (incl. redPotions on current side of lava!).
    // Pass 2 (allow_lava=true): cross lava ONLY for high-value loot (NEVER pay -200..-600 HP lava just for a +150 HP redPotion!).
    let lava_passes: &[bool] = if s.items[IT_SHOES] > 0 { &[true] } else { &[false, true] };
    for &allow_lava_pass in lava_passes {
    for _ in 0..160 {
        let mut tbits = [0u64; 151];
        let mut any = false;
        let eff_a = if s.weak && max_a >= 800 { s.atk + s.weak_atk } else { s.atk };
        let eff_d = if s.weak && max_d >= 1000 { s.def + s.weak_def } else { s.def };
        let can_rg = eff_a + 2 <= max_a;
        let can_bg = eff_d + 2 <= max_d;
        let can_lv = eff_a + 5 <= max_a && eff_d + 5 <= max_d;

        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                let b = s.get_block_cell(c);
                let want = match b {
                    // NOTE: Skip 33 (base13(1,1) greenPotion = +2,000 HP behind 55x lavaNet = -2,750 HP -> strict -750..-1,841 raw loss!)
                    21 | 22 | 23 | 24 | 26 | 29 | 31 | 32 | 63 | 64 => true,
                    27 => can_rg,
                    28 => can_bg,
                    320 => can_lv,
                    _ => false,
                };
                if want {
                    tbits[c >> 6] |= 1u64 << (c & 63);
                    any = true;
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts {
            protected_mask: prot_mask,
            step_protect_items: safe_item_mask(s, max_a, max_d),
            allow_red: false,
            allow_blue,
            allow_yellow,
            allow_keydoor,
            allow_lava: allow_lava_pass,
            allow_green: false,
            max_enemy_dmg: max_dmg,
            adjacent_goal: false,
            hard_protect: true,
        };
        let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) else { break; };
        let (hf, hx, hy) = unpack_cell(hit);
        if !clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) { break; }
    }
    }
}

/// Sweep ALL reachable enemies matching `target_eid` (one by one!).
/// If `single_hit_only` is true, steps ADJACENT and hits ONCE (preserving rebirth soldiers of darkKnights!).
fn sweep_enemy_type(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    target_eid: usize,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    allow_yellow: bool,
    allow_blue: bool,
    allow_lava: bool,
    max_blocker_dmg: i32,
    single_hit_only: bool,
    skip_fn: impl Fn(usize, usize, usize) -> bool,
) -> usize {
    sweep_enemy_type_ex(s, wd, ce, sc, target_eid, max_a, max_d, prot_mask, allow_yellow, allow_blue, false, allow_lava, max_blocker_dmg, single_hit_only, skip_fn)
}

fn sweep_enemy_type_ex(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    target_eid: usize,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    allow_yellow: bool,
    allow_blue: bool,
    allow_keydoor: bool,
    allow_lava: bool,
    max_blocker_dmg: i32,
    single_hit_only: bool,
    skip_fn: impl Fn(usize, usize, usize) -> bool,
) -> usize {
    sweep_enemy_type_full(s, wd, ce, sc, target_eid, max_a, max_d, prot_mask, allow_yellow, allow_blue, allow_keydoor, allow_lava, max_blocker_dmg, single_hit_only, true, skip_fn)
}

fn sweep_enemy_type_full(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    target_eid: usize,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    allow_yellow: bool,
    allow_blue: bool,
    allow_keydoor: bool,
    allow_lava: bool,
    max_blocker_dmg: i32,
    single_hit_only: bool,
    hard_protect: bool,
    skip_fn: impl Fn(usize, usize, usize) -> bool,
) -> usize {
    let mut killed = 0usize;
    let mut failed: Vec<usize> = Vec::new();
    for _ in 0..80 {
        let tdmg = s.enemy_damage(wd, ce, target_eid);
        if tdmg == UNBREAKABLE || (tdmg as i64) >= s.hp - 10 { break; }

        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                if failed.contains(&c) { continue; }
                let b = s.get_block_cell(c) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == target_eid {
                    let (ff, fx, fy) = unpack_cell(c);
                    if !skip_fn(ff, fx, fy) {
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
        }
        if !any { break; }

        let opts = ClearOpts {
            protected_mask: prot_mask,
            step_protect_items: safe_item_mask(s, max_a, max_d),
            allow_red: false,
            allow_blue,
            allow_yellow,
            allow_keydoor,
            allow_lava,
            allow_green: false,
            max_enemy_dmg: max_blocker_dmg,
            adjacent_goal: true,
            hard_protect,
        };
        let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, true, opts) else { break; };
        let (hf, hx, hy) = unpack_cell(hit);
        if !clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
            failed.push(hit);
            continue;
        }
        if single_hit_only {
            if goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, allow_lava) {
                killed += 1;
            } else {
                failed.push(hit);
            }
        } else {
            let mut hit_once = false;
            loop {
                let b = s.get_block(hf, hx, hy) as usize;
                if b == 0 || wd.block_cls[b] != CLS_ENEMY { break; }
                let cur_eid = wd.block_enemy[b] as usize;
                if cur_eid != target_eid && ((prot_mask >> cur_eid) & 1) != 0 { break; }
                if !goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, allow_lava) { break; }
                hit_once = true;
                if cur_eid != target_eid { break; }
            }
            if hit_once { killed += 1; } else { failed.push(hit); }
        }
    }
    killed
}

/// Sweep all cheap non-protected enemies (e.g., fodder/wizards/bats/guards with dmg <= max_dmg) for gold & EXP!
fn sweep_fodder(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
    max_dmg: i32,
    allow_yellow: bool,
    allow_blue: bool,
) -> usize {
    if s.poison { return 0; }
    let mut killed = 0usize;
    let mut failed: Vec<usize> = Vec::new();
    for _ in 0..450 {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                if failed.contains(&c) { continue; }
                let b = s.get_block_cell(c) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                    let eid = wd.block_enemy[b] as usize;
                    if ((prot_mask >> eid) & 1) != 0 { continue; }
                    let e = wd.enemies[eid];
                    if e.not_bomb || (e.sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0 { continue; }
                    let d = s.enemy_damage(wd, ce, eid);
                    if d != UNBREAKABLE && d <= max_dmg && (d as i64) < s.hp - 50 {
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts {
            protected_mask: prot_mask,
            step_protect_items: safe_item_mask(s, max_a, max_d),
            allow_red: false,
            allow_blue,
            allow_yellow,
            allow_keydoor: false,
            allow_lava: true,
            allow_green: false,
            max_enemy_dmg: max_dmg,
            adjacent_goal: true,
            hard_protect: true,
        };
        let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, true, opts) else { break; };
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) && goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true) {
            killed += 1;
        } else {
            failed.push(hit);
        }
    }
    killed
}

/// Trigger WEAK intentionally on the nearest reachable poisonSkeleton (while not poisoned & not already weak!).
fn trigger_weak_on_ps(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    e_ps: usize,
    max_a: i32,
    max_d: i32,
    prot_mask: u64,
) -> bool {
    if s.weak { return true; }
    if s.poison {
        if !cure_poison(s, wd, ce, sc, prot_mask) { return false; }
    }
    let pm = prot_mask & !(1u64 << e_ps);
    let mut tbits = [0u64; 151];
    let mut any = false;
    for f in 0..NUM_FLOORS {
        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
        let base = f * FLOOR_CELLS;
        for i in 0..FLOOR_CELLS {
            let c = base + i;
            let b = s.get_block_cell(c) as usize;
            if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_ps {
                tbits[c >> 6] |= 1u64 << (c & 63);
                any = true;
            }
        }
    }
    if !any { return false; }
    let opts = ClearOpts {
        protected_mask: pm,
        step_protect_items: safe_item_mask(s, max_a, max_d),
        allow_red: false,
        allow_blue: true,
        allow_yellow: true,
        allow_keydoor: false,
        allow_lava: true,
        allow_green: false,
        max_enemy_dmg: 10_000,
        adjacent_goal: true,
        hard_protect: true,
    };
    let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, true, opts) else { return false; };
    let (hf, hx, hy) = unpack_cell(hit);
    if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) && goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true) {
        return s.weak;
    }
    false
}

/// Complete constructive 0-HP 2D-Grid Sage WR solver starting from exact verified prefix!
pub fn solve_sage_wr(
    wd: &WorldData,
    prefix_state: &GameState,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    g: &SageWrGenome,
    verbose: bool,
) -> Result<GameState, u8> {
    let mut s = prefix_state.clone();

    let e_yk = wd.enemy_idx("yellowKing");
    let e_so = wd.enemy_idx("soldier");
    let e_rg = wd.enemy_idx("redGuard");
    let e_rk = wd.enemy_idx("redKnight");
    let e_wg = wd.enemy_idx("whiteGhost");
    let e_md = wd.enemy_idx("magicDragon");
    let e_rs = wd.enemy_idx("redSwordsman");
    let e_pb = wd.enemy_idx("poisonBat");
    let e_pz = wd.enemy_idx("poisonZombie");
    let e_dk = wd.enemy_idx("darkKnight");
    let e_ps = wd.enemy_idx("poisonSkeleton");
    let e_sr = wd.enemy_idx("steelRock");
    let e_kg = wd.enemy_idx("redKing");
    let e_e336 = wd.enemy_idx("E336");
    let e_vamp = wd.enemy_idx("vamp");

    let bit = |e: usize| 1u64 << e;
    let all_healers = bit(e_yk) | bit(e_so) | bit(e_rg) | bit(e_rk) | bit(e_wg)
        | bit(e_md) | bit(e_rs) | bit(e_pb) | bit(e_pz) | bit(e_dk)
        | bit(e_ps) | bit(e_sr) | bit(e_kg) | bit(e_e336);

    macro_rules! log_stage {
        ($tag:expr) => {
            if verbose {
                eprintln!(
                    "  [{:10}] HP={:>10} LV={:2} A={:4}({:3}) D={:4}({:2}) AGI={:2} $={:5} E={:4} K={}/{}/{}/{} kd={} kn={} wk={} ps={}",
                    $tag, s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi,
                    s.money, s.exp, s.items[0], s.items[1], s.items[2], s.items[3],
                    s.items[IT_KEYDOOR], s.items[IT_KNIFE], s.weak as u8, s.poison as u8
                );
            }
        };
    }

    // Helper: visit floor stair / target with strict healer protection!
    let go_cell = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, f: usize, x: usize, y: usize, adj: bool, max_a: i32, max_d: i32, prot: u64, allow_r: bool, allow_kd: bool, allow_g: bool, max_d_en: i32| -> bool {
        let opts = ClearOpts {
            protected_mask: prot,
            step_protect_items: safe_item_mask(s, max_a, max_d),
            allow_red: allow_r,
            allow_blue: true,
            allow_yellow: true,
            allow_keydoor: allow_kd,
            allow_lava: true,
            allow_green: allow_g,
            max_enemy_dmg: max_d_en,
            adjacent_goal: adj,
            hard_protect: true,
        };
        clear_path_to(s, wd, ce, sc, f, x, y, opts)
    };

    // Exact remaining mandatory pre-base25 RedDoors (20 total -> 10 RKs sold out of 30 pre-base25 RKs, NEVER 11!)
    // Includes main2(5,6) (+2 RK refund), main2(3,5) (mandatory for main2(6,2) SHOP_KEY & pickaxe!), and BOTH MOTA6 DEF & ATK!
    let needed_rks_now = |s: &GameState| -> i16 {
        let mut r: i16 = 0;
        if s.get_block(wd.f_main2, 5, 6) == 19 { r += 1; }
        if s.get_block(wd.f_main2, 3, 5) == 19 { r += 1; }
        if s.get_block(wd.f_main11, 1, 7) == 24 && s.get_block(wd.f_main11, 3, 4) == 19 { r += 1; }
        if s.get_block(wd.f_main12, 11, 7) == 19 { r += 1; }
        if s.get_block(wd.f_main15, 6, 6) == 19 { r += 1; }
        if s.get_block(wd.f_main17, 3, 1) == 19 { r += 1; }
        if s.get_block(wd.f_mota1, 6, 5) == 19 { r += 1; }
        if s.get_block(wd.f_mota5, 1, 5) == 19 && s.items[IT_PROOF_SAGE] == 0 && !s.proof { r += 1; }
        if s.get_block(wd.f_base10, 6, 10) == 19 { r += 1; }
        if s.get_block(wd.f_base10, 6, 4) == 19 { r += 1; }
        if s.get_block(wd.f_base14, 2, 9) == 19 { r += 1; }
        if s.get_block(wd.f_base14, 6, 9) == 19 { r += 1; }
        if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { r += 1; }
        if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { r += 1; }
        if s.get_block(wd.f_base15, 11, 3) == 42 { r += 3; }
        if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { r += 2; }
        if s.get_block(wd.f_mota9, 6, 1) == 43 { r += 2; }
        // Count ALL remaining uncollected pre-base25 RKs & bigKeys (excluding base23(7,9) until collected for safety)
        let mut future: i16 = 0;
        for f in 0..NUM_FLOORS {
            if f == wd.f_base25 || f == wd.f_mota8 { continue; }
            let base = f * FLOOR_CELLS;
            for ci in 0..FLOOR_CELLS {
                let b = s.get_block_cell(base + ci);
                if b == 23 || b == 26 {
                    if f == wd.f_base23 && ci == 9 * 13 + 7 { continue; }
                    future += 1;
                }
            }
        }
        (r - future).max(0)
    };

    // Helper: grab MOTA6(6,2) greenGem (+1 AGI -> 11!) and optionally MOTA6(6,3) Lvupfly!
    // CRITICAL: base9(4,1) has a mandatory redGem (+2 ATK) right before base9(5,1) warp — allow stepping on it!
    let grab_mota6_gg_lv = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, max_a: i32, max_d: i32, prot: u64, want_lv: bool| {
        let need_gg = s.get_block(wd.f_mota6, 6, 2) == 29;
        let need_lv = want_lv && s.get_block(wd.f_mota6, 6, 3) == 320 && s.atk + 5 <= max_a && s.def + 5 <= max_d;
        if !need_gg && !need_lv { return; }
        let _ = ensure_keydoor(s, wd, ce, sc, 2);
        let _ = ensure_keys(s, wd, ce, sc, 2, 0);
        let ma_b9 = max_a.max(s.atk + 2);
        if go_cell(s, ce, sc, wd.f_base9, 5, 1, true, ma_b9, max_d, prot, false, true, false, 12_000) {
            if s.get_block(wd.f_base9, 5, 1) == 331 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_KEYDOOR, true);
            }
            // MODE_KEYDOOR turns 331 into 16 (yellowDoor) -> 1st MODE_AUTO opens yellowDoor -> 2nd MODE_AUTO enters MOTA6 warp!
            if s.floor as usize == wd.f_base9 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, true);
            }
            if s.floor as usize == wd.f_base9 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, true);
            }
            if s.floor as usize == wd.f_mota6 {
                if need_gg {
                    let im6 = safe_item_mask(s, ma_b9, max_d);
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_mota6, 6, 2, ClearOpts { allow_yellow: true, allow_blue: true, step_protect_items: im6, max_enemy_dmg: 5000, ..Default::default() });
                }
                if need_lv && s.get_block(wd.f_mota6, 6, 3) == 320 && s.atk + 5 <= max_a && s.def + 5 <= max_d {
                    let im6b = safe_item_mask(s, max_a, max_d);
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_mota6, 6, 3, ClearOpts { allow_yellow: true, allow_blue: true, step_protect_items: im6b, max_enemy_dmg: 5000, ..Default::default() });
                }
                // Grab all 8 FREE redPotions on MOTA6(8..11, 1..2) (+1,200 raw = +4,800 HP FREE, 0 doors, 0 monsters!)
                for &(px, py) in &[(8usize,1usize),(9,1),(10,1),(11,1),(8,2),(9,2),(10,2),(11,2)] {
                    if s.get_block(wd.f_mota6, px, py) == 31 {
                        let _ = clear_path_to(s, wd, ce, sc, wd.f_mota6, px, py, ClearOpts { step_protect_items: safe_item_mask(s, max_a, max_d), max_enemy_dmg: 0, ..Default::default() });
                    }
                }
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, true);
            }
        }
    };

    // Helper: unlock base14 doorShop + base16 amulet + base17 sword4 + MOTA7 (+4 AGI -> 15!)
    let unlock_mota7 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, max_a: i32, max_d: i32, prot: u64| -> bool {
        // Explore base10..base17 stairs without touching healers!
        // First visit base14 doorShop (7,11) & descend to base15 -> base16 -> base17!
        let _ = go_cell(s, ce, sc, wd.f_base14, 7, 11, true, max_a, max_d, prot, false, false, false, 15_000);
        if s.floor as usize == wd.f_base14 && (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 {
            let _ = goto_and_act(s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, true);
            if s.active_shop == SHOP_DOOR as u8 { let _ = s.apply_shop_choice(SHOP_DOOR as u8, 1); }
        }
        // Descend base14 -> base15 -> base16 -> base17 (allow killing blocking base15 soldiers + base15(1,10) YK if needed!)
        let _ = go_cell(s, ce, sc, wd.f_base14, 9, 11, false, max_a, max_d, prot, false, false, false, 20_000);
        let _ = go_cell(s, ce, sc, wd.f_base15, 3, 11, false, max_a, max_d, prot & !bit(e_so) & !bit(e_yk), false, false, false, 20_000);
        // Optionally buy base16 (1,7) magic_amulet ($700) -> drops redWizard DEF by D/3 so A<=516 kills redWizard cleanly!
        if g.buy_amulet && s.items[IT_AMULET] == 0 && s.money >= 700 {
            if go_cell(s, ce, sc, wd.f_base16, 1, 7, true, max_a, max_d, prot, false, false, false, 25_000) {
                if goto_and_act(s, wd, ce, sc, wd.f_base16, 1, 7, MODE_AUTO, true) && s.active_dialog == 4 {
                    let _ = s.apply_dialog_choice(wd, 0);
                }
            }
        }
        // Descend base16 -> base17 -> grab sword4 @ base17(11,11) (uses 2 walldoors at (11,9),(11,10)!)
        // Note: base16(7,7) and base17(11,8) have mandatory redGems (+2 ATK each) on the corridor!
        let _ = go_cell(s, ce, sc, wd.f_base16, 9, 11, false, max_a, max_d, prot, false, false, false, 25_000);
        if s.atk_critical < 100 {
            let _ = ensure_keydoor(s, wd, ce, sc, 2);
            let _ = ensure_keys(s, wd, ce, sc, 2, 1);
            if !go_cell(s, ce, sc, wd.f_base17, 11, 11, true, max_a, max_d, prot, false, true, false, 25_000) {
                return false;
            }
            // Pick up sword4 at base17(11,11) -> becomes flower 168 -> step onto (11,11) to enter MOTA7!
            let _ = goto_and_act(s, wd, ce, sc, wd.f_base17, 11, 11, MODE_AUTO, true);
            if s.floor as usize == wd.f_base17 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base17, 11, 11, MODE_AUTO, true);
            }
            if s.floor as usize == wd.f_mota7 {
                // Grab MOTA7(11,1) +3 AGI NPC and MOTA7(8,11) +1 AGI greenGem!
                let _ = go_cell(s, ce, sc, wd.f_mota7, 11, 1, true, max_a + 40, max_d, prot, false, false, false, 15_000);
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota7, 11, 1, MODE_AUTO, true);
                let _ = go_cell(s, ce, sc, wd.f_mota7, 8, 11, false, max_a + 40, max_d, prot, false, false, false, 15_000);
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota7, 6, 11, MODE_AUTO, true); // leave MOTA7 back to base17
            }
        }
        s.atk_critical >= 100
    };

    // =========================================================================
    // STAGE 0 (PRE-6177): From act# 3686 (main12, A=216(30), D=212(25), LV=6):
    //   1. Hold A=216 -> MOTA1..5 (badHero @ D=325 = 19 dmg!) -> Sage Lv1 (AGI=10)
    //   2. Level LV 6 -> 20 via 7F +1 LV (A=216 -> 258 EXACT!) -> base7 Sage Lv2!
    //   3. Sweep blueKnight (17x @ +6,044 = +411k!), ghostSkeleton (20x @ +3,907 = +313k!),
    //      blueGuard (20x @ L2 +3,130 / L3 +4,215 = +250k..+337k!),
    //   4. Hit Sage Lv3 (LV=35) at A<=500, D=600 (ZERO redWizard damage!) -> ALL 11 yellowKings @ +22,296 (+981k)!
    // =========================================================================
    log_stage!("START");
    let e_zk = wd.enemy_idx("zombieKnight");
    let e_bk = wd.enemy_idx("blueKnight");
    let e_gs = wd.enemy_idx("ghostSkeleton");
    let e_bg = wd.enemy_idx("blueGuard");
    let e_oc = wd.enemy_idx("octopus");
    let e_rw = wd.enemy_idx("redWizard");
    let e_bw = wd.enemy_idx("brownWizard");
    let e_rb = wd.enemy_idx("redBat");
    let e_sw = wd.enemy_idx("swordsman");
    let early_healers = all_healers | bit(e_bk) | bit(e_gs) | bit(e_bg);

    // =========================================================================
    // STAGE -1 (PRE-3686, act# 1178 main8 IT_FLY): PURE STAIR-RUSH main8 -> main15 (SHOP_ACQ) with 0..3 3F HP buys (vs OPT's 7!)
    // Uses 7F +2 DEF (20 EXP -> +2 DEF, ~10 EXP/stat!) + main8/7/9/13 free bluePotions + main10(10,2) FREE blueKey/redKey!
    // =========================================================================
    if (s.shops_visited & (1u8 << SHOP_ACQ)) == 0 {
        let e_slm = wd.enemy_idx("slimelord");
        let e_skc = wd.enemy_idx("skeletonCaptain");
        let e_ykn = wd.enemy_idx("yellowKnight");
        let neg1_prot = early_healers | bit(e_oc) | bit(e_zk) | bit(e_sw) | bit(e_rb);
        let mut hp_buys: u8 = 0;
        let mut lv_buys: u8 = 0;
        let mut def7_buys: u8 = 0;

        // Helper: buy optimal 7F +2 DEF (10 EXP/stat!) + 3F ATK/DEF (at most 1 emergency 3F HP per outer step!)
        let mut buy_3f_early = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, allow_emerg_hp: bool| {
            if !ensure_shop_floor(s, wd, ce, sc) { return; }
            if lv_buys < g.s_neg1_use_7f_lv && s.exp >= 70 && (allow_emerg_hp || s.hp < 500) {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { lv_buys += 1; }
            }
            // Spend EXP on 7F +2 DEF (20 EXP -> +2 DEF -> crushes main8..15 damage with ZERO early HP buys!)
            while def7_buys < g.s_neg1_7f_def_max && s.exp >= 20 && s.def < 155 {
                if !shop_action(s, wd, ce, sc, SHOP_7F, &[2]) { break; }
                def7_buys += 1;
            }
            let mut bought_hp_here = false;
            loop {
                let c3 = 20 + s.shop_3f_times;
                if s.money < c3 { break; }
                let m10_thr = if s.def >= 72 { 240 } else if s.def >= 62 { 340 } else if s.def >= 54 { 440 } else { 560 };
                let on_m9_pre11 = ((s.visited >> wd.f_main9) & 1) != 0 && ((s.visited >> wd.f_main11) & 1) == 0 && s.def_critical <= 25;
                let hp_thr = if allow_emerg_hp {
                    if s.def_critical > 25 { 360 } else if on_m9_pre11 { m10_thr } else { 320 }
                } else if on_m9_pre11 {
                    m10_thr
                } else { 120 };
                if !bought_hp_here && s.hp < hp_thr && hp_buys < g.s_neg1_max_hp {
                    if shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { hp_buys += 1; bought_hp_here = true; continue; }
                }
                // Exact m.def breakpoints: rock(70)->74, then 100% DEF-FIRST (zombie=33, skelSol=5, YK=43, slimelord=60!)
                // At D=95..125, zombie=0, skelSol=1, YK=5, slimelord=15 -> crushes main9..15 damage to near-ZERO!!
                let min_a_cur = if ((s.visited >> wd.f_main13) & 1) == 0 { 74 }
                    else if ((s.visited >> wd.f_main14) & 1) == 0 { 82 }
                    else if ((s.visited >> wd.f_main15) & 1) == 0 { 92 }
                    else { 104 };
                let ch: i8 = if s.atk < min_a_cur || s.atk < s.def + g.s_neg1_atk_lead { 1 } else { 2 };
                if !shop_action(s, wd, ce, sc, SHOP_3F, &[ch]) { break; }
            }
        };

        // Step -1.0: Immediately grab IT_FLY @ main8(10,8) + FREE main8(11,8) bluePotion (+500 HP!) + main8(11,9) blueGem (+2 D)!
        if ((s.visited >> wd.f_main8) & 1) != 0 && s.items[IT_FLY] == 0 {
            if go_cell(&mut s, ce, sc, wd.f_main8, 10, 8, true, 215, 220, neg1_prot, false, false, false, 800) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main8, 10, 8, MODE_AUTO, true);
            }
        }
        if s.items[IT_FLY] > 0 {
            for &(fl, px, py) in &[
                (wd.f_main8, 11usize, 8usize), // FREE bluePotion (+500 HP!)
                (wd.f_main8, 11, 9),           // FREE blueGem (+2 DEF!)
            ] {
                if s.get_block(fl, px, py) != 0 {
                    let _ = go_cell(&mut s, ce, sc, fl, px, py, false, 215, 220, neg1_prot, false, false, false, 100);
                }
            }
        }

        // Loop 1: PURE STAIR-RUSH to main15(9,1) SHOP_ACQ — NO unnecessary optional fights!
        for step_n1 in 0..48 {
            let cur_prot = if s.def < 48 { neg1_prot | bit(e_slm) | bit(e_skc) | bit(e_ykn) }
                else if s.def < 68 { neg1_prot | bit(e_slm) | bit(e_skc) }
                else { neg1_prot };
            buy_3f_early(&mut s, ce, sc, false);
            let prev_vis = s.visited;
            let prev_hp = s.hp;
            let prev_money = s.money;
            let prev_exp = s.exp;
            let prev_dc = s.def_critical;

            // 1. Grab main7 free YKs/potions & main8 gems/potions FIRST so we hit A >= 74 cleanly before shield3 & main9!
            for &(fl, gx, gy, dmg_cap) in &[
                (wd.f_main7, 8usize, 8usize, 180i32), // bluePotion (+500 HP)
                (wd.f_main7, 8, 7, 180),              // redPotion (+200 HP)
                (wd.f_main7, 5, 1, 140),              // yellowKey
                (wd.f_main7, 6, 1, 140),              // yellowKey
                (wd.f_main7, 5, 2, 140),              // yellowKey
                (wd.f_main7, 1, 3, 140),              // yellowKey
                (wd.f_main8, 4, 4, 220),              // redGem (+2 ATK)
                (wd.f_main8, 4, 5, 220),              // redGem (+2 ATK)
                (wd.f_main8, 4, 7, 220),              // bluePotion (+500 HP)
                (wd.f_main8, 4, 8, 220),              // bluePotion (+500 HP)
                (wd.f_main8, 8, 4, 220),              // blueGem (+2 DEF)
                (wd.f_main8, 8, 5, 220),              // blueGem (+2 DEF)
                (wd.f_main9, 1, 8, 220),              // redPotion (+200 HP)
                (wd.f_main9, 2, 8, 220),              // redPotion (+200 HP)
                (wd.f_main9, 1, 3, 240),              // bluePotion (+500 HP) + 3 YKs!
                (wd.f_main9, 2, 3, 240),
                (wd.f_main9, 1, 4, 240),
                (wd.f_main13, 3, 3, 260),             // bluePotion (+500 HP)
                (wd.f_main13, 3, 4, 260),             // FREE blueKey!
                (wd.f_main14, 11, 3, 350),            // Lvupfly (+5A/+5D/+250 HP!)
            ] {
                if ((s.visited >> fl) & 1) != 0 && s.get_block(fl, gx, gy) != 0 {
                    let dl = (s.hp - 15).max(10).min(dmg_cap as i64) as i32;
                    let allow_bd_g = fl == wd.f_main9 && (gx <= 2 && gy <= 4) && s.items[IT_BLUE_KEY] >= 1;
                    let o = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: allow_bd_g, allow_lava: true, max_enemy_dmg: dl, hard_protect: true, ..Default::default() };
                    if clear_path_to(&mut s, wd, ce, sc, fl, gx, gy, o) {
                        buy_3f_early(&mut s, ce, sc, false);
                    }
                }
            }
            // Grab FREE right-half main10 loot via main9(10,8)->main10(10,8) (NOT one-way! +2A, +2D, +300 HP!)
            if ((s.visited >> wd.f_main9) & 1) != 0 && (s.get_block(wd.f_main10, 8, 8) == 27 || s.get_block(wd.f_main10, 8, 6) == 28) && s.atk >= 74 && s.def >= 48 {
                let dlr = (s.hp - 15).max(20).min(280) as i32;
                let or9 = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dlr, hard_protect: true, ..Default::default() };
                if clear_path_to(&mut s, wd, ce, sc, wd.f_main9, 10, 8, or9) && s.floor as usize == wd.f_main10 {
                    for &(gx, gy) in &[(8usize, 8usize), (10, 6), (8, 6), (11, 5)] {
                        if s.get_block(wd.f_main10, gx, gy) != 0 {
                            let dl10r = (s.hp - 15).max(10).min(220) as i32;
                            let o10r = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl10r, hard_protect: true, ..Default::default() };
                            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, gx, gy, o10r);
                        }
                    }
                    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 10, 8, ClearOpts { max_enemy_dmg: 0, allow_yellow: false, allow_blue: false, ..Default::default() });
                }
            }
            // Grab main6(1,1) shield3 (+7 DEF, dc: 30->25) once A >= 70 (much cheaper dmg than at A=55!)
            if s.get_block(wd.f_main6, 1, 1) == 40 && s.items[IT_YELLOW_KEY] >= 1 && s.atk >= 70 {
                let d_lim = (s.hp - 15).max(40).min(500) as i32;
                let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 215, 220, neg1_prot, false, false, false, d_lim);
                buy_3f_early(&mut s, ce, sc, false);
            }

            // 3. STAIR-RUSH: main8(11,6) -> main9(2,7) -> main10(5,1) -> main11(11,1)->main10(10..11,2) FREE BK/RK -> main11(6,10) -> main12(8,10) -> main13(2,7) -> main14(6,11) -> main15(9,1)!
            if ((s.visited >> wd.f_main8) & 1) != 0 && ((s.visited >> wd.f_main9) & 1) == 0 && s.items[IT_FLY] > 0 && s.atk >= 73 {
                let dl8 = (s.hp - 15).max(20).min(450) as i32;
                let o = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl8, hard_protect: true, ..Default::default() };
                let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main8, 11, 6, o);
            }
            // CRITICAL: main9(2,7) -> main10 is a ONE-WAY DROP (no downFloor in left half of main10; quickShop disabled on main10)!
            // NEVER enter main10 until D >= 58 (so main10 total dmg <= 340) AND HP >= m10_need_hp!
            let m10_need_hp: i64 = if s.def >= 75 { 220 } else if s.def >= 65 { 340 } else if s.def >= 58 { 440 } else { 9999 };
            if ((s.visited >> wd.f_main9) & 1) != 0 && ((s.visited >> wd.f_main11) & 1) == 0 && s.def_critical <= 25 && s.items[IT_YELLOW_KEY] >= 1 && s.def >= 58 {
                if s.hp < m10_need_hp && s.money >= 20 + s.shop_3f_times {
                    buy_3f_early(&mut s, ce, sc, true);
                }
                if s.hp >= m10_need_hp && s.atk >= 74 {
                    let dl9 = (s.hp - 15).max(20).min(600) as i32;
                    let o9 = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl9, hard_protect: true, ..Default::default() };
                    if clear_path_to(&mut s, wd, ce, sc, wd.f_main9, 2, 7, o9) && s.floor as usize == wd.f_main10 {
                        let dl10 = (s.hp - 10).max(20).min(800) as i32;
                        let o10 = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl10, hard_protect: true, ..Default::default() };
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, o10);
                    }
                }
            }
            // FREE main10(10,2) blueKey + (11,2) redKey + (9,2) yellowKey via main11(11,1) downFloor (ZERO fights!!)!
            if ((s.visited >> wd.f_main11) & 1) != 0 && (s.get_block(wd.f_main10, 10, 2) == 22 || s.get_block(wd.f_main10, 11, 2) == 23) {
                let dl11 = (s.hp - 15).max(20).min(450) as i32;
                let o11 = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl11, hard_protect: true, ..Default::default() };
                if clear_path_to(&mut s, wd, ce, sc, wd.f_main11, 11, 1, o11) && s.floor as usize == wd.f_main10 {
                    for &(gx, gy) in &[(11usize, 2usize), (10, 2), (9, 2)] {
                        if s.get_block(wd.f_main10, gx, gy) != 0 {
                            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, gx, gy, o11);
                        }
                    }
                    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 11, 1, o11);
                }
            }
            // Climb main11(6,10) [0 BDs] -> main12(8,10) [2 steps, 0 fights!] -> main13(2,7) [1 BD (7,4)] -> main14(6,11) [1 BD (9,5)] -> main15(9,1)!
            for &(fl, ux, uy, nxt, need_bd) in &[
                (wd.f_main11, 6usize, 10usize, wd.f_main12, false),
                (wd.f_main12, 8, 10, wd.f_main13, false),
                (wd.f_main13, 2, 7, wd.f_main14, true),
                (wd.f_main14, 6, 11, wd.f_main15, true),
            ] {
                if ((s.visited >> fl) & 1) != 0 && ((s.visited >> nxt) & 1) == 0 {
                    let dlf = (s.hp - 15).max(20).min(750) as i32;
                    let of = ClearOpts { protected_mask: neg1_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: need_bd, allow_lava: true, max_enemy_dmg: dlf, hard_protect: true, ..Default::default() };
                    let _ = clear_path_to(&mut s, wd, ce, sc, fl, ux, uy, of);
                }
            }
            if ((s.visited >> wd.f_main15) & 1) != 0 {
                let dl15 = (s.hp - 15).max(15).min(950) as i32;
                let m15_prot = neg1_prot & !bit(e_rb);
                let o15 = ClearOpts { protected_mask: m15_prot, step_protect_items: safe_item_mask(&s, 215, 220), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: dl15, adjacent_goal: true, hard_protect: true, ..Default::default() };
                if clear_path_to(&mut s, wd, ce, sc, wd.f_main15, 9, 1, o15) {
                    if goto_and_act(&mut s, wd, ce, sc, wd.f_main15, 9, 1, MODE_AUTO, true) && s.active_shop == SHOP_ACQ as u8 {
                        let _ = s.apply_shop_choice(SHOP_ACQ as u8, 3);
                    }
                }
            }
            if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 { break; }
            if s.visited != prev_vis || s.def_critical != prev_dc { continue; }

            // 4. ONLY if stairs stalled: grab zero-BD safe loot & ultra-cheap fodder (allow YKs before main9 so main7's 4 YKs & $150 fodder are harvested!)
            let keep_yk_f = if ((s.visited >> wd.f_main9) & 1) == 0 { false }
                else if ((s.visited >> wd.f_main11) & 1) == 0 { s.items[IT_YELLOW_KEY] <= 1 }
                else if ((s.visited >> wd.f_main14) & 1) == 0 { s.items[IT_YELLOW_KEY] <= 3 }
                else { s.items[IT_YELLOW_KEY] <= 2 };
            let fod_cap = (s.hp / 3).max(20).min(80 + step_n1 * 12) as i32;
            sweep_safe_loot(&mut s, wd, ce, sc, 215, 220, cur_prot, !keep_yk_f, false, fod_cap);
            let k_f = sweep_fodder(&mut s, wd, ce, sc, 215, 220, cur_prot, fod_cap, !keep_yk_f, false);
            buy_3f_early(&mut s, ce, sc, false);

            if k_f == 0 && s.hp == prev_hp && s.money == prev_money && s.exp == prev_exp {
                // Emergency: 1 HP buy OR slightly wider cheap fodder/loot (never opening BlueDoors needed for main13/14!)
                buy_3f_early(&mut s, ce, sc, true);
                let allow_bk_fb = s.items[IT_BLUE_KEY] > if ((s.visited >> wd.f_main14) & 1) != 0 { 1 } else { 2 };
                let fb_d = (s.hp - 15).max(30).min(480) as i32;
                sweep_safe_loot(&mut s, wd, ce, sc, 215, 220, neg1_prot, true, allow_bk_fb, fb_d);
                let k_fb = sweep_fodder(&mut s, wd, ce, sc, 215, 220, neg1_prot, fb_d, true, allow_bk_fb);
                if k_fb > 0 { buy_3f_early(&mut s, ce, sc, false); }
            }
            if verbose && step_n1 % 8 == 0 {
                eprintln!("      [n1={:2}] HP={:4} A={:3} D={:3}({:2}) $={:3} E={:3} K={}/{}/{} s3f={} vis9/11/13/14/15={}/{}/{}/{}/{}",
                    step_n1, s.hp, s.atk, s.def, s.def_critical, s.money, s.exp, s.items[0], s.items[1], s.items[2], s.shop_3f_times,
                    (s.visited >> wd.f_main9)&1, (s.visited >> wd.f_main11)&1, (s.visited >> wd.f_main13)&1, (s.visited >> wd.f_main14)&1, (s.visited >> wd.f_main15)&1);
            }
        }
        if (s.shops_visited & (1u8 << SHOP_ACQ)) == 0 {
            if verbose { eprintln!("    -> [FAIL_N1_ACQ] hp_buys={} lv_buys={} def7={} s3f={} vis_m8={} vis_m9={} vis_m11={} vis_m14={} vis_m15={}", hp_buys, lv_buys, def7_buys, s.shop_3f_times, (s.visited >> wd.f_main8) & 1, (s.visited >> wd.f_main9) & 1, (s.visited >> wd.f_main11) & 1, (s.visited >> wd.f_main14) & 1, (s.visited >> wd.f_main15) & 1); }
            log_stage!("FAIL_N1_ACQ");
            return Err(24);
        }
        if verbose { eprintln!("    -> [N1_ACQ] hp_buys={} lv_buys={} def7={} s3f={}", hp_buys, lv_buys, def7_buys, s.shop_3f_times); }
        log_stage!("N1_ACQ");
    }

    // Phase -1.2: From SHOP_ACQ unlocked (any prefix at main15 SHOP_ACQ, incl. prefix_dp_hp5_lv1_d3!) -> main2 SHOP_KEY -> main15..20 sword2 + pickaxe + shield1!
    if s.proof_lv < 2 && (s.atk_critical < 30 || (!s.main20_event_done && s.items[IT_PICKAXE] == 0 && s.npcb2times == 0)) {
        let e_rb_p12 = wd.enemy_idx("redBat");
        let neg1_prot = early_healers | bit(e_oc) | bit(e_zk) | bit(e_sw) | bit(e_rb_p12);
        // Step 1: Sell surplus RedKeys (keep 1 for main2(5,6) -> refunds 2 RKs!) & pump DEF FIRST!
        // CRITICAL: main2(5,6) RD -> main2(2,9..10) 2x RK + main2(6,10) SHOP_KEY + main2(4,8..9) gems ONLY fights 1 yellowKnight (0 dmg @ D>=120)!
        // Step 1: Sell ONLY surplus RKs (keep $320 cash for ensure_keys!) & pump D -> 211 (if low-HP high-D prefix) or 165 so main2 SHOP_KEY & potions are 0-dmg!
        // Step 1: Before main2(5,6) (which refunds +2 RKs!), keep 1 RK; if main2(5,6) already open, keep 2 RKs!
        // Step 1: Open main2(5,6) FIRST if affordable (0 dmg @ D>=120 -> refunds +2 RKs!), then pump DEF FIRST to 211 (0 dmg on redBats & main2 potions!) BEFORE buying any ATK!
        let m2_prot = early_healers | bit(e_oc) | bit(e_zk) | bit(e_sw); // allow main2(5,4) redBat (0 dmg @ D>=211!) for SHOP_KEY!
        if s.def >= 120 && s.get_block(wd.f_main2, 2, 10) == 23 && s.items[IT_RED_KEY] >= 1 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 10, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 9, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 4, 8, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 4, 9, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 5, 10, false, 185, 230, m2_prot, true, false, false, 800);
        }
        let krk_p12a = needed_rks_now(&s).max(if s.get_block(wd.f_main2, 2, 10) == 23 { 1 } else { 2 });
        let min_d_p12 = if s.def >= 120 && s.hp < 500 { if s.def_critical >= 30 { 186 } else { 211 } } else { 165 };
        let ca_p12 = if s.hp < 500 { s.atk } else { s.atk.max(130) };
        let kg_p12a = if s.def >= 120 && s.hp < 500 { 60 } else { 0 };
        let _ = tune_stats(&mut s, wd, ce, sc, ca_p12, ca_p12 + 12, min_d_p12, min_d_p12 + 12, 4, kg_p12a, krk_p12a);
        // Immediately refill HP from zero-dmg main1..15 safe potions BEFORE entering main2(6,2)!
        if s.hp < 400 {
            sweep_safe_loot(&mut s, wd, ce, sc, 180, 230, neg1_prot, true, false, 150);
        }
        if s.get_block(wd.f_main2, 2, 10) == 23 && s.items[IT_RED_KEY] >= 1 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 10, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 9, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 4, 8, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 4, 9, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 5, 10, false, 185, 230, m2_prot, true, false, false, 800);
        }
        if (s.shops_visited & (1u8 << SHOP_KEY)) == 0 {
            if go_cell(&mut s, ce, sc, wd.f_main2, 6, 2, true, 185, 230, m2_prot, true, false, false, 800) {
                if goto_and_act(&mut s, wd, ce, sc, wd.f_main2, 6, 2, MODE_AUTO, true) && s.active_shop == SHOP_KEY as u8 {
                    let _ = s.apply_shop_choice(SHOP_KEY as u8, -1);
                }
            }
        }
        // Immediately grab main2(2,3),(3,3) +300 HP potions (0 dmg @ D>=211!) before anything else!
        if s.get_block(wd.f_main2, 2, 3) == 31 && (s.get_block(wd.f_main2, 3, 5) == 0 || s.items[IT_RED_KEY] >= 1) {
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 3, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 3, 3, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 2, false, 185, 230, m2_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 3, 2, false, 185, 230, m2_prot, true, false, false, 800);
        }
        // Refill HP from main1..15 safe potions FIRST (0 dmg @ D>=150!) & sell ONLY surplus RKs to push D -> 200+ BEFORE fighting any redBat!
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        sweep_safe_loot(&mut s, wd, ce, sc, 180, 225, neg1_prot, true, true, 150);
        sweep_fodder(&mut s, wd, ce, sc, 180, 225, neg1_prot, 120, true, false);
        sweep_safe_loot(&mut s, wd, ce, sc, 180, 225, neg1_prot, true, true, 150);
        let krk_p12b = needed_rks_now(&s).max(2);
        let _ = tune_stats(&mut s, wd, ce, sc, 145, 165, 200, 215, 4, 0, krk_p12b);
        // Step 2: Harvest main2(3,5) RD loot (+2A, +2D, +300 HP; RD is mandatory for main2(6,2) SHOP_KEY & pickaxe!) + main12 shield1!
        let e_rp_p12 = wd.enemy_idx("redPriest");
        let p12_prot = early_healers | bit(e_oc) | bit(e_zk);
        let p12_fod_prot = p12_prot | bit(e_rp_p12); // defer optional redPriests until A>=280 (35 dmg vs 187 dmg -> +6k HP!)
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        sweep_safe_loot(&mut s, wd, ce, sc, 180, 225, p12_prot, true, true, 250);
        if s.get_block(wd.f_main2, 2, 2) == 27 && (s.get_block(wd.f_main2, 3, 5) == 0 || s.items[IT_RED_KEY] >= 1) {
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 2, false, 185, 225, p12_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 3, 2, false, 185, 225, p12_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 2, 3, false, 185, 225, p12_prot, true, false, false, 800);
            let _ = go_cell(&mut s, ce, sc, wd.f_main2, 3, 3, false, 185, 225, p12_prot, true, false, false, 800);
        }
        if !g.grab_shield2_late && s.get_block(wd.f_main6, 1, 1) == 40 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 185, 225, p12_prot, false, false, false, 800);
        }
        if s.get_block(wd.f_main12, 6, 8) == 26 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main12, 6, 8, false, 185, 225, p12_prot, false, false, false, 800);
        }
        if go_cell(&mut s, ce, sc, wd.f_main14, 2, 1, true, 185, 225, p12_prot, false, false, false, 800) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, true);
        }
        // Open main12(11,7) RD (refunded at (11,10)! +1 BK at (10,10)!), kill 4 redBats at main12(10..11,8..9) (0 dmg @ D>=200!)
        // CRITICAL: When grab_shield2_late==true, LEAVE shield1 (8,8) on floor until Stage H to keep dc=25..30 through Stage F (+55k..+91k HP FREE!!)!
        if s.get_block(wd.f_main12, 11, 10) == 23 || (!g.grab_shield2_late && s.get_block(wd.f_main12, 8, 8) == 36) {
            let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_main12, 11, 10, false, 185, 235, p12_prot, true, false, false, 1500);
            let _ = go_cell(&mut s, ce, sc, wd.f_main12, 10, 10, false, 185, 235, p12_prot, true, false, false, 1500);
            for &(bx, by) in &[(10usize, 8usize), (11, 8), (10, 9), (11, 9)] {
                if s.get_block(wd.f_main12, bx, by) != 0 {
                    if go_cell(&mut s, ce, sc, wd.f_main12, bx, by, true, 185, 235, p12_prot, true, false, false, 1500) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main12, bx, by, MODE_AUTO, true);
                    }
                }
            }
            if !g.grab_shield2_late && s.get_block(wd.f_main12, 8, 8) == 36 {
                let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 185, 255, p12_prot, false, false, false, 1500);
            }
        }
        // Step 3: Sweep main1..15 fodder & tune A=168..192, D>=215 (0 dmg on ALL swordsmen/redBats!) before climbing main15..20 -> sword2 (+16 ATK)!
        let krk_p12c = needed_rks_now(&s).max(2);
        let _ = tune_stats(&mut s, wd, ce, sc, 168, 192, 215, 250, 3, 40, krk_p12c);
        // Buy keys conservatively (4 YK, 2 BK — NEVER burn $320 on 4 unused BKs before D>=215!)
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        sweep_safe_loot(&mut s, wd, ce, sc, 195, 260, p12_fod_prot, true, true, 120);
        sweep_fodder(&mut s, wd, ce, sc, 195, 260, p12_fod_prot, 200, true, false);
        sweep_safe_loot(&mut s, wd, ce, sc, 195, 260, p12_fod_prot, true, true, 250);
        // Ensure D>=215 BEFORE entering main15..18 so redBats/swordsmen deal 0 dmg!
        if s.def < 215 {
            let krk_p12c2 = needed_rks_now(&s).max(1);
            let _ = tune_stats(&mut s, wd, ce, sc, 162, 190, 215, 250, 4, 80, krk_p12c2);
        }
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        let _ = go_cell(&mut s, ce, sc, wd.f_main15, 10, 11, false, 195, 260, p12_prot, false, false, false, 2000);
        let _ = go_cell(&mut s, ce, sc, wd.f_main16, 10, 2, false, 195, 260, p12_prot, false, false, false, 2000);
        // Grab FREE main16/main17 potions (+1,150 HP @ D>=215!) BEFORE pushing through main17->main18 redPriests for sword2!
        sweep_safe_loot(&mut s, wd, ce, sc, 205, 265, p12_prot, true, true, 250);
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 8, 1, false, 205, 265, p12_prot, false, false, false, 2000);
        sweep_safe_loot(&mut s, wd, ce, sc, 205, 265, p12_prot, true, true, 250);
        if s.atk_critical < 30 && s.get_block(wd.f_main18, 1, 10) == 37 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main18, 1, 10, false, 224, 265, p12_prot, false, false, false, 2000);
        }
        // Now ac=30 (or retry sword2 after raising A->214, D->228 using GOLD ONLY — keep >= 4 RKs for main15/17/MOTA1/MOTA5!)
        sweep_safe_loot(&mut s, wd, ce, sc, 222, 270, p12_fod_prot, true, true, 300);
        sweep_fodder(&mut s, wd, ce, sc, 222, 270, p12_fod_prot, 250, true, false);
        sweep_safe_loot(&mut s, wd, ce, sc, 222, 270, p12_fod_prot, true, true, 350);
        let clv_p12 = s.lv;
        let krk_p12d = needed_rks_now(&s).max(4);
        let _ = tune_stats(&mut s, wd, ce, sc, 214, 222, 224, 265, clv_p12, 60, krk_p12d);
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        let _ = go_cell(&mut s, ce, sc, wd.f_main15, 10, 11, false, 222, 270, p12_prot, false, false, false, 2000);
        let _ = go_cell(&mut s, ce, sc, wd.f_main16, 10, 2, false, 222, 270, p12_prot, false, false, false, 2000);
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 8, 1, false, 222, 270, p12_prot, false, false, false, 2000);
        if s.atk_critical < 30 && s.get_block(wd.f_main18, 1, 10) == 37 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main18, 1, 10, false, 224, 270, p12_prot, false, false, false, 2000);
        }
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 6, 1, false, 222, 270, p12_prot, false, false, false, 2000);
        let _ = go_cell(&mut s, ce, sc, wd.f_main18, 1, 1, false, 222, 270, p12_prot, false, false, false, 2000);
        // Sweep main1..19 safe potions/loot & ensure s.hp > badPrincess dmg + 120 WHILE STILL ON main18/19 (NEVER shift B5F buys onto 3F ATK!)
        sweep_safe_loot(&mut s, wd, ce, sc, 224, 270, p12_prot, true, true, 300);
        let e_bp = wd.enemy_idx("badPrincess");
        for _ in 0..18 {
            let bpd = s.enemy_damage(wd, ce, e_bp);
            if bpd != UNBREAKABLE && (bpd as i64) + 120 < s.hp { break; }
            let ca = s.atk.max(214);
            let nd = s.def + 3;
            let clv_bp = s.lv;
            let krk_bp = needed_rks_now(&s).max(4);
            if !tune_stats(&mut s, wd, ce, sc, ca, 226, nd, 285, clv_bp, 0, krk_bp) { break; }
        }
        let _ = go_cell(&mut s, ce, sc, wd.f_main19, 5, 11, false, 226, 285, p12_prot, false, false, false, 2000);
        if !s.main20_event_done && ((s.visited >> wd.f_main20) & 1) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_main20, 6, 3, false, 226, 285, p12_prot, false, false, false, 2000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 2, MODE_AUTO, true);
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true);
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, true);
                // Immediately grab ALL 6 free redPotions (+900 HP!) + keys + blueGems on main20 rows 1..2 so MOTA5 badHero needs ZERO 7F +1 LV buys!
                for &(mx, my) in &[(2usize,1usize),(3,1),(4,1),(1,1),(1,2),(2,2),(3,2),(4,2),(8,1),(9,1),(10,1),(11,1),(11,2)] {
                    if s.get_block(wd.f_main20, mx, my) != 0 {
                        let im20 = safe_item_mask(&s, 228, 285);
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main20, mx, my, ClearOpts { step_protect_items: im20, max_enemy_dmg: 0, ..Default::default() });
                    }
                }
            }
        }
        if ((s.visited >> wd.f_main20) & 1) != 0 && s.get_block(wd.f_main20, 6, 7) == 29 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main20, 6, 7, false, 224, 275, p12_prot, false, false, false, 2000);
        }
        if verbose { eprintln!("    -> [POST_N1] s3f={} pickaxe={} ac={} dc={}", s.shop_3f_times, s.items[IT_PICKAXE], s.atk_critical, s.def_critical); }
        log_stage!("POST_N1");
    }

    if s.proof_lv < 2 {
        // Step 0.1: Grab main12(8,8) shield1 ONLY if !grab_shield2_late (keeping dc=25..30 through Stage F saves +55k..+91k HP FREE!!), give pickaxe to main2(6,2), visit base1->base2(6,6) fairy!
        if !g.grab_shield2_late && s.get_block(wd.f_main12, 8, 8) == 36 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 218, 360, early_healers, false, false, false, 5000);
        }
        if s.items[IT_PICKAXE] > 0 {
            if go_cell(&mut s, ce, sc, wd.f_main2, 6, 2, true, 218, 360, early_healers, false, false, false, 5000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main2, 6, 2, MODE_AUTO, true);
            }
        }
        // ZERO wasted 3F buys before B5F! Only buy up to s0_3f_def_target (225=ZERO 3F buys!) — saves up to $2,739 gold vs OPT!
        sweep_safe_loot(&mut s, wd, ce, sc, 218, 280, early_healers | bit(e_oc) | bit(e_zk), true, false, 400);
        if s.def < g.s0_3f_def_target && (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {
            let ca0 = s.atk;
            let clv0 = s.lv;
            let krk0s = needed_rks_now(&s).max(4);
            let _ = tune_stats(&mut s, wd, ce, sc, ca0, ca0, g.s0_3f_def_target, g.s0_3f_def_target + 3, clv0, 0, krk0s);
        }
        // Visit base1 -> base2(6,6) fairy (magicKey + npcb2times=1); save base1(10,3) & (8,9) potions (+550 HP!) for Step 0.4 after badHero!
        if s.npcb2times == 0 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main0, 2, 2, false, 218, 280, early_healers | bit(e_zk), false, false, false, 5000);
            let _ = go_cell(&mut s, ce, sc, wd.f_base1, 11, 11, false, 218, 280, early_healers | bit(e_zk), false, false, false, 5000);
            if go_cell(&mut s, ce, sc, wd.f_base2, 6, 6, true, 218, 280, early_healers | bit(e_zk), false, false, false, 5000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, true);
            }
        }
        // Step 0.2: Open main15(6,6) RD + kill main15(6,4) octopus -> cure weak via main9(10,8)->main10(10,4)->main10(10,8) -> MOTA1..5!
        if s.items[IT_PROOF_SAGE] == 0 {
            if s.get_block(wd.f_main15, 6, 4) != 0 {
                let _ = go_cell(&mut s, ce, sc, wd.f_main15, 6, 4, true, 218, 280, early_healers, true, false, false, 5000);
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main15, 6, 4, MODE_AUTO, true);
                if s.weak {
                    if s.get_block(wd.f_main10, 10, 4) == 59 {
                        let _ = go_cell(&mut s, ce, sc, wd.f_main9, 10, 8, false, 218, 280, early_healers, false, false, false, 5000);
                        if s.floor as usize == wd.f_main10 {
                            let _ = go_cell(&mut s, ce, sc, wd.f_main10, 10, 4, false, 218, 280, early_healers, false, false, false, 5000);
                            let _ = go_cell(&mut s, ce, sc, wd.f_main10, 10, 8, false, 218, 280, early_healers, false, false, false, 5000);
                        }
                    }
                    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, early_healers); }
                }
                if s.weak { log_stage!("FAIL_OC_WK"); return Err(21); }
            }
            let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_main15, 6, 1, false, 218, 280, early_healers, true, false, false, 5000);
            let _ = go_cell(&mut s, ce, sc, wd.f_main16, 1, 1, false, 218, 280, early_healers, true, false, false, 5000);
            // Open main17(3,1) RD -> warp 168 -> MOTA1!
            if go_cell(&mut s, ce, sc, wd.f_main17, 3, 1, true, 218, 280, early_healers, true, false, false, 5000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 3, 1, MODE_AUTO, true);
                if s.floor as usize == wd.f_main17 {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 3, 1, MODE_AUTO, true);
                }
            }
            // Climb MOTA1 -> MOTA2 -> MOTA3 -> MOTA4 -> MOTA5!
            for &(fl, ux, uy) in &[
                (wd.f_mota1, 6usize, 1usize),
                (wd.f_mota2, 6, 11),
                (wd.f_mota3, 6, 1),
                (wd.f_mota4, 6, 11),
            ] {
                let _ = go_cell(&mut s, ce, sc, fl, ux, uy, false, 218, 280, early_healers, true, false, false, 5000);
            }
            // Harvest MOTA1..4 SAFE potions/keys/blueGems FIRST (ZERO damage before badHero -> ZERO 7F+1LV waste!!), then kill badHero, THEN sweep MOTA1..4 fodder!
            sweep_safe_loot(&mut s, wd, ce, sc, 218, 290, early_healers | bit(e_zk), true, true, 50);
            let e_bh = wd.enemy_idx("badHero");
            // NEVER waste EXP on extra 7F +1 LV before B7F! Push 3F DEF up to 270 (never buy 3F ATK before B5F!)
            for _ in 0..36 {
                let bh_dmg = s.enemy_damage(wd, ce, e_bh);
                if bh_dmg != UNBREAKABLE && (bh_dmg as i64) + 360 < s.hp && s.def >= 270 { break; }
                let ca_bh = s.atk;
                let nd = s.def + 3;
                let clv_bh = s.lv;
                let krk_bh = if bh_dmg != UNBREAKABLE && (bh_dmg as i64) + 360 < s.hp { 99 } else { needed_rks_now(&s).max(1) };
                if !tune_stats_ex(&mut s, wd, ce, sc, ca_bh, ca_bh, nd, nd + 3, clv_bh, 0, krk_bh, false) { break; }
            }
            // Only if still unable to survive badHero even after 3F DEF, fall back to 7F +1 LV
            while s.lv < 8 && s.exp >= 70 && s.atk + 3 <= 230 {
                let bh_dmg = s.enemy_damage(wd, ce, e_bh);
                if bh_dmg != UNBREAKABLE && (bh_dmg as i64) + 360 < s.hp { break; }
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]) { break; }
            }
            let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
            let ca_m5 = s.atk.max(230);
            if go_cell(&mut s, ce, sc, wd.f_mota5, 1, 1, false, ca_m5, 300, early_healers, true, false, false, 5000) {
                if go_cell(&mut s, ce, sc, wd.f_mota5, 6, 10, true, ca_m5, 300, early_healers, false, false, false, 5000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, true);
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, true);
                }
            }
            // Only sweep ZERO-cost MOTA1..4 loot/fodder (<= 60 dmg!) so HP stays >= 400 for immediate base2..5 SHOP_B5F entry!
            for &mfl in &[wd.f_mota4, wd.f_mota3, wd.f_mota2, wd.f_mota1] {
                if ((s.visited >> mfl) & 1) == 0 { continue; }
                let (dx, dy) = wd.down_floor[mfl];
                if dx != 255 {
                    let _ = go_cell(&mut s, ce, sc, mfl, dx as usize, dy as usize, false, 218, 320, early_healers | bit(e_zk), false, false, false, 60);
                }
            }
            sweep_fodder(&mut s, wd, ce, sc, 218, 320, early_healers | bit(e_zk), 60, true, false);
            sweep_safe_loot(&mut s, wd, ce, sc, 218, 320, early_healers | bit(e_zk), true, false, 60);
        }
        // Step 0.3: Equip Sage Lv1 at main14(2,1) (AGI: 5 -> 10!) & unlock base2(1,1) -> base3!
        if !s.proof && s.items[IT_PROOF_SAGE] > 0 {
            if go_cell(&mut s, ce, sc, wd.f_main14, 2, 1, true, 230, 350, early_healers, false, false, false, 5000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, true);
                if !s.proof {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, true);
                }
            }
        }
        if !s.proof || s.proof_type != PROOF_SAGE {
            log_stage!("FAIL_S1");
            return Err(21);
        }
        if s.npcb2times < 2 {
            if go_cell(&mut s, ce, sc, wd.f_base2, 6, 6, true, 230, 350, early_healers, false, false, false, 5000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, true);
            }
        }
        log_stage!("SAGE_LV1");

        // Step 0.4: Visit SHOP_B5F at base5(10,8) ($50/6!) BEFORE buying ANY DEF above 275!
        // CRITICAL: NEVER raise A > 230 here (keeps ALL 10/10 zombieKnights healing +23,390 HP on hp3 prefixes!!)!
        let ca_b5 = s.atk.max(230);
        if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {
            if s.get_block(wd.f_base1, 8, 9) == 32 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base1, 8, 9, false, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 200);
            }
            if s.get_block(wd.f_base1, 10, 3) == 31 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base1, 10, 3, false, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 200);
            }
            sweep_safe_loot(&mut s, wd, ce, sc, ca_b5, 350, early_healers | bit(e_zk), true, true, 200);
            let _ = ensure_keys(&mut s, wd, ce, sc, 4, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_base2, 1, 1, false, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 1500);
            sweep_safe_loot(&mut s, wd, ce, sc, ca_b5, 350, early_healers | bit(e_zk), true, true, 250);
            let _ = go_cell(&mut s, ce, sc, wd.f_base3, 11, 11, false, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 1500);
            sweep_safe_loot(&mut s, wd, ce, sc, ca_b5, 350, early_healers | bit(e_zk), true, true, 250);
            let _ = go_cell(&mut s, ce, sc, wd.f_base4, 6, 1, false, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 1500);
            let _ = ensure_keys(&mut s, wd, ce, sc, 3, 0);
            if go_cell(&mut s, ce, sc, wd.f_base5, 10, 8, true, ca_b5, 350, early_healers | bit(e_zk), false, false, false, 1500) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base5, 10, 8, MODE_AUTO, true);
                if s.active_shop == SHOP_B5F as u8 { let _ = s.apply_shop_choice(SHOP_B5F as u8, -1); }
            }
            if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {
                // Low-HP fallback (e.g. hp3 prefix arriving at SAGE_LV1 with HP=186!):
                // NEVER raise A > 230! Instead raise D -> 334 (3F DEF) & heal +1,600 HP on base3(5,6) zombieKnight (A<=230, D>=334!), then enter SHOP_B5F!
                let (ca_fb, clv_fb, krk_fb) = (s.atk, s.lv, needed_rks_now(&s));
                let _ = tune_stats_ex(&mut s, wd, ce, sc, ca_fb, 230.max(ca_fb), 334, 340, clv_fb, 0, krk_fb, false);
                if s.atk <= 230 && s.def >= 333 && s.get_block(wd.f_base3, 5, 6) != 0 {
                    if go_cell(&mut s, ce, sc, wd.f_base3, 5, 6, true, 230, 350, early_healers, false, false, false, 1500) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base3, 5, 6, MODE_AUTO, true);
                    }
                }
                let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
                let ca_fb2 = 230.max(s.atk);
                sweep_safe_loot(&mut s, wd, ce, sc, ca_fb2, 360, early_healers | bit(e_zk), true, true, 400);
                let _ = go_cell(&mut s, ce, sc, wd.f_base3, 11, 11, false, ca_fb2, 360, early_healers | bit(e_zk), false, false, false, 2500);
                sweep_safe_loot(&mut s, wd, ce, sc, ca_fb2, 360, early_healers | bit(e_zk), true, true, 400);
                let _ = go_cell(&mut s, ce, sc, wd.f_base4, 6, 1, false, ca_fb2, 360, early_healers | bit(e_zk), false, false, false, 2500);
                if go_cell(&mut s, ce, sc, wd.f_base5, 10, 8, true, ca_fb2, 360, early_healers | bit(e_zk), false, false, false, 2500) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base5, 10, 8, MODE_AUTO, true);
                    if s.active_shop == SHOP_B5F as u8 { let _ = s.apply_shop_choice(SHOP_B5F as u8, -1); }
                }
            }
            if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {
                log_stage!("FAIL_B5F");
                return Err(23);
            }
        }
        // Step 0.5: Raise D -> 405+dc (430 @ dc=25, 435 @ dc=30!) AT B5F ($50/6!) immediately! At Sage Lv1, D > m.atk+dc gives MAXIMUM heal on ALL 3 L1 tiers:
        // zombieKnight (-2,339), blueKnight (-2,122), AND ghostSkeleton (-1,570 vs -1,298 @ D=429!) -> +9,792+ HP FREE!!
        // CRITICAL: NEVER raise A > 230 before ALL 9/10 base3..base6 zombieKnights are dead!
        let e_wk_s0 = wd.enemy_idx("whiteKing");
        let wk_prot_s0 = if g.defer_wk_s0 { bit(e_wk_s0) } else { 0 };
        let krk_s0 = needed_rks_now(&s).max(1);
        let gs_over_d = 406 + s.def_critical;
        let gs_over_dmax = if g.s0_pre_b6_lv == 0 { gs_over_d + 4 } else { gs_over_d + 8 };
        if s.atk <= 230 {
            // When defer_wk_s0: raise A -> 229..230 FIRST ($50) BEFORE spending all gold on DEF so blueKnights are breakable
            // even while capping loot blocker dmg at 250 (sparing all 8 optional whiteKings @ -278 -> -71/0 = +6.6k..+8.9k HP FREE!)
            let (ca_zk, clv_zk) = (if g.defer_wk_s0 { s.atk.max(229) } else { s.atk }, s.lv);
            let _ = tune_stats_ex(&mut s, wd, ce, sc, ca_zk, 230, gs_over_d, gs_over_dmax, clv_zk, 60, krk_s0, false);
            for pass_zk in 0..3 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
                sweep_fodder(&mut s, wd, ce, sc, 230, gs_over_dmax, early_healers | bit(e_zk) | wk_prot_s0, 1200, true, false);
                let zk_loot_dmg = if g.defer_wk_s0 && !(pass_zk == 2 && s.def < gs_over_d) { 250 } else { 1200 };
                sweep_safe_loot(&mut s, wd, ce, sc, 230, gs_over_dmax, early_healers | bit(e_zk), true, true, zk_loot_dmg);
                // Re-tune D >= gs_over_d AFTER looting & BEFORE zombieKnight sweep (fixes dc=30 sweeping 5x ZK at D=381<=383 -> +9,180 HP FREE!)
                if s.def < gs_over_d {
                    let (ca_r, clv_r) = (s.atk, s.lv);
                    let _ = tune_stats_ex(&mut s, wd, ce, sc, ca_r, 230, gs_over_d, gs_over_dmax, clv_r, 60, krk_s0, false);
                }
                if s.def >= 354 + s.def_critical || pass_zk == 2 {
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_zk, 230, gs_over_dmax, early_healers, true, true, true, 2500, false, |_, _, _| false);
                }
                if pass_zk == 1 {
                    // Enter base5 left via base4(3,2) (skips banned $20 base5(4,7) YD!) & base5(11,1) -> base6(11,6) at A<=230!
                    if s.atk < 229 {
                        // Need A>=229 (<=230!) to break base4(5,6) blueKnight & reach base4(3,2) + base5(11,1)
                        let clv_bk0 = s.lv;
                        let _ = tune_stats_ex(&mut s, wd, ce, sc, 229, 230, gs_over_d, gs_over_dmax + 2, clv_bk0, 60, krk_s0, false);
                    }
                    let _ = go_cell(&mut s, ce, sc, wd.f_base4, 3, 2, false, 230, gs_over_dmax + 2, early_healers & !bit(e_bk), false, false, false, 3000);
                    let _ = go_cell(&mut s, ce, sc, wd.f_base5, 11, 1, false, 230, gs_over_dmax + 2, early_healers & !bit(e_bk), false, false, false, 5000);
                }
            }
        }
        // Step 0.6: Sweep ALL base1..base6 blueKnights (8x @ D>=430: -2,122 each!) while STILL capping A <= 230 so zero zombieKnights are harmed!
        let (ca_bk1, clv_bk1) = (s.atk.max(229), s.lv);
        let bk_amax_s06 = 230.max(s.atk);
        let _ = tune_stats_ex(&mut s, wd, ce, sc, ca_bk1, bk_amax_s06, gs_over_d, gs_over_dmax + 2, clv_bk1, 60, krk_s0, false);
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        let ca_s06 = s.atk;
        let k_bk1 = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, ca_s06, gs_over_dmax + 2, early_healers & !bit(e_bk), true, true, true, 3000, false, |_, _, _| false);
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_zk, ca_s06, gs_over_dmax + 2, early_healers, true, true, true, 3000, false, |_, _, _| false);
        sweep_fodder(&mut s, wd, ce, sc, ca_s06, gs_over_dmax + 2, early_healers | wk_prot_s0, 1800, true, false);
        sweep_safe_loot(&mut s, wd, ce, sc, ca_s06, gs_over_dmax + 2, early_healers, true, true, if g.defer_wk_s0 { 250 } else { 1800 });
        let _ = go_cell(&mut s, ce, sc, wd.f_base5, 11, 1, false, ca_s06, gs_over_dmax + 2, early_healers & !bit(e_bk), false, false, false, 5000);
        let k_bk2 = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, ca_s06, gs_over_dmax + 2, early_healers & !bit(e_bk), true, true, true, 3000, false, |_, _, _| false);
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_zk, ca_s06, gs_over_dmax + 2, early_healers, true, true, true, 3000, false, |_, _, _| false);
        sweep_fodder(&mut s, wd, ce, sc, ca_s06, gs_over_dmax + 2, early_healers | wk_prot_s0, 1800, true, false);
        sweep_safe_loot(&mut s, wd, ce, sc, ca_s06, gs_over_dmax + 2, early_healers, true, true, if g.defer_wk_s0 { 250 } else { 1800 });
        if verbose { eprintln!("    -> [S0] L1 blueKnight swept @ A={}, D={}: {} + {} (HP={})", s.atk, s.def, k_bk1, k_bk2, s.hp); }

        // Step 0.7: Open main11(3,4) RD (+13 EXP & greenKey!), sweep ALL main/MOTA/base1..6 non-healer fodder,
        // leaving 2 redGems available so s.atk aligns cleanly!
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        if s.get_block(wd.f_main11, 1, 7) == 24 && s.items[IT_RED_KEY] >= 1 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 7, false, 274, 445, early_healers, true, false, false, 2500);
        }
        let cur_a_pre = s.atk;
        sweep_fodder(&mut s, wd, ce, sc, cur_a_pre, 460, early_healers | wk_prot_s0, 2500, true, true);
        sweep_safe_loot(&mut s, wd, ce, sc, cur_a_pre, 460, early_healers, true, true, if g.defer_wk_s0 { 250 } else { 2500 });
        // Ensure pre-b6 LV is reached while leaving headroom (s.atk + 3*(rem) <= 280)!
        while s.lv < g.s0_pre_b6_lv && s.exp >= 70 && s.atk + 3 <= 280 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]) { break; }
        }
        // Align s.atk mod 3 to 280 (= 1 mod 3) using FREE redGems (+2 each!) before buying 3F/B5F +3/+6 -> ZERO 7F +1 ATK EXP waste!
        let b6_amax = if g.s0_pre_b6_lv >= 11 { 280 } else { 282 };
        if g.s0_pre_b6_lv >= 11 && s.atk < 280 {
            for _ in 0..2 {
                if (280 - s.atk) % 3 == 0 { break; }
                let next_rg = s.atk + 2;
                if next_rg <= 280 {
                    // Pick up exactly 1 reachable redGem (+2 ATK)
                    let mut tbits = [0u64; 151];
                    let mut any = false;
                    for f in 0..NUM_FLOORS {
                        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                        for ci in 0..FLOOR_CELLS {
                            let c = f * FLOOR_CELLS + ci;
                            if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); any = true; }
                        }
                    }
                    if !any { break; }
                    let o_rg = ClearOpts { protected_mask: early_healers, step_protect_items: safe_item_mask(&s, next_rg, 456), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 2500, hard_protect: true, ..Default::default() };
                    let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) else { break; };
                    let (hf, hx, hy) = unpack_cell(hit);
                    if !clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg) { break; }
                }
            }
        }
        // Step 0.7a: keep clean (base6 requires A>=281 for blueGuard before base7!)

        // Step 0.7: NEVER burn 7F +1 LV before B7F unless s0_pre_b6_lv >= 11!
        // When s0_pre_b6_lv == 0: hold A <= 255 (LV=4) or 258 (LV=5) — breaks ghostSkeleton (282-30=252) while leaving exact +55 headroom
        // for 5x B7F +3 LV (+50) + base8(3,5) Lvupfly (+5) -> Sage Lv2 @ LV=20, A=310 -> ALL 14/20 blueGuards @ L2 (-2,982) with ZERO 7F waste!!
        let hold_bg_l2 = g.s0_pre_b6_lv == 0 || g.s0_pre_b6_lv >= 11;
        let pre_b6_a_min = if g.s0_pre_b6_lv == 0 { if s.lv <= 4 { 253 } else { 256 } } else { 280 };
        let pre_b6_a_max = if g.s0_pre_b6_lv == 0 { if s.lv <= 4 { 255 } else { 258 } } else { b6_amax };
        let clv_07 = if g.s0_pre_b6_lv >= 11 { g.s0_pre_b6_lv } else { s.lv };
        let _ = tune_stats_ex(&mut s, wd, ce, sc, pre_b6_a_min, pre_b6_a_max, 425, 460, clv_07, 0, krk_s0, false);
        // Before EVER unprotecting whiteKings (141 dmg @ A=278 vs 71/0 dmg @ A=475..485 = +7.8k..+12.3k HP FREE!),
        // try picking up 1-2 FREE redGems (+2 ATK each -> 278->280!) & non-whiteKing loot!
        if g.defer_wk_s0 && s.atk < pre_b6_a_min {
            for _ in 0..2 {
                if s.atk >= pre_b6_a_min || s.atk + 2 > pre_b6_a_max { break; }
                let mut tbits = [0u64; 151];
                let mut any = false;
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); any = true; }
                    }
                }
                if !any { break; }
                let o_rg = ClearOpts { protected_mask: early_healers | wk_prot_s0, step_protect_items: safe_item_mask(&s, s.atk + 2, 460), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 120, hard_protect: true, ..Default::default() };
                let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) else { break; };
                let (hf, hx, hy) = unpack_cell(hit);
                if !clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg) { break; }
            }
            if s.atk < pre_b6_a_min {
                let ca_wk0 = s.atk;
                sweep_fodder(&mut s, wd, ce, sc, ca_wk0, 460, early_healers | wk_prot_s0, 120, true, true);
                sweep_safe_loot(&mut s, wd, ce, sc, ca_wk0, 460, early_healers | wk_prot_s0, true, true, 120);
                let clv_07a = if g.s0_pre_b6_lv >= 11 { g.s0_pre_b6_lv } else { s.lv };
                let _ = tune_stats_ex(&mut s, wd, ce, sc, pre_b6_a_min, pre_b6_a_max.max(pre_b6_a_min + 2), 425, 460, clv_07a, 0, krk_s0, false);
            }
        }
        if s.atk < pre_b6_a_min {
            // Unprotect whiteKings & sweep base1..5 gold BEFORE ever burning 7F +1 ATK (fixes dc=30 burning 160 EXP at 7F!)
            let ca_wkfb = s.atk;
            sweep_fodder(&mut s, wd, ce, sc, ca_wkfb, 460, early_healers, 2500, true, true);
            sweep_safe_loot(&mut s, wd, ce, sc, ca_wkfb, 460, early_healers, true, true, 2500);
            let clv_07b = if g.s0_pre_b6_lv >= 11 { g.s0_pre_b6_lv } else { s.lv };
            let _ = tune_stats_ex(&mut s, wd, ce, sc, pre_b6_a_min, pre_b6_a_max.max(pre_b6_a_min + 2), 425, 460, clv_07b, 0, krk_s0, false);
        }
        if s.atk < pre_b6_a_min && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            while s.atk < pre_b6_a_min && s.exp >= 20 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]) { break; }
            }
        }
        if verbose { eprintln!("    -> [S0] pre-base6: LV={} A={} D={} E={}", s.lv, s.atk, s.def, s.exp); }
        let _ = ensure_keys(&mut s, wd, ce, sc, 7, 3);
        let gs_acap = if g.s0_pre_b6_lv == 0 { pre_b6_a_max } else if g.s0_pre_b6_lv >= 11 { 280 } else { 282 };
        {
            let o = ClearOpts {
                protected_mask: early_healers & !bit(e_bk) & !bit(e_gs) & !bit(e_zk),
                step_protect_items: safe_item_mask(&s, gs_acap, 470),
                allow_red: false, allow_blue: true, allow_yellow: true, allow_keydoor: false,
                allow_lava: true, allow_green: false, max_enemy_dmg: 8000, adjacent_goal: false, hard_protect: false,
            };
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base6, 1, 1, o);
            let o2 = ClearOpts { adjacent_goal: true, ..o };
            if (s.shops_visited & (1u8 << SHOP_B7F)) == 0 && clear_path_to(&mut s, wd, ce, sc, wd.f_base7, 3, 4, o2) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 3, 4, MODE_AUTO, true);
                if s.active_shop == SHOP_B7F as u8 { let _ = s.apply_shop_choice(SHOP_B7F as u8, -1); }
            }
            if s.get_block(wd.f_base7, 4, 8) != 0 && clear_path_to(&mut s, wd, ce, sc, wd.f_base7, 4, 8, o2) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 4, 8, MODE_AUTO, true);
            }
        }
        let _ = ensure_keys(&mut s, wd, ce, sc, 6, 3);
        // Descend base7 -> base8 -> base9:
        // When s0_pre_b6_lv == 0 (A=252..255!):
        //   1. Sweep ALL base6/7/8 blueKnights (A<=258!) & ghostSkeletons (A<=258!) FIRST (+34k..+51k HP!)
        //   2. Buy 3x B7F +3 LV (LV: 4->13, A: 254->284!) so A>=280 breaks base8 blueGuards while keeping A<=310 after 2 more B7F + base8 Lvupfly!
        //   3. Descend base8 -> base9 & sweep ALL base9 ghostSkeletons @ A<=282 (if A<=282)!
        //   4. Buy 2x B7F +3 LV + base8(3,5) Lvupfly -> LV=20, A=309<=310 -> Sage Lv2 -> ALL 20/20 L2 blueGuards (-2,982 each!!)!
        if g.s0_pre_b6_lv == 0 {
            for &fl in &[wd.f_base7, wd.f_base8] {
                let (dx, dy) = wd.down_floor[fl];
                if dx != 255 {
                    let o = ClearOpts { protected_mask: early_healers & !bit(e_gs) & !bit(e_bk), step_protect_items: safe_item_mask(&s, 258, 470), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 8000, adjacent_goal: false, hard_protect: false, ..Default::default() };
                    let _ = clear_path_to(&mut s, wd, ce, sc, fl, dx as usize, dy as usize, o);
                }
            }
            if s.atk <= 258 {
                let k_bk_b78 = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, 258, 470, (early_healers | bit(e_bw)) & !bit(e_bk) & !bit(e_gs), true, true, true, 8000, false, |_, _, _| false);
                let k_gs_b68 = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, 258, 470, (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), true, true, true, 8000, false, |_, _, _| false);
                if verbose { eprintln!("    -> [S0] L1 base6..8 @ A={}: BK={} GS={} (HP={} E={} b7f={})", s.atk, k_bk_b78, k_gs_b68, s.hp, s.exp, (s.shops_visited >> SHOP_B7F) & 1); }
            }
            // Buy B7F +3 LV FIRST (NEVER buy gold ATK above 255 before LV=20! Preserves A <= 310 at Sage Lv2 -> ALL 10..14 L2 blueGuards @ +2,982!!)
            while s.lv + 3 <= 20 && s.exp >= 190 && s.atk + 10 <= 305 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            for &fl in &[wd.f_base7, wd.f_base8] {
                let (dx, dy) = wd.down_floor[fl];
                if dx != 255 {
                    let o = ClearOpts { protected_mask: (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), step_protect_items: safe_item_mask(&s, 298.max(s.atk), 540), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 8000, adjacent_goal: false, hard_protect: false, ..Default::default() };
                    let _ = clear_path_to(&mut s, wd, ce, sc, fl, dx as usize, dy as usize, o);
                }
            }
            if s.atk <= 282 {
                let k_gs_b9 = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, 282, 520, (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), true, true, true, 8000, false, |_, _, _| false);
                if verbose { eprintln!("    -> [S0] L1 base9 GS @ A={}: {} (HP={} E={})", s.atk, k_gs_b9, s.hp, s.exp); }
            }
        } else {
            for &fl in &[wd.f_base7, wd.f_base8] {
                let (dx, dy) = wd.down_floor[fl];
                if dx != 255 {
                    let o = ClearOpts { protected_mask: (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk) & !bit(e_bg), step_protect_items: safe_item_mask(&s, gs_acap, 470), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 8000, adjacent_goal: false, hard_protect: false, ..Default::default() };
                    let _ = clear_path_to(&mut s, wd, ce, sc, fl, dx as usize, dy as usize, o);
                }
            }
            if s.atk <= 282 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 4, 1);
                let k_gs_l1 = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, gs_acap, 470, (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), true, true, true, 8000, false, |_, _, _| false);
                let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_zk, gs_acap, 470, early_healers | bit(e_bw), true, true, true, 8000, false, |_, _, _| false);
                if verbose { eprintln!("    -> [S0] L1 ghostSkeleton swept @ A={}, D={}, AGI={}, vis_b9={}: {} (HP={})", s.atk, s.def, s.agi, (s.visited >> wd.f_base9) & 1, k_gs_l1, s.hp); }
            }
        }
        // Now level LV -> 20:
        // - If hold_bg_l2 (s0_pre_b6_lv==0 or >=11): hold A <= 310 for ALL 14/20 L2 blueGuards (-2,982 each!)
        // - If s0_pre_b6_lv == 3: raise A -> 310 (cuts greenKing 16,945 -> 1,081!), sweep ALL 10/10 zero-BW L1 blueGuards, then grab sword3/Lvupflies/B7F!
        let lv20_acap = if hold_bg_l2 { 310 } else { 420 };
        if !hold_bg_l2 {
            // Raise A -> 309..310 BEFORE L1 blueGuard sweep so base6/7/8 greenKings drop 16,945 -> 1,081 & ALL 10/10 zero-BW BGs (base1/6/7/8/main11) heal -2,246!
            if s.atk < 309 {
                let (cd_bg, lv_bg, krk_bg) = (s.def, s.lv, needed_rks_now(&s));
                let _ = tune_stats(&mut s, wd, ce, sc, 309, 310, cd_bg, 500, lv_bg, 0, krk_bg);
            }
            if s.atk == 308 {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); }
                    }
                }
                let o_rg = ClearOpts { protected_mask: early_healers | bit(e_bw), step_protect_items: safe_item_mask(&s, 310, 500), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 1500, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg);
                }
            }
            // Open main11(3,4) redDoor BEFORE sword3 so main11(1,10) blueGuard is swept at A<=310 (-2,246 vs -21 = +8,900 HP FREE!)
            if s.get_block(wd.f_main11, 1, 10) != 0 && s.items[IT_RED_KEY] >= 1 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
                let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 10, false, 310, 500, early_healers & !bit(e_bg), true, false, false, 8000);
            }
            // Sweep ALL reachable blueGuards (incl. main11(1,10), main17(4,11)+(5,11) [+7,236 HP net!], base1..8) @ L1 A<=310 (-2,246 each!) BEFORE raising A past 310!
            let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
            if s.get_block(wd.f_base1, 8, 5) == 18 && s.items[IT_BLUE_KEY] >= 1 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base1, 8, 5, false, 310, 500, (early_healers | bit(e_bw)) & !bit(e_bg), false, false, false, 8000);
            }
            // Open main17(2,9) BW (2,683 dmg @ A=310) -> sweeps main17(4,11)+(5,11) 2x BG (+4,492 -> +1,809 raw = +7,236 HP net!)
            if s.atk >= 309 && s.get_block(wd.f_main17, 4, 11) != 0 && s.get_block(wd.f_main17, 5, 11) != 0 {
                if go_cell(&mut s, ce, sc, wd.f_main17, 4, 11, true, 310, 500, early_healers & !bit(e_bg), false, false, false, 4000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 4, 11, MODE_AUTO, true);
                }
                if go_cell(&mut s, ce, sc, wd.f_main17, 5, 11, true, 310, 500, early_healers & !bit(e_bg), false, false, false, 4000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 5, 11, MODE_AUTO, true);
                }
            }
            let k_bg_l1 = sweep_enemy_type(&mut s, wd, ce, sc, e_bg, 310, 500, (early_healers | bit(e_bw)) & !bit(e_bg) & !bit(e_gs) & !bit(e_bk), true, true, true, 8000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [S0] L1 blueGuard swept @ A={}, D={}: {} (HP={})", s.atk, s.def, k_bg_l1, s.hp); }
            // Now grab base7(1,8) sword3 (+30 ATK, ac=60!), base8(3,5) Lvupfly, MOTA6(6,2..3) GG+Lvupfly, main11(1,4) Lvupfly!
            if s.atk_critical < 60 && s.get_block(wd.f_base7, 1, 8) == 39 {
                let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
                let _ = go_cell(&mut s, ce, sc, wd.f_base7, 1, 8, false, 440, 540, all_healers | bit(e_bw), false, true, false, 8000);
            }
            if s.get_block(wd.f_base8, 3, 5) == 320 {
                let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
                let _ = go_cell(&mut s, ce, sc, wd.f_base8, 3, 5, false, 440, 540, all_healers | bit(e_bw), false, true, false, 8000);
            }
            if s.get_block(wd.f_main11, 1, 4) == 320 || s.get_block(wd.f_main11, 1, 7) == 24 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 2, 2);
                let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 4, false, 440, 540, all_healers | bit(e_bw), true, false, false, 8000);
                let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 7, false, 440, 540, all_healers | bit(e_bw), true, false, false, 8000);
            }
            // Grab MOTA6 GG + Lvupfly ONLY AFTER raising A >= 440 (avoids base9(7,4) BW @ A=323 = 1,828 dmg!!)!
            // When yk_all_at_lv3==true, keep A <= 435 at LV=20..21 so LV=35 lands at A <= 501 (435 + 5*10 + 2*5 = 495 <= 501!)!
            let s0_a_lo = if g.yk_all_at_lv3 { 434 } else { 438 };
            let s0_a_hi = (if g.yk_all_at_lv3 { 437 } else { 445 }).max(s.atk);
            let (ca_l20, cd_l20, krk_l20) = (s.atk.max(s0_a_lo), s.def.max(480), needed_rks_now(&s));
            let _ = tune_stats(&mut s, wd, ce, sc, ca_l20, s0_a_hi, cd_l20, 560, 20, 60, krk_l20);
            let m6_a_hi = if g.yk_all_at_lv3 { 445.max(s.atk + 5) } else { 450 };
            grab_mota6_gg_lv(&mut s, ce, sc, m6_a_hi, 560, all_healers, true);
        }
        for pass0 in 0..14 {
            if pass0 == 0 || pass0 == 4 { let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2); }
            let ac0 = if !hold_bg_l2 { 475 } else if pass0 < 10 { lv20_acap } else { 420 };
            let dc0 = if !hold_bg_l2 { 580 } else if pass0 < 10 { 540 } else { 580 };
            // FIRST buy B7F / 7F levels BEFORE sweeping loot so redGems NEVER steal A headroom under 310!
            while s.lv + 3 <= 20 && s.exp >= 190 && s.atk + 10 <= ac0 && s.def + 10 <= dc0 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            while s.lv < 20 && ((20 - s.lv) % 3 != 0 || (s.shops_visited & (1u8 << SHOP_B7F)) == 0) && s.exp >= 70 && s.atk + 3 <= ac0 && s.def + 3 <= dc0 {
                // When s0_pre_b6_lv < 11, prefer B7F +3 LV OVER 7F +1 LV (ZERO 7F waste!!)!
                if g.s0_pre_b6_lv < 11 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 && s.exp >= 190 && s.atk + 10 <= ac0 && s.def + 10 <= dc0 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                    continue;
                }
                if g.s0_pre_b6_lv < 11 && pass0 < 10 { break; }
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]) { break; }
            }
            if g.s0_pre_b6_lv < 11 && s.lv < 20 && s.exp >= 190 && s.atk + 10 <= ac0 && s.def + 10 <= dc0 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                let _ = shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]);
            }
            if s.lv >= 20 { break; }
            let lv_rem0 = (20 - s.lv).max(0);
            let lv_atk_res = (lv_rem0 / 3) * 10 + (lv_rem0 % 3) * 3;
            let loot_ac0 = if !hold_bg_l2 { ac0 } else { (ac0 - lv_atk_res).min(s.atk) };
            let p0_fod_dmg = if !hold_bg_l2 || pass0 >= 10 { 2500 } else { 600 };
            let p0_prot = if !hold_bg_l2 || pass0 >= 10 { all_healers } else { early_healers | bit(e_bw) };
            // On dc=30 prefixes (where base9 isn't visited yet and LV=18..19 E<190), descend base7->base8->base9 (unprotecting BG/GS/BK!) & grab MOTA6 Lvupfly (+1 LV -> 20!)
            if !hold_bg_l2 && pass0 >= 1 && s.lv < 20 && s.exp < 190 && ((s.visited >> wd.f_base9) & 1) == 0 {
                let d_b9_prot = p0_prot & !bit(e_bg) & !bit(e_gs) & !bit(e_bk);
                for &fl in &[wd.f_base7, wd.f_base8] {
                    let (dx, dy) = wd.down_floor[fl];
                    if dx != 255 {
                        let _ = go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, loot_ac0, dc0, d_b9_prot, false, false, false, 6000);
                    }
                }
                if ((s.visited >> wd.f_base9) & 1) != 0 {
                    grab_mota6_gg_lv(&mut s, ce, sc, ac0, dc0, all_healers, true);
                }
            }
            sweep_fodder(&mut s, wd, ce, sc, loot_ac0, dc0, p0_prot, p0_fod_dmg, true, true);
            sweep_safe_loot(&mut s, wd, ce, sc, loot_ac0, dc0, p0_prot, true, true, p0_fod_dmg);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, loot_ac0, dc0, p0_prot & !bit(e_bk), true, true, true, p0_fod_dmg, false, |_, _, _| false);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, loot_ac0, dc0, p0_prot & !bit(e_gs) & !bit(e_bk), true, true, true, p0_fod_dmg, false, |_, _, _| false);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_zk, loot_ac0, dc0, p0_prot, true, true, true, p0_fod_dmg, false, |_, _, _| false);
            while s.lv < 20 && s.exp >= 190 && s.atk + 10 <= ac0 && s.def + 10 <= dc0 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            if s.lv >= 20 { break; }
            // Use base8(3,5) Lvupfly BEFORE wasting blueGuards at L1 (only if a_after_lvup <= ac0)!
            let lv_rem_after = (20 - s.lv - 1).max(0);
            let a_after_lvup = s.atk + 5 + (lv_rem_after / 3) * 10 + (lv_rem_after % 3) * 3;
            if pass0 >= 1 && s.lv < 20 && ((20 - s.lv) % 3 != 0 || s.exp < 190) && s.get_block(wd.f_base8, 3, 5) == 320 && a_after_lvup <= ac0 && s.def + 5 <= dc0 {
                let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
                let _ = go_cell(&mut s, ce, sc, wd.f_base8, 3, 5, false, ac0, dc0, (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), false, true, false, 6000);
                continue;
            }
            if pass0 >= 2 && s.lv < 20 && s.exp < 190 {
                // Kill 1 blueGuard at a time (@ L1 = +2,246!)
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        let b = s.get_block_cell(c) as usize;
                        if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_bg {
                            tbits[c >> 6] |= 1u64 << (c & 63);
                        }
                    }
                }
                let obg = ClearOpts { protected_mask: p0_prot & !bit(e_bg), step_protect_items: safe_item_mask(&s, (ac0 - lv_atk_res).max(s.atk), dc0), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: p0_fod_dmg, adjacent_goal: true, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, obg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, obg) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                    }
                }
            }
            if verbose { eprintln!("      [pass0={}] LV={} A={} D={} E={} HP={} ac0={} loot_ac0={}", pass0, s.lv, s.atk, s.def, s.exp, s.hp, ac0, loot_ac0); }
        }
        // Upgrade Sage Lv2 at base7(11,9)!
        if s.lv >= 20 && s.proof_lv < 2 {
            let (cd_s2, krk) = (s.def.max(460), needed_rks_now(&s));
            let want_gs_l2 = g.gs_at_lv2 && hold_bg_l2 && s.atk <= 282;
            let save_for_m6 = hold_bg_l2 && !want_gs_l2 && s.get_block(wd.f_mota6, 6, 2) == 29 && s.atk <= 308;
            let s2_amin = if want_gs_l2 { s.atk } else if save_for_m6 { 308.max(s.atk) } else { 309.max(s.atk) };
            let s2_amax = if want_gs_l2 { 282 } else if !hold_bg_l2 { s.atk.max(460) } else if save_for_m6 { 308 } else { s.atk.max(310) };
            let _ = tune_stats(&mut s, wd, ce, sc, s2_amin, s2_amax, cd_s2, 580, 20, 0, krk);
            // If still < s2_amin, pick up 1 free redGem (+2 -> exact target!)
            if !want_gs_l2 && s.atk < s2_amin && s.atk + 2 <= s2_amax {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); }
                    }
                }
                let o_rg = ClearOpts { protected_mask: early_healers | bit(e_bw), step_protect_items: safe_item_mask(&s, s2_amax, 580), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 1500, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg);
                }
            }
            if !want_gs_l2 && s.atk < s2_amin && s.exp >= 20 {
                while s.atk < s2_amin && s.exp >= 20 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]) { break; }
                }
            }
            let s2_amax2 = if want_gs_l2 { 282 } else if !hold_bg_l2 { s.atk.max(460) } else if save_for_m6 { s.atk.max(308) } else { s.atk.max(310) };
            let s2_prot = if want_gs_l2 { all_healers | bit(e_bw) } else if hold_bg_l2 { (all_healers | bit(e_bw)) & !bit(e_bg) } else { all_healers };
            let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
            let o = ClearOpts { protected_mask: s2_prot, step_protect_items: safe_item_mask(&s, s2_amax2, 580), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 20_000, adjacent_goal: true, hard_protect: false, ..Default::default() };
            if clear_path_to(&mut s, wd, ce, sc, wd.f_base7, 11, 9, o) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 11, 9, MODE_AUTO, true);
            }
        }
        if s.proof_lv < 2 {
            log_stage!("FAIL_S2");
            return Err(22);
        }
        log_stage!("SAGE_LV2");

        // If gs_at_lv2 && A <= 282: sweep ALL reachable base1..8 ghostSkeletons at L2 D<=424 (-3,722 each!) BEFORE bumping A -> 310!
        if g.gs_at_lv2 && s.atk <= 282 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
            let k_gs_l2 = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, 282, 520, (early_healers | bit(e_bw)) & !bit(e_gs) & !bit(e_bk), true, true, true, 6000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [S0] L2 ghostSkeleton swept @ A={}, D={}: {} (HP={})", s.atk, s.def, k_gs_l2, s.hp); }
            let (cd_g2, lv_g2, krk_g2) = (s.def, s.lv, needed_rks_now(&s));
            let _ = tune_stats(&mut s, wd, ce, sc, 309, 310, cd_g2, 560, lv_g2, 0, krk_g2);
        }

        // Descend base7 -> base8 -> base9 -> base10 -> base11 (allowing BG/GS/BK!),
        // then sweep ALL reachable blueGuards (up to 18/20 with bypass_b9_yk!) @ L2 A<=310, D<=470+dc (+65k..+122k HP FREE over L1!!)!
        // CRITICAL: If s.atk > 308, DO NOT enter MOTA6 yet (base9(4,1) redGem +2A would push A>310!) — grab MOTA6 RIGHT AFTER blueGuards!
        if hold_bg_l2 && s.atk <= 310 {
            let bg_l2_dmax = 470 + s.def_critical;
            // First descend base7 -> base8 -> base9 (ONLY 1x GK 1,076 dmg!) and sweep ALL zero-BW BGs (main11, main17, base1, 6, 7, 8 = 12x @ -2,982!)
            for &fl in &[wd.f_base7, wd.f_base8] {
                let (dx, dy) = wd.down_floor[fl];
                if dx != 255 {
                    let _ = go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, 310, bg_l2_dmax, (all_healers | bit(e_bw)) & !bit(e_bg) & !bit(e_gs) & !bit(e_bk), false, false, false, 8000);
                }
            }
            if s.atk + 2 <= 310 {
                grab_mota6_gg_lv(&mut s, ce, sc, 310, bg_l2_dmax, (all_healers | bit(e_bw)) & !bit(e_bg) & !bit(e_gs) & !bit(e_bk), false);
            }
            if !g.bg_at_lv3 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
                // Open main11(3,4) RD & base1(8,5) BD first so ALL zero-BW blueGuards (base1,6,7,8,9,main11) heal full L2 (-3,253 @ G=11!)
                if s.get_block(wd.f_main11, 1, 10) != 0 && s.items[IT_RED_KEY] >= 1 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 10, false, 310, bg_l2_dmax, (all_healers | bit(e_bw)) & !bit(e_bg), true, false, false, 4000);
                }
                if s.get_block(wd.f_base1, 8, 5) == 18 && s.items[IT_BLUE_KEY] >= 1 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base1, 8, 5, false, 310, bg_l2_dmax, (all_healers | bit(e_bw)) & !bit(e_bg), false, false, false, 4000);
                }
                let bg_prot_nobw = (all_healers | bit(e_bw)) & !bit(e_bg) & !bit(e_gs) & !bit(e_bk);
                let k_bg0 = sweep_enemy_type(&mut s, wd, ce, sc, e_bg, 310, bg_l2_dmax, bg_prot_nobw, true, true, true, 2500, false, |_, _, _| false);
                // Explicitly sweep main17(4,11)+(5,11) 2x BG behind 1x BW (6,506 heal vs 4,847 BW = +1,659 raw = +6,636 HP net!), NEVER waste BW on 1x BG!
                let mut k_bg1 = 0usize;
                if s.atk >= 309 && s.get_block(wd.f_main17, 4, 11) != 0 && s.get_block(wd.f_main17, 5, 11) != 0 {
                    for &(mx, my) in &[(4usize, 11usize), (5, 11)] {
                        if go_cell(&mut s, ce, sc, wd.f_main17, mx, my, true, 310, bg_l2_dmax, all_healers & !bit(e_bg), false, false, false, 6000) {
                            if goto_and_act(&mut s, wd, ce, sc, wd.f_main17, mx, my, MODE_AUTO, true) { k_bg1 += 1; }
                        }
                    }
                }
                // If bypass_b9_yk == true: open base9(9,2)+(8,1) walldoors RIGHT NOW at A=310 -> descend base9->base10->base11 -> sweep base9(9,3) + base10(1,5..6) + base11(5/7,6) (+16,265 heal vs 1x b10 BW!) & spare base9(7,2) YK to WEAK #1 (+37.1k!)!
                if g.bypass_b9_yk && s.items[IT_KEYDOOR] >= 2 && ((s.visited >> wd.f_base9) & 1) != 0 && ((s.visited >> wd.f_base10) & 1) == 0 {
                    let bg_prot_b9 = all_healers & !bit(e_bg) & !bit(e_gs) & !bit(e_bk);
                    let _ = go_cell(&mut s, ce, sc, wd.f_base9, 7, 1, false, 310, bg_l2_dmax, bg_prot_b9, false, true, false, 8000);
                    if ((s.visited >> wd.f_base10) & 1) != 0 {
                        let _ = go_cell(&mut s, ce, sc, wd.f_base10, 5, 1, false, 310, bg_l2_dmax, bg_prot_b9, false, false, false, 8000);
                    }
                    k_bg1 += sweep_enemy_type(&mut s, wd, ce, sc, e_bg, 310, bg_l2_dmax, bg_prot_nobw, true, true, true, 2500, false, |_, _, _| false);
                }
                if verbose { eprintln!("    -> [S0] blueGuard swept @ L2 A={}, D={}, AGI={}: {}+{} (HP={} vis_b10={} vis_b11={})", s.atk, s.def, s.agi, k_bg0, k_bg1, s.hp, (s.visited >> wd.f_base10)&1, (s.visited >> wd.f_base11)&1); }
            }
        }
        let a_m6 = s.atk.max(312);
        grab_mota6_gg_lv(&mut s, ce, sc, a_m6, 520, (early_healers | bit(e_bw)) & !bit(e_bg) & !bit(e_gs) & !bit(e_bk), false);
        // Grab sword3 (+30 ATK, ac=60) at base7(1,8), main11(1,4..7), base1(1,11) bigKey ($600!), base8(3,5) Lvupfly, MOTA6(6,3) Lvupfly!
        if s.atk_critical < 60 && s.get_block(wd.f_base7, 1, 8) == 39 {
            let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_base7, 1, 8, false, 480, 580, all_healers, false, true, false, 8000);
        }
        // Grab main11(1,7) greenKey + (1,4) Lvupfly as soon as RK >= 1 (or right after base9(11,5) RK!)
        if s.get_block(wd.f_main11, 1, 7) == 24 && s.items[IT_RED_KEY] == 0 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base9, 11, 5, false, 480, 580, all_healers, false, false, false, 8000);
        }
        if s.get_block(wd.f_main11, 1, 7) == 24 || s.get_block(wd.f_main11, 1, 4) == 320 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 1, 2);
            let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 7, false, 480, 580, all_healers, true, false, false, 5000);
            let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 4, false, 480, 580, all_healers, true, false, false, 5000);
        }
        if s.get_block(wd.f_main19, 2, 11) == 24 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main19, 2, 11, false, 480, 580, all_healers, false, false, false, 5000);
        }
        // Open base1(2,5) redGem corridor + grab base1(1,11) bigKey (+1 YK, +1 BK, +1 RK = $600!) & clear base1 fodder!
        if s.get_block(wd.f_base1, 1, 11) == 26 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_base1, 1, 11, false, 480, 580, all_healers, false, false, false, 8000);
        }
        if s.get_block(wd.f_base8, 3, 5) == 320 && s.atk + 5 <= 485 && s.def + 5 <= 585 {
            let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
            let _ = go_cell(&mut s, ce, sc, wd.f_base8, 3, 5, false, 485, 585, all_healers, false, true, false, 8000);
        }
        grab_mota6_gg_lv(&mut s, ce, sc, 485, 585, all_healers, true);
        // Push LV toward 35 while keeping A <= 500 (NEVER waste optional YKs at L2! Spare ALL optional YKs for L3/WEAK #1!)
        // BREAKTHROUGH: When !yk_all_at_lv3, we only need A <= 500 through LV=28..29 (base9/13 YKs), NOT LV=35!
        // Raising A to 470 right at LV=21..22 hits the 2-shot greenKing (93 vs 181) AND 3-shot brownWizard (172 vs 258) breakpoints (+6,272 HP FREE!!)!
        let e_gk_s0p = wd.enemy_idx("greenKing");
        let s0_max_p = if g.yk_all_at_lv3 { 8 } else { 4 };
        for s0p in 0..s0_max_p {
            if s0p == 0 { let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1); }
            let has_b13_lv = s.get_block(wd.f_base13, 11, 5) == 320;
            let lv_left = (35 - s.lv - if has_b13_lv { 1 } else { 0 }).max(0);
            let lv_headroom = ((lv_left + 2) / 3) * 10 + if has_b13_lv { 5 } else { 0 };
            let a_lim = if g.yk_all_at_lv3 {
                (500 - lv_headroom).max(s.atk)
            } else {
                let lv31_hr = (((31 - s.lv).max(0) + 2) / 3) * 10 + if has_b13_lv { 5 } else { 0 };
                (500 - lv31_hr).max(s.atk).min(475.max(s.atk))
            };
            let d_lim = (618 - lv_headroom).max(s.def);
            let want_a_s0p = if g.yk_all_at_lv3 { 440 } else { 470 };
            let (ca_l, cd_l, krk) = (s.atk.max(want_a_s0p.min(a_lim)), s.def.max(588.min(d_lim)), needed_rks_now(&s));
            let _ = tune_stats(&mut s, wd, ce, sc, ca_l, a_lim, cd_l, d_lim, 35, 100, krk);
            for &fl in &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13, wd.f_base14] {
                let (dx, dy) = wd.down_floor[fl];
                if dx != 255 {
                    let _ = go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, a_lim, d_lim, all_healers | bit(e_rw), false, false, false, 15_000);
                }
            }
            if s.get_block(wd.f_base13, 11, 5) == 320 && s.atk + 5 <= 500 && s.def + 5 <= 620 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base13, 11, 5, false, 500, 620, all_healers | bit(e_rw), false, false, false, 8000);
            }
            // Defer greenKing (<470: 181->93 dmg) on pass 0 -> +3,520 HP FREE!
            let gk_defer_bit = if !g.yk_all_at_lv3 && s0p == 0 && s.atk < 470 { bit(e_gk_s0p) } else { 0 };
            sweep_fodder(&mut s, wd, ce, sc, a_lim, d_lim, all_healers | bit(e_rw) | gk_defer_bit, 2500, true, true);
            sweep_safe_loot(&mut s, wd, ce, sc, a_lim, d_lim, all_healers | bit(e_rw) | gk_defer_bit, true, true, 2500);
            let (ca, cd, krk) = (s.atk, s.def, needed_rks_now(&s));
            let _ = tune_stats(&mut s, wd, ce, sc, ca, 500, cd, 620, 35, 100, krk);
            if s.lv >= 35 { break; }
        }
        log_stage!("POST_S0");
    }

    // Safety net: ALWAYS ensure MOTA6(6,2) greenGem (+1 AGI -> 11!) is collected before Stage A!
    let (a_m6s, lv_m6s) = (s.atk.max(500), s.lv < 35);
    grab_mota6_gg_lv(&mut s, ce, sc, a_m6s, 620, all_healers, lv_m6s);

    // =========================================================================
    // STAGE A: Reach LV>=35 (proofLv=3), spare yellowKings for WEAK #1 (or farm @ A<=501), harvest ALL soldiers!
    // BREAKTHROUGH: hero_base = max(1, A - m.def) == 1 at A == m.def + 1 too (when D <= m_atk + dc)!
    // Raising pre_s4_acap from 560 -> 561 lets Stage A hit A=551 (551+10=561) before base14..15 redWizards!
    // =========================================================================
    let pre_s4_acap = if g.early_mota7_mode == 0 || g.yk_all_at_lv3 || (s.lv >= 35 && s.atk <= 501) { 501 } else if g.early_mota7_mode == 1 { 519 } else { 561 };
    let lv_dmax = if g.yk_all_at_lv3 { 600 + s.def_critical } else { 602 + s.def_critical };

    // Initial ATK & DEF tune: FIRST hold A <= 500 & D <= d_cap0 (exact headroom for remaining LV -> 35!)
    // Kill ONLY the 2 mandatory stair-blocking yellowKings (base9(7,2) -> base10, base13(11,10) -> base14) at A<=500!
    // SPARE base14(6,8) and ALL other yellowKings for WEAK #1 (+20,609 vs L2 +4,174 -> +82,288 HP!)
    if s.lv < 35 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
        // Kill ONLY the 3 mandatory path-blocking yellowKings (base9(7,2)->base10, base13(11,10)->base14, base14(6,8)->base14(1,10) GG & SHOP_DOOR!)
        // at A<=500, D=600 (L2 -11,334 vs -3,523 / -37 -> +94,656 HP FREE!), sparing all other 7 YKs for WEAK #1 (+20,609)!
        // CRITICAL: base13(11,5) Lvupfly sits DIRECTLY on the 1-tile corridor to base13(11,10) -> base14!
        // Always reserve b7f_cnt*10 + 5 in d_shop, and pass d_walk = d_shop + 5 to go_cell so walking over base13(11,5) Lvupfly is ALWAYS allowed!
        let yk_pre_list: &[(usize, usize, usize)] = if g.yk_all_at_lv3 {
            // When yk_all_at_lv3 == true, ONLY kill base9(7,2) (opens base10..13!) before LV=35 — save base10(6,5), base13(11,10), base14(6,8) & ALL others for Sage Lv3 (-21,245 each!)
            &[(wd.f_base9, 7usize, 2usize)]
        } else {
            &[
                (wd.f_base9, 7usize, 2usize),
                (wd.f_base10, 6usize, 5usize),
                (wd.f_base13, 11usize, 10usize),
                (wd.f_base14, 6usize, 8usize),
            ]
        };
        // Optional WR Lever: bypass base9(7,2) yellowKing via base9(8,1)&(9,2) 2 walldoors ($340) -> spare for WEAK #1 (-20,609 vs -11,334 = +37.1k..+55.3k HP!)
        let b9_bypassed = if g.bypass_b9_yk && s.get_block(wd.f_base9, 7, 2) != 0 && ((s.visited >> wd.f_base10) & 1) == 0 && s.items[IT_KEYDOOR] >= 2 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 3, 0);
            let has_lv_b = s.get_block(wd.f_base13, 11, 5) == 320;
            let rem_b = (35 - s.lv - if has_lv_b { 1 } else { 0 }).max(0);
            let b7f_b = (rem_b + 2) / 3;
            let dw_b = (lv_dmax - b7f_b * 10).max(s.def);
            let aw_b = (500 - b7f_b * 10).max(s.atk);
            let ok_b9 = go_cell(&mut s, ce, sc, wd.f_base9, 7, 1, false, aw_b, dw_b, all_healers | bit(e_rw), false, true, false, 15_000)
                && ((s.visited >> wd.f_base10) & 1) != 0;
            if verbose && ok_b9 { eprintln!("    -> [Stage A] BYPASSED base9(7,2) YK via 2 walldoors (kd_rem={})!", s.items[IT_KEYDOOR]); }
            ok_b9
        } else { false };
        for &(fl, yx, yy) in yk_pre_list {
            if b9_bypassed && fl == wd.f_base9 { continue; }
            // Before base9(7,2) YK: descend base7->base8->base9 FIRST, then sweep cheap base1..9 fodder (incl. already-past BG/BK/GS/ZK!)
            // so LV >= 28 -> d_shop >= 600 -> base9(7,2) heals FULL -11,334 instead of -5,476 (+23,432 HP FREE!!)!
            if fl == wd.f_base9 && s.lv < 28 {
                let has_lv0 = s.get_block(wd.f_base13, 11, 5) == 320;
                let rem0 = (35 - s.lv - if has_lv0 { 1 } else { 0 }).max(0);
                let b7f0 = (rem0 + 2) / 3;
                let dw0 = (lv_dmax - b7f0 * 10).max(s.def);
                let ds0 = (dw0 - if has_lv0 { 5 } else { 0 }).max(s.def);
                let aw0 = (500 - b7f0 * 10).max(s.atk);
                let as0 = (aw0 - if has_lv0 { 5 } else { 0 }).max(s.atk);
                let b9_prot = (all_healers | bit(e_rw)) & !bit(e_bg) & !bit(e_bk) & !bit(e_gs) & !bit(e_zk);
                // Descend base7 -> base8 -> base9 (base9 itself has +85 EXP of safe fodder before base9(7,2) YK!)
                for &df0 in &[wd.f_base7, wd.f_base8] {
                    let (dx, dy) = wd.down_floor[df0];
                    if dx != 255 {
                        let _ = go_cell(&mut s, ce, sc, df0, dx as usize, dy as usize, false, aw0, dw0, b9_prot, false, false, false, 8000);
                    }
                }
                if s.exp < 190 {
                    sweep_fodder(&mut s, wd, ce, sc, as0, ds0, b9_prot, 2500, true, true);
                }
                if s.exp < 190 {
                    let e_gk = wd.enemy_idx("greenKing");
                    let e_wk = wd.enemy_idx("whiteKing");
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bg, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_wk, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_gk, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bw, as0, ds0, b9_prot, true, true, true, 1200, false, |_, _, _| false);
                }
                while s.lv < 28 && s.exp >= 190 && s.atk + 10 <= 500 && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                }
                // If still LV < 28 (e.g. def7=1..2 prefix at LV=25 E=150..189), sweep ALL zero-dmg main10 (+4E) & main1..19 / base1..9 leftovers so base9(7,2) hits LV=28, D>=600 (-11,334 vs -5,476 = +23,432 HP FREE!!)!
                if s.lv < 28 && s.exp >= 130 && s.exp < 190 {
                    if (s.get_block(wd.f_main10, 9, 4) != 0 || s.get_block(wd.f_main10, 9, 6) != 0)
                        && go_cell(&mut s, ce, sc, wd.f_main9, 2, 7, false, as0, ds0, b9_prot, false, false, false, 1200)
                        && s.floor as usize == wd.f_main10
                    {
                        for &(mx, my) in &[(9usize, 4usize), (9, 6)] {
                            if s.get_block(wd.f_main10, mx, my) != 0 {
                                let _ = go_cell(&mut s, ce, sc, wd.f_main10, mx, my, false, as0, ds0, b9_prot, false, false, false, 100);
                            }
                        }
                        let _ = go_cell(&mut s, ce, sc, wd.f_main10, 5, 1, false, as0, ds0, b9_prot, false, false, false, 100);
                    }
                    sweep_fodder(&mut s, wd, ce, sc, as0, ds0, b9_prot, 2500, true, true);
                    while s.lv < 28 && s.exp >= 190 && s.atk + 10 <= 500 && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                        if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                    }
                }
            }
            while s.lv < 35 && s.exp >= 190 && s.atk + 10 <= 500 && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            let has_b13_lv = s.get_block(wd.f_base13, 11, 5) == 320;
            let rem_lv = (35 - s.lv - if has_b13_lv { 1 } else { 0 }).max(0);
            let b7f_cnt = (rem_lv + 2) / 3;
            let d_walk = (lv_dmax - b7f_cnt * 10).max(s.def);
            let d_shop = (d_walk - if has_b13_lv { 5 } else { 0 }).max(s.def);
            let a_walk = (500 - b7f_cnt * 10).max(s.atk);
            let a_shop = (a_walk - if has_b13_lv { 5 } else { 0 }).max(s.atk);
            let want_d_yk = 600.min(d_shop);
            let (ca_init, cd_init, krk0) = (s.atk.max(455.min(a_shop)), s.def.max(want_d_yk), needed_rks_now(&s));
            let _ = tune_stats(&mut s, wd, ce, sc, ca_init, a_shop, cd_init, d_shop, 35, 200, krk0);
            // If s.def < want_d_yk and 1 free blueGem fits under d_shop (e.g. D=590 -> 592 before base9(7,2) YK = +5k HP FREE!), grab it!
            if s.def + 2 <= d_shop && s.def < 600 {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 28 { tbits[c >> 6] |= 1u64 << (c & 63); }
                    }
                }
                let o_bg = ClearOpts { protected_mask: all_healers | bit(e_rw), step_protect_items: safe_item_mask(&s, a_shop, d_shop), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 1500, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_bg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_bg);
                }
            }
            for &df in &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13, wd.f_base14] {
                if df == fl { break; }
                let (dx, dy) = wd.down_floor[df];
                if dx != 255 {
                    let _ = go_cell(&mut s, ce, sc, df, dx as usize, dy as usize, false, a_walk, d_walk, all_healers & !bit(e_yk), false, false, false, 28_000);
                }
            }
            if fl == wd.f_base13 {
                // Sweep cheap base10..13 fodder & buy ALL B7F +3 LV BEFORE picking up base13(11,5) Lvupfly (+5 ATK)
                // so A stays <= 500 AND D hits >= 600 -> base13(11,10) ALWAYS heals FULL -11,334!
                let has_lv2 = s.get_block(wd.f_base13, 11, 5) == 320;
                let rem2 = (35 - s.lv - if has_lv2 { 1 } else { 0 }).max(0);
                let b7f2 = (rem2 + 2) / 3;
                let dw2 = (lv_dmax - b7f2 * 10).max(s.def);
                let ds2 = (dw2 - if has_lv2 { 5 } else { 0 }).max(s.def);
                let aw2 = (500 - b7f2 * 10).max(s.atk);
                let as2 = (aw2 - if has_lv2 { 5 } else { 0 }).max(s.atk);
                let b13_prot = (all_healers | bit(e_rw)) & !bit(e_bg) & !bit(e_bk) & !bit(e_gs) & !bit(e_zk);
                // Defer base10..13 brownWizards (172 dmg @ A=485 -> 87 dmg @ A=551 right after base14 YK! +2,380 HP FREE!) unless EXP < 190!
                let b13_bw_bit = if s.atk < 520 { bit(e_bw) } else { 0 };
                sweep_fodder(&mut s, wd, ce, sc, as2, ds2, b13_prot | b13_bw_bit, 2000, true, true);
                if b13_bw_bit != 0 && s.exp < 190 {
                    sweep_fodder(&mut s, wd, ce, sc, as2, ds2, b13_prot, 2000, true, true);
                }
                while s.lv < 35 && s.exp >= 190 && s.atk + 10 <= 500 - if has_lv2 { 5 } else { 0 } && s.def + 10 <= lv_dmax - if has_lv2 { 5 } else { 0 } && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                }
                if s.get_block(wd.f_base13, 11, 5) == 320 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base13, 11, 5, false, 500, lv_dmax, all_healers, false, false, false, 28_000);
                }
                let has_lv3 = s.get_block(wd.f_base13, 11, 5) == 320;
                let rem3 = (35 - s.lv - if has_lv3 { 1 } else { 0 }).max(0);
                let b7f3 = (rem3 + 2) / 3;
                let dw3 = (lv_dmax - b7f3 * 10).max(s.def);
                let ds3 = (dw3 - if has_lv3 { 5 } else { 0 }).max(s.def);
                let (ca_k, cd_k, krk_k) = (s.atk, s.def.max(600.min(ds3)), needed_rks_now(&s));
                let _ = tune_stats(&mut s, wd, ce, sc, ca_k, 500, cd_k, ds3, 35, 100, krk_k);
                while s.lv < 35 && s.exp >= 190 && s.atk + 10 <= 500 && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                }
            } else if fl == wd.f_base14 {
                let has_lv3 = s.get_block(wd.f_base13, 11, 5) == 320;
                let rem3 = (35 - s.lv - if has_lv3 { 1 } else { 0 }).max(0);
                let b7f3 = (rem3 + 2) / 3;
                let dw3 = (lv_dmax - b7f3 * 10).max(s.def);
                let ds3 = (dw3 - if has_lv3 { 5 } else { 0 }).max(s.def);
                let (ca_k, cd_k, krk_k) = (s.atk, s.def.max(600.min(ds3)), needed_rks_now(&s));
                let _ = tune_stats(&mut s, wd, ce, sc, ca_k, 500, cd_k, ds3, 35, 100, krk_k);
                while s.lv < 35 && s.exp >= 190 && s.atk + 10 <= 500 && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                }
            }
            if s.get_block(fl, yx, yy) != 0 && s.atk <= 500 {
                let has_lv4 = s.get_block(wd.f_base13, 11, 5) == 320;
                let rem4 = (35 - s.lv - if has_lv4 { 1 } else { 0 }).max(0);
                let b7f4 = (rem4 + 2) / 3;
                let dw4 = (lv_dmax - b7f4 * 10).max(s.def);
                let aw4 = (500 - b7f4 * 10).max(s.atk);
                let allow_rd_yk = fl == wd.f_base10 && s.items[IT_RED_KEY] >= 1;
                if go_cell(&mut s, ce, sc, fl, yx, yy, true, aw4, dw4, all_healers, allow_rd_yk, false, false, 28_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, fl, yx, yy, MODE_AUTO, true);
                }
            }
        }
        // Now raise ATK toward mode target leaving EXACT ceil(rem_lv/3)*10 + (has_b13_lv?5:0) headroom for B7F +3 LV (ZERO 7F+1LV waste!)
        // CRITICAL: When yk_all_at_lv3==true, NEVER let init_a exceed pre_s4_acap - need_stat2 (501 - need_stat2)!
        let has_b13_lv2 = s.get_block(wd.f_base13, 11, 5) == 320;
        let rem_lv2 = (35 - s.lv - if has_b13_lv2 { 1 } else { 0 }).max(0);
        let need_stat2 = ((rem_lv2 + 2) / 3) * 10 + if has_b13_lv2 { 5 } else { 0 };
        let init_a = if g.early_mota7_mode == 0 || g.yk_all_at_lv3 {
            455.min(pre_s4_acap - need_stat2).max(s.atk)
        } else if g.early_mota7_mode == 1 {
            (516 - need_stat2).max(s.atk)
        } else {
            (558 - need_stat2).max(s.atk)
        };
        let d_cap2 = (lv_dmax - need_stat2).max(s.def);
        let (cur_d2, cur_lv2, krk2, init_amax) = (s.def.max(588.min(d_cap2)), s.lv, needed_rks_now(&s), (init_a + 3).min(pre_s4_acap - need_stat2).max(s.atk));
        let _ = tune_stats(&mut s, wd, ce, sc, init_a, init_amax, cur_d2, d_cap2, cur_lv2, 200, krk2);
    }

    let soft_stage_a_opts = |s: &GameState, max_a: i32, max_d: i32, adj: bool| ClearOpts {
        protected_mask: all_healers,
        step_protect_items: safe_item_mask(s, max_a, max_d),
        allow_red: false, allow_blue: true, allow_yellow: true, allow_keydoor: false,
        allow_lava: true, allow_green: false, max_enemy_dmg: 22_000, adjacent_goal: adj, hard_protect: false,
    };

    // Also stop Stage A the INSTANT we can afford LV=35 (don't over-kill redWizards at A=555 -2,153 when they cost -200 at A=650!)
    // Loop: descend base7..base14 (INTO base15 — NEVER cross base15(4,7),(3,7) soldiers into base16 before SAGE_LV3! Saves +94,376 HP!!),
    // grab mandatory base13(11,5) Lvupfly, sweep non-RW fodder FIRST, then 1 RW at a time until LV >= 35!
    let mut cur_s4_acap = pre_s4_acap;
    if s.lv < 35 {
    for pass in 0..40 {
        if pass == 1 || pass == 4 { let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1); }
        let bump_pass = if g.yk_all_at_lv3 { 26 } else { 9 };
        if pass == bump_pass && cur_s4_acap < 561 && s.lv < 35 { cur_s4_acap = 561; }
        let has_lv = s.get_block(wd.f_base13, 11, 5) == 320;
        let lv_rem = (35 - s.lv - if has_lv { 1 } else { 0 }).max(0);
        let lv_stat_need = if (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            ((lv_rem + 2) / 3) * 10
        } else {
            (lv_rem / 3) * 10 + (lv_rem % 3) * 3
        };
        let a_cap_walk = (cur_s4_acap - lv_stat_need).max(s.atk);
        let d_cap_walk = (lv_dmax - lv_stat_need).max(s.def);
        let a_cap_shop = (a_cap_walk - if has_lv { 5 } else { 0 }).max(s.atk);
        let d_cap_shop = (d_cap_walk - if has_lv { 5 } else { 0 }).max(s.def);

        // In modes 1/2 (or fallback), raise A right up to a_cap_shop (550 instead of 548!) so Stage A redWizards deal less dmg!
        if cur_s4_acap >= 520 && s.lv >= 27 && s.atk < a_cap_shop {
            let cd = s.def;
            let want_a = a_cap_shop.max(s.atk);
            let _ = tune_stats(&mut s, wd, ce, sc, want_a, a_cap_shop, cd, d_cap_shop.max(cd), 35, 100, 99);
            // If 1-2 short of a_cap_shop (e.g. A=548 vs 550!), grab 1 free redGem (+2 -> 550!) so 4x RW drops 2461->2153 (+4,928 HP!)
            if s.atk + 2 <= a_cap_shop {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); }
                    }
                }
                let o_rg = ClearOpts { protected_mask: all_healers | bit(e_rw), step_protect_items: safe_item_mask(&s, a_cap_shop, d_cap_shop.max(s.def)), allow_yellow: true, allow_blue: false, allow_lava: true, max_enemy_dmg: 800, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg);
                }
            }
        }

        // Descend base7..base14 ONLY (enters base15 exposing base15(9,8),(9,9) RWs, NEVER crosses base15(4,7),(3,7) soldiers into base16!)
        // When yk_all_at_lv3 && cur_s4_acap <= 501: descend up to base13 (once base13(11,10) YK is killed, base14(11,11) UP exposes 5x brownWizard = +40 EXP with ZERO redWizards!)
        let desc_floors: &[usize] = if g.yk_all_at_lv3 && cur_s4_acap <= 501 {
            &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13]
        } else {
            &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13, wd.f_base14]
        };
        for &fl in desc_floors {
            let (dx, dy) = wd.down_floor[fl];
            if dx == 255 { continue; }
            if !go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, a_cap_walk, d_cap_walk, all_healers | bit(e_rw), false, false, false, if cur_s4_acap <= 501 { 4000 } else { 18_000 }) {
                if cur_s4_acap > 501 {
                    let o = soft_stage_a_opts(&s, a_cap_walk, d_cap_walk, false);
                    let _ = clear_path_to(&mut s, wd, ce, sc, fl, dx as usize, dy as usize, o);
                }
            }
        }
        if g.yk_all_at_lv3 && cur_s4_acap <= 501 && s.get_block(wd.f_base13, 11, 5) == 320 && s.atk + 5 <= a_cap_walk && s.def + 5 <= d_cap_walk {
            let _ = go_cell(&mut s, ce, sc, wd.f_base13, 11, 5, false, a_cap_walk, d_cap_walk, all_healers | bit(e_rw), false, false, false, 4000);
        }
        let max_d_fod = if pass == 0 { 1200 } else { 2500 };
        let prot_a = all_healers | bit(e_rw);
        sweep_fodder(&mut s, wd, ce, sc, a_cap_shop, d_cap_shop, prot_a, max_d_fod, true, true);
        sweep_safe_loot(&mut s, wd, ce, sc, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, max_d_fod);
        if g.yk_all_at_lv3 && cur_s4_acap <= 501 && s.lv < 35 {
            // At A=470..501, brownWizard (+8E), ghostSkeleton (+8E), blueKnight (+6E), greenKing (+6E), whiteKing (+5E) on base1..14 reach LV=35 with ZERO redWizard fights!
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bw, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, true, 900, false, |_, _, _| false);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_gs, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, true, 600, false, |_, _, _| false);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_bk, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, true, 600, false, |_, _, _| false);
            let e_gk = wd.enemy_idx("greenKing");
            let e_wk = wd.enemy_idx("whiteKing");
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_gk, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, true, 600, false, |_, _, _| false);
            let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_wk, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), true, true, true, 600, false, |_, _, _| false);
            // Re-try base13(11,5) Lvupfly now that base13 fodder is cleared!
            if s.get_block(wd.f_base13, 11, 5) == 320 && s.atk + 5 <= cur_s4_acap && s.def + 5 <= lv_dmax {
                let _ = go_cell(&mut s, ce, sc, wd.f_base13, 11, 5, false, a_cap_walk, d_cap_walk, all_healers | bit(e_rw), false, false, false, 4000);
            }
            // If pass >= 2 and STILL short of 190 EXP at A<=501:
            // 1. FIRST open base13(11,10) YK (+9E) -> base13(11,11) DN -> base14(11,7..4),(9,3) 5x brownWizard (+40 EXP, ZERO redWizard fights!!)!
            // 2. SECOND open base12(4,5) YK (+9E -> unlocks base12(1,1) BW +8E & (4,3) GK +6E = +23 EXP!),
            // 3. THIRD kill 1 YK per pass (instead of 52,941 dmg RW!) so Sage Lv3 is hit cleanly at A<=501!
            if pass >= 2 && s.lv < 35 && s.exp < 190 {
                // Ensure D >= 600 (if headroom permits) so any L2 YK heals full -11,334!
                if s.def < 600 && d_cap_shop >= 600 {
                    let (ca_y, krk_y) = (s.atk, needed_rks_now(&s));
                    let _ = tune_stats(&mut s, wd, ce, sc, ca_y, a_cap_shop, 600, d_cap_shop, 35, 100, krk_y);
                }
                if s.get_block(wd.f_base13, 11, 10) != 0 {
                    if go_cell(&mut s, ce, sc, wd.f_base13, 11, 10, true, a_cap_walk, d_cap_walk, all_healers | bit(e_rw), false, false, false, 15_000) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base13, 11, 10, MODE_AUTO, true);
                        let _ = go_cell(&mut s, ce, sc, wd.f_base13, 11, 11, false, a_cap_walk, d_cap_walk, all_healers | bit(e_rw), false, false, false, 4000);
                    }
                } else if s.get_block(wd.f_base12, 4, 5) != 0 {
                    if go_cell(&mut s, ce, sc, wd.f_base12, 4, 5, true, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 15_000) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base12, 4, 5, MODE_AUTO, true);
                    }
                } else if pass >= 5 {
                    let mut tbits = [0u64; 151];
                    for f in 0..NUM_FLOORS {
                        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                        for ci in 0..FLOOR_CELLS {
                            let c = f * FLOOR_CELLS + ci;
                            let b = s.get_block_cell(c) as usize;
                            if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_yk {
                                tbits[c >> 6] |= 1u64 << (c & 63);
                            }
                        }
                    }
                    let oy = ClearOpts { protected_mask: (all_healers | bit(e_rw)) & !bit(e_yk), step_protect_items: safe_item_mask(&s, a_cap_shop, d_cap_shop), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 15_000, adjacent_goal: true, hard_protect: true, ..Default::default() };
                    if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, oy) {
                        let (hf, hx, hy) = unpack_cell(hit);
                        if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, oy) {
                            let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                        }
                    }
                }
            }
        }
        let (ca, cd) = (s.atk, s.def);
        let _ = tune_stats(&mut s, wd, ce, sc, ca, cur_s4_acap, cd, lv_dmax, 35, 100, 99);
        if s.lv >= 35 { break; }
        if verbose && g.yk_all_at_lv3 && pass == 25 {
            eprintln!("    -> [YK3_P25] LV={} A={} D={} E={} vis_b14={} acap={} dmax={}", s.lv, s.atk, s.def, s.exp, (s.visited >> wd.f_base14) & 1, cur_s4_acap, lv_dmax);
        }

    // Kill ONLY 1 RW per pass (ONLY when cur_s4_acap > 501 AND s.atk >= 548! NEVER fight redWizard at A<=530 = -5,227 dmg!)
    // CRITICAL: Prioritize base14(9,6) -> base14(9,10) -> base15(9,9) -> base15(9,8) FIRST (unlocks 4x brownWizard = +32 FREE EXP!),
    // NEVER waste -2,358 dmg killing dead-end base11/12/13 RWs before base14/15 RWs & BWs are exhausted!
        // Before fighting any A=551 redWizard (-2,358 dmg!), harvest zero-dmg main10 (+4E) & main8(6,7) (+3E) -> saves 1 full RW (+9,432 HP FREE!)
        if pass >= 1 && cur_s4_acap > 501 && s.lv < 35 && (s.get_block(wd.f_main8, 6, 7) != 0 || s.get_block(wd.f_main10, 9, 4) != 0) {
            if s.get_block(wd.f_main10, 9, 4) != 0 && go_cell(&mut s, ce, sc, wd.f_main9, 2, 7, false, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 100) && s.floor as usize == wd.f_main10 {
                for ci in 0..FLOOR_CELLS {
                    let b = s.get_block_cell(wd.f_main10 * FLOOR_CELLS + ci) as usize;
                    if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                        let eid = wd.block_enemy[b] as usize;
                        if s.enemy_damage(wd, ce, eid) == 0 {
                            let (mx, my) = (ci % 13, ci / 13);
                            let _ = go_cell(&mut s, ce, sc, wd.f_main10, mx, my, false, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 0);
                        }
                    }
                }
                let _ = go_cell(&mut s, ce, sc, wd.f_main10, 5, 1, false, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 0);
            }
            for &(zf, zx, zy) in &[
                (wd.f_main8, 6usize, 7usize),
                (wd.f_mota2, 6, 3),
                (wd.f_mota2, 8, 3),
            ] {
                if ((s.visited >> zf) & 1) != 0 && s.get_block(zf, zx, zy) != 0 {
                    let _ = go_cell(&mut s, ce, sc, zf, zx, zy, false, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 50);
                }
            }
        }
        if pass >= 1 && cur_s4_acap > 501 && (s.atk >= 548 || pass >= 12) {
            let want_e = e_rw;
            let mut killed_prio_rw = false;
            for &(rf, rx, ry) in &[
                (wd.f_base14, 9usize, 6usize),
                (wd.f_base14, 9, 10),
                (wd.f_base15, 9, 9),
                (wd.f_base15, 9, 8),
            ] {
                if ((s.visited >> rf) & 1) == 0 { continue; }
                let b = s.get_block(rf, rx, ry) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == want_e {
                    let opts_p = ClearOpts { protected_mask: (all_healers | bit(e_rw)) & !bit(want_e), step_protect_items: safe_item_mask(&s, a_cap_shop, d_cap_shop), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 18_000, adjacent_goal: true, hard_protect: true, ..Default::default() };
                    if clear_path_to(&mut s, wd, ce, sc, rf, rx, ry, opts_p) && goto_and_act(&mut s, wd, ce, sc, rf, rx, ry, MODE_AUTO, true) {
                        killed_prio_rw = true;
                        break;
                    }
                }
            }
            if !killed_prio_rw {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        let b = s.get_block_cell(c) as usize;
                        if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == want_e {
                            tbits[c >> 6] |= 1u64 << (c & 63);
                        }
                    }
                }
                let opts = ClearOpts { protected_mask: (all_healers | bit(e_rw)) & !bit(want_e), step_protect_items: safe_item_mask(&s, a_cap_shop, d_cap_shop), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 18_000, adjacent_goal: true, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, opts) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, opts) {
                        let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                    }
                }
            }
            let (ca2, cd2) = (s.atk, s.def);
            let _ = tune_stats(&mut s, wd, ce, sc, ca2, cur_s4_acap, cd2, lv_dmax, 35, 0, 99);
            // If LV=34 (1 level short of Sage Lv3, e.g. lv7=0 prefix with 1+6+9*3=34!) and <190 EXP,
            // buy 1x 7F +1 LV (70 EXP) BEFORE pass>=13/20 kills extra RWs or yellowKings!
            if pass >= 8 && s.lv == 34 && !has_lv && s.exp >= 70 && s.exp < 190 && s.atk + 3 <= cur_s4_acap && s.def + 3 <= lv_dmax {
                let _ = shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]);
                if s.lv >= 35 { break; }
            }
            // Prefer B7F +3 LV (ZERO 7F +1 LV waste!), then 7F +1 LV at pass >= 17 (-20k HP) STRICTLY BEFORE killing any yellowKing at pass >= 23 (-82k HP EACH!)
            if pass >= 12 && s.lv < 35 && s.exp >= 190 && s.atk + 10 <= cur_s4_acap && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                let _ = shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]);
                if s.lv >= 35 { break; }
            }
            if pass >= 13 && s.lv < 35 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base14, 9, 11, false, a_cap_shop, d_cap_shop, all_healers | bit(e_rw), false, false, false, 28_000);
                if s.exp < 190 && pass >= 15 {
                    // Kill remaining base15 RW / BW fodder (still keeping soldiers & YKs strictly protected!)
                    sweep_fodder(&mut s, wd, ce, sc, a_cap_shop, d_cap_shop, all_healers, 8000, true, true);
                }
                if s.lv < 35 && s.exp >= 190 && s.atk + 10 <= cur_s4_acap && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    let _ = shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]);
                    if s.lv >= 35 { break; }
                }
                // Buy 7F +1 LV BEFORE killing ANY yellowKing (ONLY when EXP >= 70 AND pass >= 22 after all RWs/BWs are tried!)
                // NEVER kill spared yellowKings at A=557 (-20.4k raw = -81.6k HP each!!) unless truly stuck at pass >= 34!
                if pass >= 22 && s.lv < 35 && s.exp >= 70 && s.atk + 3 <= cur_s4_acap && s.def + 3 <= lv_dmax {
                    let _ = shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]);
                    if s.lv >= 35 { break; }
                }
                if s.exp < 70 && pass >= 34 {
                    // Last-resort: 1 single yellowKing (+9 EXP) ONLY if truly <70 EXP and short of LV=35!
                    let mut tbits = [0u64; 151];
                    for f in 0..NUM_FLOORS {
                        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                        for ci in 0..FLOOR_CELLS {
                            let c = f * FLOOR_CELLS + ci;
                            let b = s.get_block_cell(c) as usize;
                            if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_yk {
                                tbits[c >> 6] |= 1u64 << (c & 63);
                            }
                        }
                    }
                    let oy = ClearOpts { protected_mask: all_healers & !bit(e_yk), step_protect_items: safe_item_mask(&s, (cur_s4_acap - 3).max(s.atk), (lv_dmax - 3).max(s.def)), allow_blue: true, allow_yellow: true, allow_lava: true, max_enemy_dmg: 20_000, adjacent_goal: true, hard_protect: true, ..Default::default() };
                    if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, oy) {
                        let (hf, hx, hy) = unpack_cell(hit);
                        if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, oy) {
                            let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                        }
                    }
                }
                if s.lv < 35 && s.exp >= 190 && s.atk + 10 <= cur_s4_acap && s.def + 10 <= lv_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                    let _ = shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]);
                }
                if pass >= 22 && s.lv < 35 && s.exp >= 70 && s.atk + 3 <= cur_s4_acap && s.def + 3 <= lv_dmax {
                    let _ = shop_action(&mut s, wd, ce, sc, SHOP_7F, &[0]);
                }
            }
            if s.lv >= 35 { break; }
        }
    }
    if s.lv < 35 && verbose {
        eprintln!("    -> [LV3_DBG] vis_b14={} vis_b15={} vis_b16={}", (s.visited >> wd.f_base14) & 1, (s.visited >> wd.f_base15) & 1, (s.visited >> wd.f_base16) & 1);
    }
    }
    // Upgrade Sage Lv3 at main15(9,1) as soon as LV >= 35!
    if s.lv >= 35 && s.proof_lv < 3 {
        if go_cell(&mut s, ce, sc, wd.f_main15, 9, 1, true, pre_s4_acap, lv_dmax, all_healers, false, false, false, 5000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main15, 9, 1, MODE_AUTO, true);
            if s.active_shop == SHOP_ACQ as u8 { let _ = s.apply_shop_choice(SHOP_ACQ as u8, 3); }
        }
    }
    if s.proof_lv < 3 {
        log_stage!("FAIL_LV3");
        return Err(1);
    }
    log_stage!("SAGE_LV3");

    // If A <= 501 at Sage Lv3, harvest ALL reachable yellowKings (incl. base10(6,5) via base10(8,5) soldier @ A=501 = +84,832 HP FREE!) at L3 (-21,245 each!) before raising A!
    if s.atk <= 501 && (g.yk_all_at_lv3 || !g.weak_sweep1_soldiers) {
        let need_a_yk = (501 - s.atk_critical).max(501).min(501);
        let dc = s.def_critical;
        let _ = tune_stats(&mut s, wd, ce, sc, need_a_yk.min(501), 501, 602, 600 + dc, 35, 0, 99);
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 2);
        // Descend base7..base13 so ALL base9..13 yellowKings are visible & swept at L3 A=501!
        for &fl in &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13] {
            let (dx, dy) = wd.down_floor[fl];
            if dx != 255 {
                let _ = go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, 501, 600 + dc, (all_healers | bit(e_rw)) & !bit(e_yk), false, false, false, 15_000);
            }
        }
        // Explicitly open base10(4,5)/(8,5) soldier (breakable at A=501(60)! -25,298!) -> base10(6,5) yellowKing (-21,245 vs -37 = +84,832 HP FREE!!)!
        if s.get_block(wd.f_base10, 6, 5) != 0 && s.atk == 501 && s.def >= 600 {
            if go_cell(&mut s, ce, sc, wd.f_base10, 6, 5, true, 501, 600 + dc, (all_healers | bit(e_rw)) & !bit(e_yk) & !bit(e_so), false, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base10, 6, 5, MODE_AUTO, true);
            }
        }
        let k_yk = sweep_enemy_type(&mut s, wd, ce, sc, e_yk, 501, 600 + dc, (all_healers | bit(e_rw)) & !bit(e_yk) & !bit(e_so), true, true, true, 6000, false, |_, _, _| false);
        sweep_safe_loot(&mut s, wd, ce, sc, 501, 600 + dc, all_healers | bit(e_rw), true, true, 4000);
        if verbose { eprintln!("    -> yellowKing swept @ L3 A={}, D={}, AGI={}: {}", s.atk, s.def, s.agi, k_yk); }
    }
    log_stage!("POST_YK");

    // Modes 0/1: Grab sword4 + MOTA7 (+4 AGI -> 15!) BEFORE soldiers (keeping post-sword4 A <= 561 -> +140k HP on 11..13x soldier @ AGI=15!)
    // Need s.atk <= 517 before entering base16/17 because 2 mandatory redGems (+4) + sword4 (+40) -> 517+44 = 561 EXACT!
    if s.atk_critical < 100 && g.early_mota7_mode <= 1 && s.atk <= 520 {
        let (want_a, dc) = (517.max(s.atk).min(517), s.def_critical);
        let kg_m7 = if g.buy_amulet && s.items[IT_AMULET] == 0 { 700 } else { 200 };
        let _ = tune_stats(&mut s, wd, ce, sc, want_a, 517, 602, 602 + dc, 35, kg_m7, 1);
        let dc2 = s.def_critical;
        let _ = unlock_mota7(&mut s, ce, sc, 521, 602 + dc2, all_healers);
        log_stage!("MOTA7_PRESO");
    }

    // Mode 2: Buy base16 magic_amulet ($700) first (reduces RW dmg to -192!) while keeping A <= 560 for ALL 15 soldiers!
    if g.early_mota7_mode == 2 && g.buy_amulet && s.items[IT_AMULET] == 0 && s.atk <= 560 {
        let (want_a, dc) = (s.atk.max(554), s.def_critical);
        let _ = tune_stats(&mut s, wd, ce, sc, want_a, 560, 602, 602 + dc, 35, 700, 1);
        let _ = go_cell(&mut s, ce, sc, wd.f_base14, 9, 11, false, 560, 602 + dc, all_healers, false, false, false, 15_000);
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 3, 11, false, 560, 602 + dc, all_healers & !bit(e_so), false, false, false, 15_000);
        if s.money >= 700 && go_cell(&mut s, ce, sc, wd.f_base16, 1, 7, true, 560, 602 + dc, all_healers, false, false, false, 15_000) {
            if goto_and_act(&mut s, wd, ce, sc, wd.f_base16, 1, 7, MODE_AUTO, true) && s.active_dialog == 4 {
                let _ = s.apply_dialog_choice(wd, 0);
            }
        }
    }

    // Farm ALL reachable soldiers (m_def=560, m_atk=602) while A <= 561 (hero_base=1 at A=561 too!!)!
    // CRITICAL: Keep A <= 555 before soldier sweep & grab base10(9,7..9) 3x blueGem (+6 DEF) FIRST (leaving D <= 621 -> 627!)
    // so Stage A sweeps base10(8,5) & (4,5) soldiers @ -25,298 AND leaves base10(7,5) BD -> (6,5) YK -> (6,3) 5 knives 100% open!!
    if s.atk <= 561 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 3, 1);
        let need_a_so = (560 - s.atk_critical).max(s.atk);
        let max_a_so_tune = 555.max(s.atk).min(561);
        let dc = s.def_critical;
        let krk = needed_rks_now(&s);
        let max_d_so_tune = (602 + dc - 6).max(s.def).min(602 + dc);
        let _ = tune_stats(&mut s, wd, ce, sc, need_a_so, max_a_so_tune, 602, max_d_so_tune, 35, 0, krk);
        // Grab base10(9,7..9) 3x blueGem (+6 DEF) if room under 602+dc so base10(8,5) soldier & (7,5) BD corridor is 100% clear!
        if s.def + 6 <= 602 + dc {
            for &(gx, gy) in &[(9usize, 9usize), (9, 8), (9, 7)] {
                if s.get_block(wd.f_base10, gx, gy) == 28 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base10, gx, gy, false, 561, 602 + dc, all_healers & !bit(e_so), false, false, false, 15_000);
                }
            }
        }
        // Ensure base1(8,5) & base9(10,3) & main8(5,6) are accessible (open base1(8,5) BD explicitly if still closed!)
        if s.get_block(wd.f_base1, 8, 5) == 18 && s.items[IT_BLUE_KEY] >= 1 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base1, 8, 5, false, 561, 602 + dc, all_healers & !bit(e_so), false, false, false, 15_000);
        }
        for &fl in &[wd.f_base7, wd.f_base8, wd.f_base9, wd.f_base10, wd.f_base11, wd.f_base12, wd.f_base13, wd.f_base14] {
            let (dx, dy) = wd.down_floor[fl];
            if dx != 255 {
                let _ = go_cell(&mut s, ce, sc, fl, dx as usize, dy as usize, false, 561, 602 + dc, all_healers & !bit(e_so), false, false, false, 15_000);
            }
        }
        let k_so = sweep_enemy_type(&mut s, wd, ce, sc, e_so, 561, 602 + dc, all_healers & !bit(e_so), true, true, true, 8000, false, |_, _, _| false);
        sweep_safe_loot(&mut s, wd, ce, sc, 561, 602 + dc, all_healers, true, true, 4000);
        if verbose { eprintln!("    -> soldier swept @ A={}, AGI={}: {}", s.atk, s.agi, k_so); }
    }
    log_stage!("POST_SO");

    // Ensure sword4 + MOTA7 (AGI=15!) is unlocked before redKnight tier!
    if s.atk_critical < 100 {
        let dc = s.def_critical;
        if !unlock_mota7(&mut s, ce, sc, 637, 737 + dc, all_healers) {
            let dc2 = s.def_critical;
            let _ = tune_stats(&mut s, wd, ce, sc, 580, 637, 650, 737 + dc2, 35, 100, 1);
            let dc3 = s.def_critical;
            if !unlock_mota7(&mut s, ce, sc, 637, 737 + dc3, all_healers) { return Err(2); }
        }
        log_stage!("MOTA7_DONE");
    }

    // =========================================================================
    // STAGE B: redKnight Tier (m_def=677, m_atk=737, AGI=15) — INCLUDING base15(6..8,1), base16(7,4..5), base17(1,4)!
    // =========================================================================
    let lv_goal_mid = (35 + (g.use_b7f_lv_mid as i32) * 3).min(90);
    let rk_prot = all_healers & !bit(e_rk) & !bit(e_so);
    let rk_amax = 677;
    let rk_dmax = 737 + s.def_critical;
    let rk_amin = g.atk_rk_target.clamp(578, 677);
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
    let krk = needed_rks_now(&s);
    // Keep D near 737..743 (not 757!) so B7F +3 LV (+10A/+10D) ALWAYS has headroom!
    let _ = tune_stats(&mut s, wd, ce, sc, rk_amin, rk_amax, 737, (743).min(rk_dmax), lv_goal_mid, 100, krk);
    if s.def < 737 { let _ = tune_stats(&mut s, wd, ce, sc, rk_amin, rk_amax, 737, rk_dmax, lv_goal_mid, 100, krk); }
    // Open base17(6,9) -> base18 ALL FOUR corners RIGHT HERE IN STAGE B (skip base17(11,5) which is behind whiteGhost -> saves wasted lava hits!)
    for &(fl, x, y) in &[
        (wd.f_base17, 6, 9), (wd.f_base18, 11, 9), (wd.f_base18, 1, 9),
        (wd.f_base18, 1, 3), (wd.f_base18, 11, 3),
    ] {
        let _ = go_cell(&mut s, ce, sc, fl, x, y, false, rk_amax, rk_dmax, all_healers & !bit(e_rk), false, false, false, 15_000);
    }
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
    let k_rk = sweep_enemy_type(&mut s, wd, ce, sc, e_rk, rk_amax, rk_dmax, rk_prot, true, true, true, 12_000, false, |f, _, _| f == wd.f_base20);
    sweep_fodder(&mut s, wd, ce, sc, rk_amax, rk_dmax, all_healers | bit(e_rw), 5000, true, true);
    sweep_safe_loot(&mut s, wd, ce, sc, rk_amax, rk_dmax, all_healers | bit(e_rw), true, true, 5000);
    if verbose { eprintln!("    -> redKnight swept: {}", k_rk); }
    log_stage!("POST_RK");

    // =========================================================================
    // STAGE C: whiteGhost Tier (m_def=753, m_atk=802, AGI=15) — CRITICAL: KEEP A <= 668 so magicDragon (m_def=668) heals +61,647!!
    // Also spare non-blocking RKs (base16(7,4), base20(7,2),(9,2),(4,2)) for WEAK #2 (+40,961 vs +23,147)!
    // =========================================================================
    let wg_amax = 668; // CRITICAL: magicDragon.def == 668! Never exceed 668 before killing magicDragon!
    let wg_dmax = 802 + s.def_critical;
    let wg_amin = g.atk_wg_target.clamp(654, 668);
    let _ = ensure_keys(&mut s, wd, ce, sc, 4, 0);
    let krk = needed_rks_now(&s);
    // Keep D near 802..808 so B7F +3 LV (+10A/+10D) has maximum headroom!
    let _ = tune_stats(&mut s, wd, ce, sc, wg_amin, wg_amax, 802, (808).min(wg_dmax), lv_goal_mid, 100, krk);
    if s.def < 802 { let _ = tune_stats(&mut s, wd, ce, sc, wg_amin, wg_amax, 802, wg_dmax, lv_goal_mid, 100, krk); }

    // Keep e_rk HARD-PROTECTED during whiteGhost sweep, and EXPLICITLY clear ONLY the 5 mandatory blocking RKs
    // (base16(7,5), base20(8,3), base20(8,6), base20(4,6), base20(4,4)) — spares base16(7,4) & base20(7,2),(9,2),(4,2) for WEAK #2!
    let wg_prot_strict = if g.save_b20_rk_for_weak { all_healers & !bit(e_wg) } else { all_healers & !bit(e_wg) & !bit(e_rk) };
    let k_wg1 = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, wg_amax, wg_dmax, wg_prot_strict, true, true, true, 15_000, false, |_, _, _| false);
    // Open base17(11,5) -> base16(11,5) upper half, kill BOTH base16(7,4) AND (7,5) RKs (they sit in SERIES on col 7 sealing off all 3 base16 WGs = +788k HP!)
    let _ = go_cell(&mut s, ce, sc, wd.f_base17, 11, 5, false, wg_amax, wg_dmax, wg_prot_strict, false, false, false, 15_000);
    if g.save_b20_rk_for_weak {
        for &(rx, ry) in &[(7usize, 4usize), (7, 5)] {
            if go_cell(&mut s, ce, sc, wd.f_base16, rx, ry, true, wg_amax, wg_dmax, wg_prot_strict, false, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base16, rx, ry, MODE_AUTO, true);
            }
        }
    }
    let k_wg1b = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, wg_amax, wg_dmax, wg_prot_strict, true, true, true, 15_000, false, |_, _, _| false);
    let _ = go_cell(&mut s, ce, sc, wd.f_base19, 8, 1, false, wg_amax, wg_dmax, wg_prot_strict, false, false, false, 15_000);
    let k_wg2 = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, wg_amax, wg_dmax, wg_prot_strict, true, true, true, 15_000, false, |_, _, _| false);
    if !g.save_b20_rk_for_weak {
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_rk, wg_amax, wg_dmax, all_healers & !bit(e_wg) & !bit(e_rk), true, true, true, 15_000, false, |_, _, _| false);
    } else {
        // Explicitly clear ONLY the 4 mandatory blocking base20 RKs: (8,3), (8,6), (4,6), (4,4) — leaves (7,2), (9,2), (4,2) for WEAK #2!
        for &(rx, ry) in &[(8usize, 3usize), (8, 6), (4, 6), (4, 4)] {
            if go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, true, wg_amax, wg_dmax, wg_prot_strict, false, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base20, rx, ry, MODE_AUTO, true);
            }
        }
        let k_wg2b = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, wg_amax, wg_dmax, wg_prot_strict, true, true, true, 15_000, false, |_, _, _| false);
        if verbose { eprintln!("    -> base16..20 whiteGhost swept: {} (+{} post-block)", k_wg1 + k_wg1b + k_wg2, k_wg2b); }
    }
    if verbose && !g.save_b20_rk_for_weak { eprintln!("    -> base16..20 whiteGhost swept: {}", k_wg1 + k_wg1b + k_wg2); }

    // Helper: grab 5 knives @ base10(6,3) (either via base10(7,5) BD skipping magicDragon & base10(6,10) RD when skip_md==true,
    // OR via base10(6,9) magicDragon when skip_md==false), then open base21!
    let grab_knives_and_open_b21 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, max_a: i32, max_d: i32, prot: u64, skip_md: bool| -> bool {
        if s.items[IT_KNIFE] == 0 && s.items[IT_I337] == 0 {
            let need_rk_k = if skip_md { 1 } else { 2 };
            if s.items[IT_RED_KEY] < need_rk_k {
                sweep_safe_loot(s, wd, ce, sc, max_a, max_d, prot, true, true, 5000);
            }
            if skip_md {
                let _ = ensure_keys(s, wd, ce, sc, 1, 1);
                // Ensure base10(8,5) soldier is dead (if Stage A somehow missed it) and walk via (9,6) YD -> (8,5) -> (7,5) BD -> (6,5) YK -> (6,4) RD -> (6,3) 5 knives!
                if !go_cell(s, ce, sc, wd.f_base10, 6, 3, false, max_a, max_d, prot & !bit(e_yk) & !bit(e_so), true, false, false, 15_000) {
                    if verbose { eprintln!("    -> [eb21c DBG] failed to reach base10(6,3)! A={} D={} RK={} BK={} b10_85={} b10_97={}", s.atk, s.def, s.items[IT_RED_KEY], s.items[IT_BLUE_KEY], s.get_block(wd.f_base10, 8, 5), s.get_block(wd.f_base10, 9, 7)); }
                    return false;
                }
            } else {
                if s.get_block(wd.f_base10, 6, 9) != 0 {
                    if !go_cell(s, ce, sc, wd.f_base10, 6, 9, true, max_a, max_d, prot & !bit(e_md), true, false, false, 50_000) {
                        return false;
                    }
                    if !goto_and_act(s, wd, ce, sc, wd.f_base10, 6, 9, MODE_AUTO, true) { return false; }
                }
                // base10(6,5) has 1 mandatory yellowKing directly blocking (6,4) RD -> (6,3) 5 knives!
                if !go_cell(s, ce, sc, wd.f_base10, 6, 3, false, max_a, max_d, prot & !bit(e_md) & !bit(e_yk), true, false, false, 15_000) {
                    return false;
                }
            }
        }
        // Grab FREE base20(1..2,6),(10..11,6) 4x YKs BEFORE ensure_keys -> ZERO wasted YK buys!
        for &(yx, yy) in &[(1usize, 6usize), (2, 6), (10, 6), (11, 6)] {
            if s.get_block(wd.f_base20, yx, yy) == 21 {
                let _ = go_cell(s, ce, sc, wd.f_base20, yx, yy, false, max_a, max_d, prot, false, false, false, 15_000);
            }
        }
        let need_yk_b21 = if skip_md { 8 } else { 4 };
        let _ = ensure_keys(s, wd, ce, sc, need_yk_b21, 0);
        // Knife base20(4,8), cross (3,8..10) 3x PS (curing weak after each!), knife base20(4,10), drop to base21(4,11)!
        if s.get_block(wd.f_base20, 4, 8) != 0 && s.items[IT_KNIFE] > 0 {
            if go_cell(s, ce, sc, wd.f_base20, 4, 8, true, max_a, max_d, prot & !bit(e_rk), false, false, false, 15_000) {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base20, 4, 8, MODE_KNIFE, true);
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base20, 4, 8, MODE_AUTO, true);
            }
        }
        if s.get_block(wd.f_base20, 4, 10) != 0 && s.items[IT_KNIFE] > 0 {
            if s.get_block(wd.f_base20, 3, 8) != 0 {
                if go_cell(s, ce, sc, wd.f_base20, 3, 8, true, max_a, max_d, prot & !bit(e_ps), false, false, false, 20_000) {
                    let _ = goto_and_act(s, wd, ce, sc, wd.f_base20, 3, 8, MODE_AUTO, true);
                }
                if s.weak { let _ = cure_weak(s, wd, ce, sc, prot); }
            }
            // Walks (3,8)->(2,8..10)->(3,10)->(4,10), skipping (3,9) PS cleanly!
            if go_cell(s, ce, sc, wd.f_base20, 4, 10, true, max_a, max_d, prot & !bit(e_ps), false, false, false, 20_000) {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base20, 4, 10, MODE_KNIFE, true);
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base20, 4, 10, MODE_AUTO, true);
            }
        }
        if s.weak { let _ = cure_weak(s, wd, ce, sc, prot); }
        go_cell(s, ce, sc, wd.f_base20, 4, 11, false, max_a, max_d, prot, false, false, false, 15_000)
    };

    if g.early_b21_in_c && !g.early_dragon_at_820 {
        // MASSIVE BREAKTHROUGH (+206.5k HP on 2x b21 WG + $420 saved skipping base10(6,10) RD -> +99.7k HP on Vamp = +280k HP NET!!):
        // Stage A already swept base10(8,5) soldier (-25,298!), so grab 5 knives via base10(7,5) BD -> (6,5) YK -> (6,4) RD -> (6,3)
        // WITHOUT touching magicDragon and WITHOUT opening base10(6,10) RD!
        // Enter base21 in Stage C at A=668, D=802+dc (827): base21(4,2) & (8,1) 2x whiteGhost heal -65,718 vs -39,900 (+51,636 raw!),
        // and magicDragon STILL heals full -61,647 in Stage D (approached from above via (6,5)->(6,6)->(6,9) with ZERO RedDoor!)!
        for &(gx, gy) in &[(9usize, 9usize), (9, 8), (9, 7)] {
            if s.get_block(wd.f_base10, gx, gy) == 28 && s.def + 2 <= wg_dmax {
                let _ = go_cell(&mut s, ce, sc, wd.f_base10, gx, gy, false, 668, wg_dmax, all_healers & !bit(e_so), false, false, false, 15_000);
            }
        }
        let krk_c21 = needed_rks_now(&s);
        let ca_c21 = 667.max(s.atk).min(668);
        let _ = tune_stats(&mut s, wd, ce, sc, ca_c21, 668, wg_dmax - 2, wg_dmax, lv_goal_mid, 100, krk_c21);
        if grab_knives_and_open_b21(&mut s, ce, sc, 668, wg_dmax, all_healers & !bit(e_wg), true) {
            let _ = ensure_keys(&mut s, wd, ce, sc, 7, 0);
            let k_wg21_c = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, 668, wg_dmax, all_healers & !bit(e_wg), true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [Stage C base21] whiteGhosts swept @ A={}, D={}: {}", s.atk, s.def, k_wg21_c); }
        }
    }

    if g.early_dragon_at_820 {
        // BREAKTHROUGH (+58,860 HP on dc=25, +59,348 HP on dc=30!):
        // At A=753, D=802+dc (827 on dc=25, 832 on dc=30):
        //   - whiteGhost (def=753, atk=802) STILL heals FULL -65,718!
        //   - magicDragon (def=668) takes ONLY +184 (dc=25) / +114 (dc=30)!
        //   - 2x base20 PS take ONLY 2x2,357 / 2x2,331 (only -908 raw vs D=913)!
        //   - ALL 3 free base21 whiteGhosts ((4,2),(8,1),(8,3)) heal -65,718 vs -39,900 (+77,454 raw!)
        //   - Net profit = +14,715..+14,837 raw = +58,860..+59,348 HP FREE!
        // FIRST drain B7F +3 LV while A+10<=753 and D+10<=wg_dmax (0 gold wasted on ATK/DEF)!
        while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= 753 && s.def + 10 <= wg_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
        let krk_ed = needed_rks_now(&s);
        // Push D right up to wg_dmax (827/832!) BEFORE magicDragon & 2x PS so MD=+184/+114 and PS=+2357/+2331 (+2,344 HP vs D=803!)
        let _ = tune_stats(&mut s, wd, ce, sc, 750, 753, (wg_dmax - 2).max(802), wg_dmax, lv_goal_mid, 0, krk_ed);
        if grab_knives_and_open_b21(&mut s, ce, sc, 753, wg_dmax, all_healers & !bit(e_wg), false) {
            // Sweep ONLY the 3 free base21 whiteGhosts ((4,2),(8,1),(8,3)) with e_rs STRICTLY PROTECTED!
            let k_wg21a = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, 753, wg_dmax, all_healers & !bit(e_wg), true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> base21 early whiteGhosts swept @ A={}, D={}: {}", s.atk, s.def, k_wg21a); }
        }
    }
    log_stage!("POST_WG");

    // =========================================================================
    // STAGE D: magicDragon (if not done in C) + remaining base21 WGs (keep base21(9,1) RS alive for AGI=16!) + base14(1,10) GG (AGI=16!) + ALL redSwordsman!
    // =========================================================================
    let rs_amax = 770;
    let rs_dmax = 894 + s.def_critical;
    // CRITICAL: magicDragon.def == 668! Keep A <= 668 while killing magicDragon (+61,647!)
    // AND keep D tight at 891..893 (leaving +19 DEF headroom under 912!) so Stage D's A: 668->753 jump uses 2x B7F +3 LV instead of gold!
    // Step 1: kill magicDragon @ A<=668, D=891 (+61,647!) AND IMMEDIATELY grab base10(6,3) 5 knives in the SAME base10 visit
    // (eliminates 2 repeat base10(11,5)+(10,11) lava hits = +1,600 HP FREE!)!
    let md_dc = s.def_critical;
    if s.get_block(wd.f_base10, 6, 9) != 0 {
        let (cur_a, krk) = (s.atk.min(668), needed_rks_now(&s));
        let _ = tune_stats(&mut s, wd, ce, sc, cur_a, 668, 891, (893).min(891 + md_dc), lv_goal_mid, 0, krk);
        if s.def < 891 { let _ = tune_stats(&mut s, wd, ce, sc, cur_a, 668, 891, 891 + md_dc, lv_goal_mid, 0, krk); }
        let md_dc2 = s.def_critical;
        let md_allow_r = !g.early_b21_in_c || s.get_block(wd.f_base10, 6, 5) != 0;
        if go_cell(&mut s, ce, sc, wd.f_base10, 6, 9, true, 668, 891 + md_dc2, all_healers & !bit(e_md), md_allow_r, false, false, 50_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base10, 6, 9, MODE_AUTO, true);
            if s.items[IT_KNIFE] == 0 && s.items[IT_I337] == 0 && s.items[IT_RED_KEY] >= 1 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base10, 6, 3, false, 668, 891 + md_dc2, all_healers & !bit(e_md) & !bit(e_yk), true, false, false, 15_000);
            }
        }
    }
    // Now magicDragon is DEAD (whether in Stage C @ A=753,D=822 OR Stage D @ A=668,D=891) -> FIRST buy ALL possible B7F +3 LV (+10A/+10D)!
    // CRITICAL: Keep D <= rs_dmax - 2 (912) BEFORE descending base22(11,10) blueGem -> base22(11,11) DN so base23 is NEVER walled off!
    while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= 753 && s.def + 10 <= rs_dmax - 2 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
    }
    if ((s.visited >> wd.f_base21) & 1) == 0 {
        let krk = needed_rks_now(&s);
        // Hit A=746..753 (746+ cuts base20(3,8),(3,10) 2x poisonSkeleton from 2,218 -> 1,903 = +2,520 HP FREE!)
        let _ = tune_stats(&mut s, wd, ce, sc, 746, 753, 894, rs_dmax - 2, lv_goal_mid, 0, krk);
        if s.atk < 746 {
            sweep_safe_loot(&mut s, wd, ce, sc, 753, rs_dmax - 2, all_healers, true, false, 1500);
            let _ = tune_stats(&mut s, wd, ce, sc, 746, 753, 894, rs_dmax - 2, lv_goal_mid, 0, krk);
        }
        let ok_b21 = grab_knives_and_open_b21(&mut s, ce, sc, 753, rs_dmax - 2, all_healers & !bit(e_wg), false);
        if verbose { eprintln!("    -> magicDragon + base21 open: {} (knives={}, floor={})", ok_b21, s.items[IT_KNIFE], s.floor); }
    }
    let _ = ensure_keys(&mut s, wd, ce, sc, 3, 1);
    let krk = needed_rks_now(&s);
    let _ = tune_stats(&mut s, wd, ce, sc, 748, 753, 894, rs_dmax - 2, lv_goal_mid, 0, krk);
    let k_wg_b21_a = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, 753, rs_dmax, all_healers & !bit(e_wg) & !bit(e_rs), true, true, true, 15_000, false, |f, x, y| {
        g.weak_rs_superchain && f == wd.f_base21 && ((x == 8 && y == 3) || (x == 11 && y == 8))
    });
    // Knife base21(11,7) steelRock (reached via base21(9,1) RS!) so (11,8) WG is swept at A<=753 AND (6,7) DN -> base22 opens!
    if s.get_block(wd.f_base21, 11, 7) != 0 && s.items[IT_KNIFE] > 0 {
        if go_cell(&mut s, ce, sc, wd.f_base21, 11, 7, true, 753, rs_dmax, all_healers & !bit(e_wg) & !bit(e_rs), false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base21, 11, 7, MODE_KNIFE, true);
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base21, 11, 7, MODE_AUTO, true);
        }
    }
    let k_wg_b21_b = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, 753, rs_dmax, all_healers & !bit(e_wg) & !bit(e_rs), true, true, true, 15_000, false, |f, x, y| {
        g.weak_rs_superchain && f == wd.f_base21 && ((x == 8 && y == 3) || (x == 11 && y == 8))
    });
    if verbose { eprintln!("    -> base21 whiteGhosts @ A<=753: {}", k_wg_b21_a + k_wg_b21_b); }

    // Now ALL whiteGhosts are harvested! Raise A to 760..770 (breaks base14(2,8) redGuard m_def=860!) and grab base14(1,10) greenGem (AGI=16!)
    // CRITICAL: Raise D to 890+dc (915 @ dc=25!) <= rs_dmax-2 (917!) so base14(2,8) redGuard heals FULL -25,217 (+5,932 HP FREE!)
    // while STILL leaving +2 headroom for base22(11,10) blueGem!
    let krk = needed_rks_now(&s);
    let rg_dmin = (890 + s.def_critical).min(rs_dmax - 2).max(894);
    let _ = tune_stats(&mut s, wd, ce, sc, g.atk_rs_target.clamp(760, 770), rs_amax, rg_dmin, rs_dmax - 2, lv_goal_mid, 0, krk);
    if s.get_block(wd.f_base14, 1, 10) == 29 {
        // base14(6,8) yellowKing sits directly on row 8 corridor to base14(1,10) greenGem (AGI=16!)
        let _ = go_cell(&mut s, ce, sc, wd.f_base14, 1, 10, false, rs_amax, rs_dmax, all_healers & !bit(e_rg) & !bit(e_yk), true, false, false, 15_000);
    }
    log_stage!("AGI16_RS");

    // Descend base21(6,7) -> base22 -> knife (10,7) & (11,9) -> base23(11,11), and sweep ALL remaining redSwordsman @ AGI=16 (+215,328 each)!
    let rs_prot = all_healers & !bit(e_rs) & !bit(e_wg);
    let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
    let k_rs1 = sweep_enemy_type(&mut s, wd, ce, sc, e_rs, rs_amax, rs_dmax, rs_prot, true, true, true, 15_000, false, |_, _, _| false);
    let _ = go_cell(&mut s, ce, sc, wd.f_base21, 6, 7, false, rs_amax, rs_dmax, rs_prot, false, false, false, 15_000);
    if s.get_block(wd.f_base22, 10, 7) != 0 && s.items[IT_KNIFE] > 0 {
        if go_cell(&mut s, ce, sc, wd.f_base22, 10, 7, true, rs_amax, rs_dmax, rs_prot, false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 10, 7, MODE_KNIFE, true);
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 10, 7, MODE_AUTO, true);
        }
    }
    if s.get_block(wd.f_base22, 11, 9) != 0 && s.items[IT_KNIFE] > 0 {
        if go_cell(&mut s, ce, sc, wd.f_base22, 11, 9, true, rs_amax, rs_dmax, rs_prot, false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 11, 9, MODE_KNIFE, true);
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 11, 9, MODE_AUTO, true);
        }
    }
    let _ = go_cell(&mut s, ce, sc, wd.f_base22, 11, 11, false, rs_amax, rs_dmax, rs_prot, false, false, false, 15_000);
    // Sweep ALL remaining reachable redSwordsman (base18, 19, 20(8,8), 21, 22, 23 row 11 = 17 total!)
    let k_rs2 = sweep_enemy_type(&mut s, wd, ce, sc, e_rs, rs_amax, rs_dmax, rs_prot, true, true, true, 15_000, false, |_, _, _| false);
    // All redSwordsmen are now swept! Relax DEF cap from rs_dmax to rg_dmax (971+dc) so blueGems NEVER block base16/19 redGuards!
    let rg_dmax = 971 + s.def_critical;
    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_rg, 860, rg_dmax, all_healers & !bit(e_rg), true, true, true, 15_000, false, |_, _, _| false);
    if go_cell(&mut s, ce, sc, wd.f_base17, 1, 11, true, 860, rg_dmax, all_healers & !bit(e_rg), false, false, false, 15_000) {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 1, 11, MODE_AUTO, true);
    }
    if go_cell(&mut s, ce, sc, wd.f_base18, 4, 8, true, 860, rg_dmax, all_healers & !bit(e_rg), false, false, false, 15_000) {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 4, 8, MODE_AUTO, true);
    }
    let _ = go_cell(&mut s, ce, sc, wd.f_base16, 1, 5, false, 860, rg_dmax, all_healers & !bit(e_rg), false, false, false, 15_000);
    // Grab ALL base16 top-half loot (moneyPocket, keys, redGem, blueGem) during the SAME base16 top-half visit (eliminates 2-3 repeat lava crossings!)
    for &(gx, gy) in &[(1usize, 1usize), (3, 3), (4, 3), (5, 3), (9, 5), (9, 4), (9, 3)] {
        if s.get_block(wd.f_base16, gx, gy) != 0 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base16, gx, gy, false, 860, rg_dmax, all_healers & !bit(e_rg), false, false, false, 15_000);
        }
    }
    let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
    let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_rg, 860, rg_dmax, all_healers & !bit(e_rg), true, true, true, 15_000, false, |_, _, _| false);
    if !g.save_b15_rk_for_weak || !g.weak_sweep2_rks {
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 7, 5, false, 860, rg_dmax, all_healers & !bit(e_rg) & !bit(e_rk), false, false, false, 15_000);
    }
    let sd_fod_prot = if g.defer_rw_sd { all_healers | bit(e_rw) } else { all_healers };
    sweep_fodder(&mut s, wd, ce, sc, 860, rg_dmax, sd_fod_prot, 1500, true, true);
    sweep_safe_loot(&mut s, wd, ce, sc, 860, rg_dmax, sd_fod_prot, true, true, 5000);
    if verbose { eprintln!("    -> redSwordsman swept @ AGI=16: {} + {} (flag_10f={})", k_rs1, k_rs2, s.flag_10f); }
    log_stage!("POST_RS");

    // Helper: enter MOTA6 via base9(5,1) flower, open (4,7) RD for +16 DEF (8x blueGem) or (8,7) RD for +16 ATK (8x redGem), and exit!
    let raid_mota6 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, want_def: bool, max_a: i32, max_d: i32, prot: u64| {
        let door_x = if want_def { 4 } else { 8 };
        if s.get_block(wd.f_mota6, door_x, 7) != 19 || s.items[IT_RED_KEY] < 1 { return; }
        let need_kd = s.get_block(wd.f_base9, 5, 1) == 331;
        if need_kd { let _ = ensure_keydoor(s, wd, ce, sc, 2); }
        let ma_b9 = max_a.max(s.atk + 2);
        if go_cell(s, ce, sc, wd.f_base9, 5, 1, true, ma_b9, max_d, prot, false, need_kd, false, 15_000) {
            if s.get_block(wd.f_base9, 5, 1) == 331 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_KEYDOOR, true);
            }
            if s.floor as usize == wd.f_base9 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, true);
            }
            if s.floor as usize == wd.f_base9 {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, true);
            }
            if s.floor as usize == wd.f_mota6 {
                let _ = clear_path_to(s, wd, ce, sc, wd.f_mota6, door_x, 7, ClearOpts { allow_red: true, step_protect_items: safe_item_mask(s, max_a, max_d), max_enemy_dmg: 5000, ..Default::default() });
                let xs: &[usize] = if want_def { &[1, 2, 3, 4] } else { &[8, 9, 10, 11] };
                for &gy in &[10usize, 11] {
                    for &gx in xs {
                        if s.get_block(wd.f_mota6, gx, gy) != 0 {
                            let _ = clear_path_to(s, wd, ce, sc, wd.f_mota6, gx, gy, ClearOpts { step_protect_items: safe_item_mask(s, max_a, max_d), max_enemy_dmg: 5000, ..Default::default() });
                        }
                    }
                }
                let _ = goto_and_act(s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, true);
            }
        }
    };

    // =========================================================================
    // STAGE E: Grab FREE MOTA6 ATK (+16 ATK unless deferred to Stage J/K!) + base23/24 N354 (+3 AGI -> 19!) + ALL poisonBats @ D=971..971+dc!
    // =========================================================================
    if g.grab_mota6_atk && !g.late_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 1 && s.atk + 16 <= 928 {
        let dlim = 971 + s.def_critical;
        raid_mota6(&mut s, ce, sc, false, 928, dlim, all_healers);
    }
    if g.buy_shield4_at_pb && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 5 {
        let dc = s.def_critical;
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 928, 971 + dc, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
    }
    let pb_amax = g.atk_pb_target.clamp(890, 928);
    let pb_dmax = 971 + s.def_critical;
    // Drain EXP into B7F +3 LV (+10A/+10D) FIRST before spending gold on Stage E ATK/DEF!
    while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= 928 && s.def + 10 <= pb_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
    }
    // Sweep FREE reachable redGems (+20..+24 ATK = $1,200..$1,440 gold saved BEFORE E336!) BEFORE buying gold ATK in Stage E!
    // Keeps $1,200+ more gold for PRE_E336 D->1399 so EXP is preserved for +1..2 more B7F +3 LV (+50k..+65k HP FREE!)!
    if s.atk < pb_amax {
        let se_rg_prot = if g.defer_rw_sd { all_healers | bit(e_rw) } else { all_healers };
        sweep_safe_loot(&mut s, wd, ce, sc, pb_amax, pb_dmax, se_rg_prot, false, true, 1500);
    }
    // If defer_rw_sd deferred 12 optional Stage D redWizards (-168 dmg @ A=768 -> -84 dmg @ A>=805!),
    // sweep them AND any fodder behind them RIGHT HERE at A>=805 BEFORE tune_stats spends gold, then drain B7F +3 LV again (+4,032 HP FREE, 0 gold/LV loss!!)!
    if g.defer_rw_sd && s.atk >= 805 {
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_rw, pb_amax, pb_dmax, all_healers, true, true, true, 1500, false, |_, _, _| false);
        sweep_fodder(&mut s, wd, ce, sc, pb_amax, pb_dmax, all_healers, 1500, true, true);
        sweep_safe_loot(&mut s, wd, ce, sc, pb_amax, pb_dmax, all_healers, true, true, 1500);
        while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= 928 && s.def + 10 <= pb_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
    }
    let krk = needed_rks_now(&s);
    let pb_tune_amax = if pb_amax <= 891 { 891.max(s.atk) } else { 928 };
    let _ = tune_stats(&mut s, wd, ce, sc, pb_amax, pb_tune_amax, 971, pb_dmax, lv_goal_mid, 200, krk);
    if s.atk < pb_amax {
        let pb_a2 = 893.max(s.atk);
        let _ = tune_stats(&mut s, wd, ce, sc, pb_amax, pb_a2, 971, pb_dmax, lv_goal_mid, 200, krk);
    }
    if g.defer_rw_sd && s.atk >= 890 {
        let cur_ae_rw = pb_amax.max(s.atk);
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_rw, cur_ae_rw, pb_dmax, all_healers, true, true, true, 1500, false, |_, _, _| false);
    }

    // base23(10,7)&(8,7) poisonBats mandatorily block base23(1,1) -> base24(1,11) N354 (+3 AGI -> 19)!
    // NOTE: base23(3,7) RS MUST be killed in Stage E (it guards base23(3,5) greenKey!); in weak_rs_superchain, base20(8,10) & base21(10,11) 2x RS are spared for SC_W4!
    let b24_prot = all_healers & !bit(e_sr) & !bit(e_pb) & !bit(e_ps) & !bit(e_rs);
    let _ = go_cell(&mut s, ce, sc, wd.f_base23, 1, 1, false, 928, pb_dmax, b24_prot, false, false, false, 20_000);
    if s.floor as usize == wd.f_base24 {
        if go_cell(&mut s, ce, sc, wd.f_base24, 1, 11, true, 928, pb_dmax, b24_prot, false, false, false, 20_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 1, 11, MODE_AUTO, true);
        }
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 928, pb_dmax, b24_prot, false, false, false, 20_000);
    }
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    let _ = go_cell(&mut s, ce, sc, wd.f_base23, 3, 5, false, 928, pb_dmax, all_healers & !bit(e_pb), false, false, false, 15_000);
    log_stage!("AGI19_PB");

    // Unlock SHOP_DOOR (base14(7,11)) RIGHT HERE in Stage E (keeping base14(6,10) YK STRICTLY PROTECTED for WEAK #1!)
    // so we buy 4 keydoors BEFORE poisonBat sweep -> base21(1,4) PB heals -120,427 @ D=972 instead of -89,139 @ D=1102 (+125,152 HP FREE!!)!
    if s.get_block(wd.f_base21, 2, 9) == 331 && (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 {
        if s.items[IT_RED_KEY] < 1 {
            for &(rx, ry) in &[(2usize, 8usize), (2, 9), (2, 10)] {
                if s.get_block(wd.f_base20, rx, ry) == 23 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, 928, pb_dmax, all_healers, false, false, false, 15_000);
                }
            }
        }
        if s.get_block(wd.f_base14, 6, 9) == 19 && s.items[IT_RED_KEY] >= 1 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base14, 6, 9, false, 928, pb_dmax, all_healers, true, false, false, 15_000);
        }
        if go_cell(&mut s, ce, sc, wd.f_base14, 7, 11, true, 928, pb_dmax, all_healers, false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, true);
            if s.active_shop == SHOP_DOOR as u8 { let _ = s.apply_shop_choice(SHOP_DOOR as u8, 1); }
        }
    }
    // Ensure 4 keydoors BEFORE poisonBat sweep so base21(1,4) PB behind 4 walldoors is swept @ D=972 (+125,152 HP FREE)!
    if s.get_block(wd.f_base21, 2, 9) == 331 && (s.shops_visited & (1u8 << SHOP_DOOR)) != 0 {
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 4);
    }
    let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
    // Grab base20(2,8..10) RKs & kill base17(2,1)+(3,3) steelRocks BEFORE poisonBat sweep (ZERO poison steps!)
    if g.defer_ps_to_1341 && !s.poison {
        for &(rx, ry) in &[(2usize, 8usize), (2, 9), (2, 10)] {
            if s.get_block(wd.f_base20, rx, ry) == 23 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, 928, pb_dmax, all_healers, false, false, false, 15_000);
            }
        }
        for &(sx, sy) in &[(2usize, 1usize), (3, 3)] {
            if s.get_block(wd.f_base17, sx, sy) != 0 {
                if go_cell(&mut s, ce, sc, wd.f_base17, sx, sy, true, 928, pb_dmax, all_healers & !bit(e_sr), false, false, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, sx, sy, MODE_AUTO, true);
                }
            }
        }
        // Sweep ALL safe steelRocks RIGHT HERE while !s.poison (eliminates ~120 poison steps in Stage F = +2,400 HP FREE!)
        // Keep max_d = s.def so blueGem pickup never shifts Stage E/F DEF mod-3 alignment!
        let (cur_ae_sr, cur_de_sr) = (s.atk, s.def);
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_sr, cur_ae_sr, cur_de_sr, all_healers & !bit(e_sr), true, true, true, 1500, false, |f, x, _| f == wd.f_base24 && x >= 2);
        let se_pre_a = 891.max(s.atk);
        sweep_safe_loot(&mut s, wd, ce, sc, se_pre_a, pb_dmax, all_healers, true, true, 8000);
    }
    // First sweep poisonBats WITHOUT killing any optional poisonSkeletons!
    let k_pb1 = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_pb, 928, pb_dmax, all_healers & !bit(e_pb), true, true, true, true, 15_000, false, |f, _, _| f == wd.f_base24);
    // Note: base22(2,6) is PZ (Stage F), NOT PB! Only kill base22(2,7) in Stage E when !defer_ps_to_1341.
    if !g.defer_ps_to_1341 && s.get_block(wd.f_base22, 2, 6) != 0 && s.get_block(wd.f_base22, 2, 7) != 0 {
        if go_cell(&mut s, ce, sc, wd.f_base22, 2, 7, true, 928, pb_dmax, all_healers & !bit(e_pb) & !bit(e_ps), false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 2, 7, MODE_AUTO, true);
        }
    }
    let k_pb = k_pb1 + sweep_enemy_type_ex(&mut s, wd, ce, sc, e_pb, 928, pb_dmax, all_healers & !bit(e_pb) & !bit(e_ps), true, true, true, true, 15_000, false, |f, _, _| f == wd.f_base24);
    // Grab ONLY base23(7,9) RK while poisoned; DEFER base20(6,8..10) RK to WEAK #1 trigger at D=1204 (-125 vs -724 = +2,396 HP!)
    // and DEFER base22(1,1) RK to Stage F/POST_E336 (D=1108/-365 or D=1399/+105!) when defer_ps_to_1341==true!
    if s.get_block(wd.f_base23, 7, 9) == 23 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base23, 7, 9, false, 928, pb_dmax, all_healers & !bit(e_sr) & !bit(e_ps), false, false, false, 15_000);
    }
    if !g.defer_ps_to_1341 {
        for &(rx, ry) in &[(6usize, 8usize), (6, 9), (6, 10)] {
            if s.get_block(wd.f_base20, rx, ry) == 23 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, 928, pb_dmax, all_healers & !bit(e_ps), false, false, false, 15_000);
            }
        }
        if s.get_block(wd.f_base22, 1, 1) == 23 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 1, false, 928, pb_dmax, all_healers & !bit(e_sr) & !bit(e_ps), false, false, false, 15_000);
        }
    }
    if s.poison && !g.defer_ps_to_1341 {
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_ps, 928, pb_dmax, all_healers & !bit(e_ps), true, true, true, 10_000, false, |f, x, y| {
            (f == wd.f_base20 && x == 5) || (f == wd.f_base23 && x == 10 && y == 1)
        });
    }
    // When defer_ps_to_1341==true: KEEP s.poison active straight into Stage F so Stage F's mandatory base22(2,7) & min-EXP PSs
    // are killed at D=1108 (-365 vs -724 = +5,744 HP FREE!) with ZERO weakWines!
    let keep_ps_into_f = g.defer_ps_to_1341 && s.poison;
    if s.poison && !keep_ps_into_f { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    if !keep_ps_into_f {
        for &(rx, ry) in &[(2usize, 8usize), (2, 9), (2, 10)] {
            if s.get_block(wd.f_base20, rx, ry) == 23 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, 928, pb_dmax, all_healers, false, false, false, 15_000);
            }
        }
        // Kill base17(2,1) AND base17(3,3) steelRocks AFTER cure_poison (ZERO poison steps!) so WEAK #2 (live A=528) walks straight to base17(1,4) redKnight (+156k HP!)
        for &(sx, sy) in &[(2usize, 1usize), (3, 3)] {
            if s.get_block(wd.f_base17, sx, sy) != 0 {
                if go_cell(&mut s, ce, sc, wd.f_base17, sx, sy, true, 928, pb_dmax, all_healers & !bit(e_sr), false, false, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, sx, sy, MODE_AUTO, true);
                }
            }
        }
        let b20_10_9_prot = if g.weak_rs_superchain { all_healers & !bit(e_pb) } else { all_healers & !bit(e_pb) & !bit(e_rs) };
        let _ = go_cell(&mut s, ce, sc, wd.f_base20, 10, 9, false, 928, pb_dmax, b20_10_9_prot, false, false, false, 15_000);
        if !g.defer_ps_to_1341 && s.get_block(wd.f_base22, 1, 1) == 23 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 3, false, 928, pb_dmax, all_healers & !bit(e_ps), false, false, false, 15_000);
            if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
            let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 1, false, 928, pb_dmax, all_healers & !bit(e_sr) & !bit(e_ps), false, false, false, 15_000);
            if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        }
        // Sweep Stage E loot capped at A<=891 so Stage F has maximum B7F +3 LV headroom under 931!
        let se_max_a = 891.max(s.atk);
        sweep_safe_loot(&mut s, wd, ce, sc, se_max_a, pb_dmax, all_healers, true, true, 8000);
    }
    if verbose { eprintln!("    -> poisonBat swept @ D={}: {}", s.def, k_pb); }
    log_stage!("POST_PB");

    // =========================================================================
    // STAGE F: Grab shield2 (+25 FREE DEF, dc: 20->15!) + poisonZombie Tier (A<=930 EXACT, D=1083..1083+dc) + base21(1,4) PB!
    // =========================================================================
    if !g.grab_shield2_late && s.get_block(wd.f_main17, 6, 11) == 38 && s.def + 25 <= 1083 + s.def_critical - 5 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 6, 11, false, 930, 1098, all_healers, false, false, false, 15_000);
    }
    let pz_dmax = 1083 + s.def_critical;
    let pz_dhi = (1083 + s.def_critical).max(1083);
    // Sweep ALL safe steelRocks (-1,021 heal + +14 EXP each!) & cheap fodder BEFORE Stage F B7F +3 LV so E >= 570 (3x190 -> LV=68) or >= 760 (4x190 -> LV=71)!
    if !s.poison {
        let cur_af = s.atk;
        let _ = sweep_enemy_type(&mut s, wd, ce, sc, e_sr, cur_af, pz_dmax, all_healers & !bit(e_sr), true, true, true, 1500, false, |f, x, _| f == wd.f_base24 && x >= 2);
        if s.exp < 760 {
            sweep_fodder(&mut s, wd, ce, sc, cur_af, pz_dmax, all_healers & !bit(e_sr), 1500, true, true);
        }
    }
    if verbose { eprintln!("    -> [Stage F pre-LV] LV={} A={} D={} $={} E={}", s.lv, s.atk, s.def, s.money, s.exp); }
    // If Stage F EXP is just short of 760 (4x190 -> A=891+40=931 with ZERO gold ATK!)
    // OR short of 570 (3x190 when defer_ps_to_1341), push D -> pz_dhi (1108/1113, HALF PS dmg -365 vs -722!) and kill ONLY the exact minimum PSs!
    // Count reachable weakWines before killing any optional PS in Stage F (NEVER drop below 3 reserved for WEAK #1, redKing, WEAK #2!)
    let count_ww = |st: &GameState| -> usize {
        let mut c = 0usize;
        for f in 0..NUM_FLOORS {
            if ((st.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            let base = f * FLOOR_CELLS;
            for ci in 0..FLOOR_CELLS { if st.get_block_cell(base + ci) == 59 { c += 1; } }
        }
        c
    };
    // When defer_ps_to_1341 && s.poison (carried from Stage E -> ZERO weakWines!):
    // Tune D -> pz_dhi (1108!) with 0 steps (quickShop!), kill mandatory base22(2,7) PS (-365 vs -724 = +1,436 HP!),
    // then kill ONLY the minimum Stage F PSs (+base22(1,2) SR = +29 EXP for 1 PS!) to reach 570 EXP -> 3x B7F +3 LV!
    if g.defer_ps_to_1341 && s.poison {
        let (cur_af_ps0, clv_ps0) = (s.atk, s.lv);
        let krk_ps0 = needed_rks_now(&s);
        // Reserve 3*10 = 30 DEF headroom under pz_dmax (1108) -> tune D to pz_dmax - 30 = 1078? No!
        // WAIT: B7F +3 LV adds +10D each! If we tune D -> 1078 first, 3x B7F adds +30D -> 1108!
        // At D=1078, PS dmg is -413 (still +311 better than -724!!); OR buy 2x B7F first (380 EXP, LV 59->65, D+20, A+20),
        // then tune D -> pz_dmax - 10 = 1098 (PS dmg = -381, +343 better than -724!), leaving EXACT +10D/+10A headroom for the 3rd B7F!
        // Batch ALL B7F +3 LV buys into ONE single walk to base7 (game forbids quickShop while poisoned — saves ~150 ping-pong poison steps = +3,000 HP FREE!)
        let mut n_b7f_batch = 0usize;
        {
            let (mut sim_lv, mut sim_e, mut sim_a, mut sim_d) = (s.lv, s.exp, s.atk, s.def);
            while sim_lv < lv_goal_mid && sim_e >= 190 && sim_a + 10 <= 921 && sim_d + 10 <= pz_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                sim_lv += 3; sim_e -= 190; sim_a += 10; sim_d += 10;
                n_b7f_batch += 1;
            }
        }
        if n_b7f_batch > 0 {
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_B7F, &vec![0i8; n_b7f_batch]);
        }
        let need_more_lv = (68 - s.lv).max(0);
        let b7f_left = (need_more_lv + 2) / 3;
        let ps_d_cap = (pz_dmax - b7f_left * 10).max(s.def);
        // CRITICAL: NEVER stop at ps_d_cap - 1 (e.g. 1097 -> +10 = 1107, 1 short of 1108 = -8k HP on PZs!).
        // If (ps_d_cap - s.def) % 3 == 0, hit ps_d_cap EXACT (1098 -> 1108); else cap at ps_d_cap - 2 (1096 -> 1106 + blueGem = 1108 EXACT!)
        let ps_d_hi = if (ps_d_cap - s.def) % 3 == 0 { ps_d_cap } else { (ps_d_cap - 2).max(s.def) };
        let ps_d_lo = (ps_d_hi - 2).max(s.def);
        let (ca_p, clv_p) = (s.atk, s.lv);
        // Batch ALL B5F DEF buys into ONE walk to base5 and ALL 3F DEF buys into ONE walk to main3 (exact same gold cost, ~140 fewer poison steps = +2,800 HP FREE!)
        {
            let (mut sim_d, mut sim_m, mut sim_3, mut sim_b) = (s.def, s.money, s.shop_3f_times, s.shop_b5f_times);
            let (mut n_b5, mut n_3f) = (0usize, 0usize);
            while sim_d < ps_d_lo {
                let c3 = 20 + sim_3;
                let cb = 50 + 2 * sim_b;
                let can_b5 = sim_d + 6 <= ps_d_hi && (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
                let can_3f = sim_d + 3 <= ps_d_hi && (s.shops_visited & (1u8 << SHOP_3F)) != 0;
                let prefer_b5 = can_b5 && (!can_3f || cb <= 2 * c3 + 1);
                if prefer_b5 && sim_m >= cb + 200 {
                    sim_m -= cb; sim_b += 1; sim_d += 6; n_b5 += 1;
                } else if can_3f && sim_m >= c3 + 200 {
                    sim_m -= c3; sim_3 += 1; sim_d += 3; n_3f += 1;
                } else if can_b5 && sim_m >= cb + 200 {
                    sim_m -= cb; sim_b += 1; sim_d += 6; n_b5 += 1;
                } else {
                    break;
                }
            }
            if n_b5 > 0 { let _ = shop_action(&mut s, wd, ce, sc, SHOP_B5F, &vec![2i8; n_b5]); }
            if n_3f > 0 { let _ = shop_action(&mut s, wd, ce, sc, SHOP_3F, &vec![2i8; n_3f]); }
            let _ = (clv_p, krk_ps0);
        }
        // 1. Kill mandatory base22(2,7) PS (opens base22(2,6) PZ & base22(1,10) DK!)
        if s.get_block(wd.f_base22, 2, 7) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_base22, 2, 7, true, ca_p, ps_d_cap, all_healers & !bit(e_ps), false, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 2, 7, MODE_AUTO, true);
            }
        }
        // 2. If still need EXP for the remaining B7F +3 LV (LV -> 68), kill base22(2,5) PS + base22(1,2) SR (+29 EXP for 1 PS!) first, then min optional base22 PSs!
        let exp_need_f = b7f_left * 190;
        let b22_sr_amax = 921.max(ca_p);
        if s.exp < exp_need_f && s.get_block(wd.f_base22, 2, 5) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_base22, 2, 5, true, b22_sr_amax, ps_d_cap, all_healers & !bit(e_ps), false, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 2, 5, MODE_AUTO, true);
            }
            if s.get_block(wd.f_base22, 1, 2) != 0 {
                if go_cell(&mut s, ce, sc, wd.f_base22, 1, 2, true, b22_sr_amax, ps_d_cap, all_healers & !bit(e_sr), false, false, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 1, 2, MODE_AUTO, true);
                }
            }
            if s.get_block(wd.f_base22, 1, 1) == 23 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 1, false, b22_sr_amax, ps_d_cap, all_healers & !bit(e_sr), false, false, false, 15_000);
            }
        }
        for &(pf, px, py) in &[
            (wd.f_base22, 8usize, 9usize),
            (wd.f_base22, 8, 11),
            (wd.f_base22, 8, 2),
        ] {
            if s.exp >= exp_need_f { break; }
            if s.get_block(pf, px, py) != 0 {
                if go_cell(&mut s, ce, sc, pf, px, py, true, ca_p, ps_d_cap, all_healers & !bit(e_ps), false, false, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, pf, px, py, MODE_AUTO, true);
                }
            }
        }
        // Cure poison IMMEDIATELY after Stage F's 3-4 base22 PS kills so redGem/blueGem/base23(3,3) walks take ZERO poison steps (+4,000..+5,000 HP FREE!)
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
        let _ = (cur_af_ps0, clv_ps0);
    }
    let sf_lv_target: i32 = if s.atk + 40 <= 931 && s.exp >= 680 && s.exp < 760 {
        760
    } else if g.defer_ps_to_1341 && g.stage_f_ps_for_lv68 && !s.poison && s.exp >= 480 && s.exp < 570 {
        570
    } else {
        0
    };
    if sf_lv_target > 0 && count_ww(&s) >= 4 {
        let (cur_af_ps, clv_ps) = (s.atk, s.lv);
        let krk_ps = needed_rks_now(&s);
        let _ = tune_stats_ex(&mut s, wd, ce, sc, cur_af_ps, cur_af_ps, pz_dhi - 2, pz_dmax, clv_ps, 200, krk_ps, false);
        for &(pf, px, py) in &[
            (wd.f_base22, 7usize, 1usize),
            (wd.f_base20, 5, 10),
            (wd.f_base22, 8, 2),
            (wd.f_base22, 8, 11),
            (wd.f_base22, 8, 9),
            (wd.f_base22, 2, 5),
        ] {
            if s.exp >= sf_lv_target || count_ww(&s) < 4 { break; }
            if s.get_block(pf, px, py) != 0 {
                if go_cell(&mut s, ce, sc, pf, px, py, true, cur_af_ps, pz_dmax, all_healers & !bit(e_ps), false, false, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, pf, px, py, MODE_AUTO, true);
                }
                if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
            }
        }
    }
    // When !early_gg23_at_1083: poisonZombie (def=951) heals IDENTICALLY at A=921! Keep A<=921 (891 + 3*10 = 921 EXACT!) during PZ sweep
    // so the +128 EXP from 8x PZ funds a 4th B7F +3 LV (A: 921->931, LV: 68->71, +10A/+10D FREE & +$600 gold saved for PRE_E336!!)!
    // NOTE: PZ(def=951), DK(def=930), redKing, and E336(def=930) ALL give 100% identical max heal at A=931,
    // AND A=931 saves +1,887 raw (+7,548 HP!) on MOTA10 blackMagician AND lets base22(1,9) redGem be grabbed cleanly!
    // When g.b15_split_c==true (atk_e336_930 mode!): cap A at 930 (not 931!) so sword5 -> 980 -> weak_atk=490 -> Stage K lands on A=1048 EXACT (+1 DEF = +14,243 HP!)
    let sf_a_top = if g.b15_split_c { 930 } else { 931 };
    let pz_amax_pre = if !g.early_gg23_at_1083 { 921 } else { sf_a_top };
    // Drain ALL EXP into B7F +3 LV (+10A/+10D) FIRST while A + 10 <= pz_amax_pre & D + 10 <= pz_dmax!
    while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= pz_amax_pre && s.def + 10 <= pz_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
    }
    let krk = needed_rks_now(&s);
    // Use max_a = pz_amax_pre so Stage F lands cleanly and ZERO 7F +1 ATK waste (+2 FREE D_vamp!)
    let _ = tune_stats(&mut s, wd, ce, sc, 915.min(pz_amax_pre), pz_amax_pre, if g.early_gg23_at_1083 { pz_dhi } else { 1083 }, pz_dmax, lv_goal_mid, 200, krk);
    // Grab base22(1,9) redGem (+2 ATK) BEFORE hitting A=sf_a_top so base22(1,10) darkKnight is NEVER walled off by redGem protection!
    if s.get_block(wd.f_base22, 1, 9) == 27 && s.atk + 2 <= sf_a_top {
        let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 9, false, sf_a_top, pz_dmax, all_healers & !bit(e_ps), false, false, false, 15_000);
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    }
    // Align A to sf_a_top EXACT mod-3 using FREE redGems (+2 each!) before calling tune_stats(sf_a_top, sf_a_top, ...)
    if g.early_gg23_at_1083 && s.atk < sf_a_top {
        for _ in 0..2 {
            if (sf_a_top - s.atk) % 3 == 0 || s.atk + 2 > sf_a_top { break; }
            let mut tbits = [0u64; 151];
            let mut any = false;
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                for ci in 0..FLOOR_CELLS {
                    let c = f * FLOOR_CELLS + ci;
                    if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); any = true; }
                }
            }
            if !any { break; }
            let o_rg = ClearOpts { protected_mask: all_healers & !bit(e_ps), step_protect_items: safe_item_mask(&s, s.atk + 2, pz_dmax), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 8000, hard_protect: true, ..Default::default() };
            let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) else { break; };
            let (hf, hx, hy) = unpack_cell(hit);
            if !clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg) { break; }
            if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        }
    }
    if g.early_gg23_at_1083 && s.get_block(wd.f_base23, 3, 3) == 29 {
        let krk = needed_rks_now(&s);
        let _ = tune_stats_ex(&mut s, wd, ce, sc, sf_a_top, sf_a_top, pz_dhi, pz_dmax, lv_goal_mid, 200, krk, false);
        if s.atk < 930 { let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, sf_a_top, pz_dhi, pz_dmax, lv_goal_mid, 200, krk, false); }
        // Fix exact +2 DEF gap (e.g. D=1106 vs 1108 -> +7,212 HP on base23(3,2) DK!) via 1 free reachable blueGem!
        if s.def + 2 <= pz_dmax {
            let mut tbits = [0u64; 151];
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                for ci in 0..FLOOR_CELLS {
                    let c = f * FLOOR_CELLS + ci;
                    if s.get_block_cell(c) == 28 { tbits[c >> 6] |= 1u64 << (c & 63); }
                }
            }
            let o_bg = ClearOpts { protected_mask: all_healers, step_protect_items: safe_item_mask(&s, s.atk, pz_dmax), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 2000, hard_protect: true, ..Default::default() };
            if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_bg) {
                let (hf, hx, hy) = unpack_cell(hit);
                let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_bg);
            }
        }
        let _ = go_cell(&mut s, ce, sc, wd.f_base23, 3, 3, false, 931, pz_dmax, all_healers & !bit(e_dk) & !bit(e_so), false, false, false, 20_000);
    }
    // Sweep poisonZombies with e_ps PROTECTED first (explicitly kill ONLY base22(7,1) PS for (8,1) PZ — spares (8,9),(8,11),(2,5),(8,2) for D>=1399 = +105 each!)
    if s.get_block(wd.f_base22, 8, 1) != 0 && s.get_block(wd.f_base22, 7, 1) != 0 {
        if go_cell(&mut s, ce, sc, wd.f_base22, 7, 1, true, pz_amax_pre, pz_dmax, all_healers & !bit(e_ps), false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 7, 1, MODE_AUTO, true);
        }
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    }
    let k_pz1 = sweep_enemy_type(&mut s, wd, ce, sc, e_pz, pz_amax_pre, pz_dmax, all_healers & !bit(e_pz), true, true, true, 15_000, false, |f, _, _| f == wd.f_base24);
    let k_pz = k_pz1 + sweep_enemy_type(&mut s, wd, ce, sc, e_pz, pz_amax_pre, pz_dmax, all_healers & !bit(e_pz) & !bit(e_ps), true, true, true, 15_000, false, |f, _, _| f == wd.f_base24);
    let k_pb_late = sweep_enemy_type(&mut s, wd, ce, sc, e_pb, pz_amax_pre, pz_dmax, all_healers & !bit(e_pb), true, true, true, 15_000, false, |f, _, _| f == wd.f_base24);
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    // BREAKTHROUGH (dc=25..30!): Cure poison FIRST, then at D=1108..1113 (1083+dc EXACT!), clear base24(2,6) DK + (3,6),(4,6) 2x PZ (POISONS!) + (5,6),(6,6) 2x PS (NO WEAK!) + (7,6),(8,6) 2x PB RIGHT HERE in Stage F!
    // Gains +39,668 on 2x PZ for only -3,560..-8,010 on DK & -24,503 on SO = +28,800..+46,600 HP NET FREE, and leaves row 6 100% clear for Stage H redKing!
    if g.b24_early_dk_at_pb && s.def_critical >= 25 && s.def >= 1106 && s.def <= pz_dmax && s.atk >= 930 && s.get_block(wd.f_base24, 2, 6) != 0 {
        if s.def < pz_dmax {
            let krk_b24 = needed_rks_now(&s);
            let ca_b24 = s.atk;
            let _ = tune_stats_ex(&mut s, wd, ce, sc, ca_b24, 931, pz_dmax, pz_dmax, lv_goal_mid, 200, krk_b24, false);
        }
        // Fix exact +2 DEF gap (e.g. D=1106 vs 1108 where 3F +3 overshoots -> +14,332 HP!): grab 1 free reachable blueGem!
        if s.def + 2 <= pz_dmax {
            let mut tbits = [0u64; 151];
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                for ci in 0..FLOOR_CELLS {
                    let c = f * FLOOR_CELLS + ci;
                    if s.get_block_cell(c) == 28 { tbits[c >> 6] |= 1u64 << (c & 63); }
                }
            }
            let o_bg = ClearOpts { protected_mask: all_healers, step_protect_items: safe_item_mask(&s, s.atk, pz_dmax), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 2000, hard_protect: true, ..Default::default() };
            if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_bg) {
                let (hf, hx, hy) = unpack_cell(hit);
                let _ = clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_bg);
            }
        }
        let b24_f_prot = all_healers & !bit(e_dk) & !bit(e_so) & !bit(e_pz) & !bit(e_ps) & !bit(e_pb) & !bit(e_sr);
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 8, 6, false, 931, pz_dmax, b24_f_prot, false, false, false, 20_000);
        if s.floor as usize == wd.f_base24 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, pz_dmax, b24_f_prot, false, false, false, 20_000);
        }
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        if verbose { eprintln!("    -> [Stage F b24] D={}({}) b24_dk={} b24_pb8={}", s.def, s.def_critical, s.get_block(wd.f_base24, 2, 6), s.get_block(wd.f_base24, 8, 6)); }
    }
    // NOW drain 4th B7F +3 LV (A: 920->930, LV: 68->71!) from the +128 EXP just earned by 8x PZ!
    while s.lv < lv_goal_mid && s.exp >= 190 && s.atk + 10 <= 931 && s.def + 10 <= 1118 + s.def_critical && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
    }
    sweep_safe_loot(&mut s, wd, ce, sc, 931, pz_dmax, all_healers, true, true, 8000);
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    if verbose { eprintln!("    -> poisonZombie swept @ D={}, AGI={}: {} (+{} late PB)", s.def, s.agi, k_pz, k_pb_late); }
    log_stage!("POST_PZ");

    // =========================================================================
    // STAGE G: darkKnight Tier (A=930 EXACT, D=1118..1118+dc, AGI=20) — SINGLE-HIT ONLY (PRESERVE REBIRTH SOLDIERS!)
    // =========================================================================
    // Ensure SHOP_DOOR is unlocked BEFORE Stage G if kd < 4 so ALL 8 darkKnights (incl. base23 walldoors!) are reached!
    if s.items[IT_KEYDOOR] < 4 && (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 {
        if s.get_block(wd.f_base14, 6, 9) == 19 && s.items[IT_RED_KEY] >= 5 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base14, 6, 9, false, 930, 1138, all_healers, true, false, false, 15_000);
        }
        if go_cell(&mut s, ce, sc, wd.f_base14, 7, 11, true, 930, 1138, all_healers & !bit(e_yk), true, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, true);
            if s.active_shop == SHOP_DOOR as u8 { let _ = s.apply_shop_choice(SHOP_DOOR as u8, 1); }
        }
    }
    let dk_dmax = 1118 + s.def_critical;
    let _ = ensure_keydoor(&mut s, wd, ce, sc, 4);
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
    let krk = needed_rks_now(&s);
    let _ = tune_stats(&mut s, wd, ce, sc, 930, 931, 1118, dk_dmax, lv_goal_mid, 200, krk);
    if s.get_block(wd.f_base23, 3, 3) == 29 && g.early_gg23_at_1083 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base23, 3, 3, false, 931, dk_dmax, all_healers & !bit(e_dk) & !bit(e_so), false, false, false, 20_000);
    }
    // Also explicitly hit base24(2,6) darkKnight @ D=1118..1138 with e_ps PROTECTED (base22(2,7) already opened (1,10) DK!)
    let mut k_dk = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_dk, 931, dk_dmax, all_healers & !bit(e_dk), true, true, true, true, 15_000, g.weak_sweep1_soldiers, |_, _, _| false);
    k_dk += sweep_enemy_type_ex(&mut s, wd, ce, sc, e_dk, 931, dk_dmax, all_healers & !bit(e_dk) & !bit(e_ps), true, true, true, true, 15_000, g.weak_sweep1_soldiers, |_, _, _| false);
    if s.get_block(wd.f_base24, 2, 6) != 0 && s.def >= 1118 && s.def <= dk_dmax {
        if go_cell(&mut s, ce, sc, wd.f_base24, 2, 6, true, 931, dk_dmax, all_healers & !bit(e_dk) & !bit(e_ps) & !bit(e_sr), false, false, false, 15_000) {
            if goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 2, 6, MODE_AUTO, true) { k_dk += 1; }
        }
    }
    if s.floor as usize == wd.f_base24 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, dk_dmax, all_healers, false, false, false, 15_000);
    }
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    if verbose { eprintln!("    -> darkKnight single-hit swept @ D={}, AGI={}: {}", s.def, s.agi, k_dk); }
    log_stage!("POST_DK");

    // Helper: MOTA10 (blackMagician -> shield5 +50 DEF, -5 dc)
    let raid_mota10_now = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, max_a: i32, max_d: i32| {
        if g.skip_mota10 || !s.flag_10f || s.get_block(wd.f_mota10, 6, 1) != 44 || s.items[IT_RED_KEY] < 2 { return; }
        // If blackMagician(6,4) is still alive, main10's 7 walldoors are still closed (need 7 KD + 7 YK); if already dead, path is open (0 KD/YK)!
        let m10_unopened = s.get_block(wd.f_mota10, 6, 4) != 0;
        let need_kd_m10: i16 = if m10_unopened { 7 } else { 0 };
        let need_yk_m10: i16 = if m10_unopened { 7 } else { 0 };
        if need_kd_m10 > 0 { let _ = ensure_keydoor(s, wd, ce, sc, need_kd_m10); }
        if need_yk_m10 > 0 { let _ = ensure_keys(s, wd, ce, sc, need_yk_m10, 0); }
        if s.items[IT_KEYDOOR] >= need_kd_m10 && s.items[IT_YELLOW_KEY] >= need_yk_m10 {
            if go_cell(s, ce, sc, wd.f_main10, 1, 1, true, max_a, max_d, all_healers, false, true, false, 20_000) {
                if s.get_block(wd.f_main10, 1, 1) == 330 {
                    let _ = goto_and_act(s, wd, ce, sc, wd.f_main10, 1, 1, MODE_KEYDOOR, true);
                }
                let _ = goto_and_act(s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                if s.floor as usize == wd.f_mota10 {
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 80_000, ..Default::default() });
                    let _ = goto_and_act(s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                    let _ = clear_path_to(s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                }
            }
        }
    };

    // =========================================================================
    // STAGE H..J (BRANCH 1): WEAK SUPER-CHAIN!
    // Kill base24 2x PZ + 2x PB (+optional redKing if dtrig>=1200) -> Kill E336 @ (A_tr, D_tr) & LEAVE sword5 ->
    // Kill MOTA10 blackMagician & LEAVE shield5 -> TRIGGER WEAK -> sweep SO/YK -> RK -> b21(11,8) WG ->
    // Grab sword5 (+120) + shield5 (+50) + shield4 (+40) + shield2 (+25) + MOTA6 + b23(3,3) GG (+1 AGI -> live AGI=11!) ->
    // SWEEP base20(8,10) & base21(8,11) 2x redSwordsman @ live(621, 894) (+341,946 raw = +1,367,784 HP!) -> CURE WEAK -> VAMP!
    // =========================================================================
    if g.weak_rs_superchain {
        let sc_dtrig = g.weak_rs_dtrig.clamp(1118, 1222);
        let sc_atrig = g.weak_rs_atrig.clamp(935, 995);
        // Step SC1: Clear base24(3,6),(4,6) 2x PZ & (7,6),(8,6) 2x PB at A=930, D=1118..1138 (+334k raw!) if not already done in Stage F!
        let b24_sc_prot = all_healers & !bit(e_dk) & !bit(e_so) & !bit(e_pz) & !bit(e_ps) & !bit(e_pb) & !bit(e_sr);
        if s.get_block(wd.f_base24, 8, 6) != 0 {
            let _ = go_cell(&mut s, ce, sc, wd.f_base24, 8, 6, false, 931, dk_dmax, b24_sc_prot, false, false, false, 20_000);
            let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, dk_dmax, b24_sc_prot, false, false, false, 20_000);
        }
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        // Step SC1b: If sc_dtrig >= 1134, kill base24(10,6) redKing (-7,452..-69,003!) at A=930..931, D=sc_dtrig BEFORE raising A!
        if sc_dtrig >= 1134 && s.get_block(wd.f_base24, 10, 6) != 0 {
            let krk = needed_rks_now(&s);
            let rk_t_dmax = (1200 + s.def_critical).min(sc_dtrig);
            let _ = tune_stats(&mut s, wd, ce, sc, 930, 931, sc_dtrig.min(rk_t_dmax), rk_t_dmax, lv_goal_mid, 1250, krk);
            let rk_sc_dlim = (1200 + s.def_critical).min(sc_dtrig);
            if go_cell(&mut s, ce, sc, wd.f_base24, 10, 6, true, 931, rk_sc_dlim, all_healers & !bit(e_kg), false, false, false, 20_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 10, 6, MODE_AUTO, true);
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, rk_sc_dlim, all_healers, false, false, false, 20_000);
            }
            if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        }
        // Step SC2: Ensure 4 greenKeys + SHOP_DOOR unlocked BEFORE killing E336 & blackMagician!
        if s.items[IT_GREEN_KEY] < 4 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 2, 3);
            let d_gk1 = sc_dtrig.max(s.def);
            if s.get_block(wd.f_main11, 1, 7) == 24 { let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 7, false, 931, d_gk1, all_healers, true, false, false, 15_000); }
            let d_gk2 = sc_dtrig.max(s.def);
            if s.get_block(wd.f_main19, 2, 11) == 24 { let _ = go_cell(&mut s, ce, sc, wd.f_main19, 2, 11, false, 931, d_gk2, all_healers, false, false, false, 15_000); }
        }
        if (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 {
            let d_sd1 = sc_dtrig.max(s.def);
            if s.get_block(wd.f_base14, 6, 9) == 19 && s.items[IT_RED_KEY] >= 5 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base14, 6, 9, false, 931, d_sd1, all_healers & !bit(e_yk), true, false, false, 15_000);
            }
            let d_sd2 = sc_dtrig.max(s.def);
            if go_cell(&mut s, ce, sc, wd.f_base14, 7, 11, true, 931, d_sd2, all_healers & !bit(e_yk), true, false, false, 15_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, true);
                if s.active_shop == SHOP_DOOR as u8 { let _ = s.apply_shop_choice(SHOP_DOOR as u8, 1); }
            }
        }
        // Step SC3: Tune A -> sc_atrig (935..995), D -> sc_dtrig (1118..1222), keeping 2 RK (MOTA9) + 2 RK (MOTA10) + 3 RK (shield4) + 1/2 RK (MOTA6)!
        let krk_sc = 4
            + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
            + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
            + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
        let cur_d_sc = s.def.max(sc_dtrig);
        let _ = tune_stats(&mut s, wd, ce, sc, sc_atrig, sc_atrig + 3, cur_d_sc, cur_d_sc + 2, lv_goal_mid, 1250, krk_sc);
        let d_tr_lim = s.def;
        let a_tr_lim = s.atk;
        // Kill E336 at MOTA9(6,6) AND LEAVE sword5 (43) UNTOUCHED ON THE FLOOR!
        if s.items[IT_GREEN_KEY] >= 4 && s.get_block(wd.f_mota9, 6, 6) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_base22, 11, 1, false, a_tr_lim, d_tr_lim, all_healers, false, false, true, 25_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 11, 1, MODE_AUTO, true);
                if s.floor as usize == wd.f_mota9 {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota9, 6, 6, MODE_AUTO, true);
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota9, 6, 11, MODE_AUTO, true);
                    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
                }
            }
        }
        // Kill MOTA10(6,4) blackMagician AND LEAVE shield5 (44) UNTOUCHED ON THE FLOOR! (Picked up WHILE WEAK for +50 live DEF!)
        if !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 4) != 0 {
            let _ = ensure_keydoor(&mut s, wd, ce, sc, 7);
            let _ = ensure_keys(&mut s, wd, ce, sc, 8, 0);
            if s.items[IT_KEYDOOR] >= 7 && go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, a_tr_lim, d_tr_lim, all_healers, false, true, false, 20_000) {
                if s.get_block(wd.f_main10, 1, 1) == 330 { let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_KEYDOOR, true); }
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                if s.floor as usize == wd.f_mota10 {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 4, MODE_AUTO, true);
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                }
            }
        }
        log_stage!("SC_PRE_WK");
        // Step SC4: TRIGGER WEAK! Everything picked up now counts 100% toward live AND 100% toward cured!
        if trigger_weak_on_ps(&mut s, wd, ce, sc, e_ps, a_tr_lim, d_tr_lim, all_healers) {
            if verbose {
                eprintln!("    -> [SC_WEAK] triggered! live(A={},D={},AGI={},dc={}) weak({},{},{})", s.atk, s.def, s.agi, s.def_critical, s.weak_atk, s.weak_def, s.weak_agi);
            }
            // Phase W1: FIRST raise live D -> 602..602+dc (using shield3 +7 / shield1 +13 if D_live < 602!),
            // THEN grab base23(3,3) greenGem (+1 AGI -> live AGI=11!) killing base23(3,2) SO @ full -24,503,
            // THEN sweep ALL remaining rebirth soldiers & spared yellowKings @ live AGI=11 (-25,298 / -21,245!!)!
            if s.def < 602 && s.get_block(wd.f_main6, 1, 1) == 40 && s.def + 7 <= 602 + (s.def_critical - 5).max(0) {
                let w1_ma = 500.max(s.atk);
                let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, w1_ma, 627, all_healers, false, false, false, 15_000);
            }
            if s.def < 602 && s.get_block(wd.f_main12, 8, 8) == 36 && s.def + 13 <= 602 + (s.def_critical - 5).max(0) {
                let w1_ma = 500.max(s.atk);
                let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, w1_ma, 627, all_healers, false, false, false, 15_000);
            }
            let w1_dmax = 602 + s.def_critical;
            let w1_a = s.atk;
            let _ = tune_stats_ex(&mut s, wd, ce, sc, w1_a, 500.max(w1_a), 602, w1_dmax, 99, 0, krk_sc, false);
            if s.get_block(wd.f_base23, 3, 3) == 29 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base23, 3, 3, false, 560, w1_dmax, all_healers & !bit(e_so), false, false, false, 20_000);
            }
            let k_w1_yk = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_yk, 500, w1_dmax, all_healers & !bit(e_yk) & !bit(e_ps), true, true, false, true, 15_000, false, |_, _, _| false);
            let k_w1_so = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_so, 560, w1_dmax, all_healers & !bit(e_so) & !bit(e_ps), true, true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [SC_W1] live(A={},D={},AGI={}): YK={} SO={}", s.atk, s.def, s.agi, k_w1_yk, k_w1_so); }

            // Phase W2: Grab shield3 (+7) + shield1 (+13) + shield2 (+22) + shield5 (+50) + MOTA6 DEF (+16) + sword5 (+50A, ac=150!) -> live D = 736..742 -> sweep ALL 7/7 redKnights!
            if s.get_block(wd.f_main6, 1, 1) == 40 && s.def + 7 <= 737 + (s.def_critical - 5).max(0) {
                let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 677, 757, all_healers, false, false, false, 15_000);
            }
            if s.get_block(wd.f_main12, 8, 8) == 36 && s.def + 13 <= 737 + (s.def_critical - 5).max(0) {
                let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 677, 757, all_healers, false, false, false, 15_000);
            }
            if s.get_block(wd.f_main17, 6, 11) == 38 && s.def + 22 <= 737 + (s.def_critical - 5).max(0) {
                let _ = go_cell(&mut s, ce, sc, wd.f_main17, 6, 11, false, 677, 757, all_healers, false, false, false, 15_000);
            }
            if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 4 && s.def + 50 <= 737 + (s.def_critical - 5).max(0) {
                if go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, 677, 757, all_healers, false, true, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                    if s.floor as usize == wd.f_mota10 {
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 20_000, ..Default::default() });
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                    }
                }
            }
            if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 6 && s.def + 16 <= 737 + s.def_critical {
                let dlim = 737 + s.def_critical;
                raid_mota6(&mut s, ce, sc, true, 677, dlim, all_healers);
            }
            // Grab sword5 (+50 ATK, ac=150!) now so live A jumps to ~525..545 (breaks RKs at 527 and stays <= 668 for WG!)
            if s.atk_critical < 150 && s.get_block(wd.f_mota9, 6, 1) == 43 && s.items[IT_RED_KEY] >= 2 {
                if go_cell(&mut s, ce, sc, wd.f_base22, 11, 1, false, 677, 757, all_healers, false, false, true, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 11, 1, MODE_AUTO, true);
                    if s.floor as usize == wd.f_mota9 {
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota9, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 20_000, ..Default::default() });
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota9, 6, 11, MODE_AUTO, true);
                    }
                }
            }
            let keep_rk_w2 = if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
                + if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 }
                + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
                + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
            let w2_dmax = 737 + s.def_critical;
            let w2_a = s.atk;
            let _ = tune_stats(&mut s, wd, ce, sc, 527.max(w2_a), 668.max(w2_a), 736, w2_dmax, 99, 0, keep_rk_w2);
            let k_w2_rk = sweep_enemy_type(&mut s, wd, ce, sc, e_rk, 677, w2_dmax, all_healers & !bit(e_rk) & !bit(e_ps), true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [SC_W2] live(A={},D={},AGI={},dc={}): RK={}", s.atk, s.def, s.agi, s.def_critical, k_w2_rk); }

            // Phase W3: Grab remaining shields (shield5 +50, shield4 +35, MOTA6 DEF +16) + tune live D -> 801..802+dc -> sweep spared base21(8,3) whiteGhost (-58,631 @ G=11!)!
            if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 2 && s.def + 50 <= 802 + (s.def_critical - 5).max(0) {
                if go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, 668, 822, all_healers, false, true, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                    if s.floor as usize == wd.f_mota10 {
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 20_000, ..Default::default() });
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                    }
                }
            }
            if s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 && s.def + 35 <= 802 + (s.def_critical - 5).max(0) {
                let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
                let dlim = 802 + s.def_critical;
                let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 668, dlim, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
            }
            if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 1 && s.def + 16 <= 802 + s.def_critical {
                let dlim = 802 + s.def_critical;
                raid_mota6(&mut s, ce, sc, true, 668, dlim, all_healers);
            }
            let keep_rk_w3 = if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
                + if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 }
                + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
                + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
            let w3_dmax = 802 + s.def_critical;
            let w3_a = s.atk;
            let _ = tune_stats(&mut s, wd, ce, sc, 604.max(w3_a), 668.max(w3_a), 801, w3_dmax, 99, 0, keep_rk_w3);
            let k_w3_wg = sweep_enemy_type(&mut s, wd, ce, sc, e_wg, 668, w3_dmax, all_healers & !bit(e_wg) & !bit(e_ps), true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [SC_W3] live(A={},D={},AGI={},dc={}): WG={}", s.atk, s.def, s.agi, s.def_critical, k_w3_wg); }

            // Phase W4: Grab ALL remaining shields/gems/Lvupflies/fodder WHILE WEAK + raise live(A>=620, D->893) -> SWEEP 2x late redSwordsman (-175,953 x 2 = -351,906 raw!!)!
            let w4_amax = 770.min(1198 - s.weak_atk);
            let w4_dmax = (894 + s.def_critical).min(1503 - s.weak_def);
            if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 2 {
                if go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, w4_amax, w4_dmax + 50, all_healers, false, true, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                    if s.floor as usize == wd.f_mota10 {
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 20_000, ..Default::default() });
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                    }
                }
            }
            if s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
                let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, w4_amax, w4_dmax + 35, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
            }
            if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 1 {
                raid_mota6(&mut s, ce, sc, true, w4_amax, w4_dmax, all_healers);
            }
            if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 1 {
                raid_mota6(&mut s, ce, sc, false, w4_amax, w4_dmax, all_healers);
            }
            if s.get_block(wd.f_base24, 11, 6) == 320 && s.atk + 5 <= w4_amax && s.def + 5 <= w4_dmax {
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 11, 6, false, w4_amax, w4_dmax, all_healers & !bit(e_kg), false, false, false, 15_000);
            }
            if g.grab_b24_lvup && s.get_block(wd.f_base24, 6, 11) == 320 && s.atk + 5 <= w4_amax && s.def + 5 <= w4_dmax {
                if ensure_keydoor(&mut s, wd, ce, sc, 4) {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base24, 6, 11, false, w4_amax, w4_dmax, all_healers, false, true, false, 15_000);
                }
            }
            if s.floor as usize == wd.f_base24 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, w4_amax, w4_dmax, all_healers, false, false, false, 15_000);
            }
            sweep_fodder(&mut s, wd, ce, sc, w4_amax, w4_dmax, all_healers, 1500, true, true);
            sweep_safe_loot(&mut s, wd, ce, sc, w4_amax, w4_dmax, all_healers, true, true, 5000);
            // Sell all surplus keys (keeping 2 YK + 1 BK for MOTA7 + base25) & drain EXP into B7F +3 LV (+10A/+10D!)
            if ensure_shop_floor(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
                if s.items[IT_RED_KEY] > 0 { let n = s.items[IT_RED_KEY] as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
                if s.items[IT_BLUE_KEY] > 1 { let n = (s.items[IT_BLUE_KEY] - 1) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
                if s.items[IT_YELLOW_KEY] > 2 { let n = (s.items[IT_YELLOW_KEY] - 2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
            }
            let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
            let kg_w4 = if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 };
            let w4_dmax2 = (894 + s.def_critical).min(1503 - s.weak_def);
            // Maximize B7F +3 LV (+10A/+10D/+600 HP!) up to live A <= 621 & live D <= w4_dmax2 BEFORE any gold/EXP DEF buys!
            while s.exp >= 190 && s.atk + 10 <= 621.min(w4_amax) && s.def + 10 <= w4_dmax2 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            // Align live A -> 620 (NOT 621! RS heals identical -170,973 at live A=620, saving +1 full stat!)
            let w4_a = s.atk;
            let _ = tune_stats_ex(&mut s, wd, ce, sc, 620.max(w4_a), 621.max(w4_a).min(w4_amax), 893, w4_dmax2, 99, kg_w4, 0, false);
            if s.atk < 620 {
                let _ = tune_stats_ex(&mut s, wd, ce, sc, 620, 622.min(w4_amax), 893, w4_dmax2, 99, kg_w4, 0, false);
            }
            // Spend remaining EXP on B7F +3 ATK / 7F +1 ATK ONLY if gold could not reach 620, then EXACT coin-change DEF up to w4_dmax2!
            while s.atk < 620 && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[1]) { break; }
            }
            while s.atk < 620 && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]) { break; }
            }
            while s.def + 2 <= w4_dmax2 && s.exp >= 40 && (s.exp / 10) % 5 != 0 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[2]) { break; }
            }
            while s.def + 5 <= w4_dmax2 && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[2]) { break; }
            }
            while s.def + 2 <= w4_dmax2 && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[2]) { break; }
            }
            let k_w4_rs = sweep_enemy_type(&mut s, wd, ce, sc, e_rs, w4_amax, w4_dmax2, all_healers & !bit(e_rs) & !bit(e_ps), true, true, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> [SC_W4] live(A={},D={},AGI={},ac={},dc={}) cured({},{}) $= {} E={} RS={}", s.atk, s.def, s.agi, s.atk_critical, s.def_critical, s.atk + s.weak_atk, s.def + s.weak_def, s.money, s.exp, k_w4_rs); }
            let _ = cure_weak(&mut s, wd, ce, sc, all_healers);
        }
        // Clean up base24(10,6) redKing if not yet killed before WEAK
        if s.get_block(wd.f_base24, 10, 6) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_base24, 10, 6, true, 1200, 1505, all_healers & !bit(e_kg), false, false, false, 20_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 10, 6, MODE_AUTO, true);
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 1200, 1505, all_healers, false, false, false, 20_000);
            }
            if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
        }
        if s.atk_critical < 150 { return Err(3); }
        log_stage!("POST_SC");
    } else {
    // =========================================================================
    // STAGE H: Pick up deferred shield3 (+7, UNLESS dc30_m10_mode holds dc=20!) + shield1 (+13) + shield2 (+22)!
    // 2-tier MOTA10-after-sword5 mode:
    //   - Tier 1 (dc=30 prefix, main6(1,1)==40 still on floor): defer shield3 (+7) + shield4 (+35) + shield5 (+50), equip shield1 (+13)!
    //     -> dc=20 at E336, target D_e336=1399..1404 (ZERO E336 loss!), live D=700..702 + 50 (shield5) = 750..752(15) <= 752 EXACT!
    //     -> FULL +68,956 HP on blackMagician @ A=1048!
    //   - Tier 2 (dc=25 prefix, shield3 already gone): equip shield1 (+13) + shield2 (+22) (dc=15!), defer ONLY shield4 (+35) + shield5 (+50)!
    //     -> target D_e336=1392..1394 (live D=696..697 + 50 = 746..747(10) <= 747 EXACT!) -> +15,980..+24,808 HP NET!
    // =========================================================================
    let m10_mode = g.defer_mota10_after_s5 && g.save_b15_rk_for_weak && g.weak_sweep2_rks && !g.skip_mota10;
    let defer_s3_m10 = m10_mode && s.get_block(wd.f_main6, 1, 1) == 40;
    let need_rk_m910 = if g.skip_mota10 { 2 } else { 4 };
    if !defer_s3_m10 && s.get_block(wd.f_main6, 1, 1) == 40 && s.def + 7 <= 1220 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 931, 1225, all_healers, false, false, false, 15_000);
    }
    if s.get_block(wd.f_main12, 8, 8) == 36 && s.def + 13 <= 1218 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 931, 1220, all_healers, false, false, false, 15_000);
    }
    if s.get_block(wd.f_main17, 6, 11) == 38 && s.def + 22 <= 1200 + s.def_critical - 5 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 6, 11, false, 931, 1215, all_healers, false, false, false, 15_000);
    }
    // Open base14(6,9) RedDoor BEFORE WEAK #1 so WEAK #1 harvests base14(6,10) yellowKing (+21.6k!) AND exposes SHOP_DOOR (7,11)!
    if s.get_block(wd.f_base14, 6, 9) == 19 && s.items[IT_RED_KEY] >= need_rk_m910 + 1 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base14, 6, 9, false, 931, 1215, all_healers & !bit(e_yk), true, false, false, 15_000);
    }
    if g.grab_mota6_def && s.def < 1204 && s.def + 16 <= 1200 + s.def_critical && s.items[IT_RED_KEY] > need_rk_m910 {
        let dlim_m6 = 1200 + s.def_critical;
        raid_mota6(&mut s, ce, sc, true, 931, dlim_m6, all_healers);
    }
    if (!g.weak_sweep2_rks || !g.save_b20_rk_for_weak) && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= need_rk_m910 + 3 && s.def + 40 <= 1200 + s.def_critical - 5 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 931, 1215, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
    }
    let rk_b24_dmax = 1200 + s.def_critical;
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
    let krk = needed_rks_now(&s);
    let _ = tune_stats(&mut s, wd, ce, sc, 930, 931, 1204, rk_b24_dmax, lv_goal_mid, 200, krk);
    if g.weak_sweep1_soldiers && s.def >= 1204 && s.def <= rk_b24_dmax {
        // Trigger WEAK #1 specifically on base20(5,10) PS (-118 dmg vs -719 in Stage E = +2,404 HP!) so we grab ALL 3 base20(6,8..10) RKs ($1,500!) BEFORE E336 for FREE!
        if !s.weak && !s.poison && s.get_block(wd.f_base20, 5, 10) != 0 {
            if go_cell(&mut s, ce, sc, wd.f_base20, 5, 10, true, 931, rk_b24_dmax, all_healers & !bit(e_ps), false, false, false, 10_000) {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base20, 5, 10, MODE_AUTO, true);
            }
        }
        if s.weak || trigger_weak_on_ps(&mut s, wd, ce, sc, e_ps, 931, rk_b24_dmax, all_healers) {
            let weak_amax = 560;
            let weak_dmax = 602 + s.def_critical;
            // Grab base20(6,8..10) 3 RedKeys ($1,500!) RIGHT NOW while standing next to them!
            for &(rx, ry) in &[(6usize, 10usize), (6, 9), (6, 8)] {
                if s.get_block(wd.f_base20, rx, ry) == 23 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, weak_amax, weak_dmax, all_healers, false, false, false, 15_000);
                }
            }
            // If base14(6,9) RD wasn't opened before WEAK #1 (because base20 RKs were deferred), open it RIGHT NOW so WEAK #1 sweeps base14(6,10) YK (+20.6k!)!
            if s.get_block(wd.f_base14, 6, 9) == 19 && s.items[IT_RED_KEY] >= need_rk_m910 + 1 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base14, 6, 9, false, weak_amax, weak_dmax, all_healers & !bit(e_yk), true, false, false, 15_000);
            }
            // CRITICAL (+$40 GOLD FREE!): Open base10(5,5) BD -> (4,5) soldier -> grab FREE base10(3,3) blueKey + (3..4,4) YKs FIRST
            // BEFORE opening base10(7,5) BD -> (8,5) soldier! Eliminates buying an $80 BK only to sell it for $40 at PRE_E336!
            if s.get_block(wd.f_base10, 3, 3) == 22 && s.get_block(wd.f_base10, 4, 5) != 0 {
                if go_cell(&mut s, ce, sc, wd.f_base10, 3, 3, false, weak_amax, weak_dmax, all_healers & !bit(e_so), false, false, false, 15_000) {
                    for &(bx, by) in &[(4usize, 3usize), (3, 4), (4, 4)] {
                        if s.get_block(wd.f_base10, bx, by) != 0 {
                            let _ = go_cell(&mut s, ce, sc, wd.f_base10, bx, by, false, weak_amax, weak_dmax, all_healers & !bit(e_so), false, false, false, 15_000);
                        }
                    }
                    // Immediately kill base10(8,5) soldier & grab base10(8..9,3..4) 4x redPotion in the SAME base10 visit (saves 4 lava hits = +800 HP FREE!)
                    if s.get_block(wd.f_base10, 8, 5) != 0 {
                        if go_cell(&mut s, ce, sc, wd.f_base10, 8, 5, true, weak_amax, weak_dmax, all_healers & !bit(e_so), false, false, false, 15_000) {
                            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base10, 8, 5, MODE_AUTO, true);
                        }
                    }
                    for &(px, py) in &[(8usize, 4usize), (9, 4), (8, 3), (9, 3)] {
                        if s.get_block(wd.f_base10, px, py) == 31 {
                            let _ = go_cell(&mut s, ce, sc, wd.f_base10, px, py, false, weak_amax, weak_dmax, all_healers & !bit(e_so), false, false, false, 15_000);
                        }
                    }
                }
            }
            let k_w_so = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_so, weak_amax, weak_dmax, all_healers & !bit(e_so) & !bit(e_ps), true, true, true, true, 15_000, false, |_, _, _| false);
            let k_w_yk = sweep_enemy_type_ex(&mut s, wd, ce, sc, e_yk, 500, weak_dmax, all_healers & !bit(e_yk) & !bit(e_ps), true, true, false, true, 15_000, false, |_, _, _| false);
            if verbose { eprintln!("    -> WEAK Sweep #1 @ live(A={},D={}): soldiers={} yellowKings={}", s.atk, s.def, k_w_so, k_w_yk); }
            let _ = cure_weak(&mut s, wd, ce, sc, all_healers);
        }
    }
    // Smart PS deferral (ZERO extra weakWines!):
    // base20(6,8..10) 3xRK were ALREADY grabbed during WEAK #1 (0 extra weakWines!).
    // Leave base22(2,5) + base22(1,1) RK + base22(8,2),(8,9),(8,11) deferred to POST_E336 while s.poison==true @ D>=1399 (+105 HEAL EACH, 0 weakWines!!)!
    let need_rk_pre_e336_all = s.get_block(wd.f_base20, 6, 8) == 23 || s.get_block(wd.f_base20, 6, 9) == 23 || s.get_block(wd.f_base20, 6, 10) == 23;
    if g.defer_ps_to_1341 && need_rk_pre_e336_all && s.get_block(wd.f_base20, 5, 10) == 0 {
        for &(rx, ry) in &[(6usize, 8usize), (6, 9), (6, 10)] {
            if s.get_block(wd.f_base20, rx, ry) == 23 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base20, rx, ry, false, 931, rk_b24_dmax, all_healers, false, false, false, 15_000);
            }
        }
    }
    // NOW base14(6,10) YK is dead -> walk to base14(7,11) to unlock SHOP_DOOR (quickShop keydoors forever -> MOTA10 + base25)!
    if (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 {
        if go_cell(&mut s, ce, sc, wd.f_base14, 7, 11, true, 931, 1220, all_healers & !bit(e_yk), true, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, true);
            if s.active_shop == SHOP_DOOR as u8 { let _ = s.apply_shop_choice(SHOP_DOOR as u8, 1); }
        }
    }
    // Also grab base23(3,3) greenGem (+1 AGI -> 20) RIGHT AFTER WEAK #1 if still on floor (when early_gg23_at_1083==false spared SO(3,2) for WEAK #1!)
    if s.get_block(wd.f_base23, 3, 3) == 29 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base23, 3, 3, false, 931, rk_b24_dmax, all_healers, false, false, false, 15_000);
    }
    log_stage!("POST_WK1");

    // Clear base24 row 6 (if not already cleared in Stage F!) & kill redKing(10,6) (+69,003!) at D=1200..1200+dc!
    let b24_row_prot = all_healers & !bit(e_dk) & !bit(e_so) & !bit(e_pz) & !bit(e_ps) & !bit(e_pb) & !bit(e_kg) & !bit(e_sr);
    if s.get_block(wd.f_base24, 8, 6) != 0 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 8, 6, false, 931, rk_b24_dmax, b24_row_prot & !bit(e_kg), false, false, false, 20_000);
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, rk_b24_dmax, b24_row_prot, false, false, false, 20_000);
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    }
    // Kill redKing(10,6) (+69,003!) & grab Lvupfly(11,6) if safe, then step out & cure Weak!
    if s.get_block(wd.f_base24, 10, 6) != 0 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 10, 6, true, 931, rk_b24_dmax, b24_row_prot, false, false, false, 20_000);
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 10, 6, MODE_AUTO, true);
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 931, rk_b24_dmax, b24_row_prot, false, false, false, 20_000);
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, all_healers); }
    }
    log_stage!("POST_B24");

    // =========================================================================
    // STAGE I: Shields (any deferred shield3/1/2, MOTA6 DEF, MOTA10 shield5 +50!, shield4 +35!) + MOTA9 E336 (+182,200 @ D=1399!) + sword5!
    // NOTE: Save remaining optional loot/fodder for Stage J (WEAK #2), where every +1 DEF bought WHILE WEAK counts DOUBLE toward live D=737!
    // =========================================================================
    if !defer_s3_m10 && s.get_block(wd.f_main6, 1, 1) == 40 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 931, 1410, all_healers, false, false, false, 15_000);
    }
    if s.get_block(wd.f_main12, 8, 8) == 36 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 931, 1410, all_healers, false, false, false, 15_000);
    }
    if s.get_block(wd.f_main17, 6, 11) == 38 {
        let _ = go_cell(&mut s, ce, sc, wd.f_main17, 6, 11, false, 931, 1410, all_healers, false, false, false, 15_000);
    }
    // Ensure MOTA6 DEF (1 RK -> +16 DEF!) is ALWAYS grabbed before E336 whenever we have enough RKs for MOTA6 DEF + MOTA9 + MOTA10!
    let need_rk_m10_now = if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 };
    if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= need_rk_m10_now + 3 {
        raid_mota6(&mut s, ce, sc, true, 931, 1410, all_healers);
    }
    if (!g.weak_sweep2_rks || !g.save_b20_rk_for_weak) && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= need_rk_m910 + 3 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 931, 1410, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
    }

    // Grab FREE base12(4,5) YK (zero lava!) before MOTA10 so MOTA10 doesn't buy redundant YKs!
    if s.get_block(wd.f_base12, 4, 5) == 21 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base12, 4, 5, false, 931, 1405, all_healers, false, false, false, 15_000);
    }
    let si_fod_prot = if g.defer_rw_sd { all_healers | bit(e_rw) } else { all_healers };

    // MOTA10 (shield5 +50 DEF, -5 dc) before E336 (UNLESS defer_mota10_after_s5 defers it to A=1050 after sword5 for +76,504 HP & dc=15!)
    if !g.defer_mota10_after_s5 && s.items[IT_RED_KEY] >= 4 {
        raid_mota10_now(&mut s, ce, sc, 931, 1405);
    }

    // Grab shield4 (+35 DEF) BEFORE tune_stats(..., 1404) ONLY if NOT saving base15 RKs for WEAK #2! (Only needs 2 YKs, 0 BKs!)
    if (!g.save_b15_rk_for_weak || !g.weak_sweep2_rks) && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 + need_rk_m910 && s.def + 35 <= 1400 + s.def_critical {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 0);
        let dlim_s4 = 1400 + s.def_critical;
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 931, dlim_s4, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
    }
    // Tune D to EXACT 1400..1400+dc (NEVER 1399! A <= 930!) -> kill E336 (+182,200) -> grab sword5!
    // Keep RKs for MOTA9(2) + shield4(3) + MOTA10(2) + MOTA6 DEF(1) + MOTA6 ATK(1)!
    let b22_rk_pend: i16 = (s.get_block(wd.f_base22, 1, 1) == 23) as i16;
    let keep_rk_e336 = (2
        + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
        + if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 }
        + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
        + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 }
        - b22_rk_pend).max(2);
    if verbose {
        eprintln!(
            "    -> [PRE_E336_DBG] D={}({}) RK={} keep_rk={} $={} E={} m6d={} s4={} s5={}",
            s.def, s.def_critical, s.items[IT_RED_KEY], keep_rk_e336, s.money, s.exp,
            (s.get_block(wd.f_mota6, 4, 7) == 19) as u8,
            (s.get_block(wd.f_base15, 11, 3) == 42) as u8,
            (s.get_block(wd.f_mota10, 6, 1) == 44) as u8
        );
    }
    let e336_dmax = 1400 + s.def_critical;
    sweep_fodder(&mut s, wd, ce, sc, 931, e336_dmax, si_fod_prot, 1500, true, true);
    sweep_safe_loot(&mut s, wd, ce, sc, 931, e336_dmax, si_fod_prot, true, true, 5000);
    let m10_still_pending = !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44;
    // When defer_mota10_after_s5==true: NEVER pre-emptively raid MOTA10 before trying tune_stats_ex(..., 1399, ...)!
    // Spend ALL available gold + EXP (keeping 2 RK for MOTA10) to hit D=1399 without shield1/4/5 -> blackMagician @ A=1048 (+68,956 HP) + Vamp=1504 (+56,973 HP)!
    if m10_still_pending && s.items[IT_RED_KEY] >= 4 && !g.defer_mota10_after_s5 {
        raid_mota10_now(&mut s, ce, sc, 931, 1405);
    }
    let m10_still_pending2 = !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44;
    // Exact WEAK #2 ceiling before picking up shield5 (+50 DEF, dc: -5):
    //   live_D + 50 <= 737 + (dc - 5)  <=>  floor(D_e336 / 2) <= 682 + dc  <=>  D_e336 <= 2*(682 + dc)
    //   - dc=20 (defer_s3_m10): floor(D/2) <= 702 => D <= 1404 (target 1399..1404 -> ZERO E336 loss + FULL +68,956 HP on BM!)
    //   - dc=15 (shield1 equipped): floor(D/2) <= 697 => D <= 1394 (target 1392..1394 -> +15,980..+24,808 HP net!)
    let m10_d_cap = if m10_mode && m10_still_pending2 {
        (2 * (682 + s.def_critical)).min(1400 + s.def_critical)
    } else {
        1400 + s.def_critical
    };
    let m10_d_min = if m10_mode && m10_still_pending2 {
        1392.min(m10_d_cap)
    } else {
        1399
    };
    let m10_d_pref = if m10_mode && m10_still_pending2 {
        1399.min(m10_d_cap)
    } else {
        1399
    };
    let e336_dmax2 = m10_d_cap;
    let keep_rk_e336_2 = (2
        + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
        + if m10_still_pending2 { 2 } else { 0 }
        + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
        + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 }
        - (s.get_block(wd.f_base22, 1, 1) == 23) as i16).max(2);
    let kg_e336 = if m10_mode && m10_still_pending2 {
        (7 - s.items[IT_KEYDOOR]).max(0) as i32 * 150 + (7 - s.items[IT_YELLOW_KEY]).max(0) as i32 * 20
    } else { 0 };
    // Sell ONLY truly surplus keys (NEVER sell keys still needed for MOTA7, base15 shield4, base25, or deferred MOTA10 -> ZERO key round-trip waste!)
    if ensure_shop_floor(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
        let keep_bk_e336: i16 = (s.get_block(wd.f_mota7, 6, 5) == 18) as i16
            + (s.get_block(wd.f_base15, 8, 5) == 18) as i16;
        let keep_yk_e336: i16 = 1
            + (s.get_block(wd.f_mota7, 6, 7) == 16) as i16
            + (s.get_block(wd.f_base15, 7, 3) == 16) as i16
            + (s.get_block(wd.f_base15, 7, 4) == 16) as i16
            + if m10_still_pending2 { 7 } else { 0 };
        if s.items[IT_BLUE_KEY] > keep_bk_e336 { let n = (s.items[IT_BLUE_KEY] - keep_bk_e336) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
        if s.items[IT_YELLOW_KEY] > keep_yk_e336 { let n = (s.items[IT_YELLOW_KEY] - keep_yk_e336) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
    }
    // FIRST spend GOLD ONLY (allow_exp_def=false) so ALL EXP is preserved for B7F +3 LV (+10A/+10D/+750 HP) after sword5 (A=980 -> 1048)!
    let e336_dtight = if m10_mode && m10_still_pending2 { m10_d_cap } else { 1401.min(e336_dmax2) };
    let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, 931, m10_d_pref, e336_dtight, 99, kg_e336, keep_rk_e336_2, false);
    if s.def < m10_d_pref {
        let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, 931, m10_d_pref, e336_dmax2, 99, kg_e336, keep_rk_e336_2, false);
    }
    if s.def < m10_d_pref {
        let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, 931, m10_d_pref, e336_dtight, 99, kg_e336, keep_rk_e336_2, true);
    }
    if s.def < m10_d_min {
        let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, 931, m10_d_min, e336_dmax2, 99, kg_e336, keep_rk_e336_2, true);
    }
    // If m10_mode STILL couldn't reach m10_d_min (1392 or 1399) without shield5, fallback cleanly to shield3/MOTA10 before E336!
    if m10_mode && m10_still_pending2 && s.def < m10_d_min {
        if verbose { eprintln!("    -> [PRE_E336] m10_mode fell short at D={} < {} ($={} E={}), falling back to MOTA10!", s.def, m10_d_min, s.money, s.exp); }
        if s.get_block(wd.f_main6, 1, 1) == 40 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 931, 1415, all_healers, false, false, false, 15_000);
        }
        if s.def < 1399 && s.items[IT_RED_KEY] >= 4 {
            raid_mota10_now(&mut s, ce, sc, 931, 1415);
        }
        if s.def < 1399 {
            let e336_dmax_fb = 1400 + s.def_critical;
            let _ = tune_stats_ex(&mut s, wd, ce, sc, 930, 931, 1399, e336_dmax_fb, 99, 0, 2, true);
        }
    }
    // Ensure all 4 greenKeys (incl. main11(1,7) and main19(2,11)!) are collected before MOTA9!
    if s.items[IT_GREEN_KEY] < 4 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 3);
        if s.get_block(wd.f_main11, 1, 7) == 24 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main11, 1, 7, false, 931, 1415, all_healers, true, false, false, 15_000);
        }
        if s.get_block(wd.f_main19, 2, 11) == 24 {
            let _ = go_cell(&mut s, ce, sc, wd.f_main19, 2, 11, false, 931, 1415, all_healers, false, false, false, 15_000);
        }
    }
    let e336_dmax_f = 1400 + s.def_critical;
    if s.items[IT_GREEN_KEY] >= 4 && s.items[IT_RED_KEY] >= 2 && s.atk_critical < 150 {
        if go_cell(&mut s, ce, sc, wd.f_base22, 11, 1, false, 931, e336_dmax_f, all_healers, false, false, true, 25_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base22, 11, 1, MODE_AUTO, true);
            if s.floor as usize == wd.f_mota9 {
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota9, 6, 6, MODE_AUTO, true); // E336!
                let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota9, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 50_000, ..Default::default() });
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota9, 6, 11, MODE_AUTO, true);
                // If defer_ps_to_1341: sweep ALL leftover poisonSkeletons (incl. base22(2,5),(8,2),(8,9),(8,11), base20(3,9),(5,8..10)!) RIGHT NOW while poisoned at D>=1399 (+105 HP each, 0 weakWines!)
                if g.defer_ps_to_1341 && s.poison && s.def >= 1341 {
                    let ps_dlim = s.def.max(1420);
                    let k_ps_late = sweep_enemy_type(&mut s, wd, ce, sc, e_ps, 1050, ps_dlim, all_healers & !bit(e_ps), true, true, true, 10_000, false, |f, x, y| {
                        f == wd.f_base23 && x == 10 && y == 1
                    });
                    if s.get_block(wd.f_base22, 1, 1) == 23 {
                        let _ = go_cell(&mut s, ce, sc, wd.f_base22, 1, 1, false, 1050, ps_dlim, all_healers & !bit(e_sr) & !bit(e_ps), false, false, false, 15_000);
                    }
                    if verbose { eprintln!("    -> [POST_E336] deferred poisonSkeletons swept @ D={}: {}", s.def, k_ps_late); }
                }
                if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, all_healers); }
            }
        }
    }
    if s.atk_critical < 150 { return Err(3); }
    log_stage!("POST_E336");

    // =========================================================================
    // MOTA10-AFTER-SWORD5 BREAKTHROUGH (+24,808 on dc=25 .. +68,956 HP on dc=30!!):
    //   1. We killed E336 WITHOUT shield5 (+50) & shield4 (+35) (and without shield3 +7 on dc=30)!
    //   2. Raise A -> 1048..1054 (keeping D <= m10_wk2_cap = 2*(682+dc)!) -> kill MOTA10(6,4) blackMagician (+1,519 vs +18,758 = +68,956 HP!) & LEAVE shield5 (44) ON THE FLOOR!
    //   3. Trigger WEAK #2 -> pick up shield5 (+50, dc: -5) -> live D <= 737 + dc EXACT! -> sweep 7/7 redKnights -> cure WEAK!
    //   4. Stage K picks up shield4 (+35) + shield3 (+7 if deferred) + base25 (+2) -> D_vamp = 1499..1505 (FULL -1,001,135 VAMP HEAL!!)!
    // =========================================================================
    let m10_wk2_cap = 2 * (682 + s.def_critical);
    let m10_pre_wk2 = m10_mode
        && s.flag_10f
        && s.get_block(wd.f_mota10, 6, 4) != 0
        && s.get_block(wd.f_mota10, 6, 1) == 44
        && s.def <= m10_wk2_cap
        && s.def_critical >= 15
        && s.items[IT_RED_KEY] >= 2;
    if m10_pre_wk2 {
        let keep_rk_bm = 2
            + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
            + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
            + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
        let cur_d_cap = s.def;
        // Grab MOTA6 ATK (+16) right now if deferred!
        if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= keep_rk_bm {
            raid_mota6(&mut s, ce, sc, false, 1054, cur_d_cap, all_healers);
        }
        // Grab base24(11,6) Lvupfly (+5A/+5D/+400 HP) ONLY if D + 5 <= m10_wk2_cap!
        if s.get_block(wd.f_base24, 11, 6) == 320 && s.def + 5 <= m10_wk2_cap {
            let _ = go_cell(&mut s, ce, sc, wd.f_base24, 11, 6, false, 1054, m10_wk2_cap, all_healers, false, false, false, 15_000);
            if s.floor as usize == wd.f_base24 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 1054, m10_wk2_cap, all_healers, false, false, false, 15_000);
            }
        }
        let d_cap_bm = s.def.min(m10_wk2_cap);
        // Sweep any leftover zero-keydoor safe gold/redGems (strictly keeping D <= d_cap_bm!)
        sweep_fodder(&mut s, wd, ce, sc, 1054, d_cap_bm, all_healers, 500, true, true);
        sweep_safe_loot(&mut s, wd, ce, sc, 1054, d_cap_bm, all_healers, true, true, 1500);
        // Sell surplus keys (keep RKs for MOTA10+s4+MOTA6, BKs for MOTA7+b15, YKs for MOTA10(7)+MOTA7+b15+b25)
        let keep_rk_bm2 = 2
            + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
            + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
            + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
        let keep_bk_bm: i16 = (s.get_block(wd.f_mota7, 6, 5) == 18) as i16 + (s.get_block(wd.f_base15, 8, 5) == 18) as i16;
        let keep_yk_bm: i16 = 8
            + (s.get_block(wd.f_mota7, 6, 7) == 16) as i16
            + (s.get_block(wd.f_base15, 7, 3) == 16) as i16
            + (s.get_block(wd.f_base15, 7, 4) == 16) as i16;
        if ensure_shop_floor(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            if s.items[IT_RED_KEY] > keep_rk_bm2 { let n = (s.items[IT_RED_KEY] - keep_rk_bm2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
            if s.items[IT_BLUE_KEY] > keep_bk_bm { let n = (s.items[IT_BLUE_KEY] - keep_bk_bm) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
            if s.items[IT_YELLOW_KEY] > keep_yk_bm { let n = (s.items[IT_YELLOW_KEY] - keep_yk_bm) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
        }
        // Buy 7 keydoors + 7 YKs for MOTA10 BEFORE raising ATK so we never run dry of MOTA10 entry cash!
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 7);
        let _ = ensure_keys(&mut s, wd, ce, sc, 7, 0);
        // Raise A -> 1048..1054 (spend B7F +3 LV ONLY if D + 10 <= m10_wk2_cap; otherwise spend gold + leftover EXP on ATK only!)
        while s.exp >= 190 && s.atk + 10 <= 1054 && s.def + 10 <= m10_wk2_cap && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
        let d_now_bm = s.def;
        let _ = tune_stats_ex(&mut s, wd, ce, sc, 1048, 1054, d_now_bm, d_now_bm, 99, 0, keep_rk_bm2, false);
        while s.atk < 1048 && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[1]) { break; }
        }
        while s.atk < 1048 && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]) { break; }
        }
        // Enter MOTA10, kill blackMagician(6,4) @ A >= 1048, and EXIT leaving shield5 (44) ON THE FLOOR for WEAK #2!
        if s.items[IT_KEYDOOR] >= 7 && s.items[IT_YELLOW_KEY] >= 7 {
            let d_enter = s.def;
            let a_enter = s.atk.max(1054);
            if go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, a_enter, d_enter, all_healers, false, true, false, 20_000) {
                if s.get_block(wd.f_main10, 1, 1) == 330 {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_KEYDOOR, true);
                }
                let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                if s.floor as usize == wd.f_mota10 {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 4, MODE_AUTO, true);
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                }
            }
        }
        if verbose {
            eprintln!("    -> [M10_PRE_WK2] A={} D={}({}) bm_blk={} s5_blk={} $= {} E={} RK={}", s.atk, s.def, s.def_critical, s.get_block(wd.f_mota10, 6, 4), s.get_block(wd.f_mota10, 6, 1), s.money, s.exp, s.items[IT_RED_KEY]);
        }
    }

    // =========================================================================
    // STAGE J: TRIGGER WEAK #2 IMMEDIATELY RIGHT AFTER E336 (or MOTA10 BM kill)!
    // Every +1 DEF gained WHILE WEAK adds +1.0 to D_live (vs +0.5 if bought before WEAK!), so NEVER spend gold before WEAK #2!
    // =========================================================================
    if g.weak_sweep2_rks && g.save_b20_rk_for_weak {
        if trigger_weak_on_ps(&mut s, wd, ce, sc, e_ps, 1200, 1505, all_healers) {
            // If shield1_m10_mode already killed MOTA10 blackMagician & left shield5 (44) on floor:
            // PICK UP shield5 (+50 DEF, dc: 20->15) RIGHT NOW WHILE WEAK -> live D = 749..752(15) <= 752 EXACT!!
            if s.get_block(wd.f_mota10, 6, 4) == 0 && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 2 && s.def + 50 <= 737 + (s.def_critical - 5).max(0) {
                if go_cell(&mut s, ce, sc, wd.f_main10, 1, 1, true, 677, 757, all_healers, false, true, false, 15_000) {
                    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, true);
                    if s.floor as usize == wd.f_mota10 {
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, step_protect_items: 0, max_enemy_dmg: 20_000, ..Default::default() });
                        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, true);
                        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, ClearOpts { allow_keydoor: true, max_enemy_dmg: 20_000, ..Default::default() });
                    }
                }
            }
            let s3_pend = if s.get_block(wd.f_main6, 1, 1) == 40 { 7 } else { 0 };
            let s1_pend = if s.get_block(wd.f_main12, 8, 8) == 36 { 13 } else { 0 };
            let s4_pend = if s.get_block(wd.f_base15, 11, 3) == 42 { 35 } else { 0 };
            let s5_pend = if !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44 { 50 } else { 0 };
            let wk2_dmax = (737 + s.def_critical).min(1503 - s3_pend - s1_pend - s4_pend - s5_pend - s.weak_def).max(737);
            let wk2_amax = (677).min(1198 - s.weak_atk);
            let wk2_prot = all_healers & !bit(e_rk);
            // Collect ZERO-KEYDOOR loot + base24(11,6) Lvupfly + non-healer fodder (MOTA1/2) WHILE WEAK!
            sweep_fodder(&mut s, wd, ce, sc, wk2_amax, wk2_dmax, all_healers, 500, true, true);
            sweep_safe_loot(&mut s, wd, ce, sc, wk2_amax, wk2_dmax, all_healers, true, true, 5000);
            if s.get_block(wd.f_base24, 11, 6) == 320 && s.atk + 5 <= wk2_amax && s.def + 5 <= wk2_dmax {
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 11, 6, false, wk2_amax, wk2_dmax, all_healers, false, false, false, 15_000);
            }
            if s.floor as usize == wd.f_base24 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, wk2_amax, wk2_dmax, all_healers, false, false, false, 15_000);
            }
            // FIRST buy ALL possible B7F +3 LV (+10 live A, +10 live D, +750 HP!) BEFORE MOTA6 ATK so MOTA6 never steals B7F headroom!
            let wk2_lv_amax = (1048 - s.weak_atk).min(wk2_amax);
            while s.exp >= 190 && s.atk + 10 <= wk2_lv_amax && s.def + 10 <= wk2_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            // Grab MOTA6 ATK (+16 live A!) DURING WEAK #2 if late_mota6_atk==true so live A hits 528 with ZERO gold spent!
            let wk2_rk_for_m6 = 1
                + if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
                + if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 }
                + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 };
            let wk2_m6_amax = (1048 - s.weak_atk).min(wk2_amax);
            if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= wk2_rk_for_m6 && s.atk + 16 <= wk2_m6_amax {
                raid_mota6(&mut s, ce, sc, false, wk2_m6_amax, wk2_dmax, all_healers);
            }
            // Sell ONLY truly surplus keys (NEVER sell BKs/YKs needed by base15 shield4, MOTA7, base25, or deferred MOTA10!)
            let keep_rk_wk2 = if s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 }
                + if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 }
                + if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 }
                + if g.grab_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 };
            let m10_pend_j = !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44;
            let keep_bk_wk2: i16 = (s.get_block(wd.f_mota7, 6, 5) == 18) as i16
                + (s.get_block(wd.f_base15, 8, 5) == 18) as i16;
            let keep_yk_wk2: i16 = 1
                + (s.get_block(wd.f_mota7, 6, 7) == 16) as i16
                + (s.get_block(wd.f_base15, 7, 3) == 16) as i16
                + (s.get_block(wd.f_base15, 7, 4) == 16) as i16
                + if m10_pend_j { 7 } else { 0 };
            if ensure_shop_floor(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
                if s.items[IT_RED_KEY] > keep_rk_wk2 { let n = (s.items[IT_RED_KEY] - keep_rk_wk2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
                if s.items[IT_BLUE_KEY] > keep_bk_wk2 { let n = (s.items[IT_BLUE_KEY] - keep_bk_wk2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
                if s.items[IT_YELLOW_KEY] > keep_yk_wk2 { let n = (s.items[IT_YELLOW_KEY] - keep_yk_wk2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
            }
            while s.exp >= 190 && s.atk + 10 <= wk2_lv_amax && s.def + 10 <= wk2_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            }
            // Hit live(527, 736) FIRST for 5/5 (or 7/7!) WEAK #2 redKnights! (737 - 736 = 1 -> FULL -39,029!)
            // CRITICAL: When MOTA10 is deferred past E336, reserve enough cash for 7 KD + 7 YK ($1,190 - future RK/StageK cash)!
            let kg_wk2 = if m10_pend_j {
                let need_kd_g = (7 - s.items[IT_KEYDOOR]).max(0) as i32 * 150;
                let need_yk_g = (7 - s.items[IT_YELLOW_KEY]).max(0) as i32 * 20;
                (need_kd_g + need_yk_g - 550).max(0)
            } else { 0 };
            let min_live_a_wk2 = 527;
            let _ = tune_stats_ex(&mut s, wd, ce, sc, min_live_a_wk2, wk2_amax, 736, wk2_dmax, 99, kg_wk2, keep_rk_wk2, false);
            if s.def < 736 {
                let _ = tune_stats_ex(&mut s, wd, ce, sc, min_live_a_wk2, wk2_amax, 736, wk2_dmax, 99, kg_wk2, keep_rk_wk2, true);
            }
            // If still 1-2 DEF short of 736 (e.g. D=735 with $30 cash), kill 1 RK first (+$124/+13E), then re-tune to 736..wk2_dmax before sweeping the rest!
            if s.atk >= 527 && s.def >= 722 && s.def < 736 {
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        let b = s.get_block_cell(c) as usize;
                        if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_rk {
                            tbits[c >> 6] |= 1u64 << (c & 63);
                        }
                    }
                }
                let o1 = ClearOpts { protected_mask: wk2_prot & !bit(e_ps), step_protect_items: safe_item_mask(&s, wk2_amax, wk2_dmax), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 15_000, adjacent_goal: true, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, o1) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o1) && goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true) {
                        let _ = tune_stats_ex(&mut s, wd, ce, sc, min_live_a_wk2, wk2_amax, 736, wk2_dmax, 99, 0, keep_rk_wk2, false);
                        if s.def < 736 {
                            let _ = tune_stats_ex(&mut s, wd, ce, sc, min_live_a_wk2, wk2_amax, 736, wk2_dmax, 99, 0, keep_rk_wk2, true);
                        }
                    }
                }
            }
            if s.atk >= 527 && s.def >= 722 {
                let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
                // Sweep base20 & base17 RKs FIRST, then base15 RKs LAST so WEAK #2 ends standing on base15 upper half!
                // Immediately grabs base15(11,3) shield4 + (9,3..5) YKs BEFORE curing Weak -> eliminates the entire 5-lava repeat trip (+1,000 HP FREE!!)!
                let k_w_rk1 = sweep_enemy_type(&mut s, wd, ce, sc, e_rk, wk2_amax, wk2_dmax, wk2_prot & !bit(e_ps), true, true, true, 15_000, false, |f, _, _| f == wd.f_base15);
                // If standing on base17 after killing base17(1,4) RK, grab base17(1,6) YK + (2,6) bluePotion in the SAME visit (saves 2-4 lava hits = +400..+800 HP!)
                if s.floor as usize == wd.f_base17 {
                    for &(gx, gy) in &[(1usize, 6usize), (2, 6)] {
                        if s.get_block(wd.f_base17, gx, gy) != 0 {
                            let _ = go_cell(&mut s, ce, sc, wd.f_base17, gx, gy, false, wk2_amax, wk2_dmax, all_healers, false, false, false, 5000);
                        }
                    }
                }
                let k_w_rk2 = sweep_enemy_type(&mut s, wd, ce, sc, e_rk, wk2_amax, wk2_dmax, wk2_prot & !bit(e_ps), true, true, true, 15_000, false, |_, _, _| false);
                if verbose { eprintln!("    -> WEAK Sweep #2 @ live(A={},D={}): redKnights={}+{}", s.atk, s.def, k_w_rk1, k_w_rk2); }
                let m10_rk_wk2_end: i16 = if !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44 { 2 } else { 0 };
                if s.floor as usize == wd.f_base15
                    && s.get_block(wd.f_base15, 11, 3) == 42
                    && s.items[IT_RED_KEY] >= 3 + m10_rk_wk2_end
                    && s.items[IT_YELLOW_KEY] >= 2
                    && s.items[IT_BLUE_KEY] >= 1
                {
                    let s4_dlim = (1498 + s.def_critical - s.weak_def).max(s.def + 40);
                    let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 1198, s4_dlim, all_healers & !bit(e_rg) & !bit(e_rk), true, false, false, 15_000);
                    for &(kx, ky) in &[(9usize, 5usize), (9, 4), (9, 3)] {
                        if s.get_block(wd.f_base15, kx, ky) != 0 {
                            let _ = go_cell(&mut s, ce, sc, wd.f_base15, kx, ky, false, 1198, s4_dlim, all_healers, false, false, false, 15_000);
                        }
                    }
                }
            }
            let _ = cure_weak(&mut s, wd, ce, sc, all_healers);
        }
    }
    log_stage!("POST_WK2");
    } // end else (!g.weak_rs_superchain)

    // =========================================================================
    // STAGE K: Final Cleanup + Exact Vamp D=1500..1505 Golden Window (+1,050,694!) + Super Potion x4!
    // =========================================================================
    if s.door_b18 < 4 {
        for (cx, cy) in [(1, 1), (11, 1), (1, 11), (11, 11)] {
            let imask = safe_item_mask(&s, 1198, 1498 + s.def_critical);
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base18, cx, cy, ClearOpts { allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 25_000, step_protect_items: imask, ..Default::default() });
        }
    }
    if s.door_b18 != 4 { return Err(4); }

    // Spend any remaining knives (if somehow >0) to unlock I337!
    while s.items[IT_KNIFE] > 0 {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            for i in 0..FLOOR_CELLS {
                let c = f * FLOOR_CELLS + i;
                let b = s.get_block_cell(c) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY && !wd.enemies[wd.block_enemy[b] as usize].not_bomb {
                    tbits[c >> 6] |= 1u64 << (c & 63);
                    any = true;
                }
            }
        }
        if !any { break; }
        let opts = ClearOpts { allow_yellow: true, allow_blue: true, allow_lava: true, adjacent_goal: true, max_enemy_dmg: 5000, ..Default::default() };
        if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, true, opts) {
            let (hf, hx, hy) = unpack_cell(hit);
            if clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, opts) && goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_KNIFE, true) {
                let _ = goto_and_act(&mut s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true);
                continue;
            }
        }
        break;
    }

    // Grab remaining FREE shields (shield4 +40 DEF if saved past WEAK #2!), MOTA6 ATK (+16), blueGems, BOTH base24 Lvupflies!
    // CRITICAL: Keep poisonSkeleton (e_ps) PROTECTED so we never accidentally catch Weak before base25!
    let k_prot = bit(e_ps) | bit(e_pb) | bit(e_pz);
    let m10_pending = !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 2;
    let m10_rk_res: i16 = if m10_pending { 2 } else { 0 };
    // Grab FREE base21(8,11)+(7,11) YKs BEFORE base15(11,3) shield4 so ensure_keys(..., 2, 1) buys ZERO redundant YKs (+$10 FREE)!
    for &(yx, yy) in &[(8usize, 11usize), (7, 11)] {
        if s.get_block(wd.f_base21, yx, yy) == 21 {
            let dlim = 1498 + s.def_critical;
            let _ = go_cell(&mut s, ce, sc, wd.f_base21, yx, yy, false, 1198, dlim, k_prot, false, false, false, 15_000);
        }
    }
    // Also grab base15(11,3) shield4 (+35 DEF) AND main12(8,8) shield1 (+13 DEF) right after WEAK #2 if saved!
    // Pre-stock EXACT 2 YK + 1 BK needed by base15 upper half BEFORE crossing base17(11,3)->base16(11,2)->base15(3..5,1) (eliminates the 3rd 5-lava trip with ZERO key overbuy!)
    if s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 + m10_rk_res {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
        let dlim = 1498 + s.def_critical;
        let _ = go_cell(&mut s, ce, sc, wd.f_base15, 11, 3, false, 1198, dlim, k_prot, true, false, false, 15_000);
        for &(kx, ky) in &[(9usize, 5usize), (9, 4), (9, 3)] {
            if s.get_block(wd.f_base15, kx, ky) != 0 {
                let _ = go_cell(&mut s, ce, sc, wd.f_base15, kx, ky, false, 1198, dlim, k_prot, false, false, false, 15_000);
            }
        }
    }
    if s.get_block(wd.f_main6, 1, 1) == 40 {
        let dlim = 1498 + s.def_critical;
        let _ = go_cell(&mut s, ce, sc, wd.f_main6, 1, 1, false, 1198, dlim, k_prot, false, false, false, 15_000);
    }
    if s.get_block(wd.f_main12, 8, 8) == 36 {
        let dlim = 1498 + s.def_critical;
        let allow_r_s1 = s.get_block(wd.f_main12, 11, 7) == 19 && s.items[IT_RED_KEY] >= 1 + m10_rk_res;
        let _ = go_cell(&mut s, ce, sc, wd.f_main12, 8, 8, false, 1198, dlim, k_prot, allow_r_s1, false, false, 15_000);
    }
    // Grab MOTA6 DEF (+16) and MOTA6 ATK (+16) BEFORE Stage K B7F +3 LV! (Keep A <= 1198 because Vamp heals identically for A in 1050..1200!)
    if g.grab_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 1 + m10_rk_res {
        let dlim = 1498 + s.def_critical;
        raid_mota6(&mut s, ce, sc, true, 1198, dlim, k_prot);
    }
    if g.grab_mota6_atk && s.items[IT_RED_KEY] >= 1 + m10_rk_res && s.atk + 16 <= 1048 {
        let dlim = 1498 + s.def_critical;
        raid_mota6(&mut s, ce, sc, false, 1048, dlim, k_prot);
    }
    let v_dmax = 1498 + s.def_critical;
    // Kill base17(3,3) steelRock AND immediately grab base17(5,3)+(5,4) 2x redPotion in the SAME base17 visit
    // -> eliminates a 2nd crossing of base17(6,1)+(1,2) lava (+400 HP FREE!)!
    if s.get_block(wd.f_base17, 3, 3) != 0 {
        let cur_a_b17 = s.atk;
        if go_cell(&mut s, ce, sc, wd.f_base17, 3, 3, true, cur_a_b17, v_dmax, k_prot, false, false, false, 1500) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 3, 3, MODE_AUTO, true);
            for &(px, py) in &[(5usize, 3usize), (5, 4)] {
                if s.get_block(wd.f_base17, px, py) == 31 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base17, px, py, false, cur_a_b17, v_dmax, k_prot, false, false, false, 1500);
                }
            }
        }
    }
    // Keep optional redGems untouched while sweeping fodder/loot so B7F +3 LV lands cleanly under 1048 and we hit A=1048 EXACT (+2 base25 = 1050 Vamp!)
    let cur_ak_loot = s.atk;
    sweep_fodder(&mut s, wd, ce, sc, cur_ak_loot, v_dmax, k_prot, 1500, true, true);
    sweep_safe_loot(&mut s, wd, ce, sc, cur_ak_loot, v_dmax, k_prot, true, true, 1500);
    // Explicitly grab base24(11,6) Lvupfly (0 keydoors, +400 HP!)
    if s.get_block(wd.f_base24, 11, 6) == 320 && s.atk + 5 <= 1198 && s.def + 5 <= v_dmax {
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 11, 6, false, 1198, v_dmax, k_prot, false, false, false, 15_000);
    }
    if s.floor as usize == wd.f_base24 {
        let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 1198, v_dmax, k_prot, false, false, false, 15_000);
    }
    // Kill any leftover poisonSkeleton (e.g. base23(10,1) -> +$100 gold, +10 EXP!) if a weakWine is still available!
    if s.get_block(wd.f_base23, 10, 1) != 0 {
        let has_ww = (0..NUM_FLOORS).any(|f| ((s.visited >> f) & 1) != 0 && ((wd.one_way_mask >> f) & 1) == 0 && (0..FLOOR_CELLS).any(|i| s.get_block_cell(f * FLOOR_CELLS + i) == 59));
        if has_ww && go_cell(&mut s, ce, sc, wd.f_base23, 10, 1, true, 1198, v_dmax, bit(e_pb) | bit(e_pz), false, false, false, 15_000) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base23, 10, 1, MODE_AUTO, true);
        }
    }
    if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
    if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }

    // If MOTA10 (blackMagician -> shield5 +50 DEF) was deferred past sword5: raise A -> 1048 FIRST (keeps +2 base25 = 1050 EXACT!) so blackMagician deals -1,543 (saves +76,408 HP!!)!
    if !g.skip_mota10 && s.flag_10f && s.get_block(wd.f_mota10, 6, 1) == 44 && s.items[IT_RED_KEY] >= 2 {
        // Sell surplus keys (keep 2 RK for MOTA10, 1 BK for MOTA7, 7 YK for MOTA10!) BEFORE tuning A -> 1048!
        if ensure_shop_floor(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            if s.items[IT_RED_KEY] > 2 { let n = (s.items[IT_RED_KEY] - 2) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
            if s.items[IT_BLUE_KEY] > 1 { let n = (s.items[IT_BLUE_KEY] - 1) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
            if s.items[IT_YELLOW_KEY] > 9 { let n = (s.items[IT_YELLOW_KEY] - 9) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
        }
        // First drain EXP into B7F +3 LV while A + 10 <= 1048!
        while s.exp >= 190 && s.atk + 10 <= 1048 && s.def + 10 <= 1455 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
        let m10_need_g = (7 - s.items[IT_KEYDOOR]).max(0) as i32 * 150 + (7 - s.items[IT_YELLOW_KEY]).max(0) as i32 * 20;
        let (cur_a_m10, cur_d_m10) = (s.atk.max(1048), s.def);
        let _ = tune_stats(&mut s, wd, ce, sc, 1048, cur_a_m10, cur_d_m10, 1455, 99, m10_need_g, 2);
        if s.atk < 1048 {
            let _ = tune_stats(&mut s, wd, ce, sc, 1048, 1050, cur_d_m10, 1455, 99, m10_need_g, 2);
        }
        raid_mota10_now(&mut s, ce, sc, 1052, 1505);
        if s.poison { let _ = cure_poison(&mut s, wd, ce, sc, 0); }
        if s.weak { let _ = cure_weak(&mut s, wd, ce, sc, 0); }
    }

    // Sell all surplus keys FIRST (so we ALWAYS have gold for base24(6,11) Lvupfly + 1 final keydoor at base25(6,11)!), then tune Vamp!
    if ensure_shop_floor(&mut s, wd, ce, sc) {
        let need_b = if s.get_block(wd.f_mota7, 6, 5) == 18 { 1 } else { 0 };
        let need_y = 1 + if s.get_block(wd.f_mota7, 6, 7) == 16 { 1 } else { 0 };
        let b14_yk_res: i16 = if s.get_block(wd.f_base14, 1, 6) == 32 || s.get_block(wd.f_base14, 3, 6) == 31 { 1 } else { 0 };
        let need_y_sell = need_y + b14_yk_res + if g.grab_b24_lvup && s.get_block(wd.f_base24, 6, 11) == 320 { 4 } else { 0 };
        if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            if s.items[IT_RED_KEY] > 0 { let n = s.items[IT_RED_KEY] as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
            if s.items[IT_BLUE_KEY] > need_b { let n = (s.items[IT_BLUE_KEY] - need_b) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
            if s.items[IT_YELLOW_KEY] > need_y_sell { let n = (s.items[IT_YELLOW_KEY] - need_y_sell) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
        }
        // Buy ALL possible B7F +3 LV (+10A/+10D/+600 HP) FIRST!
        // Cap at max_a_vamp = 1049 (at 1048 -> +1 DEF + 2,400 HP; at 1049 -> +0 DEF + 2,400 HP; at 1050..1051 -> loses -1..-2 DEF = -12k..-26k HP!).
        let pre_v_dmin = (g.def_vamp_target - 2).clamp(1497, 1498 + s.def_critical);
        let pre_v_dmax = 1498 + s.def_critical;
        let max_a_vamp = if g.weak_rs_superchain { 1200 } else { 1049 };
        if verbose { eprintln!("    -> [Stage K pre-tune] LV={} A={} D={} $={} E={}", s.lv, s.atk, s.def, s.money, s.exp); }
        while s.exp >= 190 && s.atk + 10 <= max_a_vamp && s.def + 10 <= pre_v_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
        // NOW grab base24(6,11) Lvupfly ($600 for +5A/+5D/+400 HP = $60/stat < $60.67/stat + 1,600 HP!) whenever affordable & D < 1497!
        if g.grab_b24_lvup && s.get_block(wd.f_base24, 6, 11) == 320 && s.def + 5 <= pre_v_dmax && s.atk + 5 <= 1198 && (s.def < 1497 || s.atk < 1048) {
            let need_kd_tot = (5 - s.items[IT_KEYDOOR]).max(0) as i32 * 150;
            let need_yk_tot = (4 + need_y - s.items[IT_YELLOW_KEY]).max(0) as i32 * 20;
            if s.money >= need_kd_tot + need_yk_tot && ensure_keydoor(&mut s, wd, ce, sc, 4) {
                let _ = ensure_keys(&mut s, wd, ce, sc, 4 + need_y, need_b);
                let _ = go_cell(&mut s, ce, sc, wd.f_base24, 6, 11, false, 1198, pre_v_dmax, k_prot, false, true, false, 15_000);
                if s.floor as usize == wd.f_base24 {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base24, 1, 1, false, 1198, pre_v_dmax, k_prot, false, false, false, 15_000);
                }
            }
        }
        let _ = ensure_shop_floor(&mut s, wd, ce, sc);
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
        let _ = ensure_keys(&mut s, wd, ce, sc, need_y, need_b);
        while s.exp >= 190 && s.atk + 10 <= max_a_vamp && s.def + 10 <= pre_v_dmax && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
        // Align s.atk to 1048 mod-3 (or grab up to 2 free redGems if cash < 3F cost!) before buying ATK (NEVER overshoot 1048!)
        if s.atk < 1048 && ((1048 - s.atk) % 3 != 0 || s.money < 20 + s.shop_3f_times + if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 }) && s.atk + 2 <= 1048 {
            for _ in 0..2 {
                if s.atk >= 1048 || s.atk + 2 > 1048 { break; }
                let mut tbits = [0u64; 151];
                for f in 0..NUM_FLOORS {
                    if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 || f == wd.f_base25 { continue; }
                    for ci in 0..FLOOR_CELLS {
                        let c = f * FLOOR_CELLS + ci;
                        if s.get_block_cell(c) == 27 { tbits[c >> 6] |= 1u64 << (c & 63); }
                    }
                }
                let o_rg = ClearOpts { protected_mask: k_prot, step_protect_items: safe_item_mask(&s, 1048, pre_v_dmax), allow_yellow: true, allow_blue: true, allow_keydoor: false, allow_lava: true, max_enemy_dmg: 5000, hard_protect: true, ..Default::default() };
                if let Some(hit) = find_nearest_target(&s, wd, ce, sc, &tbits, false, o_rg) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    if !clear_path_to(&mut s, wd, ce, sc, hf, hx, hy, o_rg) { break; }
                } else { break; }
                if (1048 - s.atk) % 3 == 0 && s.money >= 20 + s.shop_3f_times + if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 } { break; }
            }
        }
        // If s.atk is 1 mod 3 away from 1048 (e.g. 1047 -> would waste +2 overshoot on 3F +3!), spend 20 EXP on 7F +1 ATK -> saves $180 (+3 DEF - 2 DEF = +1 NET DEF = +14,243 HP!)
        if s.atk < 1048 && (1048 - s.atk) % 3 == 1 && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]);
        }
        let kg_kd = if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 };
        let cur_d_k = s.def;
        // CRITICAL: Allow max_a = 1049 so at A=1046 (2 short of 1048), tune_stats buys 3F +3 ATK ($180 = 3 DEF cost, A=1049)
        // instead of burning 40 EXP on 2x 7F +1 ATK (4 DEF cost -> loses -1 full DEF = -14,243 HP!!).
        let pre_v_amax = s.atk.max(1049);
        let _ = tune_stats(&mut s, wd, ce, sc, 1048, pre_v_amax, cur_d_k, pre_v_dmax, 99, kg_kd, 0);
        // Only buy 3F +3 ATK (never B5F +6 ATK -> 1052 overshoot!) if 1-2 short of 1048!
        if s.atk < 1048 && s.money >= 20 + s.shop_3f_times + kg_kd {
            let _ = shop_action(&mut s, wd, ce, sc, SHOP_3F, &[1]);
        }
        // If STILL short of A=1048 (e.g. save_b15_rk_for_weak with E>=50!), spend leftover EXP on B7F +3 ATK / 7F +1 ATK!
        while s.atk < 1048 && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[1]) { break; }
        }
        while s.atk < 1048 && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[1]) { break; }
        }
        // If defer_rw_sd spared optional redWizards, sweep them RIGHT HERE at A>=1048 (-62 dmg vs -168!) BEFORE final DEF/HP tune!
        if g.defer_rw_sd {
            let cur_ak_rw = s.atk;
            let k_rw_k = sweep_enemy_type(&mut s, wd, ce, sc, e_rw, cur_ak_rw, pre_v_dmax, k_prot, true, true, true, 1500, false, |_, _, _| false);
            if verbose && k_rw_k > 0 { eprintln!("    -> [Stage K] deferred redWizards swept @ A={}: {}", s.atk, k_rw_k); }
            let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
            if (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
                if s.items[IT_RED_KEY] > 0 { let n = s.items[IT_RED_KEY] as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![2i8; n]); }
                if s.items[IT_BLUE_KEY] > need_b { let n = (s.items[IT_BLUE_KEY] - need_b) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![1i8; n]); }
                if s.items[IT_YELLOW_KEY] > need_y { let n = (s.items[IT_YELLOW_KEY] - need_y) as usize; let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; n]); }
            }
        }
        let kg_kd2 = if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 };
        let cur_a_k = s.atk.max(1048);
        let _ = tune_stats(&mut s, wd, ce, sc, cur_a_k, cur_a_k, pre_v_dmin, pre_v_dmax, 99, kg_kd2, 0);
        // Only sell the 1 reserved base14 YK (+$10) if it actually unlocks one more 3F/B5F DEF buy (+42k HP!);
        // otherwise keep it to grab base14(1,6)+(3,6) (+2,200 HP) with ZERO $20 round-trip waste!
        let c3_chk = 20 + s.shop_3f_times;
        let cb_chk = 50 + 2 * s.shop_b5f_times;
        if s.def < pre_v_dmax && s.items[IT_YELLOW_KEY] > need_y && (s.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            let ex_y = (s.items[IT_YELLOW_KEY] - need_y) as i32;
            if (s.money < c3_chk + kg_kd2 && s.money + ex_y * 10 >= c3_chk + kg_kd2)
                || (s.money < cb_chk + kg_kd2 && s.money + ex_y * 10 >= cb_chk + kg_kd2)
            {
                let _ = shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &vec![0i8; ex_y as usize]);
                let _ = tune_stats(&mut s, wd, ce, sc, cur_a_k, cur_a_k, pre_v_dmin, pre_v_dmax, 99, kg_kd2, 0);
            }
        }
        // Spend ALL leftover EXP on DEF with EXACT coin-change (20E->+2D & 50E->+5D have identical 0.100 D/E!):
        // First strip 20E until (E/10)%5 == 0 (for any E>=40, 50a+20b hits EVERY multiple of 10 with ZERO wasted 10E -> +14,243 HP!).
        while s.def + 2 <= pre_v_dmax && s.exp >= 40 && (s.exp / 10) % 5 != 0 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[2]) { break; }
        }
        while s.def + 5 <= pre_v_dmax && s.exp >= 50 && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            if s.def >= 1497 && s.exp >= 190 && s.atk + 10 <= 1198 && s.def + 10 <= pre_v_dmax {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
            } else {
                if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[2]) { break; }
            }
        }
        while s.def + 2 <= pre_v_dmax && s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_7F, &[2]) { break; }
        }
        // Always ensure final base25(6,11) keydoor before spending surplus gold on x4 HP!
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
        let _ = ensure_keys(&mut s, wd, ce, sc, need_y, need_b);
        let kg_kd3 = if s.items[IT_KEYDOOR] == 0 { 150 } else { 0 };
        // SURPLUS-GOLD & DEAD-CASH POTION HARVEST (+2,200..+5,600 HP FREE!):
        // Whenever D >= 1497 (Vamp maxed) OR leftover cash < c3/cb (dead cash that cannot buy any more DEF!),
        // spend $20/$80 on high-value zero-lava potions (base14(1,6)+(3,6) = +2,200 HP for $20; main4(2,4) = +1,600 HP for $20; base15(5,3..5) = +800..+1,800 HP for $80)!
        let c3_k = 20 + s.shop_3f_times;
        let cb_k = 50 + 2 * s.shop_b5f_times;
        let can_buy_more_def = s.def < pre_v_dmax && (s.money >= c3_k + kg_kd3 || s.money >= cb_k + kg_kd3);
        if (s.def >= 1497 || !can_buy_more_def) && s.atk >= 1048 {
            if (s.get_block(wd.f_base14, 1, 6) == 32 || s.get_block(wd.f_base14, 3, 6) == 31) && (s.items[IT_YELLOW_KEY] > need_y || s.money >= 20 + kg_kd3) {
                let _ = ensure_keys(&mut s, wd, ce, sc, need_y + 1, need_b);
                let _ = go_cell(&mut s, ce, sc, wd.f_base14, 1, 6, false, 1198, pre_v_dmax, k_prot, false, false, false, 5000);
                let _ = go_cell(&mut s, ce, sc, wd.f_base14, 3, 6, false, 1198, pre_v_dmax, k_prot, false, false, false, 5000);
            }
            if s.get_block(wd.f_main4, 2, 4) == 32 && (s.items[IT_YELLOW_KEY] > need_y || s.money >= 20 + kg_kd3) {
                let _ = ensure_keys(&mut s, wd, ce, sc, need_y + 1, need_b);
                let _ = go_cell(&mut s, ce, sc, wd.f_main4, 2, 4, false, 1198, pre_v_dmax, k_prot, false, false, false, 5000);
            }
            if s.get_block(wd.f_base15, 5, 5) == 31 && (s.items[IT_BLUE_KEY] > need_b || s.money >= 80 + kg_kd3) {
                let _ = ensure_keys(&mut s, wd, ce, sc, need_y, need_b + 1);
                for &py in &[5usize, 4, 3] {
                    let _ = go_cell(&mut s, ce, sc, wd.f_base15, 5, py, false, 1198, pre_v_dmax, k_prot, false, false, false, 5000);
                }
            }
            let _ = ensure_shop_floor(&mut s, wd, ce, sc);
        }
        // Spend any leftover gold on HP (multiplied x4!) — ONLY after DEF reached pre_v_dmin (or cannot afford DEF)!
        loop {
            let c3 = 20 + s.shop_3f_times;
            let cb = 50 + 2 * s.shop_b5f_times;
            if 500 * cb >= 800 * c3 && s.money >= c3 + kg_kd3 { if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
            else if s.money >= cb + kg_kd3 { if !shop_action(&mut s, wd, ce, sc, SHOP_B5F, &[0]) { break; } }
            else if s.money >= c3 + kg_kd3 { if !shop_action(&mut s, wd, ce, sc, SHOP_3F, &[0]) { break; } }
            else { break; }
        }
    }
    log_stage!("PRE_X4");

    // Drink Super Potion #1 (base18 6,1 -> x2) & Super Potion #2 (MOTA7 6,1 -> x2) -> x4 TOTAL!
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 2, ClearOpts { adjacent_goal: true, ..Default::default() }) { return Err(5); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 6, 2, MODE_AUTO, true) { return Err(6); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 6, 1, MODE_AUTO, true) { return Err(7); }
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 6, 1, ClearOpts { step_protect_items: 0, ..Default::default() }) { return Err(8); }
    log_stage!("POST_X4");

    // Enter base25 -> Vamp (+1,001,135!) -> MOTA8 Victory!
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 6, 1, ClearOpts { max_enemy_dmg: 100_000, ..Default::default() }) { return Err(9); }
    if s.floor as usize != wd.f_base25 { return Err(10); }
    for (bx, by) in [(5, 1), (4, 1), (7, 1), (8, 1), (4, 4), (8, 4), (5, 5), (7, 5)] {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) { return Err(11); }
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 6, MODE_AUTO, true) { return Err(12); }
    let _vd = s.enemy_damage(wd, ce, e_vamp);
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 7, MODE_AUTO, true) { return Err(13); }
    for (bx, by) in [(5, 7), (7, 7), (6, 9)] {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) { return Err(14); }
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 10, MODE_KNIFE, true) { return Err(15); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_KEYDOOR, true) { return Err(16); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_AUTO, true) { return Err(17); }
    if s.floor as usize != wd.f_mota8 { return Err(18); }
    for my in (1..=10).rev() {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota8, 6, my, MODE_AUTO, true) { return Err(19); }
    }
    if s.active_dialog == 7 { s.apply_dialog_choice(wd, 1); }
    if !s.won { return Err(20); }
    if verbose {
        let mut rem_en = 0usize;
        let mut rem_rg = 0usize;
        let mut rem_bg = 0usize;
        let mut rem_lv = 0usize;
        for f in 0..NUM_FLOORS {
            for ci in 0..FLOOR_CELLS {
                let b = s.get_block_cell(f * FLOOR_CELLS + ci) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY { rem_en += 1; }
                else if b == 27 { rem_rg += 1; }
                else if b == 28 { rem_bg += 1; }
                else if b == 320 { rem_lv += 1; }
            }
        }
        eprintln!(
            "    -> [FINAL] s3f={} sb5f={} rem_en={} rem_gems={}/{}/lv={} m6rd={}/{}",
            s.shop_3f_times, s.shop_b5f_times, rem_en, rem_rg, rem_bg, rem_lv,
            (s.get_block(wd.f_mota6, 4, 7) == 19) as u8,
            (s.get_block(wd.f_mota6, 8, 7) == 19) as u8
        );
    }
    log_stage!("VICTORY");
    Ok(s)
}

pub fn run_sage_wr_optimize(wd: Arc<WorldData>, prefix_path: &str, trials: usize, threads: usize, out_path: Option<String>) {
    println!("=== 24-CORE EXACT 0-HP SAGE (贤者之证) WR HUNTER | target > 41,923,732 HP | trials={} threads={} ===", trials, threads);
    let tokens = load_route_tokens(prefix_path);
    let full_len = tokens.len();
    // If a custom prefix file (e.g. Beam-DP prefix_2291_dp_hp5.json) has < 6000 tokens, run directly from its exact end!
    let is_custom_pfx = full_len < 6000;
    let pfx_573 = Arc::new(build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { 573 }, false));
    let pfx_1178 = Arc::new(build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { 1178 }, false));
    let pfx_1390 = Arc::new(build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { 1390 }, false));
    let pfx_3686 = Arc::new(build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { 3686 }, false));
    let pfx_6177 = Arc::new(build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { 6177 }, false));

    // Diagnostic verbose run!
    let mut ce0 = CombatEngine::new();
    let mut sc0 = SearchScratch::new();
    let mut def_g = SageWrGenome::default_wr();
    let mut best_init_hp = i64::MIN / 2;
    let diag_cases: Vec<(usize, &Arc<GameState>, u8, i32, u8)> = if is_custom_pfx {
        vec![(full_len, &pfx_3686, 6, 12, 16)]
    } else {
        vec![
            (1178usize, &pfx_1178, 0u8, 12i32, 16u8),
            (1178usize, &pfx_1178, 1u8, 12i32, 16u8),
            (1178usize, &pfx_1178, 2u8, 18i32, 16u8),
            (1178usize, &pfx_1178, 3u8, 18i32, 16u8),
            (1178usize, &pfx_1178, 4u8, 24i32, 16u8),
            (1178usize, &pfx_1178, 5u8, 24i32, 16u8),
            (3686usize, &pfx_3686, 6u8, 12i32, 16u8),
            (6177usize, &pfx_6177, 6u8, 12i32, 16u8),
        ]
    };
    for &(pact, pfx, max_hp, lead, d7) in &diag_cases {
        let mut gg = SageWrGenome::default_wr();
        gg.prefix_act = pact;
        gg.s_neg1_max_hp = max_hp;
        gg.s_neg1_atk_lead = lead;
        gg.s_neg1_7f_def_max = d7;
        let t_d = Instant::now();
        match solve_sage_wr(&wd, pfx, &mut ce0, &mut sc0, &gg, true) {
            Ok(st) => {
                println!(
                    "  [DEFAULT(act#{} hp={}) {:.2}ms] WON! HP = {:>12} (vs 38,931,109: {:+}, vs H5Mota WR 41,923,732: {:+}) | LV={} A={}({}) D={}({}) AGI={}",
                    pact, max_hp, t_d.elapsed().as_secs_f64() * 1000.0, st.hp, st.hp - 38_931_109, st.hp - 41_923_732,
                    st.lv, st.atk, st.atk_critical, st.def, st.def_critical, st.agi
                );
                if st.hp > best_init_hp { best_init_hp = st.hp; def_g = gg; }
            }
            Err(code) => println!("  [DEFAULT(act#{} hp={}) {:.2}ms] Failed at stage {}", pact, max_hp, t_d.elapsed().as_secs_f64() * 1000.0, code),
        }
    }
    // Targeted high-leverage WR diagnostics!
    // (lbl, a930, m10, drw, b24lv, dps, sf68, lm6)
    let lever_tests: Vec<(&str, bool, bool, bool, bool, bool, bool, bool)> = vec![
        ("std+clean",        false, false, false, false, false, false, false),
        ("std+dps",          false, false, false, false, true,  false, false),
        ("std+drw",          false, false, true,  false, false, false, false),
        ("std+dps+drw",      false, false, true,  false, true,  false, false),
        ("std+930+dps+drw",  true,  false, true,  false, true,  false, false),
        ("std+dps+drw+m10",  false, true,  true,  false, true,  true,  false),
        ("std+930+dps+m10",  true,  true,  true,  false, true,  true,  false),
        ("std+930+b24lv",    true,  false, true,  true,  true,  false, false),
    ];
    for &(lbl, a930, m10, drw, b24lv, dps, sf68, lm6) in &lever_tests {
        let mut gg = def_g.clone();
        gg.b15_split_c = a930;
        gg.early_b21_in_c = false;
        gg.s0_pre_b6_lv = 3;
        gg.bg_at_lv3 = false;
        gg.early_mota7_mode = 2;
        gg.yk_all_at_lv3 = false;
        gg.defer_mota10_after_s5 = m10;
        gg.save_b15_rk_for_weak = true;
        gg.late_mota6_atk = lm6;
        gg.defer_ps_to_1341 = dps;
        gg.b24_early_dk_at_pb = true;
        gg.defer_wk_s0 = true;
        gg.defer_rw_sd = drw;
        gg.stage_f_ps_for_lv68 = sf68;
        gg.weak_rs_superchain = false;
        gg.early_gg23_at_1083 = true;
        gg.grab_b24_lvup = b24lv;
        gg.early_dragon_at_820 = false;
        gg.bypass_b9_yk = false;
        gg.use_b7f_lv_mid = 26;
        let t_d = Instant::now();
        match solve_sage_wr(&wd, &pfx_3686, &mut ce0, &mut sc0, &gg, true) {
            Ok(st) => {
                println!(
                    "  [LEVER({}) {:.2}ms] WON! HP = {:>12} (WR gap: {:+}) | LV={} A={}({}) D={}({}) AGI={}",
                    lbl, t_d.elapsed().as_secs_f64() * 1000.0, st.hp, st.hp - 41_923_732,
                    st.lv, st.atk, st.atk_critical, st.def, st.def_critical, st.agi
                );
                if st.hp > best_init_hp { best_init_hp = st.hp; def_g = gg; }
            }
            Err(code) => println!("  [LEVER({}) {:.2}ms] Failed at stage {}", lbl, t_d.elapsed().as_secs_f64() * 1000.0, code),
        }
    }

    if trials <= 1 {
        if let Some(path) = out_path {
            let pfx_rec = build_prefix_state(&wd, &tokens, def_g.prefix_act, true);
            if let Ok(rec) = solve_sage_wr(&wd, &pfx_rec, &mut ce0, &mut sc0, &def_g, false) {
                let json = rec.export_route_json(&wd);
                fs::write(&path, &json).expect("Failed to write debug route");
                println!("  Saved act#{} debug route ({} actions, HP={}) -> {}", def_g.prefix_act, rec.route.len() + 1, rec.hp, path);
            }
        }
        return;
    }

    let t0 = Instant::now();
    let best_hp = Arc::new(AtomicI64::new(best_init_hp));
    let done_cnt = Arc::new(AtomicUsize::new(0));
    let ok_cnt = Arc::new(AtomicUsize::new(0));
    let best_genome = Arc::new(Mutex::new(def_g.clone()));

    let per_thread = (trials + threads - 1) / threads;
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        let wd = Arc::clone(&wd);
        let p573 = Arc::clone(&pfx_573);
        let p1178 = Arc::clone(&pfx_1178);
        let p1390 = Arc::clone(&pfx_1390);
        let p3686 = Arc::clone(&pfx_3686);
        let p6177 = Arc::clone(&pfx_6177);
        let best_hp = Arc::clone(&best_hp);
        let done_cnt = Arc::clone(&done_cnt);
        let ok_cnt = Arc::clone(&ok_cnt);
        let best_genome = Arc::clone(&best_genome);
        let init_g = def_g.clone();

        handles.push(thread::spawn(move || {
            let mut ce = CombatEngine::new();
            let mut sc = SearchScratch::new();
            let mut rng = XorShift64(0xD1B54A32D192ED03u64 ^ ((tid as u64 + 1) * 0x9E3779B97F4A7C15));
            let mut local_best_hp: i64 = best_init_hp;
            let mut local_best = init_g;
            if !is_custom_pfx {
                local_best.prefix_act = match tid % 5 { 0 => 573, 1 => 1178, 2 => 1390, 3 => 3686, _ => 6177 };
            }

            for iter in 0..per_thread {
                let progress = iter as f64 / per_thread.max(1) as f64;
                if iter > 0 && iter % 8 == 0 {
                    let ghp = best_hp.load(Ordering::Relaxed);
                    if ghp > local_best_hp {
                        local_best = best_genome.lock().unwrap().clone();
                        local_best_hp = ghp;
                    }
                }
                let cand = if iter == 0 {
                    local_best.clone()
                } else {
                    let temp = if progress < 0.4 { 1.0 } else if progress < 0.75 { 0.45 } else { 0.2 };
                    local_best.mutate(&mut rng, temp)
                };
                let pfx: &GameState = match cand.prefix_act { 573 => &p573, 1178 => &p1178, 1390 => &p1390, 3686 => &p3686, _ => &p6177 };
                if let Ok(st) = solve_sage_wr(&wd, pfx, &mut ce, &mut sc, &cand, false) {
                    ok_cnt.fetch_add(1, Ordering::Relaxed);
                    if st.hp > local_best_hp {
                        local_best_hp = st.hp;
                        local_best = cand.clone();
                        let prev = best_hp.fetch_max(st.hp, Ordering::SeqCst);
                        if st.hp > prev {
                            *best_genome.lock().unwrap() = cand;
                            println!(
                                "  [{:5.2}s | done={:4}] NEW BEST SAGE HP = {:>12} (WR gap: {:+}) | pfx={} LV={} A={}({}) D={}({}) AGI={} | m7={} dr820={} wk1={} wk2={} s20={} s15={} gg1083={} yk3={}",
                                t0.elapsed().as_secs_f64(),
                                done_cnt.load(Ordering::Relaxed) + 1,
                                st.hp, st.hp - 41_923_732,
                                local_best.prefix_act, st.lv, st.atk, st.atk_critical, st.def, st.def_critical, st.agi,
                                local_best.early_mota7_mode, local_best.early_dragon_at_820 as u8,
                                local_best.weak_sweep1_soldiers as u8, local_best.weak_sweep2_rks as u8,
                                local_best.save_b20_rk_for_weak as u8, local_best.save_b15_rk_for_weak as u8,
                                local_best.early_gg23_at_1083 as u8, local_best.yk_all_at_lv3 as u8
                            );
                        }
                    }
                }
                done_cnt.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for h in handles { h.join().unwrap(); }

    let champ_g = best_genome.lock().unwrap().clone();
    println!(
        "\nCompleted {} trials ({} wins) in {:.2}s | Best Genome: {:?}",
        done_cnt.load(Ordering::Relaxed), ok_cnt.load(Ordering::Relaxed), t0.elapsed().as_secs_f64(), champ_g
    );

    // Re-run champion with record_route=true from step 0 and export!
    let full_prefix = build_prefix_state(&wd, &tokens, if is_custom_pfx { full_len } else { champ_g.prefix_act }, true);
    let mut ce = CombatEngine::new();
    let mut sc = SearchScratch::new();
    if let Ok(champ) = solve_sage_wr(&wd, &full_prefix, &mut ce, &mut sc, &champ_g, true) {
        println!(
            "\n>>> CHAMPION SAGE 0-HP ROUTE: HP = {} (vs H5Mota WR 41,923,732: {:+}) | LV={} A={}({}) D={}({}) AGI={} | actions={}",
            champ.hp, champ.hp - 41_923_732, champ.lv, champ.atk, champ.atk_critical, champ.def, champ.def_critical, champ.agi, champ.route.len()
        );
        if let Some(op) = out_path {
            let json = champ.export_route_json(&wd);
            fs::write(&op, &json).expect("Failed to write route json");
            println!("    Exported 0-HP verified route -> {} ({} bytes)", op, json.len());
        }
    }
}

/// Stratified 24-Core Exact 0-HP Beam-DP for Stage -1 (main0..main15 SHOP_ACQ).
/// Searches for the global minimum (hp_buys, lv7_buys) prefix to reach main15(9,1) SHOP_ACQ!
pub fn run_stage_neg1_beam(wd: Arc<WorldData>, prefix_path: &str, start_act: usize, max_hp_cap: u8, max_lv7_cap: u8, max_def7_cap: u8, beam_per_stratum: usize, no_shield3: bool, out_prefix: &str) {
    use std::collections::HashMap;
    let t0 = Instant::now();
    println!(
        "=== STAGE -1 EXACT 0-HP BEAM-DP | start_act={} max_hp={} max_lv7={} max_def7={} beam/stratum={} no_shield3={} ===",
        start_act, max_hp_cap, max_lv7_cap, max_def7_cap, beam_per_stratum, no_shield3
    );
    let tokens = load_route_tokens(prefix_path);
    let root = build_prefix_state(&wd, &tokens, start_act, true);
    println!(
        "  Root state: floor={}({},{}) HP={} LV={} A={}({}) D={}({}) $={} E={} s3f={} K={}/{}/{}",
        wd.floor_ids[root.floor as usize], root.x, root.y, root.hp, root.lv,
        root.atk, root.atk_critical, root.def, root.def_critical,
        root.money, root.exp, root.shop_3f_times,
        root.items[0], root.items[1], root.items[2]
    );

    let bit = |e: usize| -> u64 { if e < 64 { 1u64 << e } else { 0 } };
    let e_oc = wd.enemy_idx("octopus");
    let e_zk = wd.enemy_idx("zombieKnight");
    let e_bk = wd.enemy_idx("blueKnight");
    let e_gs = wd.enemy_idx("ghostSkeleton");
    let e_bg = wd.enemy_idx("blueGuard");
    let e_so = wd.enemy_idx("soldier");
    let e_rb = wd.enemy_idx("redBat");
    let e_sw = wd.enemy_idx("swordsman");
    let e_rp = wd.enemy_idx("redPriest");
    let prot_base: u64 = bit(e_oc) | bit(e_zk) | bit(e_bk) | bit(e_gs) | bit(e_bg) | bit(e_so) | bit(e_sw);

    #[derive(Clone)]
    struct Node {
        s: GameState,
        hp_buys: u8,
        lv7_buys: u8,
        def7_buys: u8,
    }

    fn max_main_fl(wd: &WorldData, s: &GameState) -> u8 {
        for (idx, &f) in [
            wd.f_main15, wd.f_main14, wd.f_main13, wd.f_main12, wd.f_main11,
            wd.f_main10, wd.f_main9, wd.f_main8, wd.f_main7, wd.f_main6, wd.f_main5, wd.f_main4,
            wd.f_main3, wd.f_main2, wd.f_main1, wd.f_main0,
        ].iter().enumerate() {
            if ((s.visited >> f) & 1) != 0 { return (15 - idx) as u8; }
        }
        0
    }

    fn auto_free(wd: &WorldData, s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, prot_base: u64) {
        if s.floor as usize == wd.f_main10 { return; }
        if ((s.visited >> wd.f_main8) & 1) != 0 && s.items[IT_FLY] == 0 {
            let o = ClearOpts { protected_mask: prot_base, allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: 0, adjacent_goal: true, hard_protect: true, ..Default::default() };
            if clear_path_to(s, wd, ce, sc, wd.f_main8, 10, 8, o) {
                let _ = goto_and_act(s, wd, ce, sc, wd.f_main8, 10, 8, MODE_AUTO, true);
            }
        }
        for _ in 0..40 {
            let mut tbits = [0u64; 151];
            let mut any_item = false;
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                let base = f * FLOOR_CELLS;
                for ci in 0..FLOOR_CELLS {
                    let b = s.get_block_cell(base + ci);
                    if matches!(b, 21 | 22 | 23 | 26 | 27 | 28 | 29 | 31 | 32 | 35 | 63 | 320) {
                        tbits[(base + ci) >> 6] |= 1u64 << ((base + ci) & 63);
                        any_item = true;
                    }
                }
            }
            let o = ClearOpts { protected_mask: prot_base, step_protect_items: (1 << 0) | (1 << 1) | (1 << 2), allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: 0, hard_protect: true, ..Default::default() };
            if any_item {
                if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, o) {
                    let (hf, hx, hy) = unpack_cell(hit);
                    if clear_path_to(s, wd, ce, sc, hf, hx, hy, o) { continue; }
                }
            }
            // Pure-dominance 0-dmg, 0-door non-protected enemy sweep (strictly free gold + EXP + unlocks behind them!)
            let mut ebits = [0u64; 151];
            let mut any_en = false;
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                let base = f * FLOOR_CELLS;
                for ci in 0..FLOOR_CELLS {
                    let b = s.get_block_cell(base + ci) as usize;
                    if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                        let eid = wd.block_enemy[b] as usize;
                        let ebit = if eid < 64 { 1u64 << eid } else { 0 };
                        if (prot_base & ebit) != 0 { continue; }
                        let dmg = s.enemy_damage(wd, ce, eid);
                        if dmg == 0 {
                            ebits[(base + ci) >> 6] |= 1u64 << ((base + ci) & 63);
                            any_en = true;
                        }
                    }
                }
            }
            if !any_en { break; }
            let oe = ClearOpts { adjacent_goal: true, ..o };
            let Some(hit) = find_nearest_target(s, wd, ce, sc, &ebits, true, oe) else { break; };
            let (hf, hx, hy) = unpack_cell(hit);
            if !clear_path_to(s, wd, ce, sc, hf, hx, hy, oe) || !goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, true) { break; }
        }
    }

    fn push_child(
        wd: &WorldData,
        ce: &mut CombatEngine,
        sc: &mut SearchScratch,
        prot_base: u64,
        out: &mut Vec<Node>,
        wins: &mut Vec<Node>,
        mut ns: GameState,
        hp_b: u8,
        lv7_b: u8,
        def7_b: u8,
    ) {
        auto_free(wd, &mut ns, ce, sc, prot_base);
        if (ns.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
            wins.push(Node { s: ns, hp_buys: hp_b, lv7_buys: lv7_b, def7_buys: def7_b });
        } else {
            out.push(Node { s: ns, hp_buys: hp_b, lv7_buys: lv7_b, def7_buys: def7_b });
        }
    }

    let mut root_n = Node { s: root, hp_buys: 0, lv7_buys: 0, def7_buys: 0 };
    {
        let mut ce0 = CombatEngine::new();
        let mut sc0 = SearchScratch::new();
        auto_free(&wd, &mut root_n.s, &mut ce0, &mut sc0, prot_base);
    }

    let mut beam: Vec<Node> = vec![root_n];
    let mut best_winners: HashMap<(u8, u8, u8, u8), Node> = HashMap::new();

    let score_node = |n: &Node| -> i64 {
        let s = &n.s;
        let mf = max_main_fl(&wd, s) as i64;
        let sw1_bonus = if s.atk_critical >= 10 { 500 } else { 0 };
        let sh3_bonus = if s.def_critical >= 30 { 250 } else { 0 };
        let fly_bonus = if s.items[IT_FLY] > 0 { 1200 } else { 0 };
        let sk_bonus = if (s.shops_visited & (1u8 << SHOP_KEY)) != 0 { 250 } else { 0 };
        let s7_bonus = if (s.shops_visited & (1u8 << SHOP_7F)) != 0 { 400 } else { 0 };
        let s3_bonus = if (s.shops_visited & (1u8 << SHOP_3F)) != 0 { 350 } else { 0 };
        let rb_bonus = if s.atk >= 150 { 1100 } else if s.atk >= 125 { 850 } else if s.atk >= 105 { 650 } else if s.atk >= 87 { 480 } else if s.atk >= 71 { 340 } else if s.atk >= 69 { 180 } else { 0 };
        let m12_def_bonus = if mf >= 10 { (s.def as i64).min(180) * 45 } else { 0 };
        // Reward DEF-first survival on main10..14 (A<=78, D=95..110 beats main11..14 with hp=0..1 & def7=0!)
        let stat_score = if mf <= 9 {
            (s.atk as i64) * 155 + (s.def as i64) * 105
        } else {
            (s.atk as i64) * 115 + (s.def as i64) * 165
        };
        mf * 700 + sw1_bonus + sh3_bonus + fly_bonus + sk_bonus + s7_bonus + s3_bonus + rb_bonus + m12_def_bonus
            - (n.hp_buys as i64) * 180
            - if no_shield3 { 0 } else { (n.def7_buys as i64) * 90 }
            + s.hp.min(750) * 3 + s.hp / 2
            + stat_score
            + (s.money as i64) * 3
            + (s.exp as i64) * 8
            + (s.items[IT_YELLOW_KEY].min(4) as i64) * 260 + (s.items[IT_YELLOW_KEY] as i64) * 40
            + (s.items[IT_BLUE_KEY].min(3) as i64) * 320 + (s.items[IT_BLUE_KEY] as i64) * 60
            + (s.items[IT_RED_KEY] as i64) * 200
    };

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(8).min(24);

    for depth in 0..170 {
        if beam.is_empty() { break; }
        let chunk_sz = (beam.len() + threads - 1) / threads;
        let wd_arc = Arc::clone(&wd);
        let chunks: Vec<Vec<Node>> = beam.chunks(chunk_sz.max(1)).map(|c| c.to_vec()).collect();
        let mut handles = Vec::with_capacity(chunks.len());

        for chunk in chunks {
            let wd = Arc::clone(&wd_arc);
            handles.push(thread::spawn(move || {
                let mut ce = CombatEngine::new();
                let mut sc = SearchScratch::new();
                let mut out: Vec<Node> = Vec::with_capacity(chunk.len() * 12);
                let mut wins: Vec<Node> = Vec::new();
                let prot_m = prot_base | (if e_rb < 64 { 1u64 << e_rb } else { 0 });
                let prot_mrp = prot_m | (if e_rp < 64 { 1u64 << e_rp } else { 0 });

                for node in chunk {
                    let s0 = &node.s;
                    if (s0.shops_visited & (1u8 << SHOP_ACQ)) != 0 {
                        wins.push(node);
                        continue;
                    }
                    let mf = max_main_fl(&wd, s0);
                    // main11->main12 uses COL 8 (3 YKs, 0 BKs, +$207 moneyPocket at (8,9)!!), and main11(11,1)->main10 gives +1 YK/+1 BK/+1 RK!
                    let need_bk = if mf >= 13 && mf < 15 { 1 } else { 0 };
                    let need_yk = if (s0.shops_visited & (1u8 << SHOP_KEY)) != 0 { 0 }
                        else if mf >= 9 && mf < 11 { 2 }
                        else if mf == 11 && s0.get_block(wd.f_main11, 8, 9) == 63 { 3 }
                        else if mf == 11 || mf == 12 { 1 }
                        else { 0 };

                    // 1. Shop buys (3F ATK/DEF/HP in 1x and 3x bursts, 7F DEF/LV)
                    if ensure_shop_floor(&mut s0.clone(), &wd, &mut ce, &mut sc) {
                        let c3 = 20 + s0.shop_3f_times;
                        if s0.money >= c3 {
                            for &ch in &[1i8, 2i8] {
                                // Uncapped ATK-first exploration (Chinese MHT strategy: rush ATK to 100..165 to 1-2 shot Zone 1 monsters with 0 HP buys!)
                                if ch == 1 && s0.atk >= 175 { continue; }
                                let mut ns = s0.clone();
                                if shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_3F, &[ch]) {
                                    push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, node.def7_buys);
                                    // Also branch 2x and 4x all-in bursts when rich so beam reaches A=100..165 / D=80..150 quickly!
                                    let mut n_more = 0;
                                    while n_more < 4 && (ch != 1 || ns.atk < 175) && ns.money >= 20 + ns.shop_3f_times && shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_3F, &[ch]) {
                                        n_more += 1;
                                        if n_more == 1 {
                                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, node.def7_buys);
                                        }
                                    }
                                    if n_more >= 2 {
                                        push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                                    }
                                }
                            }
                            if node.hp_buys < max_hp_cap && s0.hp < 650 && mf >= 6 {
                                let mut ns = s0.clone();
                                if shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_3F, &[0]) {
                                    push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys + 1, node.lv7_buys, node.def7_buys);
                                }
                            }
                        }
                        if (s0.shops_visited & (1u8 << SHOP_7F)) != 0 {
                            // Allow def7_buys < max_def7_cap in 1x, 2x, and all-in bursts!
                            if s0.exp >= 20 && node.def7_buys < max_def7_cap {
                                let mut ns = s0.clone();
                                if shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_7F, &[2]) {
                                    push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, node.def7_buys + 1);
                                    let mut d7_c = node.def7_buys + 1;
                                    if ns.exp >= 20 && d7_c < max_def7_cap && shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_7F, &[2]) {
                                        d7_c += 1;
                                        push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, d7_c);
                                        let mut more = false;
                                        while ns.exp >= 20 && d7_c < max_def7_cap && shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_7F, &[2]) {
                                            d7_c += 1;
                                            more = true;
                                        }
                                        if more {
                                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, d7_c);
                                        }
                                    }
                                }
                            }
                            if s0.exp >= 70 && node.lv7_buys < max_lv7_cap {
                                let mut ns = s0.clone();
                                if shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_7F, &[0]) {
                                    push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys + 1, node.def7_buys);
                                }
                            }
                        }
                    }

                    // 2. Milestones (main3..main15!)
                    let dl_mile = (s0.hp - 1).max(0).min(2400) as i32;

                    // main3(4,8) SHOP_3F (when starting at act#210 before SHOP_3F is visited!)
                    if (s0.shops_visited & (1u8 << SHOP_3F)) == 0 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main3, 4, 8, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main3, 4, 8, MODE_AUTO, true) {
                                if ns.active_shop == SHOP_3F as u8 { let _ = ns.apply_shop_choice(SHOP_3F as u8, -1); }
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // main4(8,4) Lvupfly (+5A/+5D/+150 HP!) & main4(4,6) sword1 (+8 ATK, ac=10!)
                    if s0.get_block(wd.f_main4, 8, 4) == 320 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 8, 4, o) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    if s0.get_block(wd.f_main4, 4, 6) == 35 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 4, 6, o) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    // main4(7,4) NPC ($15 -> +200 HP!)
                    if s0.get_block(wd.f_main4, 7, 4) == 122 && s0.money >= 15 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 7, 4, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 7, 4, MODE_AUTO, true) && ns.active_dialog == 1 {
                                let _ = ns.apply_dialog_choice(&wd, 0);
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // main5(8,1) NPC ($40 -> +4 ATK!)
                    if ((s0.visited >> wd.f_main5) & 1) != 0 && s0.get_block(wd.f_main5, 8, 1) == 122 && s0.money >= 40 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main5, 8, 1, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main5, 8, 1, MODE_AUTO, true) && ns.active_dialog == 2 {
                                let _ = ns.apply_dialog_choice(&wd, 0);
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // main0 -> main1 -> main2 -> main3 -> main4 -> main5 -> main6 -> main7 climbs (exact stair coords!)
                    for &(fl, ux, uy, nxt, allow_bd_c) in &[
                        (wd.f_main0, 6usize, 2usize, wd.f_main1, false),
                        (wd.f_main1, 8, 2, wd.f_main2, false),
                        (wd.f_main2, 8, 10, wd.f_main3, false),
                        (wd.f_main2, 10, 10, wd.f_main3, false),
                        (wd.f_main3, 2, 9, wd.f_main4, false),
                        (wd.f_main3, 1, 6, wd.f_main4, true),
                        (wd.f_main3, 2, 2, wd.f_main4, false),
                        (wd.f_main4, 6, 6, wd.f_main5, true),
                        (wd.f_main5, 6, 1, wd.f_main6, false),
                        (wd.f_main6, 8, 11, wd.f_main7, false),
                        (wd.f_main6, 3, 1, wd.f_main7, false),
                    ] {
                        if ((s0.visited >> fl) & 1) != 0 && ((s0.visited >> nxt) & 1) == 0 {
                            let mut ns = s0.clone();
                            let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: allow_bd_c, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, fl, ux, uy, o) && ((ns.visited >> nxt) & 1) != 0 {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // Also allow crossing main3(1,6)->main4(1,6) & main3(2,2)->main4(2,2) AFTER main4 is visited (reaches sword1(4,6) & Lvupfly(8,4)!)
                    if ((s0.visited >> wd.f_main4) & 1) != 0 {
                        if s0.get_block(wd.f_main4, 4, 6) == 35 {
                            let mut ns = s0.clone();
                            let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 4, 6, o) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                        if s0.get_block(wd.f_main4, 8, 4) == 320 {
                            let mut ns = s0.clone();
                            let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main4, 8, 4, o) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }

                    // main8(10,8) IT_FLY (needed when starting from main4..main7!)
                    if ((s0.visited >> wd.f_main8) & 1) != 0 && s0.items[IT_FLY] == 0 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main8, 10, 8, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main8, 10, 8, MODE_AUTO, true) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }

                    // main7(3,10) SHOP_7F! (exact pinkShop coordinates!)
                    if ((s0.visited >> wd.f_main7) & 1) != 0 && (s0.shops_visited & (1u8 << SHOP_7F)) == 0 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main7, 3, 10, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main7, 3, 10, MODE_AUTO, true) {
                                if ns.active_shop == SHOP_7F as u8 { let _ = ns.apply_shop_choice(SHOP_7F as u8, -1); }
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // main2(5,6) RD -> +2 RK (NET +1 RK!), +1 BK, +1 YK, +2A, +2D (wait until D >= 55 so yellowKnight doesn't burn 650 HP!)
                    if s0.get_block(wd.f_main2, 2, 10) == 23 && s0.items[IT_RED_KEY] >= 1 && s0.items[IT_YELLOW_KEY] >= 1 && s0.atk >= 50 && s0.def >= 55 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: true, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 2, 10, o) {
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 2, 9, o);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 4, 8, o);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 4, 9, o);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 5, 10, o);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 6, 9, o);
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    // ZERO-YK main2(5,6) -> (3,5) -> main2(5,4) redBat -> main2(6,2) SHOP_KEY + +2A, +2D, +300 HP (needs 0 YKs, only 2 RKs!)
                    let need_rk_sk = if s0.get_block(wd.f_main2, 5, 6) == 19 { 2 } else { 1 };
                    if (s0.shops_visited & (1u8 << SHOP_KEY)) == 0 && s0.items[IT_RED_KEY] >= need_rk_sk && s0.atk >= 65 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_base, allow_yellow: false, allow_blue: false, allow_red: true, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 6, 2, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 6, 2, MODE_AUTO, true) && ns.active_shop == SHOP_KEY as u8 {
                                let _ = ns.apply_shop_choice(SHOP_KEY as u8, -1);
                            }
                            let o2 = ClearOpts { adjacent_goal: false, ..o };
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 2, 2, o2);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 3, 2, o2);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 2, 3, o2);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main2, 3, 3, o2);
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    // Buy 1, 2, or 3 YellowKeys from SHOP_KEY if unlocked & low on YKs!
                    if (s0.shops_visited & (1u8 << SHOP_KEY)) != 0 && s0.items[IT_YELLOW_KEY] <= 3 && s0.money >= 20 && ensure_shop_floor(&mut s0.clone(), &wd, &mut ce, &mut sc) {
                        let mut ns = s0.clone();
                        if shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_KEY, &[0]) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, node.def7_buys);
                            if ns.money >= 20 && shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_KEY, &[0]) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns.clone(), node.hp_buys, node.lv7_buys, node.def7_buys);
                                if ns.money >= 20 && shop_action(&mut ns, &wd, &mut ce, &mut sc, SHOP_KEY, &[0]) {
                                    push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                                }
                            }
                        }
                    }
                    // Optional main6(1,1) shield3 (+7 DEF, dc 30->25): skip completely when --no-shield3 so 100% of beam explores dc=30!
                    if !no_shield3 && s0.get_block(wd.f_main6, 1, 1) == 40 && s0.items[IT_YELLOW_KEY] >= 1 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main6, 1, 1, o) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    if ((s0.visited >> wd.f_main7) & 1) != 0 && ((s0.visited >> wd.f_main8) & 1) == 0 {
                        let mut ns = s0.clone();
                        let (ux, uy) = wd.up_floor[wd.f_main7];
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if ux != 255 && clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main7, ux as usize, uy as usize, o) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    if ((s0.visited >> wd.f_main8) & 1) != 0 && ((s0.visited >> wd.f_main9) & 1) == 0 && s0.items[IT_FLY] > 0 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main8, 11, 6, o) {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    // main9(1,3) bluePotion (+500 HP + 2 YKs behind main9(3,5) BD!) — unlocks hp<=2 main10 crossing!
                    if ((s0.visited >> wd.f_main9) & 1) != 0 && s0.get_block(wd.f_main9, 1, 3) == 32 && s0.items[IT_BLUE_KEY] >= 1 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main9, 1, 3, o) {
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main9, 2, 3, o);
                            let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main9, 1, 4, o);
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    if ((s0.visited >> wd.f_main9) & 1) != 0 && (s0.get_block(wd.f_main10, 8, 8) == 27 || s0.get_block(wd.f_main10, 8, 6) == 28) {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main9, 10, 8, o) && ns.floor as usize == wd.f_main10 {
                            for &(gx, gy) in &[(8usize, 8usize), (10, 6), (8, 6), (11, 5)] {
                                if ns.get_block(wd.f_main10, gx, gy) != 0 {
                                    let dl2 = (ns.hp - 1).max(0).min(400) as i32;
                                    let o2 = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl2, hard_protect: true, ..Default::default() };
                                    let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main10, gx, gy, o2);
                                }
                            }
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main10, 10, 8, ClearOpts { max_enemy_dmg: 0, allow_yellow: false, allow_blue: false, ..Default::default() }) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    if ((s0.visited >> wd.f_main9) & 1) != 0 && ((s0.visited >> wd.f_main11) & 1) == 0 && s0.atk >= 62 && s0.items[IT_YELLOW_KEY] >= 1 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main9, 2, 7, o) && ns.floor as usize == wd.f_main10 {
                            let dl10 = (ns.hp - 1).max(0).min(1200) as i32;
                            let o10 = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl10, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main10, 5, 1, o10) && ((ns.visited >> wd.f_main11) & 1) != 0 {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    if ((s0.visited >> wd.f_main11) & 1) != 0 && s0.get_block(wd.f_main10, 11, 2) == 23 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main11, 11, 1, o) && ns.floor as usize == wd.f_main10 {
                            for &(gx, gy) in &[(11usize, 2usize), (10, 2), (9, 2)] {
                                let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main10, gx, gy, ClearOpts { max_enemy_dmg: 0, allow_yellow: false, allow_blue: false, ..Default::default() });
                            }
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main10, 11, 1, ClearOpts { max_enemy_dmg: 0, allow_yellow: false, allow_blue: false, ..Default::default() }) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    for &(fl, ux, uy, nxt, need_bd_st) in &[
                        (wd.f_main11, 6usize, 10usize, wd.f_main12, true),
                        (wd.f_main12, 8, 10, wd.f_main13, false),
                        (wd.f_main13, 2, 7, wd.f_main14, true),
                        (wd.f_main14, 6, 11, wd.f_main15, true),
                    ] {
                        if ((s0.visited >> fl) & 1) != 0 && ((s0.visited >> nxt) & 1) == 0 {
                            let mut ns = s0.clone();
                            let o = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: need_bd_st, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, fl, ux, uy, o) && ((ns.visited >> nxt) & 1) != 0 {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    // High-leverage main11..14 milestones:
                    // 1) main12(11,7) redDoor -> main12(10,10) BK + (11,10) RK (0 net RK +1 BK, NEVER grab (8,8) shield1 so dc stays >= 25!)
                    if ((s0.visited >> wd.f_main12) & 1) != 0 && s0.get_block(wd.f_main12, 11, 10) == 23 && s0.items[IT_RED_KEY] >= 1 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_base, allow_yellow: true, allow_blue: false, allow_red: true, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main12, 11, 10, o) {
                            if ns.get_block(wd.f_main12, 10, 10) == 22 {
                                let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main12, 10, 10, ClearOpts { protected_mask: prot_base, allow_yellow: false, allow_blue: false, allow_red: false, max_enemy_dmg: 0, ..Default::default() });
                            }
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                    // 2) main7(8,8) bluePotion (+400 HP!), main11(1,4) Lvupfly (+5A/+5D/+150HP!), main11(8,9) moneyPocket (+$200!), main12(6,3) moneyPocket (+$200!), main12(6,8) bigKey, main13(11,1)/(3,3) bluePotions (+500 HP!), main13(3,4) BK, main14(11,3) Lvupfly!
                    for &(fl, gx, gy, bid, allow_rb, allow_bd_m) in &[
                        (wd.f_main7, 8usize, 8usize, 32u16, false, false),
                        (wd.f_main11, 1usize, 4usize, 320u16, false, true),
                        (wd.f_main11, 8usize, 9usize, 63u16, false, true),
                        (wd.f_main12, 6, 3, 63, false, false),
                        (wd.f_main12, 6, 8, 26, true, false),
                        (wd.f_main13, 11, 6, 31, false, false),
                        (wd.f_main13, 11, 1, 32, false, false),
                        (wd.f_main13, 3, 3, 32, false, true),
                        (wd.f_main13, 3, 4, 22, false, true),
                        (wd.f_main14, 11, 3, 320, false, false),
                    ] {
                        if ((s0.visited >> fl) & 1) != 0 && s0.get_block(fl, gx, gy) == bid {
                            let mut ns = s0.clone();
                            let pm = if allow_rb { prot_base } else { prot_m };
                            let o = ClearOpts { protected_mask: pm, allow_yellow: true, allow_blue: allow_bd_m, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, hard_protect: true, ..Default::default() };
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, fl, gx, gy, o) {
                                // Atomic main13(11,1) bluePotion -> also grab adjacent (10,1) redPotion!
                                if fl == wd.f_main13 && gx == 11 && gy == 1 && ns.get_block(wd.f_main13, 10, 1) == 31 {
                                    let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main13, 10, 1, ClearOpts { max_enemy_dmg: 0, ..Default::default() });
                                }
                                // Atomic main13(3,3) bluePotion -> also grab (3,4) blueKey AND climb (2,7) -> main14!
                                if fl == wd.f_main13 && gx == 3 && gy == 3 {
                                    if ns.get_block(wd.f_main13, 3, 4) == 22 {
                                        let dl_bk = (ns.hp - 1).max(0).min(400) as i32;
                                        let _ = clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main13, 3, 4, ClearOpts { protected_mask: prot_m, max_enemy_dmg: dl_bk, hard_protect: true, ..Default::default() });
                                    }
                                    if ((ns.visited >> wd.f_main14) & 1) == 0 {
                                        let mut ns_m14 = ns.clone();
                                        let dl_m14 = (ns_m14.hp - 1).max(0).min(800) as i32;
                                        if clear_path_to(&mut ns_m14, &wd, &mut ce, &mut sc, wd.f_main13, 2, 7, ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: true, max_enemy_dmg: dl_m14, hard_protect: true, ..Default::default() }) && ((ns_m14.visited >> wd.f_main14) & 1) != 0 {
                                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns_m14, node.hp_buys, node.lv7_buys, node.def7_buys);
                                        }
                                    }
                                }
                                // Atomic main12(6,3) moneyPocket (+$200) -> branch BOTH 3F ATK-all-in AND 3F DEF-all-in (and optional 1x 3F HP)!
                                if fl == wd.f_main12 && gx == 6 && gy == 3 {
                                    for &ch_m12 in &[1i8, 2i8] {
                                        let mut ns_sp = ns.clone();
                                        while ns_sp.money >= 20 + ns_sp.shop_3f_times && (ch_m12 != 1 || ns_sp.atk < 175) {
                                            if !shop_action(&mut ns_sp, &wd, &mut ce, &mut sc, SHOP_3F, &[ch_m12]) { break; }
                                        }
                                        push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns_sp, node.hp_buys, node.lv7_buys, node.def7_buys);
                                    }
                                    if node.hp_buys < max_hp_cap && ns.money >= 20 + ns.shop_3f_times {
                                        let mut ns_hp = ns.clone();
                                        if shop_action(&mut ns_hp, &wd, &mut ce, &mut sc, SHOP_3F, &[0]) {
                                            while ns_hp.money >= 20 + ns_hp.shop_3f_times {
                                                if !shop_action(&mut ns_hp, &wd, &mut ce, &mut sc, SHOP_3F, &[2]) { break; }
                                            }
                                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns_hp, node.hp_buys + 1, node.lv7_buys, node.def7_buys);
                                        }
                                    }
                                }
                                // Atomic main11(8,9) -> spend $200 on 3F ATK OR 3F DEF / 7F DEF -> main12 -> main13!
                                if fl == wd.f_main11 && gx == 8 && gy == 9 && ((ns.visited >> wd.f_main13) & 1) == 0 {
                                    for &ch_m11 in &[1i8, 2i8] {
                                        let mut ns2 = ns.clone();
                                        let d7_2 = node.def7_buys;
                                        while ns2.money >= 20 + ns2.shop_3f_times && (ch_m11 != 1 || ns2.atk < 175) {
                                            if !shop_action(&mut ns2, &wd, &mut ce, &mut sc, SHOP_3F, &[ch_m11]) { break; }
                                        }
                                        let dl2 = (ns2.hp - 1).max(0).min(1200) as i32;
                                        let o2 = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl2, hard_protect: true, ..Default::default() };
                                        if clear_path_to(&mut ns2, &wd, &mut ce, &mut sc, wd.f_main11, 6, 10, o2) && ((ns2.visited >> wd.f_main12) & 1) != 0 {
                                            let _ = clear_path_to(&mut ns2, &wd, &mut ce, &mut sc, wd.f_main12, 8, 10, o2);
                                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns2, node.hp_buys, node.lv7_buys, d7_2);
                                        }
                                    }
                                    // Also branch keeping $60 reserve (for main13 emergency 3F HP!) & spending 7F +2 DEF before crossing (7,10) YK!
                                    let mut d7_3 = node.def7_buys;
                                    let mut ns3 = ns.clone();
                                    while ns3.money >= 60 + 20 + ns3.shop_3f_times {
                                        if !shop_action(&mut ns3, &wd, &mut ce, &mut sc, SHOP_3F, &[2]) { break; }
                                    }
                                    while d7_3 < max_def7_cap && ns3.exp >= 20 && (ns3.shops_visited & (1u8 << SHOP_7F)) != 0 {
                                        if !shop_action(&mut ns3, &wd, &mut ce, &mut sc, SHOP_7F, &[2]) { break; }
                                        d7_3 += 1;
                                    }
                                    let dl3 = (ns3.hp - 1).max(0).min(1200) as i32;
                                    let o3 = ClearOpts { protected_mask: prot_m, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl3, hard_protect: true, ..Default::default() };
                                    if clear_path_to(&mut ns3, &wd, &mut ce, &mut sc, wd.f_main11, 6, 10, o3) && ((ns3.visited >> wd.f_main12) & 1) != 0 {
                                        let _ = clear_path_to(&mut ns3, &wd, &mut ce, &mut sc, wd.f_main12, 8, 10, o3);
                                        push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns3.clone(), node.hp_buys, node.lv7_buys, d7_3);
                                        if node.hp_buys < max_hp_cap && ns3.money >= 20 + ns3.shop_3f_times {
                                            let mut ns4 = ns3;
                                            if shop_action(&mut ns4, &wd, &mut ce, &mut sc, SHOP_3F, &[0]) {
                                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns4, node.hp_buys + 1, node.lv7_buys, d7_3);
                                            }
                                        }
                                    }
                                }
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }
                    if ((s0.visited >> wd.f_main15) & 1) != 0 {
                        let mut ns = s0.clone();
                        let o = ClearOpts { protected_mask: prot_base, allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl_mile, adjacent_goal: true, hard_protect: true, ..Default::default() };
                        if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, wd.f_main15, 9, 1, o) {
                            if goto_and_act(&mut ns, &wd, &mut ce, &mut sc, wd.f_main15, 9, 1, MODE_AUTO, true) && ns.active_shop == SHOP_ACQ as u8 {
                                let _ = ns.apply_shop_choice(SHOP_ACQ as u8, 3);
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }

                    // 3. Targeted loot sweeps (never burn reserved main11 YKs or BKs on optional loot! Include allow_yd=false, allow_bd=true so YK==0 on main7 still opens BlueDoors!)
                    for &(want_pot, allow_yd, allow_bd, dcap) in &[
                        (true, false, false, 350i32),
                        (false, false, false, 350),
                        (true, false, true, 400),
                        (false, false, true, 400),
                        (true, true, false, 350),
                        (false, true, false, 350),
                        (true, true, true, 400),
                        (false, true, true, 400),
                    ] {
                        if allow_yd && s0.items[IT_YELLOW_KEY] <= need_yk { continue; }
                        if allow_bd && s0.items[IT_BLUE_KEY] <= need_bk { continue; }
                        let mut tbits = [0u64; 151];
                        let mut any = false;
                        for f in 0..NUM_FLOORS {
                            if ((s0.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                            let base = f * FLOOR_CELLS;
                            for ci in 0..FLOOR_CELLS {
                                let b = s0.get_block_cell(base + ci);
                                let ok = if want_pot { matches!(b, 31 | 32 | 320) } else { matches!(b, 21 | 22 | 23 | 26 | 27 | 28 | 29 | 63 | 320) };
                                if ok { tbits[(base + ci) >> 6] |= 1u64 << ((base + ci) & 63); any = true; }
                            }
                        }
                        if !any { continue; }
                        let dl = (s0.hp - 1).max(0).min(dcap as i64) as i32;
                        let o = ClearOpts { protected_mask: prot_mrp, step_protect_items: (1 << 0) | (1 << 1) | (1 << 2), allow_yellow: allow_yd, allow_blue: allow_bd, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl, hard_protect: true, ..Default::default() };
                        if let Some(hit) = find_nearest_target(s0, &wd, &mut ce, &mut sc, &tbits, false, o) {
                            let (hf, hx, hy) = unpack_cell(hit);
                            let mut ns = s0.clone();
                            if clear_path_to(&mut ns, &wd, &mut ce, &mut sc, hf, hx, hy, o) {
                                push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                            }
                        }
                    }

                    // 4. Smart Fodder Farming (allow redPriest once A >= 115, never burn reserved main11 YKs or BKs!)
                    let fod_prot = if s0.atk >= 115 { prot_m } else { prot_mrp };
                    for &(allow_y, allow_b, dcap) in &[(false, false, 70i32), (false, false, 350), (true, false, 350), (true, true, 450)] {
                        if allow_y && s0.items[IT_YELLOW_KEY] <= need_yk { continue; }
                        if allow_b && s0.items[IT_BLUE_KEY] <= need_bk { continue; }
                        let mut ns = s0.clone();
                        let dl = (ns.hp - 1).max(0).min(dcap as i64) as i32;
                        if dl <= 0 { continue; }
                        let mut killed = 0;
                        for _ in 0..4 {
                            let mut tbits = [0u64; 151];
                            let mut any = false;
                            for f in 0..NUM_FLOORS {
                                if ((ns.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                                let base = f * FLOOR_CELLS;
                                for ci in 0..FLOOR_CELLS {
                                    let b = ns.get_block_cell(base + ci) as usize;
                                    if b != 0 && wd.block_cls[b] == CLS_ENEMY {
                                        let eid = wd.block_enemy[b] as usize;
                                        let ebit = if eid < 64 { 1u64 << eid } else { 0 };
                                        if (fod_prot & ebit) != 0 { continue; }
                                        let dmg = ns.enemy_damage(&wd, &mut ce, eid);
                                        if dmg != UNBREAKABLE && dmg <= dl && (dmg as i64) < ns.hp {
                                            tbits[(base + ci) >> 6] |= 1u64 << ((base + ci) & 63);
                                            any = true;
                                        }
                                    }
                                }
                            }
                            if !any { break; }
                            let o = ClearOpts { protected_mask: fod_prot, step_protect_items: (1 << 0) | (1 << 1) | (1 << 2), allow_yellow: allow_y, allow_blue: allow_b, allow_red: false, allow_keydoor: false, max_enemy_dmg: dl, adjacent_goal: true, hard_protect: true, ..Default::default() };
                            let Some(hit) = find_nearest_target(&ns, &wd, &mut ce, &mut sc, &tbits, true, o) else { break; };
                            let (hf, hx, hy) = unpack_cell(hit);
                            if !clear_path_to(&mut ns, &wd, &mut ce, &mut sc, hf, hx, hy, o) { break; }
                            if !goto_and_act(&mut ns, &wd, &mut ce, &mut sc, hf, hx, hy, MODE_AUTO, true) { break; }
                            killed += 1;
                            if ns.money >= 20 + ns.shop_3f_times { break; }
                        }
                        if killed > 0 {
                            push_child(&wd, &mut ce, &mut sc, prot_base, &mut out, &mut wins, ns, node.hp_buys, node.lv7_buys, node.def7_buys);
                        }
                    }
                }
                (out, wins)
            }));
        }

        let mut buckets: HashMap<(u8, u8, u8, u8, u8, i32, i32, i16, i16), Node> = HashMap::new();
        for h in handles {
            let (out, wins) = h.join().unwrap();
            for w in wins {
                let dc30 = (w.s.def_critical >= 30) as u8;
                let d7_bkt = if w.def7_buys == 0 { 0u8 } else if w.def7_buys <= 2 { 1 } else if w.def7_buys <= 4 { 2 } else { 3 };
                let key = (w.hp_buys, w.lv7_buys, dc30, d7_bkt);
                let sc_w = score_node(&w);
                let better = match best_winners.get(&key) {
                    None => true,
                    Some(prev) => sc_w > score_node(prev),
                };
                if better {
                    let tag = match d7_bkt { 0 => "d0", 1 => "d2", 2 => "d4", _ => "hi" };
                    println!(
                        "  [{:5.2}s d={:2}] *** WINNER hp={} lv7={} def7={} dc={} ({}) | HP={:4} LV={} A={:3} D={:3}({:2}) $={:3} E={:3} s3f={:2} K={}/{}/{} ***",
                        t0.elapsed().as_secs_f64(), depth, w.hp_buys, w.lv7_buys, w.def7_buys, w.s.def_critical, tag,
                        w.s.hp, w.s.lv, w.s.atk, w.s.def, w.s.def_critical, w.s.money, w.s.exp, w.s.shop_3f_times,
                        w.s.items[0], w.s.items[1], w.s.items[2]
                    );
                    let path = format!("{}_hp{}_lv{}_dc{}_{}.json", out_prefix, w.hp_buys, w.lv7_buys, w.s.def_critical, tag);
                    let json = w.s.export_route_json(&wd);
                    fs::write(&path, &json).expect("Failed to write neg1 prefix");
                    best_winners.insert(key, w);
                }
            }
            for c in out {
                let mf = max_main_fl(&wd, &c.s);
                let flags: u8 = ((c.s.items[IT_FLY] > 0) as u8)
                    | ((((c.s.shops_visited & (1u8 << SHOP_KEY)) != 0) as u8) << 1)
                    | ((((c.s.shops_visited & (1u8 << SHOP_7F)) != 0) as u8) << 2)
                    | (((c.s.def_critical >= 30) as u8) << 3);
                let d7_bkt = if c.def7_buys == 0 { 0u8 } else if c.def7_buys <= 3 { 1 } else if c.def7_buys <= 7 { 2 } else { 3 };
                let bk = (
                    mf, flags, c.hp_buys, c.lv7_buys, d7_bkt,
                    c.s.atk / 6, c.s.def / 3,
                    c.s.items[IT_YELLOW_KEY].min(5),
                    c.s.items[IT_BLUE_KEY].min(3),
                );
                let sc_c = score_node(&c);
                match buckets.get(&bk) {
                    None => { buckets.insert(bk, c); }
                    Some(prev) if sc_c > score_node(prev) => { buckets.insert(bk, c); }
                    _ => {}
                }
            }
        }

        // CRITICAL: Stratify by (hp_buys, lv7_buys, max_floor, dc30, d7_lo, atk_tier, def_tier) so def7=0..3 AND dc=30 AND DEF-first (A<=83, D>=95) ALL survive!
        let mut by_stratum: HashMap<(u8, u8, u8, u8, u8, u8, u8), Vec<Node>> = HashMap::new();
        for (_, n) in buckets {
            let mf = max_main_fl(&wd, &n.s);
            let atk_tier = if n.s.atk >= 105 { 4 } else if n.s.atk >= 87 { 3 } else if n.s.atk >= 71 { 2 } else if n.s.atk >= 66 { 1 } else { 0 };
            let def_tier = if n.s.def >= 98 { 3 } else if n.s.def >= 72 { 2 } else if n.s.def >= 48 { 1 } else { 0 };
            let d7_lo = if n.def7_buys == 0 { 0u8 } else if n.def7_buys <= 2 { 1 } else if n.def7_buys <= 5 { 2 } else { 3 };
            by_stratum.entry((n.hp_buys, n.lv7_buys, mf, (n.s.def_critical >= 30) as u8, d7_lo, atk_tier, def_tier)).or_default().push(n);
        }
        beam.clear();
        let mut max_fl_seen = 0u8;
        for (_, mut list) in by_stratum {
            list.sort_by_key(|n| -score_node(n));
            list.truncate(beam_per_stratum);
            for n in list {
                max_fl_seen = max_fl_seen.max(max_main_fl(&wd, &n.s));
                beam.push(n);
            }
        }
        if depth % 10 == 0 || !best_winners.is_empty() {
            let best_m15 = beam.iter().filter(|n| max_main_fl(&wd, &n.s) >= 15).max_by_key(|n| score_node(n));
            if let Some(bm) = best_m15 {
                println!(
                    "  [{:5.2}s d={:3}] beam={:4} max_fl=main{} winners={} | top_m15(hp={} lv7={} d7={}): HP={} A={} D={} $={} E={} K={}/{}/{}",
                    t0.elapsed().as_secs_f64(), depth, beam.len(), max_fl_seen, best_winners.len(),
                    bm.hp_buys, bm.lv7_buys, bm.def7_buys, bm.s.hp, bm.s.atk, bm.s.def, bm.s.money, bm.s.exp,
                    bm.s.items[0], bm.s.items[1], bm.s.items[2]
                );
            } else if let Some(bm) = beam.iter().max_by_key(|n| score_node(n)) {
                println!(
                    "  [{:5.2}s d={:3}] beam={:4} max_fl=main{} winners={} | top(hp={} lv7={} d7={} fly={} sk={} s7={}): HP={} A={} D={} $={} E={} K={}/{}/{}",
                    t0.elapsed().as_secs_f64(), depth, beam.len(), max_fl_seen, best_winners.len(),
                    bm.hp_buys, bm.lv7_buys, bm.def7_buys, bm.s.items[IT_FLY],
                    (bm.s.shops_visited >> SHOP_KEY) & 1, (bm.s.shops_visited >> SHOP_7F) & 1,
                    bm.s.hp, bm.s.atk, bm.s.def, bm.s.money, bm.s.exp,
                    bm.s.items[0], bm.s.items[1], bm.s.items[2]
                );
            }
        }
        if best_winners.contains_key(&(0, 0, 1, 1)) && best_winners.contains_key(&(0, 0, 0, 1)) && depth >= 65 {
            break;
        }
    }

    println!("\n=== STAGE -1 BEAM-DP SUMMARY ({:.2}s) ===", t0.elapsed().as_secs_f64());
    let mut keys: Vec<(u8, u8, u8, u8)> = best_winners.keys().copied().collect();
    keys.sort();
    for k in keys {
        let w = &best_winners[&k];
        let tag = match k.3 { 0 => "d0", 1 => "d2", 2 => "d4", _ => "hi" };
        println!(
            "  hp={} lv7={} def7={} dc={} ({}) | HP={:4} LV={} A={:3} D={:3}({:2}) $={:3} E={:3} s3f={:2} K={}/{}/{} -> {}_hp{}_lv{}_dc{}_{}.json",
            w.hp_buys, w.lv7_buys, w.def7_buys, w.s.def_critical, tag, w.s.hp, w.s.lv, w.s.atk, w.s.def, w.s.def_critical,
            w.s.money, w.s.exp, w.s.shop_3f_times, w.s.items[0], w.s.items[1], w.s.items[2],
            out_prefix, w.hp_buys, w.lv7_buys, w.s.def_critical, tag
        );
    }
}
