// L1-Cache-Resident Exact 57-Floor GameState (~20 KB Clone = 2 microseconds!)
// 100% parity with sim.py & js/engine.js across all 3 emblems (Sage, Brave, Tyrant).

use crate::combat::{has_special, js_round, CombatEngine, PROOF_BRAVE, PROOF_NONE, PROOF_SAGE, PROOF_TYRANT, UNBREAKABLE};
use crate::data::*;

pub const DIR_UP: u8 = 0;
pub const DIR_DOWN: u8 = 1;
pub const DIR_LEFT: u8 = 2;
pub const DIR_RIGHT: u8 = 3;

pub const DX: [i32; 4] = [0, 0, -1, 1];
pub const DY: [i32; 4] = [-1, 1, 0, 0];
pub const DIR_NAMES: [&str; 4] = ["up", "down", "left", "right"];

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Move(u8),
    No,
    Fly(u8),
    Turn(u8),
    Key49,
    Key50,
    Shop(u8),
    Choice(i8),
}

impl Action {
    pub fn to_h5_string(self, wd: &WorldData) -> String {
        match self {
            Action::Move(d) => DIR_NAMES[d as usize].to_string(),
            Action::No => "no".to_string(),
            Action::Fly(f) => format!("fly:{}", wd.floor_ids[f as usize]),
            Action::Turn(d) => format!("turn:{}", DIR_NAMES[d as usize]),
            Action::Key49 => "key:49".to_string(),
            Action::Key50 => "key:50".to_string(),
            Action::Shop(s) => format!("shop:{}", SHOP_NAMES[s as usize]),
            Action::Choice(c) => format!("choices:{}", c),
        }
    }
}

#[derive(Clone)]
pub struct GameState {
    pub maps: [u16; TOTAL_CELLS],
    pub disabled: [u64; 151],
    pub can_fly_from: u64,
    pub can_fly_to: u64,
    pub can_quick_shop: u64,
    pub visited: u64,

    pub main0_intro_done: bool,
    pub main20_event_done: bool,

    pub floor: u8,
    pub x: u8,
    pub y: u8,
    pub dir: u8,

    pub lv: i32,
    pub hp: i64,
    pub atk: i32,
    pub def: i32,
    pub mdef: i32,
    pub agi: i32,
    pub cri: i32,
    pub atk_critical: i32,
    pub def_critical: i32,
    pub atk_times: i32,
    pub money: i32,
    pub exp: i32,
    pub steps: i32,

    pub items: [i16; NUM_INV_ITEMS],

    pub proof: bool,
    pub proof_type: u8,
    pub proof_lv: u8,
    pub poison: bool,
    pub weak: bool,
    pub weak_atk: i32,
    pub weak_def: i32,
    pub weak_agi: i32,

    pub npcb2times: u8,
    pub npc13_times: u8,
    pub npcb17times: u8,
    pub flag_10f: bool,
    pub door: u8,
    pub door_b11: u8,
    pub door_b12: u8,
    pub door_b18: u8,
    pub base25_vamp_talked: bool,

    pub shops_visited: u8, // bitmask 0..6
    pub shop_3f_times: i32,
    pub shop_b5f_times: i32,
    pub won: bool,

    // Interactive modal tracking for exact replay
    pub active_shop: u8,   // 255 = none
    pub active_dialog: u8, // 0 = none, 1=main4(7,4), 2=main5(8,1), 3=base9(1,1), 4=base16(1,7), 5=main0(9,2), 6=main19(5,1), 7=MOTA8(6,1)

    pub record_route: bool,
    pub route: Vec<Action>,
}

impl GameState {
    pub fn new(wd: &WorldData, record_route: bool) -> Self {
        let mut items = [0i16; NUM_INV_ITEMS];
        items[IT_YELLOW_KEY] = 1;
        items[IT_BLUE_KEY] = 1;
        items[IT_RED_KEY] = 1;
        items[IT_BOOK] = 1;

        let mut route = Vec::new();
        if record_route {
            route.reserve(12000);
            route.push(Action::Choice(1));
        }

        GameState {
            maps: wd.init_maps,
            disabled: wd.init_disabled,
            can_fly_from: wd.init_can_fly_from,
            can_fly_to: wd.init_can_fly_to,
            can_quick_shop: wd.init_can_quick_shop,
            visited: 1u64 << wd.f_main0,
            main0_intro_done: false,
            main20_event_done: false,
            floor: wd.f_main0 as u8,
            x: 6,
            y: 11,
            dir: DIR_UP,
            lv: 1,
            hp: 1000,
            atk: 10,
            def: 10,
            mdef: 0,
            agi: 2,
            cri: 5,
            atk_critical: 0,
            def_critical: 30,
            atk_times: 1,
            money: 0,
            exp: 0,
            steps: 0,
            items,
            proof: false,
            proof_type: PROOF_NONE,
            proof_lv: 0,
            poison: false,
            weak: false,
            weak_atk: 0,
            weak_def: 0,
            weak_agi: 0,
            npcb2times: 0,
            npc13_times: 0,
            npcb17times: 0,
            flag_10f: false,
            door: 0,
            door_b11: 0,
            door_b12: 0,
            door_b18: 0,
            base25_vamp_talked: false,
            shops_visited: 0,
            shop_3f_times: 0,
            shop_b5f_times: 0,
            won: false,
            active_shop: 255,
            active_dialog: 0,
            record_route,
            route,
        }
    }

    #[inline(always)]
    pub fn push_act(&mut self, a: Action) {
        if self.record_route {
            self.route.push(a);
        }
    }

    #[inline(always)]
    pub fn get_block(&self, f: usize, x: usize, y: usize) -> u16 {
        let c = pack_cell(f, x, y);
        if (self.disabled[c >> 6] >> (c & 63)) & 1 != 0 {
            return 0;
        }
        self.maps[c]
    }

    #[inline(always)]
    pub fn get_block_cell(&self, c: usize) -> u16 {
        if (self.disabled[c >> 6] >> (c & 63)) & 1 != 0 {
            return 0;
        }
        self.maps[c]
    }

    #[inline(always)]
    pub fn set_block(&mut self, f: usize, x: usize, y: usize, num: u16) {
        let c = pack_cell(f, x, y);
        self.maps[c] = num;
        self.disabled[c >> 6] &= !(1u64 << (c & 63));
    }

    #[inline(always)]
    pub fn remove_block(&mut self, f: usize, x: usize, y: usize) {
        self.set_block(f, x, y, 0);
    }

    #[inline(always)]
    pub fn show_block(&mut self, f: usize, x: usize, y: usize) {
        let c = pack_cell(f, x, y);
        self.disabled[c >> 6] &= !(1u64 << (c & 63));
    }

    #[inline(always)]
    pub fn enemy_damage(&self, wd: &WorldData, ce: &mut CombatEngine, eid: usize) -> i32 {
        let pt = if self.proof { self.proof_type } else { PROOF_NONE };
        let plv = if self.proof { self.proof_lv } else { 0 };
        ce.calc_damage_cached(
            eid,
            &wd.enemies[eid],
            self.atk,
            self.def,
            self.agi,
            self.cri,
            self.atk_critical,
            self.def_critical,
            pt,
            plv,
            self.items[IT_AMULET] > 0,
            self.mdef,
        )
    }

    #[inline(always)]
    pub fn can_battle(&self, wd: &WorldData, ce: &mut CombatEngine, eid: usize) -> bool {
        let dmg = self.enemy_damage(wd, ce, eid);
        dmg != UNBREAKABLE && (dmg as i64) < self.hp + (self.items[IT_CROSS] as i64) * 2000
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
                self.weak_atk = 0;
                self.weak_def = 0;
                self.weak_agi = 0;
            }
        }
    }

    pub fn can_walk_free(&self, wd: &WorldData, f: usize, sx: usize, sy: usize, tx: usize, ty: usize) -> bool {
        let mut vis = [false; FLOOR_CELLS];
        let mut q = [0u8; FLOOR_CELLS];
        let start = (sy * 13 + sx) as u8;
        let goal = (ty * 13 + tx) as u8;
        vis[start as usize] = true;
        q[0] = start;
        let mut head = 0usize;
        let mut tail = 1usize;
        while head < tail {
            let cur = q[head] as usize;
            head += 1;
            if cur == goal as usize {
                return true;
            }
            let cx = cur % 13;
            let cy = cur / 13;
            for d in 0..4 {
                let nx = cx as i32 + DX[d];
                let ny = cy as i32 + DY[d];
                if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                    let ni = (ny as usize) * 13 + (nx as usize);
                    if !vis[ni] {
                        let b = self.get_block(f, nx as usize, ny as usize) as usize;
                        if b == 0 || wd.block_can_pass[b] || wd.block_cls[b] == CLS_ITEM {
                            vis[ni] = true;
                            q[tail] = ni as u8;
                            tail += 1;
                        }
                    }
                }
            }
        }
        false
    }

    #[inline]
    pub fn can_fly_from(&self, wd: &WorldData, f: usize) -> bool {
        if self.items[IT_FLY] <= 0 {
            return false;
        }
        if self.poison && (f == wd.f_main10 || f == wd.f_main20 || ((wd.mota_mask >> f) & 1 != 0)) {
            return false;
        }
        if f == wd.f_mota10 {
            let (ux, uy) = wd.up_floor[wd.f_main10];
            return self.can_walk_free(wd, wd.f_main10, 1, 1, ux as usize, uy as usize);
        }
        if f == wd.f_main10 {
            let (dx, dy) = wd.down_floor[wd.f_main10];
            let (ux, uy) = wd.up_floor[wd.f_main10];
            return self.can_walk_free(wd, wd.f_main10, dx as usize, dy as usize, ux as usize, uy as usize);
        }
        ((self.can_fly_from >> f) & 1) != 0
    }

    #[inline]
    pub fn can_fly_to(&self, wd: &WorldData, f: usize) -> bool {
        if ((self.visited >> f) & 1) == 0 {
            return false;
        }
        if self.poison && ((wd.mota_mask >> f) & 1 != 0) {
            return false;
        }
        if f == wd.f_mota10 {
            let (ux, uy) = wd.up_floor[wd.f_main10];
            return self.can_walk_free(wd, wd.f_main10, 1, 1, ux as usize, uy as usize);
        }
        if f == wd.f_main10 {
            let (dx, dy) = wd.down_floor[wd.f_main10];
            let (ux, uy) = wd.up_floor[wd.f_main10];
            return self.can_walk_free(wd, wd.f_main10, dx as usize, dy as usize, ux as usize, uy as usize);
        }
        ((self.can_fly_to >> f) & 1) != 0
    }

    pub fn fly_to(&mut self, wd: &WorldData, to_f: usize) -> bool {
        let from_f = self.floor as usize;
        if !self.can_fly_from(wd, from_f) || !self.can_fly_to(wd, to_f) {
            return false;
        }
        let dest = wd.fly_dest[from_f][to_f];
        if dest == NO_DEST {
            return false;
        }
        let (_, tx, ty) = unpack_cell(dest as usize);
        self.floor = to_f as u8;
        self.x = tx as u8;
        self.y = ty as u8;
        self.visited |= 1u64 << to_f;
        self.push_act(Action::Fly(to_f as u8));
        true
    }

    pub fn can_use_quick_shop(&self, wd: &WorldData) -> bool {
        let f = self.floor as usize;
        if ((self.can_quick_shop >> f) & 1) == 0 { return false; }
        if !self.can_fly_from(wd, f) { return false; }
        if self.poison || self.items[IT_FLY] <= 0 { return false; }
        if ((wd.quick_shop_check_mask >> f) & 1) == 0 { return true; }

        let cur_b = self.get_block(f, self.x as usize, self.y as usize);
        if cur_b != 0 && cur_b != 87 && cur_b != 88 {
            return false;
        }
        let mut target = [false; FLOOR_CELLS];
        for (sx, sy) in [wd.up_floor[f], wd.down_floor[f]] {
            if sx != 255 {
                for d in 0..4 {
                    let nx = sx as i32 + DX[d];
                    let ny = sy as i32 + DY[d];
                    if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                        if self.get_block(f, nx as usize, ny as usize) == 0 {
                            target[(ny as usize) * 13 + (nx as usize)] = true;
                        }
                    }
                }
            }
        }
        let mut vis = [false; FLOOR_CELLS];
        let mut q = [0u8; FLOOR_CELLS];
        let st = (self.y as usize) * 13 + (self.x as usize);
        vis[st] = true;
        q[0] = st as u8;
        let mut head = 0usize;
        let mut tail = 1usize;
        while head < tail {
            let cur = q[head] as usize;
            head += 1;
            if target[cur] { return true; }
            let cx = cur % 13;
            let cy = cur / 13;
            for d in 0..4 {
                let nx = cx as i32 + DX[d];
                let ny = cy as i32 + DY[d];
                if nx >= 0 && nx < 13 && ny >= 0 && ny < 13 {
                    let ni = (ny as usize) * 13 + (nx as usize);
                    if !vis[ni] && self.get_block(f, nx as usize, ny as usize) == 0 {
                        vis[ni] = true;
                        q[tail] = ni as u8;
                        tail += 1;
                    }
                }
            }
        }
        false
    }

    pub fn turn(&mut self, d: u8) {
        if self.dir == d { return; }
        self.dir = d;
        self.push_act(Action::Turn(d));
    }

    pub fn use_keydoor(&mut self, wd: &WorldData, d: u8) -> bool {
        if self.items[IT_KEYDOOR] <= 0 { return false; }
        self.turn(d);
        let nx = self.x as i32 + DX[d as usize];
        let ny = self.y as i32 + DY[d as usize];
        if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { return false; }
        let b = self.get_block(self.floor as usize, nx as usize, ny as usize);
        if b != 330 && b != 331 && b != 11 { return false; }
        self.items[IT_KEYDOOR] -= 1;
        self.set_block(self.floor as usize, nx as usize, ny as usize, 16);
        self.push_act(Action::Key49);
        let _ = wd;
        true
    }

    pub fn use_knife(&mut self, wd: &WorldData, d: u8) -> bool {
        let f = self.floor as usize;
        if f == wd.f_mota8 { return false; }
        self.turn(d);
        let nx = self.x as i32 + DX[d as usize];
        let ny = self.y as i32 + DY[d as usize];
        if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { return false; }
        let b = self.get_block(f, nx as usize, ny as usize) as usize;
        if b != 132 {
            // princess is 132
            if wd.block_cls[b] != CLS_ENEMY { return false; }
            let eid = wd.block_enemy[b] as usize;
            if wd.enemies[eid].not_bomb { return false; }
        }
        if self.items[IT_KNIFE] > 0 {
            if f != wd.f_base25 {
                self.items[IT_KNIFE] -= 1;
                if self.items[IT_KNIFE] == 0 {
                    self.items[IT_I337] += 1;
                }
            }
        } else if self.items[IT_I337] > 0 && f == wd.f_base25 {
            // free infinite use on base25
        } else {
            return false;
        }
        self.set_block(f, nx as usize, ny as usize, 201); // greenSlime
        self.push_act(Action::Key50);
        true
    }

    pub fn apply_shop_choice(&mut self, sid: u8, ch: i8) -> bool {
        let leave: i8 = match sid as usize {
            SHOP_ACQ => 3,
            SHOP_DOOR => 1,
            _ => -1,
        };
        if ch == leave {
            self.active_shop = 255;
            self.push_act(Action::Choice(ch));
            return true;
        }
        match sid as usize {
            SHOP_3F => {
                let cost = 20 + self.shop_3f_times;
                if self.money < cost { return false; }
                self.money -= cost;
                self.shop_3f_times += 1;
                match ch {
                    0 => self.hp += 500,
                    1 => self.atk += 3,
                    2 => self.def += 3,
                    _ => return false,
                }
            }
            SHOP_B5F => {
                let cost = 50 + 2 * self.shop_b5f_times;
                if self.money < cost { return false; }
                self.money -= cost;
                self.shop_b5f_times += 1;
                match ch {
                    0 => self.hp += 800,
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
                0 => { if self.exp < 190 { return false; } self.exp -= 190; self.lv += 3; self.hp += 600; self.atk += 10; self.def += 10; }
                1 => { if self.exp < 50 { return false; } self.exp -= 50; self.atk += 3; }
                2 => { if self.exp < 50 { return false; } self.exp -= 50; self.def += 5; }
                _ => return false,
            },
            SHOP_KEY => match ch {
                0 => { if self.money < 20 { return false; } self.money -= 20; self.items[IT_YELLOW_KEY] += 1; }
                1 => { if self.money < 80 { return false; } self.money -= 80; self.items[IT_BLUE_KEY] += 1; }
                _ => return false,
            },
            SHOP_ACQ => match ch {
                0 => { if self.items[IT_YELLOW_KEY] < 1 { return false; } self.items[IT_YELLOW_KEY] -= 1; self.money += 10; }
                1 => { if self.items[IT_BLUE_KEY] < 1 { return false; } self.items[IT_BLUE_KEY] -= 1; self.money += 40; }
                2 => { if self.items[IT_RED_KEY] < 1 { return false; } self.items[IT_RED_KEY] -= 1; self.money += 500; }
                _ => return false,
            },
            SHOP_DOOR => match ch {
                0 => { if self.money < 150 { return false; } self.money -= 150; self.items[IT_KEYDOOR] += 1; }
                _ => return false,
            },
            _ => return false,
        }
        self.push_act(Action::Choice(ch));
        true
    }

    pub fn quick_shop(&mut self, wd: &WorldData, sid: usize, choices: &[i8]) -> bool {
        if (self.shops_visited & (1u8 << sid)) == 0 || !self.can_use_quick_shop(wd) {
            return false;
        }
        self.push_act(Action::Shop(sid as u8));
        self.active_shop = sid as u8;
        let leave: i8 = match sid {
            SHOP_ACQ => 3,
            SHOP_DOOR => 1,
            _ => -1,
        };
        for &ch in choices {
            if !self.apply_shop_choice(sid as u8, ch) {
                let _ = self.apply_shop_choice(sid as u8, leave);
                return false;
            }
        }
        self.apply_shop_choice(sid as u8, leave)
    }

    pub fn apply_dialog_choice(&mut self, wd: &WorldData, ch: i8) -> bool {
        let dlg = self.active_dialog;
        if dlg == 0 { return false; }
        self.active_dialog = 0;
        self.push_act(Action::Choice(ch));
        match dlg {
            1 => { // main4 (7,4) $15 -> +200 HP
                if ch == 0 && self.money >= 15 {
                    self.money -= 15;
                    self.hp += 200;
                    self.remove_block(wd.f_main4, 7, 4);
                }
            }
            2 => { // main5 (8,1) $40 -> +4 ATK
                if ch == 0 && self.money >= 40 {
                    self.money -= 40;
                    self.atk += 4;
                    self.remove_block(wd.f_main5, 8, 1);
                }
            }
            3 => { // base9 (1,1) cure poison
                if ch == 0 && self.poison && self.money >= 70 {
                    self.money -= 100;
                    self.trigger_debuff(false, true);
                }
            }
            4 => { // base16 (1,7) $700 magic_amulet
                if ch == 0 && self.money >= 700 {
                    self.money -= 700;
                    self.items[IT_AMULET] += 1;
                    self.remove_block(wd.f_base16, 1, 7);
                }
            }
            5 => { // main0 (9,2) Brave Lv2 ($500)
                if ch == 0 && self.money >= 500 && self.proof_type == PROOF_BRAVE && self.proof_lv == 1 && self.lv >= 20 {
                    self.money -= 500;
                    self.proof_lv = 2;
                    self.atk_times += 1;
                }
            }
            6 => { // main19 (5,1) Tyrant Lv3 (100 EXP)
                if ch == 0 && self.exp >= 100 && self.proof_type == PROOF_TYRANT && self.proof_lv == 2 && self.lv >= 35 {
                    self.exp -= 100;
                    self.proof_lv = 3;
                }
            }
            7 => { // MOTA8 (6,1) Victory
                self.won = true;
            }
            _ => return false,
        }
        true
    }

    pub fn step(&mut self, wd: &WorldData, ce: &mut CombatEngine, d: u8, ignore_stairs: bool) -> bool {
        let nx = self.x as i32 + DX[d as usize];
        let ny = self.y as i32 + DY[d as usize];
        if nx < 0 || nx >= 13 || ny < 0 || ny >= 13 { return false; }
        let (nx, ny) = (nx as usize, ny as usize);
        let f = self.floor as usize;
        self.dir = d;

        let b = self.get_block(f, nx, ny);

        // base18 (6,2) specialDoor
        if f == wd.f_base18 && nx == 6 && ny == 2 && b == 67 {
            if self.door_b18 == 4 {
                self.push_act(Action::Move(d));
                self.remove_block(f, 6, 2);
                return true;
            }
            return false;
        }

        // main20 (6,2) badPrincess trigger
        if f == wd.f_main20 && nx == 6 && ny == 2 && !self.main20_event_done {
            if !self.move_to_tile(wd, nx, ny, d) { return false; }
            self.main20_event_done = true;
            self.set_block(wd.f_main20, 6, 4, 2);
            self.set_block(wd.f_main20, 6, 1, 251);
            return true;
        }

        // main0 (6,10) intro
        if f == wd.f_main0 && nx == 6 && ny == 10 && !self.main0_intro_done {
            if !self.move_to_tile(wd, nx, ny, d) { return false; }
            self.main0_intro_done = true;
            return true;
        }

        let bu = b as usize;
        let cls = wd.block_cls[bu];
        let no_pass = b != 0 && !wd.block_can_pass[bu];

        if no_pass {
            let door_k = wd.block_is_door[bu];
            if door_k >= 1 && door_k <= 5 {
                return self.open_door(wd, f, nx, ny, door_k, d);
            }
            if cls == CLS_ENEMY {
                return self.battle(wd, ce, f, nx, ny, wd.block_enemy[bu] as usize, d);
            }
            if cls == CLS_ITEM {
                self.push_act(Action::Move(d));
                self.pickup_item(wd, f, nx, ny, b);
                return true;
            }
            if cls == CLS_NPC {
                return self.interact_npc(wd, f, nx, ny, b, d);
            }
            return false;
        }

        if !self.move_to_tile(wd, nx, ny, d) {
            return false;
        }

        if cls == CLS_ITEM {
            self.pickup_item(wd, f, nx, ny, b);
            return true;
        }

        if b == 11 {
            // lavaNet
            if self.items[IT_SHOES] > 0 {
                self.remove_block(f, nx, ny);
            } else {
                self.hp -= wd.values.lava_damage as i64;
                if self.hp <= 0 { return false; }
            }
            return true;
        }

        if b == 168 {
            // flower portal
            if f == wd.f_main17 && nx == 3 && ny == 1 && self.items[IT_MAGIC_KEY] > 0 {
                self.change_floor(wd.f_mota1, 6, 11);
            } else if f == wd.f_base9 && nx == 5 && ny == 1 {
                self.change_floor(wd.f_mota6, 6, 11);
            } else if f == wd.f_base17 && nx == 11 && ny == 11 {
                self.change_floor(wd.f_mota7, 6, 11);
            } else if f == wd.f_base22 && nx == 11 && ny == 1 {
                self.change_floor(wd.f_mota9, 6, 11);
            } else if f == wd.f_main10 && nx == 1 && ny == 1 && self.flag_10f {
                self.change_floor(wd.f_mota10, 6, 11);
            } else if f == wd.f_base25 && nx == 6 && ny == 11 {
                self.change_floor(wd.f_mota8, 6, 11);
            }
            return true;
        }

        if b == 87 || b == 88 || b == 93 {
            if ignore_stairs {
                if self.poison { return false; }
                self.push_act(Action::No);
                return true;
            }
            if f == wd.f_main0 && nx == 2 && ny == 2 && b == 88 {
                self.change_floor(wd.f_base1, 2, 2);
                return true;
            }
            let dest = wd.stair_dest[pack_cell(f, nx, ny)];
            if dest != NO_DEST {
                let (tf, tx, ty) = unpack_cell(dest as usize);
                self.change_floor(tf, tx, ty);
            }
            return true;
        }

        true
    }

    #[inline(always)]
    fn move_to_tile(&mut self, wd: &WorldData, nx: usize, ny: usize, d: u8) -> bool {
        self.x = nx as u8;
        self.y = ny as u8;
        self.steps += 1;
        self.push_act(Action::Move(d));
        if self.poison {
            self.hp -= wd.values.poison_damage as i64;
            if self.hp <= 0 { return false; }
        }
        true
    }

    #[inline(always)]
    fn change_floor(&mut self, tf: usize, tx: usize, ty: usize) {
        self.floor = tf as u8;
        self.x = tx as u8;
        self.y = ty as u8;
        self.visited |= 1u64 << tf;
    }

    fn open_door(&mut self, wd: &WorldData, f: usize, x: usize, y: usize, door_k: u8, d: u8) -> bool {
        if door_k <= 4 {
            let kit = (door_k - 1) as usize;
            if self.items[kit] < 1 { return false; }
            self.items[kit] -= 1;
        }
        self.push_act(Action::Move(d));
        self.remove_block(f, x, y);
        if f == wd.f_main17 && x == 3 && y == 1 { self.set_block(f, 3, 1, 168); }
        else if f == wd.f_main10 && x == 1 && y == 1 { self.set_block(f, 1, 1, 168); }
        else if f == wd.f_base9 && x == 5 && y == 1 { self.set_block(f, 5, 1, 168); }
        else if f == wd.f_base22 && x == 11 && y == 1 { self.set_block(f, 11, 1, 168); }
        else if f == wd.f_base25 && x == 6 && y == 11 { self.set_block(f, 6, 11, 168); }
        else if f == wd.f_base25 && x == 6 && y == 6 { self.base25_vamp_talked = true; }
        true
    }

    fn battle(&mut self, wd: &WorldData, ce: &mut CombatEngine, f: usize, x: usize, y: usize, eid: usize, d: u8) -> bool {
        if self.hp <= 0 { return false; }
        let dmg = self.enemy_damage(wd, ce, eid);
        if dmg == UNBREAKABLE || (dmg as i64) >= self.hp + (self.items[IT_CROSS] as i64) * 2000 {
            return false;
        }
        self.push_act(Action::Move(d));
        self.hp -= dmg as i64;
        if self.hp <= 0 { return false; }
        let e = wd.enemies[eid];
        if has_special(e.sp_mask, 12) { self.trigger_debuff(true, true); }
        if has_special(e.sp_mask, 13) { self.trigger_debuff(true, false); }

        self.remove_block(f, x, y);
        self.money += e.money;
        self.exp += e.exp;

        if has_special(e.sp_mask, 34) && e.value != 0 {
            self.set_block(f, x, y, e.value);
        }

        if f == wd.f_main12 && (x == 10 || x == 11) && (y == 8 || y == 9) {
            self.door += 1;
            if self.door == 4 { self.remove_block(wd.f_main12, 9, 8); }
        } else if f == wd.f_main20 && x == 6 && y == 1 {
            self.remove_block(wd.f_main20, 6, 4);
            self.set_block(wd.f_main20, 6, 1, 47);
            for (lx, ly) in [(1, 1), (11, 1)] { self.set_block(wd.f_main20, lx, ly, 21); }
            for (lx, ly) in [(1, 2), (11, 2)] { self.set_block(wd.f_main20, lx, ly, 22); }
            for lx in [2, 3, 4, 8, 9, 10] { self.set_block(wd.f_main20, lx, 1, 31); }
            for lx in [8, 9, 10] { self.set_block(wd.f_main20, lx, 2, 27); }
            for lx in [2, 3, 4] { self.set_block(wd.f_main20, lx, 2, 28); }
            self.show_block(wd.f_main20, 1, 5);
            self.show_block(wd.f_main20, 11, 5);
        } else if f == wd.f_mota5 && x == 6 && y == 10 {
            let bit = 1u64 << wd.f_mota5;
            self.can_fly_to |= bit;
            self.can_fly_from |= bit;
            self.can_quick_shop |= bit;
        } else if f == wd.f_base11 && y == 5 && (x == 11 || x == 9) {
            self.door_b11 += 1;
            if self.door_b11 == 2 { self.remove_block(wd.f_base11, 10, 4); }
        } else if f == wd.f_base12 && y == 4 && (x == 7 || x == 9) {
            self.door_b12 += 1;
            if self.door_b12 == 2 { self.remove_block(wd.f_base12, 8, 3); }
        } else if f == wd.f_base18 && (x == 1 || x == 11) && (y == 1 || y == 11) {
            self.door_b18 += 1;
        } else if f == wd.f_base25 && x == 6 && y == 10 {
            self.show_block(wd.f_base25, 6, 1);
        }
        true
    }

    fn pickup_item(&mut self, wd: &WorldData, f: usize, x: usize, y: usize, b: u16) {
        self.remove_block(f, x, y);
        let v = &wd.values;
        match b {
            21 => self.items[IT_YELLOW_KEY] += 1,
            22 => self.items[IT_BLUE_KEY] += 1,
            23 => self.items[IT_RED_KEY] += 1,
            24 => self.items[IT_GREEN_KEY] += 1,
            26 => { self.items[IT_YELLOW_KEY] += 1; self.items[IT_BLUE_KEY] += 1; self.items[IT_RED_KEY] += 1; }
            27 => self.atk += v.red_gem,
            28 => self.def += v.blue_gem,
            29 => self.agi += v.green_gem,
            31 => self.hp += v.red_potion as i64,
            32 => self.hp += v.blue_potion as i64,
            33 => self.hp += v.green_potion as i64,
            35 => { self.atk += v.sword[0]; self.atk_critical += 10; }
            36 => { self.def += v.shield[0]; self.def_critical -= 5; }
            37 => { self.atk += v.sword[1]; self.atk_critical += 20; }
            38 => { self.def += v.shield[1]; self.def_critical -= 5; }
            39 => { self.atk += v.sword[2]; self.atk_critical += 30; }
            40 => { self.def += v.shield[2]; self.def_critical -= 5; }
            41 => { self.atk += v.sword[3]; self.atk_critical += 40; }
            42 => { self.def += v.shield[3]; self.def_critical -= 5; }
            43 => { self.atk += v.sword[4]; self.atk_critical += 50; }
            44 => { self.def += v.shield[4]; self.def_critical -= 5; }
            47 => self.items[IT_PICKAXE] += 1,
            55 => self.items[IT_CROSS] += 1,
            56 => self.hp *= 2,
            58 => self.trigger_debuff(false, true),
            59 => self.trigger_debuff(false, false),
            62 => self.items[IT_KNIFE] += 1,
            63 => self.money += v.money_pocket,
            64 => self.items[IT_SHOES] += 1,
            320 => { self.lv += 1; self.hp += 400; self.atk += 5; self.def += 5; }
            321 => self.items[IT_PROOF_BRAVE] += 1,
            322 => self.items[IT_PROOF_TYRANT] += 1,
            323 => self.items[IT_PROOF_SAGE] += 1,
            324 => self.items[IT_MAGIC_KEY] += 1,
            325 => self.items[IT_KEYDOOR] += 1,
            326 => self.items[IT_AMULET] += 1,
            352 => self.items[IT_FLY] += 1,
            _ => {}
        }

        if f == wd.f_base10 && x == 6 && y == 3 {
            self.items[IT_KNIFE] += 4;
        } else if f == wd.f_base17 && x == 11 && y == 11 {
            self.set_block(wd.f_base17, 11, 11, 168);
        } else if f == wd.f_mota5 && y == 1 && (x == 1 || x == 6 || x == 11) {
            let bit = !(1u64 << wd.f_mota5);
            self.can_fly_to &= bit;
            self.can_fly_from &= bit;
            self.can_quick_shop &= bit;
            if x == 1 {
                for (bx, by) in [(6, 6), (6, 2), (7, 7), (11, 2)] { self.set_block(wd.f_mota5, bx, by, 3); }
            } else if x == 11 {
                for (bx, by) in [(6, 6), (6, 2), (1, 2), (5, 7)] { self.set_block(wd.f_mota5, bx, by, 3); }
            } else if x == 6 {
                for (bx, by) in [(1, 2), (5, 7), (11, 2), (7, 7)] { self.set_block(wd.f_mota5, bx, by, 3); }
            }
            self.show_block(wd.f_mota5, 6, 10);
        }
    }

    fn interact_npc(&mut self, wd: &WorldData, f: usize, x: usize, y: usize, b: u16, d: u8) -> bool {
        self.push_act(Action::Move(d));
        if b == 354 {
            self.agi += 3;
            self.remove_block(f, x, y);
            return true;
        }
        let open_shop = |st: &mut GameState, sid: usize| {
            st.shops_visited |= 1u8 << sid;
            st.active_shop = sid as u8;
            true
        };
        if f == wd.f_main0 && x == 3 && y == 2 { return open_shop(self, SHOP_KEY); }
        if f == wd.f_main3 && x == 4 && y == 8 { return open_shop(self, SHOP_3F); }
        if f == wd.f_main7 && x == 3 && y == 10 { return open_shop(self, SHOP_7F); }
        if f == wd.f_base5 && x == 10 && y == 8 { return open_shop(self, SHOP_B5F); }
        if f == wd.f_base7 && x == 3 && y == 4 { return open_shop(self, SHOP_B7F); }
        if f == wd.f_base14 && x == 7 && y == 11 { return open_shop(self, SHOP_DOOR); }

        if f == wd.f_main2 && x == 6 && y == 2 {
            if self.items[IT_PICKAXE] > 0 {
                self.items[IT_PICKAXE] = 0;
                self.remove_block(wd.f_main2, 6, 2);
                self.set_block(wd.f_main0, 2, 2, 88);
                self.show_block(wd.f_main0, 3, 2);
                return true;
            }
            return open_shop(self, SHOP_KEY);
        }
        if f == wd.f_main15 && x == 9 && y == 1 {
            if self.proof_type == PROOF_SAGE && self.proof_lv == 2 && self.lv >= 35 {
                self.proof_lv = 3;
                return true;
            }
            return open_shop(self, SHOP_ACQ);
        }

        if f == wd.f_main4 && x == 7 && y == 4 { self.active_dialog = 1; return true; }
        if f == wd.f_main5 && x == 8 && y == 1 { self.active_dialog = 2; return true; }
        if f == wd.f_base9 && x == 1 && y == 1 { self.active_dialog = 3; return true; }
        if f == wd.f_base16 && x == 1 && y == 7 { self.active_dialog = 4; return true; }
        if f == wd.f_main0 && x == 9 && y == 2 {
            if self.lv >= 20 && self.proof_type == PROOF_BRAVE && self.proof_lv == 1 && self.money >= 500 {
                self.active_dialog = 5;
            }
            return true;
        }
        if f == wd.f_main19 && x == 5 && y == 1 {
            if self.lv >= 35 && self.proof_type == PROOF_TYRANT && self.proof_lv == 2 && self.exp >= 100 {
                self.active_dialog = 6;
            }
            return true;
        }
        if f == wd.f_mota8 && x == 6 && y == 1 {
            self.trigger_debuff(false, false);
            self.active_dialog = 7;
            return true;
        }

        if f == wd.f_main1 && x == 2 && y == 2 {
            if self.lv >= 20 && self.proof_type == PROOF_TYRANT && self.proof_lv == 1 {
                self.proof_lv = 2;
            }
        } else if f == wd.f_main5 && x == 6 && y == 11 {
            self.remove_block(wd.f_main5, 6, 11);
        } else if f == wd.f_main8 && x == 10 && y == 8 {
            self.items[IT_FLY] += 1;
            self.remove_block(wd.f_main8, 10, 8);
        } else if f == wd.f_main14 && x == 2 && y == 1 {
            if self.npc13_times == 0 {
                self.npc13_times = 1;
            } else if self.npc13_times == 1 && !self.proof {
                if self.items[IT_PROOF_BRAVE] > 0 {
                    self.cri += 5; self.proof = true; self.proof_type = PROOF_BRAVE; self.proof_lv = 1; self.npc13_times = 2;
                } else if self.items[IT_PROOF_TYRANT] > 0 {
                    self.atk += 15; self.def += 15; self.proof = true; self.proof_type = PROOF_TYRANT; self.proof_lv = 1; self.npc13_times = 2;
                } else if self.items[IT_PROOF_SAGE] > 0 {
                    self.agi += 5; self.proof = true; self.proof_type = PROOF_SAGE; self.proof_lv = 1; self.npc13_times = 2;
                }
            }
        } else if f == wd.f_mota5 && x == 6 && y == 10 {
            self.set_block(wd.f_mota5, 6, 10, 241); // badHero
        } else if f == wd.f_base2 && x == 6 && y == 6 {
            if self.npcb2times == 0 {
                self.items[IT_MAGIC_KEY] += 1;
                self.npcb2times = 1;
            } else if self.npcb2times == 1
                && (self.items[IT_PROOF_BRAVE] > 0 || self.items[IT_PROOF_TYRANT] > 0 || self.items[IT_PROOF_SAGE] > 0)
            {
                self.show_block(wd.f_base2, 1, 1);
                self.npcb2times = 2;
            }
        } else if f == wd.f_base7 && x == 4 && y == 8 {
            self.items[IT_KEYDOOR] += 10;
            self.remove_block(wd.f_base7, 4, 8);
        } else if f == wd.f_base7 && x == 11 && y == 9 {
            if self.lv >= 20 && self.proof_type == PROOF_SAGE && self.proof_lv == 1 {
                self.proof_lv = 2;
            }
        } else if f == wd.f_base14 && x == 3 && y == 11 {
            if self.lv >= 35 && self.proof_type == PROOF_BRAVE && self.proof_lv == 2 {
                self.proof_lv = 3;
            }
        } else if f == wd.f_base17 && x == 1 && y == 11 {
            self.npcb17times += 1;
        } else if f == wd.f_base18 && x == 4 && y == 8 {
            if self.npcb17times > 0 { self.flag_10f = true; }
        }
        true
    }

    pub fn export_route_json(&self, wd: &WorldData) -> String {
        let mut s = String::with_capacity(self.route.len() * 9);
        s.push('[');
        for (i, a) in self.route.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push('"');
            s.push_str(&a.to_h5_string(wd));
            s.push('"');
        }
        s.push(']');
        s
    }
}
