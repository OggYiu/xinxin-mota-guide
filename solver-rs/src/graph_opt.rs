// Ultra-Fast Bitmask Region-Event Graph Simulator & 24-Core Optimizer
// Plays the entire 57-floor game PURELY on the compressed Region-Event Graph (ZERO 2D grid Dijkstra!).
// Achieves ~0.2-0.6 ms per full 57-floor solve (~100,000x faster than Python, ~400x faster than grid Rust!)
// and emits an exact abstract action plan ready for 0-HP Grid Materialization!

#![allow(dead_code)]

use crate::combat::{has_special, js_round, CombatEngine, PROOF_BRAVE, PROOF_NONE, PROOF_SAGE, PROOF_TYRANT, UNBREAKABLE};
use crate::data::*;
use crate::graph::*;
use crate::neural_mc::{PolicyContext, ECON_IN, NODE_IN};
use crate::solver::XorShift64;

/// Abstract action recorded during fast graph play for 1-to-1 Grid Materialization.
#[derive(Clone, Copy, Debug)]
pub enum GraphAct {
    OpenNode(u16),     // open door / fight enemy / interact NPC / take portal / pickup wine
    KnifeNode(u16),    // use knife on enemy node (turns into 0-dmg greenSlime & clears)
    ShopBuy(u8, i8),   // (shop_id, choice)
    CurePoisonWine(u16),
    CurePoisonDoctor,
    CureWeakWine(u16),
    BeginEndgameOpt,   // marks start of Phase 5 exact grid DP!
    TakeSuperPotion(u16),
    WinBase25,
}

/// Strategy parameters explored across 24 cores at 40,000+ full 57-floor games/sec!
#[derive(Clone, Debug)]
pub struct GraphGenome {
    pub emblem: u8, // PROOF_BRAVE or PROOF_TYRANT
    // Phase 1 targets (main0..main20 -> MOTA5)
    pub p1_atk_target: i32,
    pub p1_def_target: i32,
    pub p1_hp_min: i32,
    pub p1_max_lv: i32,
    // Mid-game (base1..base17) stat targets & ATK/DEF balance
    pub pre_b14_atk: i32,    // ATK target before base14 redWizard/soldier (~480..580)
    pub pre_b14_def: i32,    // DEF target before base14 (~460..605)
    pub pre_b18_atk: i32,    // ATK target after sword4 for redKnight/whiteGhost (~700..820)
    pub pre_b18_def: i32,    // DEF target for redKnight/whiteGhost/redSwordsman (~740..900)
    pub late_atk_cap: i32,   // pre-sword5 ATK cap (~945..1120); excess goes into DEF wall (1465..1506)!
    pub late_def_goal: i32,  // DEF goal before MOTA9/10 & endgame (~1150..1506)
    // Economy & routing switches
    pub use_b7f_lv_post35: bool, // true: B7F +3 LV (+10/+10/+600), false: B7F +5 DEF (50 EXP -> DEF wall!)
    pub max_b7f_lv_post35: i32,  // hybrid cap: how many B7F +3 LV buys after Lv35 before switching to +5 DEF!
    pub buy_amulet: bool,        // $700 base16 magic_amulet
    pub buy_shield4: bool,       // base15 (10,5)+(11,5)+(11,4) 3x redDoor -> shield4 (+35 DEF, -5 dc)
    pub buy_shoes: bool,         // base15 (4,5)+(3,5)+(3,4) 3x redDoor -> shoes (lava immunity)
    pub open_mota6_atk: bool,    // MOTA6 (8,7) redDoor (+16 ATK)
    pub open_mota6_def: bool,    // MOTA6 (4,7) redDoor (+16 DEF)
    pub skip_mota10: bool,       // skip MOTA10 shield5 (saves 7 keydoors + 8 YK + 2 RK)
    pub mota10_before_mota9: bool,
    pub roi_thresh: i32,         // max HP dmg per ($ + EXP) in tenths (e.g. 22 => 2.2 HP per $+EXP)
    pub late_hp_cushion: i32,    // minimum HP cushion before buying stats (300..2000)
    pub knife_mode: u8,          // 0=steelRocks first, 1=highest-dmg enemies (for Tyrant Lv3!)
    pub sell_rk_early: i16,      // spare redKeys kept in Phase 1/2 (1..4)
    pub buy_m4_hp: bool,         // main4 $15 -> +200 HP
    pub buy_m5_atk: bool,        // main5 $40 -> +4 ATK
    pub atk_weight_mid: i32,     // 20..80 bias for ATK vs DEF in midgame
    pub dmg_limit_mult: i32,     // 10..40 aggressiveness on high-dmg blockers
}

impl GraphGenome {
    pub fn default_brave() -> Self {
        GraphGenome {
            emblem: PROOF_BRAVE,
            p1_atk_target: 240, p1_def_target: 240, p1_hp_min: 320, p1_max_lv: 7,
            pre_b14_atk: 563, pre_b14_def: 640,
            pre_b18_atk: 826, pre_b18_def: 1220,
            late_atk_cap: 985, late_def_goal: 1044,
            use_b7f_lv_post35: true, max_b7f_lv_post35: 12,
            buy_amulet: true, buy_shield4: true, buy_shoes: true,
            open_mota6_atk: false, open_mota6_def: true,
            skip_mota10: false, mota10_before_mota9: true,
            roi_thresh: 5, late_hp_cushion: 200,
            knife_mode: 0, sell_rk_early: 2,
            buy_m4_hp: false, buy_m5_atk: true,
            atk_weight_mid: 21, dmg_limit_mult: 20,
        }
    }

    pub fn default_tyrant() -> Self {
        let mut g = Self::default_brave();
        g.emblem = PROOF_TYRANT;
        g.p1_atk_target = 300; g.p1_def_target = 240; g.p1_hp_min = 120; g.p1_max_lv = 7;
        g.pre_b14_atk = 678; g.pre_b14_def = 620;
        g.pre_b18_atk = 1011; g.pre_b18_def = 1092;
        g.late_atk_cap = 1198;
        g.late_def_goal = 876;
        g.use_b7f_lv_post35 = true;
        g.max_b7f_lv_post35 = 26;
        g.buy_amulet = false;
        g.buy_shield4 = false;
        g.buy_shoes = true;
        g.open_mota6_atk = true;
        g.open_mota6_def = true;
        g.skip_mota10 = true;
        g.mota10_before_mota9 = true;
        g.roi_thresh = 24;
        g.late_hp_cushion = 200;
        g.buy_m4_hp = true;
        g.atk_weight_mid = 15;
        g.dmg_limit_mult = 12;
        g.knife_mode = 0;
        g
    }

    pub fn default_sage() -> Self {
        let mut g = Self::default_brave();
        g.emblem = PROOF_SAGE;
        // Keep ATK strictly controlled so Sage Lv3 heals massive HP across every tier
        // (soldier<=560, magicDragon<=668, redKnight<=677, whiteGhost<=753, redSwordsman<=770,
        //  redGuard<=860, E336<=931, poisonBat<=950, poisonZombie<=951, redKing<=980, darkKnight<=1030)!
        g.p1_atk_target = 235; g.p1_def_target = 250; g.p1_hp_min = 320; g.p1_max_lv = 4;
        g.pre_b14_atk = 520; g.pre_b14_def = 622;
        g.pre_b18_atk = 762; g.pre_b18_def = 915;
        g.late_atk_cap = 931;
        g.late_def_goal = 1465;
        g.use_b7f_lv_post35 = true;
        g.max_b7f_lv_post35 = 24;
        g.buy_amulet = false;
        g.buy_shield4 = true;
        g.buy_shoes = false;
        g.open_mota6_atk = false;
        g.open_mota6_def = true;
        g.skip_mota10 = false;
        g.mota10_before_mota9 = false;
        g.roi_thresh = 8;
        g.late_hp_cushion = 250;
        g.sell_rk_early = 2;
        g.buy_m4_hp = false;
        g.buy_m5_atk = false;
        g.atk_weight_mid = 8;
        g.dmg_limit_mult = 20;
        g.knife_mode = 0;
        g
    }

    pub fn mutate(&self, rng: &mut XorShift64, temp: f64) -> Self {
        let mut g = self.clone();
        let n = if temp > 0.65 { 4 } else if temp > 0.3 { 2 } else { 1 };
        for _ in 0..n {
            let pick = (rng.next() % 23) as usize;
            let sgn = if (rng.next() & 1) == 0 { 1 } else { -1 };
            let sc = (temp * 1.6).max(0.3);
            match pick {
                0 => g.p1_atk_target = (g.p1_atk_target + sgn * (15.0 * sc) as i32).clamp(130, 360),
                1 => g.p1_def_target = (g.p1_def_target + sgn * (15.0 * sc) as i32).clamp(130, 360),
                2 => g.p1_hp_min = (g.p1_hp_min + sgn * 50).clamp(120, 600),
                3 => g.p1_max_lv = (g.p1_max_lv + sgn).clamp(1, 8),
                4 => g.pre_b14_atk = (g.pre_b14_atk + sgn * (25.0 * sc) as i32).clamp(440, 760),
                5 => g.pre_b14_def = (g.pre_b14_def + sgn * (25.0 * sc) as i32).clamp(440, 760),
                6 => g.pre_b18_atk = (g.pre_b18_atk + sgn * (30.0 * sc) as i32).clamp(660, 1240),
                7 => g.pre_b18_def = (g.pre_b18_def + sgn * (30.0 * sc) as i32).clamp(680, 1280),
                8 => g.late_atk_cap = (g.late_atk_cap + sgn * (35.0 * sc) as i32).clamp(935, 1480),
                9 => g.late_def_goal = (g.late_def_goal + sgn * (35.0 * sc) as i32).clamp(680, 1520),
                10 => g.use_b7f_lv_post35 = !g.use_b7f_lv_post35,
                11 => g.max_b7f_lv_post35 = (g.max_b7f_lv_post35 + sgn * 2).clamp(0, 28),
                12 => g.buy_amulet = !g.buy_amulet,
                13 => g.buy_shield4 = !g.buy_shield4,
                14 => g.open_mota6_atk = !g.open_mota6_atk,
                15 => g.open_mota6_def = !g.open_mota6_def,
                16 => g.skip_mota10 = !g.skip_mota10,
                17 => g.mota10_before_mota9 = !g.mota10_before_mota9,
                18 => g.roi_thresh = (g.roi_thresh + sgn * 5).clamp(5, 65),
                19 => g.late_hp_cushion = (g.late_hp_cushion + sgn * 250).clamp(200, 3000),
                20 => g.knife_mode = (g.knife_mode + 1) % 2,
                21 => g.atk_weight_mid = (g.atk_weight_mid + sgn * 8).clamp(5, 95),
                _ => {
                    match rng.next() % 5 {
                        0 => g.sell_rk_early = (g.sell_rk_early + sgn as i16).clamp(1, 5),
                        1 => g.buy_m4_hp = !g.buy_m4_hp,
                        2 => g.buy_m5_atk = !g.buy_m5_atk,
                        3 => g.buy_shoes = !g.buy_shoes,
                        _ => g.dmg_limit_mult = (g.dmg_limit_mult + sgn * 4).clamp(8, 50),
                    }
                }
            }
        }
        g
    }
}

/// Ultra-compact (~450 byte) pure bitmask state — ZERO 2D grid, ZERO heap allocations during search!
#[derive(Clone)]
pub struct GraphState {
    pub hp: i64,
    pub lv: i32,
    pub atk: i32,
    pub def: i32,
    pub agi: i32,
    pub cri: i32,
    pub ac: i32,
    pub dc: i32,
    pub money: i32,
    pub exp: i32,
    pub yk: i16,
    pub bk: i16,
    pub rk: i16,
    pub gk: i16,
    pub kd: i16,
    pub kn: i16,
    pub i337: bool,
    pub fly: bool,
    pub shoes: bool,
    pub cross: bool,
    pub amulet: bool,
    pub pickaxe: bool,
    pub magic_key: bool,
    pub proof_item: u8, // 0, 1=sage, 2=brave, 3=tyrant
    pub proof_type: u8,
    pub proof_lv: u8,
    pub poison: bool,
    pub weak: bool,
    pub weak_atk: i32,
    pub weak_def: i32,
    pub weak_agi: i32,
    pub shops_visited: u8,
    pub t3: i32,
    pub tb: i32,
    pub b7f_lv_post35: i32,
    pub npc13_talked: bool,
    pub base2_talked: u8,
    pub flag_10f_p1: bool,
    pub flag_10f: bool,
    pub door_cnt: [u8; 5], // 1=main12(4), 2=base11(2), 3=base12(2), 4=base18(4)
    pub won: bool,
    pub vamp_dmg: i32,
    pub hp_buys_3f: u16,
    pub hp_buys_b5f: u16,
    pub hp_by_phase: [u16; 6],
    pub extra_steps_poison: i32,
    pub aud_yk_buy: u16,
    pub aud_bk_buy: u16,
    pub aud_kd_buy: u16,
    pub aud_rk_sell: u16,
    pub aud_b7f_lv: u16,
    pub aud_b7f_def: u16,
    pub aud_doc: u16,
    pub aud_en_gold: i32,
    pub aud_en_exp: i32,
    pub aud_loot_gold: i32,

    // Bitmasks for O(1) graph traversal!
    pub unlocked_reg: [u64; REG_WORDS],
    pub opened_node: [u64; NODE_WORDS],
    pub frontier_node: [u64; NODE_WORDS],
    pub actions: Vec<GraphAct>,
    pub record: bool,
}

impl GraphState {
    pub fn new(wg: &WorldGraph, record: bool) -> Self {
        let mut st = GraphState {
            hp: 1000, lv: 1, atk: 10, def: 10, agi: 2, cri: 5,
            ac: 0, dc: 30, money: 0, exp: 0,
            yk: 1, bk: 1, rk: 1, gk: 0, kd: 0, kn: 0,
            i337: false, fly: false, shoes: false, cross: false, amulet: false,
            pickaxe: false, magic_key: false,
            proof_item: 0, proof_type: PROOF_NONE, proof_lv: 0,
            poison: false, weak: false, weak_atk: 0, weak_def: 0, weak_agi: 0,
            shops_visited: 0, t3: 0, tb: 0, b7f_lv_post35: 0,
            npc13_talked: false, base2_talked: 0, flag_10f_p1: false, flag_10f: false,
            door_cnt: [0; 5], won: false, vamp_dmg: UNBREAKABLE,
            hp_buys_3f: 0, hp_buys_b5f: 0, hp_by_phase: [0; 6], extra_steps_poison: 0,
            aud_yk_buy: 0, aud_bk_buy: 0, aud_kd_buy: 0, aud_rk_sell: 0,
            aud_b7f_lv: 0, aud_b7f_def: 0, aud_doc: 0, aud_en_gold: 0, aud_en_exp: 0, aud_loot_gold: 0,
            unlocked_reg: [0; REG_WORDS],
            opened_node: [0; NODE_WORDS],
            frontier_node: [0; NODE_WORDS],
            actions: if record { Vec::with_capacity(900) } else { Vec::new() },
            record,
        };
        st.unlock_region(wg, wg.start_region);
        st
    }

    #[inline(always)]
    pub(crate) fn push(&mut self, a: GraphAct) {
        if self.record { self.actions.push(a); }
    }

    #[inline(always)]
    pub(crate) fn is_reg_unlocked(&self, rid: u16) -> bool {
        let r = rid as usize;
        ((self.unlocked_reg[r >> 6] >> (r & 63)) & 1) != 0
    }

    #[inline(always)]
    pub(crate) fn is_node_opened(&self, nid: u16) -> bool {
        let n = nid as usize;
        ((self.opened_node[n >> 6] >> (n & 63)) & 1) != 0
    }

    #[inline(always)]
    pub(crate) fn is_node_frontier(&self, nid: u16) -> bool {
        let n = nid as usize;
        ((self.frontier_node[n >> 6] >> (n & 63)) & 1) != 0
    }

    #[inline(always)]
    pub(crate) fn add_frontier(&mut self, wg: &WorldGraph, nid: u16) {
        let n = nid as usize;
        if wg.nodes[n].pruned { return; }
        if ((self.opened_node[n >> 6] >> (n & 63)) & 1) == 0 {
            self.frontier_node[n >> 6] |= 1u64 << (n & 63);
        }
    }

    pub(crate) fn unlock_region(&mut self, wg: &WorldGraph, rid: u16) {
        if rid == u16::MAX { return; }
        let r = rid as usize;
        if wg.regions[r].pruned || ((self.unlocked_reg[r >> 6] >> (r & 63)) & 1) != 0 { return; }
        self.unlocked_reg[r >> 6] |= 1u64 << (r & 63);
        let reg = &wg.regions[r];
        let l = &reg.loot;
        self.yk += l.yk; self.bk += l.bk; self.rk += l.rk; self.gk += l.gk;
        self.kd += l.kd; self.kn += l.kn;
        self.atk += l.atk; self.def += l.def; self.agi += l.agi;
        self.hp += l.hp as i64; self.money += l.money; self.aud_loot_gold += l.money; self.lv += l.lv;
        self.ac += l.ac; self.dc += l.dc;
        if l.shoes { self.shoes = true; }
        if l.cross { self.cross = true; }
        self.shops_visited |= l.shops_mask;
        for &nid in &reg.adj_nodes {
            self.add_frontier(wg, nid);
        }
    }

    pub(crate) fn mark_node_opened(&mut self, wg: &WorldGraph, nid: u16, propagate_pass: bool) {
        let n = nid as usize;
        self.opened_node[n >> 6] |= 1u64 << (n & 63);
        self.frontier_node[n >> 6] &= !(1u64 << (n & 63));
        if propagate_pass {
            for &rid in &wg.nodes[n].adj_regions {
                self.unlock_region(wg, rid);
            }
            for &onid in &wg.nodes[n].adj_nodes {
                self.add_frontier(wg, onid);
            }
        }
    }

    #[inline(always)]
    pub fn calc_enemy_dmg(&self, wd: &WorldData, ce: &mut CombatEngine, eid: usize) -> i32 {
        let (pt, plv) = if self.proof_lv > 0 { (self.proof_type, self.proof_lv) } else { (PROOF_NONE, 0) };
        ce.calc_damage_cached(
            eid, &wd.enemies[eid],
            self.atk, self.def, self.agi, self.cri,
            self.ac, self.dc, pt, plv, self.amulet, 0,
        )
    }

    #[inline]
    pub fn calc_chain_dmg(&self, wd: &WorldData, ce: &mut CombatEngine, eid: u8, r1: u8, r2: u8) -> (i32, i32, i32) {
        let d0 = self.calc_enemy_dmg(wd, ce, eid as usize);
        if d0 == UNBREAKABLE { return (UNBREAKABLE, 0, 0); }
        let e0 = wd.enemies[eid as usize];
        let mut tot = d0 as i64;
        let mut mon = e0.money;
        let mut ex = e0.exp;
        if r1 != 255 {
            let d1 = self.calc_enemy_dmg(wd, ce, r1 as usize);
            if d1 == UNBREAKABLE { return (UNBREAKABLE, 0, 0); }
            tot += d1 as i64;
            mon += wd.enemies[r1 as usize].money;
            ex += wd.enemies[r1 as usize].exp;
        }
        if r2 != 255 {
            let d2 = self.calc_enemy_dmg(wd, ce, r2 as usize);
            if d2 == UNBREAKABLE { return (UNBREAKABLE, 0, 0); }
            tot += d2 as i64;
            mon += wd.enemies[r2 as usize].money;
            ex += wd.enemies[r2 as usize].exp;
        }
        (tot.min(i32::MAX as i64 - 1) as i32, mon, ex)
    }

    pub fn trigger_debuff(&mut self, get: bool, is_poison: bool) {
        if get {
            if is_poison && !self.poison && !self.weak {
                self.poison = true;
            } else if !is_poison && !self.weak && !self.poison {
                self.weak = true;
                self.weak_atk = js_round(self.atk as f64 / 2.0);
                self.weak_def = js_round(self.def as f64 / 2.0);
                self.weak_agi = js_round(self.agi as f64 / 2.0);
                self.atk -= self.weak_atk;
                self.def -= self.weak_def;
                self.agi -= self.weak_agi;
            }
        } else {
            if is_poison && self.poison {
                self.poison = false;
            } else if !is_poison && self.weak {
                self.weak = false;
                self.atk += self.weak_atk;
                self.def += self.weak_def;
                self.agi += self.weak_agi;
                self.weak_atk = 0; self.weak_def = 0; self.weak_agi = 0;
            }
        }
    }

    #[inline(always)]
    pub fn has_shop(&self, sid: usize) -> bool {
        (self.shops_visited & (1u8 << sid)) != 0
    }

    pub fn shop_buy(&mut self, sid: usize, ch: i8) -> bool {
        if !self.has_shop(sid) || self.poison { return false; }
        match sid {
            SHOP_3F => {
                let c = 20 + self.t3;
                if self.money < c { return false; }
                self.money -= c; self.t3 += 1;
                match ch {
                    0 => { self.hp += 500; self.hp_buys_3f += 1; }
                    1 => self.atk += 3,
                    2 => self.def += 3,
                    _ => return false,
                }
            }
            SHOP_B5F => {
                let c = 50 + 2 * self.tb;
                if self.money < c { return false; }
                self.money -= c; self.tb += 1;
                match ch {
                    0 => { self.hp += 800; self.hp_buys_b5f += 1; }
                    1 => self.atk += 6,
                    2 => self.def += 6,
                    _ => return false,
                }
            }
            SHOP_7F => match ch {
                0 => { if self.exp < 70 { return false; } self.exp -= 70; self.lv += 1; self.hp += 250; self.atk += 3; self.def += 3; }
                1 => { if self.exp < 20 { return false; } self.exp -= 20; self.atk += 1; }
                2 => { if self.exp < 20 { return false; } self.exp -= 20; self.def += 2; }
                _ => return false,
            },
            SHOP_B7F => match ch {
                0 => { if self.exp < 190 { return false; } self.exp -= 190; self.lv += 3; self.hp += 600; self.atk += 10; self.def += 10; self.aud_b7f_lv += 1; }
                1 => { if self.exp < 50 { return false; } self.exp -= 50; self.atk += 3; }
                2 => { if self.exp < 50 { return false; } self.exp -= 50; self.def += 5; self.aud_b7f_def += 1; }
                _ => return false,
            },
            SHOP_KEY => match ch {
                0 => { if self.money < 20 { return false; } self.money -= 20; self.yk += 1; self.aud_yk_buy += 1; }
                1 => { if self.money < 80 { return false; } self.money -= 80; self.bk += 1; self.aud_bk_buy += 1; }
                _ => return false,
            },
            SHOP_ACQ => match ch {
                0 => { if self.yk < 1 { return false; } self.yk -= 1; self.money += 10; }
                1 => { if self.bk < 1 { return false; } self.bk -= 1; self.money += 40; }
                2 => { if self.rk < 1 { return false; } self.rk -= 1; self.money += 500; self.aud_rk_sell += 1; }
                _ => return false,
            },
            SHOP_DOOR => {
                if ch != 0 || self.money < 150 { return false; }
                self.money -= 150; self.kd += 1; self.aud_kd_buy += 1;
            }
            _ => return false,
        }
        self.push(GraphAct::ShopBuy(sid as u8, ch));
        true
    }

    pub(crate) fn ensure_yk(&mut self, n: i16) -> bool {
        while self.yk < n {
            if !self.shop_buy(SHOP_KEY, 0) { return false; }
        }
        true
    }
    pub(crate) fn ensure_bk(&mut self, n: i16) -> bool {
        while self.bk < n {
            if !self.shop_buy(SHOP_KEY, 1) { return false; }
        }
        true
    }
    pub(crate) fn ensure_kd(&mut self, n: i16) -> bool {
        while self.kd < n {
            if !self.shop_buy(SHOP_DOOR, 0) { return false; }
        }
        true
    }

    pub(crate) fn count_frontier_kind(&self, wg: &WorldGraph, target: NodeKind) -> u16 {
        let mut c = 0u16;
        for w in 0..NODE_WORDS {
            let mut bits = self.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                if wg.nodes[w * 64 + tz].kind == target { c += 1; }
            }
        }
        c
    }

    pub(crate) fn has_frontier_kind(&self, wg: &WorldGraph, target: NodeKind) -> bool {
        self.count_frontier_kind(wg, target) > 0
    }

    pub(crate) fn cure_poison_graph(&mut self, wg: &WorldGraph) -> bool {
        if !self.poison { return true; }
        // First look for a free PoisonWine in frontier!
        for w in 0..NODE_WORDS {
            let mut bits = self.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if wg.nodes[nid as usize].kind == NodeKind::PoisonWine {
                    // Estimate realistic walking penalty (5 HP * ~10 steps = 50 HP)
                    if self.hp <= 65 { return false; }
                    self.hp -= 50;
                    self.extra_steps_poison += 10;
                    self.trigger_debuff(false, true);
                    self.mark_node_opened(wg, nid, true);
                    self.push(GraphAct::CurePoisonWine(nid));
                    return true;
                }
            }
        }
        // Fallback: base9 (1,1) doctor ($100)
        for w in 0..NODE_WORDS {
            let mut bits = self.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if wg.nodes[nid as usize].kind == NodeKind::Special(SpecialEvent::NpcBase9Doctor) {
                    if self.money >= 100 && self.hp > 60 {
                        self.hp -= 55; // ~11 steps to doctor on base9
                        self.extra_steps_poison += 11;
                        self.money -= 100;
                        self.aud_doc += 1;
                        self.trigger_debuff(false, true);
                        self.push(GraphAct::CurePoisonDoctor);
                        return true;
                    }
                }
            }
        }
        false
    }

    pub(crate) fn cure_weak_graph(&mut self, wg: &WorldGraph) -> bool {
        if !self.weak { return true; }
        for w in 0..NODE_WORDS {
            let mut bits = self.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if wg.nodes[nid as usize].kind == NodeKind::WeakWine {
                    self.trigger_debuff(false, false);
                    self.mark_node_opened(wg, nid, true);
                    self.push(GraphAct::CureWeakWine(nid));
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn buy_stat_cheapest(&mut self, ch: i8, keep_g: i32) -> bool {
        let has3 = self.has_shop(SHOP_3F);
        let hasb = self.has_shop(SHOP_B5F);
        let c3 = 20 + self.t3;
        let cb = 50 + 2 * self.tb;
        if ch == 0 {
            if has3 && self.money >= c3 + keep_g && (!hasb || 500 * cb >= 800 * c3) {
                return self.shop_buy(SHOP_3F, 0);
            }
            if hasb && self.money >= cb + keep_g { return self.shop_buy(SHOP_B5F, 0); }
            if has3 && self.money >= c3 + keep_g { return self.shop_buy(SHOP_3F, 0); }
            return false;
        }
        if hasb && self.money >= cb + keep_g && (!has3 || cb <= 2 * c3 + 1) {
            return self.shop_buy(SHOP_B5F, ch);
        }
        if has3 && self.money >= c3 + keep_g { return self.shop_buy(SHOP_3F, ch); }
        if hasb && self.money >= cb + keep_g { return self.shop_buy(SHOP_B5F, ch); }
        false
    }
}

/// Complete constructive 57-floor solver running PURELY on the bitmask Region-Event Graph!
/// Runs in ~0.2 - 1.8 ms per full game!
pub fn solve_graph(
    wd: &WorldData,
    wg: &WorldGraph,
    ce: &mut CombatEngine,
    g: &GraphGenome,
    record: bool,
) -> Result<GraphState, u8> {
    solve_graph_with_policy(wd, wg, ce, g, record, None)
}

/// Policy-guided 57-floor Region-Event Graph solver supporting:
/// - Item-Milestone AND/OR unlock-ROI lookahead (automatic early shield1/shield2/sword rushing!)
/// - Neural Policy (NodeMLP + EconMLP) priority & economy modulation
/// - Monte Carlo NRPA softmax sampling + branching trace capture!
pub fn solve_graph_with_policy(
    wd: &WorldData,
    wg: &WorldGraph,
    ce: &mut CombatEngine,
    g: &GraphGenome,
    record: bool,
    mut policy: Option<&mut PolicyContext<'_>>,
) -> Result<GraphState, u8> {
    let mut s = GraphState::new(wg, record);
    let is_sage = g.emblem == PROOF_SAGE;
    let e_bad_p = wd.enemy_idx("badPrincess");
    let e_bad_h = wd.enemy_idx("badHero");
    let e_sr = wd.enemy_idx("steelRock") as u8;
    let e_vamp = wd.enemy_idx("vamp");
    let e_e336 = wd.enemy_idx("E336") as u8;
    let e_soldier = wd.enemy_idx("soldier") as u8;
    let e_mdrag = wd.enemy_idx("magicDragon") as u8;
    let e_rknight = wd.enemy_idx("redKnight") as u8;
    let e_wghost = wd.enemy_idx("whiteGhost") as u8;
    let e_rsword = wd.enemy_idx("redSwordsman") as u8;
    let e_rguard = wd.enemy_idx("redGuard") as u8;
    let e_pbat = wd.enemy_idx("poisonBat") as u8;
    let e_pzomb = wd.enemy_idx("poisonZombie") as u8;
    let e_dknight = wd.enemy_idx("darkKnight") as u8;

    // Pre-index all Sage Lv3 mega-healer nodes once per solve (~0.002 ms) for O(1) global tier-cap tracking!
    let mut sage_healer_nodes: Vec<(u16, u8, i32, i32)> = Vec::new(); // (nid, eid, cap_e, e_atk)
    if is_sage {
        for n in &wg.nodes {
            if n.pruned { continue; }
            if let NodeKind::Enemy { eid, .. } = n.kind {
                if eid == e_soldier || eid == e_mdrag || eid == e_rknight || eid == e_wghost
                    || eid == e_rsword || eid == e_rguard || eid == e_e336
                    || eid == e_pbat || eid == e_pzomb || eid == e_dknight
                {
                    let e = wd.enemies[eid as usize];
                    let cap_e = if eid == e_e336 { 931 } else { e.def };
                    sage_healer_nodes.push((n.id, eid, cap_e, e.atk));
                }
            }
        }
    }

    // Pre-find MOTA5 emblem & blueDoors so we never open the wrong emblem corridor!
    let wrong_mota5 = |nid: u16| -> bool {
        let (f, x, y) = unpack_cell(wg.nodes[nid as usize].cell as usize);
        if f != wd.f_mota5 { return false; }
        match g.emblem {
            PROOF_BRAVE => (x == 5 && y == 7) || (x == 6 && y == 6) || (x == 1 && y == 1) || (x == 6 && y == 1),
            PROOF_TYRANT => (x == 5 && y == 7) || (x == 7 && y == 7) || (x == 1 && y == 1) || (x == 11 && y == 1),
            _ => (x == 6 && y == 6) || (x == 7 && y == 7) || (x == 6 && y == 1) || (x == 11 && y == 1),
        }
    };

    let mut stage_progress: u8 = 0;
    let mut big_hits: Vec<(i32, String, i32, i32, u8)> = Vec::new();
    let mut last_poison_floor: usize = usize::MAX;

    // Main bitmask event loop — ZERO 2D grid searches!
    for _step in 0..2200 {
        // Poison-Immunity Chain-Slaughter!
        // In Xinxin Mota, Poison & Weak are mutually exclusive (!self.poison required to get Weak!).
        // Chain SAME-FLOOR mobs first to cut 2D grid poison-walking steps by ~75%, and keep >= 320 HP buffer!
        if s.poison {
            let mut best_chain: Option<(u16, i32, i32, i32, i32, usize, u8)> = None;
            if s.hp > 420 {
                for w in 0..NODE_WORDS {
                    let mut bits = s.frontier_node[w];
                    while bits != 0 {
                        let tz = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let nid = (w * 64 + tz) as u16;
                        if wrong_mota5(nid) { continue; }
                        let n = &wg.nodes[nid as usize];
                        let (nf, _, _) = unpack_cell(n.cell as usize);
                        if let NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } = n.kind {
                            let e = wd.enemies[eid as usize];
                            let is_pw_m = (e.sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0;
                            if !is_pw_m { continue; }
                            if e.not_bomb && s.ac < 150 { continue; }
                            let (d, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if d == UNBREAKABLE { continue; }
                            let walk_est = if nf == last_poison_floor { 35 } else { 95 };
                            let max_ok = if is_sage && s.proof_lv == 3 && d < -5000 { 0 }
                                else if s.def >= 1150 { ((mon + ex) * g.roi_thresh) / 10 + 180 }
                                else { 320 };
                            if d <= max_ok && (d as i64) + (walk_est as i64) + 320 < s.hp {
                                let sort_k = d + if nf == last_poison_floor { 0 } else { 180 };
                                if best_chain.map_or(true, |b| sort_k < b.1) {
                                    best_chain = Some((nid, sort_k, d, mon, ex, nf, door_tag));
                                }
                            }
                        }
                    }
                }
            }
            if let Some((nid, _, d, mon, ex, nf, door_tag)) = best_chain {
                let walk_hp = if nf == last_poison_floor { 35 } else { 95 };
                last_poison_floor = nf;
                s.hp -= (d + walk_hp) as i64;
                s.extra_steps_poison += walk_hp / 5;
                s.money += mon; s.exp += ex;
                s.aud_en_gold += mon; s.aud_en_exp += ex;
                if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                s.mark_node_opened(wg, nid, true);
                s.push(GraphAct::OpenNode(nid));
                continue;
            }
            last_poison_floor = usize::MAX;
            if !s.cure_poison_graph(wg) { return Err(10 + stage_progress); }
        }
        if s.weak {
            let _ = s.cure_weak_graph(wg);
        }

        // Dynamic phase tracker for clean stat budgeting
        let phase: u8 = if s.proof_lv == 0 { 1 }
            else if !s.has_shop(SHOP_B7F) { 2 }
            else if s.ac < 100 { 3 }     // before sword4
            else if !s.i337 { 4 }        // base18..base22 + 5 knives
            else { 5 };                  // endgame MOTA9/MOTA10/base24 -> Vamp!
        if phase > stage_progress { stage_progress = phase; }

        let sp_b18_now = s.is_node_frontier(wg.node_sp_b18);
        let sp_m7_now = s.is_node_frontier(wg.node_sp_mota7);
        let b25_now = s.is_node_frontier(wg.node_base25_portal);
        let m10_rd2 = wg.cell_to_node[pack_cell(wd.f_mota10, 6, 2)];
        let mota10_done = g.skip_mota10 || s.is_node_opened(m10_rd2);
        let ready_for_endgame = sp_b18_now && sp_m7_now && b25_now && s.i337 && s.ac >= 150 && mota10_done;
        let m10_esc_yd = wg.cell_to_node[pack_cell(wd.f_main10, 4, 7)];
        let m10_esc_top = wg.cell_to_node[pack_cell(wd.f_main10, 5, 2)];
        let trapped_main10 = s.is_reg_unlocked(wg.region_main10_drop) && !s.is_node_opened(m10_esc_top);

        // Dynamic Sage Lv3 Healing-Ladder Ceiling:
        // Scans both frontier AND remaining global mega-healers so Sage NEVER overshoots ATK past
        // soldier(560) -> magicDragon(668)/redKnight(677) -> whiteGhost(753) -> redSwordsman(770)
        // -> redGuard(860) -> E336(931)/poisonBat(950)/poisonZombie(951) -> darkKnight(1030)!
        let mut sage_atk_cap: i32 = 1198;
        let mut sage_need_def: i32 = 0;
        let mut sage_def_cap: i32 = 1503;
        let mut sage_has_soldier_fr = false;
        let mut sage_has_golden_now = false;
        if is_sage {
            let mut rem_cnt = [0u16; 10];
            for &(nid, eid, cap_e, e_atk) in &sage_healer_nodes {
                if s.is_node_opened(nid) { continue; }
                let idx = if eid == e_soldier { 0 }
                    else if eid == e_mdrag { 1 }
                    else if eid == e_rknight { 2 }
                    else if eid == e_wghost { 3 }
                    else if eid == e_rsword { 4 }
                    else if eid == e_rguard { 5 }
                    else if eid == e_e336 { 6 }
                    else if eid == e_pbat { 7 }
                    else if eid == e_pzomb { 8 }
                    else { 9 };
                rem_cnt[idx] += 1;
                if s.proof_lv == 3 && s.is_node_frontier(nid) && s.atk <= cap_e {
                    if eid == e_soldier { sage_has_soldier_fr = true; }
                    let dc_cap = e_atk + s.dc;
                    if s.def <= dc_cap {
                        if cap_e < sage_atk_cap {
                            sage_atk_cap = cap_e;
                            sage_need_def = e_atk;
                            sage_def_cap = dc_cap;
                        } else if cap_e == sage_atk_cap && dc_cap < sage_def_cap {
                            sage_need_def = e_atk;
                            sage_def_cap = dc_cap;
                        }
                    }
                    if s.def >= e_atk && s.def <= dc_cap {
                        let d = s.calc_enemy_dmg(wd, ce, eid as usize);
                        if d < -1500 && (wd.enemies[eid as usize].sp_mask & ((1u64 << 12) | (1u64 << 13))) == 0 {
                            sage_has_golden_now = true;
                        }
                    }
                }
            }
            // Enforce global ATK caps while major unharvested healer tiers remain across base10..base24!
            // (DEF cap is enforced per-frontier above so we NEVER stall LV/DEF on distant floors!)
            let tier_specs: [(usize, u16, i32, i32); 10] = [
                (0, 6, 560, 602),  // soldier
                (2, 5, 677, 737),  // redKnight
                (3, 2, 753, 802),  // whiteGhost (+68k x 28 = +1.66M!)
                (1, 1, 668, 891),  // magicDragon (+62k!)
                (4, 1, 770, 894),  // redSwordsman (+205k x 20 = +3.5M!!)
                (5, 3, 860, 651),  // redGuard
                (7, 1, 950, 971),  // poisonBat (+120k x 12 = +1.33M!!)
                (8, 1, 951, 1083), // poisonZombie (+75k x 10 = +720k!!)
                (9, 1, 1030, 1118),// darkKnight (+67k x 8 = +515k!!)
                (6, 1, 931, 1400), // E336 (+182k!)
            ];
            for &(ti, min_rem, cap_e, need_d) in &tier_specs {
                if rem_cnt[ti] >= min_rem && s.atk <= cap_e {
                    if cap_e < sage_atk_cap {
                        sage_atk_cap = cap_e;
                    }
                    if s.proof_lv == 3 && sage_need_def == 0 && s.def <= need_d + s.dc {
                        sage_need_def = need_d;
                    }
                    break;
                }
            }
        }

        // Step A: Execute ALL strictly-free / zero-cost / instant-trigger frontier actions in O(1)!
        let mut did_free = false;
        for w in 0..NODE_WORDS {
            let mut bits = s.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if wrong_mota5(nid) { continue; }
                if trapped_main10 && unpack_cell(wg.nodes[nid as usize].cell as usize).0 != wd.f_main10 { continue; }
                let kind = wg.nodes[nid as usize].kind;
                match kind {
                    NodeKind::Lava if s.shoes => {
                        s.mark_node_opened(wg, nid, true);
                        s.push(GraphAct::OpenNode(nid));
                        did_free = true;
                    }
                    NodeKind::SpecialDoor(tag) => {
                        let req = match tag { 1 => 4, 2 => 2, 3 => 2, 4 => 4, _ => 99 };
                        if s.door_cnt[tag as usize] >= req {
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                    }
                    NodeKind::Special(ev) => match ev {
                        SpecialEvent::Shop(sid) => {
                            let was_vis = s.has_shop(sid as usize);
                            s.shops_visited |= 1u8 << sid;
                            // main2 (6,2) thief: if pickaxe is owned, return it to unlock base1!
                            if sid == SHOP_KEY as u8 && s.pickaxe {
                                s.pickaxe = false;
                                s.unlock_region(wg, wg.start_node_base1);
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            } else if !was_vis {
                                // Keep main2 (6,2) in frontier until pickaxe is returned, and main15 for Sage Lv3!
                                if sid != SHOP_KEY as u8 && !(sid == SHOP_ACQ as u8 && g.emblem == PROOF_SAGE) {
                                    s.mark_node_opened(wg, nid, false);
                                }
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            // Sage Lv3 shares main15 (9,1) SHOP_ACQ
                            if sid == SHOP_ACQ as u8 && g.emblem == PROOF_SAGE && s.proof_lv == 2 && s.lv >= 35 {
                                s.proof_lv = 3;
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::NpcMain5FreePass => {
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcMain8Fly => {
                            s.fly = true;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcBase7Keydoors => {
                            s.kd += 10;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcAgi3 => {
                            s.agi += 3;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcBase17Flag10 => {
                            s.flag_10f_p1 = true;
                            s.mark_node_opened(wg, nid, false);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcBase18Flag10 if s.flag_10f_p1 => {
                            s.flag_10f = true;
                            s.mark_node_opened(wg, nid, false);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcMain4Hp if g.buy_m4_hp && s.money >= 15 => {
                            s.money -= 15; s.hp += 200;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcMain5Atk if g.buy_m5_atk && s.money >= 40 => {
                            s.money -= 40; s.atk += 4;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcBase16Amulet if g.buy_amulet && s.money >= 700 => {
                            s.money -= 700; s.amulet = true;
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::NpcMain14Appraise => {
                            if !s.npc13_talked {
                                s.npc13_talked = true;
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            } else if s.proof_item != 0 && s.proof_lv == 0 {
                                s.proof_type = s.proof_item;
                                s.proof_lv = 1;
                                match s.proof_type {
                                    PROOF_BRAVE => s.cri += 5,
                                    PROOF_TYRANT => { s.atk += 15; s.def += 15; }
                                    PROOF_SAGE => s.agi += 5,
                                    _ => {}
                                }
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::NpcBase2MagicKey => {
                            if s.base2_talked == 0 {
                                s.magic_key = true;
                                s.base2_talked = 1;
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            } else if s.base2_talked == 1 && s.proof_item != 0 {
                                s.base2_talked = 2;
                                s.unlock_region(wg, wg.region_base3);
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::PortalMain17Mota1 if s.magic_key && s.rk >= 1 => {
                            // main17 (3,1) is redDoor -> flower -> MOTA1
                            s.rk -= 1;
                            s.unlock_region(wg, wg.region_mota1);
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::PortalBase9Mota6 => {
                            // base9 (5,1) is walldoor3 (KeyDoor -> yellowDoor -> flower -> MOTA6)!
                            if s.ensure_kd(1) && s.ensure_yk(1) {
                                s.kd -= 1; s.yk -= 1;
                                s.unlock_region(wg, wg.region_mota6);
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::PortalBase17Mota7 => {
                            // For Sage: hold sword4 (+40 ATK) only if it would overshoot active soldier (560) tier!
                            let hold_s4 = is_sage && s.proof_lv == 3 && sage_has_soldier_fr && s.atk <= 560 && s.atk + wd.values.sword[3] > 560;
                            if !hold_s4 {
                                // base17 (11,11): sword4 (+40 ATK, +40 ac) + portal to MOTA7!
                                s.atk += wd.values.sword[3];
                                s.ac += 40;
                                s.unlock_region(wg, wg.region_mota7);
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::PortalBase22Mota9 if s.gk >= 1 => {
                            // base22 (11,1) is the 4th greenDoor -> MOTA9!
                            s.gk -= 1;
                            s.unlock_region(wg, wg.region_mota9);
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        SpecialEvent::PortalMain10Mota10 if !g.skip_mota10 && s.flag_10f && (!is_sage || s.ac >= 150) => {
                            // main10 (1,1) is a keyDoor -> flower -> MOTA10!
                            if s.ensure_kd(1) && s.ensure_yk(1) {
                                s.kd -= 1; s.yk -= 1;
                                s.unlock_region(wg, wg.region_mota10);
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::OneWayMain9To10 => {
                            // Drop into no-fly main10(2,7) once hero can fight straight out to main10(5,1) without shopping!
                            if s.fly && !s.poison && s.yk >= 1 && s.atk >= 76 && s.def >= 72 && s.hp >= 340 {
                                s.unlock_region(wg, wg.region_main10_drop);
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::UpgradeLv2(et) if et == g.emblem && s.proof_lv == 1 && s.lv >= 20 => {
                            if et == PROOF_BRAVE {
                                if s.money >= 500 {
                                    s.money -= 500; s.proof_lv = 2;
                                    s.mark_node_opened(wg, nid, false);
                                    s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            } else {
                                s.proof_lv = 2;
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::UpgradeLv3(et) if et == g.emblem && s.proof_lv == 2 && s.lv >= 35 => {
                            if et == PROOF_TYRANT {
                                if s.exp >= 100 {
                                    s.exp -= 100; s.proof_lv = 3;
                                    s.mark_node_opened(wg, nid, false);
                                    s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            } else {
                                s.proof_lv = 3;
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::EmblemPickup(et) if et == g.emblem => {
                            let d_bh = s.calc_enemy_dmg(wd, ce, e_bad_h);
                            if d_bh != UNBREAKABLE && (d_bh as i64) < s.hp - 10 {
                                s.proof_item = et;
                                s.hp -= d_bh as i64;
                                s.money += wd.enemies[e_bad_h].money;
                                s.exp += wd.enemies[e_bad_h].exp;
                                s.mark_node_opened(wg, nid, false);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        SpecialEvent::BossMain20Princess => {
                            let d_bp = s.calc_enemy_dmg(wd, ce, e_bad_p);
                            if d_bp != UNBREAKABLE && (d_bp as i64) < s.hp - 20 {
                                s.hp -= d_bp as i64;
                                s.money += wd.enemies[e_bad_p].money;
                                s.exp += wd.enemies[e_bad_p].exp;
                                s.pickaxe = true;
                                // main20 rewards spawned after badPrincess!
                                s.yk += 2; s.bk += 2;
                                s.hp += 6 * wd.values.red_potion as i64;
                                s.atk += 3 * wd.values.red_gem;
                                s.def += 3 * wd.values.blue_gem;
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        _ => {}
                    },
                    NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                        let e = wd.enemies[eid as usize];
                        if e.not_bomb { continue; }
                        // Never auto-fight weak enemies (save weakWine!)
                        if (e.sp_mask & (1u64 << 13)) != 0 { continue; }
                        // Always preserve steelRock for knifing until i337 is unlocked!
                        // For Sage: knife base20(4,8..10) (+6 RedKeys = $3000!) + base21(11,7) + base22(10,7); kill base22(11,9) at ATK>=891!
                        if eid == e_sr && !s.i337 {
                            let (sf, sx, sy) = unpack_cell(wg.nodes[nid as usize].cell as usize);
                            let is_std_sr = (sf == wd.f_base20 && sx == 4 && sy >= 8 && sy <= 10)
                                || (sf == wd.f_base21 && sx == 11 && sy == 7)
                                || (sf == wd.f_base22 && sx == 11 && sy == 9);
                            if s.kn > 0 && g.knife_mode == 0 && (!is_sage || is_std_sr) {
                                s.kn -= 1;
                                if s.kn == 0 { s.i337 = true; }
                                s.money += 1; s.exp += 1;
                                if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::KnifeNode(nid));
                                did_free = true;
                            }
                            continue;
                        }
                        // If we have knives and base25 portal is reached (or non-Sage cheap knife_mode==0), spend knives so we unlock i337!
                        // For Sage: ALWAYS save all 5 knives for the mandatory base20..base22 steelRocks until base25 is reached!
                        if s.kn > 0 && !s.i337 && (b25_now || (!is_sage && g.knife_mode == 0 && e.money <= 60)) && phase >= 4 {
                            s.kn -= 1;
                            if s.kn == 0 { s.i337 = true; }
                            s.money += 1; s.exp += 1;
                            if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::KnifeNode(nid));
                            did_free = true;
                            continue;
                        }
                        let (dmg, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                        let is_p_e = (e.sp_mask & (1u64 << 12)) != 0;
                        // For Sage: NEVER auto-kill future Lv3 mega-healers before proof_lv==3;
                        // once proof_lv==3, IMMEDIATELY auto-harvest golden peak heals (dmg < -1000 && def >= e.atk)!
                        if is_sage {
                            if s.proof_lv < 3 && e.def >= 550 { continue; }
                            if s.proof_lv == 3 && !is_p_e && dmg < -1000 && (s.def >= e.atk || s.atk > e.def) {
                                s.hp -= dmg as i64; // dmg < 0 => HEALS HP!
                                s.money += mon; s.exp += ex;
                                s.aud_en_gold += mon; s.aud_en_exp += ex;
                                if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                                continue;
                            }
                            if s.proof_lv == 3 && e.def >= 550 && s.atk <= e.def && s.def < e.atk {
                                continue; // hold until DEF reaches e.atk for full Sage Lv3 healing!
                            }
                        }
                        if dmg <= 0 && !is_p_e {
                            s.hp -= dmg as i64;
                            s.money += mon; s.exp += ex;
                            s.aud_en_gold += mon; s.aud_en_exp += ex;
                            if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                            s.mark_node_opened(wg, nid, true);
                            s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                    }
                    _ => {}
                }
            }
        }
        if did_free { continue; }

        // Step B: Smart Shop Buying (EXP -> B7F +3 LV up to Lv35 / max_b7f_lv_post35, then B7F +5 DEF; Gold -> exact stat curve!)
        let mut did_shop = false;
        let sh4_rd = wg.cell_to_node[pack_cell(wd.f_base15, 11, 4)];
        let sh4_done = !g.buy_shield4 || s.is_node_opened(sh4_rd);
        let need_rk_m9: i16 = if s.ac >= 150 { 0 } else { 2 };
        let need_rk_m10: i16 = if mota10_done { 0 } else { 2 };
        let reserve_rk: i16 = if phase <= 2 { g.sell_rk_early }
            else { (if !sh4_done { 3 } else { 0 }) + need_rk_m9 + need_rk_m10 };
        if !s.poison && !trapped_main10 {
            // Once keyAcquirer (main15) is visited, convert strictly surplus redKeys into immediate gold!
            if s.has_shop(SHOP_ACQ) && s.rk > reserve_rk && s.money < 240 && !ready_for_endgame {
                did_shop = s.shop_buy(SHOP_ACQ, 2);
            }
            let has_pw_b = s.has_frontier_kind(wg, NodeKind::PoisonWine);
            let has_doc_b = s.has_frontier_kind(wg, NodeKind::Special(SpecialEvent::NpcBase9Doctor));
            let doc_res = if !has_pw_b && has_doc_b { 100 } else { 0 };
            let exp_res = if g.emblem == PROOF_TYRANT && s.proof_lv == 2 && s.lv >= 35 { 100 } else { 0 };
            let key_res = if s.has_shop(SHOP_KEY) {
                if s.yk == 0 { 40 } else if s.yk == 1 { 20 } else { 0 }
            } else { 0 };
            let m10_res = if phase >= 5 && !g.skip_mota10 && s.flag_10f && !s.is_reg_unlocked(wg.region_mota10) && s.kd == 0 { 190 } else { 0 };
            let gold_res = key_res.max(doc_res).max(m10_res).max(
                if g.emblem == PROOF_BRAVE && s.proof_lv == 1 && s.lv >= 18 { 500 }
                else { 0 }
            );

            // EXP spending:
            if phase == 1 && s.has_shop(SHOP_7F) && s.lv < g.p1_max_lv && s.exp >= 70 {
                did_shop = s.shop_buy(SHOP_7F, 0);
            } else if s.has_shop(SHOP_B7F) {
                let atk_room = g.emblem == PROOF_TYRANT
                    || (if is_sage {
                        if s.ac >= 150 { s.atk + 10 <= 1052 && s.def + 10 <= 1503 }
                        else { s.atk + 10 <= sage_atk_cap.min(g.late_atk_cap) && (s.proof_lv < 3 || s.def < sage_need_def || s.def + 10 <= sage_def_cap) }
                    } else { s.atk < (if s.ac >= 150 { g.late_atk_cap + 50 } else { g.late_atk_cap }) });
                let want_lv = s.lv < 35 || (g.use_b7f_lv_post35 && atk_room && s.b7f_lv_post35 < g.max_b7f_lv_post35);
                if want_lv && s.exp >= 190 + exp_res {
                    if s.shop_buy(SHOP_B7F, 0) {
                        if s.lv > 35 { s.b7f_lv_post35 += 1; }
                        did_shop = true;
                    }
                } else if s.lv == 19 || s.lv == 34 {
                    if s.has_shop(SHOP_7F) && s.exp >= 70 + exp_res {
                        did_shop = s.shop_buy(SHOP_7F, 0);
                    }
                } else if s.lv >= 35 && !want_lv && s.def + 5 <= (if is_sage {
                    sage_def_cap.min(
                        if s.atk < 753 { 815 }
                        else if s.atk < 771 { 908 }
                        else if s.atk < 851 { 982 }
                        else if s.atk < 891 { 1094 }
                        else if s.ac < 150 { 1400 }
                        else { 1465 }
                    )
                } else { g.late_def_goal }) && s.exp >= 50 + exp_res {
                    did_shop = s.shop_buy(SHOP_B7F, 2);
                }
            }

            // Frontier-aware Marginal Stat Buyer: tests +ATK vs +DEF directly on actual blocking frontier enemies!
            // Respects Phase 5 late_atk_cap & late_def_goal so we build the exact DEF wall (1465..1506) cleanly!
            if !did_shop && (s.has_shop(SHOP_3F) || s.has_shop(SHOP_B5F)) {
                let hold_for_x4 = ready_for_endgame && s.atk >= 1052 && s.def >= g.late_def_goal.min(1345);
                // Check if MOTA9 E336 or MOTA10 blackMagician is ready to kill with 1-3 HP buys!
                let mut need_boss_hp = false;
                if phase == 5 && !hold_for_x4 && s.atk >= 950 && s.hp < 4200 {
                    for w in 0..NODE_WORDS {
                        let mut bits = s.frontier_node[w];
                        while bits != 0 {
                            let tz = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let nid = (w * 64 + tz) as u16;
                            let (nf, _, _) = unpack_cell(wg.nodes[nid as usize].cell as usize);
                            if nf == wd.f_mota9 || (nf == wd.f_mota10 && (g.mota10_before_mota9 || s.ac >= 150)) {
                                if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                                    let d = s.calc_enemy_dmg(wd, ce, eid as usize);
                                    if d != UNBREAKABLE && d < 3800 && (d as i64) >= s.hp - 250 {
                                        need_boss_hp = true;
                                    }
                                }
                            }
                        }
                    }
                }
                if need_boss_hp {
                    did_shop = s.buy_stat_cheapest(0, gold_res);
                    if did_shop { s.hp_by_phase[5] += 1; }
                } else if phase == 1 && s.hp < g.p1_hp_min as i64 && s.def < 165 {
                    did_shop = s.buy_stat_cheapest(0, gold_res);
                    if did_shop { s.hp_by_phase[1] += 1; }
                } else if phase == 5 && !b25_now && s.ac >= 150 && mota10_done && s.hp < 1020 {
                    // Only ensure enough HP to cross base24's 9 lava tiles (900 HP) right before base25!
                    did_shop = s.buy_stat_cheapest(0, gold_res);
                    if did_shop { s.hp_by_phase[4] += 1; }
                } else if phase >= 2 && !hold_for_x4 && s.hp < 260 {
                    did_shop = s.buy_stat_cheapest(0, gold_res);
                    if did_shop { s.hp_by_phase[phase as usize] += 1; }
                } else if !hold_for_x4 {
                    let a_cap_raw = match phase {
                        1 => g.p1_atk_target,
                        2 => if is_sage { 340 } else { 380 },
                        3 => g.pre_b14_atk,
                        4 => if s.proof_lv >= 3 { g.late_atk_cap } else { g.pre_b18_atk },
                        _ => if s.ac >= 150 { (g.late_atk_cap + 50).max(1052) } else { g.late_atk_cap },
                    };
                    let a_cap = if is_sage && s.proof_lv == 3 {
                        if s.ac >= 150 { 1052 } else { a_cap_raw.min(sage_atk_cap) }
                    } else {
                        a_cap_raw
                    };
                    let d_cap_raw = match phase {
                        1 => g.p1_def_target,
                        2 => 440,
                        3 => g.pre_b14_def,
                        4 => if is_sage && s.proof_lv >= 3 {
                            if s.atk < 753 { 815 }
                            else if s.atk < 771 { 908 }
                            else if s.atk < 851 { 982 }
                            else if s.atk < 891 { 1094 }
                            else { 1300 }
                        } else if s.proof_lv >= 3 {
                            g.pre_b18_def.max(sage_need_def).min(g.late_def_goal)
                        } else {
                            g.pre_b18_def.min(g.late_def_goal)
                        },
                        _ => if is_sage {
                            if s.atk < 753 { 815 }
                            else if s.atk < 771 { 908 }
                            else if s.atk < 851 { 982 }
                            else if s.atk < 891 { 1094 }
                            else if s.ac < 150 { 1260 }
                            else { 1300 }
                        } else {
                            g.late_def_goal
                        },
                    };
                    let d_cap = if is_sage && s.proof_lv == 3 {
                        d_cap_raw.min(sage_def_cap)
                    } else {
                        d_cap_raw
                    };
                    // Check if Sage has ANY frontier healer that needs more ATK just to deal 1 dmg/hit (s.atk + s.ac < e.def)!
                    let mut sage_need_atk_break = false;
                    if is_sage && s.proof_lv == 3 {
                        let mut any_breakable_fr = false;
                        let mut any_unbreak_fr = false;
                        for w in 0..NODE_WORDS {
                            let mut bits = s.frontier_node[w];
                            while bits != 0 {
                                let tz = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                let nid = (w * 64 + tz) as u16;
                                if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                                    if eid == e_sr && s.kn > 0 { continue; }
                                    let d = s.calc_enemy_dmg(wd, ce, eid as usize);
                                    if d == UNBREAKABLE { any_unbreak_fr = true; }
                                    else if d <= 2000 { any_breakable_fr = true; }
                                }
                            }
                        }
                        if any_unbreak_fr && !any_breakable_fr {
                            sage_need_atk_break = true;
                        }
                    }
                    // For Sage Lv3: respect exact (e.atk <= DEF <= e.atk + dc) healing ceiling!
                    if is_sage && s.proof_lv == 3 && (sage_need_atk_break || (s.ac >= 150 && s.atk < 1052)) {
                        did_shop = s.buy_stat_cheapest(1, gold_res);
                    } else if is_sage && s.proof_lv == 3 && sage_need_def > 0 && s.def < sage_need_def.min(d_cap) {
                        // Buy +3 DEF at 3F if +6 DEF at B5F would overshoot sage_def_cap!
                        if s.def + 6 > sage_def_cap && s.has_shop(SHOP_3F) && s.money >= 20 + s.t3 + gold_res {
                            did_shop = s.shop_buy(SHOP_3F, 2);
                        } else {
                            did_shop = s.buy_stat_cheapest(2, gold_res);
                        }
                    } else if s.atk < a_cap || (s.def + 3 <= d_cap && (!is_sage || s.proof_lv < 3 || s.def < sage_need_def)) {
                        // Collect up to 8 frontier enemies (always prioritizing bosses + cheapest non-zero blockers!)
                        let mut f_en: [(usize, i32); 8] = [(0, i32::MAX); 8];
                        let mut nf = 0usize;
                        let mut min_fr_dmg = i32::MAX;
                        for w in 0..NODE_WORDS {
                            let mut bits = s.frontier_node[w];
                            while bits != 0 {
                                let tz = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                let nid = (w * 64 + tz) as u16;
                                if wrong_mota5(nid) { continue; }
                                if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                                    let eu = eid as usize;
                                    let d = s.calc_enemy_dmg(wd, ce, eu);
                                    if d == 0 { continue; }
                                    let is_boss = wd.enemies[eu].not_bomb;
                                    if !is_boss && (wd.enemies[eu].sp_mask & (1u64 << 13)) == 0 && d < min_fr_dmg {
                                        min_fr_dmg = d;
                                    }
                                    let sort_k = if is_boss { 0 } else { d };
                                    if nf < 8 {
                                        f_en[nf] = (eu, sort_k);
                                        nf += 1;
                                    } else {
                                        let mut worst_i = 0;
                                        for j in 1..8 { if f_en[j].1 > f_en[worst_i].1 { worst_i = j; } }
                                        if sort_k < f_en[worst_i].1 { f_en[worst_i] = (eu, sort_k); }
                                    }
                                }
                            }
                        }

                        // Only buy HP mid-game if ALL non-weak frontier enemies are strictly lethal (>= s.hp - 30)!
                        let need_hp_break = nf > 0 && min_fr_dmg != UNBREAKABLE && min_fr_dmg != i32::MAX
                            && ((min_fr_dmg as i64) >= s.hp - 30)
                            && (if phase == 1 { s.hp < 2000 } else { s.hp < 2800 });

                        let eval_fr = |st: &GraphState, ce: &mut CombatEngine| -> i64 {
                            let mut tot = 0i64;
                            for i in 0..nf {
                                let eu = f_en[i].0;
                                let e = &wd.enemies[eu];
                                let d = st.calc_enemy_dmg(wd, ce, eu);
                                let wt: i64 = if e.not_bomb { 4 } else { 1 };
                                if d == UNBREAKABLE {
                                    let gap = (e.def + 1 - st.atk).max(1) as i64;
                                    tot += wt * (50_000 + gap * 800);
                                } else if d > 200 && st.atk <= e.def && !has_special(e.sp_mask, 3) && !has_special(e.sp_mask, 31) {
                                    let gap = (e.def + 1 - st.atk) as i64;
                                    tot += wt * ((d.min(2500) as i64) + gap * 800);
                                } else {
                                    tot += wt * (d.max(0) as i64);
                                }
                            }
                            tot
                        };

                        let ch = if need_hp_break {
                            let best_e = f_en[..nf].iter().min_by_key(|x| s.calc_enemy_dmg(wd, ce, x.0)).unwrap().0;
                            let cur_d = s.calc_enemy_dmg(wd, ce, best_e);
                            let step_st = if s.has_shop(SHOP_B5F) { 6 } else { 3 };
                            let step_hp = if s.has_shop(SHOP_B5F) { 800 } else { 500 };
                            s.atk += step_st; let da = cur_d.saturating_sub(s.calc_enemy_dmg(wd, ce, best_e)); s.atk -= step_st;
                            s.def += step_st; let dd = cur_d.saturating_sub(s.calc_enemy_dmg(wd, ce, best_e)); s.def -= step_st;
                            if step_hp >= da && step_hp >= dd { 0 } else if da >= dd && (!is_sage || s.atk + step_st <= a_cap) { 1 } else { 2 }
                        } else if phase == 5 && s.ac < 150 && s.atk < (if is_sage { 931 } else { 965 }) && s.atk < a_cap {
                            // Break E336 (def=930) & blackMagician (def=920) & steelRock (A+ac>990)!
                            1
                        } else if phase == 5 && s.ac >= 150 && s.atk < 1052 {
                            // Guarantee A + ac > 1200 so Vamp (def=1200) is ALWAYS breakable!
                            1
                        } else if s.atk >= a_cap {
                            2
                        } else if is_sage && s.proof_lv == 3 && s.def < d_cap && !sage_need_atk_break && s.atk + s.ac >= sage_atk_cap {
                            // Sage already deals 1 dmg/hit to current tier -> buy DEF ONLY!
                            2
                        } else if s.def >= d_cap {
                            1
                        } else if phase == 1 && s.atk < 58 && f_en[..nf].iter().any(|&(eu, _)| wd.enemies[eu].def >= s.atk) {
                            1
                        } else if nf > 0 {
                            let econ_atk_shift: i32 = if let Some(ref pctx) = policy {
                                if let Some(nn) = pctx.nn {
                                    let ex = [
                                        phase as f32 / 5.0,
                                        (s.lv as f32 / 80.0).min(1.5),
                                        (s.atk as f32 / 1400.0).min(1.5),
                                        (s.def as f32 / 1400.0).min(1.5),
                                        (s.hp as f32 / (s.hp as f32 + 3000.0)).clamp(0.0, 1.0),
                                        (s.money as f32 / (s.money as f32 + 3000.0)).clamp(0.0, 1.0),
                                        (s.exp as f32 / (s.exp as f32 + 800.0)).clamp(0.0, 1.0),
                                        (s.t3 as f32 / 180.0).min(1.5),
                                        (s.tb as f32 / 180.0).min(1.5),
                                        s.proof_lv as f32 / 3.0,
                                    ];
                                    (nn.eval_econ(&ex)[0] * 28.0) as i32
                                } else { 0 }
                            } else { 0 };
                            let eff_w_a = (if phase == 1 { 56 } else { g.atk_weight_mid } + econ_atk_shift).clamp(5, 95);
                            let base_v = eval_fr(&s, ce);
                            s.atk += 6;
                            let gain_a = (base_v - eval_fr(&s, ce)) * eff_w_a as i64;
                            s.atk -= 6;
                            s.def += 6;
                            let gain_d = (base_v - eval_fr(&s, ce)) * (100 - eff_w_a) as i64;
                            s.def -= 6;
                            if gain_a > gain_d { 1 }
                            else if gain_d > gain_a { 2 }
                            else if s.atk <= s.def + (if phase == 1 { 15 } else { 0 }) { 1 } else { 2 }
                        } else if s.atk <= s.def + (if phase == 1 { 15 } else { 0 }) { 1 } else { 2 };

                        did_shop = s.buy_stat_cheapest(ch, gold_res);
                        if did_shop && ch == 0 { s.hp_by_phase[0] += 1; }
                    }
                }
            }
        }
        if did_shop { continue; }

        // Step C: Check if Phase 5 Endgame is READY (all mandatory quests done, base24 portal reached, door_b18==4, I337==1)!
        let b25_avail = b25_now;

        // Step D: Pick BEST non-free frontier action (Doors, KeyDoors, Profitable Enemies, Bosses, Knives, Lava)!
        // Supports Item-Milestone Unlock-ROI Rush + Neural NodeMLP/EconMLP + Monte Carlo NRPA Softmax Sampling!
        let mut best_score: i64 = i64::MIN;
        let mut best_act: Option<(u16, bool)> = None; // (nid, use_knife)
        let mut top_k: [(u16, bool, i64); 8] = [(0, false, i64::MIN); 8];
        let mut n_top: usize = 0;

        let econ_ctrl: [f32; 4] = if let Some(ref pctx) = policy {
            if let Some(nn) = pctx.nn {
                let ex: [f32; ECON_IN] = [
                    phase as f32 / 5.0,
                    (s.lv as f32 / 80.0).min(1.5),
                    (s.atk as f32 / 1400.0).min(1.5),
                    (s.def as f32 / 1400.0).min(1.5),
                    (s.hp as f32 / (s.hp as f32 + 3000.0)).clamp(0.0, 1.0),
                    (s.money as f32 / (s.money as f32 + 3000.0)).clamp(0.0, 1.0),
                    (s.exp as f32 / (s.exp as f32 + 800.0)).clamp(0.0, 1.0),
                    (s.t3 as f32 / 180.0).min(1.5),
                    (s.tb as f32 / 180.0).min(1.5),
                    s.proof_lv as f32 / 3.0,
                ];
                nn.eval_econ(&ex)
            } else { [0.0; 4] }
        } else { [0.0; 4] };
        let eff_roi_thresh = (g.roi_thresh + (econ_ctrl[3] * 12.0) as i32).clamp(3, 65);

        // Precompute live remaining HP unlock cost for each uncollected ItemMilestone (O(1) — ~15 milestones!)
        let mut ms_active = [false; 32];
        let mut ms_rem_dmg = [0i32; 32];
        let mut ms_val = [0i32; 32];
        if policy.is_some() {
            for (mi, ms) in wg.milestones.iter().enumerate() {
                if mi >= 32 { break; }
                let collected = if ms.target_node != u16::MAX {
                    s.is_node_opened(ms.target_node)
                } else {
                    s.is_reg_unlocked(ms.target_region)
                };
                if collected { continue; }
                let mut tot_d: i64 = 0;
                let mut unbreak = false;
                for &bnid in &ms.local_blockers {
                    if s.is_node_opened(bnid) { continue; }
                    match wg.nodes[bnid as usize].kind {
                        NodeKind::Enemy { eid, rebirth1, rebirth2, .. } => {
                            let (d, _, _) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if d == UNBREAKABLE { unbreak = true; break; }
                            tot_d += d as i64;
                        }
                        NodeKind::Lava => {
                            if !s.shoes { tot_d += wd.values.lava_damage as i64; }
                        }
                        _ => {}
                    }
                }
                if !unbreak {
                    ms_active[mi] = true;
                    ms_rem_dmg[mi] = tot_d.min(100_000) as i32;
                    ms_val[mi] = ms.gold_val;
                }
            }
        }

        let has_pw = s.has_frontier_kind(wg, NodeKind::PoisonWine);
        let ww_cnt = s.count_frontier_kind(wg, NodeKind::WeakWine);
        let has_ww = ww_cnt > 0;
        let has_doc = s.has_frontier_kind(wg, NodeKind::Special(SpecialEvent::NpcBase9Doctor));

        let mut push_cand = |nid: u16, is_kn: bool, mut sc: i64, live_dmg: i32, en_mon: i32, en_ex: i32| {
            let n = &wg.nodes[nid as usize];
            let mut m_best_val = 0i32;
            let mut m_best_dmg = 100_000i32;
            if let Some(ref pctx) = policy {
                // Live Item-Milestone AND/OR Rush bonus (e.g. shield1 main12 4x redBat, shield2 main17!)
                let mut mmask = n.milestone_mask;
                while mmask != 0 {
                    let mi = mmask.trailing_zeros() as usize;
                    mmask &= mmask - 1;
                    if mi < wg.milestones.len() && ms_active[mi] {
                        let ms = &wg.milestones[mi];
                        let rem_d = ms_rem_dmg[mi];
                        if ms_val[mi] > m_best_val {
                            m_best_val = ms_val[mi];
                            m_best_dmg = rem_d;
                        }
                        let rush_mult = if ms.is_shield {
                            0.35 + 0.35 * econ_ctrl[1]
                        } else if ms.is_sword {
                            0.45 + 0.35 * econ_ctrl[2]
                        } else {
                            0.25
                        };
                        let max_rush_dmg = ((ms.gold_val as f32) * rush_mult).max(20.0) as i32;
                        if rem_d <= max_rush_dmg && (rem_d as i64) + 120 < s.hp {
                            sc += 18_000 + ((ms.gold_val - rem_d * 2).clamp(0, 2000) as i64) * 5;
                        }
                    }
                }
                // Neural NodeMLP evaluation!
                if let Some(nn) = pctx.nn {
                    let dom_v = if n.dom_regions > 0 { n.dom_loot.approx_gold_value() } else { 200 };
                    let is_en = matches!(n.kind, NodeKind::Enemy { .. });
                    let is_dr = matches!(n.kind, NodeKind::YellowDoor | NodeKind::BlueDoor | NodeKind::RedDoor | NodeKind::KeyDoor | NodeKind::GreenDoor);
                    let is_pw = match n.kind {
                        NodeKind::Enemy { eid, .. } => (wd.enemies[eid as usize].sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0,
                        _ => false,
                    };
                    let signed_dmg_feat = if live_dmg >= 0 {
                        ((1.0 + live_dmg as f32).ln()) * 0.12
                    } else {
                        -((1.0 + (-live_dmg) as f32).ln()) * 0.15
                    };
                    let feat: [f32; NODE_IN] = [
                        signed_dmg_feat,
                        (live_dmg.max(0) as f32 / (s.hp.max(1) as f32)).min(2.0),
                        ((en_mon + en_ex * 2) as f32 / (live_dmg.max(0) as f32 + 25.0)).min(4.0),
                        (dom_v as f32 / 1500.0).min(3.0),
                        ((dom_v - n.dom_door_cost) as f32 / 1500.0).clamp(-2.0, 3.0),
                        if n.on_main_spine { 1.0 } else { 0.0 },
                        if n.on_shop_spine { 1.0 } else { 0.0 },
                        if is_dr { 1.0 } else { 0.0 },
                        if is_en { 1.0 } else { 0.0 },
                        if is_pw { 1.0 } else { 0.0 },
                        (m_best_val as f32 / 2000.0).min(2.5),
                        if m_best_val > 0 { ((1.0 + m_best_dmg.max(0) as f32).ln()) * 0.12 } else { 0.0 },
                        phase as f32 / 5.0,
                        (s.hp as f32 / (s.hp as f32 + 2000.0)).clamp(0.0, 1.0),
                        s.atk as f32 / ((s.atk + s.def).max(1) as f32),
                        if s.rk > reserve_rk { 1.0 } else { 0.0 },
                    ];
                    sc += nn.eval_node(&feat);
                }
            }
            if sc > best_score {
                best_score = sc;
                best_act = Some((nid, is_kn));
            }
            if n_top < 8 {
                top_k[n_top] = (nid, is_kn, sc);
                n_top += 1;
            } else {
                let mut wi = 0;
                for j in 1..8 { if top_k[j].2 < top_k[wi].2 { wi = j; } }
                if sc > top_k[wi].2 { top_k[wi] = (nid, is_kn, sc); }
            }
        };

        for w in 0..NODE_WORDS {
            let mut bits = s.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if wrong_mota5(nid) { continue; }
                let n = &wg.nodes[nid as usize];
                let (nf, nx, ny) = unpack_cell(n.cell as usize);
                if trapped_main10 && nf != wd.f_main10 { continue; }

                let unlocks_new = n.adj_regions.iter().any(|&r| !wg.regions[r as usize].pruned && !s.is_reg_unlocked(r))
                    || n.adj_nodes.iter().any(|&on| !wg.nodes[on as usize].pruned && !s.is_node_opened(on) && !s.is_node_frontier(on));
                let is_prog = n.on_main_spine || n.dom_has_key_event || n.dom_shops != 0 || n.dom_regions >= 8;
                let dom_val = if n.dom_regions > 0 { n.dom_loot.approx_gold_value() }
                    else if n.is_leaf_branch { n.subtree_loot.approx_gold_value() }
                    else { 220 };

                match n.kind {
                    NodeKind::SuperPotion | NodeKind::PoisonWine | NodeKind::WeakWine | NodeKind::SpecialDoor(_) | NodeKind::Special(_) => {
                        // Special endgame / wines handled explicitly!
                        continue;
                    }
                    NodeKind::YellowDoor => {
                        if !unlocks_new { continue; }
                        if trapped_main10 && nid == m10_esc_yd && s.yk > 0 {
                            push_cand(nid, false, 1_800_000, 0, 0, 0);
                            continue;
                        }
                        if s.yk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 20) {
                            let cost = if n.dom_regions > 0 { n.dom_door_cost.max(20) } else if s.yk > 0 { 15 } else { 25 };
                            // Before keyShop is visited, reserve keys for MAIN-SPINE progression (main6 -> main15)!
                            if !s.has_shop(SHOP_KEY) && s.yk <= 2 && !n.on_main_spine && n.dom_loot.yk == 0 && n.dom_loot.rk == 0 {
                                continue;
                            }
                            let ok_yd = is_prog || n.dom_regions == 0 || dom_val >= cost;
                            if ok_yd {
                                let prog_bonus: i64 = if n.on_main_spine { 150_000 }
                                    else if is_prog { 110_000 + (n.dom_regions as i64).min(200) * 50 }
                                    else if n.dom_loot.rk > 0 { 95_000 }
                                    else if n.dom_loot.yk > 0 { 50_000 }
                                    else if n.dom_regions == 0 { 10_000 }
                                    else { 0 };
                                let sc = 860_000 + prog_bonus + (dom_val - cost).clamp(-500, 3000) as i64 * 10
                                    + if is_sage && n.dom_loot.agi > 0 { 85_000 } else { 0 };
                                push_cand(nid, false, sc, 0, 0, 0);
                            }
                        }
                    }
                    NodeKind::BlueDoor => {
                        if !unlocks_new { continue; }
                        if s.bk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 80) {
                            let cost = if n.dom_regions > 0 { n.dom_door_cost.max(80) } else { 85 };
                            // Before keyShop is visited, reserve BlueKeys for MAIN-SPINE unless unlocking +BK/+RK or rescuing yk==0!
                            if !s.has_shop(SHOP_KEY) && s.bk <= 2 && !n.on_main_spine && n.dom_loot.bk == 0 && n.dom_loot.rk == 0 && !(s.yk == 0 && n.dom_loot.yk > 0) {
                                continue;
                            }
                            let ok_bd = is_prog || n.dom_regions == 0 || dom_val >= cost;
                            if ok_bd {
                                let prog_bonus: i64 = if n.on_main_spine { 150_000 }
                                    else if is_prog { 100_000 }
                                    else if n.dom_loot.rk > 0 || n.dom_loot.gk > 0 { 80_000 }
                                    else { 0 };
                                let sc = 840_000 + prog_bonus + (dom_val - cost).clamp(-500, 3000) as i64 * 10
                                    + if is_sage && n.dom_loot.agi > 0 { 85_000 } else { 0 };
                                push_cand(nid, false, sc, 0, 0, 0);
                            }
                        }
                    }
                    NodeKind::RedDoor => {
                        if !unlocks_new || s.rk < 1 { continue; }
                        let is_mota9 = nf == wd.f_mota9;
                        let is_mota10 = nf == wd.f_mota10;
                        let is_sh4 = nf == wd.f_base15 && nx >= 10 && ny >= 4 && ny <= 5;
                        let is_shoes = nf == wd.f_base15 && nx <= 4 && ny >= 4 && ny <= 5;
                        let is_m6_def = nf == wd.f_mota6 && nx == 4 && ny == 7;
                        let is_m6_atk = nf == wd.f_mota6 && nx == 8 && ny == 7;
                        let is_b14_r = nf == wd.f_base14 && nx == 2 && ny == 9; // +1 AGI + Brave Lv3!

                        // Pure dominator-tree decision: progression redDoors OR subtrees worth > $500!
                        let is_p1_essential = is_prog || (nf == wd.f_main2) || (nf == wd.f_main12 && nx == 11 && ny == 7);
                        let allow = if phase == 1 && !is_p1_essential {
                            false
                        } else if is_mota9 {
                            s.rk >= 2 || ny == 2
                        } else if is_mota10 {
                            !g.skip_mota10 && (s.rk >= 2 || ny == 2)
                        } else if is_sh4 {
                            g.buy_shield4 && (!is_sage || s.atk >= 890) && (s.rk >= 3 || nx == 11)
                        } else if is_shoes {
                            g.buy_shoes && (s.rk >= 3 + reserve_rk || nx == 3)
                        } else if is_m6_def {
                            g.open_mota6_def && s.rk > reserve_rk
                        } else if is_m6_atk {
                            g.open_mota6_atk && s.rk > reserve_rk
                        } else if is_b14_r {
                            g.emblem == PROOF_BRAVE || is_sage || s.rk > reserve_rk
                        } else if is_sage && n.dom_loot.agi > 0 {
                            true
                        } else if is_prog || n.dom_regions == 0 {
                            true
                        } else {
                            // Dominated leaf redDoor: open ONLY if subtree reward > $520 (auto-skips MOTA6 10,5 +1200HP $400!)
                            dom_val > 520 && (s.rk > reserve_rk || n.dom_loot.kn > 0 || n.dom_loot.ac > 0 || n.dom_loot.dc < 0)
                        };
                        if allow {
                            let mut prio = if is_mota9 || is_mota10 || is_prog { 970_000 } else { 880_000 } + dom_val.min(5000) as i64;
                            if is_sage && s.proof_lv == 3 {
                                if n.dom_loot.agi > 0 { prio += 45_000; }
                                if is_mota9 && sage_atk_cap < 1030 && ny == 2 {
                                    prio -= 400_000; // hold sword5 pickup (+50 ATK) until lower Sage healing tiers finish!
                                } else if n.dom_loot.atk > 0 && s.atk + n.dom_loot.atk > sage_atk_cap {
                                    prio -= 320_000; // don't overshoot active Sage Lv3 ATK ceiling!
                                }
                            }
                            push_cand(nid, false, prio, 0, 0, 0);
                        }
                    }
                    NodeKind::GreenDoor => {
                        if !unlocks_new { continue; }
                        // base22 col 11 has 4 greenDoors -> only open when we have all 4 greenKeys (or already started)!
                        if s.gk >= 1 && (s.gk >= 4 || ny < 4) {
                            let sc = 940_000 - (ny as i64) * 100;
                            push_cand(nid, false, sc, 0, 0, 0);
                        }
                    }
                    NodeKind::KeyDoor => {
                        if !unlocks_new { continue; }
                        let is_m10_col = nf == wd.f_main10 && nx <= 2 && ny <= 6;
                        if is_m10_col && (g.skip_mota10 || !s.flag_10f || s.rk < 2 || phase < 5) {
                            continue;
                        }
                        if s.kd > 0 || (s.has_shop(SHOP_DOOR) && s.money >= 170) {
                            if s.yk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 20) {
                                // Use exact Dominator Series-Cost! Auto-skips base24(2..5,11) ($680 vs $663) & base21(1..2,7..9) ($680 vs $203) & base20 ($170 vs $70)!
                                let series_cost = if n.dom_regions > 0 { n.dom_door_cost.max(170) } else { 170 };
                                // If we still have free KeyDoors from base7 (+10), marginal cost is $20 (only YK) instead of $170!
                                let eff_cost = if s.kd > 0 && series_cost <= 170 { 40 } else { series_cost };
                                let ok_kd = is_m10_col || is_prog || (n.dom_regions > 0 && dom_val >= eff_cost);
                                if ok_kd {
                                    let sc = if is_m10_col { 870_000 } else if is_prog { 850_000 } else { 780_000 + (dom_val - eff_cost).clamp(-200, 3000) as i64 * 5 };
                                    push_cand(nid, false, sc, 0, 0, 0);
                                }
                            }
                        }
                    }
                    NodeKind::Lava => {
                        if !unlocks_new { continue; }
                        let lc = if s.shoes { 0 } else { wd.values.lava_damage };
                        if nf == wd.f_base24 {
                            // Clear MOTA9 (sword5) & MOTA10 (shield5) BEFORE walking base24's 9 lava tiles to base25!
                            let m9_wait = s.ac < 150 && s.is_reg_unlocked(wg.region_mota9);
                            let m10_wait = !mota10_done && s.is_reg_unlocked(wg.region_mota10);
                            if s.hp > 150 && !m9_wait && !m10_wait {
                                push_cand(nid, false, 830_000, lc, 0, 0);
                            }
                        } else if n.on_main_spine && s.hp > 280 {
                            // Cross spine lava (e.g. base15(3..5,1) -> shield4!) cleanly!
                            push_cand(nid, false, 825_000, lc, 0, 0);
                        } else if s.hp > 280 && phase <= 3 {
                            push_cand(nid, false, 760_000, lc, 0, 0);
                        } else if s.hp > 260 {
                            push_cand(nid, false, 650_000, lc, 0, 0);
                        }
                    }
                    NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                        let e = wd.enemies[eid as usize];
                        let is_weak_m = (e.sp_mask & (1u64 << 13)) != 0;
                        let is_pois_m = (e.sp_mask & (1u64 << 12)) != 0;
                        let (dmg, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);

                        // Knife option! (0 damage, converts into greenSlime!)
                        if s.kn > 0 && !e.not_bomb {
                            let is_std_sr = eid == e_sr && ((nf == wd.f_base20 && nx == 4 && ny >= 8 && ny <= 10)
                                || (nf == wd.f_base21 && nx == 11 && ny == 7)
                                || (nf == wd.f_base22 && (if is_sage { nx == 11 && ny == 9 } else { (nx == 10 && ny == 7) || (nx == 11 && ny == 9) })));
                            if is_std_sr && (g.knife_mode == 0 || dmg == UNBREAKABLE || dmg > 100) {
                                push_cand(nid, true, 955_000, 0, 1, 1);
                            } else if g.knife_mode == 1 && (dmg == UNBREAKABLE || dmg > 900 || is_weak_m) && phase >= 4 {
                                let sc = 910_000 + (if dmg == UNBREAKABLE { 5000 } else { dmg.min(10000) }) as i64;
                                push_cand(nid, true, sc, 0, 1, 1);
                            }
                        }

                        if dmg == UNBREAKABLE { continue; }
                        // Keep safe HP margin after fight (extra margin for poison walking!)
                        let safe_hp = if is_pois_m { 85 } else { 15 };
                        if (dmg as i64) >= s.hp - safe_hp { continue; } // never suicide!
                        if is_pois_m && !has_pw && !(has_doc && s.money >= 100) { continue; }
                        if is_weak_m && !has_ww { continue; }

                        // Check if this enemy is a progression blocker (not a dead-end leaf with empty loot)
                        let unlocks_new = n.adj_regions.iter().any(|&r| !wg.regions[r as usize].pruned && !s.is_reg_unlocked(r))
                            || n.adj_nodes.iter().any(|&on| !wg.nodes[on as usize].pruned && !s.is_node_opened(on));

                        // Respect ROI on dead-end optional enemies (never take negative-HP optional fights!)
                        let val_hp = ((mon + ex) * eff_roi_thresh) / 10 + if n.is_leaf_branch { n.subtree_loot.approx_gold_value() * 3 } else { 0 };
                        let is_boss = e.not_bomb || door_tag > 0;
                        if !unlocks_new && !is_boss && dmg > val_hp {
                            continue;
                        }
                        // Allow farming late-game poisonSkeletons cleanly via Poison-Immunity or spare WeakWines!
                        let is_b24_weak = nf == wd.f_base24;
                        let is_b20_rk_ps = nf == wd.f_base20 && (nx == 3 || nx == 5) && ny >= 8 && ny <= 10;
                        if is_weak_m && !is_b24_weak && !e.not_bomb {
                            if !b25_avail && ww_cnt <= 3 && !is_b20_rk_ps { continue; }
                            if !b25_avail && !unlocks_new && !is_b20_rk_ps { continue; }
                        }
                        if is_pois_m && !s.has_shop(SHOP_B5F) && dmg > 300 {
                            continue;
                        }

                        // Priority score: ALWAYS fight cheapest-damage enemies first so stats snowball cleanly!
                        // For Sage Lv3: negative damage = MASSIVE HEALING! Harvest golden-window healers first,
                        // and defer mega-healers whose DEF threshold hasn't been reached yet!
                        let mut sc: i64 = if is_sage && dmg < 0 {
                            let heal = (-dmg) as i64;
                            let cap_e = if eid == e_e336 { 931 } else { e.def };
                            if s.proof_lv == 3 && s.atk <= cap_e && s.def >= e.atk {
                                960_000 + heal.min(300_000) * 3
                            } else if s.proof_lv == 3 && e.def >= 550 && s.atk <= cap_e && s.def < e.atk {
                                420_000 + heal.min(200_000) // hold until DEF >= e.atk!
                            } else if s.proof_lv < 3 && e.def >= 550 {
                                450_000 // hold for Sage Lv3!
                            } else {
                                710_000 + heal.min(100_000) * 2 + ((mon + ex * 2) as i64) * 5
                            }
                        } else {
                            let mut base_sc = 700_000 - (dmg as i64) * 20 + ((mon + ex * 2) as i64) * 5;
                            if is_sage && e.def >= 550 && (s.proof_lv < 3 || (s.atk <= e.def && s.def < e.atk)) {
                                base_sc -= 260_000;
                            }
                            base_sc
                        };
                        if unlocks_new { sc += 600; }
                        if n.on_shop_spine { sc += 1_600; }
                        if n.on_main_spine { sc += 800; }
                        if door_tag == 4 && phase >= 5 { sc += 12_000; }
                        else if door_tag > 0 { sc += 500; }
                        if n.is_leaf_branch { sc += (n.subtree_loot.approx_gold_value() as i64).min(400) * 2; }
                        if is_sage && s.proof_lv == 3 && sage_has_golden_now && n.dom_loot.atk > 0 && s.atk + n.dom_loot.atk > sage_atk_cap {
                            sc -= 280_000;
                        }
                        // Defer magic enemies (base14/15 redWizard!) until magic_amulet is picked up on base16!
                        if g.buy_amulet && !s.amulet && (e.sp_mask & (1u64 << 30)) != 0 && dmg > 350 && phase == 3 {
                            sc -= 200_000;
                        }
                        // Clear MOTA9 (E336 -> sword5) & MOTA10 (blackMagician -> shield5) once damage is clean!
                        if e.not_bomb {
                            let boss_lim = if g.emblem == PROOF_TYRANT { 2200 } else { 2800 };
                            if is_sage && nf == wd.f_mota9 && s.proof_lv == 3 {
                                if s.def >= 1390 && s.atk <= 931 && dmg < -50_000 {
                                    sc = 995_000 + (-dmg as i64); // JACKPOT E336 +182k heal!
                                } else if s.def < 1390 {
                                    sc -= 300_000; // wait for DEF >= 1400 before E336!
                                }
                            } else if is_sage && nf == wd.f_mota10 && (s.ac < 150 || s.def < 1350) {
                                sc -= 350_000; // get sword5 & DEF>=1350 before blackMagician (avoid 221k hit!)
                            } else if (nf == wd.f_mota9 || nf == wd.f_mota10) && dmg < boss_lim && (dmg as i64) < s.hp - 300 {
                                let pref = if (nf == wd.f_mota10 && g.mota10_before_mota9) || (nf == wd.f_mota9 && !g.mota10_before_mota9) { 10_000 } else { 0 };
                                sc = 890_000 + pref - (dmg as i64) * 5;
                            } else if nf == wd.f_mota10 && !g.mota10_before_mota9 && s.ac < 150 {
                                sc -= 120_000; // get sword5 BEFORE blackMagician (saves ~2,800 HP!)
                            } else if nf == wd.f_base24 && (s.ac < 150 || !mota10_done) {
                                sc -= 60_000; // wait for sword5 & shield5 before redKing on base24!
                            } else {
                                sc -= 2_000;
                            }
                        }
                        if is_sage && s.proof_lv == 3 && (is_pois_m || is_weak_m) && dmg < -5000 && s.def >= e.atk {
                            sc = 955_000 + (-dmg as i64).min(200_000) * 2; // trigger Sage mega-heal poison chain (+120k poisonBat / +75k poisonZombie)!
                        } else if is_b20_rk_ps && s.def >= 1000 && (ww_cnt > 3 || (b25_avail && ww_cnt > 0)) && dmg < 600 {
                            sc = 790_000 - (dmg as i64) * 10; // harvest all 6x FREE $500 RedKeys on base20!
                        } else if is_weak_m {
                            sc -= 25_000;
                        }
                        if is_pois_m && !(is_sage && s.proof_lv == 3 && dmg < -5000 && s.def >= e.atk) { sc -= 6_000; }
                        push_cand(nid, false, sc, dmg, mon, ex);
                    }
                }
            }
        }

        // If Monte Carlo NRPA sampling is enabled, sample from top-K legal frontier candidates!
        if !trapped_main10 && n_top >= 2 {
            if let Some(ref mut pctx) = policy {
                if pctx.mc.is_some() {
                    let (snid, skn) = pctx.sample_frontier(phase, &top_k, n_top);
                    best_act = Some((snid, skn));
                }
            }
        }

        // Once all mandatory endgame gates are done, keep harvesting ALL 0-dmg & positive-ROI remaining nodes
        // (and convert all earned gold/EXP into DEF wall via Step B!), finishing when no profitable actions remain!
        if ready_for_endgame {
            let only_bad_left = match best_act {
                None => true,
                Some((nid, is_kn)) => {
                    if is_kn { false }
                    else {
                        match wg.nodes[nid as usize].kind {
                            NodeKind::YellowDoor | NodeKind::BlueDoor | NodeKind::RedDoor | NodeKind::KeyDoor => false,
                            NodeKind::Enemy { eid, rebirth1, rebirth2, .. } => {
                                let (d, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                                d > ((mon + ex) * g.roi_thresh) / 10 + 60
                            }
                            _ => best_score < 695_000,
                        }
                    }
                }
            };
            if only_bad_left {
                break;
            }
        }

        if let Some((nid, use_kn)) = best_act {
            let n = &wg.nodes[nid as usize];
            if use_kn {
                s.kn -= 1;
                if s.kn == 0 { s.i337 = true; }
                // greenSlime gives $1 + 1 EXP (0 damage)
                s.money += 1; s.exp += 1;
                s.mark_node_opened(wg, nid, true);
                s.push(GraphAct::KnifeNode(nid));
                continue;
            }
            match n.kind {
                NodeKind::YellowDoor => {
                    if s.ensure_yk(1) { s.yk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); continue; }
                }
                NodeKind::BlueDoor => {
                    if s.ensure_bk(1) { s.bk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); continue; }
                }
                NodeKind::RedDoor => {
                    if s.rk >= 1 { s.rk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); continue; }
                }
                NodeKind::GreenDoor => {
                    if s.gk >= 1 { s.gk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); continue; }
                }
                NodeKind::KeyDoor => {
                    if s.ensure_kd(1) && s.ensure_yk(1) {
                        s.kd -= 1; s.yk -= 1;
                        s.mark_node_opened(wg, nid, true);
                        s.push(GraphAct::OpenNode(nid));
                        continue;
                    }
                }
                NodeKind::Lava => {
                    let lc = if s.shoes { 0 } else { wd.values.lava_damage as i64 };
                    if s.hp > lc { s.hp -= lc; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); continue; }
                }
                NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                    let (dmg, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                    if dmg != UNBREAKABLE && (dmg as i64) < s.hp {
                        if record && dmg >= 300 {
                            big_hits.push((dmg, wg.node_label(wd, nid), s.atk, s.def, phase));
                        }
                        s.hp -= dmg as i64;
                        s.money += mon; s.exp += ex;
                        s.aud_en_gold += mon; s.aud_en_exp += ex;
                        let sp = wd.enemies[eid as usize].sp_mask;
                        if (sp & (1u64 << 12)) != 0 {
                            s.trigger_debuff(true, true);
                            last_poison_floor = unpack_cell(n.cell as usize).0;
                        }
                        if (sp & (1u64 << 13)) != 0 { s.trigger_debuff(true, false); }
                        if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                        s.mark_node_opened(wg, nid, true);
                        s.push(GraphAct::OpenNode(nid));
                        continue;
                    }
                }
                _ => {}
            }
        }

        // Step E: Unstick! Sell spare redKeys / buy HP or stats to break the tightest blocking frontier enemy!
        let mut unstuck = false;
        let rk_keep = if phase <= 2 { g.sell_rk_early } else { reserve_rk };
        if !trapped_main10 && s.has_shop(SHOP_ACQ) && s.rk > rk_keep {
            unstuck = s.shop_buy(SHOP_ACQ, 2);
        }
        // If Sage is truly gold-starved while holding RedKeys before base20 (6 more free RedKeys wait on base20!), sell 1 to break through!
        let min_rk_keep = if s.kn >= 3 && !b25_now { 0 } else { need_rk_m9 + need_rk_m10 };
        if !unstuck && is_sage && !trapped_main10 && s.has_shop(SHOP_ACQ) && s.rk > min_rk_keep && s.money < 20 + s.t3 {
            unstuck = s.shop_buy(SHOP_ACQ, 2);
        }
        if !unstuck && !s.poison && !trapped_main10 {
            // Find the cheapest blocking frontier enemy to decide whether ATK, DEF, or HP unsticks us!
            let mut min_block_dmg = i32::MAX;
            let mut block_eid: Option<usize> = None;
            let mut any_unbreak_eid: Option<usize> = None;
            for w in 0..NODE_WORDS {
                let mut bits = s.frontier_node[w];
                while bits != 0 {
                    let tz = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let nid = (w * 64 + tz) as u16;
                    if wrong_mota5(nid) { continue; }
                    match wg.nodes[nid as usize].kind {
                        NodeKind::Enemy { eid, rebirth1, rebirth2, .. } => {
                            let (d, _, _) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if d == UNBREAKABLE { any_unbreak_eid = Some(eid as usize); }
                            else if d < min_block_dmg { min_block_dmg = d; block_eid = Some(eid as usize); }
                        }
                        NodeKind::Special(SpecialEvent::BossMain20Princess) => {
                            let d = s.calc_enemy_dmg(wd, ce, e_bad_p);
                            if d == UNBREAKABLE { any_unbreak_eid = Some(e_bad_p); }
                            else if d < min_block_dmg { min_block_dmg = d; block_eid = Some(e_bad_p); }
                        }
                        NodeKind::Special(SpecialEvent::EmblemPickup(et)) if et == g.emblem => {
                            let d = s.calc_enemy_dmg(wd, ce, e_bad_h);
                            if d == UNBREAKABLE { any_unbreak_eid = Some(e_bad_h); }
                            else if d < min_block_dmg { min_block_dmg = d; block_eid = Some(e_bad_h); }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(beid) = block_eid {
                // Compare +ATK, +DEF, +HP per dollar on the actual blocking enemy!
                // Weight +ATK/+DEF by 6x so we don't spam +500 HP over permanent stats!
                let cur_d = s.calc_enemy_dmg(wd, ce, beid);
                let mut best_ch: i8 = 0;
                let mut best_gain: i64 = if (cur_d as i64) >= s.hp - 30 { 500 } else { 0 };
                let bdef = wd.enemies[beid].def;
                if s.atk <= bdef && cur_d > 1500 && !has_special(wd.enemies[beid].sp_mask, 31) {
                    best_ch = 1; // break heroBase==1 plateau!
                } else {
                    s.atk += 6;
                    let da = cur_d.saturating_sub(s.calc_enemy_dmg(wd, ce, beid)) as i64;
                    s.atk -= 6;
                    s.def += 6;
                    let dd = cur_d.saturating_sub(s.calc_enemy_dmg(wd, ce, beid)) as i64;
                    s.def -= 6;
                    if da > best_gain { best_gain = da; best_ch = 1; }
                    if dd > best_gain { best_ch = 2; }
                }
                let prev_hp_buys = s.hp_buys_3f + s.hp_buys_b5f;
                unstuck = s.buy_stat_cheapest(best_ch, 0);
                if unstuck && (s.hp_buys_3f + s.hp_buys_b5f) > prev_hp_buys { s.hp_by_phase[phase as usize] += 1; }
                if !unstuck && s.has_shop(SHOP_B7F) && s.exp >= 190 { unstuck = s.shop_buy(SHOP_B7F, 0); }
                if !unstuck && s.has_shop(SHOP_B7F) && s.exp >= 50 { unstuck = s.shop_buy(SHOP_B7F, if best_ch == 1 { 1 } else { 2 }); }
                if !unstuck && s.has_shop(SHOP_7F) && s.exp >= 70 { unstuck = s.shop_buy(SHOP_7F, 0); }
                if !unstuck && s.has_shop(SHOP_7F) && s.exp >= 20 { unstuck = s.shop_buy(SHOP_7F, if best_ch == 1 { 1 } else { 2 }); }
            } else if any_unbreak_eid.is_some() {
                unstuck = s.buy_stat_cheapest(1, 0);
                if !unstuck && s.has_shop(SHOP_B7F) && s.exp >= 190 { unstuck = s.shop_buy(SHOP_B7F, 0); }
                if !unstuck && s.has_shop(SHOP_B7F) && s.exp >= 50 { unstuck = s.shop_buy(SHOP_B7F, 1); }
                if !unstuck && s.has_shop(SHOP_7F) && s.exp >= 20 { unstuck = s.shop_buy(SHOP_7F, 1); }
            }
            // If we STILL didn't unstick, try opening ANY affordable gated frontier door (still protecting main-spine BlueKey before keyShop!)
            if !unstuck {
                'dloop: for w in 0..NODE_WORDS {
                    let mut bits = s.frontier_node[w];
                    while bits != 0 {
                        let tz = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let nid = (w * 64 + tz) as u16;
                        if wrong_mota5(nid) { continue; }
                        let n = &wg.nodes[nid as usize];
                        let (nf, nx, _) = unpack_cell(n.cell as usize);
                        let unl = n.adj_regions.iter().any(|&r| !wg.regions[r as usize].pruned && !s.is_reg_unlocked(r))
                            || n.adj_nodes.iter().any(|&on| !wg.nodes[on as usize].pruned && !s.is_node_opened(on) && !s.is_node_frontier(on));
                        if !unl { continue; }
                        match n.kind {
                            NodeKind::YellowDoor if s.yk > 0 => { s.yk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); unstuck = true; break 'dloop; }
                            NodeKind::BlueDoor if s.bk > 0 && (s.has_shop(SHOP_KEY) || n.on_main_spine || s.bk >= 3 || n.dom_loot.bk > 0 || (s.yk == 0 && n.dom_loot.yk > 0)) => {
                                s.bk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); unstuck = true; break 'dloop;
                            }
                            NodeKind::RedDoor if s.rk >= 3 && (nf == wd.f_main11 || (n.on_main_spine && !(nf == wd.f_base15 && nx <= 4 && !g.buy_shoes))) => {
                                s.rk -= 1; s.mark_node_opened(wg, nid, true); s.push(GraphAct::OpenNode(nid)); unstuck = true; break 'dloop;
                            }
                            _ => {}
                        }
                    }
                }
            }
            // If we STILL didn't unstick, fight the cheapest survivable frontier enemy (ignoring ROI filter!)
            if !unstuck {
                let mut best_fb: Option<(u16, i32, i32, i32, u8, u8)> = None; // (nid, dmg, mon, ex, eid, dtag)
                for w in 0..NODE_WORDS {
                    let mut bits = s.frontier_node[w];
                    while bits != 0 {
                        let tz = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let nid = (w * 64 + tz) as u16;
                        if wrong_mota5(nid) { continue; }
                        if let NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } = wg.nodes[nid as usize].kind {
                            let sp = wd.enemies[eid as usize].sp_mask;
                            if (sp & (1u64 << 13)) != 0 { continue; } // never carelessly trigger weak
                            let is_p = (sp & (1u64 << 12)) != 0;
                            if is_p && !has_pw && !(has_doc && s.money >= 100) { continue; }
                            let (d, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            let safe = if is_p { 85 } else { 15 };
                            if d != UNBREAKABLE && (d as i64) < s.hp - safe {
                                let pen = d + if (sp & (1u64 << 12)) != 0 { 120 } else { 0 };
                                if best_fb.map_or(true, |b| pen < b.1) {
                                    best_fb = Some((nid, pen, mon, ex, eid, door_tag));
                                }
                            }
                        }
                    }
                }
                if let Some((nid, _, mon, ex, eid, door_tag)) = best_fb {
                    let n = &wg.nodes[nid as usize];
                    if let NodeKind::Enemy { rebirth1, rebirth2, .. } = n.kind {
                        let (d, _, _) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                        s.hp -= d as i64;
                        s.money += mon; s.exp += ex;
                        let sp = wd.enemies[eid as usize].sp_mask;
                        if (sp & (1u64 << 12)) != 0 {
                            s.trigger_debuff(true, true);
                            last_poison_floor = unpack_cell(n.cell as usize).0;
                        }
                        if door_tag > 0 { s.door_cnt[door_tag as usize] += 1; }
                        s.mark_node_opened(wg, nid, true);
                        s.push(GraphAct::OpenNode(nid));
                        unstuck = true;
                    }
                }
            }
            // If we have unused knives once base25 is reached (or Tyrant knife_mode==1) and still need I337, spend them on ANY frontier enemy!
            if !unstuck && s.kn > 0 && (b25_avail || g.knife_mode == 1) {
                'kloop: for w in 0..NODE_WORDS {
                    let mut bits = s.frontier_node[w];
                    while bits != 0 {
                        let tz = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let nid = (w * 64 + tz) as u16;
                        if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                            if !wd.enemies[eid as usize].not_bomb {
                                s.kn -= 1;
                                if s.kn == 0 { s.i337 = true; }
                                s.money += 1; s.exp += 1;
                                s.mark_node_opened(wg, nid, true);
                                s.push(GraphAct::KnifeNode(nid));
                                unstuck = true;
                                break 'kloop;
                            }
                        }
                    }
                }
            }
        }
        if !unstuck { break; }
    }

    // Verify all Phase 5 prerequisites are unlocked!
    let sp_b18_avail = ((s.frontier_node[wg.node_sp_b18 as usize >> 6] >> (wg.node_sp_b18 as usize & 63)) & 1) != 0;
    let sp_m7_avail = ((s.frontier_node[wg.node_sp_mota7 as usize >> 6] >> (wg.node_sp_mota7 as usize & 63)) & 1) != 0;
    let b25_avail = ((s.frontier_node[wg.node_base25_portal as usize >> 6] >> (wg.node_base25_portal as usize & 63)) & 1) != 0;
    if !s.i337 || !sp_b18_avail || !sp_m7_avail || !b25_avail {
        if record && policy.is_none() {
            let open_cnt: u32 = s.opened_node.iter().map(|w| w.count_ones()).sum();
            let reg_cnt: u32 = s.unlocked_reg.iter().map(|w| w.count_ones()).sum();
            let fr_cnt: u32 = s.frontier_node.iter().map(|w| w.count_ones()).sum();
            eprintln!(
                "  [GRAPH-STOP] ph={} hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={} K={}/{}/{}/{} kd={} kn={} i337={} P={}:{} shops={:07b} t3={} tb={} | open={} reg={} fr={} | b18={} m7={} b25={} pick={} mk={} fly={}",
                stage_progress, s.hp, s.lv, s.atk, s.ac, s.def, s.dc, s.agi, s.money, s.exp,
                s.yk, s.bk, s.rk, s.gk, s.kd, s.kn, s.i337 as u8, s.proof_type, s.proof_lv,
                s.shops_visited, s.t3, s.tb,
                open_cnt, reg_cnt, fr_cnt, sp_b18_avail as u8, sp_m7_avail as u8, b25_avail as u8,
                s.pickaxe as u8, s.magic_key as u8, s.fly as u8
            );
            let mut fr_list = Vec::new();
            for w in 0..NODE_WORDS {
                let mut bits = s.frontier_node[w];
                while bits != 0 && fr_list.len() < 24 {
                    let tz = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    fr_list.push(wg.node_label(wd, (w * 64 + tz) as u16));
                }
            }
            eprintln!("    frontier sample: {}", fr_list.join(", "));
            let opened_bd: Vec<String> = (0..wg.nodes.len()).filter(|&i| s.is_node_opened(i as u16) && matches!(wg.nodes[i].kind, NodeKind::BlueDoor | NodeKind::RedDoor)).map(|i| format!("{}(sp={})", wg.node_label(wd, i as u16), wg.nodes[i].on_main_spine as u8)).collect();
            eprintln!("    opened B/R doors: {}", opened_bd.join(", "));
            big_hits.sort_by(|a, b| b.0.cmp(&a.0));
            let tot_big: i32 = big_hits.iter().map(|x| x.0).sum();
            let top_s: Vec<String> = big_hits.iter().take(12).map(|(d, l, a, df, ph)| format!("{}({})@{}[{}/{}]", l, d, ph, a, df)).collect();
            eprintln!("    TOP HITS (sum={}): {}", tot_big, top_s.join(", "));
        }
        if !s.i337 { return Err(61); }
        if !sp_b18_avail { return Err(62); }
        if !sp_m7_avail { return Err(63); }
        return Err(64);
    }
    if s.poison { if !s.cure_poison_graph(wg) { return Err(65); } }
    if s.weak { if !s.cure_weak_graph(wg) { return Err(66); } }

    // =========================================================================
    // PHASE 5: SELL SURPLUS KEYS -> EXACT JOINT ENDGAME DP (x4 + VAMP) -> VICTORY!
    // =========================================================================
    s.push(GraphAct::BeginEndgameOpt);
    // Reserve 1 keydoor + 1 yellowKey for base25 (6,11) + any unopened MOTA7 doors!
    let _ = s.ensure_kd(1);
    let _ = s.ensure_yk(1);
    if s.has_shop(SHOP_ACQ) {
        while s.rk > 0 { if !s.shop_buy(SHOP_ACQ, 2) { break; } }
        while s.bk > 0 { if !s.shop_buy(SHOP_ACQ, 1) { break; } }
        while s.yk > 1 { if !s.shop_buy(SHOP_ACQ, 0) { break; } }
    }

    // Exact joint optimizer over (b7f_lv, b7f_def, b7f_atk, gold_atk, gold_def) + HP*4 - vamp_dmg!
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

    let (pt, plv) = (s.proof_type, s.proof_lv);
    let eval_end = |st: &GraphState, ce: &mut CombatEngine, lv_b: i32, de: i32, ae: i32, ga: i32, gd: i32| -> (i64, i32) {
        let ex0 = st.exp - lv_b * 190 - de * 50 - ae * 50;
        if ex0 < 0 { return (i64::MIN, UNBREAKABLE); }
        let mut atk = st.atk + lv_b * 10 + ae * 3;
        let mut def = st.def + lv_b * 10 + de * 5;
        let mut hp = st.hp + (lv_b as i64) * 600;
        let mut m = st.money;
        let mut t3 = st.t3;
        let mut tb = st.tb;
        let mut rem_a = ga * 3;
        while rem_a > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_a >= 6 && cb <= 2 * c3 + 1 && m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; atk += 3; rem_a -= 3; }
            else if m >= cb { m -= cb; tb += 1; atk += 6; rem_a -= 6; }
            else { return (i64::MIN, UNBREAKABLE); }
        }
        let mut rem_d = gd * 3;
        while rem_d > 0 {
            let c3 = 20 + t3; let cb = 50 + 2 * tb;
            if rem_d >= 6 && cb <= 2 * c3 + 1 && m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else if m >= c3 { m -= c3; t3 += 1; def += 3; rem_d -= 3; }
            else if m >= cb { m -= cb; tb += 1; def += 6; rem_d -= 6; }
            else { return (i64::MIN, UNBREAKABLE); }
        }
        let (dhp, fa, fd) = max_hp_left(m, ex0, t3, tb, atk, def);
        hp += dhp;
        let vd = ce.calc_damage_cached(e_vamp, &wd.enemies[e_vamp], fa + 2, fd + 2, st.agi, st.cri, st.ac, st.dc, pt, plv, st.amulet, 0);
        if vd == UNBREAKABLE { return (i64::MIN, UNBREAKABLE); }
        let hp4 = hp * 4 + 800;
        (hp4 - vd as i64, vd)
    };

    let mut best_final = i64::MIN;
    let mut best_plan = (0i32, 0i32, 0i32, 0i32, 0i32);
    let max_lv = (s.exp / 190).min(20);
    let max_de = (s.exp / 50).min(80);
    let max_ae = (s.exp / 50).min(60);
    let ga_cri = ((1203 - s.ac - s.atk).max(0) + 2) / 3; // exact A + ac > 1200 crit-break threshold!
    let ga_br = ((1206 - s.atk).max(0) + 2) / 3;
    let gd_wl = ((1506 + s.dc - s.def).max(0) + 2) / 3;
    let gd_mx = (gd_wl + 6).clamp(60, 220);

    // Coarse probes: (1) DEF-wall at ga_cri, (2) ATK-break (Tyrant A=1220..1480!) w/ B7F LV, (3) B7F ATK!
    for de in (0..=max_de).step_by(2) {
        for ga in [0, ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(4) {
                let (v, _) = eval_end(&s, ce, 0, de, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, de, 0, ga, gd); }
            }
        }
    }
    for lv_b in (0..=max_lv).step_by(2) {
        for ga in (0..=(ga_br + 90).min(180)).step_by(6) {
            for gd in (0..=gd_mx).step_by(8) {
                let (v, _) = eval_end(&s, ce, lv_b, 0, 0, ga, gd);
                if v > best_final { best_final = v; best_plan = (lv_b, 0, 0, ga, gd); }
            }
        }
    }
    for ae in (0..=max_ae).step_by(2) {
        for ga in [0, ga_cri, ga_cri + 1] {
            for gd in (0..=gd_mx).step_by(6) {
                let (v, _) = eval_end(&s, ce, 0, 0, ae, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, 0, ae, ga, gd); }
            }
        }
        for ga in (0..=(ga_br + 80).min(160)).step_by(8) {
            for gd in (0..=gd_mx).step_by(12) {
                let (v, _) = eval_end(&s, ce, 0, 0, ae, ga, gd);
                if v > best_final { best_final = v; best_plan = (0, 0, ae, ga, gd); }
            }
        }
    }
    // Fine hill-climb around best_plan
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
                let (v, _) = eval_end(&s, ce, nl, nde, nae, nga, ngd);
                if v > best_final { best_final = v; best_plan = (nl, nde, nae, nga, ngd); imp = true; }
            }
        }
    }

    if best_final <= 0 {
        if record && policy.is_none() {
            let vd0 = s.calc_enemy_dmg(wd, ce, e_vamp);
            let mut rem_en = 0; let mut rem_g = 0; let mut rem_ex = 0;
            let mut rem_list: Vec<String> = Vec::new();
            for n in &wg.nodes {
                if n.pruned || s.is_node_opened(n.id) { continue; }
                if let NodeKind::Enemy { eid, .. } = n.kind {
                    let e = wd.enemies[eid as usize];
                    if !e.not_bomb {
                        rem_en += 1; rem_g += e.money; rem_ex += e.exp;
                        if rem_list.len() < 12 { rem_list.push(wg.node_label(wd, n.id)); }
                    }
                }
            }
            eprintln!(
                "  [NEAR-VAMP best_margin={}] hp={} lv={} A={}({}) D={}({}) agi={} $={} exp={} t3={} tb={} vd0={} 3Fh={} B5h={} sh4={} remEn={}($={},E={}) hpPh={:?}\n    ECON: en$={} loot$={} enE={} | ykB={} bkB={} kdB={} rkS={} doc={} | b7LV={} b7DEF={}\n    REM: {}",
                best_final, s.hp, s.lv, s.atk, s.ac, s.def, s.dc, s.agi, s.money, s.exp, s.t3, s.tb, vd0,
                s.hp_buys_3f, s.hp_buys_b5f, s.is_node_opened(wg.cell_to_node[pack_cell(wd.f_base15, 11, 4)]) as u8,
                rem_en, rem_g, rem_ex, s.hp_by_phase,
                s.aud_en_gold, s.aud_loot_gold, s.aud_en_exp,
                s.aud_yk_buy, s.aud_bk_buy, s.aud_kd_buy, s.aud_rk_sell, s.aud_doc,
                s.aud_b7f_lv, s.aud_b7f_def, rem_list.join(", ")
            );
            big_hits.sort_by(|a, b| b.0.cmp(&a.0));
            let tot_big: i32 = big_hits.iter().map(|x| x.0).sum();
            let top_s: Vec<String> = big_hits.iter().take(16).map(|(d, l, a, df, ph)| format!("{}({})@{}[{}/{}]", l, d, ph, a, df)).collect();
            eprintln!("    TOP HITS (sum={}): {}", tot_big, top_s.join(", "));
        }
        if best_final == i64::MIN { return Err(68); }
    }

    // Apply best_plan constructively!
    let (lv_b, de, ae, ga, gd) = best_plan;
    for _ in 0..lv_b { s.shop_buy(SHOP_B7F, 0); }
    for _ in 0..de { s.shop_buy(SHOP_B7F, 2); }
    for _ in 0..ae { s.shop_buy(SHOP_B7F, 1); }
    let mut rem_a = ga * 3;
    while rem_a > 0 {
        let c3 = 20 + s.t3; let cb = 50 + 2 * s.tb;
        if rem_a >= 6 && cb <= 2 * c3 + 1 && s.money >= cb { s.shop_buy(SHOP_B5F, 1); rem_a -= 6; }
        else if s.money >= c3 { s.shop_buy(SHOP_3F, 1); rem_a -= 3; }
        else if s.money >= cb { s.shop_buy(SHOP_B5F, 1); rem_a -= 6; }
        else { break; }
    }
    let mut rem_d = gd * 3;
    while rem_d > 0 {
        let c3 = 20 + s.t3; let cb = 50 + 2 * s.tb;
        if rem_d >= 6 && cb <= 2 * c3 + 1 && s.money >= cb { s.shop_buy(SHOP_B5F, 2); rem_d -= 6; }
        else if s.money >= c3 { s.shop_buy(SHOP_3F, 2); rem_d -= 3; }
        else if s.money >= cb { s.shop_buy(SHOP_B5F, 2); rem_d -= 6; }
        else { break; }
    }
    while s.exp >= 70 && s.has_shop(SHOP_7F) { if !s.shop_buy(SHOP_7F, 0) { break; } }
    while s.buy_stat_cheapest(0, 0) {}

    // Take both superPotions (x4!) -> base25 (+2/+2/+800) -> VAMP -> MOTA8 Victory!
    s.hp *= 2; s.push(GraphAct::TakeSuperPotion(wg.node_sp_b18));
    s.hp *= 2; s.push(GraphAct::TakeSuperPotion(wg.node_sp_mota7));
    s.atk += 2; s.def += 2; s.hp += 800;
    let vd = s.calc_enemy_dmg(wd, ce, e_vamp);
    if vd == UNBREAKABLE { return Err(68); }
    s.hp -= vd as i64;
    s.vamp_dmg = vd;
    s.won = s.hp > 0;
    if s.won { s.push(GraphAct::WinBase25); }
    Ok(s)
}
