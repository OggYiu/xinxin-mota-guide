mod brave_wr;
mod combat;
mod data;
mod graph;
mod graph_opt;
mod materialize;
mod neural_mc;
mod path;
mod sage_wr;
mod solver;
mod state;

use std::env;
use std::fs;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use brave_wr::run_brave_wr_optimize;
use combat::{CombatEngine, PROOF_BRAVE, PROOF_SAGE, PROOF_TYRANT};
use data::{WorldData, SHOP_NAMES};
use graph::WorldGraph;
use graph_opt::{solve_graph, GraphGenome};
use materialize::materialize_graph_plan;
use neural_mc::{run_neural_mc_optimize, NeuralMcConfig};
use path::SearchScratch;
use sage_wr::{run_sage_wr_optimize, run_stage_neg1_beam};
use solver::{solve_combat_emblem, Genome, XorShift64};
use state::{GameState, DIR_DOWN, DIR_LEFT, DIR_RIGHT, DIR_UP};

fn replay_route_file(wd: &WorldData, route_path: &str) -> (GameState, f64) {
    let raw = fs::read_to_string(route_path).expect("Failed to read route JSON");
    // Simple zero-dep JSON string array parser
    let mut actions: Vec<&str> = Vec::with_capacity(12000);
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            actions.push(&raw[start..i]);
        }
        i += 1;
    }

    let mut ce = CombatEngine::new();
    let t0 = Instant::now();
    let mut s = GameState::new(wd, false);
    let mut idx = 1usize; // skip choices:1
    while idx < actions.len() {
        let a = actions[idx];
        match a {
            "up" | "down" | "left" | "right" => {
                let d = match a { "up" => DIR_UP, "down" => DIR_DOWN, "left" => DIR_LEFT, _ => DIR_RIGHT };
                let ign = idx + 1 < actions.len() && actions[idx + 1] == "no";
                assert!(s.step(wd, &mut ce, d, ign), "Replay step {} failed at idx={} floor={} ({},{})", a, idx, wd.floor_ids[s.floor as usize], s.x, s.y);
                idx += if ign { 2 } else { 1 };
            }
            "key:49" => { assert!(s.use_keydoor(wd, s.dir), "key:49 failed at {}", idx); idx += 1; }
            "key:50" => { assert!(s.use_knife(wd, s.dir), "key:50 failed at {}", idx); idx += 1; }
            _ if a.starts_with("fly:") => {
                let f = *wd.floor_map.get(&a[4..]).unwrap();
                assert!(s.fly_to(wd, f), "fly failed at {}", idx);
                idx += 1;
            }
            _ if a.starts_with("turn:") => {
                let d = match &a[5..] { "up" => DIR_UP, "down" => DIR_DOWN, "left" => DIR_LEFT, _ => DIR_RIGHT };
                s.turn(d);
                idx += 1;
            }
            _ if a.starts_with("shop:") => {
                let sid = SHOP_NAMES.iter().position(|&n| n == &a[5..]).unwrap();
                assert!(s.can_use_quick_shop(wd), "quickShop disallowed at {}", idx);
                s.active_shop = sid as u8;
                idx += 1;
            }
            _ if a.starts_with("choices:") => {
                let ch: i8 = a[8..].parse().unwrap();
                if s.active_shop != 255 {
                    assert!(s.apply_shop_choice(s.active_shop, ch), "shop choice failed at {}", idx);
                } else if s.active_dialog != 0 {
                    assert!(s.apply_dialog_choice(wd, ch), "dialog choice failed at {}", idx);
                } else {
                    panic!("Unexpected choice {} at {}", ch, idx);
                }
                idx += 1;
            }
            _ => panic!("Unknown action {} at {}", a, idx),
        }
    }
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (s, ms)
}

fn run_bench(wd: &WorldData) {
    let mut ce = CombatEngine::new();
    let v = wd.enemies[wd.enemy_idx("vamp")];
    let rs = wd.enemies[wd.enemy_idx("redSwordsman")];

    let t0 = Instant::now();
    let mut acc: i64 = 0;
    for i in 0..1000 {
        acc += ce.calc_damage_raw(&v, 1052 + (i % 7), 1465, 20, 5, 150, 5, PROOF_SAGE, 3, false, 0) as i64;
    }
    let t_sage = t0.elapsed().as_secs_f64() * 1000.0 / 1000.0;

    let t1 = Instant::now();
    for i in 0..200 {
        acc += ce.calc_damage_raw(&v, 1052 + (i % 7), 1465, 20, 5, 150, 5, PROOF_BRAVE, 3, false, 0) as i64;
    }
    let t_brave = t1.elapsed().as_secs_f64() * 1000.0 / 200.0;

    let t2 = Instant::now();
    for i in 0..100 {
        acc += ce.calc_damage_raw(&v, 1052 + (i % 7), 1465, 20, 5, 150, 5, PROOF_TYRANT, 3, false, 0) as i64;
    }
    let t_tyrant_v = t2.elapsed().as_secs_f64() * 1000.0 / 100.0;

    let t3 = Instant::now();
    for i in 0..200 {
        acc += ce.calc_damage_raw(&rs, 760 + (i % 7), 900, 16, 5, 100, 15, PROOF_TYRANT, 3, false, 0) as i64;
    }
    let t_tyrant_rs = t3.elapsed().as_secs_f64() * 1000.0 / 200.0;

    println!("=== Native Rust Combat Engine Cold DP Benchmarks (acc={}) ===", acc);
    println!("  Sage3   vamp (H=5000): {:.4} ms  (Python: 0.03 ms)", t_sage);
    println!("  Brave3  vamp (H=5000): {:.4} ms  (Python: 3.05 ms -> {:.0}x faster!)", t_brave, 3.05 / t_brave);
    println!("  Tyrant3 vamp (H=5000): {:.4} ms  (Python: 14.58 ms -> {:.0}x faster!)", t_tyrant_v, 14.58 / t_tyrant_v);
    println!("  Tyrant3 RS   (H=1065): {:.4} ms  (Python: 4.18 ms -> {:.0}x faster!)", t_tyrant_rs, 4.18 / t_tyrant_rs);

    // Single full 57-floor game solve timing (Brave & Tyrant)
    let mut sc = SearchScratch::new();
    for (name, g) in [("Brave", Genome::default_brave()), ("Tyrant", Genome::default_tyrant())] {
        let ts = Instant::now();
        let res = solve_combat_emblem(wd, &mut ce, &mut sc, &g, true);
        let dt = ts.elapsed().as_secs_f64() * 1000.0;
        match res {
            Ok(s) => println!("  Full 57-floor {} solve: {:.2} ms (vs Python 49,203 ms -> {:.0}x faster!) | HP={} LV={} A={} D={} P={}", name, dt, 49203.0 / dt, s.hp, s.lv, s.atk, s.def, s.proof_lv),
            Err(code) => println!("  Full 57-floor {} solve: {:.2} ms (err stage {})", name, dt, code),
        }
    }
}

fn run_optimize(wd: Arc<WorldData>, emblem: u8, trials: usize, threads: usize, out_path: Option<String>) {
    let ename = if emblem == PROOF_BRAVE { "Brave (勇者之证)" } else { "Tyrant (霸者之证)" };
    println!("=== 24-Core Parallel Optimizer: {} | trials={} | threads={} ===", ename, trials, threads);
    let t0 = Instant::now();

    let best_hp = Arc::new(AtomicI64::new(i64::MIN / 2));
    let done_cnt = Arc::new(AtomicUsize::new(0));
    let ok_cnt = Arc::new(AtomicUsize::new(0));
    let best_genome: Arc<Mutex<Genome>> = Arc::new(Mutex::new(
        if emblem == PROOF_BRAVE { Genome::default_brave() } else { Genome::default_tyrant() }
    ));

    let per_thread = (trials + threads - 1) / threads;
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        let wd = Arc::clone(&wd);
        let best_hp = Arc::clone(&best_hp);
        let done_cnt = Arc::clone(&done_cnt);
        let ok_cnt = Arc::clone(&ok_cnt);
        let best_genome = Arc::clone(&best_genome);

        handles.push(thread::spawn(move || {
            let mut ce = CombatEngine::new();
            let mut sc = SearchScratch::new();
            let mut rng = XorShift64(0x9E3779B97F4A7C15u64 ^ ((tid as u64 + 1) * 0xBF58476D1CE4E5B9));
            let mut local_best_hp: i64 = -1;
            let mut local_best = if emblem == PROOF_BRAVE { Genome::default_brave() } else { Genome::default_tyrant() };

            for iter in 0..per_thread {
                let progress = (iter as f64) / (per_thread.max(1) as f64);
                // Sync with global champion periodically for parallel cooperative intensification!
                if iter > 0 && iter % 12 == 0 {
                    let ghp = best_hp.load(Ordering::Relaxed);
                    if ghp > local_best_hp {
                        local_best = best_genome.lock().unwrap().clone();
                        local_best_hp = ghp;
                    }
                }
                let cand = if iter == 0 && tid == 0 {
                    local_best.clone()
                } else {
                    let temp = if progress < 0.35 { 1.0 } else if progress < 0.75 { 0.45 } else { 0.2 };
                    local_best.mutate(&mut rng, temp)
                };

                if let Ok(st) = solve_combat_emblem(&wd, &mut ce, &mut sc, &cand, false) {
                    ok_cnt.fetch_add(1, Ordering::Relaxed);
                    if st.hp > local_best_hp {
                        local_best_hp = st.hp;
                        local_best = cand.clone();
                        let prev = best_hp.fetch_max(st.hp, Ordering::SeqCst);
                        if st.hp > prev {
                            *best_genome.lock().unwrap() = cand;
                            let elapsed = t0.elapsed().as_secs_f64();
                            println!(
                                "  [{:5.2}s | done={:5}] NEW BEST {} HP = {:>10} | LV={} A={}({}) D={}({}) AGI={} $={} EXP={} P={} | amu={} sh4={} m10pre={} skM10={}",
                                elapsed,
                                done_cnt.load(Ordering::Relaxed) + 1,
                                if emblem == PROOF_SAGE { "SAGE" } else if emblem == PROOF_BRAVE { "BRAVE" } else { "TYRANT" },
                                st.hp, st.lv, st.atk, st.atk_critical, st.def, st.def_critical,
                                st.agi, st.money, st.exp, st.proof_lv,
                                local_best.buy_amulet as u8, local_best.buy_shield4 as u8,
                                local_best.rush_mota10_pre_e336 as u8, local_best.skip_mota10 as u8
                            );
                        }
                    }
                }
                done_cnt.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }

    for h in handles {
        h.join().unwrap();
    }

    let elapsed = t0.elapsed().as_secs_f64();
    let total_done = done_cnt.load(Ordering::Relaxed);
    let total_ok = ok_cnt.load(Ordering::Relaxed);
    let champion_g = best_genome.lock().unwrap().clone();

    println!(
        "\nCompleted {} full 57-floor trials ({} valid wins) in {:.2}s ({:.1} full games/sec across {} threads!)",
        total_done, total_ok, elapsed, total_done as f64 / elapsed, threads
    );

    // Re-run champion with record_route=true and export!
    let mut ce = CombatEngine::new();
    let mut sc = SearchScratch::new();
    if let Ok(champ) = solve_combat_emblem(&wd, &mut ce, &mut sc, &champion_g, true) {
        println!(
            "CHAMPION {}: HP={} | LV={} ATK={}({}) DEF={}({}) AGI={} $={} EXP={} P={} | route_len={}",
            ename, champ.hp, champ.lv, champ.atk, champ.atk_critical, champ.def, champ.def_critical,
            champ.agi, champ.money, champ.exp, champ.proof_lv, champ.route.len()
        );
        println!("  Genome: {:?}", champion_g);
        if let Some(op) = out_path {
            let json = champ.export_route_json(&wd);
            fs::write(&op, &json).expect("Failed to write route json");
            println!("  Exported verified route -> {} ({} bytes)", op, json.len());
        }
    } else {
        println!("No winning route found in this sweep.");
    }
}

fn run_graph_bench(wd: &WorldData) {
    let tc = Instant::now();
    let wg = WorldGraph::compile(wd);
    let compile_ms = tc.elapsed().as_secs_f64() * 1000.0;
    wg.dump_summary(wd);
    println!("  Graph compile time: {:.3} ms\n", compile_ms);

    let mut ce = CombatEngine::new();
    for (name, g) in [
        ("Sage", GraphGenome::default_sage()),
        ("Brave", GraphGenome::default_brave()),
        ("Tyrant", GraphGenome::default_tyrant()),
    ] {
        // Warmup + 100-run average for accurate microsecond timing!
        let first = solve_graph(wd, &wg, &mut ce, &g, true);
        let t0 = Instant::now();
        let runs = 100;
        for _ in 0..runs {
            let _ = solve_graph(wd, &wg, &mut ce, &g, false);
        }
        let dt_ms = t0.elapsed().as_secs_f64() * 1000.0 / (runs as f64);
        match first {
            Ok(st) => println!(
                "  GRAPH {} WIN! {:.3} ms/game ({:.0}x faster than Python 49,203ms!) | HP={} LV={} A={}({}) D={}({}) AGI={} vamp_dmg={} 3F_hp={} B5F_hp={}",
                name, dt_ms, 49203.0 / dt_ms, st.hp, st.lv, st.atk, st.ac, st.def, st.dc, st.agi, st.vamp_dmg, st.hp_buys_3f, st.hp_buys_b5f
            ),
            Err(code) => println!(
                "  GRAPH {} err={} ({:.3} ms/game -> {:.0}x faster than Python!)",
                name, code, dt_ms, 49203.0 / dt_ms
            ),
        }
    }
}

fn run_graph_optimize(wd: Arc<WorldData>, emblem: u8, trials: usize, threads: usize, out_path: Option<String>) {
    let wg = Arc::new(WorldGraph::compile(&wd));
    let ename = if emblem == PROOF_SAGE { "Sage (贤者之证)" } else if emblem == PROOF_BRAVE { "Brave (勇者之证)" } else { "Tyrant (霸者之证)" };
    println!("=== 24-Core Region-Event Graph Optimizer: {} | trials={} | threads={} ===", ename, trials, threads);
    let t0 = Instant::now();

    let best_hp = Arc::new(AtomicI64::new(i64::MIN / 2));
    let done_cnt = Arc::new(AtomicUsize::new(0));
    let ok_cnt = Arc::new(AtomicUsize::new(0));
    let best_genome: Arc<Mutex<GraphGenome>> = Arc::new(Mutex::new(
        if emblem == PROOF_SAGE { GraphGenome::default_sage() }
        else if emblem == PROOF_BRAVE { GraphGenome::default_brave() }
        else { GraphGenome::default_tyrant() }
    ));
    let top_genomes: Arc<Mutex<Vec<(i64, GraphGenome)>>> = Arc::new(Mutex::new(Vec::new()));

    let per_thread = (trials + threads - 1) / threads;
    let mut handles = Vec::with_capacity(threads);

    for tid in 0..threads {
        let wd = Arc::clone(&wd);
        let wg = Arc::clone(&wg);
        let best_hp = Arc::clone(&best_hp);
        let done_cnt = Arc::clone(&done_cnt);
        let ok_cnt = Arc::clone(&ok_cnt);
        let best_genome = Arc::clone(&best_genome);
        let top_genomes = Arc::clone(&top_genomes);

        handles.push(thread::spawn(move || {
            let mut ce = CombatEngine::new();
            let mut rng = XorShift64(0xD1B54A32D192ED03u64 ^ ((tid as u64 + 1) * 0x94D049BB133111EB));
            let mut local_best_hp: i64 = i64::MIN / 2;
            let mut local_best = if emblem == PROOF_SAGE { GraphGenome::default_sage() } else if emblem == PROOF_BRAVE { GraphGenome::default_brave() } else { GraphGenome::default_tyrant() };
            // Diverse multi-archetype seeding across 24 cores (DEF-wall vs ATK-break vs HP-x4 dump!)
            if tid > 0 && emblem != PROOF_SAGE {
                if emblem == PROOF_TYRANT {
                    let presets = [
                        (1176,  820,  996, true,  false, true,  24),
                        (1220,  760,  950, true,  false, true,  26),
                        (1140,  880, 1020, true,  false, false, 24),
                        (1260,  720,  920, true,  false, true,  26),
                        (1160,  940, 1040, false, true,  true,  24),
                        (1100, 1000, 1080, true,  true,  false, 22),
                    ];
                    let (a, d, pb18d, sk10, sh4, shoes, lv_m) = presets[tid % presets.len()];
                    local_best.late_atk_cap = a;
                    local_best.late_def_goal = d;
                    local_best.pre_b18_def = pb18d;
                    local_best.pre_b18_atk = 960 + ((tid % 4) as i32) * 35;
                    local_best.skip_mota10 = sk10;
                    local_best.buy_shield4 = sh4;
                    local_best.buy_shoes = shoes;
                    local_best.use_b7f_lv_post35 = true;
                    local_best.max_b7f_lv_post35 = lv_m;
                    local_best.buy_amulet = (tid % 3) == 2;
                    local_best.atk_weight_mid = 32 + ((tid % 5) as i32) * 8;
                } else {
                    let presets = [
                        (960, 1100, true, 16),
                        (1002, 1180, true, 18),
                        (1002, 1020, true, 20),
                        (1240, 1100, true, 18),
                        (1002, 1465, false, 8),
                    ];
                    let (a, d, lv_on, lv_m) = presets[tid % presets.len()];
                    local_best.late_atk_cap = a;
                    local_best.late_def_goal = d;
                    local_best.use_b7f_lv_post35 = lv_on;
                    local_best.max_b7f_lv_post35 = lv_m;
                    local_best.buy_amulet = (tid & 1) != 0;
                    local_best.buy_shield4 = (tid % 4) != 3;
                    local_best.skip_mota10 = (tid % 6) == 5;
                }
                local_best.knife_mode = (tid % 2) as u8;
            }

            for iter in 0..per_thread {
                let progress = (iter as f64) / (per_thread.max(1) as f64);
                if iter > 0 && iter % 25 == 0 {
                    let ghp = best_hp.load(Ordering::Relaxed);
                    if ghp > local_best_hp {
                        local_best = best_genome.lock().unwrap().clone();
                        local_best_hp = ghp;
                    }
                }
                let cand = if iter == 0 && tid == 0 {
                    local_best.clone()
                } else {
                    let temp = if progress < 0.4 { 1.0 } else if progress < 0.75 { 0.45 } else { 0.2 };
                    local_best.mutate(&mut rng, temp)
                };

                if let Ok(st) = solve_graph(&wd, &wg, &mut ce, &cand, false) {
                    if st.won { ok_cnt.fetch_add(1, Ordering::Relaxed); }
                    if st.hp > local_best_hp {
                        local_best_hp = st.hp;
                        local_best = cand.clone();
                        if st.won {
                            let mut tg = top_genomes.lock().unwrap();
                            if tg.len() < 8 || st.hp > tg.last().unwrap().0 {
                                if !tg.iter().any(|x| x.0 == st.hp) {
                                    tg.push((st.hp, cand.clone()));
                                    tg.sort_by(|a, b| b.0.cmp(&a.0));
                                    tg.truncate(8);
                                }
                            }
                        }
                        let prev = best_hp.fetch_max(st.hp, Ordering::SeqCst);
                        if st.hp > prev {
                            *best_genome.lock().unwrap() = cand;
                            let elapsed = t0.elapsed().as_secs_f64();
                            println!(
                                "  [{:5.2}s | done={:6}] {} {} HP = {:>10} | LV={} A={}({}) D={}({}) AGI={} vd={} | 3Fh={} B5h={} knM={} skM10={}",
                                elapsed, done_cnt.load(Ordering::Relaxed) + 1,
                                if st.won { "NEW BEST" } else { "CLIMB   " },
                                if emblem == PROOF_SAGE { "SAGE" } else if emblem == PROOF_BRAVE { "BRAVE" } else { "TYRANT" },
                                st.hp, st.lv, st.atk, st.ac, st.def, st.dc, st.agi, st.vamp_dmg,
                                st.hp_buys_3f, st.hp_buys_b5f, local_best.knife_mode, local_best.skip_mota10 as u8
                            );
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
        "\nCompleted {} full 57-floor GRAPH trials ({} wins) in {:.2}s ({:.1} full games/sec across {} cores!)",
        total_done, total_ok, elapsed, total_done as f64 / elapsed, threads
    );
    let champ_g = best_genome.lock().unwrap().clone();
    println!("  Best Genome: {:?}", champ_g);

    if total_ok > 0 {
        let mut ce = CombatEngine::new();
        let mut sc = SearchScratch::new();
        let mut cands: Vec<(i64, GraphGenome)> = top_genomes.lock().unwrap().clone();
        if cands.is_empty() {
            cands.push((best_hp.load(Ordering::Relaxed), champ_g.clone()));
        }
        let mut best_grid: Option<(i64, GameState, f64)> = None;
        for (ghp, cg) in &cands {
            if let Ok(gst) = solve_graph(&wd, &wg, &mut ce, cg, true) {
                let tm = Instant::now();
                if let Ok(grid_s) = materialize_graph_plan(&wd, &wg, &mut ce, &mut sc, &gst.actions) {
                    let mat_ms = tm.elapsed().as_secs_f64() * 1000.0;
                    println!(
                        "  [Top-K Grid] graph_hp={:>7} -> GRID 0-HP={:>7} ({:.1} ms) | LV={} A={}({}) D={}({}) AGI={} acts={}",
                        ghp, grid_s.hp, mat_ms, grid_s.lv, grid_s.atk, grid_s.atk_critical, grid_s.def, grid_s.def_critical,
                        grid_s.agi, grid_s.route.len()
                    );
                    if best_grid.as_ref().map_or(true, |b| grid_s.hp > b.0) {
                        best_grid = Some((grid_s.hp, grid_s, mat_ms));
                    }
                }
            }
        }
        if let Some((_, grid_s, mat_ms)) = best_grid {
            println!(
                "  CHAMPION MATERIALIZED 0-HP GRID ROUTE ({:.2} ms): HP={} | LV={} A={}({}) D={}({}) AGI={} $={} EXP={} | P={}:Lv{} | won={} | actions={}",
                mat_ms, grid_s.hp, grid_s.lv, grid_s.atk, grid_s.atk_critical, grid_s.def, grid_s.def_critical,
                grid_s.agi, grid_s.money, grid_s.exp, grid_s.proof_type, grid_s.proof_lv, grid_s.won, grid_s.route.len()
            );
            if let Some(op) = out_path {
                let json = grid_s.export_route_json(&wd);
                fs::write(&op, &json).expect("Failed to write materialized route json");
                println!("  Exported exact 0-HP route -> {} ({} bytes)", op, json.len());
            }
        } else {
            eprintln!("  [MATERIALIZE ERROR] All top-{} candidates failed materialization", cands.len());
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let world_path = env::var("XINXIN_WORLD").unwrap_or_else(|_| "world.dat".to_string());
    let wd = Arc::new(WorldData::load(&world_path));

    if args.len() < 2 {
        println!("Usage:");
        println!("  xinxin-opt verify <route.json>");
        println!("  xinxin-opt bench");
        println!("  xinxin-opt dump-graph");
        println!("  xinxin-opt dump-tree [--out game_tree.md]");
        println!("  xinxin-opt graph-bench");
        println!("  xinxin-opt graph-opt <brave|tyrant> [--trials N] [--threads T] [--out route.json]");
        println!("  xinxin-opt neural-mc <sage|brave|tyrant> [--es-gens G] [--nrpa-iters N] [--threads T] [--out route.json]");
        println!("  xinxin-opt graph-opt <sage|brave|tyrant> [--trials N] [--threads T] [--out route.json]");
        return;
    }

    match args[1].as_str() {
        "verify" => {
            let rp = &args[2];
            let (s, ms) = replay_route_file(&wd, rp);
            println!(
                "VERIFY OK ({:.3} ms): HP={} | LV={} ATK={}({}) DEF={}({}) AGI={} $={} EXP={} | P={}:Lv{} | won={}",
                ms, s.hp, s.lv, s.atk, s.atk_critical, s.def, s.def_critical, s.agi, s.money, s.exp, s.proof_type, s.proof_lv, s.won
            );
        }
        "bench" => run_bench(&wd),
        "dump-graph" => {
            let wg = WorldGraph::compile(&wd);
            wg.dump_summary(&wd);
        }
        "dump-tree" => {
            let wg = WorldGraph::compile(&wd);
            let md = wg.export_full_tree_markdown(&wd);
            let mut out_p: Option<String> = None;
            let mut k = 2;
            while k < args.len() {
                if args[k] == "--out" && k + 1 < args.len() {
                    out_p = Some(args[k + 1].clone());
                    k += 2;
                } else {
                    k += 1;
                }
            }
            if let Some(p) = out_p {
                fs::write(&p, &md).expect("Failed to write game tree markdown");
                println!("Exported full 57-floor game dependency tree -> {} ({} bytes)", p, md.len());
            } else {
                println!("{}", md);
            }
        }
        "graph-bench" => run_graph_bench(&wd),
        "tree-json" => {
            let wg = WorldGraph::compile(&wd);
            println!("{}", wg.export_tree_json(&wd));
        }
        "neural-mc" => {
            let emblem = match args.get(2).map(|s| s.as_str()) {
                Some("sage") | Some("s") => PROOF_SAGE,
                Some("brave") | Some("b") => PROOF_BRAVE,
                Some("tyrant") | Some("t") => PROOF_TYRANT,
                _ => panic!("Specify 'sage', 'brave', or 'tyrant'"),
            };
            let mut cfg = NeuralMcConfig {
                emblem,
                es_gens: 70,
                nrpa_iters: 16,
                threads: thread::available_parallelism().map(|n| n.get()).unwrap_or(8),
                sigma: 0.22,
                lr: 0.045,
                jsonl: false,
                load_weights: None,
                save_weights: None,
                out_path: None,
            };
            let mut k = 3;
            while k < args.len() {
                match args[k].as_str() {
                    "--es-gens" => { cfg.es_gens = args[k + 1].parse().unwrap(); k += 2; }
                    "--nrpa-iters" => { cfg.nrpa_iters = args[k + 1].parse().unwrap(); k += 2; }
                    "--threads" => { cfg.threads = args[k + 1].parse().unwrap(); k += 2; }
                    "--sigma" => { cfg.sigma = args[k + 1].parse().unwrap(); k += 2; }
                    "--lr" => { cfg.lr = args[k + 1].parse().unwrap(); k += 2; }
                    "--jsonl" => { cfg.jsonl = true; k += 1; }
                    "--load-weights" => { cfg.load_weights = Some(args[k + 1].clone()); k += 2; }
                    "--save-weights" => { cfg.save_weights = Some(args[k + 1].clone()); k += 2; }
                    "--out" => { cfg.out_path = Some(args[k + 1].clone()); k += 2; }
                    _ => { k += 1; }
                }
            }
            run_neural_mc_optimize(wd, cfg);
        }
        "graph-opt" => {
            let emb = match args.get(2).map(|s| s.as_str()).unwrap_or("brave") {
                "sage" | "s" => PROOF_SAGE,
                "tyrant" | "t" => PROOF_TYRANT,
                _ => PROOF_BRAVE,
            };
            let mut trials = 20000usize;
            let mut threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
            let mut out_path: Option<String> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--trials" => { trials = args[i + 1].parse().unwrap(); i += 2; }
                    "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
                    "--out" => { out_path = Some(args[i + 1].clone()); i += 2; }
                    _ => { i += 1; }
                }
            }
            run_graph_optimize(wd, emb, trials, threads, out_path);
        }
        "neg1-dp" => {
            let mut start_act = 1178usize;
            let mut max_hp = 4u8;
            let mut max_lv7 = 1u8;
            let mut max_def7 = 14u8;
            let mut beam = 80usize;
            let mut no_shield3 = false;
            let mut out_prefix = "../kagg-trainer/results/prefix_neg1".to_string();
            let mut prefix_path = "../data/route_optimal.json".to_string();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" | "--start-act" => { start_act = args[i + 1].parse().unwrap(); i += 2; }
                    "--max-hp" => { max_hp = args[i + 1].parse().unwrap(); i += 2; }
                    "--max-lv7" => { max_lv7 = args[i + 1].parse().unwrap(); i += 2; }
                    "--max-def7" => { max_def7 = args[i + 1].parse().unwrap(); i += 2; }
                    "--beam" => { beam = args[i + 1].parse().unwrap(); i += 2; }
                    "--no-shield3" => { no_shield3 = true; i += 1; }
                    "--out" | "--out-prefix" => { out_prefix = args[i + 1].clone(); i += 2; }
                    "--prefix" => { prefix_path = args[i + 1].clone(); i += 2; }
                    _ => { i += 1; }
                }
            }
            run_stage_neg1_beam(wd, &prefix_path, start_act, max_hp, max_lv7, max_def7, beam, no_shield3, &out_prefix);
        }
        "brave-wr" => {
            let mut trials = 1200usize;
            let mut threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
            let mut out_path: Option<String> = None;
            let mut prefix_path = "../data/route_optimal.json".to_string();
            let mut prefix_act: usize = 2851;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--trials" => { trials = args[i + 1].parse().unwrap(); i += 2; }
                    "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
                    "--out" => { out_path = Some(args[i + 1].clone()); i += 2; }
                    "--prefix" => { prefix_path = args[i + 1].clone(); i += 2; }
                    "--prefix-act" => { prefix_act = args[i + 1].parse().unwrap(); i += 2; }
                    _ => { i += 1; }
                }
            }
            run_brave_wr_optimize(wd, &prefix_path, prefix_act, trials, threads, out_path);
        }
        "sage-wr" => {
            let mut trials = 400usize;
            let mut threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
            let mut out_path: Option<String> = None;
            let mut prefix_path = "../data/route_optimal.json".to_string();
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--trials" => { trials = args[i + 1].parse().unwrap(); i += 2; }
                    "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
                    "--out" => { out_path = Some(args[i + 1].clone()); i += 2; }
                    "--prefix" => { prefix_path = args[i + 1].clone(); i += 2; }
                    _ => { i += 1; }
                }
            }
            run_sage_wr_optimize(wd, &prefix_path, trials, threads, out_path);
        }
        "optimize" => {
            let emb = match args.get(2).map(|s| s.as_str()).unwrap_or("brave") {
                "tyrant" | "t" => PROOF_TYRANT,
                _ => PROOF_BRAVE,
            };
            let mut trials = 2000usize;
            let mut threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(8);
            let mut out_path: Option<String> = None;
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--trials" => { trials = args[i + 1].parse().unwrap(); i += 2; }
                    "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
                    "--out" => { out_path = Some(args[i + 1].clone()); i += 2; }
                    _ => { i += 1; }
                }
            }
            run_optimize(wd, emb, trials, threads, out_path);
        }
        _ => eprintln!("Unknown command {}", args[1]),
    }
}
