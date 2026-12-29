# 新新魔塔 Ver 1.1 · Neural Network Training Studio (`nn-trainer`)

Interactive **Next.js 16 (App Router + Tailwind CSS v4)** web application for training a real neural network (**NodeMLP + EconMLP**, 677 trainable `f32` weights) and **Monte Carlo NRPA** directly on our 57-floor Magic Tower Region-Event & Item-Milestone Graph (`../solver-rs/`).

## Pages

- **`/` — Dashboard**: Live verified 3-Emblem scorecard (`Sage / Brave / Tyrant`), 57-floor Region-Event Graph compression stats, 4-step interactive training curriculum, and saved neural checkpoints table.
- **`/train` — Step-by-Step Neural Training Lab** (supports all 3 emblems: **贤者之证 Sage**, **勇者之证 Brave**, and **霸者之证 Tyrant**):
  1. **Step 1 — Architecture & 16 Features**: Interactive SVG architecture diagram (`NodeMLP 16→24→1` + `EconMLP 10→16→4` → `Monte Carlo NRPA`) and 16-feature breakdown highlighting `milestone_value` & `milestone_rem_dmg` (which enable early `#560 shield1` rushes across AND-gates).
  2. **Step 2 — Live 24-Core OpenAI-ES**: Tune generations, exploration noise `σ`, Adam learning rate, and CPU threads. Streams live SSE telemetry (`es_gen`) from `xinxin-opt neural-mc --jsonl` with real-time SVG learning curves and live Layer-1 feature importance bars.
  3. **Step 3 — Live Monte Carlo NRPA**: Load any trained neural checkpoint (`--load-weights`) and launch Level-2 Nested Rollout Policy Adaptation (`nrpa_best` / `nrpa_done`) to refine trajectories past local optima.
  4. **Step 4 — Exact 0-HP 2D Grid Proof**: Materializes winning abstract plans back into exact 2D tile moves (`~60 ms`) and runs instant `xinxin-opt verify` confirmation.
- **`/tree` — 57-Floor Tree Explorer**: Searchable viewer of all 16 Equipment & Key-Item Milestones (expanded AND/OR blocker chains) and the Single-Blocker Dominator Tree (`Auto-Pruned`, `Main-Spine`, `Shop-Spine`).

## Quick Start

1. Build the Rust solver binary once (from repo root):
   ```bash
   cd solver-rs
   cargo build --release
   ```
2. Install & launch the Next.js Neural Studio:
   ```bash
   cd ../nn-trainer
   npm install
   npm run dev
   ```
3. Open **http://localhost:3000** in your browser.
