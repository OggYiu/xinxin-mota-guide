// Batched Zero-Dependency C-ABI Rust RL Environment for Kaggriculture-Style Transformer BC + PPO Training
// Mirrors native/engine/ from msdsm/kaggriculture-1st-solution:
// - Typed tokens (Global + up to 64 Frontier Nodes w/ 2D/3D spatial coords + 15 Shop Economy Actions + 1 Endgame Action)
// - Supports BOTH Agent B (Pure Neural, endgame_search=0) and Agent A (Neural + Endgame Joint DP Handoff, endgame_search=1)
// - Built-in diverse heuristic/search teacher trajectory generator (100% action-index aligned!)
// - Direct 0-HP 2D Grid Materialization export via materialize_graph_plan!

#![allow(dead_code)]

use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::c_char;
use std::slice;
use std::sync::Arc;

use crate::combat::{CombatEngine, PROOF_BRAVE, PROOF_SAGE, PROOF_TYRANT, UNBREAKABLE};
use crate::data::*;
use crate::graph::*;
use crate::graph_opt::{solve_graph, GraphAct, GraphGenome, GraphState};
use crate::materialize::materialize_graph_plan;
use crate::path::SearchScratch;
use crate::solver::XorShift64;

pub const GLOBAL_DIM: usize = 36;
pub const MAX_FRONTIER_SLOTS: usize = 64;
pub const SHOP_SLOT_START: usize = 64;
pub const NUM_SHOP_SLOTS: usize = 18;
pub const ENDGAME_SLOT: usize = 82;
pub const MAX_TOKENS: usize = 83;
pub const ACTION_DIM: usize = 32;
pub const COORDS_DIM: usize = 3;
pub const MAX_EPISODE_STEPS: usize = 1800;

// Token type IDs (matches Kaggriculture's typed input adapters!)
pub const TOK_PAD: u8 = 0;
pub const TOK_ENEMY: u8 = 1;
pub const TOK_DOOR: u8 = 2;
pub const TOK_KNIFE: u8 = 3;
pub const TOK_SPECIAL: u8 = 4;
pub const TOK_SHOP: u8 = 5;
pub const TOK_ENDGAME: u8 = 6;

// All 18 canonical shop economy actions at slots 64..81
const SHOP_ACTIONS: [(usize, i8); NUM_SHOP_SLOTS] = [
    (SHOP_3F, 0),   // 64: 3F +500 HP
    (SHOP_3F, 1),   // 65: 3F +3 ATK
    (SHOP_3F, 2),   // 66: 3F +3 DEF
    (SHOP_B5F, 0),  // 67: B5F +800 HP
    (SHOP_B5F, 1),  // 68: B5F +6 ATK
    (SHOP_B5F, 2),  // 69: B5F +6 DEF
    (SHOP_7F, 0),   // 70: 7F +1 LV
    (SHOP_7F, 1),   // 71: 7F +1 ATK
    (SHOP_7F, 2),   // 72: 7F +2 DEF
    (SHOP_B7F, 0),  // 73: B7F +3 LV
    (SHOP_B7F, 1),  // 74: B7F +3 ATK
    (SHOP_B7F, 2),  // 75: B7F +5 DEF
    (SHOP_KEY, 0),  // 76: KeyShop +1 YK ($20)
    (SHOP_KEY, 1),  // 77: KeyShop +1 BK ($80)
    (SHOP_ACQ, 0),  // 78: KeyAcq Sell -1 YK (+$10)
    (SHOP_ACQ, 1),  // 79: KeyAcq Sell -1 BK (+$40)
    (SHOP_ACQ, 2),  // 80: KeyAcq Sell -1 RK (+$500)
    (SHOP_DOOR, 0), // 81: DoorShop +1 KD ($150)
];

#[derive(Clone, Copy, Debug)]
enum SlotAction {
    None,
    Node(u16, bool),    // (nid, use_knife)
    Shop(usize, i8),    // (shop_id, choice)
    Endgame,
}

struct RlGame {
    emblem: u8,
    s: GraphState,
    done: bool,
    steps: usize,
    stage_progress: u8,
    last_poison_floor: usize,
    prev_progress: f32,
    final_hp: i64,
    slots: [SlotAction; MAX_TOKENS],
    slot_types: [u8; MAX_TOKENS],
    slot_mask: [u8; MAX_TOKENS],
    slot_feats: [[f32; ACTION_DIM]; MAX_TOKENS],
    slot_coords: [[f32; COORDS_DIM]; MAX_TOKENS],
    global_feat: [f32; GLOBAL_DIM],
    // Saved winning actions of the just-completed episode (before reset)
    last_actions: Vec<GraphAct>,
    last_won: bool,
    last_final_hp: i64,
}

struct SharedWorld {
    wd: Arc<WorldData>,
    wg: Arc<WorldGraph>,
    e_bad_p: usize,
    e_bad_h: usize,
    e_sr: u8,
    e_vamp: usize,
    e_e336: u8,
    e_soldier: u8,
    e_mdrag: u8,
    e_rknight: u8,
    e_wghost: u8,
    e_rsword: u8,
    e_rguard: u8,
    e_pbat: u8,
    e_pzomb: u8,
    e_dknight: u8,
    sage_healers: Vec<(u16, u8, i32, i32)>,
    m10_esc_yd: u16,
    m10_esc_top: u16,
    m10_rd2: u16,
    sh4_rd: u16,
}

impl SharedWorld {
    fn load(world_path: &str) -> Self {
        let wd = Arc::new(WorldData::load(world_path));
        let wg = Arc::new(WorldGraph::compile(&wd));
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

        let mut sage_healers = Vec::new();
        for n in &wg.nodes {
            if n.pruned { continue; }
            if let NodeKind::Enemy { eid, .. } = n.kind {
                if eid == e_soldier || eid == e_mdrag || eid == e_rknight || eid == e_wghost
                    || eid == e_rsword || eid == e_rguard || eid == e_e336
                    || eid == e_pbat || eid == e_pzomb || eid == e_dknight
                {
                    let e = wd.enemies[eid as usize];
                    let cap_e = if eid == e_e336 { 931 } else { e.def };
                    sage_healers.push((n.id, eid, cap_e, e.atk));
                }
            }
        }
        let m10_esc_yd = wg.cell_to_node[pack_cell(wd.f_main10, 4, 7)];
        let m10_esc_top = wg.cell_to_node[pack_cell(wd.f_main10, 5, 2)];
        let m10_rd2 = wg.cell_to_node[pack_cell(wd.f_mota10, 6, 2)];
        let sh4_rd = wg.cell_to_node[pack_cell(wd.f_base15, 11, 4)];

        SharedWorld {
            wd, wg, e_bad_p, e_bad_h, e_sr, e_vamp, e_e336,
            e_soldier, e_mdrag, e_rknight, e_wghost, e_rsword, e_rguard,
            e_pbat, e_pzomb, e_dknight, sage_healers,
            m10_esc_yd, m10_esc_top, m10_rd2, sh4_rd,
        }
    }

    #[inline]
    fn wrong_mota5(&self, emblem: u8, nid: u16) -> bool {
        let (f, x, y) = unpack_cell(self.wg.nodes[nid as usize].cell as usize);
        if f != self.wd.f_mota5 { return false; }
        match emblem {
            PROOF_BRAVE => (x == 5 && y == 7) || (x == 6 && y == 6) || (x == 1 && y == 1) || (x == 6 && y == 1),
            PROOF_TYRANT => (x == 5 && y == 7) || (x == 7 && y == 7) || (x == 1 && y == 1) || (x == 11 && y == 1),
            _ => (x == 6 && y == 6) || (x == 7 && y == 7) || (x == 6 && y == 1) || (x == 11 && y == 1),
        }
    }
}

impl RlGame {
    fn new(sw: &SharedWorld, emblem: u8) -> Self {
        RlGame {
            emblem,
            s: GraphState::new(&sw.wg, true),
            done: false,
            steps: 0,
            stage_progress: 1,
            last_poison_floor: usize::MAX,
            prev_progress: 0.0,
            final_hp: 0,
            slots: [SlotAction::None; MAX_TOKENS],
            slot_types: [TOK_PAD; MAX_TOKENS],
            slot_mask: [0; MAX_TOKENS],
            slot_feats: [[0.0; ACTION_DIM]; MAX_TOKENS],
            slot_coords: [[0.0; COORDS_DIM]; MAX_TOKENS],
            global_feat: [0.0; GLOBAL_DIM],
            last_actions: Vec::new(),
            last_won: false,
            last_final_hp: 0,
        }
    }

    fn reset(&mut self, sw: &SharedWorld, ce: &mut CombatEngine, endgame_search: bool) {
        self.s = GraphState::new(&sw.wg, true);
        self.done = false;
        self.steps = 0;
        self.stage_progress = 1;
        self.last_poison_floor = usize::MAX;
        self.final_hp = 0;
        self.advance_auto_free(sw, ce);
        self.prev_progress = self.compute_progress(sw);
        self.build_observation(sw, ce, endgame_search);
    }

    #[inline]
    fn phase(&self) -> u8 {
        if self.s.proof_lv == 0 { 1 }
        else if !self.s.has_shop(SHOP_B7F) { 2 }
        else if self.s.ac < 100 { 3 }
        else if !self.s.i337 { 4 }
        else { 5 }
    }

    #[inline]
    fn trapped_main10(&self, sw: &SharedWorld) -> bool {
        self.s.is_reg_unlocked(sw.wg.region_main10_drop) && !self.s.is_node_opened(sw.m10_esc_top)
    }

    fn compute_progress(&self, sw: &SharedWorld) -> f32 {
        let reg_cnt: u32 = self.s.unlocked_reg.iter().map(|w| w.count_ones()).sum();
        let reg_frac = (reg_cnt as f32 / (sw.wg.active_regions.max(1) as f32)).min(1.0);
        let ph = self.phase() as f32 / 5.0;
        let mut bonus = 0.0f32;
        if self.s.fly { bonus += 0.04; }
        if self.s.pickaxe || self.s.is_reg_unlocked(sw.wg.start_node_base1) { bonus += 0.06; }
        if self.s.proof_lv >= 1 { bonus += 0.06; }
        if self.s.proof_lv >= 2 { bonus += 0.05; }
        if self.s.proof_lv >= 3 { bonus += 0.06; }
        if self.s.ac >= 100 { bonus += 0.05; }
        if self.s.ac >= 150 { bonus += 0.06; }
        if self.s.i337 { bonus += 0.06; }
        if self.s.is_node_frontier(sw.wg.node_base25_portal) { bonus += 0.08; }
        (0.42 * reg_frac + 0.16 * ph + bonus).min(1.0)
    }

    /// Execute strictly zero-controversy free/mandatory mechanics (poison chain/cure, free quests,
    /// specialDoors once unlocked, free zero-dmg non-debuff fodder) so every RL step is a real decision!
    fn advance_auto_free(&mut self, sw: &SharedWorld, ce: &mut CombatEngine) {
        let wd = &sw.wd;
        let wg = &sw.wg;
        let is_sage = self.emblem == PROOF_SAGE;

        for _ in 0..400 {
            // 1. Poison-immunity chain & auto-cure
            if self.s.poison {
                let mut best_chain: Option<(u16, i32, i32, i32, i32, usize, u8)> = None;
                if self.s.hp > 420 {
                    for w in 0..NODE_WORDS {
                        let mut bits = self.s.frontier_node[w];
                        while bits != 0 {
                            let tz = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let nid = (w * 64 + tz) as u16;
                            if sw.wrong_mota5(self.emblem, nid) { continue; }
                            let n = &wg.nodes[nid as usize];
                            let (nf, _, _) = unpack_cell(n.cell as usize);
                            if let NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } = n.kind {
                                let e = wd.enemies[eid as usize];
                                let is_pw_m = (e.sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0;
                                if !is_pw_m { continue; }
                                if e.not_bomb && self.s.ac < 150 { continue; }
                                let (d, mon, ex) = self.s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                                if d == UNBREAKABLE { continue; }
                                let walk_est = if nf == self.last_poison_floor { 35 } else { 95 };
                                let max_ok = if is_sage && self.s.proof_lv == 3 && d < -5000 { 0 }
                                    else if self.s.def >= 1150 { ((mon + ex) * 18) / 10 + 180 }
                                    else { 320 };
                                if d <= max_ok && (d as i64) + (walk_est as i64) + 320 < self.s.hp {
                                    let sort_k = d + if nf == self.last_poison_floor { 0 } else { 180 };
                                    if best_chain.map_or(true, |b| sort_k < b.1) {
                                        best_chain = Some((nid, sort_k, d, mon, ex, nf, door_tag));
                                    }
                                }
                            }
                        }
                    }
                }
                if let Some((nid, _, d, mon, ex, nf, door_tag)) = best_chain {
                    let walk_hp = if nf == self.last_poison_floor { 35 } else { 95 };
                    self.last_poison_floor = nf;
                    self.s.hp -= (d + walk_hp) as i64;
                    self.s.extra_steps_poison += walk_hp / 5;
                    self.s.money += mon; self.s.exp += ex;
                    self.s.aud_en_gold += mon; self.s.aud_en_exp += ex;
                    if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                    self.s.mark_node_opened(wg, nid, true);
                    self.s.push(GraphAct::OpenNode(nid));
                    continue;
                }
                self.last_poison_floor = usize::MAX;
                if !self.s.cure_poison_graph(wg) {
                    self.done = true;
                    return;
                }
            }
            if self.s.weak {
                let _ = self.s.cure_weak_graph(wg);
            }

            let ph = self.phase();
            if ph > self.stage_progress { self.stage_progress = ph; }
            let trapped = self.trapped_main10(sw);
            let b25_now = self.s.is_node_frontier(wg.node_base25_portal);

            let mut did_free = false;
            for w in 0..NODE_WORDS {
                let mut bits = self.s.frontier_node[w];
                while bits != 0 {
                    let tz = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let nid = (w * 64 + tz) as u16;
                    if sw.wrong_mota5(self.emblem, nid) { continue; }
                    if trapped && unpack_cell(wg.nodes[nid as usize].cell as usize).0 != wd.f_main10 { continue; }
                    match wg.nodes[nid as usize].kind {
                        NodeKind::Lava if self.s.shoes => {
                            self.s.mark_node_opened(wg, nid, true);
                            self.s.push(GraphAct::OpenNode(nid));
                            did_free = true;
                        }
                        NodeKind::SpecialDoor(tag) => {
                            let req = match tag { 1 => 4, 2 => 2, 3 => 2, 4 => 4, _ => 99 };
                            if self.s.door_cnt[tag as usize] >= req {
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        NodeKind::Special(ev) => match ev {
                            SpecialEvent::Shop(sid) => {
                                let was_vis = self.s.has_shop(sid as usize);
                                self.s.shops_visited |= 1u8 << sid;
                                if sid == SHOP_KEY as u8 && self.s.pickaxe {
                                    self.s.pickaxe = false;
                                    self.s.unlock_region(wg, wg.start_node_base1);
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                } else if !was_vis {
                                    if sid != SHOP_KEY as u8 && !(sid == SHOP_ACQ as u8 && self.emblem == PROOF_SAGE) {
                                        self.s.mark_node_opened(wg, nid, false);
                                    }
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                                if sid == SHOP_ACQ as u8 && self.emblem == PROOF_SAGE && self.s.proof_lv == 2 && self.s.lv >= 35 {
                                    self.s.proof_lv = 3;
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::NpcMain5FreePass => {
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcMain8Fly => {
                                self.s.fly = true;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcBase7Keydoors => {
                                self.s.kd += 10;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcAgi3 => {
                                self.s.agi += 3;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcBase17Flag10 => {
                                self.s.flag_10f_p1 = true;
                                self.s.mark_node_opened(wg, nid, false);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcBase18Flag10 if self.s.flag_10f_p1 => {
                                self.s.flag_10f = true;
                                self.s.mark_node_opened(wg, nid, false);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::NpcMain14Appraise => {
                                if !self.s.npc13_talked {
                                    self.s.npc13_talked = true;
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                } else if self.s.proof_item != 0 && self.s.proof_lv == 0 {
                                    self.s.proof_type = self.s.proof_item;
                                    self.s.proof_lv = 1;
                                    match self.s.proof_type {
                                        PROOF_BRAVE => self.s.cri += 5,
                                        PROOF_TYRANT => { self.s.atk += 15; self.s.def += 15; }
                                        PROOF_SAGE => self.s.agi += 5,
                                        _ => {}
                                    }
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::NpcBase2MagicKey => {
                                if self.s.base2_talked == 0 {
                                    self.s.magic_key = true;
                                    self.s.base2_talked = 1;
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                } else if self.s.base2_talked == 1 && self.s.proof_item != 0 {
                                    self.s.base2_talked = 2;
                                    self.s.unlock_region(wg, wg.region_base3);
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::PortalMain17Mota1 if self.s.magic_key && self.s.rk >= 1 => {
                                self.s.rk -= 1;
                                self.s.unlock_region(wg, wg.region_mota1);
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::PortalBase9Mota6 => {
                                if self.s.ensure_kd(1) && self.s.ensure_yk(1) {
                                    self.s.kd -= 1; self.s.yk -= 1;
                                    self.s.unlock_region(wg, wg.region_mota6);
                                    self.s.mark_node_opened(wg, nid, true);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::PortalBase22Mota9 if self.s.gk >= 1 => {
                                self.s.gk -= 1;
                                self.s.unlock_region(wg, wg.region_mota9);
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                            SpecialEvent::OneWayMain9To10 => {
                                if self.s.fly && !self.s.poison && self.s.yk >= 1 && self.s.atk >= 76 && self.s.def >= 72 && self.s.hp >= 340 {
                                    self.s.unlock_region(wg, wg.region_main10_drop);
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::UpgradeLv2(et) if et == self.emblem && self.s.proof_lv == 1 && self.s.lv >= 20 => {
                                if et == PROOF_BRAVE {
                                    if self.s.money >= 500 {
                                        self.s.money -= 500; self.s.proof_lv = 2;
                                        self.s.mark_node_opened(wg, nid, false);
                                        self.s.push(GraphAct::OpenNode(nid));
                                        did_free = true;
                                    }
                                } else {
                                    self.s.proof_lv = 2;
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::UpgradeLv3(et) if et == self.emblem && self.s.proof_lv == 2 && self.s.lv >= 35 => {
                                if et == PROOF_TYRANT {
                                    if self.s.exp >= 100 {
                                        self.s.exp -= 100; self.s.proof_lv = 3;
                                        self.s.mark_node_opened(wg, nid, false);
                                        self.s.push(GraphAct::OpenNode(nid));
                                        did_free = true;
                                    }
                                } else {
                                    self.s.proof_lv = 3;
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::EmblemPickup(et) if et == self.emblem => {
                                let d_bh = self.s.calc_enemy_dmg(wd, ce, sw.e_bad_h);
                                if d_bh != UNBREAKABLE && (d_bh as i64) < self.s.hp - 10 {
                                    self.s.proof_item = et;
                                    self.s.hp -= d_bh as i64;
                                    self.s.money += wd.enemies[sw.e_bad_h].money;
                                    self.s.exp += wd.enemies[sw.e_bad_h].exp;
                                    self.s.mark_node_opened(wg, nid, false);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            SpecialEvent::BossMain20Princess => {
                                let d_bp = self.s.calc_enemy_dmg(wd, ce, sw.e_bad_p);
                                if d_bp != UNBREAKABLE && (d_bp as i64) < self.s.hp - 20 {
                                    self.s.hp -= d_bp as i64;
                                    self.s.money += wd.enemies[sw.e_bad_p].money;
                                    self.s.exp += wd.enemies[sw.e_bad_p].exp;
                                    self.s.pickaxe = true;
                                    self.s.yk += 2; self.s.bk += 2;
                                    self.s.hp += 6 * wd.values.red_potion as i64;
                                    self.s.atk += 3 * wd.values.red_gem;
                                    self.s.def += 3 * wd.values.blue_gem;
                                    self.s.mark_node_opened(wg, nid, true);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                }
                            }
                            _ => {}
                        },
                        NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                            let e = wd.enemies[eid as usize];
                            if e.not_bomb { continue; }
                            if (e.sp_mask & ((1u64 << 12) | (1u64 << 13))) != 0 { continue; }
                            if eid == sw.e_sr && !self.s.i337 { continue; }
                            // Spend knives on cheap mobs in Phase 4+ (matches graph_opt.rs: non-Sage spends
                            // on e.money <= 60 or once base25 portal is reached; Sage holds all 5 knives for steelRocks!)
                            if self.s.kn > 0 && !self.s.i337 && (b25_now || (!is_sage && e.money <= 60)) && ph >= 4 {
                                self.s.kn -= 1;
                                if self.s.kn == 0 { self.s.i337 = true; }
                                self.s.money += 1; self.s.exp += 1;
                                if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::KnifeNode(nid));
                                did_free = true;
                                continue;
                            }
                            let (dmg, mon, ex) = self.s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if is_sage {
                                if self.s.proof_lv < 3 && e.def >= 550 { continue; }
                                if self.s.proof_lv == 3 && dmg < -1000 && (self.s.def >= e.atk || self.s.atk > e.def) {
                                    self.s.hp -= dmg as i64;
                                    self.s.money += mon; self.s.exp += ex;
                                    self.s.aud_en_gold += mon; self.s.aud_en_exp += ex;
                                    if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                                    self.s.mark_node_opened(wg, nid, true);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    did_free = true;
                                    continue;
                                }
                                if self.s.proof_lv == 3 && e.def >= 550 && self.s.atk <= e.def && self.s.def < e.atk {
                                    continue;
                                }
                            }
                            if dmg <= 0 {
                                self.s.hp -= dmg as i64;
                                self.s.money += mon; self.s.exp += ex;
                                self.s.aud_en_gold += mon; self.s.aud_en_exp += ex;
                                if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                did_free = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            if !did_free { break; }
        }
    }

    fn build_observation(&mut self, sw: &SharedWorld, ce: &mut CombatEngine, endgame_search: bool) {
        let wd = &sw.wd;
        let wg = &sw.wg;
        let s = &self.s;
        let ph = self.phase();
        let is_sage = self.emblem == PROOF_SAGE;
        let trapped = self.trapped_main10(sw);

        let sp_b18_now = s.is_node_frontier(wg.node_sp_b18);
        let sp_m7_now = s.is_node_frontier(wg.node_sp_mota7);
        let b25_now = s.is_node_frontier(wg.node_base25_portal);

        // 1. Global token features (36 dims)
        let mut g = [0.0f32; GLOBAL_DIM];
        g[0] = (1.0 + s.hp.max(0) as f32).ln() * 0.1;
        g[1] = (s.hp.max(0) as f32 / (s.hp.max(0) as f32 + 4000.0)).clamp(0.0, 1.0);
        g[2] = s.lv as f32 / 80.0;
        g[3] = s.atk as f32 / 1400.0;
        g[4] = s.ac as f32 / 150.0;
        g[5] = s.def as f32 / 1400.0;
        g[6] = s.dc as f32 / 30.0;
        g[7] = s.agi as f32 / 20.0;
        g[8] = s.cri as f32 / 10.0;
        g[9] = (1.0 + s.money.max(0) as f32).ln() * 0.12;
        g[10] = (1.0 + s.exp.max(0) as f32).ln() * 0.12;
        g[11] = (s.yk as f32 / 20.0).min(2.0);
        g[12] = (s.bk as f32 / 15.0).min(2.0);
        g[13] = (s.rk as f32 / 10.0).min(2.0);
        g[14] = s.gk as f32 / 4.0;
        g[15] = (s.kd as f32 / 15.0).min(2.0);
        g[16] = s.kn as f32 / 5.0;
        g[17] = if s.i337 { 1.0 } else { 0.0 };
        g[18] = if s.fly { 1.0 } else { 0.0 };
        g[19] = if s.shoes { 1.0 } else { 0.0 };
        g[20] = if s.cross { 1.0 } else { 0.0 };
        g[21] = if s.amulet { 1.0 } else { 0.0 };
        g[22] = if s.pickaxe { 1.0 } else { 0.0 };
        g[23] = if s.magic_key { 1.0 } else { 0.0 };
        g[24] = s.proof_lv as f32 / 3.0;
        g[25] = if self.emblem == PROOF_SAGE { 1.0 } else { 0.0 };
        g[26] = if self.emblem == PROOF_BRAVE { 1.0 } else { 0.0 };
        g[27] = if self.emblem == PROOF_TYRANT { 1.0 } else { 0.0 };
        g[28] = if s.poison { 1.0 } else { 0.0 };
        g[29] = if s.weak { 1.0 } else { 0.0 };
        g[30] = (s.t3 as f32 / 180.0).min(2.0);
        g[31] = (s.tb as f32 / 180.0).min(2.0);
        g[32] = ph as f32 / 5.0;
        g[33] = if sp_b18_now { 1.0 } else { 0.0 };
        g[34] = if sp_m7_now { 1.0 } else { 0.0 };
        g[35] = if b25_now { 1.0 } else { 0.0 };
        self.global_feat = g;

        // Clear all slots
        self.slots = [SlotAction::None; MAX_TOKENS];
        self.slot_types = [TOK_PAD; MAX_TOKENS];
        self.slot_mask = [0; MAX_TOKENS];
        self.slot_feats = [[0.0; ACTION_DIM]; MAX_TOKENS];
        self.slot_coords = [[0.0; COORDS_DIM]; MAX_TOKENS];

        if self.done { return; }

        // Precompute active milestone costs
        let mut ms_active = [false; 32];
        let mut ms_rem_dmg = [0i32; 32];
        let mut ms_val = [0i32; 32];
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

        let has_pw = s.has_frontier_kind(wg, NodeKind::PoisonWine);
        let ww_cnt = s.count_frontier_kind(wg, NodeKind::WeakWine);
        let has_ww = ww_cnt > 0;
        let has_doc = s.has_frontier_kind(wg, NodeKind::Special(SpecialEvent::NpcBase9Doctor));

        // 2. Collect legal frontier actions (up to 64, ranked by relevance if >64)
        // Store (sort_key, SlotAction, tok_type, features, coords)
        struct CandEntry {
            prio: i64,
            act: SlotAction,
            ttype: u8,
            feat: [f32; ACTION_DIM],
            coords: [f32; COORDS_DIM],
        }
        let mut cands: Vec<CandEntry> = Vec::with_capacity(96);

        // Also track up to 6 key frontier enemies for shop marginal-gain features + unbreakable/lethal flags!
        let mut sample_en: [(usize, i32); 6] = [(0, i32::MAX); 6];
        let mut n_sample_en = 0usize;
        let mut any_unbreakable = false;
        let mut min_fr_en_dmg = i32::MAX;

        for w in 0..NODE_WORDS {
            let mut bits = s.frontier_node[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let nid = (w * 64 + tz) as u16;
                if sw.wrong_mota5(self.emblem, nid) { continue; }
                let n = &wg.nodes[nid as usize];
                let (nf, nx, ny) = unpack_cell(n.cell as usize);
                if trapped && nf != wd.f_main10 { continue; }

                let unlocks_new = n.adj_regions.iter().any(|&r| !wg.regions[r as usize].pruned && !s.is_reg_unlocked(r))
                    || n.adj_nodes.iter().any(|&on| !wg.nodes[on as usize].pruned && !s.is_node_opened(on) && !s.is_node_frontier(on));
                let dom_val = if n.dom_regions > 0 { n.dom_loot.approx_gold_value() }
                    else if n.is_leaf_branch { n.subtree_loot.approx_gold_value() }
                    else { 220 };

                let mut m_best_val = 0i32;
                let mut m_best_dmg = 0i32;
                let mut mmask = n.milestone_mask;
                while mmask != 0 {
                    let mi = mmask.trailing_zeros() as usize;
                    mmask &= mmask - 1;
                    if mi < wg.milestones.len() && ms_active[mi] && ms_val[mi] > m_best_val {
                        m_best_val = ms_val[mi];
                        m_best_dmg = ms_rem_dmg[mi];
                    }
                }
                let coords = [nx as f32 / 12.0, ny as f32 / 12.0, nf as f32 / 56.0];

                let make_base_feat = |ttype: u8, dmg: i32, mon: i32, ex: i32, is_boss: bool, is_p: bool, is_w: bool, sage_ready: bool, ykc: f32, bkc: f32, rkc: f32, kdc: f32, knc: f32| -> [f32; ACTION_DIM] {
                    let mut f = [0.0f32; ACTION_DIM];
                    if (ttype as usize) < 6 { f[ttype as usize] = 1.0; }
                    f[6] = if dmg >= 0 { (1.0 + dmg as f32).ln() * 0.12 } else { -((1.0 + (-dmg) as f32).ln()) * 0.15 };
                    f[7] = (dmg.max(0) as f32 / (s.hp.max(1) as f32)).min(2.0);
                    f[8] = (mon as f32 / 200.0).min(3.0);
                    f[9] = (ex as f32 / 40.0).min(3.0);
                    f[10] = ((mon + ex * 2) as f32 / (dmg.max(0) as f32 + 25.0)).min(4.0);
                    f[11] = (dom_val as f32 / 1500.0).min(3.0);
                    f[12] = (n.dom_door_cost as f32 / 1000.0).min(3.0);
                    f[13] = ((dom_val - n.dom_door_cost) as f32 / 1500.0).clamp(-2.0, 3.0);
                    f[14] = (n.dom_regions as f32 / 40.0).min(3.0);
                    f[15] = if n.on_main_spine { 1.0 } else { 0.0 };
                    f[16] = if n.on_shop_spine { 1.0 } else { 0.0 };
                    f[17] = if unlocks_new { 1.0 } else { 0.0 };
                    f[18] = if is_boss { 1.0 } else { 0.0 };
                    f[19] = if is_p { 1.0 } else { 0.0 };
                    f[20] = if is_w { 1.0 } else { 0.0 };
                    f[21] = if sage_ready { 1.0 } else { 0.0 };
                    f[22] = (m_best_val as f32 / 2000.0).min(2.5);
                    f[23] = if m_best_val > 0 { (1.0 + m_best_dmg.max(0) as f32).ln() * 0.12 } else { 0.0 };
                    f[24] = coords[2];
                    f[25] = coords[0];
                    f[26] = coords[1];
                    f[27] = ykc;
                    f[28] = bkc;
                    f[29] = rkc;
                    f[30] = kdc;
                    f[31] = knc;
                    f
                };

                match n.kind {
                    NodeKind::YellowDoor => {
                        if !unlocks_new { continue; }
                        if s.yk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 20) {
                            let prio = if n.on_main_spine { 900_000 } else { 700_000 + dom_val as i64 };
                            cands.push(CandEntry {
                                prio, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                                feat: make_base_feat(TOK_DOOR, 0, 0, 0, false, false, false, false, 1.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                    }
                    NodeKind::BlueDoor => {
                        if !unlocks_new { continue; }
                        if s.bk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 80) {
                            let prio = if n.on_main_spine { 890_000 } else { 680_000 + dom_val as i64 };
                            cands.push(CandEntry {
                                prio, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                                feat: make_base_feat(TOK_DOOR, 0, 0, 0, false, false, false, false, 0.0, 1.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                    }
                    NodeKind::RedDoor => {
                        if !unlocks_new || s.rk < 1 { continue; }
                        let prio = if n.on_main_spine || nf == wd.f_mota9 || nf == wd.f_mota10 { 920_000 } else { 660_000 + dom_val as i64 };
                        cands.push(CandEntry {
                            prio, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                            feat: make_base_feat(TOK_DOOR, 0, 0, 0, false, false, false, false, 0.0, 0.0, 1.0, 0.0, 0.0),
                            coords,
                        });
                    }
                    NodeKind::GreenDoor => {
                        if !unlocks_new || s.gk < 1 { continue; }
                        cands.push(CandEntry {
                            prio: 910_000, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                            feat: make_base_feat(TOK_DOOR, 0, 0, 0, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                            coords,
                        });
                    }
                    NodeKind::KeyDoor => {
                        if !unlocks_new { continue; }
                        let is_m10_col = nf == wd.f_main10 && nx <= 2 && ny <= 6;
                        if is_m10_col && !s.flag_10f { continue; }
                        if (s.kd > 0 || (s.has_shop(SHOP_DOOR) && s.money >= 170))
                            && (s.yk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 20))
                        {
                            let prio = if is_m10_col || n.on_main_spine { 840_000 } else { 620_000 + dom_val as i64 };
                            cands.push(CandEntry {
                                prio, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                                feat: make_base_feat(TOK_DOOR, 0, 0, 0, false, false, false, false, 1.0, 0.0, 0.0, 1.0, 0.0),
                                coords,
                            });
                        }
                    }
                    NodeKind::Lava => {
                        if !unlocks_new { continue; }
                        let lc = if s.shoes { 0 } else { wd.values.lava_damage };
                        if s.hp > lc as i64 + 15 {
                            let prio = if n.on_main_spine || nf == wd.f_base24 { 820_000 } else { 580_000 };
                            cands.push(CandEntry {
                                prio, act: SlotAction::Node(nid, false), ttype: TOK_DOOR,
                                feat: make_base_feat(TOK_DOOR, lc, 0, 0, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                    }
                    NodeKind::Special(ev) => match ev {
                        SpecialEvent::NpcMain4Hp if s.money >= 15 => {
                            cands.push(CandEntry {
                                prio: 760_000, act: SlotAction::Node(nid, false), ttype: TOK_SPECIAL,
                                feat: make_base_feat(TOK_SPECIAL, -200, -15, 0, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                        SpecialEvent::NpcMain5Atk if s.money >= 40 => {
                            cands.push(CandEntry {
                                prio: 765_000, act: SlotAction::Node(nid, false), ttype: TOK_SPECIAL,
                                feat: make_base_feat(TOK_SPECIAL, 0, -40, 0, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                        SpecialEvent::NpcBase16Amulet if s.money >= 700 => {
                            cands.push(CandEntry {
                                prio: 790_000, act: SlotAction::Node(nid, false), ttype: TOK_SPECIAL,
                                feat: make_base_feat(TOK_SPECIAL, 0, -700, 0, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                        SpecialEvent::PortalBase17Mota7 => {
                            cands.push(CandEntry {
                                prio: 930_000, act: SlotAction::Node(nid, false), ttype: TOK_SPECIAL,
                                feat: make_base_feat(TOK_SPECIAL, 0, 0, 0, true, false, false, false, 0.0, 0.0, 0.0, 0.0, 0.0),
                                coords,
                            });
                        }
                        SpecialEvent::PortalMain10Mota10 if s.flag_10f => {
                            if (s.kd > 0 || (s.has_shop(SHOP_DOOR) && s.money >= 170))
                                && (s.yk > 0 || (s.has_shop(SHOP_KEY) && s.money >= 20))
                            {
                                cands.push(CandEntry {
                                    prio: 880_000, act: SlotAction::Node(nid, false), ttype: TOK_SPECIAL,
                                    feat: make_base_feat(TOK_SPECIAL, 0, 0, 0, true, false, false, false, 1.0, 0.0, 0.0, 1.0, 0.0),
                                    coords,
                                });
                            }
                        }
                        _ => {}
                    },
                    NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                        let e = wd.enemies[eid as usize];
                        let is_weak_m = (e.sp_mask & (1u64 << 13)) != 0;
                        let is_pois_m = (e.sp_mask & (1u64 << 12)) != 0;
                        let (dmg, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);

                        if dmg == UNBREAKABLE {
                            if !(eid == sw.e_sr && s.kn > 0) { any_unbreakable = true; }
                        } else if !e.not_bomb && !is_weak_m && dmg < min_fr_en_dmg {
                            min_fr_en_dmg = dmg;
                        }

                        if dmg != 0 {
                            let sk = if e.not_bomb { 0 } else { dmg };
                            if n_sample_en < 6 {
                                sample_en[n_sample_en] = (eid as usize, sk);
                                n_sample_en += 1;
                            } else {
                                let mut wi = 0;
                                for j in 1..6 { if sample_en[j].1 > sample_en[wi].1 { wi = j; } }
                                if sk < sample_en[wi].1 { sample_en[wi] = (eid as usize, sk); }
                            }
                        }

                        // Knife option!
                        if s.kn > 0 && !e.not_bomb {
                            let is_sr_target = eid == sw.e_sr;
                            let worth_knife = is_sr_target || dmg == UNBREAKABLE || dmg > 500 || is_weak_m || (!s.i337 && b25_now);
                            if worth_knife {
                                let prio = if is_sr_target { 950_000 } else { 780_000 + dmg.min(10_000) as i64 };
                                cands.push(CandEntry {
                                    prio, act: SlotAction::Node(nid, true), ttype: TOK_KNIFE,
                                    feat: make_base_feat(TOK_KNIFE, 0, 1, 1, false, false, false, false, 0.0, 0.0, 0.0, 0.0, 1.0),
                                    coords,
                                });
                            }
                        }

                        if dmg == UNBREAKABLE { continue; }
                        let safe_hp = if is_pois_m { 70 } else { 1 };
                        if (dmg as i64) >= s.hp - safe_hp { continue; }
                        if is_pois_m && !has_pw && !(has_doc && s.money >= 100) { continue; }
                        if is_weak_m && !has_ww { continue; }

                        let is_boss = e.not_bomb || door_tag > 0;
                        let sage_ready = is_sage && s.proof_lv == 3 && dmg < 0 && s.def >= e.atk && s.atk <= if eid == sw.e_e336 { 931 } else { e.def };
                        let prio = if sage_ready {
                            980_000 + (-dmg as i64).min(300_000)
                        } else if is_boss {
                            870_000 - (dmg.max(0) as i64).min(200_000)
                        } else {
                            750_000 - (dmg as i64).clamp(-200_000, 200_000) + ((mon + ex * 2) as i64) * 4
                                + if n.on_main_spine { 40_000 } else { 0 }
                                + if unlocks_new { 20_000 } else { 0 }
                        };
                        cands.push(CandEntry {
                            prio, act: SlotAction::Node(nid, false), ttype: TOK_ENEMY,
                            feat: make_base_feat(TOK_ENEMY, dmg, mon, ex, is_boss, is_pois_m, is_weak_m, sage_ready, 0.0, 0.0, 0.0, 0.0, 0.0),
                            coords,
                        });
                    }
                    _ => {}
                }
            }
        }

        if cands.len() > MAX_FRONTIER_SLOTS {
            cands.sort_by(|a, b| b.prio.cmp(&a.prio));
            cands.truncate(MAX_FRONTIER_SLOTS);
        }
        for (i, c) in cands.into_iter().enumerate() {
            self.slots[i] = c.act;
            self.slot_types[i] = c.ttype;
            self.slot_mask[i] = 1;
            self.slot_feats[i] = c.feat;
            self.slot_coords[i] = c.coords;
        }

        // 3. Shop economy tokens at fixed slots 64..78
        if !s.poison && !trapped {
            // Precompute marginal damage reduction from +6 ATK and +6 DEF on sampled frontier enemies
            let eval_sample = |st: &GraphState, ce: &mut CombatEngine| -> f32 {
                let mut tot = 0.0f32;
                for i in 0..n_sample_en {
                    let eu = sample_en[i].0;
                    let d = st.calc_enemy_dmg(wd, ce, eu);
                    if d == UNBREAKABLE { tot += 8000.0; }
                    else { tot += d.max(0).min(8000) as f32; }
                }
                tot
            };
            let base_d = if n_sample_en > 0 { eval_sample(s, ce) } else { 0.0 };
            let mut s_tmp = s.clone();
            s_tmp.atk += 6;
            let drop_a6 = if n_sample_en > 0 { (base_d - eval_sample(&s_tmp, ce)).max(0.0) / 2000.0 } else { 0.0 };
            s_tmp.atk -= 6;
            s_tmp.def += 6;
            let drop_d6 = if n_sample_en > 0 { (base_d - eval_sample(&s_tmp, ce)).max(0.0) / 2000.0 } else { 0.0 };

            let c3 = 20 + s.t3;
            let cb = 50 + 2 * s.tb;
            let cheapest_hp_is_3f = !s.has_shop(SHOP_B5F) || (500 * cb >= 800 * c3);
            let cheapest_st_is_b5 = s.has_shop(SHOP_B5F) && (!s.has_shop(SHOP_3F) || cb <= 2 * c3 + 1);

            for (idx, &(sid, ch)) in SHOP_ACTIONS.iter().enumerate() {
                if !s.has_shop(sid) { continue; }
                let (legal, gold_c, exp_c, ghp, gatk, gdef, glv, gkey, mdrop, is_cheap) = match (sid, ch) {
                    (SHOP_3F, 0) => (s.money >= c3, c3, 0, 500, 0, 0, 0, 0, 0.0, cheapest_hp_is_3f),
                    (SHOP_3F, 1) => (s.money >= c3, c3, 0, 0, 3, 0, 0, 0, drop_a6 * 0.5, !cheapest_st_is_b5),
                    (SHOP_3F, 2) => (s.money >= c3, c3, 0, 0, 0, 3, 0, 0, drop_d6 * 0.5, !cheapest_st_is_b5),
                    (SHOP_B5F, 0) => (s.money >= cb, cb, 0, 800, 0, 0, 0, 0, 0.0, !cheapest_hp_is_3f),
                    (SHOP_B5F, 1) => (s.money >= cb, cb, 0, 0, 6, 0, 0, 0, drop_a6, cheapest_st_is_b5),
                    (SHOP_B5F, 2) => (s.money >= cb, cb, 0, 0, 0, 6, 0, 0, drop_d6, cheapest_st_is_b5),
                    (SHOP_7F, 0) => (s.exp >= 70, 0, 70, 250, 3, 3, 1, 0, (drop_a6 + drop_d6) * 0.5, !s.has_shop(SHOP_B7F)),
                    (SHOP_7F, 1) => (s.exp >= 20, 0, 20, 0, 1, 0, 0, 0, drop_a6 / 6.0, false),
                    (SHOP_7F, 2) => (s.exp >= 20, 0, 20, 0, 0, 2, 0, 0, drop_d6 / 3.0, false),
                    (SHOP_B7F, 0) => (s.exp >= 190, 0, 190, 600, 10, 10, 3, 0, (drop_a6 + drop_d6) * 1.6, true),
                    (SHOP_B7F, 1) => (s.exp >= 50, 0, 50, 0, 3, 0, 0, 0, drop_a6 * 0.5, false),
                    (SHOP_B7F, 2) => (s.exp >= 50, 0, 50, 0, 0, 5, 0, 0, drop_d6 * 0.83, s.lv >= 35),
                    (SHOP_KEY, 0) => (s.money >= 20 && s.yk == 0, 20, 0, 0, 0, 0, 0, 1, 0.0, false),
                    (SHOP_KEY, 1) => (s.money >= 80 && s.bk == 0, 80, 0, 0, 0, 0, 0, 1, 0.0, false),
                    (SHOP_ACQ, 0) => (s.yk > 1 && b25_now, -10, 0, 0, 0, 0, 0, -1, 0.0, false),
                    (SHOP_ACQ, 1) => (s.bk >= 1 && b25_now, -40, 0, 0, 0, 0, 0, -1, 0.0, false),
                    (SHOP_ACQ, 2) => (s.rk >= 1, -500, 0, 0, 0, 0, 0, -1, 0.0, false),
                    (SHOP_DOOR, 0) => (s.money >= 150 && s.kd == 0, 150, 0, 0, 0, 0, 0, 1, 0.0, false),
                    _ => (false, 0, 0, 0, 0, 0, 0, 0, 0.0, false),
                };
                if !legal { continue; }
                let slot = SHOP_SLOT_START + idx;
                self.slots[slot] = SlotAction::Shop(sid, ch);
                self.slot_types[slot] = TOK_SHOP;
                self.slot_mask[slot] = 1;
                let mut f = [0.0f32; ACTION_DIM];
                f[TOK_SHOP as usize] = 1.0;
                f[6] = gold_c as f32 / 300.0;
                f[7] = exp_c as f32 / 200.0;
                f[8] = ghp as f32 / 800.0;
                f[9] = gatk as f32 / 10.0;
                f[10] = gdef as f32 / 10.0;
                f[11] = glv as f32 / 3.0;
                f[12] = gkey as f32;
                f[13] = mdrop.min(4.0);
                f[14] = if is_cheap { 1.0 } else { 0.0 };
                f[15] = sid as f32 / 6.0;
                f[16] = ch as f32 / 2.0;
                f[17] = idx as f32 / (NUM_SHOP_SLOTS as f32 - 1.0);
                f[18] = s.atk as f32 / ((s.atk + s.def).max(1) as f32);
                f[19] = (s.hp.max(0) as f32 / (s.hp.max(0) as f32 + 2000.0)).clamp(0.0, 1.0);
                f[20] = if b25_now { 1.0 } else { 0.0 };
                f[21] = if sp_b18_now && sp_m7_now && b25_now && s.i337 { 1.0 } else { 0.0 };
                f[22] = if s.ac >= 150 { 1.0 } else { 0.0 };
                f[23] = if any_unbreakable { 1.0 } else { 0.0 };
                f[24] = if min_fr_en_dmg != i32::MAX && (min_fr_en_dmg as i64) >= s.hp - 30 { 1.0 } else { 0.0 };
                f[25] = if endgame_search { 1.0 } else { 0.0 };
                f[26] = ph as f32 / 5.0;
                f[27] = if s.is_node_opened(sw.m10_rd2) { 1.0 } else { 0.0 };
                self.slot_feats[slot] = f;
            }
        }

        // 4. Endgame terminal action at slot 79
        let ready_basic = sp_b18_now && sp_m7_now && b25_now && s.i337 && !s.poison && !s.weak;
        if ready_basic {
            let vd = ce.calc_damage_cached(
                sw.e_vamp, &wd.enemies[sw.e_vamp],
                s.atk + 2, s.def + 2, s.agi, s.cri, s.ac, s.dc,
                s.proof_type, s.proof_lv, s.amulet, 0,
            );
            let can_pure_win = (s.yk >= 1 || (s.has_shop(SHOP_KEY) && s.money >= 20))
                && (s.kd >= 1 || (s.has_shop(SHOP_DOOR) && s.money >= 150))
                && vd != UNBREAKABLE
                && (s.hp * 4 + 800 > vd as i64);

            let legal_end = if endgame_search {
                true
            } else {
                can_pure_win
            };
            if legal_end {
                self.slots[ENDGAME_SLOT] = SlotAction::Endgame;
                self.slot_types[ENDGAME_SLOT] = TOK_ENDGAME;
                self.slot_mask[ENDGAME_SLOT] = 1;
                let mut f = [0.0f32; ACTION_DIM];
                f[0] = 1.0;
                f[6] = if vd == UNBREAKABLE { 2.0 } else { (1.0 + vd.max(0) as f32).ln() * 0.1 };
                let proj_hp = if vd == UNBREAKABLE { 0 } else { (s.hp * 4 + 800 - vd as i64).max(0) };
                f[7] = (1.0 + proj_hp as f32).ln() * 0.08;
                f[8] = if can_pure_win { 1.0 } else { 0.0 };
                f[9] = if s.ac >= 150 { 1.0 } else { 0.0 };
                f[10] = if s.is_node_opened(sw.m10_rd2) { 1.0 } else { 0.0 };
                f[11] = (s.money as f32 / 3000.0).min(3.0);
                f[12] = (s.exp as f32 / 1000.0).min(3.0);
                f[13] = if endgame_search { 1.0 } else { 0.0 };
                let has_unspent = s.money >= 20 + s.t3 || s.money >= 50 + 2 * s.tb || s.exp >= 70 || s.rk > 0 || s.bk > 0 || s.yk > 1;
                f[14] = if has_unspent { 1.0 } else { 0.0 };
                self.slot_feats[ENDGAME_SLOT] = f;
            }
        }
    }

    /// Execute exact Phase 5 Joint Endgame DP (Agent A handoff, identical to graph_opt.rs!)
    fn run_endgame_dp(&mut self, sw: &SharedWorld, ce: &mut CombatEngine) -> bool {
        let wd = &sw.wd;
        let wg = &sw.wg;
        let s = &mut self.s;
        s.push(GraphAct::BeginEndgameOpt);
        let _ = s.ensure_kd(1);
        let _ = s.ensure_yk(1);
        if s.has_shop(SHOP_ACQ) {
            while s.rk > 0 { if !s.shop_buy(SHOP_ACQ, 2) { break; } }
            while s.bk > 0 { if !s.shop_buy(SHOP_ACQ, 1) { break; } }
            while s.yk > 1 { if !s.shop_buy(SHOP_ACQ, 0) { break; } }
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
            let vd = ce.calc_damage_cached(sw.e_vamp, &wd.enemies[sw.e_vamp], fa + 2, fd + 2, st.agi, st.cri, st.ac, st.dc, pt, plv, st.amulet, 0);
            if vd == UNBREAKABLE { return (i64::MIN, UNBREAKABLE); }
            (hp * 4 + 800 - vd as i64, vd)
        };

        let mut best_final = i64::MIN;
        let mut best_plan = (0i32, 0i32, 0i32, 0i32, 0i32);
        let max_lv = (s.exp / 190).min(20);
        let max_de = (s.exp / 50).min(80);
        let max_ae = (s.exp / 50).min(60);
        let ga_cri = ((1203 - s.ac - s.atk).max(0) + 2) / 3;
        let ga_br = ((1206 - s.atk).max(0) + 2) / 3;
        let gd_wl = ((1506 + s.dc - s.def).max(0) + 2) / 3;
        let gd_mx = (gd_wl + 6).clamp(60, 220);

        for de in (0..=max_de).step_by(2) {
            for ga in [0, ga_cri, ga_cri + 1] {
                for gd in (0..=gd_mx).step_by(4) {
                    let (v, _) = eval_end(s, ce, 0, de, 0, ga, gd);
                    if v > best_final { best_final = v; best_plan = (0, de, 0, ga, gd); }
                }
            }
        }
        for lv_b in (0..=max_lv).step_by(2) {
            for ga in (0..=(ga_br + 90).min(180)).step_by(6) {
                for gd in (0..=gd_mx).step_by(8) {
                    let (v, _) = eval_end(s, ce, lv_b, 0, 0, ga, gd);
                    if v > best_final { best_final = v; best_plan = (lv_b, 0, 0, ga, gd); }
                }
            }
        }
        for ae in (0..=max_ae).step_by(2) {
            for ga in [0, ga_cri, ga_cri + 1] {
                for gd in (0..=gd_mx).step_by(6) {
                    let (v, _) = eval_end(s, ce, 0, 0, ae, ga, gd);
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
                    let (v, _) = eval_end(s, ce, nl, nde, nae, nga, ngd);
                    if v > best_final { best_final = v; best_plan = (nl, nde, nae, nga, ngd); imp = true; }
                }
            }
        }
        if best_final <= 0 { return false; }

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

        s.hp *= 2; s.push(GraphAct::TakeSuperPotion(wg.node_sp_b18));
        s.hp *= 2; s.push(GraphAct::TakeSuperPotion(wg.node_sp_mota7));
        s.atk += 2; s.def += 2; s.hp += 800;
        let vd = s.calc_enemy_dmg(wd, ce, sw.e_vamp);
        if vd == UNBREAKABLE { return false; }
        s.hp -= vd as i64;
        s.vamp_dmg = vd;
        s.won = s.hp > 0;
        if s.won { s.push(GraphAct::WinBase25); }
        s.won
    }

    fn terminal_reward(&self, sw: &SharedWorld) -> f32 {
        if self.s.won {
            let (ref_hp, scale) = match self.emblem {
                PROOF_SAGE => (14_000_000.0f64, 4_000_000.0f64),
                PROOF_BRAVE => (115_000.0f64, 12_000.0f64),
                _ => (44_000.0f64, 5_000.0f64),
            };
            let bonus = ((self.s.hp as f64 - ref_hp) / scale).clamp(-0.6, 3.5) as f32;
            2.0 + bonus
        } else {
            let prog = self.compute_progress(sw);
            -1.0 + 0.65 * prog
        }
    }

    fn step_action(&mut self, sw: &SharedWorld, ce: &mut CombatEngine, action_idx: usize, endgame_search: bool) -> (f32, bool, i64, bool) {
        if self.done {
            return (0.0, true, self.final_hp, self.s.won);
        }
        let wd = &sw.wd;
        let wg = &sw.wg;
        self.steps += 1;

        let act = if action_idx < MAX_TOKENS && self.slot_mask[action_idx] != 0 {
            self.slots[action_idx]
        } else {
            SlotAction::None
        };

        let mut ok = false;
        match act {
            SlotAction::Node(nid, use_knife) => {
                let n = &wg.nodes[nid as usize];
                if use_knife {
                    if self.s.kn > 0 {
                        self.s.kn -= 1;
                        if self.s.kn == 0 { self.s.i337 = true; }
                        self.s.money += 1; self.s.exp += 1;
                        if let NodeKind::Enemy { door_tag, .. } = n.kind {
                            if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                        }
                        self.s.mark_node_opened(wg, nid, true);
                        self.s.push(GraphAct::KnifeNode(nid));
                        ok = true;
                    }
                } else {
                    match n.kind {
                        NodeKind::YellowDoor => {
                            if self.s.ensure_yk(1) { self.s.yk -= 1; self.s.mark_node_opened(wg, nid, true); self.s.push(GraphAct::OpenNode(nid)); ok = true; }
                        }
                        NodeKind::BlueDoor => {
                            if self.s.ensure_bk(1) { self.s.bk -= 1; self.s.mark_node_opened(wg, nid, true); self.s.push(GraphAct::OpenNode(nid)); ok = true; }
                        }
                        NodeKind::RedDoor => {
                            if self.s.rk >= 1 { self.s.rk -= 1; self.s.mark_node_opened(wg, nid, true); self.s.push(GraphAct::OpenNode(nid)); ok = true; }
                        }
                        NodeKind::GreenDoor => {
                            if self.s.gk >= 1 { self.s.gk -= 1; self.s.mark_node_opened(wg, nid, true); self.s.push(GraphAct::OpenNode(nid)); ok = true; }
                        }
                        NodeKind::KeyDoor => {
                            if self.s.ensure_kd(1) && self.s.ensure_yk(1) {
                                self.s.kd -= 1; self.s.yk -= 1;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                        }
                        NodeKind::Lava => {
                            let lc = if self.s.shoes { 0 } else { wd.values.lava_damage as i64 };
                            if self.s.hp > lc {
                                self.s.hp -= lc;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                        }
                        NodeKind::Special(ev) => match ev {
                            SpecialEvent::NpcMain4Hp if self.s.money >= 15 => {
                                self.s.money -= 15; self.s.hp += 200;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                            SpecialEvent::NpcMain5Atk if self.s.money >= 40 => {
                                self.s.money -= 40; self.s.atk += 4;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                            SpecialEvent::NpcBase16Amulet if self.s.money >= 700 => {
                                self.s.money -= 700; self.s.amulet = true;
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                            SpecialEvent::PortalBase17Mota7 => {
                                self.s.atk += wd.values.sword[3];
                                self.s.ac += 40;
                                self.s.unlock_region(wg, wg.region_mota7);
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                            SpecialEvent::PortalMain10Mota10 if self.s.flag_10f => {
                                if self.s.ensure_kd(1) && self.s.ensure_yk(1) {
                                    self.s.kd -= 1; self.s.yk -= 1;
                                    self.s.unlock_region(wg, wg.region_mota10);
                                    self.s.mark_node_opened(wg, nid, true);
                                    self.s.push(GraphAct::OpenNode(nid));
                                    ok = true;
                                }
                            }
                            _ => {}
                        },
                        NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                            let (dmg, mon, ex) = self.s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if dmg != UNBREAKABLE && (dmg as i64) < self.s.hp {
                                self.s.hp -= dmg as i64;
                                self.s.money += mon; self.s.exp += ex;
                                self.s.aud_en_gold += mon; self.s.aud_en_exp += ex;
                                let sp = wd.enemies[eid as usize].sp_mask;
                                if (sp & (1u64 << 12)) != 0 {
                                    self.s.trigger_debuff(true, true);
                                    self.last_poison_floor = unpack_cell(n.cell as usize).0;
                                }
                                if (sp & (1u64 << 13)) != 0 { self.s.trigger_debuff(true, false); }
                                if door_tag > 0 { self.s.door_cnt[door_tag as usize] += 1; }
                                self.s.mark_node_opened(wg, nid, true);
                                self.s.push(GraphAct::OpenNode(nid));
                                ok = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            SlotAction::Shop(sid, ch) => {
                ok = self.s.shop_buy(sid, ch);
            }
            SlotAction::Endgame => {
                if endgame_search {
                    let _ = self.run_endgame_dp(sw, ce);
                } else {
                    // Agent B Pure Neural finish: ZERO search! Uses hero's exact neural-built stats & HP!
                    let _ = self.s.ensure_kd(1);
                    let _ = self.s.ensure_yk(1);
                    self.s.hp *= 2; self.s.push(GraphAct::TakeSuperPotion(wg.node_sp_b18));
                    self.s.hp *= 2; self.s.push(GraphAct::TakeSuperPotion(wg.node_sp_mota7));
                    self.s.atk += 2; self.s.def += 2; self.s.hp += 800;
                    let vd = self.s.calc_enemy_dmg(wd, ce, sw.e_vamp);
                    if vd != UNBREAKABLE {
                        self.s.hp -= vd as i64;
                        self.s.vamp_dmg = vd;
                        self.s.won = self.s.hp > 0;
                        if self.s.won { self.s.push(GraphAct::WinBase25); }
                    }
                }
                self.done = true;
                ok = true;
            }
            SlotAction::None => {
                self.done = true;
            }
        }

        if !ok {
            self.done = true;
        }
        if !self.done {
            self.advance_auto_free(sw, ce);
        }
        if self.steps >= MAX_EPISODE_STEPS && !self.done {
            self.done = true;
        }
        self.build_observation(sw, ce, endgame_search);

        // If no legal action remains, terminate cleanly
        if !self.done && !self.slot_mask.iter().any(|&m| m != 0) {
            self.done = true;
        }

        let new_prog = self.compute_progress(sw);
        let mut reward = (new_prog - self.prev_progress) * 0.25;
        self.prev_progress = new_prog;

        if self.done {
            self.final_hp = if self.s.won { self.s.hp } else { 0 };
            self.last_actions = self.s.actions.clone();
            self.last_won = self.s.won;
            self.last_final_hp = self.final_hp;
            reward += self.terminal_reward(sw);
        }

        (reward, self.done, self.final_hp, self.s.won)
    }

    /// Built-in Teacher Policy inside the exact same 80-slot RL action space!
    /// Used to generate diverse BC replays AND Agent A confidence-repair safety checks!
    fn teacher_action(&self, sw: &SharedWorld, ce: &mut CombatEngine, g: &GraphGenome, endgame_search: bool) -> i32 {
        let wd = &sw.wd;
        let wg = &sw.wg;
        let s = &self.s;
        let ph = self.phase();
        let is_sage = self.emblem == PROOF_SAGE;
        let trapped = self.trapped_main10(sw);
        let sp_b18_now = s.is_node_frontier(wg.node_sp_b18);
        let sp_m7_now = s.is_node_frontier(wg.node_sp_mota7);
        let b25_now = s.is_node_frontier(wg.node_base25_portal);
        let mota10_done = g.skip_mota10 || s.is_node_opened(sw.m10_rd2);
        let ready_end = sp_b18_now && sp_m7_now && b25_now && s.i337 && s.ac >= 150 && mota10_done;

        let find_shop_slot = |sid: usize, ch: i8| -> Option<i32> {
            for (i, &(ts, tc)) in SHOP_ACTIONS.iter().enumerate() {
                if ts == sid && tc == ch && self.slot_mask[SHOP_SLOT_START + i] != 0 {
                    return Some((SHOP_SLOT_START + i) as i32);
                }
            }
            None
        };

        // Dynamic Sage healing ladder ceiling
        let mut sage_atk_cap = 1198i32;
        let mut sage_need_def = 0i32;
        let mut sage_def_cap = 1503i32;
        let mut sage_has_soldier_fr = false;
        let mut sage_has_golden_now = false;
        if is_sage {
            let mut rem_cnt = [0u16; 10];
            for &(nid, eid, cap_e, e_atk) in &sw.sage_healers {
                if s.is_node_opened(nid) { continue; }
                let idx = if eid == sw.e_soldier { 0 }
                    else if eid == sw.e_mdrag { 1 }
                    else if eid == sw.e_rknight { 2 }
                    else if eid == sw.e_wghost { 3 }
                    else if eid == sw.e_rsword { 4 }
                    else if eid == sw.e_rguard { 5 }
                    else if eid == sw.e_e336 { 6 }
                    else if eid == sw.e_pbat { 7 }
                    else if eid == sw.e_pzomb { 8 }
                    else { 9 };
                rem_cnt[idx] += 1;
                if s.proof_lv == 3 && s.is_node_frontier(nid) && s.atk <= cap_e {
                    if eid == sw.e_soldier { sage_has_soldier_fr = true; }
                    let dc_cap = e_atk + s.dc;
                    if s.def <= dc_cap {
                        if cap_e < sage_atk_cap { sage_atk_cap = cap_e; sage_need_def = e_atk; sage_def_cap = dc_cap; }
                        else if cap_e == sage_atk_cap && dc_cap < sage_def_cap { sage_need_def = e_atk; sage_def_cap = dc_cap; }
                    }
                    if s.def >= e_atk && s.def <= dc_cap {
                        let d = s.calc_enemy_dmg(wd, ce, eid as usize);
                        if d < -1500 && (wd.enemies[eid as usize].sp_mask & ((1u64 << 12) | (1u64 << 13))) == 0 {
                            sage_has_golden_now = true;
                        }
                    }
                }
            }
            let tier_specs: [(usize, u16, i32, i32); 10] = [
                (0, 6, 560, 602), (2, 5, 677, 737), (3, 2, 753, 802), (1, 1, 668, 891),
                (4, 1, 770, 894), (5, 3, 860, 651), (7, 1, 950, 971), (8, 1, 951, 1083),
                (9, 1, 1030, 1118), (6, 1, 931, 1400),
            ];
            for &(ti, min_rem, cap_e, need_d) in &tier_specs {
                if rem_cnt[ti] >= min_rem && s.atk <= cap_e {
                    if cap_e < sage_atk_cap { sage_atk_cap = cap_e; }
                    if s.proof_lv == 3 && sage_need_def == 0 && s.def <= need_d + s.dc { sage_need_def = need_d; }
                    break;
                }
            }
        }

        // Check special optional NPCs first (PortalBase17Mota7, PortalMain10Mota10, Amulet, M4/M5)
        for i in 0..MAX_FRONTIER_SLOTS {
            if self.slot_mask[i] == 0 { continue; }
            if let SlotAction::Node(nid, false) = self.slots[i] {
                if let NodeKind::Special(ev) = wg.nodes[nid as usize].kind {
                    match ev {
                        SpecialEvent::PortalBase17Mota7 => {
                            let hold_s4 = is_sage && s.proof_lv == 3 && sage_has_soldier_fr && s.atk <= 560 && s.atk + wd.values.sword[3] > 560;
                            if !hold_s4 { return i as i32; }
                        }
                        SpecialEvent::PortalMain10Mota10 if !g.skip_mota10 && (!is_sage || s.ac >= 150) => {
                            return i as i32;
                        }
                        SpecialEvent::NpcBase16Amulet if g.buy_amulet => return i as i32,
                        SpecialEvent::NpcMain4Hp if g.buy_m4_hp => return i as i32,
                        SpecialEvent::NpcMain5Atk if g.buy_m5_atk => return i as i32,
                        _ => {}
                    }
                }
            }
        }

        let sh4_done = !g.buy_shield4 || s.is_node_opened(sw.sh4_rd);
        let need_rk_m9: i16 = if s.ac >= 150 { 0 } else { 2 };
        let need_rk_m10: i16 = if mota10_done { 0 } else { 2 };
        let reserve_rk: i16 = if ph <= 2 { g.sell_rk_early } else { (if !sh4_done { 3 } else { 0 }) + need_rk_m9 + need_rk_m10 };

        // Step B: Shop decisions!
        if !s.poison && !trapped {
            if s.rk > reserve_rk && s.money < 240 && !ready_end {
                if let Some(sl) = find_shop_slot(SHOP_ACQ, 2) { return sl; }
            }
            let has_pw_b = s.has_frontier_kind(wg, NodeKind::PoisonWine);
            let has_doc_b = s.has_frontier_kind(wg, NodeKind::Special(SpecialEvent::NpcBase9Doctor));
            let doc_res = if !has_pw_b && has_doc_b { 100 } else { 0 };
            let exp_res = if self.emblem == PROOF_TYRANT && s.proof_lv == 2 && s.lv >= 35 { 100 } else { 0 };
            let key_res = if s.has_shop(SHOP_KEY) { if s.yk == 0 { 40 } else if s.yk == 1 { 20 } else { 0 } } else { 0 };
            let m10_res = if ph >= 5 && !g.skip_mota10 && s.flag_10f && !s.is_reg_unlocked(wg.region_mota10) && s.kd == 0 { 190 } else { 0 };
            let gold_res = key_res.max(doc_res).max(m10_res).max(if self.emblem == PROOF_BRAVE && s.proof_lv == 1 && s.lv >= 18 { 500 } else { 0 });

            if ph == 1 && s.lv < g.p1_max_lv && s.exp >= 70 {
                if let Some(sl) = find_shop_slot(SHOP_7F, 0) { return sl; }
            } else if s.has_shop(SHOP_B7F) {
                let atk_room = self.emblem == PROOF_TYRANT
                    || (if is_sage {
                        if s.ac >= 150 { s.atk + 10 <= 1052 && s.def + 10 <= 1503 }
                        else { s.atk + 10 <= sage_atk_cap.min(g.late_atk_cap) && (s.proof_lv < 3 || s.def < sage_need_def || s.def + 10 <= sage_def_cap) }
                    } else { s.atk < (if s.ac >= 150 { g.late_atk_cap + 50 } else { g.late_atk_cap }) });
                let want_lv = s.lv < 35 || (g.use_b7f_lv_post35 && atk_room && s.aud_b7f_lv < g.max_b7f_lv_post35 as u16 + 14);
                if want_lv && s.exp >= 190 + exp_res {
                    if let Some(sl) = find_shop_slot(SHOP_B7F, 0) { return sl; }
                } else if (s.lv == 19 || s.lv == 34) && s.exp >= 70 + exp_res {
                    if let Some(sl) = find_shop_slot(SHOP_7F, 0) { return sl; }
                } else if s.lv >= 35 && !want_lv && s.def + 5 <= (if is_sage {
                    sage_def_cap.min(if s.atk < 753 { 815 } else if s.atk < 771 { 908 } else if s.atk < 851 { 982 } else if s.atk < 891 { 1094 } else if s.ac < 150 { 1400 } else { 1465 })
                } else { g.late_def_goal }) && s.exp >= 50 + exp_res {
                    if let Some(sl) = find_shop_slot(SHOP_B7F, 2) { return sl; }
                }
            }

            let pick_cheapest_shop = |ch: i8| -> Option<i32> {
                let c3 = 20 + s.t3;
                let cb = 50 + 2 * s.tb;
                if ch == 0 {
                    if s.has_shop(SHOP_3F) && s.money >= c3 + gold_res && (!s.has_shop(SHOP_B5F) || 500 * cb >= 800 * c3) {
                        return find_shop_slot(SHOP_3F, 0);
                    }
                    if s.has_shop(SHOP_B5F) && s.money >= cb + gold_res { return find_shop_slot(SHOP_B5F, 0); }
                    if s.has_shop(SHOP_3F) && s.money >= c3 + gold_res { return find_shop_slot(SHOP_3F, 0); }
                    return None;
                }
                if s.has_shop(SHOP_B5F) && s.money >= cb + gold_res && (!s.has_shop(SHOP_3F) || cb <= 2 * c3 + 1) {
                    return find_shop_slot(SHOP_B5F, ch);
                }
                if s.has_shop(SHOP_3F) && s.money >= c3 + gold_res { return find_shop_slot(SHOP_3F, ch); }
                if s.has_shop(SHOP_B5F) && s.money >= cb + gold_res { return find_shop_slot(SHOP_B5F, ch); }
                None
            };

            let hold_for_x4 = ready_end && s.atk >= 1052 && s.def >= g.late_def_goal.min(1345);
            if !hold_for_x4 && (s.has_shop(SHOP_3F) || s.has_shop(SHOP_B5F)) {
                let mut need_boss_hp = false;
                if ph == 5 && s.atk >= 950 && s.hp < 4200 {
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
                                    if d != UNBREAKABLE && d < 3800 && (d as i64) >= s.hp - 250 { need_boss_hp = true; }
                                }
                            }
                        }
                    }
                }
                if need_boss_hp {
                    if let Some(sl) = pick_cheapest_shop(0) { return sl; }
                } else if ph == 1 && s.hp < g.p1_hp_min as i64 && s.def < 165 {
                    if let Some(sl) = pick_cheapest_shop(0) { return sl; }
                } else if ph == 5 && !b25_now && s.ac >= 150 && mota10_done && s.hp < 1020 {
                    if let Some(sl) = pick_cheapest_shop(0) { return sl; }
                } else if ph >= 2 && s.hp < 260 {
                    if let Some(sl) = pick_cheapest_shop(0) { return sl; }
                } else {
                    let a_cap_raw = match ph {
                        1 => g.p1_atk_target,
                        2 => if is_sage { 340 } else { 380 },
                        3 => g.pre_b14_atk,
                        4 => if s.proof_lv >= 3 { g.late_atk_cap } else { g.pre_b18_atk },
                        _ => if s.ac >= 150 { (g.late_atk_cap + 50).max(1052) } else { g.late_atk_cap },
                    };
                    let a_cap = if is_sage && s.proof_lv == 3 { if s.ac >= 150 { 1052 } else { a_cap_raw.min(sage_atk_cap) } } else { a_cap_raw };
                    let d_cap_raw = match ph {
                        1 => g.p1_def_target,
                        2 => 440,
                        3 => g.pre_b14_def,
                        4 => if is_sage && s.proof_lv >= 3 {
                            if s.atk < 753 { 815 } else if s.atk < 771 { 908 } else if s.atk < 851 { 982 } else if s.atk < 891 { 1094 } else { 1300 }
                        } else if s.proof_lv >= 3 {
                            g.pre_b18_def.max(sage_need_def).min(g.late_def_goal)
                        } else {
                            g.pre_b18_def.min(g.late_def_goal)
                        },
                        _ => if is_sage {
                            if s.atk < 753 { 815 } else if s.atk < 771 { 908 } else if s.atk < 851 { 982 } else if s.atk < 891 { 1094 } else if s.ac < 150 { 1260 } else { 1300 }
                        } else { g.late_def_goal },
                    };
                    let d_cap = if is_sage && s.proof_lv == 3 { d_cap_raw.min(sage_def_cap) } else { d_cap_raw };

                    let mut sage_need_atk_break = false;
                    if is_sage && s.proof_lv == 3 {
                        let mut any_br = false;
                        let mut any_un = false;
                        for w in 0..NODE_WORDS {
                            let mut bits = s.frontier_node[w];
                            while bits != 0 {
                                let tz = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                let nid = (w * 64 + tz) as u16;
                                if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                                    if eid == sw.e_sr && s.kn > 0 { continue; }
                                    let d = s.calc_enemy_dmg(wd, ce, eid as usize);
                                    if d == UNBREAKABLE { any_un = true; } else if d <= 2000 { any_br = true; }
                                }
                            }
                        }
                        if any_un && !any_br { sage_need_atk_break = true; }
                    }

                    if is_sage && s.proof_lv == 3 && (sage_need_atk_break || (s.ac >= 150 && s.atk < 1052)) {
                        if let Some(sl) = pick_cheapest_shop(1) { return sl; }
                    } else if is_sage && s.proof_lv == 3 && sage_need_def > 0 && s.def < sage_need_def.min(d_cap) {
                        if s.def + 6 > sage_def_cap && s.has_shop(SHOP_3F) && s.money >= 20 + s.t3 + gold_res {
                            if let Some(sl) = find_shop_slot(SHOP_3F, 2) { return sl; }
                        } else if let Some(sl) = pick_cheapest_shop(2) { return sl; }
                    } else if s.atk < a_cap || (s.def + 3 <= d_cap && (!is_sage || s.proof_lv < 3 || s.def < sage_need_def)) {
                        // Collect up to 8 CHEAPEST non-zero frontier enemies (matching graph_opt.rs!)
                        let mut f_en: [(usize, i32); 8] = [(0, i32::MAX); 8];
                        let mut nf = 0usize;
                        let mut min_fr_dmg = i32::MAX;
                        for w in 0..NODE_WORDS {
                            let mut bits = s.frontier_node[w];
                            while bits != 0 {
                                let tz = bits.trailing_zeros() as usize;
                                bits &= bits - 1;
                                let nid = (w * 64 + tz) as u16;
                                if sw.wrong_mota5(self.emblem, nid) { continue; }
                                if let NodeKind::Enemy { eid, .. } = wg.nodes[nid as usize].kind {
                                    let eu = eid as usize;
                                    let d = s.calc_enemy_dmg(wd, ce, eu);
                                    if d == 0 { continue; }
                                    let is_boss = wd.enemies[eu].not_bomb;
                                    if !is_boss && (wd.enemies[eu].sp_mask & (1u64 << 13)) == 0 && d < min_fr_dmg {
                                        min_fr_dmg = d;
                                    }
                                    let sk = if is_boss { 0 } else { d };
                                    if nf < 8 {
                                        f_en[nf] = (eu, sk);
                                        nf += 1;
                                    } else {
                                        let mut wi = 0;
                                        for j in 1..8 { if f_en[j].1 > f_en[wi].1 { wi = j; } }
                                        if sk < f_en[wi].1 { f_en[wi] = (eu, sk); }
                                    }
                                }
                            }
                        }
                        let need_hp_break = nf > 0 && min_fr_dmg != UNBREAKABLE && min_fr_dmg != i32::MAX
                            && ((min_fr_dmg as i64) >= s.hp - 30)
                            && (if ph == 1 { s.hp < 2000 } else { s.hp < 2800 });

                        let ch = if need_hp_break {
                            let best_e = f_en[..nf].iter().min_by_key(|x| s.calc_enemy_dmg(wd, ce, x.0)).unwrap().0;
                            let cur_d = s.calc_enemy_dmg(wd, ce, best_e);
                            let step_st = if s.has_shop(SHOP_B5F) { 6 } else { 3 };
                            let step_hp = if s.has_shop(SHOP_B5F) { 800 } else { 500 };
                            let mut st = s.clone();
                            st.atk += step_st; let da = cur_d.saturating_sub(st.calc_enemy_dmg(wd, ce, best_e)); st.atk -= step_st;
                            st.def += step_st; let dd = cur_d.saturating_sub(st.calc_enemy_dmg(wd, ce, best_e));
                            if step_hp >= da && step_hp >= dd { 0 } else if da >= dd && (!is_sage || s.atk + step_st <= a_cap) { 1 } else { 2 }
                        } else if ph == 5 && s.ac < 150 && s.atk < (if is_sage { 931 } else { 965 }) && s.atk < a_cap { 1 }
                        else if ph == 5 && s.ac >= 150 && s.atk < 1052 { 1 }
                        else if s.atk >= a_cap { 2 }
                        else if is_sage && s.proof_lv == 3 && s.def < d_cap && !sage_need_atk_break && s.atk + s.ac >= sage_atk_cap { 2 }
                        else if s.def >= d_cap { 1 }
                        else if ph == 1 && s.atk < 58 && f_en[..nf].iter().any(|&(eu, _)| wd.enemies[eu].def >= s.atk) { 1 }
                        else if nf > 0 {
                            let eval_f = |st: &GraphState, ce: &mut CombatEngine| -> i64 {
                                let mut tot = 0i64;
                                for k in 0..nf {
                                    let eu = f_en[k].0;
                                    let e = &wd.enemies[eu];
                                    let d = st.calc_enemy_dmg(wd, ce, eu);
                                    let wt: i64 = if e.not_bomb { 4 } else { 1 };
                                    if d == UNBREAKABLE {
                                        let gap = (e.def + 1 - st.atk).max(1) as i64;
                                        tot += wt * (50_000 + gap * 800);
                                    } else if d > 200 && st.atk <= e.def && (e.sp_mask & ((1u64 << 3) | (1u64 << 31))) == 0 {
                                        let gap = (e.def + 1 - st.atk) as i64;
                                        tot += wt * ((d.min(2500) as i64) + gap * 800);
                                    } else {
                                        tot += wt * (d.max(0) as i64);
                                    }
                                }
                                tot
                            };
                            let eff_w_a = if ph == 1 { 56 } else { g.atk_weight_mid };
                            let bv = eval_f(s, ce);
                            let mut st = s.clone();
                            st.atk += 6; let ga = (bv - eval_f(&st, ce)) * eff_w_a as i64; st.atk -= 6;
                            st.def += 6; let gd = (bv - eval_f(&st, ce)) * (100 - eff_w_a) as i64;
                            if ga > gd { 1 } else if gd > ga { 2 } else if s.atk <= s.def + (if ph == 1 { 15 } else { 0 }) { 1 } else { 2 }
                        } else if s.atk <= s.def + (if ph == 1 { 15 } else { 0 }) { 1 } else { 2 };

                        if let Some(sl) = pick_cheapest_shop(ch) { return sl; }
                    }
                }
            }
        }

        // Step D: Score all legal frontier slots (0..64)
        let mut best_slot: i32 = -1;
        let mut best_score: i64 = i64::MIN;
        let ww_cnt = s.count_frontier_kind(wg, NodeKind::WeakWine);

        for i in 0..MAX_FRONTIER_SLOTS {
            if self.slot_mask[i] == 0 { continue; }
            let SlotAction::Node(nid, use_kn) = self.slots[i] else { continue };
            let n = &wg.nodes[nid as usize];
            let (nf, nx, ny) = unpack_cell(n.cell as usize);
            let is_prog = n.on_main_spine || n.dom_has_key_event || n.dom_shops != 0 || n.dom_regions >= 8;
            let dom_val = if n.dom_regions > 0 { n.dom_loot.approx_gold_value() }
                else if n.is_leaf_branch { n.subtree_loot.approx_gold_value() }
                else { 220 };

            if use_kn {
                if let NodeKind::Enemy { eid, .. } = n.kind {
                    let is_std_sr = eid == sw.e_sr && ((nf == wd.f_base20 && nx == 4 && ny >= 8 && ny <= 10)
                        || (nf == wd.f_base21 && nx == 11 && ny == 7)
                        || (nf == wd.f_base22 && (if is_sage { nx == 11 && ny == 9 } else { (nx == 10 && ny == 7) || (nx == 11 && ny == 9) })));
                    if is_std_sr {
                        let sc = 965_000;
                        if sc > best_score { best_score = sc; best_slot = i as i32; }
                    }
                }
                continue;
            }

            let mut sc: Option<i64> = None;
            match n.kind {
                NodeKind::YellowDoor => {
                    if trapped && nid == sw.m10_esc_yd {
                        sc = Some(1_800_000);
                    } else if !(!s.has_shop(SHOP_KEY) && s.yk <= 2 && !n.on_main_spine && n.dom_loot.yk == 0 && n.dom_loot.rk == 0) {
                        let cost = if n.dom_regions > 0 { n.dom_door_cost.max(20) } else { 20 };
                        if is_prog || n.dom_regions == 0 || dom_val >= cost {
                            let pb = if n.on_main_spine { 150_000 } else if is_prog { 110_000 } else if n.dom_loot.rk > 0 { 95_000 } else { 20_000 };
                            sc = Some(860_000 + pb + (dom_val - cost).clamp(-500, 3000) as i64 * 10);
                        }
                    }
                }
                NodeKind::BlueDoor => {
                    if !(!s.has_shop(SHOP_KEY) && s.bk <= 2 && !n.on_main_spine && n.dom_loot.bk == 0 && n.dom_loot.rk == 0 && !(s.yk == 0 && n.dom_loot.yk > 0)) {
                        let cost = if n.dom_regions > 0 { n.dom_door_cost.max(80) } else { 85 };
                        if is_prog || n.dom_regions == 0 || dom_val >= cost {
                            let pb = if n.on_main_spine { 150_000 } else if is_prog { 100_000 } else { 20_000 };
                            sc = Some(840_000 + pb + (dom_val - cost).clamp(-500, 3000) as i64 * 10);
                        }
                    }
                }
                NodeKind::RedDoor => {
                    let is_m9 = nf == wd.f_mota9;
                    let is_m10 = nf == wd.f_mota10;
                    let is_sh4 = nf == wd.f_base15 && nx >= 10 && ny >= 4 && ny <= 5;
                    let is_shoes = nf == wd.f_base15 && nx <= 4 && ny >= 4 && ny <= 5;
                    let is_m6_def = nf == wd.f_mota6 && nx == 4 && ny == 7;
                    let is_m6_atk = nf == wd.f_mota6 && nx == 8 && ny == 7;
                    let is_b14_r = nf == wd.f_base14 && nx == 2 && ny == 9;
                    let is_p1_ess = is_prog || nf == wd.f_main2 || (nf == wd.f_main12 && nx == 11 && ny == 7);
                    let allow = if ph == 1 && !is_p1_ess { false }
                        else if is_m9 { s.rk >= 2 || ny == 2 }
                        else if is_m10 { !g.skip_mota10 && (s.rk >= 2 || ny == 2) }
                        else if is_sh4 { g.buy_shield4 && (!is_sage || s.atk >= 890) && (s.rk >= 3 || nx == 11) }
                        else if is_shoes { g.buy_shoes && (s.rk >= 3 + reserve_rk || nx == 3) }
                        else if is_m6_def { g.open_mota6_def && s.rk > reserve_rk }
                        else if is_m6_atk { g.open_mota6_atk && s.rk > reserve_rk }
                        else if is_b14_r { self.emblem == PROOF_BRAVE || is_sage || s.rk > reserve_rk }
                        else if is_sage && n.dom_loot.agi > 0 { true }
                        else if is_prog || n.dom_regions == 0 { true }
                        else { dom_val > 520 && (s.rk > reserve_rk || n.dom_loot.kn > 0 || n.dom_loot.ac > 0 || n.dom_loot.dc < 0) };
                    if allow {
                        let mut p = if is_m9 || is_m10 || is_prog { 970_000 } else { 880_000 } + dom_val.min(5000) as i64;
                        if is_sage && s.proof_lv == 3 {
                            if n.dom_loot.agi > 0 { p += 45_000; }
                            if is_m9 && sage_atk_cap < 1030 && ny == 2 { p -= 400_000; }
                            else if n.dom_loot.atk > 0 && s.atk + n.dom_loot.atk > sage_atk_cap { p -= 320_000; }
                        }
                        sc = Some(p);
                    }
                }
                NodeKind::GreenDoor => {
                    if s.gk >= 4 || ny < 4 { sc = Some(940_000 - (ny as i64) * 100); }
                }
                NodeKind::KeyDoor => {
                    let is_m10_col = nf == wd.f_main10 && nx <= 2 && ny <= 6;
                    if !(is_m10_col && (g.skip_mota10 || !s.flag_10f || s.rk < 2 || ph < 5)) {
                        let series_cost = if n.dom_regions > 0 { n.dom_door_cost.max(170) } else { 170 };
                        let eff_cost = if s.kd > 0 && series_cost <= 170 { 40 } else { series_cost };
                        if is_m10_col || is_prog || (n.dom_regions > 0 && dom_val >= eff_cost) {
                            sc = Some(if is_m10_col { 870_000 } else if is_prog { 850_000 } else { 780_000 + (dom_val - eff_cost).clamp(-200, 3000) as i64 * 5 });
                        }
                    }
                }
                NodeKind::Lava => {
                    if nf == wd.f_base24 {
                        let m9_wait = s.ac < 150 && s.is_reg_unlocked(wg.region_mota9);
                        let m10_wait = !mota10_done && s.is_reg_unlocked(wg.region_mota10);
                        if s.hp > 150 && !m9_wait && !m10_wait { sc = Some(830_000); }
                    } else if n.on_main_spine && s.hp > 280 {
                        sc = Some(825_000);
                    } else if s.hp > 280 && ph <= 3 {
                        sc = Some(760_000);
                    }
                }
                NodeKind::Enemy { eid, rebirth1, rebirth2, door_tag } => {
                    let e = wd.enemies[eid as usize];
                    let is_w = (e.sp_mask & (1u64 << 13)) != 0;
                    let is_p = (e.sp_mask & (1u64 << 12)) != 0;
                    let (dmg, mon, ex) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                    let unlocks_new = n.adj_regions.iter().any(|&r| !wg.regions[r as usize].pruned && !s.is_reg_unlocked(r))
                        || n.adj_nodes.iter().any(|&on| !wg.nodes[on as usize].pruned && !s.is_node_opened(on));
                    let val_hp = ((mon + ex) * g.roi_thresh) / 10 + if n.is_leaf_branch { n.subtree_loot.approx_gold_value() * 3 } else { 0 };
                    let is_boss = e.not_bomb || door_tag > 0;
                    let is_b20_rk_ps = nf == wd.f_base20 && (nx == 3 || nx == 5) && ny >= 8 && ny <= 10;
                    let skip = (!unlocks_new && !is_boss && dmg > val_hp)
                        || (is_w && nf != wd.f_base24 && !e.not_bomb && ((!b25_now && ww_cnt <= 3 && !is_b20_rk_ps) || (!b25_now && !unlocks_new && !is_b20_rk_ps)))
                        || (is_p && !s.has_shop(SHOP_B5F) && dmg > 300);
                    if !skip {
                        let mut v: i64 = if is_sage && dmg < 0 {
                            let heal = (-dmg) as i64;
                            let cap_e = if eid == sw.e_e336 { 931 } else { e.def };
                            if s.proof_lv == 3 && s.atk <= cap_e && s.def >= e.atk { 960_000 + heal.min(300_000) * 3 }
                            else if s.proof_lv == 3 && e.def >= 550 && s.atk <= cap_e && s.def < e.atk { 420_000 + heal.min(200_000) }
                            else if s.proof_lv < 3 && e.def >= 550 { 450_000 }
                            else { 710_000 + heal.min(100_000) * 2 }
                        } else {
                            let mut b = 700_000 - (dmg as i64) * 20 + ((mon + ex * 2) as i64) * 5;
                            if is_sage && e.def >= 550 && (s.proof_lv < 3 || (s.atk <= e.def && s.def < e.atk)) { b -= 260_000; }
                            b
                        };
                        if unlocks_new { v += 600; }
                        if n.on_shop_spine { v += 1600; }
                        if n.on_main_spine { v += 800; }
                        if door_tag == 4 && ph >= 5 { v += 12_000; }
                        if is_sage && s.proof_lv == 3 && sage_has_golden_now && n.dom_loot.atk > 0 && s.atk + n.dom_loot.atk > sage_atk_cap { v -= 280_000; }
                        if g.buy_amulet && !s.amulet && (e.sp_mask & (1u64 << 30)) != 0 && dmg > 350 && ph == 3 { v -= 200_000; }
                        if e.not_bomb {
                            let boss_lim = if self.emblem == PROOF_TYRANT { 2200 } else { 2800 };
                            if is_sage && nf == wd.f_mota9 && s.proof_lv == 3 {
                                if s.def >= 1390 && s.atk <= 931 && dmg < -50_000 { v = 995_000 + (-dmg as i64); }
                                else if s.def < 1390 { v -= 300_000; }
                            } else if is_sage && nf == wd.f_mota10 && (s.ac < 150 || s.def < 1350) { v -= 350_000; }
                            else if (nf == wd.f_mota9 || nf == wd.f_mota10) && dmg < boss_lim && (dmg as i64) < s.hp - 300 { v = 890_000 - (dmg as i64) * 5; }
                            else if nf == wd.f_base24 && (s.ac < 150 || !mota10_done) { v -= 60_000; }
                        }
                        if is_w { v -= 25_000; }
                        if is_p && !(is_sage && s.proof_lv == 3 && dmg < -5000 && s.def >= e.atk) { v -= 6_000; }
                        sc = Some(v);
                    }
                }
                _ => {}
            }
            if let Some(v) = sc {
                if v > best_score { best_score = v; best_slot = i as i32; }
            }
        }

        // If ready for endgame and only unprofitable nodes remain, trigger Endgame!
        if ready_end && self.slot_mask[ENDGAME_SLOT] != 0 {
            let only_bad = best_slot < 0 || best_score < 695_000;
            if only_bad {
                if !endgame_search {
                    // Pure neural teacher: spend remaining gold/EXP on HP/stats before clicking Vamp!
                    if s.exp >= 190 && s.has_shop(SHOP_B7F) {
                        if let Some(sl) = find_shop_slot(SHOP_B7F, 0) { return sl; }
                    }
                    if s.exp >= 70 && s.has_shop(SHOP_7F) {
                        if let Some(sl) = find_shop_slot(SHOP_7F, 0) { return sl; }
                    }
                    let c3 = 20 + s.t3; let cb = 50 + 2 * s.tb;
                    if s.has_shop(SHOP_3F) && s.money >= c3 && (!s.has_shop(SHOP_B5F) || 500 * cb >= 800 * c3) {
                        if let Some(sl) = find_shop_slot(SHOP_3F, 0) { return sl; }
                    }
                    if s.has_shop(SHOP_B5F) && s.money >= cb {
                        if let Some(sl) = find_shop_slot(SHOP_B5F, 0) { return sl; }
                    }
                    if s.has_shop(SHOP_3F) && s.money >= c3 {
                        if let Some(sl) = find_shop_slot(SHOP_3F, 0) { return sl; }
                    }
                }
                return ENDGAME_SLOT as i32;
            }
        }

        if best_slot >= 0 { return best_slot; }

        // Unstick fallback (matches graph_opt.rs Step E):
        // 1. Sell spare RK; 2. Buy best HP/ATK/DEF for cheapest blocking enemy; 3. Cheapest survivable enemy ignoring ROI!
        if !trapped && s.rk > reserve_rk {
            if let Some(sl) = find_shop_slot(SHOP_ACQ, 2) { return sl; }
        }
        if !s.poison && !trapped {
            let mut min_block_d = i32::MAX;
            let mut block_eid: Option<usize> = None;
            let mut any_unbreak = false;
            for w in 0..NODE_WORDS {
                let mut bits = s.frontier_node[w];
                while bits != 0 {
                    let tz = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let nid = (w * 64 + tz) as u16;
                    if sw.wrong_mota5(self.emblem, nid) { continue; }
                    match wg.nodes[nid as usize].kind {
                        NodeKind::Enemy { eid, rebirth1, rebirth2, .. } => {
                            let (d, _, _) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                            if d == UNBREAKABLE { any_unbreak = true; }
                            else if d < min_block_d { min_block_d = d; block_eid = Some(eid as usize); }
                        }
                        NodeKind::Special(SpecialEvent::BossMain20Princess) => {
                            let d = s.calc_enemy_dmg(wd, ce, sw.e_bad_p);
                            if d == UNBREAKABLE { any_unbreak = true; }
                            else if d < min_block_d { min_block_d = d; block_eid = Some(sw.e_bad_p); }
                        }
                        NodeKind::Special(SpecialEvent::EmblemPickup(et)) if et == self.emblem => {
                            let d = s.calc_enemy_dmg(wd, ce, sw.e_bad_h);
                            if d == UNBREAKABLE { any_unbreak = true; }
                            else if d < min_block_d { min_block_d = d; block_eid = Some(sw.e_bad_h); }
                        }
                        _ => {}
                    }
                }
            }
            if let Some(beid) = block_eid {
                let cur_d = s.calc_enemy_dmg(wd, ce, beid);
                let mut best_ch: i8 = 0;
                let mut best_gain: i64 = if (cur_d as i64) >= s.hp - 30 { 500 } else { 0 };
                if s.atk <= wd.enemies[beid].def && cur_d > 1500 && (wd.enemies[beid].sp_mask & (1u64 << 31)) == 0 {
                    best_ch = 1;
                } else {
                    let mut st = s.clone();
                    st.atk += 6; let da = cur_d.saturating_sub(st.calc_enemy_dmg(wd, ce, beid)) as i64; st.atk -= 6;
                    st.def += 6; let dd = cur_d.saturating_sub(st.calc_enemy_dmg(wd, ce, beid)) as i64;
                    if da > best_gain { best_gain = da; best_ch = 1; }
                    if dd > best_gain { best_ch = 2; }
                }
                let c3 = 20 + s.t3; let cb = 50 + 2 * s.tb;
                let order: [(usize, i8); 2] = if best_ch == 0 {
                    if !s.has_shop(SHOP_B5F) || 500 * cb >= 800 * c3 { [(SHOP_3F, 0), (SHOP_B5F, 0)] } else { [(SHOP_B5F, 0), (SHOP_3F, 0)] }
                } else if s.has_shop(SHOP_B5F) && (!s.has_shop(SHOP_3F) || cb <= 2 * c3 + 1) {
                    [(SHOP_B5F, best_ch), (SHOP_3F, best_ch)]
                } else {
                    [(SHOP_3F, best_ch), (SHOP_B5F, best_ch)]
                };
                for &(sid, ch) in &order {
                    if let Some(sl) = find_shop_slot(sid, ch) { return sl; }
                }
                for &(sid, ch) in &[(SHOP_B7F, 0), (SHOP_B7F, if best_ch == 1 { 1 } else { 2 }), (SHOP_7F, 0), (SHOP_7F, if best_ch == 1 { 1 } else { 2 })] {
                    if let Some(sl) = find_shop_slot(sid, ch) { return sl; }
                }
            } else if any_unbreak {
                for &(sid, ch) in &[(SHOP_B5F, 1), (SHOP_3F, 1), (SHOP_B7F, 0), (SHOP_B7F, 1), (SHOP_7F, 1)] {
                    if let Some(sl) = find_shop_slot(sid, ch) { return sl; }
                }
            }
            // Fallback: cheapest survivable frontier enemy (ignoring ROI filter!)
            let mut fb_slot: i32 = -1;
            let mut fb_pen: i32 = i32::MAX;
            for i in 0..MAX_FRONTIER_SLOTS {
                if self.slot_mask[i] == 0 { continue; }
                if let SlotAction::Node(nid, false) = self.slots[i] {
                    if let NodeKind::Enemy { eid, rebirth1, rebirth2, .. } = wg.nodes[nid as usize].kind {
                        let sp = wd.enemies[eid as usize].sp_mask;
                        if (sp & (1u64 << 13)) != 0 { continue; }
                        let (d, _, _) = s.calc_chain_dmg(wd, ce, eid, rebirth1, rebirth2);
                        let pen = d + if (sp & (1u64 << 12)) != 0 { 120 } else { 0 };
                        if pen < fb_pen { fb_pen = pen; fb_slot = i as i32; }
                    }
                }
            }
            if fb_slot >= 0 { return fb_slot; }
        }
        if self.slot_mask[ENDGAME_SLOT] != 0 { return ENDGAME_SLOT as i32; }
        for i in 0..MAX_TOKENS {
            if self.slot_mask[i] != 0 { return i as i32; }
        }
        0
    }
}

pub struct BatchEnv {
    sw: SharedWorld,
    ce: CombatEngine,
    emblem: u8,
    endgame_search: bool,
    games: Vec<RlGame>,
}

// =========================================================================
// C-ABI EXPORTS FOR PYTORCH CUDA RTX 5090 TRAINER (loaded via Python ctypes)
// =========================================================================

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_create(
    world_path: *const c_char,
    emblem: u8,
    n_envs: usize,
    endgame_search: u8,
) -> *mut BatchEnv {
    let path_str = CStr::from_ptr(world_path).to_str().expect("utf8 world_path");
    let sw = SharedWorld::load(path_str);
    let mut ce = CombatEngine::new();
    let es = endgame_search != 0;
    let mut games = Vec::with_capacity(n_envs);
    for _ in 0..n_envs {
        let mut g = RlGame::new(&sw, emblem);
        g.reset(&sw, &mut ce, es);
        games.push(g);
    }
    Box::into_raw(Box::new(BatchEnv { sw, ce, emblem, endgame_search: es, games }))
}

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_destroy(ptr: *mut BatchEnv) {
    if !ptr.is_null() {
        drop(Box::from_raw(ptr));
    }
}

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_set_endgame_search(ptr: *mut BatchEnv, endgame_search: u8) {
    let env = &mut *ptr;
    env.endgame_search = endgame_search != 0;
}

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_reset(ptr: *mut BatchEnv) {
    let env = &mut *ptr;
    let es = env.endgame_search;
    for g in &mut env.games {
        g.reset(&env.sw, &mut env.ce, es);
    }
}

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_observe(
    ptr: *mut BatchEnv,
    global_out: *mut f32,
    token_out: *mut f32,
    coords_out: *mut f32,
    mask_out: *mut u8,
    types_out: *mut u8,
) {
    let env = &*ptr;
    let n = env.games.len();
    let g_slice = slice::from_raw_parts_mut(global_out, n * GLOBAL_DIM);
    let t_slice = slice::from_raw_parts_mut(token_out, n * MAX_TOKENS * ACTION_DIM);
    let c_slice = slice::from_raw_parts_mut(coords_out, n * MAX_TOKENS * COORDS_DIM);
    let m_slice = slice::from_raw_parts_mut(mask_out, n * MAX_TOKENS);
    let ty_slice = slice::from_raw_parts_mut(types_out, n * MAX_TOKENS);

    for (i, gm) in env.games.iter().enumerate() {
        g_slice[i * GLOBAL_DIM..(i + 1) * GLOBAL_DIM].copy_from_slice(&gm.global_feat);
        m_slice[i * MAX_TOKENS..(i + 1) * MAX_TOKENS].copy_from_slice(&gm.slot_mask);
        ty_slice[i * MAX_TOKENS..(i + 1) * MAX_TOKENS].copy_from_slice(&gm.slot_types);
        let t_base = i * MAX_TOKENS * ACTION_DIM;
        let c_base = i * MAX_TOKENS * COORDS_DIM;
        for k in 0..MAX_TOKENS {
            t_slice[t_base + k * ACTION_DIM..t_base + (k + 1) * ACTION_DIM].copy_from_slice(&gm.slot_feats[k]);
            c_slice[c_base + k * COORDS_DIM..c_base + (k + 1) * COORDS_DIM].copy_from_slice(&gm.slot_coords[k]);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn xinxin_env_step(
    ptr: *mut BatchEnv,
    actions: *const i32,
    auto_reset: u8,
    rewards_out: *mut f32,
    dones_out: *mut u8,
    final_hps_out: *mut i64,
    wins_out: *mut u8,
) {
    let env = &mut *ptr;
    let n = env.games.len();
    let act_s = slice::from_raw_parts(actions, n);
    let rew_s = slice::from_raw_parts_mut(rewards_out, n);
    let done_s = slice::from_raw_parts_mut(dones_out, n);
    let hp_s = slice::from_raw_parts_mut(final_hps_out, n);
    let win_s = slice::from_raw_parts_mut(wins_out, n);
    let es = env.endgame_search;

    for i in 0..n {
        let (r, d, fhp, w) = env.games[i].step_action(&env.sw, &mut env.ce, act_s[i].max(0) as usize, es);
        rew_s[i] = r;
        done_s[i] = if d { 1 } else { 0 };
        hp_s[i] = fhp;
        win_s[i] = if w { 1 } else { 0 };
        if d && auto_reset != 0 {
            env.games[i].reset(&env.sw, &mut env.ce, es);
        }
    }
}

/// Collect diverse winning teacher episodes directly inside Rust using solve_graph() replayed
/// 1-to-1 through RlGame so 100% of demonstrations are winning, high-HP, and action-index aligned!
/// Returns exact number of labeled transitions written (<= max_rows).
#[no_mangle]
pub unsafe extern "C" fn xinxin_collect_teacher_data(
    ptr: *mut BatchEnv,
    n_episodes: usize,
    seed: u64,
    mutation_temp: f32,
    max_rows: usize,
    global_out: *mut f32,
    token_out: *mut f32,
    coords_out: *mut f32,
    mask_out: *mut u8,
    types_out: *mut u8,
    action_out: *mut i32,
    ep_hp_out: *mut i64,
    ep_win_out: *mut u8,
) -> usize {
    let env = &mut *ptr;
    let g_slice = slice::from_raw_parts_mut(global_out, max_rows * GLOBAL_DIM);
    let t_slice = slice::from_raw_parts_mut(token_out, max_rows * MAX_TOKENS * ACTION_DIM);
    let c_slice = slice::from_raw_parts_mut(coords_out, max_rows * MAX_TOKENS * COORDS_DIM);
    let m_slice = slice::from_raw_parts_mut(mask_out, max_rows * MAX_TOKENS);
    let ty_slice = slice::from_raw_parts_mut(types_out, max_rows * MAX_TOKENS);
    let a_slice = slice::from_raw_parts_mut(action_out, max_rows);
    let hp_s = slice::from_raw_parts_mut(ep_hp_out, n_episodes);
    let win_s = slice::from_raw_parts_mut(ep_win_out, n_episodes);

    let mut rng = XorShift64(seed ^ 0x9E3779B97F4A7C15);
    let base_g = match env.emblem {
        PROOF_SAGE => GraphGenome::default_sage(),
        PROOF_BRAVE => GraphGenome::default_brave(),
        _ => GraphGenome::default_tyrant(),
    };
    let es = env.endgame_search;
    let mut written = 0usize;

    for ep in 0..n_episodes {
        // Generate a confirmed winning plan silently (record=false probe first, then record=true once won!)
        // Keeps top-quality diverse teacher trajectories (filtering out failed mutations cleanly).
        let mut best_cand: Option<(i64, GraphGenome)> = None;
        let probes = if ep < 2 || mutation_temp <= 0.0 { 1 } else { 4 };
        for attempt in 0..24 {
            let genome = if ep < 2 || mutation_temp <= 0.0 || attempt == 23 {
                base_g.clone()
            } else {
                base_g.mutate(&mut rng, mutation_temp as f64)
            };
            if let Ok(st) = solve_graph(&env.sw.wd, &env.sw.wg, &mut env.ce, &genome, false) {
                if st.won {
                    if best_cand.as_ref().map_or(true, |b| st.hp > b.0) {
                        best_cand = Some((st.hp, genome));
                    }
                    if best_cand.is_some() && attempt + 1 >= probes {
                        break;
                    }
                }
            }
        }
        let Some((_, win_genome)) = best_cand else {
            hp_s[ep] = 0;
            win_s[ep] = 0;
            continue;
        };
        let Ok(win_st) = solve_graph(&env.sw.wd, &env.sw.wg, &mut env.ce, &win_genome, true) else {
            hp_s[ep] = 0;
            win_s[ep] = 0;
            continue;
        };
        let plan = win_st.actions;

        let mut gm = RlGame::new(&env.sw, env.emblem);
        gm.reset(&env.sw, &mut env.ce, es);

        let mut ep_g: Vec<[f32; GLOBAL_DIM]> = Vec::with_capacity(600);
        let mut ep_t: Vec<[[f32; ACTION_DIM]; MAX_TOKENS]> = Vec::with_capacity(600);
        let mut ep_c: Vec<[[f32; COORDS_DIM]; MAX_TOKENS]> = Vec::with_capacity(600);
        let mut ep_m: Vec<[u8; MAX_TOKENS]> = Vec::with_capacity(600);
        let mut ep_ty: Vec<[u8; MAX_TOKENS]> = Vec::with_capacity(600);
        let mut ep_a: Vec<i32> = Vec::with_capacity(600);

        let mut pidx = 0usize;
        while pidx < plan.len() && !gm.done && ep_a.len() < MAX_EPISODE_STEPS {
            let act = plan[pidx];
            pidx += 1;

            let matched_slot: Option<usize> = match act {
                GraphAct::CurePoisonWine(_) | GraphAct::CurePoisonDoctor | GraphAct::CureWeakWine(_) | GraphAct::TakeSuperPotion(_) => {
                    continue; // handled automatically by advance_auto_free / WinBase25
                }
                GraphAct::BeginEndgameOpt => {
                    if es {
                        if gm.slot_mask[ENDGAME_SLOT] != 0 { Some(ENDGAME_SLOT) } else { None }
                    } else {
                        continue; // Agent B replays every Phase 5 ShopBuy individually!
                    }
                }
                GraphAct::WinBase25 => {
                    if gm.slot_mask[ENDGAME_SLOT] != 0 { Some(ENDGAME_SLOT) } else { None }
                }
                GraphAct::OpenNode(nid) => {
                    if gm.s.is_node_opened(nid) { continue; }
                    // Skip auto-handled mandatory SpecialEvents (already executed by advance_auto_free)
                    let mut found = None;
                    for k in 0..MAX_FRONTIER_SLOTS {
                        if gm.slot_mask[k] != 0 {
                            if let SlotAction::Node(snid, false) = gm.slots[k] {
                                if snid == nid { found = Some(k); break; }
                            }
                        }
                    }
                    found
                }
                GraphAct::KnifeNode(nid) => {
                    if gm.s.is_node_opened(nid) { continue; }
                    let mut found = None;
                    for k in 0..MAX_FRONTIER_SLOTS {
                        if gm.slot_mask[k] != 0 {
                            if let SlotAction::Node(snid, true) = gm.slots[k] {
                                if snid == nid { found = Some(k); break; }
                            }
                        }
                    }
                    found
                }
                GraphAct::ShopBuy(sid, ch) => {
                    let mut found = None;
                    for (i, &(ts, tc)) in SHOP_ACTIONS.iter().enumerate() {
                        if ts == sid as usize && tc == ch && gm.slot_mask[SHOP_SLOT_START + i] != 0 {
                            found = Some(SHOP_SLOT_START + i);
                            break;
                        }
                    }
                    found
                }
            };

            if let Some(slot_idx) = matched_slot {
                ep_g.push(gm.global_feat);
                ep_t.push(gm.slot_feats);
                ep_c.push(gm.slot_coords);
                ep_m.push(gm.slot_mask);
                ep_ty.push(gm.slot_types);
                ep_a.push(slot_idx as i32);
                let _ = gm.step_action(&env.sw, &mut env.ce, slot_idx, es);
            }
        }

        // If Agent A finished all plan actions right at endgame trigger, trigger slot 82 if legal
        if !gm.done && gm.slot_mask[ENDGAME_SLOT] != 0 {
            ep_g.push(gm.global_feat);
            ep_t.push(gm.slot_feats);
            ep_c.push(gm.slot_coords);
            ep_m.push(gm.slot_mask);
            ep_ty.push(gm.slot_types);
            ep_a.push(ENDGAME_SLOT as i32);
            let _ = gm.step_action(&env.sw, &mut env.ce, ENDGAME_SLOT, es);
        }

        hp_s[ep] = gm.final_hp;
        win_s[ep] = if gm.s.won { 1 } else { 0 };

        if gm.s.won && written + ep_a.len() <= max_rows {
            // Save best episode into env.games[0] so caller can test 0-HP materialization immediately!
            if !env.games.is_empty() && gm.final_hp > env.games[0].last_final_hp {
                env.games[0].last_actions = gm.last_actions.clone();
                env.games[0].last_won = true;
                env.games[0].last_final_hp = gm.final_hp;
            }
            for k in 0..ep_a.len() {
                let row = written + k;
                g_slice[row * GLOBAL_DIM..(row + 1) * GLOBAL_DIM].copy_from_slice(&ep_g[k]);
                m_slice[row * MAX_TOKENS..(row + 1) * MAX_TOKENS].copy_from_slice(&ep_m[k]);
                ty_slice[row * MAX_TOKENS..(row + 1) * MAX_TOKENS].copy_from_slice(&ep_ty[k]);
                a_slice[row] = ep_a[k];
                let tb = row * MAX_TOKENS * ACTION_DIM;
                let cb = row * MAX_TOKENS * COORDS_DIM;
                for j in 0..MAX_TOKENS {
                    t_slice[tb + j * ACTION_DIM..tb + (j + 1) * ACTION_DIM].copy_from_slice(&ep_t[k][j]);
                    c_slice[cb + j * COORDS_DIM..cb + (j + 1) * COORDS_DIM].copy_from_slice(&ep_c[k][j]);
                }
            }
            written += ep_a.len();
        }
    }
    written
}

/// Materialize the last completed winning episode of env `env_idx` onto the EXACT 0-HP 57-floor 2D grid!
/// Returns verified 0-HP grid HP (>0) on success, or negative error code on failure.
#[no_mangle]
pub unsafe extern "C" fn xinxin_env_materialize(
    ptr: *mut BatchEnv,
    env_idx: usize,
    out_route_json: *const c_char,
) -> i64 {
    let env = &mut *ptr;
    if env_idx >= env.games.len() { return -1; }
    let gm = &env.games[env_idx];
    if !gm.last_won || gm.last_actions.is_empty() { return -2; }
    let mut sc = SearchScratch::new();
    match materialize_graph_plan(&env.sw.wd, &env.sw.wg, &mut env.ce, &mut sc, &gm.last_actions) {
        Ok(grid_s) => {
            if !out_route_json.is_null() {
                if let Ok(p) = CStr::from_ptr(out_route_json).to_str() {
                    if !p.is_empty() {
                        let json = grid_s.export_route_json(&env.sw.wd);
                        let _ = fs::write(p, json);
                    }
                }
            }
            grid_s.hp
        }
        Err(_) => -3,
    }
}

/// Compute teacher heuristic action for every env (used for Agent A confidence-repair checks / diagnostics).
#[no_mangle]
pub unsafe extern "C" fn xinxin_env_teacher_actions(ptr: *mut BatchEnv, out_actions: *mut i32) {
    let env = &mut *ptr;
    let n = env.games.len();
    let out = slice::from_raw_parts_mut(out_actions, n);
    let g = match env.emblem {
        PROOF_SAGE => GraphGenome::default_sage(),
        PROOF_BRAVE => GraphGenome::default_brave(),
        _ => GraphGenome::default_tyrant(),
    };
    let es = env.endgame_search;
    for i in 0..n {
        out[i] = env.games[i].teacher_action(&env.sw, &mut env.ce, &g, es);
    }
}

// Keep unused CString import warning-free
fn _unused_cstring(_s: CString) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diag_replay_alignment() {
        let sw = SharedWorld::load("world.dat");
        let mut ce = CombatEngine::new();
        for (name, g) in [
            ("brave", GraphGenome::default_brave()),
            ("tyrant", GraphGenome::default_tyrant()),
            ("sage", GraphGenome::default_sage()),
        ] {
            let st = solve_graph(&sw.wd, &sw.wg, &mut ce, &g, true).expect("solve_graph");
            for es in [true, false] {
                let mut gm = RlGame::new(&sw, g.emblem);
                gm.reset(&sw, &mut ce, es);
                let mut missed = Vec::new();
                for (i, &act) in st.actions.iter().enumerate() {
                    if gm.done { break; }
                    let matched: Option<usize> = match act {
                        GraphAct::CurePoisonWine(_) | GraphAct::CurePoisonDoctor | GraphAct::CureWeakWine(_) | GraphAct::TakeSuperPotion(_) => continue,
                        GraphAct::BeginEndgameOpt => if es { if gm.slot_mask[ENDGAME_SLOT] != 0 { Some(ENDGAME_SLOT) } else { None } } else { continue },
                        GraphAct::WinBase25 => if gm.slot_mask[ENDGAME_SLOT] != 0 { Some(ENDGAME_SLOT) } else { None },
                        GraphAct::OpenNode(nid) => {
                            if gm.s.is_node_opened(nid) { continue; }
                            (0..MAX_FRONTIER_SLOTS).find(|&k| gm.slot_mask[k] != 0 && matches!(gm.slots[k], SlotAction::Node(sn, false) if sn == nid))
                        }
                        GraphAct::KnifeNode(nid) => {
                            if gm.s.is_node_opened(nid) { continue; }
                            (0..MAX_FRONTIER_SLOTS).find(|&k| gm.slot_mask[k] != 0 && matches!(gm.slots[k], SlotAction::Node(sn, true) if sn == nid))
                        }
                        GraphAct::ShopBuy(sid, ch) => {
                            SHOP_ACTIONS.iter().enumerate().find(|&(j, &(ts, tc))| ts == sid as usize && tc == ch && gm.slot_mask[SHOP_SLOT_START + j] != 0).map(|(j, _)| SHOP_SLOT_START + j)
                        }
                    };
                    if let Some(sl) = matched {
                        let _ = gm.step_action(&sw, &mut ce, sl, es);
                    } else if missed.len() < 12 {
                        let detail = match act {
                            GraphAct::OpenNode(nid) | GraphAct::KnifeNode(nid) => {
                                let n = &sw.wg.nodes[nid as usize];
                                let (f, x, y) = unpack_cell(n.cell as usize);
                                format!("{:?} kind={:?} @({},{},{}) fr={} op={} kn={} i337={} hp={} m={} e={} ph={} rk={}", act, n.kind, f, x, y, gm.s.is_node_frontier(nid), gm.s.is_node_opened(nid), gm.s.kn, gm.s.i337, gm.s.hp, gm.s.money, gm.s.exp, gm.phase(), gm.s.rk)
                            }
                            _ => format!("{:?} hp={} m={} e={} yk={} bk={} rk={} kd={} kn={} i337={} b25={} sp18={} sp7={}", act, gm.s.hp, gm.s.money, gm.s.exp, gm.s.yk, gm.s.bk, gm.s.rk, gm.s.kd, gm.s.kn, gm.s.i337, gm.s.is_node_frontier(sw.wg.node_base25_portal), gm.s.is_node_frontier(sw.wg.node_sp_b18), gm.s.is_node_frontier(sw.wg.node_sp_mota7)),
                        };
                        missed.push((i, detail));
                    }
                }
                println!("=== {} es={} | ref_hp={} -> gm_won={} gm_hp={} steps={} missed={} ===", name, es, st.hp, gm.s.won, gm.final_hp, gm.steps, missed.len());
                for (i, d) in &missed {
                    println!("   miss #{}: {}", i, d);
                }
                assert!(gm.s.won && gm.final_hp > 0, "Replay alignment failed for {} (es={})", name, es);
            }
        }
    }
}
