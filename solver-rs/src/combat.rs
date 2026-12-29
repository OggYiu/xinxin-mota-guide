// Exact 0-HP-discrepancy Native Rust Combat Engine for 新新魔塔 Ver 1.1 (Speedy Mode)
// Zero-allocation scratch buffers + 65,536-slot open-addressed u64-keyed cache (~500x faster for Brave/Tyrant!).

use crate::data::Enemy;

pub const UNBREAKABLE: i32 = i32::MAX;

pub const PROOF_NONE: u8 = 0;
pub const PROOF_SAGE: u8 = 1;
pub const PROOF_BRAVE: u8 = 2;
pub const PROOF_TYRANT: u8 = 3;

const CACHE_BITS: usize = 16;
const CACHE_SIZE: usize = 1 << CACHE_BITS;
const CACHE_MASK: usize = CACHE_SIZE - 1;

#[inline(always)]
pub fn js_round(x: f64) -> i32 {
    (x + 0.5).floor() as i32
}

#[inline(always)]
fn calc_base(atk: i32, def: i32, thresh: i32) -> i32 {
    if atk > def {
        atk - def
    } else if atk >= def - thresh && atk <= def {
        1
    } else {
        0
    }
}

#[inline(always)]
pub fn has_special(sp_mask: u64, code: u32) -> bool {
    (sp_mask & (1u64 << code)) != 0
}

pub struct CombatEngine {
    // Reusable scratch arrays (zero heap allocation inside calc_damage!)
    f1: Box<[f64; 5002]>,
    g1: Box<[f64; 5002]>,
    f2: Box<[[f64; 5002]; 6]>,
    g2: Box<[[f64; 5002]; 6]>,
    // Fast direct-mapped open cache (64K entries = 1 MB per thread)
    cache_keys: Vec<u64>,
    cache_vals: Vec<i32>,
}

impl CombatEngine {
    pub fn new() -> Self {
        CombatEngine {
            f1: Box::new([0.0; 5002]),
            g1: Box::new([0.0; 5002]),
            f2: Box::new([[0.0; 5002]; 6]),
            g2: Box::new([[0.0; 5002]; 6]),
            cache_keys: vec![u64::MAX; CACHE_SIZE],
            cache_vals: vec![0; CACHE_SIZE],
        }
    }

    #[inline(always)]
    fn pack_key(
        eid: usize,
        h_atk: i32,
        h_def: i32,
        h_agi: i32,
        h_cri: i32,
        ac: i32,
        dc: i32,
        proof_type: u8,
        proof_lv: u8,
        has_amulet: bool,
    ) -> u64 {
        let pcode: u64 = ((proof_type as u64) << 2) | (proof_lv as u64 & 3);
        let a = (h_atk.clamp(0, 4095)) as u64;
        let d = (h_def.clamp(0, 4095)) as u64;
        let ag = (h_agi.clamp(0, 63)) as u64;
        let cr = (h_cri.clamp(0, 31)) as u64;
        let ac_u = (ac.clamp(0, 255)) as u64;
        let dc_u = (dc.clamp(0, 63)) as u64;
        let am = if has_amulet { 1u64 } else { 0u64 };
        ((eid as u64) & 63)
            | (a << 6)
            | (d << 18)
            | (ag << 30)
            | (cr << 36)
            | (ac_u << 41)
            | (dc_u << 49)
            | (pcode << 55)
            | (am << 59)
    }

    #[inline(always)]
    fn hash_u64(mut x: u64) -> usize {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51afd7ed558ccd);
        x ^= x >> 33;
        x = x.wrapping_mul(0xc4ceb9fe1a85ec53);
        x ^= x >> 33;
        (x as usize) & CACHE_MASK
    }

    #[inline]
    pub fn calc_damage_cached(
        &mut self,
        eid: usize,
        enemy: &Enemy,
        h_atk: i32,
        h_def: i32,
        h_agi: i32,
        h_cri: i32,
        atk_crit: i32,
        def_crit: i32,
        proof_type: u8,
        proof_lv: u8,
        has_amulet: bool,
        h_mdef: i32,
    ) -> i32 {
        if h_mdef == 0 && h_atk >= 0 && h_atk < 4096 && h_def >= 0 && h_def < 4096 {
            let key = Self::pack_key(eid, h_atk, h_def, h_agi, h_cri, atk_crit, def_crit, proof_type, proof_lv, has_amulet);
            let slot = Self::hash_u64(key);
            if self.cache_keys[slot] == key {
                return self.cache_vals[slot];
            }
            let val = self.calc_damage_raw(enemy, h_atk, h_def, h_agi, h_cri, atk_crit, def_crit, proof_type, proof_lv, has_amulet, 0);
            self.cache_keys[slot] = key;
            self.cache_vals[slot] = val;
            return val;
        }
        self.calc_damage_raw(enemy, h_atk, h_def, h_agi, h_cri, atk_crit, def_crit, proof_type, proof_lv, has_amulet, h_mdef)
    }

    pub fn calc_damage_raw(
        &mut self,
        enemy: &Enemy,
        h_atk: i32,
        h_def: i32,
        h_agi: i32,
        h_cri: i32,
        atk_crit: i32,
        def_crit: i32,
        proof_type: u8,
        proof_lv: u8,
        has_amulet: bool,
        h_mdef: i32,
    ) -> i32 {
        let h_atk = h_atk.max(0);
        let h_def = h_def.max(0);
        let h_mdef = h_mdef.max(0);
        let h_agi = h_agi.max(0);
        let h_cri = h_cri.max(0);
        let atk_crit = atk_crit.max(0);
        let def_crit = def_crit.max(0);

        let sp = enemy.sp_mask;
        if has_special(sp, 36) {
            return 0;
        }

        let m_hp = enemy.hp as usize;
        let mut m_atk = enemy.atk;
        let mut m_def = enemy.def;
        if has_special(sp, 3) && m_def < h_atk {
            m_def = h_atk - 1;
        }
        if has_special(sp, 31) && m_def < h_atk {
            m_def = h_atk;
        }
        if has_special(sp, 35) && h_atk > m_atk {
            m_atk = h_atk;
        }

        let is_magic = has_special(sp, 30);
        let is_solid = has_special(sp, 31);
        let is_boss1 = has_special(sp, 32);
        let is_boss2 = has_special(sp, 33);
        let is_boss3 = has_special(sp, 37);
        let is_first = has_special(sp, 29);

        if is_magic && has_amulet && !is_boss3 {
            m_def -= m_def.min(js_round(h_def as f64 / 3.0));
        }

        let mut k: usize = 1;
        if has_special(sp, 4) { k = 2; }
        if has_special(sp, 5) { k = 3; }
        if has_special(sp, 6) { k = if enemy.n > 0 { enemy.n as usize } else { 4 }; }

        let p = ((enemy.agi + 1) as f64 / 100.0).clamp(0.0, 1.0);
        let q = ((enemy.cri + 1) as f64 / 100.0).clamp(0.0, 1.0);
        let u = ((h_agi + 1) as f64 / 100.0).clamp(0.0, 1.0);
        let v = ((h_cri + 1) as f64 / 100.0).clamp(0.0, 1.0);

        let exp_dmg: f64;

        if proof_type == PROOF_NONE || (proof_type == PROOF_BRAVE && proof_lv == 1) {
            let hero_base = calc_base(h_atk, m_def, atk_crit);
            if hero_base <= 0 {
                return UNBREAKABLE;
            }
            let m = ((m_hp as f64) / (hero_base as f64)).ceil() as i32;
            let eff_h_def = if is_magic { 0 } else { h_def };
            let monster_base = calc_base(m_atk, eff_h_def, def_crit);
            let monster_dmg_per_turn = (k as f64) * (monster_base as f64) * (1.0 - u) * (1.0 + q);
            let expected_turns = (1.0 / ((1.0 - p) * (1.0 + v) * (1.0 + v)))
                * ((m as f64) * (1.0 + v) + v * (1.0 - (-v).powi(m)))
                - 1.0;
            exp_dmg = monster_dmg_per_turn * expected_turns;
        } else if proof_type == PROOF_SAGE {
            let hero_base = calc_base(h_atk, m_def, atk_crit);
            if hero_base <= 0 {
                return UNBREAKABLE;
            }
            let m = ((m_hp as f64) / (hero_base as f64)).ceil() as usize;
            let eff_h_def = if is_magic { 0 } else { h_def };
            let monster_base = calc_base(m_atk, eff_h_def, def_crit);
            if !is_magic && monster_base == 0 && h_atk > m_def {
                let p1 = 1.0 - 0.16 * (1.0 - u);
                let heal = if proof_lv == 1 {
                    0.61 * u * js_round(m_atk as f64 / 5.0) as f64
                } else if proof_lv == 2 {
                    0.81 * u * js_round(m_atk as f64 / 5.0) as f64
                } else {
                    u * js_round(m_atk as f64 / 5.0) as f64
                };
                let dmg_per_turn = -heal / p1;
                let f = &mut self.f1;
                f[0] = 0.0;
                let p1k = p1.powi(k as i32);
                let c1 = p1 / (1.0 - p1);
                let a = p * p1k;
                let inv_1_a = 1.0 / (1.0 - a);
                let base_b = p * (p1k * -c1 + c1);
                let om_p_om_v = (1.0 - p) * (1.0 - v);
                let om_p_v = (1.0 - p) * v;
                for mi in 1..=m {
                    let mut b = base_b;
                    if mi >= 2 {
                        b += om_p_om_v * (p1k * (f[mi - 1] - c1) + c1);
                    }
                    if mi >= 3 {
                        b += om_p_v * (p1k * (f[mi - 2] - c1) + c1);
                    }
                    f[mi] = b * inv_1_a;
                }
                exp_dmg = dmg_per_turn * f[m];
            } else {
                let base_dpt = (monster_base as f64) * (1.0 - u) * (1.0 + q);
                let ev_heal;
                let mut en_heal = 0.0;
                if proof_lv == 1 {
                    ev_heal = 0.61 * u * js_round(m_atk as f64 / 5.0) as f64;
                } else if proof_lv == 2 {
                    ev_heal = 0.81 * u * js_round(m_atk as f64 / 5.0) as f64;
                    if monster_base > 0 && !is_magic {
                        en_heal = (1.0 - u) * 0.11 * (50.0 * (1.0 + q) + 14.5);
                    }
                } else {
                    ev_heal = u * js_round(m_atk as f64 / 5.0) as f64;
                    if monster_base > 0 && !is_magic {
                        en_heal = (1.0 - u) * 0.31 * (50.0 * (1.0 + q) + 14.5);
                    } else if is_magic {
                        en_heal = (1.0 - u) * 0.21 * (100.0 * (1.0 + q) + (m_atk as f64) + 9.5);
                    }
                }
                let dmg_per_turn = (base_dpt - ev_heal - en_heal) * (k as f64);
                let expected_turns = (1.0 / ((1.0 - p) * (1.0 + v) * (1.0 + v)))
                    * ((m as f64) * (1.0 + v) + v * (1.0 - (-v).powi(m as i32)))
                    - 1.0;
                exp_dmg = dmg_per_turn * expected_turns;
            }
        } else if proof_type == PROOF_BRAVE {
            let hero_base = calc_base(h_atk, m_def, atk_crit);
            if hero_base <= 0 {
                return UNBREAKABLE;
            }
            let eff_h_def = if is_magic { 0 } else { h_def };
            let monster_base = calc_base(m_atk, eff_h_def, def_crit);
            let monster_dmg_per_turn = (k as f64) * (monster_base as f64) * (1.0 - u) * (1.0 + q);
            if monster_base == 0 {
                exp_dmg = 0.0;
            } else {
                let f = &mut self.f1;
                let g = &mut self.g1;
                f[0] = 0.0;
                g[0] = 0.0;
                if proof_lv == 3 && h_def < m_atk && !is_solid {
                    let extra = js_round(h_def as f64 / 4.0) as usize;
                    let m1 = hero_base as usize;
                    let m2 = m1 + extra;
                    let m3 = m1 * 2;
                    let m4 = m2 * 2;
                    let q1 = (1.0 - p) * (1.0 - v) * 0.84;
                    let q2 = (1.0 - p) * (1.0 - v) * 0.16;
                    let q3 = (1.0 - p) * v * 0.84;
                    let q4 = (1.0 - p) * v * 0.16;
                    let inv_1mp = 1.0 / (1.0 - p);
                    let inv_1pp = 1.0 / (1.0 + p);
                    for h in 1..=m_hp {
                        let h1 = if h > m1 { h - m1 } else { 0 };
                        let h2 = if h > m2 { h - m2 } else { 0 };
                        let h3 = if h > m3 { h - m3 } else { 0 };
                        let h4 = if h > m4 { h - m4 } else { 0 };
                        f[h] = (1.0 + q1 * f[h1] + q2 * f[h2] + q3 * f[h3] + q4 * f[h4]) * inv_1mp;
                        g[h] = (1.0 - q1 * g[h1] - q2 * g[h2] - q3 * g[h3] - q4 * g[h4]) * inv_1pp;
                    }
                } else {
                    let m1 = hero_base as usize;
                    let m2 = m1 * 2;
                    let q1 = (1.0 - p) * (1.0 - v);
                    let q2 = (1.0 - p) * v;
                    let inv_1mp = 1.0 / (1.0 - p);
                    let inv_1pp = 1.0 / (1.0 + p);
                    for h in 1..=m_hp {
                        let h1 = if h > m1 { h - m1 } else { 0 };
                        let h2 = if h > m2 { h - m2 } else { 0 };
                        f[h] = (1.0 + q1 * f[h1] + q2 * f[h2]) * inv_1mp;
                        g[h] = (1.0 - q1 * g[h1] - q2 * g[h2]) * inv_1pp;
                    }
                }
                let expected_turns = (f[m_hp] + g[m_hp]) * 0.5 - 1.0;
                exp_dmg = monster_dmg_per_turn * expected_turns;
            }
        } else {
            // PROOF_TYRANT
            let lvl = proof_lv;
            let mut qq = [0.0f64; 5];
            let mut mm = [0usize; 5];
            if lvl == 3 && !is_boss2 {
                let ddp = 0.11;
                let reduction = js_round(m_def as f64 / 1.3);
                let b0 = calc_base(h_atk, m_def, atk_crit) as usize;
                let b1 = calc_base(h_atk, m_def - reduction, atk_crit) as usize;
                qq[0] = p; mm[0] = 0;
                qq[1] = (1.0 - p) * (1.0 - v) * (1.0 - ddp); mm[1] = b0;
                qq[2] = (1.0 - p) * (1.0 - v) * ddp; mm[2] = b1;
                qq[3] = (1.0 - p) * v * (1.0 - ddp); mm[3] = b0 * 2;
                qq[4] = (1.0 - p) * v * ddp; mm[4] = b1 * 2;
            } else {
                let b0 = calc_base(h_atk, m_def, atk_crit) as usize;
                qq[0] = p; mm[0] = 0;
                qq[1] = (1.0 - p) * (1.0 - v); mm[1] = b0;
                qq[2] = (1.0 - p) * v; mm[2] = b0 * 2;
            }
            let orig = calc_base(m_atk, h_def, def_crit);
            let (counter_prob, over_body_prob, counter, counter_big, nn_counter) = if lvl == 1 {
                let c = js_round(orig as f64 / 2.0) as usize;
                (0.06, 0.0, c, c, orig)
            } else if lvl == 2 {
                let c = orig as usize;
                (0.11, 0.11, c, c, js_round(orig as f64 / 2.0))
            } else if is_boss1 {
                (0.16, 0.16, 0usize, 0usize, 0)
            } else {
                (
                    0.16,
                    0.16,
                    js_round(m_atk as f64 / 3.0) as usize,
                    js_round(m_atk as f64 / 2.0) as usize,
                    js_round(orig as f64 / 3.0),
                )
            };
            if mm.iter().all(|&x| x == 0) && (counter == 0 || is_magic) {
                return UNBREAKABLE;
            }
            if !is_magic {
                let pp0 = u;
                let pp1 = (1.0 - u) * counter_prob;
                let om_pp1 = 1.0 - pp1;
                let pp2 = (1.0 - u) * (1.0 - q) * (1.0 - counter_prob) * (1.0 - over_body_prob);
                let pp3 = (1.0 - u) * (1.0 - q) * (1.0 - counter_prob) * over_body_prob;
                let pp4 = (1.0 - u) * q * (1.0 - counter_prob) * (1.0 - over_body_prob);
                let pp5 = (1.0 - u) * q * (1.0 - counter_prob) * over_body_prob;
                let nn3 = calc_base(m_atk, h_def * 2, def_crit);
                let e_no = (pp0 * 0.0
                    + pp2 * (orig as f64)
                    + pp3 * (nn3 as f64)
                    + pp4 * ((orig * 2) as f64)
                    + pp5 * ((nn3 * 2) as f64))
                    / om_pp1;
                let e_co = nn_counter as f64;

                if e_no == 0.0 && e_co == 0.0 {
                    exp_dmg = 0.0;
                } else {
                    let f = &mut self.f2;
                    let g = &mut self.g2;
                    for i in 0..=(k + 1) {
                        f[i][0] = 0.0;
                        g[i][0] = 0.0;
                    }
                    // Pre-split zero vs nonzero mm transitions
                    let mut q_zero = 0.0;
                    let mut nz_cnt = 0usize;
                    let mut nz_q = [0.0f64; 5];
                    let mut nz_m = [0usize; 5];
                    for j in 0..5 {
                        if mm[j] == 0 {
                            q_zero += qq[j];
                        } else if qq[j] > 0.0 {
                            nz_q[nz_cnt] = qq[j];
                            nz_m[nz_cnt] = mm[j];
                            nz_cnt += 1;
                        }
                    }

                    for h in 1..=m_hp {
                        let mut a_cur = q_zero;
                        let mut b_cur = 0.0;
                        let mut c_cur = q_zero;
                        let mut d_cur = 0.0;
                        for j in 0..nz_cnt {
                            let nh = if h > nz_m[j] { h - nz_m[j] } else { 0 };
                            b_cur += nz_q[j] * f[1][nh];
                            d_cur += nz_q[j] * g[1][nh];
                        }
                        if h > counter_big {
                            let hc = h - counter;
                            if counter == 0 {
                                for _ in 1..=k {
                                    let a_next = pp1 * a_cur + om_pp1 * a_cur;
                                    let b_next = b_cur + pp1 * a_cur;
                                    let c_next = pp1 * c_cur + om_pp1 * c_cur;
                                    let d_next = d_cur + om_pp1 * c_cur;
                                    a_cur = a_next; b_cur = b_next; c_cur = c_next; d_cur = d_next;
                                }
                            } else {
                                for i in 1..=k {
                                    let b_next = b_cur + pp1 * a_cur * (f[i + 1][hc] + 1.0);
                                    let a_next = om_pp1 * a_cur;
                                    let d_next = d_cur + pp1 * c_cur * g[i + 1][hc] + om_pp1 * c_cur;
                                    let c_next = om_pp1 * c_cur;
                                    a_cur = a_next; b_cur = b_next; c_cur = c_next; d_cur = d_next;
                                }
                            }
                            let f0 = b_cur / (1.0 - a_cur);
                            let g0 = d_cur / (1.0 - c_cur);
                            f[0][h] = f0; f[k + 1][h] = f0;
                            g[0][h] = g0; g[k + 1][h] = g0;
                            for i in (1..=k).rev() {
                                f[i][h] = pp1 * (f[i + 1][hc] + 1.0) + om_pp1 * f[i + 1][h];
                                g[i][h] = pp1 * g[i + 1][hc] + om_pp1 * (g[i + 1][h] + 1.0);
                            }
                        } else {
                            for _ in 1..=k {
                                let d_next = d_cur + om_pp1 * c_cur;
                                a_cur *= om_pp1;
                                c_cur *= om_pp1;
                                d_cur = d_next;
                            }
                            let f0 = b_cur / (1.0 - a_cur);
                            let g0 = d_cur / (1.0 - c_cur);
                            f[0][h] = f0; f[k + 1][h] = f0;
                            g[0][h] = g0; g[k + 1][h] = g0;
                            for i in (1..=k).rev() {
                                f[i][h] = om_pp1 * f[i + 1][h];
                                g[i][h] = om_pp1 * (g[i + 1][h] + 1.0);
                            }
                        }
                    }
                    exp_dmg = if is_first {
                        e_no * g[1][m_hp] + e_co * f[1][m_hp]
                    } else {
                        e_no * g[0][m_hp] + e_co * f[0][m_hp]
                    };
                }
            } else {
                let monster_base = calc_base(m_atk, 0, def_crit);
                let monster_dmg_per_turn = (monster_base as f64) * (1.0 - u) * (1.0 + q) * (k as f64);
                let f = &mut self.f1;
                f[0] = 0.0;
                let mut q_zero = 0.0;
                let mut nz_cnt = 0usize;
                let mut nz_q = [0.0f64; 5];
                let mut nz_m = [0usize; 5];
                for j in 0..5 {
                    if mm[j] == 0 { q_zero += qq[j]; }
                    else if qq[j] > 0.0 { nz_q[nz_cnt] = qq[j]; nz_m[nz_cnt] = mm[j]; nz_cnt += 1; }
                }
                let inv_1ma = 1.0 / (1.0 - q_zero);
                for h in 1..=m_hp {
                    let mut b = 1.0;
                    for j in 0..nz_cnt {
                        let nh = if h > nz_m[j] { h - nz_m[j] } else { 0 };
                        b += nz_q[j] * f[nh];
                    }
                    f[h] = b * inv_1ma;
                }
                exp_dmg = monster_dmg_per_turn * (f[m_hp] - 1.0);
            }
        }

        let mut damage = exp_dmg - (h_mdef as f64);
        if has_special(sp, 22) {
            damage += enemy.damage as f64;
        }
        js_round(damage)
    }
}
