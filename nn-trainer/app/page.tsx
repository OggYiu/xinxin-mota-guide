import { Suspense } from "react";
import Link from "next/link";
import { connection } from "next/server";
import {
  getEmblemRecords,
  getSystemStatus,
  getTreeSnapshot,
  listCheckpoints,
} from "@/lib/solver";

const FEATURE_NAMES = [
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

const CURRICULUM = [
  {
    step: 1,
    title: "Graph State & 16 Features",
    badge: "Representation",
    color: "text-sky-300 border-sky-500/30 bg-sky-500/10",
    desc: "Inspect how all 57 floors (9,633 tiles) compress into 577 regions, 16 Item Milestones (like #560 shield1 AND-gate), and the 677-weight NodeMLP + EconMLP neural policy.",
  },
  {
    step: 2,
    title: "Train Neural Policy (OpenAI-ES)",
    badge: "Live Evolution",
    color: "text-emerald-300 border-emerald-500/30 bg-emerald-500/10",
    desc: "Run 24-core antithetic OpenAI-ES at 5,000–8,500 full 57-floor games/sec. Watch the live HP learning curve, win rate, and 16-feature weight importance evolve every generation.",
  },
  {
    step: 3,
    title: "Monte Carlo NRPA Search",
    badge: "Policy Rollouts",
    color: "text-violet-300 border-violet-500/30 bg-violet-500/10",
    desc: "Load your trained neural checkpoint and run Level-2 Nested Rollout Policy Adaptation (NRPA) to sample and refine decision sequences past local optima.",
  },
  {
    step: 4,
    title: "0-HP Grid Materialize & Verify",
    badge: "Exact Proof",
    color: "text-amber-300 border-amber-500/30 bg-amber-500/10",
    desc: "Expand the winning neural+MC abstract plan back into an exact ~11,000-move 2D tile route in ~60 ms and prove 0-HP parity with xinxin-opt verify.",
  },
];

function fmt(n: number): string {
  return n.toLocaleString("en-US");
}

function topFeatures(imp: number[]): string[] {
  if (!imp || imp.length === 0) return [];
  return imp
    .map((v, idx) => ({ name: FEATURE_NAMES[idx] ?? `f${idx}`, v }))
    .sort((a, b) => b.v - a.v)
    .slice(0, 3)
    .map((x) => x.name);
}

async function DashboardContent() {
  await connection();
  const status = getSystemStatus();
  const records = getEmblemRecords();
  const checkpoints = listCheckpoints();
  const tree = status.solverReady ? getTreeSnapshot() : null;
  const autoPruned = tree ? tree.dominators.filter((d) => d.autoPrune).length : 0;

  return (
    <div className="space-y-8">
      {/* Hero Banner */}
      <section className="relative overflow-hidden rounded-2xl border border-slate-800 bg-gradient-to-br from-slate-900/95 via-[#0b1324] to-slate-950 p-6 sm:p-8 shadow-xl">
        <div className="flex flex-col gap-6 lg:flex-row lg:items-center lg:justify-between">
          <div className="space-y-3 max-w-2xl">
            <div className="flex flex-wrap items-center gap-2 text-xs font-mono">
              <span
                className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 border ${
                  status.solverReady
                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
                    : "border-rose-500/40 bg-rose-500/10 text-rose-300"
                }`}
              >
                <span
                  className={`h-2 w-2 rounded-full ${
                    status.solverReady ? "bg-emerald-400 animate-pulse" : "bg-rose-400"
                  }`}
                />
                {status.solverReady ? "Rust Solver Ready" : "Solver Binary Missing"}
              </span>
              <span className="rounded-full border border-slate-700 bg-slate-800/70 px-2.5 py-1 text-slate-300">
                {status.cpuCores} CPU Threads
              </span>
              <span className="rounded-full border border-sky-500/30 bg-sky-500/10 px-2.5 py-1 text-sky-300">
                {status.paramCount} Trainable NN Weights
              </span>
            </div>

            <h1 className="text-2xl sm:text-3xl font-bold tracking-tight text-white">
              Magic Tower Neural Policy &amp; Monte Carlo Dashboard
            </h1>
            <p className="text-sm sm:text-base text-slate-300 leading-relaxed">
              Train a real neural network (<code className="font-mono text-emerald-300">NodeMLP + EconMLP</code>)
              directly on the 57-floor Region-Event &amp; Item-Milestone graph, refine its
              trajectories with 24-core Monte Carlo NRPA, and verify exact 0-HP 2D routes in seconds.
            </p>
          </div>

          <div className="flex flex-wrap gap-3 shrink-0">
            <Link
              href="/train"
              className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-5 py-3 text-sm font-semibold text-slate-950 shadow-lg shadow-emerald-500/20 hover:bg-emerald-400 transition-colors"
            >
              <span>Open Neural Training Lab</span>
              <span aria-hidden="true">→</span>
            </Link>
            <Link
              href="/tree"
              className="inline-flex items-center gap-2 rounded-xl border border-slate-700 bg-slate-800/80 px-5 py-3 text-sm font-semibold text-slate-200 hover:bg-slate-700/80 transition-colors"
            >
              <span>Inspect 57-Floor Tree</span>
            </Link>
          </div>
        </div>
      </section>

      {/* Verified 3-Emblem Records */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-lg font-semibold text-white">
              Verified 3-Emblem Records (Exact 0-HP Grid)
            </h2>
            <p className="text-xs text-slate-400">
              Loaded live from <code className="font-mono text-slate-300">data/guide_*.json</code> · Triple-verified across Rust, JS engine &amp; Chromium h5mota
            </p>
          </div>
        </div>

        <div className="grid gap-4 md:grid-cols-3">
          {records.map((rec) => {
            const accent =
              rec.key === "sage"
                ? "border-emerald-500/35 from-emerald-500/10"
                : rec.key === "brave"
                ? "border-sky-500/35 from-sky-500/10"
                : "border-rose-500/35 from-rose-500/10";
            const badge =
              rec.key === "sage"
                ? "text-emerald-300 bg-emerald-500/15 border-emerald-500/30"
                : rec.key === "brave"
                ? "text-sky-300 bg-sky-500/15 border-sky-500/30"
                : "text-rose-300 bg-rose-500/15 border-rose-500/30";
            return (
              <div
                key={rec.key}
                className={`rounded-xl border bg-gradient-to-b ${accent} to-slate-900/90 p-5 flex flex-col justify-between gap-4`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="text-sm font-semibold text-slate-100">{rec.name}</div>
                    <div className="text-xs text-slate-400 mt-0.5">{rec.ending}</div>
                  </div>
                  <span className={`rounded-md border px-2 py-0.5 text-[11px] font-mono ${badge}`}>
                    0-HP Verified
                  </span>
                </div>

                <div>
                  <div className="text-3xl font-bold font-mono tabular-nums text-white tracking-tight">
                    {fmt(rec.hp)}{" "}
                    <span className="text-sm font-normal text-slate-400">HP</span>
                  </div>
                  <div className="mt-2 grid grid-cols-4 gap-2 rounded-lg bg-slate-950/70 p-2.5 text-center font-mono text-xs">
                    <div>
                      <div className="text-slate-500 text-[10px]">LV</div>
                      <div className="text-slate-200 font-semibold">{rec.lv}</div>
                    </div>
                    <div>
                      <div className="text-slate-500 text-[10px]">ATK</div>
                      <div className="text-slate-200 font-semibold">{rec.atk}</div>
                    </div>
                    <div>
                      <div className="text-slate-500 text-[10px]">DEF</div>
                      <div className="text-slate-200 font-semibold">{rec.def}</div>
                    </div>
                    <div>
                      <div className="text-slate-500 text-[10px]">AGI</div>
                      <div className="text-slate-200 font-semibold">{rec.agi}</div>
                    </div>
                  </div>
                </div>

                <div className="flex items-center justify-between text-xs text-slate-400 pt-1 border-t border-slate-800/80">
                  <span className="font-mono">
                    {fmt(rec.actions)} actions · {fmt(rec.steps)} steps
                  </span>
                  <Link
                    href={`/train?emblem=${rec.key}&step=2`}
                    className="text-emerald-400 hover:text-emerald-300 font-medium"
                  >
                    Train to Beat →
                  </Link>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Graph & Neural Architecture Overview */}
      <section className="grid gap-4 lg:grid-cols-2">
        <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-base font-semibold text-white">
              57-Floor Region-Event &amp; Milestone Graph
            </h2>
            <Link
              href="/tree"
              className="text-xs font-medium text-sky-400 hover:text-sky-300"
            >
              Open Tree Explorer →
            </Link>
          </div>
          {tree ? (
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 font-mono">
              <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                <div className="text-[11px] text-slate-400">2D Grid Tiles</div>
                <div className="text-xl font-bold text-slate-200 mt-1">{fmt(tree.rawTiles)}</div>
                <div className="text-[10px] text-slate-500">57 floors × 13×13</div>
              </div>
              <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                <div className="text-[11px] text-slate-400">Active Regions</div>
                <div className="text-xl font-bold text-emerald-400 mt-1">
                  {fmt(tree.activeRegions)}
                </div>
                <div className="text-[10px] text-slate-500">
                  {Math.round(tree.rawTiles / Math.max(1, tree.activeRegions))}× compressed
                </div>
              </div>
              <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                <div className="text-[11px] text-slate-400">Item Milestones</div>
                <div className="text-xl font-bold text-amber-400 mt-1">
                  {tree.milestones.length}
                </div>
                <div className="text-[10px] text-slate-500">AND/OR blocker chains</div>
              </div>
              <div className="rounded-lg border border-slate-800 bg-slate-950/70 p-3">
                <div className="text-[11px] text-slate-400">Auto-Pruned Doors</div>
                <div className="text-xl font-bold text-rose-400 mt-1">{autoPruned}</div>
                <div className="text-[10px] text-slate-500">Negative-ROI dead ends</div>
              </div>
            </div>
          ) : (
            <div className="text-sm text-rose-300">
              Compile solver-rs to load live graph statistics.
            </div>
          )}
        </div>

        <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-base font-semibold text-white">
              Neural + Monte Carlo Policy Architecture
            </h2>
            <span className="rounded bg-emerald-500/10 border border-emerald-500/30 px-2 py-0.5 text-[11px] font-mono text-emerald-300">
              Zero-Alloc Rust Inference
            </span>
          </div>
          <div className="space-y-2.5 text-xs">
            <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <span className="text-slate-300 font-medium">Node Scoring Head (NodeMLP)</span>
              <span className="font-mono text-sky-300">{status.architecture.nodeMlp}</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <span className="text-slate-300 font-medium">Economy Head (EconMLP)</span>
              <span className="font-mono text-emerald-300">{status.architecture.econMlp}</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/70 px-3.5 py-2.5">
              <span className="text-slate-300 font-medium">Monte Carlo Refinement</span>
              <span className="font-mono text-violet-300">{status.architecture.mcPolicy}</span>
            </div>
          </div>
        </div>
      </section>

      {/* 4-Step Training Curriculum */}
      <section className="space-y-3">
        <div>
          <h2 className="text-lg font-semibold text-white">
            Step-by-Step Training Curriculum
          </h2>
          <p className="text-xs text-slate-400">
            Click any step to jump straight into that phase inside the interactive Training Lab
          </p>
        </div>

        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {CURRICULUM.map((c) => (
            <Link
              key={c.step}
              href={`/train?step=${c.step}`}
              className="group rounded-xl border border-slate-800 bg-[#0d1424] p-5 hover:border-emerald-500/40 hover:bg-slate-900/90 transition-all flex flex-col justify-between gap-4"
            >
              <div className="space-y-3">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-xs font-semibold text-slate-400">
                    STEP {c.step}
                  </span>
                  <span className={`rounded-md border px-2 py-0.5 text-[10px] font-mono ${c.color}`}>
                    {c.badge}
                  </span>
                </div>
                <h3 className="text-sm font-semibold text-white group-hover:text-emerald-300 transition-colors">
                  {c.title}
                </h3>
                <p className="text-xs text-slate-400 leading-relaxed">{c.desc}</p>
              </div>
              <div className="text-xs font-medium text-emerald-400 group-hover:translate-x-0.5 transition-transform">
                Open Step {c.step} →
              </div>
            </Link>
          ))}
        </div>
      </section>

      {/* Saved Neural Checkpoints */}
      <section className="rounded-xl border border-slate-800 bg-[#0d1424] overflow-hidden">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 border-b border-slate-800 px-5 py-4">
          <div>
            <h2 className="text-base font-semibold text-white">
              Saved Neural Checkpoints ({checkpoints.length})
            </h2>
            <p className="text-xs text-slate-400">
              Stored in <code className="font-mono text-slate-300">nn-trainer/checkpoints/*.json</code> — resume OpenAI-ES or launch Monte Carlo NRPA directly
            </p>
          </div>
          <Link
            href="/train?step=2"
            className="inline-flex items-center rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-1.5 text-xs font-medium text-emerald-300 hover:bg-emerald-500/20 transition-colors"
          >
            + Train New Checkpoint
          </Link>
        </div>

        {checkpoints.length === 0 ? (
          <div className="p-8 text-center text-sm text-slate-400">
            No checkpoints saved yet. Launch the Training Lab to train your first Neural Policy!
          </div>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-slate-800 bg-slate-950/60 text-slate-400 uppercase font-mono text-[11px]">
                <tr>
                  <th className="px-5 py-3">Checkpoint File</th>
                  <th className="px-4 py-3">Emblem</th>
                  <th className="px-4 py-3 text-right">Best Graph HP</th>
                  <th className="px-4 py-3 text-right">L2 Norm</th>
                  <th className="px-4 py-3">Top Learned Features</th>
                  <th className="px-5 py-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/70">
                {checkpoints.map((cp) => (
                  <tr key={cp.file} className="hover:bg-slate-800/30 transition-colors">
                    <td className="px-5 py-3 font-mono text-slate-200">{cp.file}</td>
                    <td className="px-4 py-3">
                      <span
                        className={`rounded px-2 py-0.5 font-mono text-[11px] border ${
                          cp.emblem === "sage"
                            ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                            : cp.emblem === "brave"
                            ? "border-sky-500/30 bg-sky-500/10 text-sky-300"
                            : "border-rose-500/30 bg-rose-500/10 text-rose-300"
                        }`}
                      >
                        {cp.emblem === "sage"
                          ? "✦ 贤者 Sage"
                          : cp.emblem === "brave"
                          ? "⚔️ 勇者 Brave"
                          : "👑 霸者 Tyrant"}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-right font-mono font-semibold text-emerald-300 tabular-nums">
                      {fmt(cp.bestHp)} HP
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-slate-300 tabular-nums">
                      {cp.l2Norm.toFixed(2)}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex flex-wrap gap-1">
                        {topFeatures(cp.featureImportance).map((f) => (
                          <span
                            key={f}
                            className="rounded bg-slate-800 px-1.5 py-0.5 font-mono text-[10px] text-slate-300"
                          >
                            {f}
                          </span>
                        ))}
                      </div>
                    </td>
                    <td className="px-5 py-3 text-right whitespace-nowrap space-x-2">
                      <Link
                        href={`/train?step=2&emblem=${cp.emblem}&load=${encodeURIComponent(cp.file)}`}
                        className="inline-block rounded-md border border-slate-700 bg-slate-800 px-2.5 py-1 text-[11px] text-slate-200 hover:bg-slate-700"
                      >
                        Continue ES
                      </Link>
                      <Link
                        href={`/train?step=3&emblem=${cp.emblem}&load=${encodeURIComponent(cp.file)}`}
                        className="inline-block rounded-md border border-violet-500/35 bg-violet-500/15 px-2.5 py-1 text-[11px] text-violet-200 hover:bg-violet-500/25"
                      >
                        Run NRPA →
                      </Link>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

export default function DashboardPage() {
  return (
    <Suspense
      fallback={
        <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-8 text-center text-sm text-slate-400">
          Loading Magic Tower Neural Dashboard...
        </div>
      }
    >
      <DashboardContent />
    </Suspense>
  );
}
