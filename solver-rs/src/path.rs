// Ultra-Fast Stamped 57-Floor World Search Engine (~0.04 ms per full world Dijkstra!)
// Uses O(1) stamp clearing (zero memset), bit-packed costs, and precomputed FLY_DEST / STAIR_DEST.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::combat::{CombatEngine, UNBREAKABLE};
use crate::data::*;
use crate::state::*;

pub const NODE_STEP: u8 = 0;
pub const NODE_FLY: u8 = 1;
pub const NODE_DOOR: u8 = 2;
pub const NODE_KEYDOOR: u8 = 3;
pub const NODE_ENEMY: u8 = 4;

pub struct SearchScratch {
    pub best_hi: Vec<u64>,
    pub best_lo: Vec<u32>,
    pub stamp: Vec<u32>,
    pub cur_stamp: u32,
    pub parent: Vec<u16>,
    pub parent_act: Vec<u8>, // for world_path: 0..3 walk, 4..7 walk-ignore, 8=fly; for clear_path: NODE_*
    pub heap: BinaryHeap<Reverse<(u64, u32, u16)>>,
    pub dmg_cache: [i32; 64],
}

impl SearchScratch {
    pub fn new() -> Self {
        SearchScratch {
            best_hi: vec![0; TOTAL_CELLS],
            best_lo: vec![0; TOTAL_CELLS],
            stamp: vec![0; TOTAL_CELLS],
            cur_stamp: 0,
            parent: vec![0; TOTAL_CELLS],
            parent_act: vec![0; TOTAL_CELLS],
            heap: BinaryHeap::with_capacity(2048),
            dmg_cache: [0; 64],
        }
    }

    #[inline(always)]
    pub fn next_stamp(&mut self) -> u32 {
        self.cur_stamp = self.cur_stamp.wrapping_add(1);
        if self.cur_stamp == 0 {
            self.stamp.fill(0);
            self.cur_stamp = 1;
        }
        self.heap.clear();
        self.cur_stamp
    }
}

#[derive(Clone, Copy)]
pub struct ClearOpts {
    pub protected_mask: u64,       // bitmask of enemy IDs 0..47 to penalize/avoid
    pub step_protect_items: u64,   // bitmask: bit 0=superPotion(56), 1=poisonWine(58), 2=weakWine(59), 3=redGem(27), 4=blueGem(28), 5=Lvupfly(320), 6=sword5(43), 7=shield5(44)
    pub allow_red: bool,
    pub allow_blue: bool,
    pub allow_yellow: bool,
    pub allow_keydoor: bool,
    pub allow_lava: bool,
    pub allow_green: bool,
    pub max_enemy_dmg: i32,
    pub adjacent_goal: bool,
    pub hard_protect: bool,        // if true, NEVER step on protected enemies (used in find_nearest_target)
}

impl Default for ClearOpts {
    fn default() -> Self {
        ClearOpts {
            protected_mask: 0,
            step_protect_items: (1 << 0) | (1 << 1) | (1 << 2), // superPotion, poisonWine, weakWine
            allow_red: false,
            allow_blue: true,
            allow_yellow: true,
            allow_keydoor: true,
            allow_lava: true,
            allow_green: false,
            max_enemy_dmg: 1_000_000,
            adjacent_goal: false,
            hard_protect: false,
        }
    }
}

#[inline(always)]
fn is_wasted_bluedoor(s: &GameState, wd: &WorldData, f: usize, x: i32, y: i32) -> bool {
    // 100% verified cycle-redundant / negative-ROI $80 BlueDoors on 57-floor 2D grid:
    // - base15(6,5): guards only 3x redPotion (+1,800 HP) — block until Stage K surplus-gold phase (D>=1497, ac>=150)!
    // - main18(9,5): cycle-redundant duplicate of main18(7,9)
    // - base12(2,6): cycle-redundant
    // - main12(11,3): NOT redundant! Only entrance to 6 enemies (+$98, +18E) + main12(1,4) blueGem (+2 DEF = +$120)!
    //   Gate ONLY before SHOP_ACQ so neg1-dp saves a BlueKey in Zone 1, then open immediately after Stage -1 (+57k HP)!
    // - main3(9,2): $80 BD to main3(10,2) blueGem bypassed by main2(10,10)->main3(10,10)->main3(10,7) YD ($20 -> +$60..$80!)
    // - main5(9,7): $80 BD vs (11,6)+(11,7) YDs $40 (+$40 net & saves 1 BK; allow before SHOP_KEY so Zone-1 isn't YK-starved!)
    let surplus_hp_phase = (s.proof_type != crate::combat::PROOF_SAGE && s.proof_type != crate::combat::PROOF_NONE)
        || (s.atk_critical >= 150
            && s.atk >= 1048
            && (s.def >= 1497 || (s.money < 20 + s.shop_3f_times && s.money < 50 + 2 * s.shop_b5f_times)));
    (!surplus_hp_phase && f == wd.f_base15 && x == 6 && y == 5)
        || (f == wd.f_main18 && x == 9 && y == 5)
        || (f == wd.f_base12 && x == 2 && y == 6)
        || ((s.shops_visited & (1u8 << SHOP_ACQ)) == 0 && f == wd.f_main12 && x == 11 && y == 3)
        || ((s.shops_visited & (1u8 << SHOP_KEY)) != 0 && f == wd.f_main3 && x == 9 && y == 2)
        || ((s.shops_visited & (1u8 << SHOP_KEY)) != 0 && f == wd.f_main5 && x == 9 && y == 7)
}

#[inline(always)]
fn is_wasted_yellowdoor(s: &GameState, wd: &WorldData, f: usize, x: i32, y: i32) -> bool {
    // 100% verified cycle-redundant or strictly negative-ROI $20 YellowDoors on 57-floor 2D grid:
    // - base9(11,7): cycle-redundant duplicate of base9(10,6)
    // - base14(2,7): costs $20 for rP+bP (+2,200 HP) — unlock ONLY during Stage K surplus-gold phase (D>=1497, ac>=150)!
    // - main4(4,3): costs $20 for skeleton ($5+1E) + bP (+400 HP) — unlock ONLY during Stage K surplus-gold phase!
    // - base23(4,1): cycle-redundant (row 7 connects (1,1) to (5,1) with $0 doors)
    // - main1(7,7): cycle-redundant ((6,5)->(9,5)->(9,7) bypasses with $0 doors)
    // - base4(2,7)/(2,8): cycle-redundant (base4(9,11) + (11,9) connect all of base4 for $40 less!)
    // - main8(6,9): cycle-redundant duplicate of main8(5,2) into center room (+$20; keeps main8->main9 open!)
    // - base2(8,6)/(6,8): symmetrical redundant YDs around base2(6,6) NPC — keeps exact 2 YDs (6,4)+(4,6) (+$40!)
    // - base6(6,7): 100% cycle-redundant shortcut between (5,7) and (7,7) (+$20!)
    // - main7(10,10): verified dead-end guarding only 2 empty tiles (11,10),(11,11) with ZERO items (+$20)
    // - main14(8,7)/(7,8): duplicate shortcut + rock ($7+1E for $20 = -$7 net; keeps (7,4) YD open!)
    // - base5(4,7): 100% 57-floor cycle-redundant with base4(8,1) BD + base4(2,1) YD (+$20)
    let surplus_hp_phase = (s.proof_type != crate::combat::PROOF_SAGE && s.proof_type != crate::combat::PROOF_NONE)
        || (s.atk_critical >= 150
            && s.atk >= 1048
            && (s.def >= 1497 || (s.money < 20 + s.shop_3f_times && s.money < 50 + 2 * s.shop_b5f_times)));
    (f == wd.f_base9 && x == 11 && y == 7)
        || (!surplus_hp_phase && f == wd.f_base14 && x == 2 && y == 7)
        || (f == wd.f_base23 && x == 4 && y == 1 && s.get_block(wd.f_base23, 3, 7) == 0)
        || (f == wd.f_main1 && x == 7 && y == 7)
        || (f == wd.f_base4 && x == 2 && (y == 7 || y == 8))
        || (!(s.lv >= 31 && s.lv < 35 && s.exp >= 187 && s.exp < 190) && f == wd.f_main8 && x == 6 && y == 9)
        || (f == wd.f_base2 && ((x == 8 && y == 6) || (x == 6 && y == 8)))
        || (f == wd.f_main14 && x == 8 && y == 7)
        || (f == wd.f_base5 && x == 4 && y == 7)
}

#[inline(always)]
fn is_wasted_keydoor(s: &GameState, wd: &WorldData, f: usize, x: i32, y: i32) -> bool {
    // For Brave (skip_mota10 -> 3 surplus FREE KeyDoors!), allow spending free KDs on +2 DEF blueGem corners!
    if s.proof_type == crate::combat::PROOF_BRAVE && s.items[IT_KEYDOOR] >= 2 {
        return false;
    }
    // base20(1,10)/(11,10)/(1,2)/(11,2), base19(5,9), base14(4,2), base12(4,2) cost $150 for only +2 stats ($75/stat > $60/stat!)
    (f == wd.f_base20 && (x == 1 || x == 11) && (y == 2 || y == 10))
        || (f == wd.f_base19 && x == 5 && y == 9)
        || (f == wd.f_base14 && x == 4 && y == 2)
        || (f == wd.f_base12 && x == 4 && y == 2)
}

#[inline(always)]
fn item_is_protected(b: u16, mask: u64) -> bool {
    let bit = match b {
        56 => 0,
        58 => 1,
        59 => 2,
        27 => 3,
        28 => 4,
        320 => 5,
        43 => 6,
        44 => 7,
        _ => return false,
    };
    ((mask >> bit) & 1) != 0
}

#[inline(always)]
pub fn stair_dest_live(s: &GameState, wd: &WorldData, f: usize, x: usize, y: usize, b: u16) -> u16 {
    if b == 168 {
        if f == wd.f_main17 && x == 3 && y == 1 && s.items[IT_MAGIC_KEY] > 0 { return pack_cell(wd.f_mota1, 6, 11) as u16; }
        if f == wd.f_base9 && x == 5 && y == 1 { return pack_cell(wd.f_mota6, 6, 11) as u16; }
        if f == wd.f_base17 && x == 11 && y == 11 { return pack_cell(wd.f_mota7, 6, 11) as u16; }
        if f == wd.f_base22 && x == 11 && y == 1 { return pack_cell(wd.f_mota9, 6, 11) as u16; }
        if f == wd.f_main10 && x == 1 && y == 1 && s.flag_10f { return pack_cell(wd.f_mota10, 6, 11) as u16; }
        if f == wd.f_base25 && x == 6 && y == 11 { return pack_cell(wd.f_mota8, 6, 11) as u16; }
        return NO_DEST;
    }
    if b == 87 || b == 88 || b == 93 {
        if f == wd.f_main0 && x == 2 && y == 2 && b == 88 {
            return pack_cell(wd.f_base1, 2, 2) as u16;
        }
        return wd.stair_dest[pack_cell(f, x, y)];
    }
    NO_DEST
}

#[inline(always)]
fn can_ignore_stair(s: &GameState, wd: &WorldData, c: usize) -> bool {
    if s.poison || !wd.stair_bidir[c] {
        return false;
    }
    let dest = wd.stair_dest[c] as usize;
    let (tf, tx, ty) = unpack_cell(dest);
    for d in 0..4 {
        let nx = tx as i32 + DX[d];
        let ny = ty as i32 + DY[d];
        if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
            if s.get_block(tf, nx as usize, ny as usize) == 0 {
                return true;
            }
        }
    }
    false
}

/// Fast empty-tile + fly + stair-passthrough Dijkstra across all 57 floors.
pub fn find_world_path(
    s: &GameState,
    wd: &WorldData,
    sc: &mut SearchScratch,
    target_f: usize,
    target_x: usize,
    target_y: usize,
    adjacent: bool,
    allow_lava: bool,
) -> Option<Vec<(u8, u8)>> {
    // Returns Vec of (kind: 0=walk, 1=walk_ignore, 2=fly, arg: dir or dest_floor)
    let start_c = pack_cell(s.floor as usize, s.x as usize, s.y as usize);
    let is_goal = |c: usize| -> bool {
        let (f, x, y) = unpack_cell(c);
        if f != target_f { return false; }
        if adjacent {
            (x as i32 - target_x as i32).abs() + (y as i32 - target_y as i32).abs() == 1
        } else {
            x == target_x && y == target_y
        }
    };
    if is_goal(start_c) {
        return Some(Vec::new());
    }

    let stmp = sc.next_stamp();
    let step_hp: u64 = if s.poison { wd.values.poison_damage as u64 } else { 0 };
    let lava_hp: u64 = if s.items[IT_SHOES] > 0 { 0 } else { wd.values.lava_damage as u64 };

    let mut fly_to = [0u8; NUM_FLOORS];
    let mut n_fly_to = 0usize;
    if s.items[IT_FLY] > 0 {
        for f in 0..NUM_FLOORS {
            if s.can_fly_to(wd, f) {
                fly_to[n_fly_to] = f as u8;
                n_fly_to += 1;
            }
        }
    }
    let mut fly_from_expanded = 0u64;

    sc.stamp[start_c] = stmp;
    sc.best_hi[start_c] = 0;
    sc.best_lo[start_c] = 0;
    sc.heap.push(Reverse((0, 0, start_c as u16)));

    while let Some(Reverse((hp_c, st_c, cu))) = sc.heap.pop() {
        let c = cu as usize;
        if hp_c > sc.best_hi[c] || (hp_c == sc.best_hi[c] && st_c > sc.best_lo[c]) {
            continue;
        }
        if is_goal(c) {
            let mut out = Vec::new();
            let mut cur = c;
            while cur != start_c {
                let act = sc.parent_act[cur];
                if act == 8 {
                    let (df, _, _) = unpack_cell(cur);
                    out.push((2, df as u8));
                } else if act >= 4 {
                    out.push((1, act - 4));
                } else {
                    out.push((0, act));
                }
                cur = sc.parent[cur] as usize;
            }
            out.reverse();
            return Some(out);
        }

        let (f, x, y) = unpack_cell(c);
        for d in 0..4u8 {
            let nx = x as i32 + DX[d as usize];
            let ny = y as i32 + DY[d as usize];
            if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { continue; }
            let (nxu, nyu) = (nx as usize, ny as usize);
            let nc = pack_cell(f, nxu, nyu);
            let b = s.get_block_cell(nc);

            if !adjacent && f == target_f && nxu == target_x && nyu == target_y {
                let nhp = hp_c + step_hp + if b == 11 { lava_hp } else { 0 };
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || nhp < sc.best_hi[nc] || (nhp == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp;
                    sc.best_hi[nc] = nhp;
                    sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16;
                    sc.parent_act[nc] = d;
                    sc.heap.push(Reverse((nhp, nst, nc as u16)));
                }
                continue;
            }

            let dest = stair_dest_live(s, wd, f, nxu, nyu, b);
            if dest != NO_DEST {
                let dc = dest as usize;
                let (tf, _, _) = unpack_cell(dc);
                if ((wd.one_way_mask >> tf) & 1) == 0 || target_f == tf {
                    let nhp = hp_c + step_hp;
                    let nst = st_c + 1;
                    if sc.stamp[dc] != stmp || nhp < sc.best_hi[dc] || (nhp == sc.best_hi[dc] && nst < sc.best_lo[dc]) {
                        sc.stamp[dc] = stmp;
                        sc.best_hi[dc] = nhp;
                        sc.best_lo[dc] = nst;
                        sc.parent[dc] = c as u16;
                        sc.parent_act[dc] = d;
                        sc.heap.push(Reverse((nhp, nst, dc as u16)));
                    }
                }
                if (b == 87 || b == 88) && can_ignore_stair(s, wd, nc) {
                    let nhp = hp_c + step_hp;
                    let nst = st_c + 1;
                    if sc.stamp[nc] != stmp || nhp < sc.best_hi[nc] || (nhp == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                        sc.stamp[nc] = stmp;
                        sc.best_hi[nc] = nhp;
                        sc.best_lo[nc] = nst;
                        sc.parent[nc] = c as u16;
                        sc.parent_act[nc] = 4 + d;
                        sc.heap.push(Reverse((nhp, nst, nc as u16)));
                    }
                }
                continue;
            }

            let pass = if b == 0 {
                !(f == wd.f_main20 && nxu == 6 && nyu == 2 && !s.main20_event_done)
            } else {
                allow_lava && b == 11
            };
            if pass {
                let nhp = hp_c + step_hp + if b == 11 { lava_hp } else { 0 };
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || nhp < sc.best_hi[nc] || (nhp == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp;
                    sc.best_hi[nc] = nhp;
                    sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16;
                    sc.parent_act[nc] = d;
                    sc.heap.push(Reverse((nhp, nst, nc as u16)));
                }
            }
        }

        if n_fly_to > 0 && ((fly_from_expanded >> f) & 1) == 0 {
            fly_from_expanded |= 1u64 << f;
            if s.can_fly_from(wd, f) {
                for i in 0..n_fly_to {
                    let tf = fly_to[i] as usize;
                    let dc = wd.fly_dest[f][tf];
                    if dc == NO_DEST { continue; }
                    let dcu = dc as usize;
                    let nst = st_c + 1;
                    if sc.stamp[dcu] != stmp || hp_c < sc.best_hi[dcu] || (hp_c == sc.best_hi[dcu] && nst < sc.best_lo[dcu]) {
                        sc.stamp[dcu] = stmp;
                        sc.best_hi[dcu] = hp_c;
                        sc.best_lo[dcu] = nst;
                        sc.parent[dcu] = c as u16;
                        sc.parent_act[dcu] = 8;
                        sc.heap.push(Reverse((hp_c, nst, dc)));
                    }
                }
            }
        }
    }
    None
}

pub fn execute_world_path(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, acts: &[(u8, u8)]) -> bool {
    for &(kind, arg) in acts {
        match kind {
            2 => { if !s.fly_to(wd, arg as usize) { return false; } }
            1 => { if !s.step(wd, ce, arg, true) { return false; } }
            _ => { if !s.step(wd, ce, arg, false) { return false; } }
        }
    }
    true
}

#[inline(always)]
fn dir_between(x1: usize, y1: usize, x2: usize, y2: usize) -> Option<u8> {
    let dx = x2 as i32 - x1 as i32;
    let dy = y2 as i32 - y1 as i32;
    match (dx, dy) {
        (0, -1) => Some(DIR_UP),
        (0, 1) => Some(DIR_DOWN),
        (-1, 0) => Some(DIR_LEFT),
        (1, 0) => Some(DIR_RIGHT),
        _ => None,
    }
}

pub const MODE_AUTO: u8 = 0;
pub const MODE_KEYDOOR: u8 = 1;
pub const MODE_KNIFE: u8 = 2;

pub fn goto_and_act(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    f: usize,
    x: usize,
    y: usize,
    mode: u8,
    allow_lava: bool,
) -> bool {
    let b = s.get_block(f, x, y);
    if mode == MODE_KEYDOOR {
        let acts = match find_world_path(s, wd, sc, f, x, y, true, allow_lava) {
            Some(a) => a,
            None => return false,
        };
        if !execute_world_path(s, wd, ce, &acts) { return false; }
        let d = dir_between(s.x as usize, s.y as usize, x, y).unwrap();
        if !s.use_keydoor(wd, d) { return false; }
        return s.step(wd, ce, d, false);
    }
    if mode == MODE_KNIFE {
        let acts = match find_world_path(s, wd, sc, f, x, y, true, allow_lava) {
            Some(a) => a,
            None => return false,
        };
        if !execute_world_path(s, wd, ce, &acts) { return false; }
        let d = dir_between(s.x as usize, s.y as usize, x, y).unwrap();
        if !s.use_knife(wd, d) { return false; }
        return s.step(wd, ce, d, false);
    }

    let no_pass = (b != 0 && !wd.block_can_pass[b as usize]) || (f == wd.f_base18 && x == 6 && y == 2 && b == 67);
    if no_pass {
        if s.floor as usize == f {
            if let Some(d) = dir_between(s.x as usize, s.y as usize, x, y) {
                return s.step(wd, ce, d, false);
            }
        }
        let acts = match find_world_path(s, wd, sc, f, x, y, true, allow_lava) {
            Some(a) => a,
            None => return false,
        };
        if !execute_world_path(s, wd, ce, &acts) { return false; }
        let d = dir_between(s.x as usize, s.y as usize, x, y).unwrap();
        return s.step(wd, ce, d, false);
    }

    // Passable tile
    if s.floor as usize == f {
        if let Some(d) = dir_between(s.x as usize, s.y as usize, x, y) {
            return s.step(wd, ce, d, false);
        }
        if s.x as usize == x && s.y as usize == y {
            // Step off and back on (e.g. base17 (11,11) flower right after sword4!)
            for d in 0..4u8 {
                let nx = x as i32 + DX[d as usize];
                let ny = y as i32 + DY[d as usize];
                if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                    let nb = s.get_block(f, nx as usize, ny as usize);
                    if nb == 0 || (allow_lava && nb == 11) {
                        if !s.step(wd, ce, d, false) { return false; }
                        let opp = match d { DIR_UP => DIR_DOWN, DIR_DOWN => DIR_UP, DIR_LEFT => DIR_RIGHT, _ => DIR_LEFT };
                        return s.step(wd, ce, opp, false);
                    }
                }
            }
            return false;
        }
    }
    let acts = match find_world_path(s, wd, sc, f, x, y, false, allow_lava) {
        Some(a) => a,
        None => return false,
    };
    execute_world_path(s, wd, ce, &acts)
}

/// Bit-pack cost tuple (ph:6, rd:5, kd:5, bd:6, hpl:34, yd:8) into u64 + steps:u32!
#[inline(always)]
fn pack_cost(ph: u64, rd: u64, kd: u64, bd: u64, hpl: u64, yd: u64) -> u64 {
    ((ph & 63) << 58)
        | ((rd & 31) << 53)
        | ((kd & 31) << 48)
        | ((bd & 63) << 42)
        | ((hpl.min((1u64 << 34) - 1)) << 8)
        | (yd & 255)
}

#[inline(always)]
fn unpack_cost(c: u64) -> (u64, u64, u64, u64, u64, u64) {
    let ph = (c >> 58) & 63;
    let rd = (c >> 53) & 31;
    let kd = (c >> 48) & 31;
    let bd = (c >> 42) & 63;
    let hpl = (c >> 8) & ((1u64 << 34) - 1);
    let yd = c & 255;
    (ph, rd, kd, bd, hpl, yd)
}

pub fn shop_action(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    sid: usize,
    choices: &[i8],
) -> bool {
    if choices.is_empty() { return true; }
    if (s.shops_visited & (1u8 << sid)) != 0 && s.can_use_quick_shop(wd) {
        return s.quick_shop(wd, sid, choices);
    }
    if s.items[IT_FLY] > 0 && !s.poison && (s.shops_visited & (1u8 << sid)) != 0 {
        if s.can_fly_from(wd, s.floor as usize) && s.can_fly_to(wd, wd.f_main0) {
            if s.fly_to(wd, wd.f_main0) {
                return s.quick_shop(wd, sid, choices);
            }
        }
    }
    let (sf, sx, sy) = match sid {
        SHOP_3F => (wd.f_main3, 4, 8),
        SHOP_B5F => (wd.f_base5, 10, 8),
        SHOP_7F => (wd.f_main7, 3, 10),
        SHOP_B7F => (wd.f_base7, 3, 4),
        SHOP_KEY => {
            if s.get_block(wd.f_main0, 3, 2) != 0 { (wd.f_main0, 3, 2) } else { (wd.f_main2, 6, 2) }
        }
        SHOP_ACQ => (wd.f_main15, 9, 1),
        SHOP_DOOR => (wd.f_base14, 7, 11),
        _ => return false,
    };
    let acts = match find_world_path(s, wd, sc, sf, sx, sy, true, true) {
        Some(a) => a,
        None => return false,
    };
    if !execute_world_path(s, wd, ce, &acts) { return false; }
    let d = dir_between(s.x as usize, s.y as usize, sx, sy).unwrap();
    if !s.step(wd, ce, d, false) { return false; }
    if s.active_shop != sid as u8 { return false; }
    for &ch in choices {
        if !s.apply_shop_choice(sid as u8, ch) { return false; }
    }
    let leave: i8 = match sid { SHOP_ACQ => 3, SHOP_DOOR => 1, _ => -1 };
    s.apply_shop_choice(sid as u8, leave)
}

pub fn ensure_keys(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch, yellow: i16, blue: i16) -> bool {
    let ny = (yellow - s.items[IT_YELLOW_KEY]).max(0) as usize;
    let nb = (blue - s.items[IT_BLUE_KEY]).max(0) as usize;
    if ny == 0 && nb == 0 { return true; }
    let mut ch = Vec::with_capacity(ny + nb);
    for _ in 0..ny { ch.push(0i8); }
    for _ in 0..nb { ch.push(1i8); }
    shop_action(s, wd, ce, sc, SHOP_KEY, &ch)
}

pub fn ensure_keydoor(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch, count: i16) -> bool {
    let need = (count - s.items[IT_KEYDOOR]).max(0) as usize;
    if need == 0 { return true; }
    let ch = vec![0i8; need];
    shop_action(s, wd, ce, sc, SHOP_DOOR, &ch)
}

/// Fast 57-floor blocker-clearing pathfinder + executor (~0.04 ms!).
pub fn clear_path_to(
    s: &mut GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    target_f: usize,
    target_x: usize,
    target_y: usize,
    opts: ClearOpts,
) -> bool {
    let start_c = pack_cell(s.floor as usize, s.x as usize, s.y as usize);
    let is_goal = |c: usize| -> bool {
        let (f, x, y) = unpack_cell(c);
        if f != target_f { return false; }
        if opts.adjacent_goal {
            (x as i32 - target_x as i32).abs() + (y as i32 - target_y as i32).abs() == 1
        } else {
            x == target_x && y == target_y
        }
    };
    if is_goal(start_c) { return true; }

    let stmp = sc.next_stamp();
    // Pre-cache all 48 enemies' damage for this exact stat state (~200ns total when cached!)
    for eid in 0..wd.enemies.len() {
        sc.dmg_cache[eid] = s.enemy_damage(wd, ce, eid);
    }

    let lava_cost: u64 = if s.items[IT_SHOES] > 0 { 0 } else { wd.values.lava_damage as u64 };
    let step_cost: u64 = if s.poison { wd.values.poison_damage as u64 } else { 0 };
    let has_key_shop = (s.shops_visited & (1u8 << SHOP_KEY)) != 0;
    let has_door_shop = (s.shops_visited & (1u8 << SHOP_DOOR)) != 0;
    let cur_hp = s.hp.max(1) as u64;
    let max_ed = opts.max_enemy_dmg;

    let mut fly_to = [0u8; NUM_FLOORS];
    let mut n_fly_to = 0usize;
    if s.items[IT_FLY] > 0 {
        for f in 0..NUM_FLOORS {
            if s.can_fly_to(wd, f) {
                fly_to[n_fly_to] = f as u8;
                n_fly_to += 1;
            }
        }
    }
    let mut fly_from_expanded = 0u64;

    let e_soldier = wd.block_enemy[225] as usize;
    let e_ghost_skel = wd.block_enemy[212] as usize;
    let e_dark_knight = wd.block_enemy[228] as usize;

    sc.stamp[start_c] = stmp;
    sc.best_hi[start_c] = 0;
    sc.best_lo[start_c] = 0;
    sc.heap.push(Reverse((0, 0, start_c as u16)));

    let mut found_goal: Option<usize> = None;

    while let Some(Reverse((cost_hi, st_c, cu))) = sc.heap.pop() {
        let c = cu as usize;
        if cost_hi > sc.best_hi[c] || (cost_hi == sc.best_hi[c] && st_c > sc.best_lo[c]) {
            continue;
        }
        if is_goal(c) {
            found_goal = Some(c);
            break;
        }

        let (ph, rd, kd, bd, hpl, yd) = unpack_cost(cost_hi);
        let (f, x, y) = unpack_cell(c);

        if n_fly_to > 0 && ((fly_from_expanded >> f) & 1) == 0 {
            fly_from_expanded |= 1u64 << f;
            if s.can_fly_from(wd, f) {
                for i in 0..n_fly_to {
                    let tf = fly_to[i] as usize;
                    let dc = wd.fly_dest[f][tf];
                    if dc == NO_DEST { continue; }
                    let dcu = dc as usize;
                    let nst = st_c + 1;
                    if sc.stamp[dcu] != stmp || cost_hi < sc.best_hi[dcu] || (cost_hi == sc.best_hi[dcu] && nst < sc.best_lo[dcu]) {
                        sc.stamp[dcu] = stmp;
                        sc.best_hi[dcu] = cost_hi;
                        sc.best_lo[dcu] = nst;
                        sc.parent[dcu] = c as u16;
                        sc.parent_act[dcu] = NODE_FLY;
                        sc.heap.push(Reverse((cost_hi, nst, dc)));
                    }
                }
            }
        }

        for d in 0..4 {
            let nx = x as i32 + DX[d];
            let ny = y as i32 + DY[d];
            if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { continue; }
            let (nxu, nyu) = (nx as usize, ny as usize);
            let nc = pack_cell(f, nxu, nyu);
            let b = s.get_block_cell(nc);
            let bu = b as usize;
            let cls = wd.block_cls[bu];

            // Direct target tile check
            if !opts.adjacent_goal && f == target_f && nxu == target_x && nyu == target_y {
                if cls == CLS_ENEMY {
                    if max_ed < 0 { continue; }
                    let eid = wd.block_enemy[bu] as usize;
                    let dmg = sc.dmg_cache[eid];
                    if dmg == UNBREAKABLE || dmg > max_ed { continue; }
                    let add_hpl = dmg.max(0) as u64 + step_cost;
                    if hpl + add_hpl >= cur_hp { continue; }
                    let ph_add = if (opts.protected_mask >> eid) & 1 != 0 { 1 } else { 0 };
                    let ncost = pack_cost(ph + ph_add, rd, kd, bd, hpl + add_hpl, yd);
                    let nst = st_c + 1;
                    if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                        sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                        sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_ENEMY;
                        sc.heap.push(Reverse((ncost, nst, nc as u16)));
                    }
                    continue;
                }
                if b == 330 || b == 331 {
                    if !opts.allow_keydoor { continue; }
                    let ncost = pack_cost(ph, rd, kd + 1, bd, hpl + step_cost, yd + 1);
                    let nst = st_c + 1;
                    if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                        sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                        sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_KEYDOOR;
                        sc.heap.push(Reverse((ncost, nst, nc as u16)));
                    }
                    continue;
                }
                let dk = wd.block_is_door[bu];
                if dk >= 1 && dk <= 5 {
                    if dk == 3 && !opts.allow_red { continue; }
                    if dk == 2 && !opts.allow_blue { continue; }
                    if dk == 1 && !opts.allow_yellow { continue; }
                    if dk == 4 && !opts.allow_green { continue; }
                    let ncost = pack_cost(
                        ph,
                        rd + if dk == 3 { 1 } else { 0 },
                        kd,
                        bd + if dk == 2 { 1 } else { 0 },
                        hpl + step_cost,
                        yd + if dk == 1 { 1 } else { 0 },
                    );
                    let nst = st_c + 1;
                    if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                        sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                        sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                        sc.heap.push(Reverse((ncost, nst, nc as u16)));
                    }
                    continue;
                }
                let nhpl = hpl + step_cost + if b == 11 { lava_cost } else { 0 };
                if nhpl >= cur_hp { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, nhpl, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_STEP;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
                continue;
            }

            // Stairs / flowers
            let dest = stair_dest_live(s, wd, f, nxu, nyu, b);
            if dest != NO_DEST {
                let dcu = dest as usize;
                let (tf, _, _) = unpack_cell(dcu);
                if ((wd.one_way_mask >> tf) & 1) == 0 || target_f == tf {
                    let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                    let nst = st_c + 1;
                    if sc.stamp[dcu] != stmp || ncost < sc.best_hi[dcu] || (ncost == sc.best_hi[dcu] && nst < sc.best_lo[dcu]) {
                        sc.stamp[dcu] = stmp; sc.best_hi[dcu] = ncost; sc.best_lo[dcu] = nst;
                        sc.parent[dcu] = c as u16; sc.parent_act[dcu] = NODE_STEP;
                        sc.heap.push(Reverse((ncost, nst, dest)));
                    }
                }
                continue;
            }

            if b == 0 {
                if f == wd.f_main20 && nxu == 6 && nyu == 2 && !s.main20_event_done { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_STEP;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 11 {
                if !opts.allow_lava || hpl + step_cost + lava_cost >= cur_hp { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost + lava_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_STEP;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if cls == CLS_ITEM {
                if item_is_protected(b, opts.step_protect_items) { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_STEP;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 68 {
                // steelDoor
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 16 && opts.allow_yellow && !is_wasted_yellowdoor(s, wd, f, nx, ny) {
                let nyd = yd + 1;
                let need_g = (nyd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (bd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (kd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nyd as i16) > s.items[IT_YELLOW_KEY] && (!has_key_shop || need_g > s.money) { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, nyd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 18 && opts.allow_blue && !is_wasted_bluedoor(s, wd, f, nx, ny) {
                let nbd = bd + 1;
                let need_g = (yd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (nbd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (kd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nbd as i16) > s.items[IT_BLUE_KEY] && (!has_key_shop || need_g > s.money) { continue; }
                let ncost = pack_cost(ph, rd, kd, nbd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 19 && opts.allow_red {
                if (s.items[IT_RED_KEY] as u64) < rd + 1 { continue; }
                let ncost = pack_cost(ph, rd + 1, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 66 && opts.allow_green {
                if s.items[IT_GREEN_KEY] < 1 { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_DOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if (b == 330 || b == 331) && opts.allow_keydoor && !is_wasted_keydoor(s, wd, f, nx, ny) {
                let nkd = kd + 1;
                let nyd = yd + 1;
                let need_g = (nyd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (bd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (nkd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nkd as i16) > s.items[IT_KEYDOOR] && !has_door_shop { continue; }
                if (nyd as i16) > s.items[IT_YELLOW_KEY] && !has_key_shop { continue; }
                if need_g > s.money { continue; }
                let ncost = pack_cost(ph, rd, nkd, bd, hpl + step_cost, nyd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_KEYDOOR;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if cls == CLS_ENEMY {
                if max_ed < 0 { continue; }
                let eid = wd.block_enemy[bu] as usize;
                let is_prot = ((opts.protected_mask >> eid) & 1) != 0;
                if opts.hard_protect && is_prot { continue; }
                let dmg = sc.dmg_cache[eid];
                if dmg == UNBREAKABLE || (dmg as i64) >= s.hp || dmg > max_ed { continue; }
                let mut tot_dmg = dmg as i64;
                let mut ph_add = if is_prot { 1u64 } else { 0 };
                if eid == e_dark_knight {
                    let d2 = sc.dmg_cache[e_soldier];
                    let d3 = sc.dmg_cache[e_ghost_skel];
                    if d2 == UNBREAKABLE || d3 == UNBREAKABLE { continue; }
                    tot_dmg += d2 as i64 + d3 as i64;
                    if ((opts.protected_mask >> e_soldier) & 1) != 0 {
                        if opts.hard_protect { continue; }
                        ph_add += 1;
                    }
                } else if eid == e_soldier {
                    let d3 = sc.dmg_cache[e_ghost_skel];
                    if d3 == UNBREAKABLE { continue; }
                    tot_dmg += d3 as i64;
                }
                if tot_dmg >= s.hp || tot_dmg > max_ed as i64 { continue; }
                let add_hpl = tot_dmg.max(0) as u64 + step_cost;
                if hpl + add_hpl >= cur_hp { continue; }
                let ncost = pack_cost(ph + ph_add, rd, kd, bd, hpl + add_hpl, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.parent[nc] = c as u16; sc.parent_act[nc] = NODE_ENEMY;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            }
        }
    }

    let goal_c = match found_goal {
        Some(c) => c,
        None => return false,
    };
    let mut nodes: Vec<(usize, u8)> = Vec::with_capacity(64);
    let mut cur = goal_c;
    while cur != start_c {
        nodes.push((cur, sc.parent_act[cur]));
        cur = sc.parent[cur] as usize;
    }
    nodes.reverse();

    for (nc, kind) in nodes {
        let (nf, nx, ny) = unpack_cell(nc);
        match kind {
            NODE_FLY => {
                if s.floor as usize != nf {
                    if !s.fly_to(wd, nf) { return false; }
                }
            }
            NODE_KEYDOOR => {
                if !ensure_keydoor(s, wd, ce, sc, 1) { return false; }
                if !ensure_keys(s, wd, ce, sc, 1, 0) { return false; }
                if !goto_and_act(s, wd, ce, sc, nf, nx, ny, MODE_KEYDOOR, opts.allow_lava) { return false; }
            }
            NODE_DOOR => {
                let b = s.get_block(nf, nx, ny);
                if b == 16 { if !ensure_keys(s, wd, ce, sc, 1, 0) { return false; } }
                else if b == 18 { if !ensure_keys(s, wd, ce, sc, 0, 1) { return false; } }
                if !goto_and_act(s, wd, ce, sc, nf, nx, ny, MODE_AUTO, opts.allow_lava) { return false; }
            }
            NODE_ENEMY => {
                loop {
                    let b = s.get_block(nf, nx, ny) as usize;
                    if b == 0 || wd.block_cls[b] != CLS_ENEMY { break; }
                    if !goto_and_act(s, wd, ce, sc, nf, nx, ny, MODE_AUTO, opts.allow_lava) { return false; }
                }
            }
            _ => {
                if !goto_and_act(s, wd, ce, sc, nf, nx, ny, MODE_AUTO, opts.allow_lava) { return false; }
            }
        }
    }
    true
}

/// Multi-target Dijkstra: finds the cheapest cell whose bit is set in `target_bits` (returns Some(target_cell)).
pub fn find_nearest_target(
    s: &GameState,
    wd: &WorldData,
    ce: &mut CombatEngine,
    sc: &mut SearchScratch,
    target_bits: &[u64; 151],
    adjacent: bool,
    opts: ClearOpts,
) -> Option<usize> {
    let start_c = pack_cell(s.floor as usize, s.x as usize, s.y as usize);
    let is_target = |c: usize| -> bool { ((target_bits[c >> 6] >> (c & 63)) & 1) != 0 };

    if !adjacent && is_target(start_c) {
        return Some(start_c);
    }
    if adjacent {
        let (f, x, y) = unpack_cell(start_c);
        for d in 0..4 {
            let nx = x as i32 + DX[d];
            let ny = y as i32 + DY[d];
            if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                let tc = pack_cell(f, nx as usize, ny as usize);
                if is_target(tc) { return Some(tc); }
            }
        }
    }

    let stmp = sc.next_stamp();
    for eid in 0..wd.enemies.len() {
        sc.dmg_cache[eid] = s.enemy_damage(wd, ce, eid);
    }
    let lava_cost: u64 = if s.items[IT_SHOES] > 0 { 0 } else { wd.values.lava_damage as u64 };
    let step_cost: u64 = if s.poison { wd.values.poison_damage as u64 } else { 0 };
    let has_key_shop = (s.shops_visited & (1u8 << SHOP_KEY)) != 0;
    let has_door_shop = (s.shops_visited & (1u8 << SHOP_DOOR)) != 0;
    let cur_hp = s.hp.max(1) as u64;
    let max_ed = opts.max_enemy_dmg;

    let mut fly_to = [0u8; NUM_FLOORS];
    let mut n_fly_to = 0usize;
    if s.items[IT_FLY] > 0 {
        for f in 0..NUM_FLOORS {
            if s.can_fly_to(wd, f) { fly_to[n_fly_to] = f as u8; n_fly_to += 1; }
        }
    }
    let mut fly_from_expanded = 0u64;
    let e_soldier = wd.block_enemy[225] as usize;
    let e_ghost_skel = wd.block_enemy[212] as usize;
    let e_dark_knight = wd.block_enemy[228] as usize;

    sc.stamp[start_c] = stmp;
    sc.best_hi[start_c] = 0;
    sc.best_lo[start_c] = 0;
    sc.heap.push(Reverse((0, 0, start_c as u16)));

    while let Some(Reverse((cost_hi, st_c, cu))) = sc.heap.pop() {
        let c = cu as usize;
        if cost_hi > sc.best_hi[c] || (cost_hi == sc.best_hi[c] && st_c > sc.best_lo[c]) { continue; }
        if !adjacent && is_target(c) { return Some(c); }
        let (f, x, y) = unpack_cell(c);
        if adjacent {
            for d in 0..4 {
                let nx = x as i32 + DX[d];
                let ny = y as i32 + DY[d];
                if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                    let tc = pack_cell(f, nx as usize, ny as usize);
                    if is_target(tc) { return Some(tc); }
                }
            }
        }

        let (ph, rd, kd, bd, hpl, yd) = unpack_cost(cost_hi);
        let cur_fl = s.floor as usize;
        // Finish all targets behind lava chokepoints BEFORE flying away (eliminates ~30-45 repeat lava crossings = +24k..+36k HP FREE!)
        let fly_exit_pen: u64 = if s.items[IT_SHOES] == 0 && f == cur_fl {
            if (cur_fl == wd.f_base16 && s.y <= 5) || (cur_fl == wd.f_base15 && s.y <= 5) || (cur_fl == wd.f_base17 && s.y <= 5) {
                800
            } else if cur_fl == wd.f_base10 && s.y >= 3 {
                600
            } else if cur_fl == wd.f_base19 || cur_fl == wd.f_base16 {
                600
            } else {
                0
            }
        } else {
            0
        };
        if n_fly_to > 0 && ((fly_from_expanded >> f) & 1) == 0 {
            fly_from_expanded |= 1u64 << f;
            if s.can_fly_from(wd, f) {
                for i in 0..n_fly_to {
                    let tf = fly_to[i] as usize;
                    let dc = wd.fly_dest[f][tf];
                    if dc == NO_DEST { continue; }
                    let dcu = dc as usize;
                    let ncost = if tf != cur_fl && fly_exit_pen > 0 {
                        pack_cost(ph, rd, kd, bd, hpl + fly_exit_pen, yd)
                    } else {
                        cost_hi
                    };
                    let nst = st_c + if tf == cur_fl { 1 } else { 24 };
                    if sc.stamp[dcu] != stmp || ncost < sc.best_hi[dcu] || (ncost == sc.best_hi[dcu] && nst < sc.best_lo[dcu]) {
                        sc.stamp[dcu] = stmp; sc.best_hi[dcu] = ncost; sc.best_lo[dcu] = nst;
                        sc.heap.push(Reverse((ncost, nst, dc)));
                    }
                }
            }
        }

        for d in 0..4 {
            let nx = x as i32 + DX[d];
            let ny = y as i32 + DY[d];
            if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { continue; }
            let (nxu, nyu) = (nx as usize, ny as usize);
            let nc = pack_cell(f, nxu, nyu);
            let b = s.get_block_cell(nc);
            if !adjacent && is_target(nc) {
                let nhpl = hpl + step_cost + if b == 11 { lava_cost } else { 0 };
                if nhpl < cur_hp {
                    let ncost = pack_cost(ph, rd, kd, bd, nhpl, yd);
                    let nst = st_c + 1;
                    if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                        sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                        sc.heap.push(Reverse((ncost, nst, nc as u16)));
                    }
                }
                continue;
            }

            let dest = stair_dest_live(s, wd, f, nxu, nyu, b);
            if dest != NO_DEST {
                let dcu = dest as usize;
                let (tf, _, _) = unpack_cell(dcu);
                if ((wd.one_way_mask >> tf) & 1) == 0 {
                    let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                    let nst = st_c + 1;
                    if sc.stamp[dcu] != stmp || ncost < sc.best_hi[dcu] || (ncost == sc.best_hi[dcu] && nst < sc.best_lo[dcu]) {
                        sc.stamp[dcu] = stmp; sc.best_hi[dcu] = ncost; sc.best_lo[dcu] = nst;
                        sc.heap.push(Reverse((ncost, nst, dest)));
                    }
                }
                continue;
            }

            let bu = b as usize;
            let cls = wd.block_cls[bu];
            if b == 0 {
                if f == wd.f_main20 && nxu == 6 && nyu == 2 && !s.main20_event_done { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 11 && opts.allow_lava {
                if hpl + step_cost + lava_cost >= cur_hp { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost + lava_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if cls == CLS_ITEM && !item_is_protected(b, opts.step_protect_items) {
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 68 {
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 16 && opts.allow_yellow && !is_wasted_yellowdoor(s, wd, f, nx, ny) {
                let nyd = yd + 1;
                let need_g = (nyd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (bd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (kd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nyd as i16) > s.items[IT_YELLOW_KEY] && (!has_key_shop || need_g > s.money) { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + step_cost, nyd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 18 && opts.allow_blue && !is_wasted_bluedoor(s, wd, f, nx, ny) {
                let nbd = bd + 1;
                let need_g = (yd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (nbd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (kd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nbd as i16) > s.items[IT_BLUE_KEY] && (!has_key_shop || need_g > s.money) { continue; }
                let ncost = pack_cost(ph, rd, kd, nbd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if b == 19 && opts.allow_red {
                if (s.items[IT_RED_KEY] as u64) < rd + 1 { continue; }
                let ncost = pack_cost(ph, rd + 1, kd, bd, hpl + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if (b == 330 || b == 331) && opts.allow_keydoor && !is_wasted_keydoor(s, wd, f, nx, ny) {
                let nkd = kd + 1; let nyd = yd + 1;
                let need_g = (nyd as i32 - s.items[IT_YELLOW_KEY] as i32).max(0) * 20
                    + (bd as i32 - s.items[IT_BLUE_KEY] as i32).max(0) * 80
                    + (nkd as i32 - s.items[IT_KEYDOOR] as i32).max(0) * 150;
                if (nkd as i16) > s.items[IT_KEYDOOR] && !has_door_shop { continue; }
                if (nyd as i16) > s.items[IT_YELLOW_KEY] && !has_key_shop { continue; }
                if need_g > s.money { continue; }
                let ncost = pack_cost(ph, rd, nkd, bd, hpl + step_cost, nyd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            } else if cls == CLS_ENEMY {
                if max_ed < 0 { continue; }
                let eid = wd.block_enemy[bu] as usize;
                if ((opts.protected_mask >> eid) & 1) != 0 { continue; }
                let dmg = sc.dmg_cache[eid];
                if dmg == UNBREAKABLE || dmg > max_ed { continue; }
                let mut tot = dmg as i64;
                if eid == e_dark_knight {
                    if ((opts.protected_mask >> e_soldier) & 1) != 0 { continue; }
                    let d2 = sc.dmg_cache[e_soldier]; let d3 = sc.dmg_cache[e_ghost_skel];
                    if d2 == UNBREAKABLE || d3 == UNBREAKABLE { continue; }
                    tot += d2 as i64 + d3 as i64;
                } else if eid == e_soldier {
                    let d3 = sc.dmg_cache[e_ghost_skel];
                    if d3 == UNBREAKABLE { continue; }
                    tot += d3 as i64;
                }
                if tot > max_ed as i64 || hpl + tot.max(0) as u64 + step_cost >= cur_hp { continue; }
                let ncost = pack_cost(ph, rd, kd, bd, hpl + tot.max(0) as u64 + step_cost, yd);
                let nst = st_c + 1;
                if sc.stamp[nc] != stmp || ncost < sc.best_hi[nc] || (ncost == sc.best_hi[nc] && nst < sc.best_lo[nc]) {
                    sc.stamp[nc] = stmp; sc.best_hi[nc] = ncost; sc.best_lo[nc] = nst;
                    sc.heap.push(Reverse((ncost, nst, nc as u16)));
                }
            }
        }
    }
    None
}

pub fn cure_poison(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch, protected_mask: u64) -> bool {
    if !s.poison { return true; }
    let mut tbits = [0u64; 151];
    let mut any = false;
    for f in 0..NUM_FLOORS {
        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
        let base = f * FLOOR_CELLS;
        for i in 0..FLOOR_CELLS {
            if s.get_block_cell(base + i) == 58 {
                let c = base + i;
                tbits[c >> 6] |= 1u64 << (c & 63);
                any = true;
            }
        }
    }
    let mut opts = ClearOpts {
        protected_mask,
        step_protect_items: (1 << 0) | (1 << 2), // superPotion, weakWine
        allow_blue: false,
        allow_red: false,
        allow_keydoor: false,
        allow_lava: true,
        max_enemy_dmg: 0,
        ..Default::default()
    };
    if any {
        if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) {
            let (hf, hx, hy) = unpack_cell(hit);
            if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
                return true;
            }
        }
    }
    // Fallback: base9 (1,1) doctor!
    opts.allow_blue = true;
    opts.adjacent_goal = true;
    opts.max_enemy_dmg = 5000;
    if clear_path_to(s, wd, ce, sc, wd.f_base9, 1, 1, opts) {
        if goto_and_act(s, wd, ce, sc, wd.f_base9, 1, 1, MODE_AUTO, true) && s.active_dialog == 3 {
            return s.apply_dialog_choice(wd, if s.money >= 70 { 0 } else { 1 });
        }
    }
    !s.poison
}

pub fn cure_weak(s: &mut GameState, wd: &WorldData, ce: &mut CombatEngine, sc: &mut SearchScratch, protected_mask: u64) -> bool {
    if !s.weak { return true; }
    let mut tbits = [0u64; 151];
    let mut any = false;
    for f in 0..NUM_FLOORS {
        if ((s.visited >> f) & 1) == 0 || ((wd.one_way_mask >> f) & 1) != 0 { continue; }
        let base = f * FLOOR_CELLS;
        for i in 0..FLOOR_CELLS {
            if s.get_block_cell(base + i) == 59 {
                let c = base + i;
                tbits[c >> 6] |= 1u64 << (c & 63);
                any = true;
            }
        }
    }
    if !any { return false; }
    let mut opts = ClearOpts {
        protected_mask,
        step_protect_items: (1 << 0) | (1 << 1), // superPotion, poisonWine
        allow_blue: false,
        allow_red: false,
        allow_keydoor: false,
        allow_lava: true,
        max_enemy_dmg: 0,
        ..Default::default()
    };
    if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) {
        let (hf, hx, hy) = unpack_cell(hit);
        if clear_path_to(s, wd, ce, sc, hf, hx, hy, opts) {
            return true;
        }
    }
    // Fallback when weakened (halved ATK/DEF): allow blueDoor & taking damage to reach a weakWine!
    opts.allow_blue = true;
    opts.max_enemy_dmg = ((s.hp - 1).max(0) as i32).min(20000);
    if let Some(hit) = find_nearest_target(s, wd, ce, sc, &tbits, false, opts) {
        let (hf, hx, hy) = unpack_cell(hit);
        return clear_path_to(s, wd, ce, sc, hf, hx, hy, opts);
    }
    false
}
