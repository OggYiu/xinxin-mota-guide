// Pure-Rust Neural Priority Policy (NodeMLP + EconMLP trained via 24-Core OpenAI-ES)
// + Monte Carlo Nested Rollout Policy Adaptation (NRPA, Rosin 2011) on the 57-Floor Region-Event Graph!
// Supports live JSONL streaming telemetry (--jsonl) & JSON weight checkpointing (--save-weights / --load-weights)
// for the Next.js Neural Training Studio (nn-trainer/)!

#![allow(dead_code)]

use std::fs;
use std::io::{self, Write};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use crate::combat::{CombatEngine, PROOF_BRAVE, PROOF_SAGE};
use crate::data::WorldData;
use crate::graph::WorldGraph;
use crate::graph_opt::{solve_graph_with_policy, GraphAct, GraphGenome};
use crate::materialize::materialize_graph_plan;
use crate::path::SearchScratch;
use crate::solver::XorShift64;
use crate::state::GameState;

pub const NODE_IN: usize = 16;
pub const NODE_HID: usize = 24;
pub const ECON_IN: usize = 10;
pub const ECON_HID: usize = 16;
pub const ECON_OUT: usize = 4;

// Total trainable neural weights: 16*24 + 24 + 24 + 1 + 10*16 + 16 + 16*4 + 4 = 677 f32 weights!
pub const NODE_W_LEN: usize = NODE_IN * NODE_HID + NODE_HID + NODE_HID + 1;
pub const ECON_W_LEN: usize = ECON_IN * ECON_HID + ECON_HID + ECON_HID * ECON_OUT + ECON_OUT;
pub const NN_PARAM_COUNT: usize = NODE_W_LEN + ECON_W_LEN;

pub const NODE_FEATURE_NAMES: [&str; NODE_IN] = [
    "log_live_dmg",
    "hp_risk_ratio",
    "combat_roi",
    "dom_subtree_loot",
    "dom_net_door_roi",
    "on_main_spine",
    "on_shop_spine",
    "is_door",
    "is_enemy",
    "is_poison_or_weak",
    "milestone_value",
    "milestone_rem_dmg",
    "phase_progress",
    "hero_hp_norm",
    "atk_def_ratio",
    "has_redkey_surplus",
];

/// Compact 2-head Neural Policy Network (stack-allocated inference, zero heap allocation!).
#[derive(Clone)]
pub struct NeuralPolicy {
    pub w: Vec<f32>, // length NN_PARAM_COUNT
}

impl NeuralPolicy {
    pub fn zeros() -> Self {
        NeuralPolicy { w: vec![0.0; NN_PARAM_COUNT] }
    }

    pub fn from_perturbed(base: &Self, rng: &mut XorShift64, sigma: f32, sign: f32, noise_out: &mut [f32]) -> Self {
        let mut w = base.w.clone();
        for i in 0..NN_PARAM_COUNT {
            let eps = sample_normal(rng);
            noise_out[i] = eps;
            w[i] += sign * sigma * eps;
        }
        NeuralPolicy { w }
    }

    pub fn l2_norm(&self) -> f32 {
        self.w.iter().map(|v| v * v).sum::<f32>().sqrt()
    }

    /// Compute L2 magnitude of first-layer weights per input feature (for live Neural Studio visualization!).
    pub fn input_feature_importance(&self) -> [f32; NODE_IN] {
        let mut imp = [0.0f32; NODE_IN];
        for i in 0..NODE_IN {
            let mut s = 0.0f32;
            for j in 0..NODE_HID {
                let v = self.w[j * NODE_IN + i];
                s += v * v;
            }
            imp[i] = s.sqrt();
        }
        imp
    }

    pub fn save_json(&self, path: &str, emblem: u8, best_hp: i64) -> io::Result<()> {
        let imp = self.input_feature_importance();
        let mut s = String::with_capacity(12000);
        s.push_str(&format!(
            "{{\"emblem\":\"{}\",\"bestHp\":{},\"paramCount\":{},\"l2Norm\":{:.4},\"featureImportance\":[",
            if emblem == PROOF_SAGE { "sage" } else if emblem == PROOF_BRAVE { "brave" } else { "tyrant" },
            best_hp,
            NN_PARAM_COUNT,
            self.l2_norm()
        ));
        for (i, v) in imp.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&format!("{:.4}", v));
        }
        s.push_str("],\"weights\":[");
        for (i, v) in self.w.iter().enumerate() {
            if i > 0 { s.push(','); }
            s.push_str(&format!("{:.5}", v));
        }
        s.push_str("]}\n");
        if let Some(p) = std::path::Path::new(path).parent() {
            if !p.as_os_str().is_empty() { let _ = fs::create_dir_all(p); }
        }
        fs::write(path, s)
    }

    pub fn load_json(path: &str) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Failed reading weights {}: {}", path, e))?;
        let idx = raw.find("\"weights\"").ok_or_else(|| "Missing weights array".to_string())?;
        let br_start = raw[idx..].find('[').ok_or_else(|| "Missing [".to_string())? + idx + 1;
        let br_end = raw[br_start..].find(']').ok_or_else(|| "Missing ]".to_string())? + br_start;
        let mut w = Vec::with_capacity(NN_PARAM_COUNT);
        for tok in raw[br_start..br_end].split(',') {
            let t = tok.trim();
            if t.is_empty() { continue; }
            let val: f32 = t.parse().map_err(|e| format!("Bad float '{}': {}", t, e))?;
            w.push(val);
        }
        if w.len() != NN_PARAM_COUNT {
            return Err(format!("Expected {} weights, got {}", NN_PARAM_COUNT, w.len()));
        }
        Ok(NeuralPolicy { w })
    }

    /// Evaluate NodeMLP: [16 frontier+milestone features] -> hidden[24] (tanh) -> priority delta in [-28000, +28000]!
    #[inline]
    pub fn eval_node(&self, x: &[f32; NODE_IN]) -> i64 {
        let w = &self.w;
        let mut h = [0.0f32; NODE_HID];
        let b1_off = NODE_IN * NODE_HID;
        let w2_off = b1_off + NODE_HID;
        let b2_off = w2_off + NODE_HID;
        for j in 0..NODE_HID {
            let mut acc = w[b1_off + j];
            let row = j * NODE_IN;
            for i in 0..NODE_IN {
                acc += w[row + i] * x[i];
            }
            h[j] = acc.tanh();
        }
        let mut out = w[b2_off];
        for j in 0..NODE_HID {
            out += w[w2_off + j] * h[j];
        }
        (out.tanh() * 28_000.0) as i64
    }

    /// Evaluate EconMLP: [10 global state features] -> [atk_shift, shield_rush, sword_rush, roi_shift] in [-1, 1]!
    #[inline]
    pub fn eval_econ(&self, x: &[f32; ECON_IN]) -> [f32; ECON_OUT] {
        let w = &self.w[NODE_W_LEN..];
        let mut h = [0.0f32; ECON_HID];
        let b1_off = ECON_IN * ECON_HID;
        let w2_off = b1_off + ECON_HID;
        let b2_off = w2_off + ECON_HID * ECON_OUT;
        for j in 0..ECON_HID {
            let mut acc = w[b1_off + j];
            let row = j * ECON_IN;
            for i in 0..ECON_IN {
                acc += w[row + i] * x[i];
            }
            h[j] = acc.tanh();
        }
        let mut out = [0.0f32; ECON_OUT];
        for k in 0..ECON_OUT {
            let mut acc = w[b2_off + k];
            let row = w2_off + k * ECON_HID;
            for j in 0..ECON_HID {
                acc += w[row + j] * h[j];
            }
            out[k] = acc.tanh();
        }
        out
    }
}

/// Fast approximate standard normal via Irwin-Hall (std=1.0).
#[inline(always)]
pub fn sample_normal(rng: &mut XorShift64) -> f32 {
    let mut sum = 0.0f32;
    for _ in 0..6 {
        let u = ((rng.next() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
        sum += u as f32;
    }
    (sum - 3.0) * 1.41421356
}

#[inline(always)]
pub fn rand_f32(rng: &mut XorShift64) -> f32 {
    (((rng.next() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))) as f32
}

// =========================================================================
// MONTE CARLO POLICY TABLE + NRPA (Nested Rollout Policy Adaptation)
// =========================================================================

pub const MC_STRIDE: usize = 1536;
pub const MC_BUCKETS: usize = 6;
pub const MC_TABLE_LEN: usize = MC_BUCKETS * MC_STRIDE;

#[inline(always)]
pub fn mc_action_code(phase: u8, nid: u16, is_knife: bool) -> u16 {
    let pb = (phase as usize).min(MC_BUCKETS - 1);
    let local = (nid as usize).min(1407) + if is_knife { 64 } else { 0 };
    (pb * MC_STRIDE + (local % MC_STRIDE)) as u16
}

#[derive(Clone, Copy)]
pub struct McChoice {
    pub chosen_code: u16,
    pub n_cands: u8,
    pub cand_codes: [u16; 8],
    pub probs: [f32; 8],
}

#[derive(Clone)]
pub struct McPolicy {
    pub w: Vec<f32>,
}

impl McPolicy {
    pub fn zeros() -> Self {
        McPolicy { w: vec![0.0; MC_TABLE_LEN] }
    }

    pub fn adapt(&mut self, trace: &[McChoice], alpha: f32) {
        for ch in trace {
            let k = ch.n_cands as usize;
            self.w[ch.chosen_code as usize] = (self.w[ch.chosen_code as usize] + alpha).clamp(-6.0, 6.0);
            for i in 0..k {
                let c = ch.cand_codes[i] as usize;
                self.w[c] = (self.w[c] - alpha * ch.probs[i]).clamp(-6.0, 6.0);
            }
        }
    }
}

pub struct PolicyContext<'a> {
    pub nn: Option<&'a NeuralPolicy>,
    pub mc: Option<&'a McPolicy>,
    pub mc_temp: f32,
    pub mc_scale: f32,
    pub rng: &'a mut XorShift64,
    pub record_trace: bool,
    pub trace: Vec<McChoice>,
}

impl<'a> PolicyContext<'a> {
    pub fn new(
        nn: Option<&'a NeuralPolicy>,
        mc: Option<&'a McPolicy>,
        mc_temp: f32,
        rng: &'a mut XorShift64,
        record_trace: bool,
    ) -> Self {
        PolicyContext {
            nn,
            mc,
            mc_temp,
            mc_scale: 2500.0,
            rng,
            record_trace,
            trace: if record_trace { Vec::with_capacity(400) } else { Vec::new() },
        }
    }

    /// Sample one action from competitive top-K legal frontier candidates using Softmax((score-max)/scale + mc_w)/temp!
    /// Filters strictly out-of-band actions (>14,000 below top score) so Monte Carlo focuses on genuine strategic forks!
    pub fn sample_frontier(&mut self, phase: u8, cands: &[(u16, bool, i64)], n: usize) -> (u16, bool) {
        if n == 1 {
            return (cands[0].0, cands[0].1);
        }
        let mut bi = 0;
        let mut max_sc = cands[0].2;
        for i in 1..n {
            if cands[i].2 > max_sc { max_sc = cands[i].2; bi = i; }
        }
        let mc = match self.mc {
            Some(m) => m,
            None => return (cands[bi].0, cands[bi].1),
        };

        // Keep only competitive candidates within 14,000 score of best (prevents suicidal early-game random picks!)
        let mut filt_idx = [0usize; 8];
        let mut nf = 0usize;
        for i in 0..n {
            if max_sc - cands[i].2 <= 14_000 {
                filt_idx[nf] = i;
                nf += 1;
            }
        }
        if nf <= 1 {
            return (cands[bi].0, cands[bi].1);
        }

        let inv_t = 1.0 / self.mc_temp.max(0.05);
        let inv_sc = 1.0 / self.mc_scale;
        let mut logits = [0.0f32; 8];
        let mut codes = [0u16; 8];
        let mut max_z = f32::NEG_INFINITY;
        for k in 0..nf {
            let idx = filt_idx[k];
            let code = mc_action_code(phase, cands[idx].0, cands[idx].1);
            codes[k] = code;
            let z = (((cands[idx].2 - max_sc) as f32) * inv_sc + mc.w[code as usize]) * inv_t;
            logits[k] = z;
            if z > max_z { max_z = z; }
        }

        let mut probs = [0.0f32; 8];
        let mut sum = 0.0f32;
        for k in 0..nf {
            let p = (logits[k] - max_z).exp();
            probs[k] = p;
            sum += p;
        }
        let inv_sum = 1.0 / sum.max(1e-12);
        for k in 0..nf {
            probs[k] *= inv_sum;
        }

        let r = rand_f32(self.rng);
        let mut cdf = 0.0f32;
        let mut pick_k = nf - 1;
        for k in 0..nf {
            cdf += probs[k];
            if r <= cdf {
                pick_k = k;
                break;
            }
        }

        if self.record_trace {
            self.trace.push(McChoice {
                chosen_code: codes[pick_k],
                n_cands: nf as u8,
                cand_codes: codes,
                probs,
            });
        }
        let chosen = filt_idx[pick_k];
        (cands[chosen].0, cands[chosen].1)
    }
}

pub struct NeuralMcConfig {
    pub emblem: u8,
    pub es_gens: usize,
    pub nrpa_iters: usize,
    pub threads: usize,
    pub sigma: f32,
    pub lr: f32,
    pub jsonl: bool,
    pub load_weights: Option<String>,
    pub save_weights: Option<String>,
    pub out_path: Option<String>,
}

fn emit_jsonl(s: &str) {
    println!("{}", s);
    let _ = io::stdout().flush();
}

fn nrpa_search(
    level: u8,
    iters: usize,
    alpha: f32,
    mc_temp: f32,
    wd: &WorldData,
    wg: &WorldGraph,
    ce: &mut CombatEngine,
    genome: &GraphGenome,
    nn: &NeuralPolicy,
    policy: &McPolicy,
    rng: &mut XorShift64,
    global_best_hp: &AtomicI64,
    global_done: &AtomicUsize,
    global_wins: &AtomicUsize,
    top_plans: &Mutex<Vec<(i64, Vec<GraphAct>)>>,
    t0: Instant,
    label: &str,
    jsonl: bool,
) -> (i64, Vec<McChoice>, Vec<GraphAct>) {
    if level == 0 {
        let mut ctx = PolicyContext::new(Some(nn), Some(policy), mc_temp, rng, true);
        let res = solve_graph_with_policy(wd, wg, ce, genome, true, Some(&mut ctx));
        let done_now = global_done.fetch_add(1, Ordering::Relaxed) + 1;
        return match res {
            Ok(st) => {
                if st.won {
                    let wins_now = global_wins.fetch_add(1, Ordering::Relaxed) + 1;
                    let prev = global_best_hp.fetch_max(st.hp, Ordering::SeqCst);
                    if st.hp > prev {
                        if jsonl {
                            emit_jsonl(&format!(
                                "{{\"type\":\"nrpa_best\",\"elapsed\":{:.3},\"rollouts\":{},\"wins\":{},\"bestHp\":{},\"lv\":{},\"atk\":{},\"def\":{},\"agi\":{},\"vampDmg\":{}}}",
                                t0.elapsed().as_secs_f64(), done_now, wins_now, st.hp, st.lv, st.atk, st.def, st.agi, st.vamp_dmg
                            ));
                        } else {
                            println!(
                                "  [{:5.2}s | mc={:6}] NEW BEST {} (NRPA) HP = {:>10} | LV={} A={}({}) D={}({}) AGI={} vd={}",
                                t0.elapsed().as_secs_f64(), done_now, label, st.hp, st.lv, st.atk, st.ac, st.def, st.dc, st.agi, st.vamp_dmg
                            );
                        }
                    }
                    let mut tp = top_plans.lock().unwrap();
                    if tp.len() < 10 || st.hp > tp.last().unwrap().0 {
                        if !tp.iter().any(|x| x.0 == st.hp) {
                            tp.push((st.hp, st.actions.clone()));
                            tp.sort_by(|a, b| b.0.cmp(&a.0));
                            tp.truncate(10);
                        }
                    }
                }
                (st.hp, ctx.trace, st.actions)
            }
            Err(_) => (i64::MIN / 2, Vec::new(), Vec::new()),
        };
    }

    let mut local_pol = policy.clone();
    let mut best_score = i64::MIN / 2;
    let mut best_trace: Vec<McChoice> = Vec::new();
    let mut best_acts: Vec<GraphAct> = Vec::new();

    for _ in 0..iters {
        let (sc, tr, acts) = nrpa_search(
            level - 1, iters, alpha, mc_temp, wd, wg, ce, genome, nn, &local_pol, rng,
            global_best_hp, global_done, global_wins, top_plans, t0, label, jsonl,
        );
        if sc >= best_score && !tr.is_empty() {
            best_score = sc;
            best_trace = tr;
            best_acts = acts;
        }
        if !best_trace.is_empty() && best_score > i64::MIN / 4 {
            local_pol.adapt(&best_trace, alpha);
        }
    }
    (best_score, best_trace, best_acts)
}

pub fn run_neural_mc_optimize(wd: Arc<WorldData>, cfg: NeuralMcConfig) {
    let wg = Arc::new(WorldGraph::compile(&wd));
    let emblem = cfg.emblem;
    let label = if emblem == PROOF_SAGE { "SAGE" } else if emblem == PROOF_BRAVE { "BRAVE" } else { "TYRANT" };
    let ename = if emblem == PROOF_SAGE { "Sage (贤者之证)" } else if emblem == PROOF_BRAVE { "Brave (勇者之证)" } else { "Tyrant (霸者之证)" };
    let base_genome = Arc::new(if emblem == PROOF_SAGE {
        GraphGenome::default_sage()
    } else if emblem == PROOF_BRAVE {
        GraphGenome::default_brave()
    } else {
        GraphGenome::default_tyrant()
    });

    let init_nn = match &cfg.load_weights {
        Some(p) => NeuralPolicy::load_json(p).unwrap_or_else(|_| NeuralPolicy::zeros()),
        None => NeuralPolicy::zeros(),
    };

    let t0 = Instant::now();
    let mut ce0 = CombatEngine::new();
    let mut rng0 = XorShift64(0xCAFEBABE_12345678);
    let base_hp = {
        let mut ctx = PolicyContext::new(Some(&init_nn), None, 1.0, &mut rng0, false);
        solve_graph_with_policy(&wd, &wg, &mut ce0, &base_genome, false, Some(&mut ctx))
            .map(|s| if s.won { s.hp } else { s.hp.max(-500_000) })
            .unwrap_or(-500_000)
    };

    if cfg.jsonl {
        let feats: Vec<String> = NODE_FEATURE_NAMES.iter().map(|n| format!("\"{}\"", n)).collect();
        emit_jsonl(&format!(
            "{{\"type\":\"init\",\"emblem\":\"{}\",\"params\":{},\"regions\":{},\"nodes\":{},\"milestones\":{},\"threads\":{},\"esGens\":{},\"nrpaIters\":{},\"baseHp\":{},\"features\":[{}]}}",
            if emblem == PROOF_SAGE { "sage" } else if emblem == PROOF_BRAVE { "brave" } else { "tyrant" },
            NN_PARAM_COUNT, wg.active_regions, wg.active_nodes, wg.milestones.len(),
            cfg.threads, cfg.es_gens, cfg.nrpa_iters, base_hp, feats.join(",")
        ));
    } else {
        println!(
            "=== Neural Policy (OpenAI-ES, {} weights) + 24-Core Monte Carlo NRPA: {} ===",
            NN_PARAM_COUNT, ename
        );
        println!(
            "  Graph: {} regions, {} nodes, {} Item Milestones | threads={} | baseHp={}",
            wg.active_regions, wg.active_nodes, wg.milestones.len(), cfg.threads, base_hp
        );
    }

    let top_plans: Arc<Mutex<Vec<(i64, Vec<GraphAct>)>>> = Arc::new(Mutex::new(Vec::new()));
    let mut champ_es_hp = base_hp;
    let mut champ_es_nn = init_nn.clone();
    let mut top_es_nns: Vec<(i64, NeuralPolicy)> = vec![(base_hp, init_nn.clone())];
    let mut cur_nn = init_nn;
    let mut m_adam = vec![0.0f32; NN_PARAM_COUNT];
    let mut v_adam = vec![0.0f32; NN_PARAM_COUNT];
    let pairs_per_thread = 4usize;
    let pop_size = cfg.threads * pairs_per_thread * 2;
    let mut total_es_wins = 0usize;

    // =========================================================================
    // STAGE 1: 24-CORE ANTITHETIC OpenAI-ES TRAINING OF NeuralPolicy
    // =========================================================================
    let t_es = Instant::now();
    if cfg.es_gens > 0 && !cfg.jsonl {
        println!(
            "\n--- Stage 1: OpenAI-ES Neural Training ({} gens x {} rollouts = {} full 57-floor games) ---",
            cfg.es_gens, pop_size, cfg.es_gens * pop_size
        );
    }

    for gen in 0..cfg.es_gens {
        let sigma = cfg.sigma * (1.0 - 0.55 * (gen as f32 / cfg.es_gens.max(1) as f32));
        let cur_arc = Arc::new(cur_nn.clone());
        let mut handles = Vec::with_capacity(cfg.threads);

        for tid in 0..cfg.threads {
            let wd = Arc::clone(&wd);
            let wg = Arc::clone(&wg);
            let g_arc = Arc::clone(&base_genome);
            let cur_arc = Arc::clone(&cur_arc);
            let seed = 0x517CC1B727220A95u64
                ^ ((gen as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15))
                ^ ((tid as u64 + 1).wrapping_mul(0xBF58476D1CE4E5B9));

            handles.push(thread::spawn(move || {
                let mut ce = CombatEngine::new();
                let mut rng = XorShift64(seed);
                let mut dummy_rng = XorShift64(seed ^ 0x12345);
                let mut results: Vec<(f64, f64, Vec<f32>, i64, Option<NeuralPolicy>)> = Vec::with_capacity(pairs_per_thread);
                let mut wins = 0usize;
                let mut win_hp_sum: i64 = 0;
                let mut best_local_hp = i64::MIN / 2;

                for _ in 0..pairs_per_thread {
                    let mut eps = vec![0.0f32; NN_PARAM_COUNT];
                    let nn_pos = NeuralPolicy::from_perturbed(&cur_arc, &mut rng, sigma, 1.0, &mut eps);
                    let mut w_neg = cur_arc.w.clone();
                    for k in 0..NN_PARAM_COUNT { w_neg[k] -= sigma * eps[k]; }
                    let nn_neg = NeuralPolicy { w: w_neg };

                    let mut ctx_p = PolicyContext::new(Some(&nn_pos), None, 1.0, &mut dummy_rng, false);
                    let f_pos = match solve_graph_with_policy(&wd, &wg, &mut ce, &g_arc, false, Some(&mut ctx_p)) {
                        Ok(s) => { if s.won { wins += 1; win_hp_sum += s.hp; } s.hp }
                        Err(_) => -1_000_000,
                    };

                    let mut ctx_n = PolicyContext::new(Some(&nn_neg), None, 1.0, &mut dummy_rng, false);
                    let f_neg = match solve_graph_with_policy(&wd, &wg, &mut ce, &g_arc, false, Some(&mut ctx_n)) {
                        Ok(s) => { if s.won { wins += 1; win_hp_sum += s.hp; } s.hp }
                        Err(_) => -1_000_000,
                    };

                    let mut best_cand = None;
                    let top_pair = f_pos.max(f_neg);
                    if top_pair > best_local_hp {
                        best_local_hp = top_pair;
                        best_cand = Some(if f_pos >= f_neg { nn_pos } else { nn_neg });
                    }
                    results.push((f_pos as f64, f_neg as f64, eps, top_pair, best_cand));
                }
                (results, wins, win_hp_sum)
            }));
        }

        let mut all_pairs: Vec<(f64, f64, Vec<f32>)> = Vec::with_capacity(cfg.threads * pairs_per_thread);
        let mut gen_wins = 0usize;
        let mut gen_win_hp_sum: i64 = 0;
        let mut gen_best_hp = i64::MIN / 2;

        for h in handles {
            let (res, w, whp) = h.join().unwrap();
            gen_wins += w;
            total_es_wins += w;
            gen_win_hp_sum += whp;
            for (fp, fn_, eps, top_p, cand_nn) in res {
                if top_p > gen_best_hp { gen_best_hp = top_p; }
                if let Some(cnn) = cand_nn {
                    if top_p > 0 && (top_es_nns.len() < 6 || top_p > top_es_nns.last().unwrap().0) {
                        if !top_es_nns.iter().any(|x| x.0 == top_p) {
                            top_es_nns.push((top_p, cnn.clone()));
                            top_es_nns.sort_by(|a, b| b.0.cmp(&a.0));
                            top_es_nns.truncate(6);
                        }
                    }
                    if top_p > champ_es_hp {
                        champ_es_hp = top_p;
                        champ_es_nn = cnn;
                        if !cfg.jsonl {
                            println!(
                                "  [{:5.2}s | ES gen {:3}/{:3}] NEW BEST {} (Neural MLP) HP = {:>10}",
                                t0.elapsed().as_secs_f64(), gen + 1, cfg.es_gens, label, champ_es_hp
                            );
                        }
                    }
                }
                all_pairs.push((fp, fn_, eps));
            }
        }

        // Centered rank-normalized ES gradient + Adam update
        let m_pairs = all_pairs.len();
        let mut ranked: Vec<(f64, usize)> = Vec::with_capacity(m_pairs * 2);
        for (idx, (fp, fn_, _)) in all_pairs.iter().enumerate() {
            ranked.push((*fp, idx * 2));
            ranked.push((*fn_, idx * 2 + 1));
        }
        ranked.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut util = vec![0.0f32; m_pairs * 2];
        let denom = (m_pairs * 2 - 1).max(1) as f32;
        for (rank, &(_, slot)) in ranked.iter().enumerate() {
            util[slot] = (rank as f32) / denom - 0.5;
        }

        let mut grad = vec![0.0f32; NN_PARAM_COUNT];
        let scale = 1.0 / ((m_pairs as f32) * sigma);
        for (idx, (_, _, eps)) in all_pairs.iter().enumerate() {
            let diff = (util[idx * 2] - util[idx * 2 + 1]) * scale;
            if diff.abs() < 1e-8 { continue; }
            for k in 0..NN_PARAM_COUNT {
                grad[k] += diff * eps[k];
            }
        }

        let b1 = 0.9f32;
        let b2 = 0.999f32;
        let t_step = (gen + 1) as f32;
        let bc1 = 1.0 - b1.powf(t_step);
        let bc2 = 1.0 - b2.powf(t_step);
        for k in 0..NN_PARAM_COUNT {
            let g = grad[k] - 0.002 * cur_nn.w[k];
            m_adam[k] = b1 * m_adam[k] + (1.0 - b1) * g;
            v_adam[k] = b2 * v_adam[k] + (1.0 - b2) * g * g;
            let m_hat = m_adam[k] / bc1;
            let v_hat = v_adam[k] / bc2;
            cur_nn.w[k] = (cur_nn.w[k] + cfg.lr * m_hat / (v_hat.sqrt() + 1e-6)).clamp(-3.5, 3.5);
        }

        if cfg.jsonl {
            let elapsed = t_es.elapsed().as_secs_f64();
            let gps = ((gen + 1) * pop_size) as f64 / elapsed.max(0.001);
            let mean_win = if gen_wins > 0 { gen_win_hp_sum / (gen_wins as i64) } else { 0 };
            let imp = champ_es_nn.input_feature_importance();
            let imp_s: Vec<String> = imp.iter().map(|v| format!("{:.3}", v)).collect();
            emit_jsonl(&format!(
                "{{\"type\":\"es_gen\",\"gen\":{},\"totalGens\":{},\"elapsed\":{:.3},\"bestHp\":{},\"genBestHp\":{},\"meanWinHp\":{},\"winRate\":{:.3},\"gamesPerSec\":{:.1},\"l2Norm\":{:.3},\"featImp\":[{}]}}",
                gen + 1, cfg.es_gens, t0.elapsed().as_secs_f64(), champ_es_hp, gen_best_hp,
                mean_win, (gen_wins as f64) / (pop_size as f64), gps, champ_es_nn.l2_norm(), imp_s.join(",")
            ));
        }
    }

    if cfg.es_gens > 0 && !cfg.jsonl {
        let es_secs = t_es.elapsed().as_secs_f64();
        println!(
            "  Stage 1 Complete: {} neural games ({} wins) in {:.2}s ({:.1} games/sec) | Neural Champion HP = {}",
            cfg.es_gens * pop_size, total_es_wins, es_secs, (cfg.es_gens * pop_size) as f64 / es_secs, champ_es_hp
        );
    }

    if let Some(ref wp) = cfg.save_weights {
        if let Err(e) = champ_es_nn.save_json(wp, emblem, champ_es_hp) {
            eprintln!("Failed saving weights {}: {}", wp, e);
        }
    }

    // Record Top-6 Stage 1 Neural champions so ES-only runs always have multiple backups for exact 0-HP Grid Materialization!
    {
        let mut ce = CombatEngine::new();
        let mut r = XorShift64(42);
        let mut tp = top_plans.lock().unwrap();
        for (_, ref nn_cand) in &top_es_nns {
            let mut ctx = PolicyContext::new(Some(nn_cand), None, 1.0, &mut r, false);
            if let Ok(st) = solve_graph_with_policy(&wd, &wg, &mut ce, &base_genome, true, Some(&mut ctx)) {
                if st.won && !tp.iter().any(|x| x.0 == st.hp) {
                    tp.push((st.hp, st.actions));
                }
            }
        }
        // Also ensure final champ_es_nn is included
        let mut ctx = PolicyContext::new(Some(&champ_es_nn), None, 1.0, &mut r, false);
        if let Ok(st) = solve_graph_with_policy(&wd, &wg, &mut ce, &base_genome, true, Some(&mut ctx)) {
            if st.won && !tp.iter().any(|x| x.0 == st.hp) {
                tp.push((st.hp, st.actions));
            }
        }
        tp.sort_by(|a, b| b.0.cmp(&a.0));
        tp.truncate(10);
    }

    // =========================================================================
    // STAGE 2: 24-CORE PARALLEL MONTE CARLO NRPA (Level=2) ON TOP OF NeuralPolicy!
    // =========================================================================
    let global_best_hp = Arc::new(AtomicI64::new(champ_es_hp));
    if cfg.nrpa_iters > 0 {
        if !cfg.jsonl {
            println!(
                "\n--- Stage 2: 24-Core Monte Carlo NRPA (level=2, {}x{} per core = {} adapted MC rollouts) ---",
                cfg.nrpa_iters, cfg.nrpa_iters, cfg.threads * cfg.nrpa_iters * cfg.nrpa_iters
            );
        }
        let t_mc = Instant::now();
        let global_done = Arc::new(AtomicUsize::new(0));
        let global_wins = Arc::new(AtomicUsize::new(0));
        let champ_nn_arc = Arc::new(champ_es_nn.clone());
        let mut mc_handles = Vec::with_capacity(cfg.threads);

        for tid in 0..cfg.threads {
            let wd = Arc::clone(&wd);
            let wg = Arc::clone(&wg);
            let g_arc = Arc::clone(&base_genome);
            let nn_arc = Arc::clone(&champ_nn_arc);
            let gbest = Arc::clone(&global_best_hp);
            let gdone = Arc::clone(&global_done);
            let gwins = Arc::clone(&global_wins);
            let tp = Arc::clone(&top_plans);
            let lbl = label.to_string();
            let iters = cfg.nrpa_iters;
            let jl = cfg.jsonl;

            mc_handles.push(thread::spawn(move || {
                let mut ce = CombatEngine::new();
                let mut rng = XorShift64(0xD1B54A32D192ED03u64 ^ ((tid as u64 + 1).wrapping_mul(0x94D049BB133111EB)));
                // Focused top-band exploration temperatures for high win-rate Monte Carlo NRPA!
                let temps = [0.12f32, 0.20, 0.30, 0.42, 0.55, 0.70];
                let alphas = [0.55f32, 0.75, 0.95, 1.15];
                let mc_temp = temps[tid % temps.len()];
                let alpha = alphas[(tid / temps.len()) % alphas.len()];
                let init_pol = McPolicy::zeros();
                let _ = nrpa_search(
                    2, iters, alpha, mc_temp, &wd, &wg, &mut ce, &g_arc, &nn_arc, &init_pol,
                    &mut rng, &gbest, &gdone, &gwins, &tp, t0, &lbl, jl,
                );
            }));
        }
        for h in mc_handles { h.join().unwrap(); }

        let mc_secs = t_mc.elapsed().as_secs_f64();
        let mc_done = global_done.load(Ordering::Relaxed);
        let mc_wins = global_wins.load(Ordering::Relaxed);
        if cfg.jsonl {
            emit_jsonl(&format!(
                "{{\"type\":\"nrpa_done\",\"elapsed\":{:.3},\"rollouts\":{},\"wins\":{},\"winRate\":{:.3},\"rolloutsPerSec\":{:.1},\"bestHp\":{}}}",
                t0.elapsed().as_secs_f64(), mc_done, mc_wins,
                (mc_wins as f64) / (mc_done.max(1) as f64),
                mc_done as f64 / mc_secs.max(0.001),
                global_best_hp.load(Ordering::Relaxed)
            ));
        } else {
            println!(
                "  Stage 2 Complete: {} Monte Carlo NRPA rollouts ({} wins, {:.1}%) in {:.2}s ({:.1} rollouts/sec) | Best Graph HP = {}",
                mc_done, mc_wins, (mc_wins as f64) * 100.0 / (mc_done.max(1) as f64),
                mc_secs, mc_done as f64 / mc_secs, global_best_hp.load(Ordering::Relaxed)
            );
        }
    }

    // =========================================================================
    // STAGE 3: TOP-10 EXACT 0-HP 2D GRID MATERIALIZATION!
    // =========================================================================
    let mut plans = top_plans.lock().unwrap().clone();
    plans.sort_by(|a, b| b.0.cmp(&a.0));
    let mut ce = CombatEngine::new();
    let mut sc = SearchScratch::new();
    let mut best_grid: Option<(i64, GameState, f64)> = None;

    if !cfg.jsonl {
        println!("\n--- Stage 3: Materializing Top-{} Neural+NRPA Plans to Exact 0-HP 2D Grid ---", plans.len());
    }
    for (ghp, acts) in &plans {
        let tm = Instant::now();
        match materialize_graph_plan(&wd, &wg, &mut ce, &mut sc, acts) {
            Ok(grid_s) => {
                let mat_ms = tm.elapsed().as_secs_f64() * 1000.0;
                if !cfg.jsonl {
                    println!(
                        "  [Top-K Grid] graph_hp={:>7} -> GRID 0-HP={:>7} ({:.1} ms) | LV={} A={}({}) D={}({}) AGI={} acts={}",
                        ghp, grid_s.hp, mat_ms, grid_s.lv, grid_s.atk, grid_s.atk_critical, grid_s.def, grid_s.def_critical,
                        grid_s.agi, grid_s.route.len()
                    );
                }
                if best_grid.as_ref().map_or(true, |b| grid_s.hp > b.0) {
                    best_grid = Some((grid_s.hp, grid_s, mat_ms));
                }
            }
            Err(e) => {
                if !cfg.jsonl {
                    println!("  [Top-K Grid] graph_hp={:>7} materialize skipped: {}", ghp, e);
                }
            }
        }
    }

    if let Some((_, grid_s, mat_ms)) = best_grid {
        if let Some(ref op) = cfg.out_path {
            if let Some(p) = std::path::Path::new(op).parent() {
                if !p.as_os_str().is_empty() { let _ = fs::create_dir_all(p); }
            }
            let json = grid_s.export_route_json(&wd);
            fs::write(op, &json).expect("Failed to write neural-mc route json");
        }
        if cfg.jsonl {
            emit_jsonl(&format!(
                "{{\"type\":\"done\",\"won\":{},\"gridHp\":{},\"graphHp\":{},\"lv\":{},\"atk\":{},\"ac\":{},\"def\":{},\"dc\":{},\"agi\":{},\"money\":{},\"exp\":{},\"actions\":{},\"matMs\":{:.2},\"totalSecs\":{:.2},\"weightsSaved\":{},\"routeSaved\":{}}}",
                grid_s.won, grid_s.hp, global_best_hp.load(Ordering::Relaxed),
                grid_s.lv, grid_s.atk, grid_s.atk_critical, grid_s.def, grid_s.def_critical,
                grid_s.agi, grid_s.money, grid_s.exp, grid_s.route.len(), mat_ms, t0.elapsed().as_secs_f64(),
                cfg.save_weights.is_some(), cfg.out_path.is_some()
            ));
        } else {
            println!(
                "\nCHAMPION NEURAL+NRPA 0-HP GRID ({:.2} ms): HP={} | LV={} A={}({}) D={}({}) AGI={} $={} EXP={} | P={}:Lv{} | won={} | actions={}",
                mat_ms, grid_s.hp, grid_s.lv, grid_s.atk, grid_s.atk_critical, grid_s.def, grid_s.def_critical,
                grid_s.agi, grid_s.money, grid_s.exp, grid_s.proof_type, grid_s.proof_lv, grid_s.won, grid_s.route.len()
            );
            if let Some(ref op) = cfg.out_path {
                println!("  Exported exact 0-HP route -> {}", op);
            }
        }
    } else if cfg.jsonl {
        emit_jsonl(&format!(
            "{{\"type\":\"done\",\"won\":false,\"gridHp\":0,\"graphHp\":{},\"totalSecs\":{:.2}}}",
            global_best_hp.load(Ordering::Relaxed), t0.elapsed().as_secs_f64()
        ));
    } else {
        eprintln!("  [ERROR] No candidate plan materialized cleanly.");
    }
}
