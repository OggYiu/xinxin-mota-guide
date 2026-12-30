// Dedicated World-Record Brave (勇者之证) 0-HP Exact 2D-Grid Optimizer
// Runs 100% directly on the exact 57-floor 2D Grid GameState (ZERO graph-to-grid gap!).
// Exploits every mathematically proven Brave WR breakthrough:
//   1. Strict Lagrange 3F-HP / B5F-Stat Law: ZERO 3F stat buys after SHOP_B5F unlocks (3F = 100% +500 HP, B5F = 100% stats!)
//   2. Minimal-t3 Zone-1 opening (reuses optimal main0..main8 prefix @ t3=8, suppresses Zone-1 3F stats via 7F +1 LV / +2 DEF,
//      defers non-blocking Zone-1 magic enemies redPriest/whiteKing until post-B5F A=400+ = 0 DMG!)
//   3. Zero-repeat-lava single-pass floor clears & skip shoes ($1,500 saved!) + skip base13 55-tile lava snake
//   4. Immediate Brave Lv2 @ LV=20 & Brave Lv3 @ LV=35 + early base16 magic_amulet before sweeping redWizards
//   5. Exact A=1,050 cap at Vamp (ZERO wasted ATK in [1051..1200]!), immediate B7F +3 LV -> B7F +5 DEF switch (62 HP/EXP!)
//   6. Zero knives wasted on steelRocks (A>=890 => all 23 steelRocks are 0-DMG +$132/+14E pinatas!),
//      all 5 knives saved for highest-damage late blockers (darkKnight / poisonZombie / poisonSkeleton)
//   7. Post-sword5 MOTA10 (blackMagician drops 2,005 -> 1,127 = +3,512 HP!) & post-sword5/shield5 Poison-Immunity poisonSkeleton chain
//   8. Nearest-PoisonWine exact step minimization + full-tower positive-ROI loot/enemy sweep + Exact Joint Pre-x4 Endgame DP!

#![allow(dead_code)]

use std::fs;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::combat::{CombatEngine, PROOF_BRAVE, UNBREAKABLE};
use crate::data::*;
use crate::path::*;
use crate::sage_wr::{build_prefix_state, load_route_tokens};
use crate::solver::XorShift64;
use crate::state::*;

#[derive(Clone, Debug)]
pub struct BraveWrGenome {
    pub prefix_act: usize,      // 1526 (fly=1, t3=8) or 1178 (t3=7)
    // Zone 1 (main8 -> main20 -> MOTA5 Brave -> base5 SHOP_B5F)
    pub p1_max_lv7: u8,         // max 7F +1 LV buys before base5 (0..12)
    pub p1_max_def7: u8,        // max 7F +2 DEF buys before base5 (0..32)
    pub p1_hp_min: i32,         // early 3F +500 HP cushion (200..2200) — FREE since 3F HP is bought anyway!
    pub p1_bp_atk: i32,         // ATK target for badPrincess (175..245)
    pub p1_bp_def: i32,         // DEF target for badPrincess (180..255)
    pub p1_bh_atk: i32,         // ATK target for badHero (195..275)
    pub p1_bh_def: i32,         // DEF target for badHero (200..275)
    pub p1_atk_weight: i32,     // 25..75 bias for ATK vs DEF in Zone 1
    pub defer_magic_z1: bool,   // protect redPriest/whiteKing/grayPriest until post-B5F!
    pub grab_shield1_z1: bool,  // grab main12 shield1 before badPrincess
    pub grab_shield2_z1: bool,  // grab main17 shield2 before badPrincess
    pub grab_sword2_z1: bool,   // grab main18 sword2 before badPrincess
    // Mid-game (base5 -> base19 + MOTA6 + MOTA7; STRICTLY ZERO 3F stat buys!)
    pub b5_atk_cap: i32,        // ATK cap for base5..base10 (350..500)
    pub b5_def_cap: i32,        // DEF cap for base5..base10 (380..540)
    pub b14_atk_cap: i32,       // ATK cap for base10..base15 (520..700)
    pub b14_def_cap: i32,       // DEF cap for base10..base15 (580..780)
    pub b18_atk_cap: i32,       // ATK cap for base16..base19 (800..940)
    pub b18_def_cap: i32,       // DEF cap for base16..base19 (760..1020)
    pub buy_amulet: bool,       // $700 base16 magic_amulet
    pub defer_magic_mid: bool,  // protect redWizard/brownWizard/greenKing until amulet + high ATK!
    pub buy_shoes: bool,        // false = skip shoes & skip base13 lava; true = buy shoes immediately on base15!
    pub buy_shield4: bool,      // base15 3x RD -> shield4 (+35 DEF, -5 dc)
    pub open_mota6_atk: bool,   // MOTA6(8,7) RD -> +16 ATK
    pub open_mota6_def: bool,   // MOTA6(4,7) RD -> +16 DEF
    pub open_mota6_pots: bool,  // MOTA6(10,5) RD -> 8x redPotion (+1,200 HP)
    // Late game (base20..base24 + MOTA9 + MOTA10)
    pub pre_s5_atk_cap: i32,    // pre-sword5 ATK cap (894..1005) -> lands on 1050 EXACT!
    pub atk_reserve_extra: i32, // extra post-sword4 ATK reserve under 1,050 (0..36) so final A lands on 1050 EXACT!
    pub e336_def_target: i32,   // DEF target BEFORE fighting E336 in MOTA9 (920..1130)
    pub final_def_target: i32,  // target D* (920..1180) before endgame DP
    pub max_b7f_lv_post35: u8,  // max B7F +3 LV buys after Lv35 (0..24)
    pub knife_strategy: u8,     // 0=top-5 late, 1=base24+PS, 2=steelRocks, 3=b23(3,2)DK + 4x MOTA1 redSlime (-$40!), 4=5x MOTA1 slime!
    pub skip_mota10: bool,      // skip MOTA10 shield5
    pub mota10_after_mota9: bool, // kill E336->sword5 BEFORE blackMagician (saves +3,512 HP!)
    pub defer_ps_late: bool,    // defer poisonSkeletons until post-sword5 & final_def_target!
    pub buy_d1085_pre_pz: bool, // top up DEF to 1,085 before Stage-5 poisonZombie/redKing/PS (0-dmg PZ = +7,360 HP!)
    pub grab_b24_lvup: bool,    // 4x KeyDoor base24(2..5,11) -> Lvupfly
    pub late_roi_hp_per_g: i32, // max raw HP dmg per $1 equivalent in tenths (15..38; theoretical ~26)
}

impl BraveWrGenome {
    pub fn default_wr() -> Self {
        // Anchored strictly on verified 180,290 HP WR18 champion!
        BraveWrGenome {
            prefix_act: 2851,
            p1_max_lv7: 5,
            p1_max_def7: 8,
            p1_hp_min: 1000,
            p1_bp_atk: 223,
            p1_bp_def: 245,
            p1_bh_atk: 243,
            p1_bh_def: 215,
            p1_atk_weight: 24,
            defer_magic_z1: true,
            grab_shield1_z1: true,
            grab_shield2_z1: false,
            grab_sword2_z1: true,
            b5_atk_cap: 332,
            b5_def_cap: 388,
            b14_atk_cap: 594,
            b14_def_cap: 656,
            b18_atk_cap: 918,
            b18_def_cap: 1000,
            buy_amulet: false,
            defer_magic_mid: false,
            buy_shoes: false,
            buy_shield4: true,
            open_mota6_atk: true,
            open_mota6_def: true,
            open_mota6_pots: true,
            pre_s5_atk_cap: 1005,
            atk_reserve_extra: 18,
            e336_def_target: 1010,
            final_def_target: 1095,
            max_b7f_lv_post35: 12,
            knife_strategy: 4,
            skip_mota10: true,
            mota10_after_mota9: false,
            defer_ps_late: false,
            buy_d1085_pre_pz: false,
            grab_b24_lvup: false,
            late_roi_hp_per_g: 25,
        }
    }

    pub fn mutate(&self, rng: &mut XorShift64, temp: f64) -> Self {
        let mut g = self.clone();
        let n = if temp > 0.65 { 4 } else if temp > 0.3 { 2 } else { 1 };
        let sc = (temp * 1.5).max(0.3);
        for _ in 0..n {
            let sgn = if (rng.next() & 1) == 0 { 1 } else { -1 };
            match rng.next() % 34 {
                0 => g.p1_max_lv7 = ((g.p1_max_lv7 as i32) + sgn * 2).clamp(0, 18) as u8,
                1 => g.p1_max_def7 = ((g.p1_max_def7 as i32) + sgn * 4).clamp(0, 40) as u8,
                2 => g.p1_hp_min = (g.p1_hp_min + sgn * 350).clamp(300, 4500),
                3 => g.p1_bp_atk = (g.p1_bp_atk + sgn * (12.0 * sc) as i32).clamp(155, 245),
                4 => g.p1_bp_def = (g.p1_bp_def + sgn * (12.0 * sc) as i32).clamp(150, 245),
                5 => g.p1_bh_atk = (g.p1_bh_atk + sgn * (12.0 * sc) as i32).clamp(165, 260),
                6 => g.p1_bh_def = (g.p1_bh_def + sgn * (12.0 * sc) as i32).clamp(160, 260),
                7 => g.p1_atk_weight = (g.p1_atk_weight + sgn * 8).clamp(15, 80),
                8 => g.defer_magic_z1 = !g.defer_magic_z1,
                9 => g.grab_shield1_z1 = !g.grab_shield1_z1,
                10 => g.grab_shield2_z1 = !g.grab_shield2_z1,
                11 => g.grab_sword2_z1 = !g.grab_sword2_z1,
                12 => g.b5_atk_cap = (g.b5_atk_cap + sgn * (25.0 * sc) as i32).clamp(300, 520),
                13 => g.b5_def_cap = (g.b5_def_cap + sgn * (25.0 * sc) as i32).clamp(340, 560),
                14 => g.b14_atk_cap = (g.b14_atk_cap + sgn * (25.0 * sc) as i32).clamp(500, 750),
                15 => g.b14_def_cap = (g.b14_def_cap + sgn * (25.0 * sc) as i32).clamp(560, 820),
                16 => g.b18_atk_cap = (g.b18_atk_cap + sgn * (25.0 * sc) as i32).clamp(780, 960),
                17 => g.b18_def_cap = (g.b18_def_cap + sgn * (30.0 * sc) as i32).clamp(720, 1060),
                18 => g.buy_amulet = !g.buy_amulet,
                19 => g.defer_magic_mid = !g.defer_magic_mid,
                20 => g.buy_shoes = !g.buy_shoes,
                21 => g.buy_shield4 = !g.buy_shield4,
                22 => g.open_mota6_atk = !g.open_mota6_atk,
                23 => g.open_mota6_def = !g.open_mota6_def,
                24 => g.open_mota6_pots = !g.open_mota6_pots,
                25 => g.pre_s5_atk_cap = (g.pre_s5_atk_cap + sgn * (12.0 * sc) as i32).clamp(894, 1005),
                26 => g.final_def_target = (g.final_def_target + sgn * (25.0 * sc) as i32).clamp(920, 1280),
                27 => g.max_b7f_lv_post35 = ((g.max_b7f_lv_post35 as i32) + sgn * 2).clamp(0, 28) as u8,
                28 => g.knife_strategy = (rng.next() % 5) as u8,
                29 => g.skip_mota10 = !g.skip_mota10,
                30 => g.mota10_after_mota9 = !g.mota10_after_mota9,
                31 => g.defer_ps_late = !g.defer_ps_late,
                32 => g.buy_d1085_pre_pz = !g.buy_d1085_pre_pz,
                _ => match rng.next() % 5 {
                    0 => g.grab_b24_lvup = !g.grab_b24_lvup,
                    1 => g.late_roi_hp_per_g = (g.late_roi_hp_per_g + sgn * 4).clamp(12, 42),
                    2 => g.atk_reserve_extra = (g.atk_reserve_extra + sgn * 6).clamp(0, 72),
                    3 | _ => g.e336_def_target = (g.e336_def_target + sgn * (25.0 * sc) as i32).clamp(920, 1220),
                },
            }
        }
        g
    }
}

#[inline(always)]
fn ebit(eid: usize) -> u64 {
    if eid < 64 { 1u64 << eid } else { 0 }
}

/// Ensure hero is on a floor where quickShop works cleanly.
fn ensure_shop_ready(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
    if s.poison { return false; }
    if s.items[IT_FLY] == 0 { return s.floor as usize != wd.f_main10; }
    if s.can_use_quick_shop(wd) { return true; }
    let f = s.floor as usize;
    if s.can_fly_from(wd, f) && s.can_fly_to(wd, wd.f_main0) {
        return s.fly_to(wd, wd.f_main0);
    }
    let free_no_lava = ClearOpts {
        max_enemy_dmg: -1,
        allow_yellow: false,
        allow_blue: false,
        allow_red: false,
        allow_keydoor: false,
        allow_lava: s.items[IT_SHOES] > 0,
        ..Default::default()
    };
    let free_lava = ClearOpts { allow_lava: true, ..free_no_lava };
    if f == wd.f_base24 {
        if clear_path_to(s, wd, ce, sc, wd.f_base24, 1, 1, free_no_lava)
            || clear_path_to(s, wd, ce, sc, wd.f_base24, 1, 1, free_lava)
        {
            return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
        }
    } else if f == wd.f_main10 {
        for (sx, sy) in [(5, 1), (10, 8), (11, 1)] {
            if clear_path_to(s, wd, ce, sc, wd.f_main10, sx, sy, free_no_lava) {
                return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
            }
        }
    } else if f == wd.f_main20 {
        for (sx, sy) in [(1, 5), (11, 5)] {
            if s.get_block(wd.f_main20, sx, sy) == 88 && clear_path_to(s, wd, ce, sc, wd.f_main20, sx, sy, free_no_lava) {
                return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
            }
        }
    } else if f == wd.f_mota6 || f == wd.f_mota7 || f == wd.f_mota9 || f == wd.f_mota10 {
        if clear_path_to(s, wd, ce, sc, f, 6, 11, free_no_lava) {
            return s.can_use_quick_shop(wd) || (s.can_fly_from(wd, s.floor as usize) && s.fly_to(wd, wd.f_main0));
        }
    }
    s.can_use_quick_shop(wd)
}

/// Cure poison at the NEAREST reachable PoisonWine (block 58) minimizing exact walking steps (0 lava preferred!).
fn cure_poison_nearest(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
    if !s.poison { return true; }
    // Pass 1: 0-door, 0-lava already-open PoisonWine!
    let mut best: Option<(usize, Vec<(u8, u8)>)> = None;
    for f in 0..NUM_FLOORS {
        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
        for y in 0..13 {
            for x in 0..13 {
                if s.get_block(f, x, y) == 58 {
                    if let Some(acts) = find_world_path(s, wd, sc, f, x, y, false, s.items[IT_SHOES] > 0) {
                        let walk_steps = acts.iter().filter(|&&(k, _)| k != 2).count();
                        if best.as_ref().map_or(true, |b| walk_steps < b.0) {
                            best = Some((walk_steps, acts));
                        }
                    }
                }
            }
        }
    }
    if let Some((steps, acts)) = best {
        if (steps as i64) * 5 < s.hp && execute_world_path(s, wd, ce, &acts) && !s.poison {
            return true;
        }
    }
    // Pass 2: PoisonWine behind 1+ cheap yellowDoor (0 combat dmg, 0 lava; bit 1 poisonWine NOT protected!)
    {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            for y in 0..13 {
                for x in 0..13 {
                    if s.get_block(f, x, y) == 58 {
                        let c = pack_cell(f, x, y);
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
        }
        if any {
            let o_pw = ClearOpts {
                allow_yellow: true,
                allow_blue: false,
                allow_red: false,
                allow_keydoor: false,
                allow_lava: s.items[IT_SHOES] > 0,
                max_enemy_dmg: 0,
                step_protect_items: (1 << 0) | (1 << 2),
                ..Default::default()
            };
            if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, o_pw) {
                let (hf, hx, hy) = unpack_cell(hit);
                if clear_path_to(s, wd, ce, sc, hf, hx, hy, o_pw) && !s.poison {
                    return true;
                }
            }
        }
    }
    // Pass 3: PoisonWine crossing lava if needed
    if s.items[IT_SHOES] == 0 {
        let mut best_l: Option<(usize, Vec<(u8, u8)>)> = None;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            for y in 0..13 {
                for x in 0..13 {
                    if s.get_block(f, x, y) == 58 {
                        if let Some(acts) = find_world_path(s, wd, sc, f, x, y, false, true) {
                            let walk_steps = acts.iter().filter(|&&(k, _)| k != 2).count();
                            if best_l.as_ref().map_or(true, |b| walk_steps < b.0) {
                                best_l = Some((walk_steps, acts));
                            }
                        }
                    }
                }
            }
        }
        if let Some((_, acts)) = best_l {
            if execute_world_path(s, wd, ce, &acts) && !s.poison {
                return true;
            }
        }
    }
    // Pass 4: Fallback base9(1,1) Doctor ($100) only if hero has HP to survive walking!
    if ((s.visited >> wd.f_base9) & 1) != 0 && s.money >= 100 && s.hp > 250 {
        let o = ClearOpts { allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: -1, adjacent_goal: true, allow_lava: s.items[IT_SHOES] > 0, ..Default::default() };
        if clear_path_to(s, wd, ce, sc, wd.f_base9, 1, 1, o)
            && goto_and_act(s, wd, ce, sc, wd.f_base9, 1, 1, MODE_AUTO, true)
            && s.active_dialog == 3
        {
            s.apply_dialog_choice(wd, 0);
            return !s.poison;
        }
    }
    !s.poison
}

/// Cure weak at the nearest reachable WeakWine (block 59).
fn cure_weak_nearest(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch) -> bool {
    if !s.weak { return true; }
    for allow_lava in [s.items[IT_SHOES] > 0, true] {
        let mut best: Option<(usize, Vec<(u8, u8)>)> = None;
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            for y in 0..13 {
                for x in 0..13 {
                    if s.get_block(f, x, y) == 59 {
                        if let Some(acts) = find_world_path(s, wd, sc, f, x, y, false, allow_lava) {
                            let steps = acts.len();
                            if best.as_ref().map_or(true, |b| steps < b.0) {
                                best = Some((steps, acts));
                            }
                        }
                    }
                }
            }
        }
        if let Some((_, acts)) = best {
            if execute_world_path(s, wd, ce, &acts) && !s.weak {
                return true;
            }
        }
        if allow_lava { break; }
    }
    // Fallback: WeakWine behind yellowDoor
    let mut tbits = [0u64; 151];
    let mut any = false;
    for f in 0..NUM_FLOORS {
        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
        for y in 0..13 {
            for x in 0..13 {
                if s.get_block(f, x, y) == 59 {
                    let c = pack_cell(f, x, y);
                    tbits[c >> 6] |= 1u64 << (c & 63);
                    any = true;
                }
            }
        }
    }
    if any {
        let o_ww = ClearOpts {
            allow_yellow: true,
            allow_blue: false,
            allow_red: false,
            allow_keydoor: false,
            allow_lava: s.items[IT_SHOES] > 0,
            max_enemy_dmg: 0,
            step_protect_items: (1 << 0) | (1 << 1),
            ..Default::default()
        };
        if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, o_ww) {
            let (hf, hx, hy) = unpack_cell(hit);
            if clear_path_to(s, wd, ce, sc, hf, hx, hy, o_ww) && !s.weak {
                return true;
            }
        }
    }
    !s.weak
}

/// Upgrade Brave emblem immediately when level thresholds (LV>=20 $500, LV>=35 base14) are met!
fn try_upgrade_brave(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    prot_mask: u64,
) {
    if s.poison || s.weak { return; }
    if s.proof_type == PROOF_BRAVE && s.proof_lv == 1 && s.lv >= 20 && s.money >= 500 {
        let o = ClearOpts { allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: -1, adjacent_goal: true, allow_lava: s.items[IT_SHOES] > 0, ..Default::default() };
        if clear_path_to(s, wd, ce, sc, wd.f_main0, 9, 2, o)
            && goto_and_act(s, wd, ce, sc, wd.f_main0, 9, 2, MODE_AUTO, true)
            && s.active_dialog == 5
        {
            s.apply_dialog_choice(wd, 0);
        }
    }
    if s.proof_type == PROOF_BRAVE && s.proof_lv == 2 && s.lv >= 35 && ((s.visited >> wd.f_base14) & 1) != 0 && s.items[IT_RED_KEY] >= 1 {
        let o = ClearOpts {
            protected_mask: prot_mask,
            hard_protect: true,
            allow_yellow: true,
            allow_blue: false,
            allow_red: true,
            allow_keydoor: false,
            allow_lava: s.items[IT_SHOES] > 0,
            max_enemy_dmg: 1800,
            adjacent_goal: true,
            ..Default::default()
        };
        if clear_path_to(s, wd, ce, sc, wd.f_base14, 3, 11, o) {
            let _ = goto_and_act(s, wd, ce, sc, wd.f_base14, 3, 11, MODE_AUTO, true);
            // Also grab base14(1,10) greenGem (+1 AGI) and (1,11) blueGem right next door!
            let o_free = ClearOpts { allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, allow_lava: s.items[IT_SHOES] > 0, max_enemy_dmg: -1, ..Default::default() };
            let _ = clear_path_to(s, wd, ce, sc, wd.f_base14, 1, 10, o_free);
            let _ = clear_path_to(s, wd, ce, sc, wd.f_base14, 1, 11, o_free);
        }
    }
}

/// Strictly Lagrange-optimal Brave stat buyer!
/// - Before SHOP_B5F: uses 7F +1 LV (up to lv7_cap) & 7F +2 DEF (up to def7_cap), then 3F stats up to (a_cap, d_cap), and 3F HP when hp < hp_min!
/// - AFTER SHOP_B5F: **NEVER buys a single 3F stat!** All gold stats come from B5F (+6); 3F is 100% reserved for +500 HP!
///   EXP buys B7F +3 LV up to LV=35 (7F +1 LV at LV=19/34) and post-35 up to max_b7f_post35 WHILE s.atk + 10 <= a_cap;
///   the instant ATK nears a_cap, EXP switches immediately to B7F +5 DEF up to d_cap!
fn buy_stats_brave(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    a_cap: i32,
    d_cap: i32,
    hp_min: i32,
    atk_weight: i32,
    basket: &[(usize, i32)],
    keep_gold: i32,
    keep_rk: i16,
    lv7_cap: u8,
    def7_cap: u8,
    lv7_used: &mut u8,
    def7_used: &mut u8,
    b7f_post35_used: &mut u8,
    max_b7f_post35: u8,
    atk_reserve_extra: i32,
) {
    if s.poison || s.weak { return; }
    if !ensure_shop_ready(s, wd, ce, sc) { return; }

    let has_3f = (s.shops_visited & (1u8 << SHOP_3F)) != 0;
    let has_7f = (s.shops_visited & (1u8 << SHOP_7F)) != 0;
    let has_b5f = (s.shops_visited & (1u8 << SHOP_B5F)) != 0;
    let has_b7f = (s.shops_visited & (1u8 << SHOP_B7F)) != 0;
    let has_acq = (s.shops_visited & (1u8 << SHOP_ACQ)) != 0;

    for _ in 0..80 {
        let mut did = false;

        // 1. Sell strictly surplus RedKeys if cash is low and we need stats/HP
        if has_acq && s.items[IT_RED_KEY] > keep_rk && s.money < keep_gold + 380 {
            if shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) {
                did = true;
            }
        }
        if did { continue; }

        // 2. EXP spending
        if !has_b5f && has_7f {
            if *lv7_used < lv7_cap && s.exp >= 70 && s.atk + 3 <= a_cap + 6 {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[0]) {
                    *lv7_used += 1;
                    continue;
                }
            } else if *def7_used < def7_cap && s.exp >= 20 && s.def < d_cap {
                if shop_action(s, wd, ce, sc, SHOP_7F, &[2]) {
                    *def7_used += 1;
                    continue;
                }
            }
        } else if has_b7f {
            let free_a_rem: i32 = (if s.atk_critical < 150 { 50 } else { 0 })
                + (if s.get_block(wd.f_base24, 11, 6) == 320 { 5 } else { 0 })
                + 2;
            let lv_a_lim = 1050 - free_a_rem;
            let want_lv = s.lv < 35
                || (*b7f_post35_used < max_b7f_post35 && s.atk + 10 <= lv_a_lim.min(a_cap + 12) && s.def + 10 <= d_cap + 12);
            if s.lv == 19 || s.lv == 34 {
                if has_7f && s.exp >= 70 && s.atk + 3 <= a_cap + 6 {
                    if shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { continue; }
                }
            }
            if want_lv && s.exp >= 190 {
                if shop_action(s, wd, ce, sc, SHOP_B7F, &[0]) {
                    if s.lv > 35 { *b7f_post35_used += 1; }
                    continue;
                }
            } else if s.lv >= 35 && !want_lv && s.def + 5 <= d_cap && s.exp >= 50 {
                if shop_action(s, wd, ce, sc, SHOP_B7F, &[2]) { continue; }
            }
        }

        // 3. Emergency / planned 3F +500 HP cushion (always 3F first per Lagrange law!)
        if s.hp < hp_min as i64 {
            let c3 = 20 + s.shop_3f_times;
            let cb = 50 + 2 * s.shop_b5f_times;
            if has_3f && s.money >= c3 + keep_gold && (!has_b5f || 500 * cb >= 800 * c3) {
                if shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { continue; }
            } else if has_b5f && s.money >= cb + keep_gold {
                if shop_action(s, wd, ce, sc, SHOP_B5F, &[0]) { continue; }
            } else if has_3f && s.money >= c3 + keep_gold {
                if shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { continue; }
            }
        }

        // 4. Gold stat buying: STRICTLY B5F once unlocked (ZERO 3F stat pollution!)
        // Reserve exact ATK room under 1,050 for sword5 + base24 Lvupfly + base25 + planned B7F +3 LV + atk_reserve_extra (post-sword4 only!)
        // while still permitting A >= 894 so all 23 steelRocks take 0 DMG!
        let free_a_rem: i32 = (if s.atk_critical < 150 { 50 } else { 0 })
            + (if s.get_block(wd.f_base24, 11, 6) == 320 { 5 } else { 0 })
            + 2
            + (if s.atk_critical >= 100 && s.atk_critical < 150 { atk_reserve_extra } else { 0 });
        let rem_lv_post35 = (max_b7f_post35.saturating_sub(*b7f_post35_used)) as i32;
        let rem_lv_pre35 = if has_b7f && s.lv < 35 { ((35 - s.lv + 2) / 3) * 10 } else { 0 };
        let gold_a_ceil = (1050 - free_a_rem - rem_lv_post35 * 10 - rem_lv_pre35).max(894);
        let eff_a_cap = if has_b5f { a_cap.min(gold_a_ceil).min(1050 - free_a_rem) } else { a_cap };
        let need_a = s.atk + (if has_b5f { 6 } else { 3 }) <= eff_a_cap;
        let need_d = s.def + (if has_b5f { 6 } else { 3 }) <= d_cap;
        if !need_a && !need_d { break; }

        let (sid, cost, step) = if has_b5f {
            (SHOP_B5F, 50 + 2 * s.shop_b5f_times, 6)
        } else if has_3f {
            (SHOP_3F, 20 + s.shop_3f_times, 3)
        } else {
            break;
        };
        if s.money < cost + keep_gold { break; }

        let ch: i8 = if need_a && !need_d {
            1
        } else if need_d && !need_a {
            2
        } else if !has_b5f && s.def >= 135 && s.atk + 22 < s.def && s.atk < a_cap {
            // Once DEF>=135 covers main12..main15 physical mobs, don't starve ATK in Zone 1!
            1
        } else if !basket.is_empty() {
            // Exact marginal combat-damage reduction + armor-break gradient on the target enemy basket!
            let eval_b = |st: &GameState, ce: &mut CombatEngine| -> i64 {
                let mut tot = 0i64;
                for &(eid, wt) in basket {
                    let e = &wd.enemies[eid];
                    let d = st.enemy_damage(wd, ce, eid);
                    if d == UNBREAKABLE {
                        let gap = (e.def + 1 - st.atk).max(1) as i64;
                        tot += (wt as i64) * (50_000 + gap * 900);
                    } else if d > 120 && st.atk <= e.def && (e.sp_mask & ((1u64 << 3) | (1u64 << 31))) == 0 {
                        let gap = (e.def + 1 - st.atk).max(1) as i64;
                        tot += (wt as i64) * ((d.min(3000) as i64) + gap * 900);
                    } else {
                        tot += (wt as i64) * (d.max(0) as i64);
                    }
                }
                tot
            };
            let base_v = eval_b(s, ce);
            s.atk += step;
            let ga = (base_v - eval_b(s, ce)) * (atk_weight as i64);
            s.atk -= step;
            s.def += step;
            let gd = (base_v - eval_b(s, ce)) * ((100 - atk_weight) as i64);
            s.def -= step;
            if ga > gd { 1 } else if gd > ga { 2 } else if s.atk <= s.def { 1 } else { 2 }
        } else {
            if s.atk <= s.def { 1 } else { 2 }
        };

        if !shop_action(s, wd, ce, sc, sid, &[ch]) { break; }
    }
}

/// Harvest all reachable auto-items (keys, gems, potions, moneyPockets, Lvupfly, cross, etc.)
/// respecting protected enemies, door permissions, and ZERO lava when allow_lava=false!
fn harvest_loot(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    allow_yellow: bool,
    allow_blue: bool,
    allow_lava: bool,
    max_dmg: i32,
    prot_mask: u64,
    skip_cells: &[usize],
) -> i32 {
    harvest_loot_ex(s, wd, ce, sc, allow_yellow, allow_blue, allow_lava, max_dmg, prot_mask, skip_cells, None)
}

fn harvest_loot_ex(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    allow_yellow: bool,
    allow_blue: bool,
    allow_lava: bool,
    max_dmg: i32,
    prot_mask: u64,
    skip_cells: &[usize],
    floor_filter: Option<usize>,
) -> i32 {
    if s.poison { return 0; }
    let mut got = 0;
    let mut skipped = skip_cells.to_vec();
    let base13_gp = pack_cell(wd.f_base13, 1, 1);
    if s.items[IT_SHOES] == 0 && !skipped.contains(&base13_gp) {
        skipped.push(base13_gp);
    }
    loop {
        let mut tbits = [0u64; 151];
        let mut any = false;
        for f in 0..NUM_FLOORS {
            if let Some(ff) = floor_filter { if f != ff { continue; } }
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            let base = f * FLOOR_CELLS;
            for i in 0..FLOOR_CELLS {
                let c = base + i;
                if skipped.contains(&c) { continue; }
                let b = s.get_block_cell(c);
                // Auto loot: when crossing lava without shoes, skip ONLY cheap yellowKeys(21=$20); keep redPotions(31=+600 HP > 1 lava -200 HP!)
                let high_val_only = allow_lava && s.items[IT_SHOES] == 0;
                let want = if high_val_only {
                    matches!(b, 22 | 23 | 24 | 26 | 27 | 28 | 29 | 31 | 32 | 33 | 55 | 63 | 320)
                } else {
                    matches!(b, 21 | 22 | 23 | 24 | 26 | 27 | 28 | 29 | 31 | 32 | 33 | 55 | 63 | 320)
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
            hard_protect: true,
            step_protect_items: (1 << 0) | (1 << 1) | (1 << 2),
            allow_yellow,
            allow_blue,
            allow_red: false,
            allow_keydoor: false,
            allow_lava: allow_lava || s.items[IT_SHOES] > 0,
            max_enemy_dmg: max_dmg,
            ..Default::default()
        };
        let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) else { break; };
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
            got += 1;
        } else {
            skipped.push(hit);
        }
    }
    got
}

/// Strict Damage-Tiered Snowball Sweep:
/// - Escalates strictly through damage tiers (0 -> 15 -> 45 -> 110 -> max_abs_dmg) so hero NEVER hits a 200-dmg mob
///   while a 0-dmg or 15-dmg mob is still alive anywhere in the tower!
/// - Clears ALL 0-dmg mobs in one clean pass, then returns after a small batch of non-0-dmg kills so the caller
///   immediately upgrades stats on B5F/B7F before fighting the next enemy (exact graph_opt snowballing on 2D grid!).
fn sweep_enemies_roi(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    roi_tenths: i32,
    max_abs_dmg: i32,
    allow_yellow: bool,
    allow_blue: bool,
    allow_lava: bool,
    prot_mask: u64,
    floor_filter: Option<usize>,
) -> i32 {
    if s.poison || s.weak { return 0; }
    let mut kills = 0;
    let mut paid_kills = 0;
    let mut skipped: Vec<usize> = Vec::new();
    let tiers_all = [0i32, 18, 50, 120, max_abs_dmg];
    let eff_lava = allow_lava || s.items[IT_SHOES] > 0;
    for _ in 0..260 {
        let mut chosen_hit: Option<(usize, ClearOpts, i32)> = None;
        let mut prev_t = -1;
        for &raw_t in &tiers_all {
            let t = raw_t.min(max_abs_dmg);
            if t <= prev_t { continue; }
            prev_t = t;
            // Once we took >=4 non-zero-damage kills, stop & let caller spend gold/EXP on B5F/B7F first!
            if t > 0 && paid_kills >= 4 { break; }
            let mut tbits = [0u64; 151];
            let mut any = false;
            for f in 0..NUM_FLOORS {
                if let Some(ff) = floor_filter { if f != ff { continue; } }
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                if f == wd.f_main20 || f == wd.f_mota5 || f == wd.f_base25 || f == wd.f_mota8 { continue; }
                let base = f * FLOOR_CELLS;
                for i in 0..FLOOR_CELLS {
                    let c = base + i;
                    if skipped.contains(&c) { continue; }
                    // Preserve MOTA1's 4 optional $2 redSlimes & 2 $5 blackSlimes as ultra-cheap (-$10 HP!) knife targets until I337!
                    if f == wd.f_mota1 && s.items[IT_I337] == 0 {
                        let x = i % 13; let y = i / 13;
                        if (y == 7 && (x == 3 || x == 4 || x == 9 || x == 10)) || (y == 6 && (x == 1 || x == 11)) { continue; }
                    }
                    let b = s.get_block_cell(c) as usize;
                    if b == 0 || wd.block_cls[b] != CLS_ENEMY { continue; }
                    let eid = wd.block_enemy[b] as usize;
                    if (prot_mask & ebit(eid)) != 0 { continue; }
                    let e = wd.enemies[eid];
                    if e.not_bomb { continue; }
                    if (e.sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0 { continue; }
                    let dmg = s.enemy_damage(wd, ce, eid);
                    if dmg == UNBREAKABLE || dmg > t || (dmg as i64) >= s.hp - 120 { continue; }
                    let val_g = e.money + e.exp * 5;
                    let max_ok = (val_g * roi_tenths) / 10;
                    if dmg <= max_ok || dmg == 0 {
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }
            }
            if !any { continue; }
            let opts = ClearOpts {
                protected_mask: prot_mask,
                hard_protect: true,
                step_protect_items: (1 << 0) | (1 << 1) | (1 << 2),
                allow_yellow,
                allow_blue,
                allow_red: false,
                allow_keydoor: false,
                allow_lava: eff_lava,
                max_enemy_dmg: t,
                adjacent_goal: true,
                ..Default::default()
            };
            if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, true, opts) {
                chosen_hit = Some((hit, opts, t));
                break;
            }
        }
        let Some((hit, opts, t)) = chosen_hit else { break; };
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) && goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, eff_lava) {
            for _ in 0..3 {
                let nb = s.get_block(hf, hx, hy) as usize;
                if nb != 0 && wd.block_cls[nb] == CLS_ENEMY {
                    let _ = goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, eff_lava);
                } else {
                    break;
                }
            }
            kills += 1;
            if t > 0 { paid_kills += 1; }
        } else {
            skipped.push(hit);
        }
    }
    kills
}

/// Seal strictly wasted doors & wrong MOTA5 emblem corridors for clean 0-waste pathfinding.
fn seal_brave_wasted(s: &mut GameState, wd: &WorldData, grab_b24_lvup: bool) -> Vec<(usize, usize, usize, u16)> {
    let mut coords: Vec<(usize, usize, usize)> = vec![
        (wd.f_base23, 6, 3), (wd.f_base23, 8, 5), (wd.f_base23, 10, 5),
        (wd.f_base12, 4, 2), (wd.f_base12, 5, 1), (wd.f_base12, 6, 1),
        (wd.f_base16, 1, 8),
        (wd.f_base19, 3, 11), (wd.f_base19, 4, 11),
        (wd.f_base20, 1, 10),
        (wd.f_base21, 2, 7), (wd.f_base21, 2, 8), (wd.f_base21, 2, 9), (wd.f_base21, 1, 9),
        (wd.f_main18, 9, 5), (wd.f_main18, 4, 6),
        (wd.f_base12, 2, 6),
        (wd.f_base4, 2, 7), (wd.f_base4, 2, 8),
        (wd.f_base9, 2, 9), (wd.f_base9, 10, 9),
        (wd.f_base9, 8, 1), (wd.f_base9, 9, 2),
        (wd.f_base23, 4, 1),
        (wd.f_main11, 5, 6),
        // Seal Sage & Tyrant corridors on MOTA5!
        (wd.f_mota5, 5, 7), (wd.f_mota5, 6, 6),
    ];
    if !grab_b24_lvup {
        coords.push((wd.f_base24, 2, 11));
        coords.push((wd.f_base24, 3, 11));
        coords.push((wd.f_base24, 4, 11));
        coords.push((wd.f_base24, 5, 11));
    }
    let mut saved = Vec::with_capacity(coords.len());
    for (f, x, y) in coords {
        let orig = s.maps[pack_cell(f, x, y)];
        saved.push((f, x, y, orig));
        s.maps[pack_cell(f, x, y)] = 3; // blueWall
    }
    saved
}

fn unseal_brave_wasted(s: &mut GameState, saved: &[(usize, usize, usize, u16)]) {
    for &(f, x, y, orig) in saved {
        s.maps[pack_cell(f, x, y)] = orig;
    }
}

/// Exact Joint Pre-x4 Endgame Optimizer (Lagrange B5F-first + leftover 7F +2 DEF + 7F +1 LV + 3F/B5F HP -> x4 -> Vamp!).
fn optimize_brave_endgame(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
) -> bool {
    if s.poison { if !cure_poison_nearest(s, wd, ce, sc) { return false; } }
    if s.weak { if !cure_weak_nearest(s, wd, ce, sc) { return false; } }
    if !ensure_shop_ready(s, wd, ce, sc) { return false; }

    let e_vamp = wd.enemy_idx("vamp");

    // Reserve exact keys for base25 (1 kd + 1 yk) + MOTA7 superPotion corridor if still sealed!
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

    let max_hp_left = |mut m: i32, mut ex: i32, mut t3: i32, mut tb: i32, mut atk: i32, mut def: i32, k2_7f: i32| -> (i64, i32, i32) {
        let mut add_hp: i64 = 0;
        while ex >= 70 { ex -= 70; add_hp += 250; atk += 3; def += 3; }
        for _ in 0..k2_7f {
            if ex >= 20 { ex -= 20; def += 2; }
        }
        loop {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if 500 * cb >= 800 * c3 && m >= c3 { m -= c3; t3 += 1; add_hp += 500; }
            else if m >= cb { m -= cb; tb += 1; add_hp += 800; }
            else if m >= c3 { m -= c3; t3 += 1; add_hp += 500; }
            else { break; }
        }
        (add_hp, atk, def)
    };

    let eval_inner = |st: &GameState, ce: &mut CombatEngine, lv_b: i32, de: i32, ae: i32, ga: i32, gd: i32, b5f_first: bool, k2_7f: i32| -> i64 {
        let ex0 = st.exp - lv_b * 190 - de * 50 - ae * 50;
        if ex0 < 0 { return i64::MIN; }
        if k2_7f * 20 > (ex0 % 70) { return i64::MIN; }
        let mut atk = st.atk + lv_b * 10 + ae * 3;
        let mut def = st.def + lv_b * 10 + de * 5;
        let mut hp = st.hp + (lv_b as i64) * 600;
        let mut m = st.money;
        let mut t3 = st.shop_3f_times;
        let mut tb = st.shop_b5f_times;
        let mut rem_a = ga * 3;
        while rem_a > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_a >= 6 && (b5f_first || cb <= 2 * c3 + 1) && m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; atk += 3; rem_a -= 3; }
            else if m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else { return i64::MIN; }
        }
        let mut rem_d = gd * 3;
        while rem_d > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_d >= 6 && (b5f_first || cb <= 2 * c3 + 1) && m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; def += 3; rem_d -= 3; }
            else if m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else { return i64::MIN; }
        }
        let (dhp, fa, fd) = max_hp_left(m, ex0, t3, tb, atk, def, k2_7f);
        hp += dhp;
        let vd = ce.calc_damage_cached(
            e_vamp, &wd.enemies[e_vamp],
            fa + 2, fd + 2, st.agi, st.cri,
            st.atk_critical, st.def_critical,
            st.proof_type, st.proof_lv, st.items[IT_AMULET] > 0, st.mdef,
        );
        if vd == UNBREAKABLE { return i64::MIN; }
        let lava_b24: i64 = if st.items[IT_SHOES] == 0 { 450 } else { 0 };
        let hp4 = hp * 4 + 800 - lava_b24;
        if (vd as i64) >= hp4 { return i64::MIN; }
        hp4 - vd as i64
    };

    let eval_end = |st: &GameState, ce: &mut CombatEngine, lv_b: i32, de: i32, ae: i32, ga: i32, gd: i32| -> (i64, bool, i32) {
        let ex0 = st.exp - lv_b * 190 - de * 50 - ae * 50;
        if ex0 < 0 { return (i64::MIN, true, 0); }
        let max_k2 = (ex0 % 70) / 20;
        let mut bv = i64::MIN;
        let mut bb5 = true;
        let mut bk2 = 0;
        for b5 in [true, false] {
            for k2 in [max_k2, 0] {
                let v = eval_inner(st, ce, lv_b, de, ae, ga, gd, b5, k2);
                if v > bv { bv = v; bb5 = b5; bk2 = k2; }
                if k2 == 0 { break; }
            }
        }
        (bv, bb5, bk2)
    };

    let mut best_final = i64::MIN;
    let mut best_plan = (0i32, 0i32, 0i32, 0i32, 0i32);
    let mut best_b5 = true;
    let mut best_k2 = 0i32;

    let max_lv = (s.exp / 190).min(24);
    let max_de = (s.exp / 50).min(80);
    let ga_cri = ((1200 - s.atk_critical - (s.atk + 2)).max(0) + 2) / 3;
    let gd_mx = (((1498 - s.def).max(0) + 2) / 3).min(180);

    for de in (0..=max_de).step_by(2) {
        for ga in [0, ga_cri.saturating_sub(1), ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(4) {
                let (v, b5, k2) = eval_end(s, ce, 0, de, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, de, 0, ga, gd); best_b5 = b5; best_k2 = k2; }
            }
        }
    }
    for lv_b in (0..=max_lv).step_by(2) {
        for ga in [0, ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(6) {
                let (v, b5, k2) = eval_end(s, ce, lv_b, 0, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (lv_b, 0, 0, ga, gd); best_b5 = b5; best_k2 = k2; }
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
                let (v, b5, k2) = eval_end(s, ce, nl, nde, nae, nga, ngd);
                if v > best_final { best_final = v; best_plan = (nl, nde, nae, nga, ngd); best_b5 = b5; best_k2 = k2; imp = true; }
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
        if rem_a >= 6 && (best_b5 || cb <= 2 * c3 + 1) && s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6; }
        else if s.money >= c3 { let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[1]); rem_a -= 3; }
        else if s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[1]); rem_a -= 6; }
        else { break; }
    }
    let mut rem_d = gd * 3;
    while rem_d > 0 {
        let c3 = 20 + s.shop_3f_times; let cb = 50 + 2 * s.shop_b5f_times;
        if rem_d >= 6 && (best_b5 || cb <= 2 * c3 + 1) && s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6; }
        else if s.money >= c3 { let _ = shop_action(s, wd, ce, sc, SHOP_3F, &[2]); rem_d -= 3; }
        else if s.money >= cb { let _ = shop_action(s, wd, ce, sc, SHOP_B5F, &[2]); rem_d -= 6; }
        else { break; }
    }
    while s.exp >= 70 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
        if !shop_action(s, wd, ce, sc, SHOP_7F, &[0]) { break; }
    }
    for _ in 0..best_k2 {
        if s.exp >= 20 && (s.shops_visited & (1u8 << SHOP_7F)) != 0 {
            let _ = shop_action(s, wd, ce, sc, SHOP_7F, &[2]);
        }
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

/// Count exact RedKeys still required for planned remaining RedDoors (prevents premature RK selling!).
fn rks_needed(s: &GameState, wd: &WorldData, g: &BraveWrGenome) -> i16 {
    let mut r: i16 = 0;
    if g.grab_shield1_z1 && s.get_block(wd.f_main12, 8, 8) == 36 { r += 1; }
    if s.get_block(wd.f_main11, 1, 7) == 24 { r += 1; }
    if ((s.visited >> wd.f_mota1) & 1) == 0 { r += 2; }
    else if s.get_block(wd.f_mota1, 6, 5) == 19 { r += 1; }
    if s.proof_lv < 3 { r += 1; }
    if !g.skip_mota10 && (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 { r += 1; }
    if s.items[IT_KNIFE] == 0 && s.items[IT_I337] == 0 && s.get_block(wd.f_base10, 6, 3) != 0 { r += 1; }
    if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { r += 1; }
    if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { r += 1; }
    if g.open_mota6_pots && s.get_block(wd.f_mota6, 10, 5) == 19 { r += 1; }
    if g.buy_shoes && s.items[IT_SHOES] == 0 { r += 3; }
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 { r += 3; }
    if s.get_block(wd.f_mota9, 6, 1) == 43 { r += 2; }
    if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { r += 2; }
    r
}

/// Exact safe RedKey reserve: frees Zone-1 RKs for cash (25+ lie ahead!), reserves full `rks_needed` from base15+!
fn rks_hold_safe(s: &GameState, wd: &WorldData, g: &BraveWrGenome, min_keep: i16) -> i16 {
    if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {
        return min_keep;
    }
    let need = rks_needed(s, wd, g);
    if ((s.visited >> wd.f_base15) & 1) != 0 {
        return need.max(min_keep);
    }
    let mut future: i16 = 0;
    for f in 0..NUM_FLOORS {
        if f == wd.f_base25 || f == wd.f_mota8 || f == wd.f_base23 { continue; }
        let base = f * FLOOR_CELLS;
        for ci in 0..FLOOR_CELLS {
            let b = s.get_block_cell(base + ci);
            if b == 23 || b == 26 { future += 1; }
        }
    }
    (need - (future - 6).max(0)).max(min_keep)
}

/// Complete 57-floor 0-HP Exact 2D-Grid Brave WR Solver!
pub fn solve_brave_wr(
    wd: &WorldData,
    prefix_tokens: &[String],
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    g: &BraveWrGenome,
    record_route: bool,
) -> Result<GameState, u16> {
    let mut s = build_prefix_state(wd, prefix_tokens, g.prefix_act, record_route);
    let saved_seals = seal_brave_wasted(&mut s, wd, g.grab_b24_lvup);

    // Pre-index all key enemy IDs
    let e_rp = wd.enemy_idx("redPriest");
    let e_gp = wd.enemy_idx("grayPriest");
    let e_wk = wd.enemy_idx("whiteKing");
    let e_gk = wd.enemy_idx("greenKing");
    let e_bw = wd.enemy_idx("brownWizard");
    let e_rw = wd.enemy_idx("redWizard");
    let e_bp = wd.enemy_idx("badPrincess");
    let e_bh = wd.enemy_idx("badHero");
    let e_zk = wd.enemy_idx("zombieKnight");
    let e_bk = wd.enemy_idx("blueKnight");
    let e_gs = wd.enemy_idx("ghostSkeleton");
    let e_bg = wd.enemy_idx("blueGuard");
    let e_yk = wd.enemy_idx("yellowKing");
    let e_so = wd.enemy_idx("soldier");
    let e_rg = wd.enemy_idx("redGuard");
    let e_rk = wd.enemy_idx("redKnight");
    let e_wg = wd.enemy_idx("whiteGhost");
    let e_rs = wd.enemy_idx("redSwordsman");
    let e_dr = wd.enemy_idx("magicDragon");
    let e_sr = wd.enemy_idx("steelRock");
    let e_pb = wd.enemy_idx("poisonBat");
    let e_pz = wd.enemy_idx("poisonZombie");
    let e_ps = wd.enemy_idx("poisonSkeleton");
    let e_dk = wd.enemy_idx("darkKnight");
    let e_rk_boss = wd.enemy_idx("redKing");
    let e_e336 = wd.enemy_idx("E336");
    let e_bmag = wd.enemy_idx("blackMagician");

    let e_oct = wd.enemy_idx("octopus");
    let mask_pw = ebit(e_pb) | ebit(e_pz) | ebit(e_ps) | ebit(e_rk_boss) | ebit(e_oct);
    let mask_magic_z1 = if g.defer_magic_z1 { ebit(e_rp) | ebit(e_wk) | ebit(e_gp) } else { 0 };
    let mask_magic_all = ebit(e_rp) | ebit(e_wk) | ebit(e_gk) | ebit(e_bw) | ebit(e_rw);

    // Exact profitable-ROI magic protection mask: defer magic enemies ONLY while dmg is high (never starving midgame cash!).
    // When buy_amulet=true & defer_magic_mid=false, protect ONLY redWizard (>12 dmg) so early brownWizard/greenKing cash flows freely while redWizard waits for amulet+sword4 (396->4 dmg!!)!
    let magic_prot = |st: &GameState, ce: &mut CombatEngine, base: u64| -> u64 {
        let mut m = base;
        if g.defer_magic_mid {
            if st.enemy_damage(wd, ce, e_rp) > 25 { m |= ebit(e_rp); }
            if st.enemy_damage(wd, ce, e_wk) > 35 { m |= ebit(e_wk); }
            if st.enemy_damage(wd, ce, e_gk) > 55 { m |= ebit(e_gk); }
            if st.enemy_damage(wd, ce, e_bw) > 55 { m |= ebit(e_bw); }
            let rw_lim = if g.buy_amulet { 12 } else { 105 };
            if st.enemy_damage(wd, ce, e_rw) > rw_lim { m |= ebit(e_rw); }
        } else if g.buy_amulet {
            if st.enemy_damage(wd, ce, e_rw) > 12 { m |= ebit(e_rw); }
        }
        m
    };
    // Full sweep protection mask: magic ROI + defer heavy physical mobs (>60 dmg) during global sweeps
    let dyn_prot = |st: &GameState, ce: &mut CombatEngine, base: u64| -> u64 {
        let mut m = magic_prot(st, ce, base);
        for &eid in &[e_bk, e_yk, e_so, e_rg, e_rk, e_wg, e_rs] {
            if st.enemy_damage(wd, ce, eid) > 60 { m |= ebit(eid); }
        }
        m
    };

    let skip_sp = [
        pack_cell(wd.f_base18, 6, 1),
        pack_cell(wd.f_mota7, 6, 1),
    ];

    let mut lv7_used: u8 = 0;
    let mut def7_used: u8 = 0;
    let mut b7f_post35_used: u8 = 0;

    macro_rules! fail {
        ($code:expr) => {{
            if record_route {
                eprintln!(
                    "  [FAIL code={}] floor={}({},{}) HP={} LV={} A={}({}) D={}({}) AGI={} $={} E={} t3={} tb={} K={}/{}/{}/{} kd={} kn={} I337={} P={}:{} d18={} f10={} pois={} weak={}",
                    $code, wd.floor_ids[s.floor as usize], s.x, s.y, s.hp, s.lv,
                    s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp,
                    s.shop_3f_times, s.shop_b5f_times,
                    s.items[0], s.items[1], s.items[2], s.items[3], s.items[IT_KEYDOOR], s.items[IT_KNIFE], s.items[IT_I337],
                    s.proof_type, s.proof_lv, s.door_b18, s.flag_10f as u8, s.poison as u8, s.weak as u8
                );
            }
            unseal_brave_wasted(&mut s, &saved_seals);
            return Err($code);
        }};
    }

    // Helper: iteratively buy stats, harvest, sweep, and reach a goal tile safely!
    let reach_with_stats = |s: &mut GameState,
                            ce: &mut CombatEngine,
                            sc: &mut SearchScratch,
                            tf: usize,
                            tx: usize,
                            ty: usize,
                            adj: bool,
                            allow_red: bool,
                            allow_lava: bool,
                            allow_kd: bool,
                            a_cap: i32,
                            d_cap: i32,
                            hp_min: i32,
                            atk_w: i32,
                            basket: &[(usize, i32)],
                            keep_g: i32,
                            keep_rk: i16,
                            prot: u64,
                            max_dmg: i32,
                            lv7_u: &mut u8,
                            def7_u: &mut u8,
                            b7f_u: &mut u8| -> bool {
        let mut cur_prot = prot;
        for attempt in 0..16 {
            if s.poison { let _ = cure_poison_nearest(s, wd, ce, sc); }
            if s.weak { let _ = cure_weak_nearest(s, wd, ce, sc); }
            if (s.shops_visited & (1u8 << SHOP_KEY)) != 0 {
                if s.items[IT_YELLOW_KEY] < 2 && s.money >= 40 {
                    let _ = ensure_keys(s, wd, ce, sc, 2, 0);
                }
                if attempt >= 1 && s.items[IT_BLUE_KEY] < 1 && s.money >= 80 {
                    let _ = ensure_keys(s, wd, ce, sc, 0, 1);
                }
            }
            if allow_kd && s.items[IT_KEYDOOR] < 2 && (s.shops_visited & (1u8 << SHOP_DOOR)) != 0 && s.money >= 300 {
                let _ = ensure_keydoor(s, wd, ce, sc, 2);
            }
            let rk_hold = rks_hold_safe(s, wd, g, keep_rk);
            buy_stats_brave(
                s, wd, ce, sc, a_cap, d_cap, hp_min, atk_w, basket, keep_g, rk_hold,
                g.p1_max_lv7, g.p1_max_def7, lv7_u, def7_u, b7f_u, g.max_b7f_lv_post35, g.atk_reserve_extra,
            );
            try_upgrade_brave(s, wd, ce, sc, cur_prot);
            // Always try 0-lava first when !shoes!
            let eff_lava = allow_lava || s.items[IT_SHOES] > 0;
            let lava_modes: &[bool] = if eff_lava && s.items[IT_SHOES] == 0 {
                &[false, true]
            } else if eff_lava {
                &[true]
            } else {
                &[false]
            };
            // Goal pathfinding ONLY protects magic_prot (NOT physical blockers!) and allows breaking 1 blocking magic mob at attempt >= 3!
            let goal_prot = if attempt < 3 { magic_prot(s, ce, cur_prot) } else if attempt < 6 { cur_prot } else { cur_prot & mask_pw };
            for &try_l in lava_modes {
                let opts = ClearOpts {
                    protected_mask: goal_prot,
                    hard_protect: attempt < 3,
                    step_protect_items: (1 << 0) | (1 << 1) | (1 << 2),
                    allow_yellow: true,
                    allow_blue: true,
                    allow_red,
                    allow_keydoor: allow_kd,
                    allow_lava: try_l,
                    max_enemy_dmg: max_dmg,
                    adjacent_goal: adj,
                    ..Default::default()
                };
                if clear_path_to(s, wd, ce, sc, tf, tx, ty, opts) {
                    return true;
                }
            }
            // Global sweeps ALWAYS keep magic_prot & avoid repeat lava entries unless shoes owned or genuinely stalled!
            let sw_prot = if attempt < 4 { dyn_prot(s, ce, prot | mask_pw) } else { magic_prot(s, ce, prot | mask_pw) };
            let sw_lava = s.items[IT_SHOES] > 0 || (eff_lava && attempt >= 8);
            harvest_loot(s, wd, ce, sc, true, true, sw_lava, 150, sw_prot, &skip_sp);
            sweep_enemies_roi(s, wd, ce, sc, 1000, 0, true, attempt >= 1, sw_lava, sw_prot, None);
            sweep_enemies_roi(s, wd, ce, sc, 22, 240, true, attempt >= 2, sw_lava, sw_prot, None);
            if attempt >= 5 {
                sweep_enemies_roi(s, wd, ce, sc, 34, 550, true, true, sw_lava, sw_prot, None);
                harvest_loot(s, wd, ce, sc, true, true, sw_lava, 350, sw_prot, &skip_sp);
                // Before B5F, avoid silently dumping extra 3F stat buys unless genuinely stalled (attempt>=9); prefer FREE 3F HP!
                let (ba, bd) = if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 && attempt < 9 {
                    (a_cap, d_cap)
                } else {
                    (a_cap + 12, d_cap + 18)
                };
                buy_stats_brave(
                    s, wd, ce, sc, ba, bd, hp_min.max(1200), atk_w, basket,
                    0, rk_hold, g.p1_max_lv7, g.p1_max_def7, lv7_u, def7_u, b7f_u, g.max_b7f_lv_post35, g.atk_reserve_extra,
                );
            }
            if attempt >= 10 {
                let em_prot = mask_pw | (if g.defer_magic_mid && (s.shops_visited & (1u8 << SHOP_B5F)) != 0 && s.enemy_damage(wd, ce, e_rw) > 0 { ebit(e_rw) } else { 0 });
                sweep_enemies_roi(s, wd, ce, sc, 55, 1100, true, true, eff_lava, em_prot, None);
            }
            let _ = &mut cur_prot;
        }
        false
    };

    // =========================================================================
    // STAGE 1: ZONE 1 (main8 -> main15 SHOP_ACQ -> main20 badPrincess -> MOTA5 Brave -> base5 SHOP_B5F)
    // =========================================================================
    let z1_basket_early = [(wd.enemy_idx("skeletonCaptain"), 4), (wd.enemy_idx("redBat"), 4), (wd.enemy_idx("yellowKnight"), 6)];
    let z1_basket_late = [(e_bp, 4), (e_bh, 4), (wd.enemy_idx("redBat"), 2), (wd.enemy_idx("blackSlime"), 2)];
    let z1_prot = mask_magic_z1 | mask_pw | ebit(e_so) | ebit(e_bg) | ebit(e_gs) | ebit(e_bk) | ebit(e_zk);

    if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 {

    // Ensure Fly Wing (if starting at act#1178)
    if s.items[IT_FLY] == 0 {
        if !reach_with_stats(&mut s, ce, sc, wd.f_main8, 10, 8, true, false, false, false, 80, 75, g.p1_hp_min, g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 900, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(10);
        }
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main8, 10, 8, MODE_AUTO, false);
    }

    // Drop main9(2,7) -> main10(2,7) -> escape main10(5,1) once ready (need A>=80 for rock/blackSlime, D>=68, 5+ YK, HP>=800!)
    if ((s.visited >> wd.f_main10) & 1) == 0 {
        // Ensure SHOP_7F is visited if starting from early prefix (e.g. act#1526)!
        if (s.shops_visited & (1u8 << SHOP_7F)) == 0 {
            if reach_with_stats(&mut s, ce, sc, wd.f_main7, 3, 10, true, false, false, false, 90, 85, g.p1_hp_min.max(500), g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 1200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
                if goto_and_act(&mut s, wd, ce, sc, wd.f_main7, 3, 10, MODE_AUTO, false) && s.active_shop == SHOP_7F as u8 {
                    s.apply_shop_choice(SHOP_7F as u8, -1);
                }
            }
        }
        if !reach_with_stats(&mut s, ce, sc, wd.f_main9, 2, 7, true, false, false, false, 95, 95, g.p1_hp_min.max(550), g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 1200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(11);
        }
        // Farm main1..main9 cleanly until hero can walk straight out of no-shop main10(2,7)->(5,1)!
        let m10_basket = [(wd.enemy_idx("rock"), 8), (wd.enemy_idx("blackSlime"), 8), (wd.enemy_idx("skeletonCaptain"), 4)];
        for _ in 0..16 {
            buy_stats_brave(&mut s, wd, ce, sc, 96, 92, g.p1_hp_min.max(850), 48, &m10_basket, 100, 2, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
            let _ = ensure_keys(&mut s, wd, ce, sc, 6, 0);
            if s.atk >= 80 && s.def >= 68 && s.hp >= 750 && s.items[IT_YELLOW_KEY] >= 5 { break; }
            harvest_loot(&mut s, wd, ce, sc, true, true, false, 200, z1_prot, &skip_sp);
            sweep_enemies_roi(&mut s, wd, ce, sc, 28, 350, true, false, false, z1_prot, None);
            if s.atk < 80 || s.def < 68 {
                sweep_enemies_roi(&mut s, wd, ce, sc, 50, 800, true, true, false, mask_pw, None);
            }
        }
        let _ = ensure_keys(&mut s, wd, ce, sc, 6, 0);
        buy_stats_brave(&mut s, wd, ce, sc, 100, 96, g.p1_hp_min.max(900), 48, &m10_basket, 0, 2, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_main9, 2, 7, ClearOpts { allow_yellow: true, allow_blue: true, max_enemy_dmg: 1500, adjacent_goal: true, ..Default::default() }) { fail!(12); }
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_main9, 2, 7, MODE_AUTO, false) { fail!(12); }
        // Escape main10 via (5,1) upFloor -> main9 (also grabs main10(4,8) greenGem!)
        let o_m10 = ClearOpts { allow_yellow: true, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: 2500, ..Default::default() };
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 4, 8, o_m10);
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 5, 1, o_m10) {
            if !clear_path_to(&mut s, wd, ce, sc, wd.f_main10, 10, 8, o_m10) { fail!(13); }
        }
    }

    // Visit main13(10,6) SHOP_KEY FIRST (0 BlueDoors needed!) when starting from early prefix (act=1866/1889)!
    if (s.shops_visited & (1u8 << SHOP_KEY)) == 0 {
        let z1_key_basket = [
            (wd.enemy_idx("slimelord"), 8),
            (wd.enemy_idx("yellowKnight"), 6),
            (wd.enemy_idx("zombie"), 4),
            (wd.enemy_idx("skeletonSoilder"), 4),
        ];
        // Grab FREE main10(11,1) bigKey (+1 YK, +1 BK, +1 RK) right off main11(11,1) if not yet taken!
        if s.get_block(wd.f_main10, 11, 1) == 26 {
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_main10, 11, 1, false, false, false, false, 95, 115, g.p1_hp_min, 25, &z1_key_basket, 0, 2, z1_prot, 1500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        }
        // Visit main13(10,6) SHOP_KEY (ONLY 1 YellowDoor, 0 BlueDoors!; NOTE: SHOP_KEY leave choice is -1!)
        if !reach_with_stats(&mut s, ce, sc, wd.f_main13, 10, 6, true, false, false, false, 108, 138, g.p1_hp_min, 25, &z1_key_basket, 0, 2, z1_prot, 1800, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(14);
        }
        if goto_and_act(&mut s, wd, ce, sc, wd.f_main13, 10, 6, MODE_AUTO, false) && s.active_shop == SHOP_KEY as u8 {
            s.apply_shop_choice(SHOP_KEY as u8, -1);
        }
        // Also grab FREE main12(8,8) shield1 (+15 DEF, +5 dc, +1 BK, +1 RK = net 0 RKs!) right after SHOP_KEY if profitable!
        if g.grab_shield1_z1 && s.get_block(wd.f_main12, 8, 8) == 36 && s.items[IT_RED_KEY] >= 1 {
            if reach_with_stats(&mut s, ce, sc, wd.f_main12, 11, 10, false, true, false, false, 135, 162, g.p1_hp_min, 32, &[(wd.enemy_idx("redBat"), 10), (wd.enemy_idx("slimelord"), 4)], 0, 1, z1_prot, 2000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
                let o12 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: true, max_enemy_dmg: 1400, ..Default::default() };
                for (rx, ry) in [(10, 8), (11, 8), (10, 9), (11, 9), (10, 10), (8, 8)] {
                    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, rx, ry, o12);
                }
            }
        }
    }

    // Visit main14(2,1) Appraiser (talk 1) & main15(9,1) SHOP_ACQ if not yet visited!
    // Hop floor-by-floor (main14 -> main15 -> SHOP_ACQ) keeping $80 for 1 BlueKey per hop so early prefixes (act=1866/1889) never run dry!
    if (s.shops_visited & (1u8 << SHOP_ACQ)) == 0 {
        let z1_acq_basket = [
            (wd.enemy_idx("slimelord"), 6),
            (wd.enemy_idx("skeletonCaptain"), 6),
            (wd.enemy_idx("redBat"), 6),
            (wd.enemy_idx("yellowKnight"), 4),
        ];
        if ((s.visited >> wd.f_main14) & 1) == 0 {
            let kg = if s.items[IT_BLUE_KEY] < 1 { 80 } else { 0 };
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_main14, 2, 7, false, false, false, false, 120, 148, g.p1_hp_min, 28, &z1_acq_basket, kg, 2, z1_prot, 2000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        }
        if ((s.visited >> wd.f_main15) & 1) == 0 {
            let kg = if s.items[IT_BLUE_KEY] < 1 { 80 } else { 0 };
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_main15, 6, 11, false, false, false, false, 132, 160, g.p1_hp_min, 28, &z1_acq_basket, kg, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        }
        if !reach_with_stats(&mut s, ce, sc, wd.f_main15, 9, 1, true, false, false, false, 145, 168, g.p1_hp_min, g.p1_atk_weight, &z1_acq_basket, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(15);
        }
        if goto_and_act(&mut s, wd, ce, sc, wd.f_main15, 9, 1, MODE_AUTO, false) && s.active_shop == SHOP_ACQ as u8 {
            s.apply_shop_choice(SHOP_ACQ as u8, 3);
        }
    }
    if s.npc13_times == 0 {
        if reach_with_stats(&mut s, ce, sc, wd.f_main14, 2, 1, true, false, false, false, 175, 175, g.p1_hp_min, g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, false);
        }
    }

    // Rush Zone-1 equipment milestones (huge Zone-1 combat savings!) WITHOUT over-buying 3F stats BEFORE grabbing free gear!
    // Subtract uncollected sword2 (+25A), shield2 (+20D), shield1 (+15D), Lvupfly (+5A/+5D) from (a_cap, d_cap) -> saves 10-14 3F buys (+18,000+ HP!!)!
    let z1_eff_caps = |st: &GameState| -> (i32, i32) {
        let pend_a = (if g.grab_sword2_z1 && st.get_block(wd.f_main18, 1, 10) == 37 { 25 } else { 0 })
            + (if st.get_block(wd.f_main14, 11, 3) == 320 { 5 } else { 0 })
            + (if st.items[IT_RED_KEY] >= 3 && st.get_block(wd.f_main11, 1, 4) == 320 { 5 } else { 0 });
        let pend_d = (if g.grab_shield1_z1 && st.get_block(wd.f_main12, 8, 8) == 36 { 15 } else { 0 })
            + (if g.grab_shield2_z1 && st.get_block(wd.f_main17, 6, 11) == 38 { 20 } else { 0 })
            + (if st.get_block(wd.f_main14, 11, 3) == 320 { 5 } else { 0 })
            + (if st.items[IT_RED_KEY] >= 3 && st.get_block(wd.f_main11, 1, 4) == 320 { 5 } else { 0 });
        ((g.p1_bp_atk - pend_a).max(145), (g.p1_bp_def - pend_d).max(175))
    };
    if g.grab_shield1_z1 && s.get_block(wd.f_main12, 8, 8) == 36 && s.items[IT_RED_KEY] >= 1 {
        let (ea, ed) = z1_eff_caps(&s);
        if reach_with_stats(&mut s, ce, sc, wd.f_main12, 11, 10, false, true, false, false, ea.min(180), ed.min(180), g.p1_hp_min, g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            let o12 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: true, max_enemy_dmg: 1200, ..Default::default() };
            for (rx, ry) in [(10, 8), (11, 8), (10, 9), (11, 9), (10, 10), (8, 8)] {
                let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main12, rx, ry, o12);
            }
        }
    }
    // Grab main14(11,3) Lvupfly (+5A,+5D,+1000 HP!) & main11(1,4) Lvupfly EARLY so they replace 3F buys BEFORE main17/18!
    {
        let (ea, ed) = z1_eff_caps(&s);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_main14, 11, 3, false, false, false, false, ea, ed, g.p1_hp_min, g.p1_atk_weight, &z1_basket_early, 0, 2, z1_prot, 1500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if s.items[IT_RED_KEY] >= 3 && s.get_block(wd.f_main11, 1, 4) == 320 {
        let (ea, ed) = z1_eff_caps(&s);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_main11, 1, 4, false, true, false, false, ea, ed, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 3, z1_prot, 1500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    // Clean floor hop main16 -> main17 -> main18 grabbing shield2 (+20D) & sword2 (+25A) BEFORE buying up to p1_bp_atk/def!
    if ((s.visited >> wd.f_main17) & 1) == 0 {
        let (ea, ed) = z1_eff_caps(&s);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_main17, 6, 1, false, false, false, false, ea, ed, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if g.grab_shield2_z1 && s.get_block(wd.f_main17, 6, 11) == 38 {
        let (ea, ed) = z1_eff_caps(&s);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_main17, 6, 11, false, false, false, false, ea, ed, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if g.grab_sword2_z1 && s.get_block(wd.f_main18, 1, 10) == 37 {
        let (ea, ed) = z1_eff_caps(&s);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_main18, 1, 10, false, false, false, false, ea, ed, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 2200, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }

    // Beat main20(6,2) badPrincess -> pickaxe + main20 rewards!
    // Use FREE early 3F +500 HP tanking first (0 3F stat slots wasted!) instead of over-buying Zone-1 3F stats!
    if !reach_with_stats(&mut s, ce, sc, wd.f_main20, 6, 2, false, false, false, false, g.p1_bp_atk, g.p1_bp_def, g.p1_hp_min.max(1200), g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 3000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(16);
    }
    let d_bp = s.enemy_damage(wd, ce, e_bp);
    if d_bp == UNBREAKABLE || (d_bp as i64) >= s.hp - 10 {
        let _ = ensure_shop_ready(&mut s, wd, ce, sc);
        // Prefer FREE 3F +500 HP tanking first (ZERO 3F stat slots wasted!) unless badPrincess is unbreakable or > 4200 dmg!
        let (ba, bd) = if d_bp == UNBREAKABLE || d_bp > 4200 { (g.p1_bp_atk + 18, g.p1_bp_def + 18) } else { (s.atk, s.def) };
        buy_stats_brave(&mut s, wd, ce, sc, ba, bd, (d_bp.min(4500) + 150).max(g.p1_hp_min), g.p1_atk_weight, &[(e_bp, 10)], 0, 2, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, false) { fail!(17); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_main20, 6, 1, MODE_AUTO, false) { fail!(17); }
    for &(rx, ry) in &[
        (1,1), (11,1), (1,2), (11,2),
        (2,1), (3,1), (4,1), (8,1), (9,1), (10,1),
        (8,2), (9,2), (10,2), (2,2), (3,2), (4,2), (6,7),
    ] {
        if s.get_block(wd.f_main20, rx, ry) != 0 {
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main20, rx, ry, ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, max_enemy_dmg: 800, ..Default::default() });
        }
    }
    let _ = ensure_shop_ready(&mut s, wd, ce, sc);

    // Return pickaxe to main2(6,2) thief -> unlock base1 -> base2(6,6) magicKey!
    if s.items[IT_PICKAXE] > 0 {
        let o_free = ClearOpts { allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: -1, adjacent_goal: true, ..Default::default() };
        if clear_path_to(&mut s, wd, ce, sc, wd.f_main2, 6, 2, o_free) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main2, 6, 2, MODE_AUTO, false);
        }
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_base2, 6, 6, true, false, false, false, g.p1_bh_atk, g.p1_bh_def, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(18);
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, false) { fail!(19); }

    // Enter MOTA1..MOTA5 via main17(3,1) RedDoor -> pick Brave Emblem MOTA5(11,1) -> beat badHero!
    // MUST hold >= 2 RKs here: 1 for main17(3,1) + 1 for MOTA1(6,5)! (MOTA5(11,11) refunds MOTA5(11,5)!)
    if s.items[IT_RED_KEY] < 2 { fail!(20); }
    if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
    if !reach_with_stats(&mut s, ce, sc, wd.f_main17, 3, 1, false, true, false, false, g.p1_bh_atk, g.p1_bh_def, g.p1_hp_min, g.p1_atk_weight, &z1_basket_late, 0, 2, z1_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(21);
    }
    if s.floor as usize != wd.f_mota1 {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main17, 3, 1, MODE_AUTO, false);
    }
    if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
    // Grab FREE MOTA1(1,1) redGem (+2 ATK) and MOTA1(11,1) blueGem (+2 DEF) while passing through MOTA1!
    if s.floor as usize == wd.f_mota1 {
        let o_m1 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: 600, ..Default::default() };
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota1, 1, 1, o_m1);
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota1, 11, 1, o_m1);
    }
    // Prepare stats + FREE 3F +500 HP cushion for MOTA1..MOTA5 + badHero!
    // CRITICAL: Step to MOTA5(11,11) FIRST to pick up the FREE RedKey before opening MOTA5(11,5) RedDoor, and pass mask_pw (not z1_prot) so MOTA2/4 magic mobs never stall!
    let d_bh0 = s.enemy_damage(wd, ce, e_bh);
    let bh_hp_need = if d_bh0 == UNBREAKABLE { 4500 } else { (d_bh0 + 450).min(5500) };
    let rk_m5 = if s.get_block(wd.f_mota1, 6, 5) == 19 { 1 } else { 0 };
    if s.get_block(wd.f_mota5, 11, 11) == 23 {
        if !reach_with_stats(&mut s, ce, sc, wd.f_mota5, 11, 11, false, true, false, false, g.p1_bh_atk, g.p1_bh_def, g.p1_hp_min.max(bh_hp_need), g.p1_atk_weight, &[(e_bh, 10)], 0, rk_m5, mask_pw, 4500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(22);
        }
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_mota5, 11, 1, false, true, false, false, g.p1_bh_atk, g.p1_bh_def, g.p1_hp_min.max(bh_hp_need), g.p1_atk_weight, &[(e_bh, 10)], 0, 1, mask_pw, 4500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(22);
    }
    // Talk to badHero MOTA5(6,10) & defeat him!
    let o_m5 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: 6000, adjacent_goal: true, ..Default::default() };
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, o_m5) { fail!(23); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, false) { fail!(23); }
    let d_bh = s.enemy_damage(wd, ce, e_bh);
    if d_bh == UNBREAKABLE || (d_bh as i64) >= s.hp - 5 {
        let _ = ensure_shop_ready(&mut s, wd, ce, sc);
        let (ba, bd) = if d_bh == UNBREAKABLE || d_bh > 4800 { (g.p1_bh_atk + 24, g.p1_bh_def + 24) } else { (s.atk, s.def) };
        buy_stats_brave(&mut s, wd, ce, sc, ba, bd, d_bh.min(5200) + 150, g.p1_atk_weight, &[(e_bh, 10)], 0, 0, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota5, 6, 10, MODE_AUTO, false) { fail!(24); }

    // Appraise Brave Lv1 at main14(2,1) -> unlock base3 at base2(6,6) -> RUSH base5(10,8) SHOP_B5F with ZERO extra 3F stats!
    if s.npc13_times == 0 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main14, 2, 1, ClearOpts { adjacent_goal: true, max_enemy_dmg: 2000, ..Default::default() });
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, false);
    }
    if clear_path_to(&mut s, wd, ce, sc, wd.f_main14, 2, 1, ClearOpts { adjacent_goal: true, max_enemy_dmg: 2000, ..Default::default() }) {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_main14, 2, 1, MODE_AUTO, false);
    }
    if s.proof_type != PROOF_BRAVE || s.proof_lv < 1 { fail!(25); }

    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base2, 6, 6, ClearOpts { adjacent_goal: true, max_enemy_dmg: 1500, ..Default::default() }) { fail!(26); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base2, 6, 6, MODE_AUTO, false) { fail!(26); }

    // Rush straight to SHOP_B5F on base5(10,8) with STRICTLY ZERO extra 3F stat buys (only FREE 3F +500 HP tanking!)
    let cur_a_z1 = s.atk;
    let cur_d_z1 = s.def;
    if !reach_with_stats(&mut s, ce, sc, wd.f_base5, 10, 8, true, false, false, false, cur_a_z1, cur_d_z1, g.p1_hp_min.max(1200), g.p1_atk_weight, &[(e_zk, 4), (e_bk, 4)], 0, 1, z1_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(27);
    }
    if goto_and_act(&mut s, wd, ce, sc, wd.f_base5, 10, 8, MODE_AUTO, false) && s.active_shop == SHOP_B5F as u8 {
        s.apply_shop_choice(SHOP_B5F as u8, -1);
    }
    if (s.shops_visited & (1u8 << SHOP_B5F)) == 0 { fail!(28); }
    } // end Stage 1

    if record_route {
        eprintln!("  [B5F-UNLOCK] HP={} LV={} A={}({}) D={}({}) $={} E={} t3={} tb={} K={}/{}/{}",
            s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.money, s.exp,
            s.shop_3f_times, s.shop_b5f_times, s.items[0], s.items[1], s.items[2]);
    }

    // =========================================================================
    // STAGE 2: BASE5..BASE14 (0-DMG B5F CASH WAVE -> SHOP_B7F, sword3, base8 Lvupfly, MOTA6, Brave Lv2 & Lv3!)
    // STRICTLY ZERO 3F STAT BUYS FROM HERE TO VICTORY!
    // =========================================================================
    let b5_basket = [(e_bk, 8), (e_gs, 6), (e_bg, 6), (e_yk, 6), (e_so, 4)];
    let b14_basket = [(e_so, 6), (e_rg, 8), (e_rk, 10), (e_wg, 6)];
    let mid_prot_base = mask_pw | ebit(e_dk) | ebit(e_sr);

    // IMMEDIATE POST-B5F 0-DMG CASH WAVE: raise DEF FIRST up to 430 (blueKnight/ghostSkeleton/blueGuard = 0 DMG!) & sweep Zone-1 0-dmg mobs!
    for _ in 0..4 {
        let rkh = rks_hold_safe(&s, wd, g, 2);
        // Push DEF >= 425 first so blueKnight (A~430) & ghostSkeleton take 0 DMG!
        let cur_w = if s.def < 425 { 25 } else { 42 };
        buy_stats_brave(&mut s, wd, ce, sc, g.b5_atk_cap, g.b5_def_cap.max(430), 450, cur_w, &b5_basket, 0, rkh, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        let k0 = sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 12, true, false, false, dp, None);
        let l0 = harvest_loot(&mut s, wd, ce, sc, true, true, false, 40, dp, &skip_sp);
        if k0 == 0 && l0 == 0 { break; }
    }
    let mid_prot = dyn_prot(&s, ce, mid_prot_base);

    // Grab base7(3,4) SHOP_B7F -> base7(4,8) +10 keydoors FIRST -> then base7(3,8) lava + (2,8) walldo -> base7(1,8) sword3 (+30 ATK, +30 ac)!
    if !reach_with_stats(&mut s, ce, sc, wd.f_base7, 3, 4, true, false, false, false, g.b5_atk_cap, g.b5_def_cap, 450, 36, &b5_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(30);
    }
    if goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 3, 4, MODE_AUTO, false) && s.active_shop == SHOP_B7F as u8 {
        s.apply_shop_choice(SHOP_B7F as u8, -1);
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_base7, 4, 8, true, false, false, false, g.b5_atk_cap, g.b5_def_cap, 450, 36, &b5_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(31);
    }
    let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base7, 4, 8, MODE_AUTO, false);
    if !reach_with_stats(&mut s, ce, sc, wd.f_base7, 1, 8, false, false, true, true, g.b5_atk_cap, g.b5_def_cap, 450, 36, &b5_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(31);
    }

    // Now that A>=480+ (with sword3!), sweep ALL 1-shot Zone-1 & base1..base7 mobs (incl. redPriest<=8 & whiteKing<=16!)
    for _ in 0..3 {
        let rkh = rks_hold_safe(&s, wd, g, 2);
        buy_stats_brave(&mut s, wd, ce, sc, g.b5_atk_cap.max(485), g.b5_def_cap.max(520), 500, 38, &b5_basket, 500, rkh, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        try_upgrade_brave(&mut s, wd, ce, sc, dp);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        let k0 = sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 18, true, false, false, dp, None);
        let l0 = harvest_loot(&mut s, wd, ce, sc, true, true, false, 40, dp, &skip_sp);
        if k0 == 0 && l0 == 0 { break; }
    }

    // Grab base8(3,5) Lvupfly (behind 1 FREE KeyDoor at base8(2,5) -> allow_kd = TRUE!) + enter MOTA6 via base9(3,1) & (5,1)!
    let mid_prot = dyn_prot(&s, ce, mid_prot_base);
    let _ = reach_with_stats(&mut s, ce, sc, wd.f_base8, 3, 5, false, false, false, true, g.b5_atk_cap.max(490), g.b5_def_cap.max(540), 500, 38, &b5_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    if reach_with_stats(&mut s, ce, sc, wd.f_base9, 5, 1, true, false, false, true, g.b5_atk_cap.max(490), g.b5_def_cap.max(540), 500, 38, &b5_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 1);
        let _ = ensure_keys(&mut s, wd, ce, sc, 1, 0);
        if s.get_block(wd.f_base9, 5, 1) == 330 || s.get_block(wd.f_base9, 5, 1) == 331 {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base9, 5, 1, MODE_KEYDOOR, false);
        }
        if goto_and_act(&mut s, wd, ce, sc, wd.f_base9, 5, 1, MODE_AUTO, false) && s.floor as usize == wd.f_mota6 {
            let o_m6 = ClearOpts { allow_yellow: false, allow_blue: false, allow_red: false, allow_keydoor: false, max_enemy_dmg: -1, ..Default::default() };
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 6, 1, o_m6);
            if g.open_mota6_def && s.items[IT_RED_KEY] >= 3 && s.get_block(wd.f_mota6, 4, 7) == 19 {
                if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, ClearOpts { allow_red: true, ..o_m6 }) {
                    for x in 1..=4 { for y in 10..=11 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, o_m6); } }
                }
            }
            if g.open_mota6_atk && s.items[IT_RED_KEY] >= 3 && s.get_block(wd.f_mota6, 8, 7) == 19 {
                if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, ClearOpts { allow_red: true, ..o_m6 }) {
                    for x in 8..=11 { for y in 10..=11 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, o_m6); } }
                }
            }
            if g.open_mota6_pots && s.items[IT_RED_KEY] >= 4 && s.get_block(wd.f_mota6, 10, 5) == 19 {
                if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 10, 5, ClearOpts { allow_red: true, ..o_m6 }) {
                    for x in 8..=11 { for y in 1..=2 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, o_m6); } }
                }
            }
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, false);
        }
    }

    // SINGLE-PASS clean crossing of base10 -> base14 (FIRST sweep 1-shot base1..base9 & raise D >= 655..760 so soldier/redGuard/redKnight = 0 DMG!)
    for _ in 0..3 {
        let rkh = rks_hold_safe(&s, wd, g, 2);
        buy_stats_brave(&mut s, wd, ce, sc, g.b14_atk_cap, g.b14_def_cap, 600, 32, &b14_basket, 500, rkh, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        try_upgrade_brave(&mut s, wd, ce, sc, dp);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        let k0 = sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 22, true, false, false, dp, None);
        let l0 = harvest_loot(&mut s, wd, ce, sc, true, true, false, 40, dp, &skip_sp);
        if k0 == 0 && l0 == 0 { break; }
    }
    let mid_prot = dyn_prot(&s, ce, mid_prot_base);

    // Cross base10(11,5) lava ONCE straight to base10(5,1) downFloor -> base11 (unlocks base11 fly point!)
    if !reach_with_stats(&mut s, ce, sc, wd.f_base11, 5, 1, false, false, true, false, g.b14_atk_cap, g.b14_def_cap, 600, 40, &b14_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(32);
    }
    // Clear base11..base14 (0 lava on base11, base12, base13 col 11, base14!) -> SHOP_DOOR base14(7,11) & base15!
    let _ = reach_with_stats(&mut s, ce, sc, wd.f_base13, 11, 5, false, false, false, false, g.b14_atk_cap, g.b14_def_cap, 600, 40, &b14_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    if !reach_with_stats(&mut s, ce, sc, wd.f_base14, 9, 11, false, false, false, false, g.b14_atk_cap, g.b14_def_cap, 600, 40, &b14_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(33);
    }
    // Visit SHOP_DOOR base14(7,11)
    if s.items[IT_RED_KEY] >= 1 && (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 && !g.skip_mota10 {
        if reach_with_stats(&mut s, ce, sc, wd.f_base14, 7, 11, true, true, false, false, g.b14_atk_cap, g.b14_def_cap, 600, 40, &b14_basket, 0, 1, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            if goto_and_act(&mut s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, false) && s.active_shop == SHOP_DOOR as u8 {
                s.apply_shop_choice(SHOP_DOOR as u8, 1);
            }
        }
    }

    // =========================================================================
    // STAGE 3: BASE15..BASE19 + AMULET + SWORD4 -> MOTA7 + BRAVE LV3 + KNIVES!
    // =========================================================================
    let b18_basket = [(e_rk, 8), (e_wg, 10), (e_rs, 10), (e_dr, 4)];

    // Enter base15 -> base16 -> base16(1,7) magic_amulet ($700) -> base17(11,11) sword4 -> MOTA7!
    // NOTE: harvest base11..base14 0-dmg mobs & loot FIRST so hero has RKs for shoes/shield4 and D>=760 for redKnight!
    if !reach_with_stats(&mut s, ce, sc, wd.f_base15, 9, 11, false, false, false, false, g.b14_atk_cap, g.b14_def_cap, 600, 38, &b14_basket, 0, 2, mid_prot, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(34);
    }
    // Harvest free non-lava RKs & loot across main1..base14 right now!
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
    let dp15 = dyn_prot(&s, ce, mid_prot_base);
    sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 0, true, true, false, dp15, None);
    harvest_loot(&mut s, wd, ce, sc, true, true, false, 60, dp15, &skip_sp);
    let rkh15 = rks_hold_safe(&s, wd, g, 2);
    buy_stats_brave(&mut s, wd, ce, sc, g.b14_atk_cap, g.b14_def_cap.max(760), 700, 38, &b14_basket, if g.buy_amulet { 700 } else { 0 }, rkh15, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);

    // Rush base16(1,7) magic_amulet ($700) BEFORE sweeping ANY greenKing/brownWizard/redWizard!
    if !reach_with_stats(&mut s, ce, sc, wd.f_base16, 3, 11, false, false, true, false, g.b14_atk_cap, g.b14_def_cap.max(760), 700, 38, &b14_basket, if g.buy_amulet { 700 } else { 0 }, 2, dp15, 3000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(35);
    }
    if g.buy_amulet && s.items[IT_AMULET] == 0 {
        if reach_with_stats(&mut s, ce, sc, wd.f_base16, 1, 7, true, false, true, false, g.b14_atk_cap, g.b14_def_cap.max(760), 700, 36, &b14_basket, 700, 2, dp15, 3000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            if s.money < 700 && ensure_shop_ready(&mut s, wd, ce, sc) {
                while s.money < 700 && s.items[IT_RED_KEY] >= 2 {
                    if !shop_action(&mut s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
                }
            }
            if s.money >= 700 && goto_and_act(&mut s, wd, ce, sc, wd.f_base16, 1, 7, MODE_AUTO, true) && s.active_dialog == 4 {
                s.apply_dialog_choice(wd, 0);
            }
        }
    }
    // NOTE: base15 top half (shoes & shield4) is ONLY reachable AFTER base17(11,5) -> base16(11,5) -> base16(1,5) -> base15(1,5)!
    let post_amu_prot = dyn_prot(&s, ce, mid_prot_base);

    // Grab base17(11,11) sword4 (+40 ATK, +40 ac, guarded by 2x walldo -> allow_kd=true!) -> MOTA7 (+4 AGI, $1,200 moneyPockets, gems)!
    // Prioritize DEF -> 780..895 FIRST (cap pre-sword4 ATK at 750!) so low-t3 Zone-1 runs NEVER spiral into A=827, D=789!
    let pre_s4_a = (g.b18_atk_cap - 40).min(750);
    if !reach_with_stats(&mut s, ce, sc, wd.f_base17, 11, 11, false, false, true, true, pre_s4_a, g.b18_def_cap, 700, 18, &b18_basket, 0, 2, post_amu_prot, 3500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(36);
    }
    if goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 11, 11, MODE_AUTO, true) && s.floor as usize == wd.f_mota7 {
        let o_m7 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, max_enemy_dmg: 2000, ..Default::default() };
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 11, 1, ClearOpts { adjacent_goal: true, ..o_m7 }) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota7, 11, 1, MODE_AUTO, false); // +3 AGI!
        }
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 8, 11, o_m7); // +1 AGI!
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 1, 1, o_m7);  // blueGem + 2x moneyPocket!
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 4, 11, o_m7); // redGem (+2 ATK = $110 > $80 BD!)
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 6, 2, o_m7);  // 2x moneyPocket (stopping before superPotion 6,1!)
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota7, 6, 11, MODE_AUTO, false);
    }

    // POST-SWORD4 0-DMG CASH WAVE: push DEF >= 895 FIRST (whiteGhost/redSwordsman/magicDragon = 0 DMG!) BEFORE buying ATK > 790!
    let pre_b20_a = if g.knife_strategy != 2 { g.pre_s5_atk_cap.min(g.b18_atk_cap.max(894)) } else { g.b18_atk_cap };
    let pend_d_now = (if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 { 35 } else { 0 })
        + (if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 50 } else { 0 });
    let pre_s5_d = (g.final_def_target - pend_d_now).max(895);
    for _ in 0..4 {
        let rkh = rks_hold_safe(&s, wd, g, 2);
        let s3_a = if s.def < 895 { pre_b20_a.min(790) } else { pre_b20_a };
        let s3_w = if s.def < 895 { 12 } else { 34 };
        buy_stats_brave(&mut s, wd, ce, sc, s3_a, pre_s5_d, 850, s3_w, &b18_basket, 0, rkh, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        try_upgrade_brave(&mut s, wd, ce, sc, dp);
        let dp = dyn_prot(&s, ce, mid_prot_base);
        let has_sh = s.items[IT_SHOES] > 0;
        // Include 1-shot magic mobs (<=22 dmg: greenKing/brownWizard/whiteKing/redPriest) for HUGE cash wave!
        let k0 = sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 22, true, false, has_sh, dp, None);
        let l0 = harvest_loot(&mut s, wd, ce, sc, true, true, has_sh, 50, dp, &skip_sp);
        if k0 == 0 && l0 == 0 { break; }
    }
    let post_s4_prot = dyn_prot(&s, ce, mid_prot_base);

    // Enter base18(6,9) & grab shoes (if buy_shoes) + shield4 (if buy_shield4) RIGHT HERE via base17(11,5)->base16(1,5)->base15(1,5)!
    let s3_a18 = if s.def < 895 { pre_b20_a.min(790) } else { pre_b20_a };
    let s3_w18 = if s.def < 895 { 12 } else { 36 };
    if !reach_with_stats(&mut s, ce, sc, wd.f_base18, 6, 9, false, false, true, false, s3_a18, pre_s5_d, 900, s3_w18, &b18_basket, 0, 2, post_s4_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(37);
    }
    // Harvest nearby free RKs if we need 3 RKs for shoes or shield4 (crucial for PhaseB2 prefix which starts with fewer Zone-1 RKs!)
    let want_rk_b15: i16 = (if g.buy_shoes && s.items[IT_SHOES] == 0 { 3 } else { 0 })
        + (if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 });
    if want_rk_b15 > 0 && s.items[IT_RED_KEY] < want_rk_b15.min(3) {
        let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
        harvest_loot(&mut s, wd, ce, sc, true, true, true, 200, post_s4_prot, &skip_sp);
    }
    if g.buy_shoes && s.items[IT_SHOES] == 0 && s.items[IT_RED_KEY] >= 3 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 3, 3, false, true, true, false, pre_b20_a, pre_s5_d, 1000, 36, &b18_basket, 0, 3, post_s4_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        if s.items[IT_SHOES] > 0 {
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base13, 1, 1, ClearOpts { allow_lava: true, max_enemy_dmg: 2000, ..Default::default() });
        }
    }
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 4 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 1);
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 11, 3, false, true, true, false, pre_b20_a, pre_s5_d, 1000, 36, &b18_basket, 0, 4, post_s4_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if !g.skip_mota10 && !s.flag_10f {
        if reach_with_stats(&mut s, ce, sc, wd.f_base17, 1, 11, true, false, true, false, pre_b20_a, pre_s5_d, 900, 36, &b18_basket, 0, 2, post_s4_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base17, 1, 11, MODE_AUTO, true);
        }
        if reach_with_stats(&mut s, ce, sc, wd.f_base18, 4, 8, true, false, true, false, pre_b20_a, pre_s5_d, 900, 36, &b18_basket, 0, 2, post_s4_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 4, 8, MODE_AUTO, true);
        }
    }

    // Keep redWizards protected until 0 DMG (after sword5 + amulet!) — only sweep 0-dmg mobs here!
    let late_prot_no_rw = dyn_prot(&s, ce, mid_prot_base);
    let has_sh18 = s.items[IT_SHOES] > 0;
    sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 0, true, false, has_sh18, late_prot_no_rw, None);
    harvest_loot(&mut s, wd, ce, sc, true, true, has_sh18, 50, late_prot_no_rw, &skip_sp);
    let rkh18 = rks_hold_safe(&s, wd, g, 2);
    buy_stats_brave(&mut s, wd, ce, sc, pre_b20_a, pre_s5_d, 1000, 36, &b18_basket, 0, rkh18, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
    try_upgrade_brave(&mut s, wd, ce, sc, late_prot_no_rw);
    let _ = mask_magic_all;

    // Open base10(6,10) redDoor -> kill magicDragon(6,9) -> grab FREE redKey base10(4,3) (+1 RK refund!) -> open base10(6,4) -> 5x knives in ONE visit (keep_rk>=1)!
    if !reach_with_stats(&mut s, ce, sc, wd.f_base10, 6, 9, true, true, true, false, pre_b20_a, pre_s5_d, 1000, 36, &[(e_dr, 10)], 0, 2, late_prot_no_rw, 5000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(38);
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base10, 6, 9, MODE_AUTO, true) { fail!(38); }
    // Grab base10(4,3) FREE RedKey directly while inside base10 center room (no shopping, no selling RK!)
    let o_b10 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, allow_lava: true, max_enemy_dmg: 2000, ..Default::default() };
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base10, 4, 3, o_b10);
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base10, 6, 3, ClearOpts { allow_red: true, ..o_b10 }) {
        if !reach_with_stats(&mut s, ce, sc, wd.f_base10, 6, 3, false, true, true, false, pre_b20_a, pre_s5_d, 1000, 36, &b18_basket, 0, 1, late_prot_no_rw, 3000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(39);
        }
    }
    harvest_loot(&mut s, wd, ce, sc, true, true, false, 150, late_prot_no_rw, &skip_sp);

    if record_route {
        eprintln!("  [KNIVES-5  ] HP={} LV={} A={}({}) D={}({}) AGI={} $={} E={} t3={} tb={} P={}:{} K={}/{}/{}/{}",
            s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp,
            s.shop_3f_times, s.shop_b5f_times, s.proof_type, s.proof_lv,
            s.items[0], s.items[1], s.items[2], s.items[3]);
    }

    // =========================================================================
    // STAGE 4: BASE19..BASE24 + 5x KNIVES -> I337 + MOTA9 (sword5) + MOTA10 (shield5)!
    // =========================================================================
    // Unlock base19 -> base20 -> base21 -> base22 -> base23 -> base24!
    // If knife_strategy != 2 and A >= 890, steelRocks are 0 DMG -> UNPROTECT steelRock so hero kills ALL 23 for FREE (+$3,036 +322E)!
    let sr_is_free = g.knife_strategy != 2 && s.enemy_damage(wd, ce, e_sr) == 0;
    let b20_prot = mask_pw | ebit(e_dk) | (if sr_is_free { 0 } else { ebit(e_sr) });
    let late_basket = [(e_rs, 6), (e_dk, 6), (e_e336, 4)];

    // Clear base18 4 corners (door_b18 == 4) for superPotion #1!
    for (cx, cy) in [(1, 1), (11, 1), (1, 11), (11, 11)] {
        if !reach_with_stats(&mut s, ce, sc, wd.f_base18, cx, cy, false, false, true, false, pre_b20_a, pre_s5_d, 1000, 35, &late_basket, 0, 2, b20_prot, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(40);
        }
    }
    if s.door_b18 != 4 { fail!(41); }

    // Cross base19 -> base20 -> base21 -> base22 -> base23 -> base24(1,11) N354 (+3 AGI!)
    let knife_cell = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, f: usize, x: usize, y: usize, prot: u64| -> bool {
        if s.get_block(f, x, y) == 0 { return true; }
        if s.items[IT_KNIFE] <= 0 { return false; }
        let o = ClearOpts { protected_mask: prot, hard_protect: true, allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, allow_lava: true, max_enemy_dmg: 4000, adjacent_goal: true, ..Default::default() };
        if !clear_path_to(s, wd, ce, sc, f, x, y, o) { return false; }
        if s.get_block(f, x, y) == 0 { return true; }
        if !goto_and_act(s, wd, ce, sc, f, x, y, MODE_KNIFE, true) { return false; }
        goto_and_act(s, wd, ce, sc, f, x, y, MODE_AUTO, true)
    };

    // Re-check steelRock 0-dmg after clearing base18 (once A>=890, steelRocks are 0 DMG!)
    let sr_is_free = g.knife_strategy != 2 && s.enemy_damage(wd, ce, e_sr) == 0;
    let b20_prot = dyn_prot(&s, ce, mask_pw | ebit(e_dk) | (if sr_is_free { 0 } else { ebit(e_sr) }));

    if !reach_with_stats(&mut s, ce, sc, wd.f_base20, 8, 1, false, false, true, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 2, b20_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(42);
    }
    // Guarantee A >= 890 RIGHT BEFORE base20(4,8..10) when knife_strategy != 2 so ALL 23 steelRocks take 0 DMG and ALL 5 knives are saved!
    if g.knife_strategy != 2 && s.enemy_damage(wd, ce, e_sr) != 0 {
        for _ in 0..3 {
            let rkh20 = rks_hold_safe(&s, wd, g, 2);
            let cur_d = s.def;
            buy_stats_brave(&mut s, wd, ce, sc, g.pre_s5_atk_cap.max(896), cur_d, 1000, 95, &[(e_sr, 20)], 0, rkh20, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
            if s.enemy_damage(wd, ce, e_sr) == 0 { break; }
            let dp20 = magic_prot(&s, ce, mask_pw | ebit(e_dk) | ebit(e_sr));
            let has_sh20 = s.items[IT_SHOES] > 0;
            let k0 = sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 0, true, true, has_sh20, dp20, None);
            let l0 = harvest_loot(&mut s, wd, ce, sc, true, true, has_sh20, 80, dp20, &skip_sp);
            if k0 == 0 && l0 == 0 { break; }
        }
    }
    let rkh20 = rks_hold_safe(&s, wd, g, 2);
    buy_stats_brave(&mut s, wd, ce, sc, g.pre_s5_atk_cap, pre_s5_d, 1000, 55, &[(e_sr, 10), (e_rs, 4)], 0, rkh20, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
    let sr_is_free = g.knife_strategy != 2 && s.enemy_damage(wd, ce, e_sr) == 0;
    let b20_prot = dyn_prot(&s, ce, mask_pw | ebit(e_dk) | (if sr_is_free { 0 } else { ebit(e_sr) }));
    // Grab base20(2,3) steelRock + gems (if sr_is_free); DEFER base20(10,9) greenKey until D>=971 (so base20(8,9) poisonBat takes 0 DMG!!)!
    if sr_is_free {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base20, 2, 2, ClearOpts { allow_yellow: true, allow_blue: true, max_enemy_dmg: 200, ..Default::default() });
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base20, 2, 4, ClearOpts { allow_yellow: true, allow_blue: true, max_enemy_dmg: 200, ..Default::default() });
    }

    // Descend base20(4,8..10) -> base21 -> base22 -> base23 -> base24!
    if g.knife_strategy == 2 || !sr_is_free {
        if !knife_cell(&mut s, ce, sc, wd.f_base20, 4, 8, b20_prot) { fail!(43); }
        if !knife_cell(&mut s, ce, sc, wd.f_base20, 4, 9, b20_prot) { fail!(43); }
        if !knife_cell(&mut s, ce, sc, wd.f_base20, 4, 10, b20_prot) { fail!(43); }
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_base21, 6, 7, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 2, b20_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        if g.knife_strategy == 2 || !sr_is_free {
            let _ = knife_cell(&mut s, ce, sc, wd.f_base21, 11, 7, b20_prot);
        }
        if !reach_with_stats(&mut s, ce, sc, wd.f_base21, 6, 7, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 2, b20_prot, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
            fail!(44);
        }
    }
    if g.knife_strategy == 2 || !sr_is_free {
        let _ = knife_cell(&mut s, ce, sc, wd.f_base22, 10, 7, b20_prot);
        let _ = knife_cell(&mut s, ce, sc, wd.f_base22, 11, 9, b20_prot);
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_base22, 11, 11, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 2, b20_prot, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(45);
    }
    // Before stepping onto base23 row 7 (poisonBat A=971 + poisonSkeleton A=1341), sweep ALL 0-dmg steelRocks & clean
    // loot on base18..base22 and push DEF >= 972 (so ALL poisonBats take 0 DMG — saves +4,600+ HP!) + HP >= 2600!
    let dp22 = dyn_prot(&s, ce, b20_prot);
    let has_sh22 = s.items[IT_SHOES] > 0;
    sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 22, true, true, has_sh22, dp22, None);
    harvest_loot(&mut s, wd, ce, sc, true, true, has_sh22, 80, dp22, &skip_sp);
    let b23_basket = [(e_pb, 14), (e_ps, 8), (e_rs, 6)];
    let rkh22 = rks_hold_safe(&s, wd, g, 2);
    buy_stats_brave(&mut s, wd, ce, sc, g.pre_s5_atk_cap, pre_s5_d.max(975), 2600, 20, &b23_basket, 0, rkh22, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, g.max_b7f_lv_post35, g.atk_reserve_extra);
    // Grab shield4 right here if we didn't grab it yet and have >=3 RKs (pushes D way past 971 for 0-dmg poisonBat!)
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 {
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 11, 3, false, true, true, false, g.pre_s5_atk_cap, pre_s5_d.max(975), 2600, 20, &b23_basket, 0, 3, dp22, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    // On base23: row 7 ((10,7) PB -> (8,7) PB -> (6,7) PS -> (3,7) RS -> (3,6) BD -> (3,5) greenKey) naturally activates
    // Poison-Immunity on (10,7) so (6,7) PS gives ZERO Weak!
    // For knife_strategy 0/1: knife base23(6,7) PS. For knife_strategy 3/4 (MOTA1 redSlime burn): FIGHT base23(6,7) PS for +$145+15E (+2,468 HP!)
    let b23_prot = dyn_prot(&s, ce, ebit(e_dk) | ebit(e_pz));
    if g.knife_strategy < 2 && s.items[IT_KNIFE] > 0 && s.get_block(wd.f_base23, 6, 7) == 234 {
        let _ = knife_cell(&mut s, ce, sc, wd.f_base23, 6, 7, b23_prot);
    }
    if !reach_with_stats(&mut s, ce, sc, wd.f_base23, 3, 5, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 2600, 25, &b23_basket, 0, 2, b23_prot, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        fail!(46);
    }
    // Step straight up base23(1,7..1) -> base24(1,1) -> grab base24(1,11) N354 (+3 AGI!) BEFORE curing poison (0 extra flights!)
    if !reach_with_stats(&mut s, ce, sc, wd.f_base24, 1, 11, true, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1400, 35, &late_basket, 0, 2, b23_prot, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) {
        // Fallback: cure poison first then reach base24(1,11)
        if s.poison { let _ = cure_poison_nearest(&mut s, wd, ce, sc); }
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base24, 1, 11, true, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1400, 35, &late_basket, 0, 2, b23_prot, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if s.floor as usize == wd.f_base24 {
        let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_base24, 1, 11, MODE_AUTO, false);
    }
    if s.poison { let _ = cure_poison_nearest(&mut s, wd, ce, sc); }
    if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
    // Knife base23(3,2) darkKnight -> grab base23(3,3) greenGem (+1 AGI -> 15 MAX AGI BEFORE E336!) unless knife_strategy == 4 (all 5 on MOTA1 slimes!)
    if g.knife_strategy != 2 && g.knife_strategy != 4 && s.items[IT_KNIFE] > 0 && s.get_block(wd.f_base23, 3, 2) == 228 {
        let _ = knife_cell(&mut s, ce, sc, wd.f_base23, 3, 2, b23_prot);
    }
    if g.knife_strategy != 4 {
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base23, 3, 3, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1200, 35, &late_basket, 0, 2, mask_pw, 6000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    // Grab ALL 4 greenKeys (main11(1,7) via mandatory RD (3,4), main19(2,11), base20(10,9), base23(3,5)) for MOTA9!
    if s.items[IT_GREEN_KEY] < 4 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 2, 2);
        if s.get_block(wd.f_main11, 1, 7) == 24 {
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_main11, 1, 7, false, true, false, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 4, mask_pw, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
            if s.get_block(wd.f_main11, 1, 4) == 320 {
                let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_main11, 1, 4, ClearOpts { allow_yellow: true, allow_blue: true, max_enemy_dmg: 200, ..Default::default() });
            }
        }
        if s.get_block(wd.f_main19, 2, 11) == 24 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_main19, 2, 11, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1000, 35, &late_basket, 0, 4, mask_pw, 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        }
        if s.get_block(wd.f_base20, 10, 9) == 24 {
            let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
            let _ = reach_with_stats(&mut s, ce, sc, wd.f_base20, 10, 9, false, false, false, false, g.pre_s5_atk_cap, pre_s5_d, 1400, 35, &b23_basket, 0, 4, ebit(e_dk) | ebit(e_pz) | ebit(e_ps), 2500, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
            if s.poison { let _ = cure_poison_nearest(&mut s, wd, ce, sc); }
        }
    }

    // Also harvest base20's 6 FREE RedKeys ($3,000!) early if we need RKs for shield4 / MOTA9 / MOTA10!
    let need_rks_now: i16 = (if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 { 3 } else { 0 })
        + 2
        + (if !g.skip_mota10 { 2 } else { 0 })
        + (if s.get_block(wd.f_main11, 1, 7) == 24 { 1 } else { 0 })
        + (if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 { 1 } else { 0 })
        + (if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 { 1 } else { 0 });

    // Helper: Poison-Immunity Sweep of poisonSkeletons + poisonZombies + poisonBats on a set of floors!
    let poison_chain_sweep = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, floors: &[usize], max_ps_dmg: i32| {
        // Trigger poison via a cheap poisonBat / poisonZombie if available (so poisonSkeletons can't inflict WEAK!)
        let mut has_ps = false;
        for &ff in floors {
            for y in 0..13 { for x in 0..13 {
                let b = s.get_block(ff, x, y) as usize;
                if b != 0 && wd.block_cls[b] == CLS_ENEMY && wd.block_enemy[b] as usize == e_ps { has_ps = true; }
            }}
        }
        if !has_ps { return; }
        // First find nearest cheap poison enemy (poisonBat/poisonZombie) to activate Poison-Immunity!
        if !s.poison && !s.weak {
            let mut best_p: Option<(i32, usize, usize, usize)> = None;
            for f in 0..NUM_FLOORS {
                if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
                for y in 0..13 { for x in 0..13 {
                    let b = s.get_block(f, x, y) as usize;
                    if b == 0 || wd.block_cls[b] != CLS_ENEMY { continue; }
                    let eid = wd.block_enemy[b] as usize;
                    if (wd.enemies[eid].sp_mask & (1u64 << 12)) != 0 && !wd.enemies[eid].not_bomb {
                        let d = s.enemy_damage(wd, ce, eid);
                        if d != UNBREAKABLE && d <= 400 && (d as i64) < s.hp - 600 {
                            let bonus = if floors.contains(&f) { 0 } else { 80 };
                            if best_p.map_or(true, |bp| d + bonus < bp.0) {
                                best_p = Some((d + bonus, f, x, y));
                            }
                        }
                    }
                }}
            }
            if let Some((_, pf, px, py)) = best_p {
                let o = ClearOpts { allow_yellow: true, allow_blue: true, allow_lava: s.items[IT_SHOES] > 0, max_enemy_dmg: 400, adjacent_goal: true, ..Default::default() };
                if clear_path_to(s, wd, ce, sc, pf, px, py, o) {
                    let _ = goto_and_act(s, wd, ce, sc, pf, px, py, MODE_AUTO, s.items[IT_SHOES] > 0);
                }
            }
        }
        // Now sweep ALL target poisonSkeletons + cheap poisonBats/poisonZombies floor-by-floor!
        for &ff in floors {
            if ((s.visited >> ff) & 1) == 0 { continue; }
            for _ in 0..24 {
                let mut tbits = [0u64; 151];
                let mut any = false;
                for y in 0..13 { for x in 0..13 {
                    let b = s.get_block(ff, x, y) as usize;
                    if b == 0 || wd.block_cls[b] != CLS_ENEMY { continue; }
                    let eid = wd.block_enemy[b] as usize;
                    if wd.enemies[eid].not_bomb { continue; }
                    let is_pw = (wd.enemies[eid].sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0;
                    if !is_pw { continue; }
                    let d = s.enemy_damage(wd, ce, eid);
                    if d == UNBREAKABLE || d > max_ps_dmg || (d as i64) >= s.hp - 350 { continue; }
                    // On base20, always clear the 6 PS guarding 6 RedKeys; elsewhere check ROI!
                    let is_b20_rk = ff == wd.f_base20 && (x == 3 || x == 5) && y >= 8 && y <= 10;
                    let e = wd.enemies[eid];
                    let max_roi = ((e.money + e.exp * 5) * g.late_roi_hp_per_g) / 10;
                    if is_b20_rk || d <= max_roi || d == 0 {
                        let c = pack_cell(ff, x, y);
                        tbits[c >> 6] |= 1u64 << (c & 63);
                        any = true;
                    }
                }}
                if !any { break; }
                let o = ClearOpts { allow_yellow: true, allow_blue: true, allow_lava: s.items[IT_SHOES] > 0, max_enemy_dmg: max_ps_dmg, adjacent_goal: true, ..Default::default() };
                let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, true, o) else { break; };
                let (hf, hx, hy) = unpack_cell(hit);
                if clear_path_to(s, wd, ce, sc, hf, hx, hy, o) && goto_and_act(s, wd, ce, sc, hf, hx, hy, MODE_AUTO, s.items[IT_SHOES] > 0) {
                    // Pick up adjacent RedKeys on base20 immediately while standing right there!
                    if hf == wd.f_base20 && hy >= 8 && hy <= 10 {
                        if hx == 3 && s.get_block(hf, 2, hy) == 23 { let _ = goto_and_act(s, wd, ce, sc, hf, 2, hy, MODE_AUTO, false); }
                        if hx == 5 && s.get_block(hf, 6, hy) == 23 { let _ = goto_and_act(s, wd, ce, sc, hf, 6, hy, MODE_AUTO, false); }
                    }
                } else {
                    break;
                }
            }
        }
        if s.poison { let _ = cure_poison_nearest(s, wd, ce, sc); }
        if s.weak { let _ = cure_weak_nearest(s, wd, ce, sc); }
    };

    if !g.defer_ps_late || s.items[IT_RED_KEY] < need_rks_now {
        poison_chain_sweep(&mut s, ce, sc, &[wd.f_base20], 950);
    }
    // PRE-MOTA9 0-DMG POISONBAT / POISONZOMBIE EXP+CASH HARVEST!!
    // Sweeping ALL <=20 dmg poisonBats (+$1,800, +192E) & poisonZombies (+$1,216, +128E) BEFORE E336 feeds
    // +320 EXP directly into B7F +3 LV BEFORE E336, replacing 3-5 B5F ATK buys (+$1,200 = +12,000 HP!)!
    poison_chain_sweep(&mut s, ce, sc, &[wd.f_base20, wd.f_base21, wd.f_base22, wd.f_base23], 20);
    // PRE-MOTA9 FULL NON-POISON EXP & CASH HARVEST (INCLUDING SINGLE-PASS LAVA FLOORS EVEN WHEN !shoes!)
    // Bringing ALL ~1,000+ Stage-5 EXP BEFORE E336 lets B7F +3 LV (71.7 HP/EXP!) & B7F +5 DEF (56.1 HP/EXP!)
    // replace 10-15 B5F buys BEFORE E336 & BEFORE Vamp — ZERO extra lava, MASSIVE +$3,500+ savings!
    let _ = ensure_keys(&mut s, wd, ce, sc, 1, 1);
    let dp_m9 = dyn_prot(&s, ce, mask_pw | ebit(e_dk));
    for _ in 0..10 {
        if sweep_enemies_roi(&mut s, wd, ce, sc, g.late_roi_hp_per_g, 180, true, true, false, dp_m9, None) == 0 { break; }
    }
    harvest_loot(&mut s, wd, ce, sc, true, true, false, 120, dp_m9, &skip_sp);
    // Single-pass floor-by-floor sweep AND loot harvest of lava floors RIGHT HERE (ONE visit per floor = minimum lava!)
    for &lf in &[wd.f_base10, wd.f_base15, wd.f_base16, wd.f_base17, wd.f_base18, wd.f_base19] {
        if ((s.visited >> lf) & 1) == 0 { continue; }
        for _ in 0..8 {
            if sweep_enemies_roi(&mut s, wd, ce, sc, g.late_roi_hp_per_g, 220, true, true, true, dp_m9, Some(lf)) == 0 { break; }
        }
        harvest_loot_ex(&mut s, wd, ce, sc, true, true, true, 160, dp_m9, &skip_sp, Some(lf));
    }
    try_upgrade_brave(&mut s, wd, ce, sc, dp_m9);

    // Spend Brave's 3 COMPLETELY FREE surplus KeyDoors (skip_mota10 -> kd=4, keeping >=1 for base25!) on +2 DEF blueGem corners!
    // (+6 DEF = 1 FULL B5F DEF buy saved = +$346 - $60 YKs = +2,800 FINAL HP COMPLETELY FREE!!)
    if g.skip_mota10 && s.items[IT_KEYDOOR] >= 2 {
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 0);
        let o_kd = ClearOpts { protected_mask: dp_m9, hard_protect: true, allow_yellow: true, allow_blue: true, allow_keydoor: true, max_enemy_dmg: 200, ..Default::default() };
        for &(gf, gx, gy) in &[(wd.f_base14, 4, 1), (wd.f_base20, 1, 1), (wd.f_base20, 11, 1), (wd.f_base20, 11, 11)] {
            if s.items[IT_KEYDOOR] < 2 { break; }
            if s.get_block(gf, gx, gy) == 28 {
                let _ = clear_path_to(&mut s, wd, ce, sc, gf, gx, gy, o_kd);
            }
        }
    }

    // Grab shield4 & MOTA6 ATK/DEF now if not yet grabbed! (STRICTLY preserve rk_res_m910 for MOTA9 + MOTA10!)
    let rk_res_m910: i16 = 2 + if !g.skip_mota10 { 2 } else { 0 };
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 + rk_res_m910 {
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 11, 3, false, true, true, false, g.pre_s5_atk_cap, pre_s5_d, 1500, 35, &late_basket, 0, 3 + rk_res_m910, dp_m9, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if g.open_mota6_def && s.get_block(wd.f_mota6, 4, 7) == 19 && s.items[IT_RED_KEY] >= 1 + rk_res_m910 {
        let o_m6 = ClearOpts { allow_red: true, max_enemy_dmg: -1, ..Default::default() };
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 4, 7, o_m6) {
            for x in 1..=4 { for y in 10..=11 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, ClearOpts { allow_red: false, ..o_m6 }); } }
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, false);
        }
    }
    if g.open_mota6_atk && s.get_block(wd.f_mota6, 8, 7) == 19 && s.items[IT_RED_KEY] >= 1 + rk_res_m910 {
        let o_m6 = ClearOpts { allow_red: true, max_enemy_dmg: -1, ..Default::default() };
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 8, 7, o_m6) {
            for x in 8..=11 { for y in 10..=11 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, ClearOpts { allow_red: false, ..o_m6 }); } }
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, false);
        }
    }

    // Prepare stats for MOTA9 (E336 -> sword5) & MOTA10 (blackMagician -> shield5)
    let do_mota9 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, lv7_u: &mut u8, def7_u: &mut u8, b7f_u: &mut u8| -> bool {
        if s.atk_critical >= 150 { return true; }
        if s.items[IT_RED_KEY] < 2 || s.items[IT_GREEN_KEY] < 4 { return false; }
        if s.poison { let _ = cure_poison_nearest(s, wd, ce, sc); }
        let pd = if !g.skip_mota10 && s.get_block(wd.f_mota10, 6, 1) == 44 { 50 } else { 0 };
        // Raise DEF up to e336_def_target BEFORE E336 (never wasting DEF beyond final_def_target+50; cuts E336 dmg by -2,400 raw!)
        let td = g.e336_def_target.max((g.final_def_target - pd).max(880));
        let rk_keep: i16 = if g.skip_mota10 || s.get_block(wd.f_mota10, 6, 1) == 0 { 2 } else { 4 };
        // Spend spare EXP into B7F +3 LV (up to A=993!) then B7F +5 DEF (up to td!) BEFORE spending a single gold coin on E336!
        let pre_s5_a_lim = g.pre_s5_atk_cap.min(993);
        if ensure_shop_ready(s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
            while *b7f_u < g.max_b7f_lv_post35 && s.lv >= 35 && s.exp >= 190 && s.atk + 10 <= pre_s5_a_lim {
                if !shop_action(s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
                *b7f_u += 1;
            }
            while s.lv >= 35 && s.exp >= 50 && s.def + 5 <= td {
                if !shop_action(s, wd, ce, sc, SHOP_B7F, &[2]) { break; }
            }
        }
        // Compute E336 damage FIRST so we ALWAYS reserve enough HP before spending last coins on B5F stats!
        let d_e0 = s.enemy_damage(wd, ce, e_e336);
        let hp_need0 = if d_e0 == UNBREAKABLE { 4500 } else { (d_e0 + 500).min(8000) };
        buy_stats_brave(s, wd, ce, sc, pre_s5_a_lim, td, hp_need0, 42, &[(e_e336, 10)], 0, rk_keep, g.p1_max_lv7, g.p1_max_def7, lv7_u, def7_u, b7f_u, g.max_b7f_lv_post35, g.atk_reserve_extra);
        let d_e = s.enemy_damage(wd, ce, e_e336);
        if d_e == UNBREAKABLE { return false; }
        if (d_e as i64) >= s.hp - 120 {
            buy_stats_brave(s, wd, ce, sc, g.pre_s5_atk_cap, td, d_e + 450, 40, &[(e_e336, 10)], 0, rk_keep, g.p1_max_lv7, g.p1_max_def7, lv7_u, def7_u, b7f_u, g.max_b7f_lv_post35, g.atk_reserve_extra);
        }
        // Still short on HP? Buy 3F HP directly (and sell 1 surplus RK if > rk_keep)!
        if !s.can_battle(wd, ce, e_e336) && ensure_shop_ready(s, wd, ce, sc) {
            while !s.can_battle(wd, ce, e_e336) {
                let c3 = 20 + s.shop_3f_times;
                if s.money < c3 && s.items[IT_RED_KEY] > rk_keep {
                    if !shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
                }
                if s.money >= c3 {
                    if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
                } else { break; }
            }
        }
        if !s.can_battle(wd, ce, e_e336) { return false; }
        if !clear_path_to(s, wd, ce, sc, wd.f_base22, 11, 1, ClearOpts { allow_green: true, allow_yellow: true, allow_blue: true, max_enemy_dmg: 6000, ..Default::default() }) {
            return false;
        }
        if !goto_and_act(s, wd, ce, sc, wd.f_base22, 11, 1, MODE_AUTO, false) || s.floor as usize != wd.f_mota9 { return false; }
        if !goto_and_act(s, wd, ce, sc, wd.f_mota9, 6, 6, MODE_AUTO, false) { return false; }
        let _ = clear_path_to(s, wd, ce, sc, wd.f_mota9, 6, 1, ClearOpts { allow_red: true, max_enemy_dmg: 25000, ..Default::default() });
        let _ = goto_and_act(s, wd, ce, sc, wd.f_mota9, 6, 11, MODE_AUTO, false);
        if s.poison { let _ = cure_poison_nearest(s, wd, ce, sc); }
        s.atk_critical >= 150
    };

    let do_mota10 = |s: &mut GameState, ce: &mut CombatEngine, sc: &mut SearchScratch, lv7_u: &mut u8, def7_u: &mut u8, b7f_u: &mut u8| -> bool {
        if g.skip_mota10 || s.get_block(wd.f_mota10, 6, 1) == 0 { return true; }
        if !s.flag_10f { return false; }
        if s.poison { let _ = cure_poison_nearest(s, wd, ce, sc); }
        if s.items[IT_RED_KEY] < 2 {
            let _ = ensure_keys(s, wd, ce, sc, 2, 2);
            harvest_loot(s, wd, ce, sc, true, true, false, 200, mask_pw | ebit(e_dk), &skip_sp);
        }
        if s.items[IT_RED_KEY] < 2 { return false; }
        // Make sure SHOP_DOOR is visited!
        if (s.shops_visited & (1u8 << SHOP_DOOR)) == 0 && s.items[IT_KEYDOOR] < 7 && s.items[IT_RED_KEY] >= 3 {
            if clear_path_to(s, wd, ce, sc, wd.f_base14, 7, 11, ClearOpts { allow_red: true, adjacent_goal: true, max_enemy_dmg: 2000, ..Default::default() }) {
                if goto_and_act(s, wd, ce, sc, wd.f_base14, 7, 11, MODE_AUTO, false) && s.active_shop == SHOP_DOOR as u8 {
                    s.apply_shop_choice(SHOP_DOOR as u8, 1);
                }
            }
        }
        let need_g = ((7 - s.items[IT_KEYDOOR]).max(0) as i32) * 150 + ((8 - s.items[IT_YELLOW_KEY]).max(0) as i32) * 20;
        let rk_keep: i16 = if s.atk_critical >= 150 { 2 } else { 4 };
        if s.money < need_g && ensure_shop_ready(s, wd, ce, sc) {
            while s.money < need_g && s.items[IT_RED_KEY] > rk_keep {
                if !shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
            }
        }
        if s.money < need_g { return false; }
        let _ = ensure_keydoor(s, wd, ce, sc, 7);
        let _ = ensure_keys(s, wd, ce, sc, 8, 0);
        if s.items[IT_KEYDOOR] < 7 || s.items[IT_YELLOW_KEY] < 8 { return false; }
        let d_bm = s.enemy_damage(wd, ce, e_bmag);
        if d_bm == UNBREAKABLE { return false; }
        if (d_bm as i64) >= s.hp - 150 {
            buy_stats_brave(s, wd, ce, sc, if s.atk_critical >= 150 { 1030 } else { g.pre_s5_atk_cap }, (g.final_def_target - 50).max(880), d_bm + 350, 50, &[(e_bmag, 10)], 0, rk_keep, g.p1_max_lv7, g.p1_max_def7, lv7_u, def7_u, b7f_u, g.max_b7f_lv_post35, g.atk_reserve_extra);
        }
        if !s.can_battle(wd, ce, e_bmag) && ensure_shop_ready(s, wd, ce, sc) {
            while !s.can_battle(wd, ce, e_bmag) {
                let c3 = 20 + s.shop_3f_times;
                if s.money < c3 && s.items[IT_RED_KEY] > rk_keep {
                    if !shop_action(s, wd, ce, sc, SHOP_ACQ, &[2]) { break; }
                }
                if s.money >= c3 {
                    if !shop_action(s, wd, ce, sc, SHOP_3F, &[0]) { break; }
                } else { break; }
            }
        }
        if !s.can_battle(wd, ce, e_bmag) { return false; }
        if !clear_path_to(s, wd, ce, sc, wd.f_main10, 1, 1, ClearOpts { allow_keydoor: true, allow_yellow: true, max_enemy_dmg: 2000, ..Default::default() }) {
            return false;
        }
        if !goto_and_act(s, wd, ce, sc, wd.f_main10, 1, 1, MODE_AUTO, false) || s.floor as usize != wd.f_mota10 { return false; }
        let _ = clear_path_to(s, wd, ce, sc, wd.f_mota10, 6, 1, ClearOpts { allow_red: true, max_enemy_dmg: 25000, ..Default::default() });
        let _ = goto_and_act(s, wd, ce, sc, wd.f_mota10, 6, 11, MODE_AUTO, false);
        let _ = ensure_shop_ready(s, wd, ce, sc);
        s.get_block(wd.f_mota10, 6, 1) == 0
    };

    if record_route {
        eprintln!("  [PRE-MOTA9 ] HP={} LV={} A={}({}) D={}({}) AGI={} $={} E={} t3={} tb={} P={}:{} K={}/{}/{}/{} kd={} kn={} f10={}",
            s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp,
            s.shop_3f_times, s.shop_b5f_times, s.proof_type, s.proof_lv,
            s.items[0], s.items[1], s.items[2], s.items[3], s.items[IT_KEYDOOR], s.items[IT_KNIFE], s.flag_10f as u8);
    }

    // Also retry shoes if buy_shoes=true and we didn't have 3 RKs back on base15!
    if g.buy_shoes && s.items[IT_SHOES] == 0 && s.items[IT_RED_KEY] >= 3 + rk_res_m910 {
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 3, 3, false, true, true, false, g.pre_s5_atk_cap, pre_s5_d, 1500, 35, &late_basket, 0, 3 + rk_res_m910, dp_m9, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
        if s.items[IT_SHOES] > 0 {
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base13, 1, 1, ClearOpts { allow_lava: true, max_enemy_dmg: 2000, ..Default::default() });
        }
    }
    if g.mota10_after_mota9 {
        if !do_mota9(&mut s, ce, sc, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) { fail!(50); }
        if !g.skip_mota10 {
            // Quick 0-dmg refresh after MOTA9 so do_mota10 ALWAYS has cash/RKs for 7 KD + 8 YK + blackMagician!
            let dp_m10 = mask_pw | ebit(e_dk);
            let has_shm10 = s.items[IT_SHOES] > 0;
            sweep_enemies_roi(&mut s, wd, ce, sc, 1000, 45, true, true, has_shm10, dp_m10, None);
            harvest_loot(&mut s, wd, ce, sc, true, true, has_shm10, 120, dp_m10, &skip_sp);
            if !do_mota10(&mut s, ce, sc, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) { fail!(51); }
        }
    } else {
        if !g.skip_mota10 {
            if !do_mota10(&mut s, ce, sc, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) { fail!(51); }
        }
        if !do_mota9(&mut s, ce, sc, &mut lv7_used, &mut def7_used, &mut b7f_post35_used) { fail!(50); }
    }

    // Grab shield4 & MOTA6 pots after MOTA9+MOTA10 if deferred due to RedKey reserve!
    if g.buy_shield4 && s.get_block(wd.f_base15, 11, 3) == 42 && s.items[IT_RED_KEY] >= 3 {
        let _ = reach_with_stats(&mut s, ce, sc, wd.f_base15, 11, 3, false, true, true, false, 1032, g.final_def_target, 1600, 15, &late_basket, 0, 3, mask_pw, 4000, &mut lv7_used, &mut def7_used, &mut b7f_post35_used);
    }
    if g.open_mota6_pots && s.get_block(wd.f_mota6, 10, 5) == 19 && s.items[IT_RED_KEY] >= 1 {
        let o_m6 = ClearOpts { allow_red: true, max_enemy_dmg: -1, ..Default::default() };
        if clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, 10, 5, o_m6) {
            for x in 8..=11 { for y in 1..=2 { let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_mota6, x, y, ClearOpts { allow_red: false, ..o_m6 }); } }
            let _ = goto_and_act(&mut s, wd, ce, sc, wd.f_mota6, 6, 11, MODE_AUTO, false);
        }
    }

    // =========================================================================
    // STAGE 5: EXACT 3-STEP EXP-FIRST ORDER + PERFECT MANDATORY 5-KNIFE TARGETING!
    //   Step 5A: Sweep ALL 0-dmg/cheap non-poison mobs & loot FIRST (harvests ~1,000+ EXP & $4,000!)
    //   Step 5B: Spend ALL EXP into B7F +5 DEF (55 HP/EXP, $0 gold!) -> raises D >= 1,085+ (poisonZombie = 0 DMG!!)
    //   Step 5C: Knife MANDATORY base24(2,6) DK + (5,6),(6,6) PS + top PS (NEVER optional base23 DKs!),
    //            cross base24 row 6 (PZ=0 DMG!) & sweep poisonSkeletons at MAX DEF!
    // =========================================================================
    // Step 5A: Only sweep any non-lava leftover mobs unlocked after MOTA9+MOTA10 (avoid re-entering lava floors when !shoes!)
    let s5_prot_early = mask_pw | ebit(e_dk);
    let has_sh5 = s.items[IT_SHOES] > 0;
    for _ in 0..8 {
        if sweep_enemies_roi(&mut s, wd, ce, sc, g.late_roi_hp_per_g, 200, true, true, has_sh5, s5_prot_early, None) == 0 { break; }
    }
    harvest_loot(&mut s, wd, ce, sc, true, true, has_sh5, 150, s5_prot_early, &skip_sp);

    // Step 5B: Convert ALL harvested EXP straight into B7F +5 DEF (or B7F +3 LV when profitable!) BEFORE Stage 5 DKs + PS + redKing!
    // Raising D >= 1,132 BEFORE Stage 5 drops darkKnight -> 0 DMG (+3,264 HP!), poisonZombie -> 0 DMG, PS 138->108 (+2,000 HP)!
    let pre_b24_d = if g.buy_d1085_pre_pz { g.final_def_target.max(1132) } else { g.final_def_target };
    if ensure_shop_ready(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        while s.exp >= 50 && s.def + 5 <= pre_b24_d.max(1132) {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[2]) { break; }
        }
    }
    buy_stats_brave(&mut s, wd, ce, sc, 1032, pre_b24_d, 1800, 5, &[(e_pz, 8), (e_ps, 8), (e_rk_boss, 6)], 0, 0, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, 0, g.atk_reserve_extra);

    // Step 5C: KNIFE TARGETING!
    // - knife_strategy 3/4 (MOTA1 redSlime burn!!): burn surplus knives on MOTA1's $2 redSlimes / $5 blackSlimes (-$10 HP each!!)
    //   so hero FIGHTS base24(2,6) DK + base24(5,6)/(6,6) PS + ALL 6 optional DKs for +$16,000+ FINAL HP!!
    // - knife_strategy 0/1: traditional late-mob knifing (base24 DK + PS)
    let knife_list: Vec<(usize, usize, usize)> = if g.knife_strategy >= 3 {
        vec![
            (wd.f_mota1, 4, 7),
            (wd.f_mota1, 3, 7),
            (wd.f_mota1, 9, 7),
            (wd.f_mota1, 10, 7),
            (wd.f_mota1, 1, 6),
            (wd.f_mota1, 11, 6),
            (wd.f_base24, 2, 6),
            (wd.f_base24, 5, 6),
            (wd.f_base24, 6, 6),
        ]
    } else {
        vec![
            (wd.f_base24, 2, 6),
            (wd.f_base23, 3, 2),
            (wd.f_base24, 5, 6),
            (wd.f_base24, 6, 6),
            (wd.f_base20, 3, 8),
            (wd.f_base20, 5, 8),
            (wd.f_base20, 3, 9),
            (wd.f_base20, 5, 9),
            (wd.f_base20, 3, 10),
            (wd.f_base20, 5, 10),
            (wd.f_base22, 2, 5),
            (wd.f_base22, 2, 7),
            (wd.f_base22, 8, 2),
            (wd.f_base22, 8, 9),
            (wd.f_base22, 8, 11),
            (wd.f_base23, 10, 1),
        ]
    };
    for &(kf, kx, ky) in &knife_list {
        if s.items[IT_KNIFE] <= 0 { break; }
        let b = s.get_block(kf, kx, ky) as usize;
        if b != 0 && wd.block_cls[b] == CLS_ENEMY && !wd.enemies[wd.block_enemy[b] as usize].not_bomb {
            let kprot = if kf == wd.f_base24 && ky == 6 && kx >= 5 { ebit(e_dk) } else { mask_pw | ebit(e_dk) };
            let _ = knife_cell(&mut s, ce, sc, kf, kx, ky, kprot);
        }
    }
    // Fallback if any knives remain: rank remaining accessible non-DK-blocked enemies (NEVER base23(7/9,2/6) optional DKs!)
    while s.items[IT_KNIFE] > 0 {
        let mut cands: Vec<(i32, usize, usize, usize)> = Vec::new();
        for f in 0..NUM_FLOORS {
            if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
            if f == wd.f_main20 || f == wd.f_mota5 || f == wd.f_base25 || f == wd.f_mota8 { continue; }
            for y in 0..13 { for x in 0..13 {
                if f == wd.f_base24 && y == 6 && x == 4 { continue; }
                if f == wd.f_base23 && (x == 7 || x == 9) && (y == 2 || y == 6) { continue; }
                let b = s.get_block(f, x, y) as usize;
                if b == 0 || wd.block_cls[b] != CLS_ENEMY { continue; }
                let eid = wd.block_enemy[b] as usize;
                let e = wd.enemies[eid];
                if e.not_bomb { continue; }
                let d = s.enemy_damage(wd, ce, eid);
                let eff_d = if d == UNBREAKABLE { 10_000 } else { d };
                let score = eff_d - (e.money + e.exp * 4) / 2;
                cands.push((score, f, x, y));
            }}
        }
        cands.sort_by(|a, b| b.0.cmp(&a.0));
        let mut knifed = false;
        for &(_, cf, cx, cy) in cands.iter().take(24) {
            if knife_cell(&mut s, ce, sc, cf, cx, cy, mask_pw | ebit(e_dk)) {
                knifed = true;
                break;
            }
        }
        if !knifed {
            for &(_, cf, cx, cy) in cands.iter().take(24) {
                if knife_cell(&mut s, ce, sc, cf, cx, cy, ebit(e_dk)) {
                    knifed = true;
                    break;
                }
            }
        }
        if !knifed { break; }
    }
    if s.items[IT_I337] == 0 { fail!(54); }

    // Now sweep ALL deferred poisonSkeletons / poisonZombies (0 DMG @ D>=1085!) / poisonBats (0 DMG!) via Poison-Immunity!
    poison_chain_sweep(&mut s, ce, sc, &[wd.f_base20, wd.f_base21, wd.f_base22, wd.f_base23], 350);

    // Spend ALL accumulated post-MOTA9 EXP into B7F +3 LV RIGHT BEFORE base24 row 6 (DK + 2x PS + redKing) & optional DKs!
    // Pushes D from ~1,095 -> 1,135+ for ZERO extra gold -> cuts 7x darkKnight (737->0!), redKing (503->200!), & base24 PS = +4,500+ HP FREE!!
    if ensure_shop_ready(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        while s.exp >= 190 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
    }

    // Clear base24 row 6 ((3,6),(4,6) PZ = 0 DMG -> Poison-Immunity -> (5,6),(6,6) PS -> redKing -> Lvupfly(11,6)!)
    if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
    let d_rk = s.enemy_damage(wd, ce, e_rk_boss);
    let b24_hp_need = (if d_rk == UNBREAKABLE { 4000 } else { d_rk }) + 1600;
    if (b24_hp_need as i64) > s.hp {
        buy_stats_brave(&mut s, wd, ce, sc, 1032, pre_b24_d, b24_hp_need, 10, &[(e_rk_boss, 10)], 0, 0, g.p1_max_lv7, g.p1_max_def7, &mut lv7_used, &mut def7_used, &mut b7f_post35_used, 0, g.atk_reserve_extra);
    }
    let o_b24 = ClearOpts { allow_yellow: true, allow_blue: true, allow_red: false, allow_keydoor: false, allow_lava: s.items[IT_SHOES] > 0, max_enemy_dmg: 12000, ..Default::default() };
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 11, 6, o_b24) {
        if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 11, 6, o_b24) { fail!(55); }
    }
    let has_sh = s.items[IT_SHOES] > 0;
    let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 1, 1, ClearOpts { allow_lava: has_sh, max_enemy_dmg: 0, ..Default::default() });
    if s.poison { let _ = cure_poison_nearest(&mut s, wd, ce, sc); }
    if s.weak { let _ = cure_weak_nearest(&mut s, wd, ce, sc); }
    // Ensure base18(6,3) silverSlime is cleared BEFORE x4 so base18(6,1) superPotion is 100% open!
    if s.get_block(wd.f_base18, 6, 3) != 0 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 3, ClearOpts { step_protect_items: (1<<0)|(1<<1)|(1<<2), allow_yellow: true, allow_blue: true, allow_lava: true, max_enemy_dmg: 1000, ..Default::default() });
    }

    // Optional base24(6,11) Lvupfly (4x keydoors) — ONLY if we can still afford base25(6,11)'s 1 mandatory keydoor!
    if g.grab_b24_lvup && s.get_block(wd.f_base24, 6, 11) == 320 && (s.items[IT_KEYDOOR] >= 5 || (s.shops_visited & (1u8 << SHOP_DOOR)) != 0) {
        let _ = ensure_keydoor(&mut s, wd, ce, sc, 5);
        let _ = ensure_keys(&mut s, wd, ce, sc, 4, 0);
        if s.items[IT_KEYDOOR] >= 5 {
            let has_sh = s.items[IT_SHOES] > 0;
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 6, 11, ClearOpts { allow_keydoor: true, allow_yellow: true, allow_lava: has_sh, max_enemy_dmg: 500, ..Default::default() });
            let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 1, 1, ClearOpts { allow_lava: has_sh, max_enemy_dmg: 0, ..Default::default() });
        }
    }

    // Spend any newly harvested base24 row-6 EXP into B7F +3 LV right BEFORE sweeping all remaining darkKnights (0 DMG @ D>=1,130!)
    if ensure_shop_ready(&mut s, wd, ce, sc) && (s.shops_visited & (1u8 << SHOP_B7F)) != 0 {
        while s.exp >= 190 {
            if !shop_action(&mut s, wd, ce, sc, SHOP_B7F, &[0]) { break; }
        }
    }
    // Final non-lava sweep of ALL profitable late mobs & loot — INCLUDING ALL 7 PROFITABLE darkKnights (d=0 @ D>=1,130 for $100+11E!),
    // base21(1,9) 1-KD room -> darkKnight + bluePotion (+1,600 HP) + redGem (+2 ATK) = +3,900 HP for 1 FREE KeyDoor!!
    let dk_dmg_now = s.enemy_damage(wd, ce, e_dk);
    let dk_is_prof = dk_dmg_now != UNBREAKABLE && dk_dmg_now <= 260;
    let s5_prot = mask_pw | (if dk_is_prof { 0 } else { ebit(e_dk) });
    if dk_is_prof && s.get_block(wd.f_base23, 3, 3) == 29 {
        let _ = clear_path_to(&mut s, wd, ce, sc, wd.f_base23, 3, 3, ClearOpts { protected_mask: mask_pw, hard_protect: true, allow_yellow: true, allow_blue: true, max_enemy_dmg: 350, ..Default::default() });
    }
    for _ in 0..8 {
        if sweep_enemies_roi(&mut s, wd, ce, sc, g.late_roi_hp_per_g, 260, true, true, false, s5_prot, None) == 0 { break; }
    }
    harvest_loot(&mut s, wd, ce, sc, true, true, false, 260, s5_prot, &skip_sp);

    // =========================================================================
    // STAGE 6: EXACT JOINT PRE-X4 ENDGAME DP -> SUPERPOTION x4 -> VAMP -> MOTA8 VICTORY!
    // =========================================================================
    if !optimize_brave_endgame(&mut s, wd, ce, sc) { fail!(60); }
    if record_route {
        eprintln!("  [PRE-X4    ] HP={} LV={} A={}({}) D={}({}) AGI={} $={} E={} t3={} tb={}",
            s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp,
            s.shop_3f_times, s.shop_b5f_times);
    }

    // Open base18(6,2) specialDoor (block 67) EXPLICITLY -> base18(6,1) x2 -> MOTA7(6,1) x2 -> base24(6,1) -> base25 -> Vamp -> MOTA8!
    if s.get_block(wd.f_base18, 6, 2) == 67 {
        let o_b18d = ClearOpts { step_protect_items: (1<<0)|(1<<1)|(1<<2), max_enemy_dmg: 500, allow_lava: true, adjacent_goal: true, ..Default::default() };
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 2, o_b18d)
            || !goto_and_act(&mut s, wd, ce, sc, wd.f_base18, 6, 2, MODE_AUTO, true)
        {
            fail!(61);
        }
    }
    if s.get_block(wd.f_base18, 6, 1) == 56 {
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_base18, 6, 1, ClearOpts { step_protect_items: 0, max_enemy_dmg: 500, allow_lava: true, ..Default::default() }) {
            fail!(61);
        }
    }
    if s.get_block(wd.f_mota7, 6, 1) == 56 {
        if !clear_path_to(&mut s, wd, ce, sc, wd.f_mota7, 6, 1, ClearOpts { step_protect_items: 0, max_enemy_dmg: 0, allow_yellow: true, allow_blue: true, ..Default::default() }) {
            fail!(62);
        }
    }
    // Cross base24's 9 lava tiles to base24(6,1) -> base25!
    // NOTE: base24's 9 lava tiles (-450 raw HP) happen AFTER x4 if we go AFTER superPotions -> ONLY -450 HP instead of -1,800 HP!!
    // WAIT A SECOND!! Walking base24's 9 lava tiles AFTER x4 saves 3 * 450 = +1,350 HP FOR FREE!!
    if !clear_path_to(&mut s, wd, ce, sc, wd.f_base24, 6, 1, ClearOpts { max_enemy_dmg: 0, allow_lava: true, ..Default::default() }) {
        fail!(63);
    }
    if s.floor as usize != wd.f_base25 { fail!(64); }
    for (bx, by) in [(5, 1), (4, 1), (7, 1), (8, 1), (4, 4), (8, 4), (5, 5), (7, 5), (6, 6), (6, 7), (5, 7), (7, 7), (6, 9)] {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, bx, by, MODE_AUTO, true) { fail!(65); }
    }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 10, MODE_KNIFE, true) { fail!(66); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_KEYDOOR, true) { fail!(67); }
    if !goto_and_act(&mut s, wd, ce, sc, wd.f_base25, 6, 11, MODE_AUTO, true) { fail!(68); }
    if s.floor as usize != wd.f_mota8 { fail!(69); }
    for my in (1..=10).rev() {
        if !goto_and_act(&mut s, wd, ce, sc, wd.f_mota8, 6, my, MODE_AUTO, true) { fail!(70); }
    }
    if s.active_dialog == 7 { s.apply_dialog_choice(wd, 1); }

    unseal_brave_wasted(&mut s, &saved_seals);
    if !s.won { return Err(71); }
    Ok(s)
}

pub fn run_brave_wr_optimize(
    wd: Arc<WorldData>,
    prefix_path: &str,
    prefix_act: usize,
    trials: usize,
    threads: usize,
    out_path: Option<String>,
) {
    let tokens = Arc::new(load_route_tokens(prefix_path));
    println!(
        "=== 24-Core Exact 0-HP 2D-Grid Brave WR Optimizer | trials={} | threads={} | prefix={}@{} ===",
        trials, threads, prefix_path, prefix_act
    );
    let t0 = Instant::now();

    // Quick single diagnostic solve on default_wr() first so we immediately see stage timings / any errors!
    {
        let mut ce = CombatEngine::new();
        let mut sc = SearchScratch::new();
        let mut g0 = BraveWrGenome::default_wr();
        g0.prefix_act = prefix_act;
        let td = Instant::now();
        match solve_brave_wr(&wd, &tokens, &mut ce, &mut sc, &g0, true) {
            Ok(st) => println!(
                "  [Seed OK {:.1} ms] HP={} | LV={} A={}({}) D={}({}) AGI={} $={} E={} | t3={} tb={} acts={}",
                td.elapsed().as_secs_f64() * 1000.0, st.hp, st.lv, st.atk, st.atk_critical,
                st.def, st.def_critical, st.agi, st.money, st.exp, st.shop_3f_times, st.shop_b5f_times, st.route.len()
            ),
            Err(code) => println!("  [Seed ERR {} ({:.1} ms)]", code, td.elapsed().as_secs_f64() * 1000.0),
        }
    }

    let best_hp = Arc::new(AtomicI64::new(i64::MIN / 2));
    let done_cnt = Arc::new(AtomicUsize::new(0));
    let ok_cnt = Arc::new(AtomicUsize::new(0));
    let err_hist: Arc<Vec<AtomicUsize>> = Arc::new((0..80).map(|_| AtomicUsize::new(0)).collect());
    let mut init_g = BraveWrGenome::default_wr();
    init_g.prefix_act = prefix_act;
    let best_genome: Arc<Mutex<BraveWrGenome>> = Arc::new(Mutex::new(init_g));

    let per_thread = (trials + threads - 1) / threads;
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        let wd = Arc::clone(&wd);
        let tokens = Arc::clone(&tokens);
        let best_hp = Arc::clone(&best_hp);
        let done_cnt = Arc::clone(&done_cnt);
        let ok_cnt = Arc::clone(&ok_cnt);
        let err_hist = Arc::clone(&err_hist);
        let best_genome = Arc::clone(&best_genome);

        handles.push(thread::spawn(move || {
            let mut ce = CombatEngine::new();
            let mut sc = SearchScratch::new();
            let mut rng = XorShift64(0xB4A7E_9E3779B9u64 ^ ((tid as u64 + 1) * 0xBF58476D1CE4E5B9));
            let mut local_best_hp: i64 = -1;
            let mut local_best = BraveWrGenome::default_wr();
            local_best.prefix_act = prefix_act;

            // Diverse archetype seeding across all 24 cores:
            // tid=0 is EXACT WR9 163.7k champion! tid>0 combines WR9 late-game with ultra-low-t3 Zone-1 + D=1086 pre-PZ + lower tb!
            // Diverse presets anchored strictly on WR18's 180,290 HP champion + rw-only buy_amulet=true + fine E336/D* tuning!
            if tid > 0 {
                let presets = [
                    // (lv7, def7, bp_a, bp_d, bh_a, bh_d, hp1, sh2, amu, dmm, ares, b7lv, e336_d, final_d)
                    ( 5,  8, 223, 245, 243, 215, 1000, false, true,  false, 18, 12, 1010, 1095), // WR18 + rw-only buy_amulet=true!
                    ( 5,  8, 223, 245, 243, 215, 1000, false, true,  false, 24, 13, 1010, 1095), // WR18 + rw-only amulet + A->1050!
                    ( 5,  8, 223, 245, 243, 215, 1000, false, false, false, 24, 13, 1010, 1095), // WR18 + A->1050!
                    ( 5,  8, 223, 245, 243, 215, 1000, false, true,  false, 18, 12, 1040, 1125), // WR18 + amulet + higher D*!
                    ( 5,  8, 223, 245, 243, 215, 1000, false, false, false, 18, 12, 1050, 1135), // WR18 + higher D*!
                    ( 7,  8, 223, 240, 238, 215, 1000, false, true,  false, 24, 13, 1010, 1095), // WR18 + spend more Zone-1 EXP on 7F!
                    ( 5, 10, 235, 207, 230, 220,  700, true,  true,  false, 18, 12, 1010, 1089), // WR17 + rw-only amulet!
                    ( 6,  8, 220, 238, 235, 212, 1100, false, true,  true,  24, 13, 1020, 1105), // WR18 + full magic defer + amulet!
                ];
                let (lv7, def7, bpa, bpd, bha, bhd, hp1, sh2, amu, dmm, ares, b7lv, ed, fd) = presets[tid % presets.len()];
                local_best.p1_max_lv7 = lv7;
                local_best.p1_max_def7 = def7;
                local_best.p1_bp_atk = bpa;
                local_best.p1_bp_def = bpd;
                local_best.p1_bh_atk = bha;
                local_best.p1_bh_def = bhd;
                local_best.p1_hp_min = hp1;
                local_best.grab_shield2_z1 = sh2;
                local_best.buy_amulet = amu;
                local_best.defer_magic_mid = dmm;
                local_best.atk_reserve_extra = ares;
                local_best.max_b7f_lv_post35 = b7lv;
                local_best.e336_def_target = ed;
                local_best.final_def_target = fd;
                local_best.buy_d1085_pre_pz = (tid % 4) == 3;
            }

            for iter in 0..per_thread {
                let progress = (iter as f64) / (per_thread.max(1) as f64);
                // Keep threads independent through the first 55% so low-t3 Zone-1 niches converge fully before syncing!
                if iter > 0 && iter % 25 == 0 && (progress > 0.55 || (progress > 0.30 && tid % 3 == 0)) {
                    let ghp = best_hp.load(Ordering::Relaxed);
                    if ghp > local_best_hp {
                        local_best = best_genome.lock().unwrap().clone();
                        local_best_hp = ghp;
                    }
                }
                let cand = if iter == 0 {
                    local_best.clone()
                } else {
                    let temp = if progress < 0.35 { 1.0 } else if progress < 0.72 { 0.45 } else { 0.2 };
                    local_best.mutate(&mut rng, temp)
                };

                match solve_brave_wr(&wd, &tokens, &mut ce, &mut sc, &cand, false) {
                    Ok(st) => {
                        ok_cnt.fetch_add(1, Ordering::Relaxed);
                        if st.hp > local_best_hp {
                            local_best_hp = st.hp;
                            local_best = cand.clone();
                            let prev = best_hp.fetch_max(st.hp, Ordering::SeqCst);
                            if st.hp > prev {
                                *best_genome.lock().unwrap() = cand;
                                println!(
                                    "  [{:5.2}s | done={:5}] NEW BEST BRAVE-WR HP = {:>10} | LV={} A={}({}) D={}({}) AGI={} $={} E={} | t3={} tb={} | sk10={} sh={} sh4={} kn={}",
                                    t0.elapsed().as_secs_f64(),
                                    done_cnt.load(Ordering::Relaxed) + 1,
                                    st.hp, st.lv, st.atk, st.atk_critical, st.def, st.def_critical,
                                    st.agi, st.money, st.exp, st.shop_3f_times, st.shop_b5f_times,
                                    local_best.skip_mota10 as u8, local_best.buy_shoes as u8,
                                    local_best.buy_shield4 as u8, local_best.knife_strategy
                                );
                            }
                        }
                    }
                    Err(code) => {
                        if (code as usize) < err_hist.len() {
                            err_hist[code as usize].fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                done_cnt.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }

    for h in handles { h.join().unwrap(); }

    let elapsed = t0.elapsed().as_secs_f64();
    let total_done = done_cnt.load(Ordering::Relaxed);
    let total_ok = ok_cnt.load(Ordering::Relaxed);
    println!(
        "\nCompleted {} exact 0-HP 2D-grid Brave trials ({} wins) in {:.2}s ({:.1} full games/sec across {} cores!)",
        total_done, total_ok, elapsed, total_done as f64 / elapsed, threads
    );
    let errs: Vec<String> = err_hist.iter().enumerate()
        .filter_map(|(c, a)| { let n = a.load(Ordering::Relaxed); if n > 0 { Some(format!("E{}={}", c, n)) } else { None } })
        .collect();
    if !errs.is_empty() {
        println!("  Error histogram: {}", errs.join(" "));
    }

    let mut champ_g = best_genome.lock().unwrap().clone();
    let mut champ_hp = best_hp.load(Ordering::Relaxed);

    // Final deterministic parallel Coordinate-Ascent Polish across EVERY single genome parameter!
    if champ_hp > 0 {
        for round in 0..6 {
            let mut cands: Vec<BraveWrGenome> = Vec::new();
            let push_i = |v: &mut Vec<BraveWrGenome>, base: &BraveWrGenome, f: fn(&mut BraveWrGenome, i32), deltas: &[i32]| {
                for &d in deltas {
                    let mut c = base.clone();
                    f(&mut c, d);
                    v.push(c);
                }
            };
            let s_d: &[i32] = if round == 0 { &[-24, -12, -6, 6, 12, 24] } else if round <= 2 { &[-8, -4, -2, 2, 4, 8] } else { &[-3, -1, 1, 3] };
            let m_d: &[i32] = if round == 0 { &[-36, -18, -9, 9, 18, 36] } else if round <= 2 { &[-12, -6, -3, 3, 6, 12] } else { &[-4, -2, 2, 4] };
            push_i(&mut cands, &champ_g, |g, d| g.p1_max_lv7 = (g.p1_max_lv7 as i32 + d).clamp(0, 18) as u8, &[-4, -2, -1, 1, 2, 4]);
            push_i(&mut cands, &champ_g, |g, d| g.p1_max_def7 = (g.p1_max_def7 as i32 + d).clamp(0, 40) as u8, &[-6, -3, -1, 1, 3, 6]);
            push_i(&mut cands, &champ_g, |g, d| g.p1_hp_min = (g.p1_hp_min + d).clamp(300, 4500), &[-600, -300, 300, 600]);
            push_i(&mut cands, &champ_g, |g, d| g.p1_bp_atk = (g.p1_bp_atk + d).clamp(155, 245), s_d);
            push_i(&mut cands, &champ_g, |g, d| g.p1_bp_def = (g.p1_bp_def + d).clamp(150, 245), s_d);
            push_i(&mut cands, &champ_g, |g, d| g.p1_bh_atk = (g.p1_bh_atk + d).clamp(165, 260), s_d);
            push_i(&mut cands, &champ_g, |g, d| g.p1_bh_def = (g.p1_bh_def + d).clamp(160, 260), s_d);
            push_i(&mut cands, &champ_g, |g, d| g.p1_atk_weight = (g.p1_atk_weight + d).clamp(15, 80), &[-12, -6, 6, 12]);
            push_i(&mut cands, &champ_g, |g, d| g.b5_atk_cap = (g.b5_atk_cap + d).clamp(300, 520), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.b5_def_cap = (g.b5_def_cap + d).clamp(340, 560), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.b14_atk_cap = (g.b14_atk_cap + d).clamp(500, 750), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.b14_def_cap = (g.b14_def_cap + d).clamp(560, 820), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.b18_atk_cap = (g.b18_atk_cap + d).clamp(780, 960), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.b18_def_cap = (g.b18_def_cap + d).clamp(720, 1060), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.pre_s5_atk_cap = (g.pre_s5_atk_cap + d).clamp(894, 1005), s_d);
            push_i(&mut cands, &champ_g, |g, d| g.atk_reserve_extra = (g.atk_reserve_extra + d).clamp(0, 72), &[-18, -12, -6, -3, 3, 6, 12, 18]);
            push_i(&mut cands, &champ_g, |g, d| g.e336_def_target = (g.e336_def_target + d).clamp(920, 1220), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.final_def_target = (g.final_def_target + d).clamp(920, 1280), m_d);
            push_i(&mut cands, &champ_g, |g, d| g.max_b7f_lv_post35 = (g.max_b7f_lv_post35 as i32 + d).clamp(0, 28) as u8, &[-4, -2, -1, 1, 2, 4]);
            push_i(&mut cands, &champ_g, |g, d| g.late_roi_hp_per_g = (g.late_roi_hp_per_g + d).clamp(12, 42), &[-6, -3, 3, 6]);
            for f in [
                (|g: &mut BraveWrGenome| g.defer_magic_z1 = !g.defer_magic_z1) as fn(&mut BraveWrGenome),
                |g| g.grab_shield1_z1 = !g.grab_shield1_z1,
                |g| g.grab_shield2_z1 = !g.grab_shield2_z1,
                |g| g.grab_sword2_z1 = !g.grab_sword2_z1,
                |g| g.buy_amulet = !g.buy_amulet,
                |g| g.defer_magic_mid = !g.defer_magic_mid,
                |g| g.buy_shoes = !g.buy_shoes,
                |g| g.buy_shield4 = !g.buy_shield4,
                |g| g.open_mota6_atk = !g.open_mota6_atk,
                |g| g.open_mota6_def = !g.open_mota6_def,
                |g| g.open_mota6_pots = !g.open_mota6_pots,
                |g| g.skip_mota10 = !g.skip_mota10,
                |g| g.mota10_after_mota9 = !g.mota10_after_mota9,
                |g| g.defer_ps_late = !g.defer_ps_late,
                |g| g.buy_d1085_pre_pz = !g.buy_d1085_pre_pz,
                |g| g.grab_b24_lvup = !g.grab_b24_lvup,
                |g| g.knife_strategy = 0,
                |g| g.knife_strategy = 1,
                |g| g.knife_strategy = 2,
                |g| g.knife_strategy = 3,
                |g| g.knife_strategy = 4,
            ] {
                let mut c = champ_g.clone();
                f(&mut c);
                cands.push(c);
            }
            let cands = Arc::new(cands);
            let next_idx = Arc::new(AtomicUsize::new(0));
            let round_best: Arc<Mutex<(i64, Option<BraveWrGenome>)>> = Arc::new(Mutex::new((champ_hp, None)));
            let mut ph = Vec::with_capacity(threads);
            for _ in 0..threads {
                let wd = Arc::clone(&wd);
                let tokens = Arc::clone(&tokens);
                let cands = Arc::clone(&cands);
                let next_idx = Arc::clone(&next_idx);
                let round_best = Arc::clone(&round_best);
                ph.push(thread::spawn(move || {
                    let mut ce = CombatEngine::new();
                    let mut sc = SearchScratch::new();
                    loop {
                        let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                        if idx >= cands.len() { break; }
                        let cg = &cands[idx];
                        if let Ok(st) = solve_brave_wr(&wd, &tokens, &mut ce, &mut sc, cg, false) {
                            let mut rb = round_best.lock().unwrap();
                            if st.hp > rb.0 {
                                rb.0 = st.hp;
                                rb.1 = Some(cg.clone());
                            }
                        }
                    }
                }));
            }
            for h in ph { h.join().unwrap(); }
            let (nhp, ng) = round_best.lock().unwrap().clone();
            if let Some(g_imp) = ng {
                println!("  [POLISH R{}] HP {} -> {} (+{})", round + 1, champ_hp, nhp, nhp - champ_hp);
                champ_hp = nhp;
                champ_g = g_imp;
            } else {
                break;
            }
        }
    }

    println!("  Best BraveWrGenome: {:?}", champ_g);
    let mut ce = CombatEngine::new();
    let mut sc = SearchScratch::new();
    if let Ok(champ) = solve_brave_wr(&wd, &tokens, &mut ce, &mut sc, &champ_g, true) {
        println!(
            "  CHAMPION BRAVE-WR 0-HP ROUTE: HP={} | LV={} A={}({}) D={}({}) AGI={} $={} EXP={} | t3={} tb={} | won={} | acts={}",
            champ.hp, champ.lv, champ.atk, champ.atk_critical, champ.def, champ.def_critical,
            champ.agi, champ.money, champ.exp, champ.shop_3f_times, champ.shop_b5f_times, champ.won, champ.route.len()
        );
        if let Some(op) = out_path {
            let json = champ.export_route_json(&wd);
            fs::write(&op, &json).expect("Failed to write brave-wr route json");
            println!("  Exported exact 0-HP route -> {} ({} bytes)", op, json.len());
        }
    } else {
        eprintln!("  No winning Brave WR route found.");
    }
}
