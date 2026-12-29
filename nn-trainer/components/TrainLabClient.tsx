"use client";

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSearchParams } from "next/navigation";
import Link from "next/link";
import type { CheckpointMeta } from "@/lib/solver";

const DEFAULT_FEATURES = [
  { key: "log_live_dmg", group: "Combat", desc: "Log-scaled live Markov combat HP loss for this node" },
  { key: "hp_risk_ratio", group: "Combat", desc: "Fraction of hero's current HP lost by taking this action" },
  { key: "combat_roi", group: "Combat", desc: "Immediate Gold + EXP gain normalized by combat damage" },
  { key: "dom_subtree_loot", group: "Dominator Tree", desc: "Total gold-equivalent value locked behind this single-blocker subtree" },
  { key: "dom_net_door_roi", group: "Dominator Tree", desc: "Net profit (subtree loot minus door key cost) behind this door" },
  { key: "on_main_spine", group: "Topology", desc: "Whether opening this node advances the 57-floor Main Spine" },
  { key: "on_shop_spine", group: "Topology", desc: "Whether this node unlocks a Gold/EXP/Key shop floor" },
  { key: "is_door", group: "Node Type", desc: "Binary indicator: Yellow / Blue / Red / Special door" },
  { key: "is_enemy", group: "Node Type", desc: "Binary indicator: Monster guarding region frontier" },
  { key: "is_poison_or_weak", group: "Combat", desc: "Status debuff penalty (Poison / Weak) before cure" },
  { key: "milestone_value", group: "Item Milestone", desc: "Gold-equivalent value of an equipment milestone (e.g. #560 shield1, sword3..5) unlocked by this blocker!" },
  { key: "milestone_rem_dmg", group: "Item Milestone", desc: "Remaining total HP damage across the AND-gate blocker chain to reach that milestone!" },
  { key: "phase_progress", group: "Hero State", desc: "Progression across tower phases (Phase 1 → Vampire endgame)" },
  { key: "hero_hp_norm", group: "Hero State", desc: "Normalized log hero HP buffer" },
  { key: "atk_def_ratio", group: "Hero State", desc: "Hero Attack / Defense balance ratio (critical for Brave vs Tyrant)" },
  { key: "has_redkey_surplus", group: "Hero State", desc: "Whether hero holds spare Red Keys (enables early shield1 rush)" },
];

interface EsPoint {
  gen: number;
  totalGens: number;
  elapsed: number;
  bestHp: number;
  genBestHp: number;
  meanWinHp: number;
  winRate: number;
  gamesPerSec: number;
  l2Norm: number;
  featImp: number[];
}

interface NrpaBreakthrough {
  elapsed: number;
  rollouts: number;
  wins: number;
  bestHp: number;
  lv: number;
  atk: number;
  def: number;
  agi: number;
  vampDmg: number;
}

interface NrpaSummary {
  elapsed: number;
  rollouts: number;
  wins: number;
  winRate: number;
  rolloutsPerSec: number;
  bestHp: number;
}

interface DoneSummary {
  won: boolean;
  gridHp: number;
  graphHp: number;
  lv?: number;
  atk?: number;
  ac?: number;
  def?: number;
  dc?: number;
  agi?: number;
  money?: number;
  exp?: number;
  actions?: number;
  matMs?: number;
  totalSecs: number;
  weightsSaved?: boolean;
  routeSaved?: boolean;
}

interface VerifySummary {
  ok: boolean;
  summary: string;
  checkpointFile?: string;
  routeFile?: string;
}

function fmt(n: number): string {
  return Math.round(n).toLocaleString("en-US");
}

function LearningCurveSvg({
  points,
  baseHp,
}: {
  points: EsPoint[];
  baseHp: number | null;
}) {
  const W = 720;
  const H = 250;
  const padL = 82;
  const padR = 18;
  const padT = 18;
  const padB = 34;

  const valid = points.filter((p) => p.bestHp > -400_000);
  if (valid.length === 0) {
    return (
      <div className="flex h-[250px] items-center justify-center rounded-xl border border-dashed border-slate-800 bg-slate-950/60 text-xs text-slate-500">
        Start Step 2 OpenAI-ES training to watch the live Neural Policy learning curve evolve generation by generation.
      </div>
    );
  }

  const allVals: number[] = [];
  for (const p of valid) {
    if (p.bestHp > -100_000) allVals.push(p.bestHp);
    if (p.genBestHp > -100_000) allVals.push(p.genBestHp);
    if (p.meanWinHp > 0) allVals.push(p.meanWinHp);
  }
  if (baseHp !== null && baseHp > -100_000) allVals.push(baseHp);

  const rawMin = allVals.length > 0 ? Math.min(...allVals) : 0;
  const rawMax = allVals.length > 0 ? Math.max(...allVals) : 100_000;
  const span = Math.max(2000, rawMax - rawMin);
  const yMin = rawMin - span * 0.1;
  const yMax = rawMax + span * 0.1;
  const maxGen = Math.max(valid[valid.length - 1].totalGens || 1, valid.length);

  const xOf = (gen: number) =>
    padL + ((gen - 1) / Math.max(1, maxGen - 1)) * (W - padL - padR);
  const yOf = (val: number) =>
    padT + (1 - (val - yMin) / Math.max(1, yMax - yMin)) * (H - padT - padB);

  const bestPath = valid
    .map((p, i) => `${i === 0 ? "M" : "L"}${xOf(p.gen).toFixed(1)},${yOf(p.bestHp).toFixed(1)}`)
    .join(" ");
  const bestArea = `${bestPath} L${xOf(valid[valid.length - 1].gen).toFixed(1)},${(H - padB).toFixed(1)} L${xOf(valid[0].gen).toFixed(1)},${(H - padB).toFixed(1)} Z`;

  const genBestPath = valid
    .filter((p) => p.genBestHp > -100_000)
    .map((p, i) => `${i === 0 ? "M" : "L"}${xOf(p.gen).toFixed(1)},${yOf(p.genBestHp).toFixed(1)}`)
    .join(" ");

  const meanWinPts = valid.filter((p) => p.meanWinHp > 0);
  const meanWinPath = meanWinPts
    .map((p, i) => `${i === 0 ? "M" : "L"}${xOf(p.gen).toFixed(1)},${yOf(p.meanWinHp).toFixed(1)}`)
    .join(" ");

  const ticks = [0, 0.25, 0.5, 0.75, 1].map((t) => yMin + t * (yMax - yMin));
  const last = valid[valid.length - 1];

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/75 p-3">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2 px-1 text-[11px]">
        <div className="font-semibold text-slate-200">Live OpenAI-ES Learning Curve (Graph HP)</div>
        <div className="flex flex-wrap items-center gap-3 font-mono text-[10px]">
          <span className="flex items-center gap-1.5 text-emerald-300">
            <span className="h-2 w-2 rounded-full bg-emerald-400" />
            Champion Best HP
          </span>
          <span className="flex items-center gap-1.5 text-sky-300">
            <span className="h-2 w-2 rounded-full bg-sky-400" />
            Gen Best HP
          </span>
          <span className="flex items-center gap-1.5 text-amber-300">
            <span className="h-2 w-2 rounded-full bg-amber-400" />
            Mean Win HP
          </span>
          {baseHp !== null && baseHp > -100_000 && (
            <span className="flex items-center gap-1.5 text-slate-400">
              <span className="h-0.5 w-3 bg-slate-500" />
              Baseline ({fmt(baseHp)})
            </span>
          )}
        </div>
      </div>

      <svg viewBox={`0 0 ${W} ${H}`} className="w-full h-auto overflow-visible">
        <defs>
          <linearGradient id="champFill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#10b981" stopOpacity="0.28" />
            <stop offset="100%" stopColor="#10b981" stopOpacity="0.01" />
          </linearGradient>
        </defs>

        {ticks.map((tv, idx) => {
          const y = yOf(tv);
          return (
            <g key={idx}>
              <line x1={padL} x2={W - padR} y1={y} y2={y} stroke="#1e293b" strokeWidth="1" />
              <text
                x={padL - 8}
                y={y + 3}
                textAnchor="end"
                fill="#64748b"
                fontSize="10"
                fontFamily="monospace"
              >
                {fmt(tv)}
              </text>
            </g>
          );
        })}

        {baseHp !== null && baseHp > -100_000 && (
          <line
            x1={padL}
            x2={W - padR}
            y1={yOf(baseHp)}
            y2={yOf(baseHp)}
            stroke="#64748b"
            strokeDasharray="4 4"
            strokeWidth="1.2"
          />
        )}

        <path d={bestArea} fill="url(#champFill)" />
        {meanWinPath && (
          <path
            d={meanWinPath}
            fill="none"
            stroke="#f59e0b"
            strokeWidth="1.5"
            strokeDasharray="4 3"
            opacity="0.85"
          />
        )}
        {genBestPath && (
          <path d={genBestPath} fill="none" stroke="#38bdf8" strokeWidth="1.5" opacity="0.75" />
        )}
        <path d={bestPath} fill="none" stroke="#10b981" strokeWidth="2.5" />

        <circle
          cx={xOf(last.gen)}
          cy={yOf(last.bestHp)}
          r="4.5"
          fill="#10b981"
          stroke="#052e16"
          strokeWidth="2"
        />

        <text
          x={padL}
          y={H - 8}
          fill="#64748b"
          fontSize="10"
          fontFamily="monospace"
        >
          Gen 1
        </text>
        <text
          x={(padL + W - padR) / 2}
          y={H - 8}
          textAnchor="middle"
          fill="#64748b"
          fontSize="10"
          fontFamily="monospace"
        >
          OpenAI-ES Generation ({last.gen}/{maxGen})
        </text>
        <text
          x={W - padR}
          y={H - 8}
          textAnchor="end"
          fill="#64748b"
          fontSize="10"
          fontFamily="monospace"
        >
          Gen {maxGen}
        </text>
      </svg>
    </div>
  );
}

function ArchitectureSvg() {
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4 overflow-x-auto">
      <svg viewBox="0 0 820 215" className="w-full min-w-[640px] h-auto">
        {/* Stage 1: Graph */}
        <rect x="10" y="25" width="165" height="165" rx="12" fill="#0f172a" stroke="#334155" />
        <text x="92" y="50" textAnchor="middle" fill="#38bdf8" fontSize="12" fontWeight="bold" fontFamily="monospace">
          57-Floor Graph
        </text>
        <text x="92" y="74" textAnchor="middle" fill="#cbd5e1" fontSize="10.5">
          577 Active Regions
        </text>
        <text x="92" y="94" textAnchor="middle" fill="#cbd5e1" fontSize="10.5">
          1,186 Event Nodes
        </text>
        <text x="92" y="114" textAnchor="middle" fill="#fbbf24" fontSize="10.5">
          16 Item Milestones
        </text>
        <text x="92" y="134" textAnchor="middle" fill="#94a3b8" fontSize="9.5">
          (AND/OR Blocker Chains)
        </text>
        <text x="92" y="160" textAnchor="middle" fill="#64748b" fontSize="9.5" fontFamily="monospace">
          16 frontier features
        </text>
        <text x="92" y="175" textAnchor="middle" fill="#64748b" fontSize="9.5" fontFamily="monospace">
          + 10 economy features
        </text>

        {/* Arrows to MLPs */}
        <line x1="175" y1="75" x2="225" y2="62" stroke="#10b981" strokeWidth="2" />
        <line x1="175" y1="145" x2="225" y2="152" stroke="#38bdf8" strokeWidth="2" />

        {/* NodeMLP */}
        <rect x="225" y="18" width="215" height="86" rx="12" fill="#052e16" fillOpacity="0.45" stroke="#10b981" />
        <text x="332" y="40" textAnchor="middle" fill="#34d399" fontSize="12" fontWeight="bold" fontFamily="monospace">
          NodeMLP (433 weights)
        </text>
        <text x="332" y="61" textAnchor="middle" fill="#e2e8f0" fontSize="11" fontFamily="monospace">
          16 → 24 (tanh) → 1
        </text>
        <text x="332" y="81" textAnchor="middle" fill="#94a3b8" fontSize="10">
          Learned priority delta per frontier node
        </text>
        <text x="332" y="96" textAnchor="middle" fill="#6ee7b7" fontSize="9.5" fontFamily="monospace">
          Zero-alloc stack inference
        </text>

        {/* EconMLP */}
        <rect x="225" y="114" width="215" height="86" rx="12" fill="#0c4a6e" fillOpacity="0.35" stroke="#38bdf8" />
        <text x="332" y="136" textAnchor="middle" fill="#7dd3fc" fontSize="12" fontWeight="bold" fontFamily="monospace">
          EconMLP (244 weights)
        </text>
        <text x="332" y="157" textAnchor="middle" fill="#e2e8f0" fontSize="11" fontFamily="monospace">
          10 → 16 (tanh) → 4
        </text>
        <text x="332" y="177" textAnchor="middle" fill="#94a3b8" fontSize="10">
          ATK/DEF bias, Shop greed, Risk, Rush
        </text>
        <text x="332" y="192" textAnchor="middle" fill="#bae6fd" fontSize="9.5" fontFamily="monospace">
          Total: 677 trainable f32 weights
        </text>

        {/* Arrows to NRPA */}
        <line x1="440" y1="62" x2="490" y2="95" stroke="#a78bfa" strokeWidth="2" />
        <line x1="440" y1="152" x2="490" y2="122" stroke="#a78bfa" strokeWidth="2" />

        {/* NRPA */}
        <rect x="490" y="34" width="160" height="148" rx="12" fill="#2e1065" fillOpacity="0.4" stroke="#8b5cf6" />
        <text x="570" y="58" textAnchor="middle" fill="#c4b5fd" fontSize="12" fontWeight="bold" fontFamily="monospace">
          Monte Carlo NRPA
        </text>
        <text x="570" y="80" textAnchor="middle" fill="#e2e8f0" fontSize="10.5">
          Level-2 Nested Rollouts
        </text>
        <text x="570" y="100" textAnchor="middle" fill="#cbd5e1" fontSize="10">
          Top-band Softmax Filter
        </text>
        <text x="570" y="120" textAnchor="middle" fill="#cbd5e1" fontSize="10">
          9,216 Policy Slots
        </text>
        <text x="570" y="142" textAnchor="middle" fill="#ddd6fe" fontSize="9.5" fontFamily="monospace">
          REINFORCE Policy Adapt
        </text>
        <text x="570" y="164" textAnchor="middle" fill="#a78bfa" fontSize="9.5" fontFamily="monospace">
          ~5k–9k rollouts/sec
        </text>

        {/* Arrow to Materializer */}
        <line x1="650" y1="108" x2="682" y2="108" stroke="#f59e0b" strokeWidth="2" />

        {/* 0-HP Grid */}
        <rect x="682" y="42" width="128" height="132" rx="12" fill="#451a03" fillOpacity="0.4" stroke="#f59e0b" />
        <text x="746" y="68" textAnchor="middle" fill="#fcd34d" fontSize="11.5" fontWeight="bold" fontFamily="monospace">
          0-HP Grid Proof
        </text>
        <text x="746" y="92" textAnchor="middle" fill="#e2e8f0" fontSize="10">
          Exact 2D Route
        </text>
        <text x="746" y="110" textAnchor="middle" fill="#cbd5e1" fontSize="10">
          ~11,000 Actions
        </text>
        <text x="746" y="128" textAnchor="middle" fill="#cbd5e1" fontSize="10">
          ~60 ms Materialize
        </text>
        <text x="746" y="154" textAnchor="middle" fill="#34d399" fontSize="10" fontWeight="bold" fontFamily="monospace">
          xinxin-opt verify
        </text>
      </svg>
    </div>
  );
}

export function TrainLabClient({
  initialCheckpoints,
  maxCores,
}: {
  initialCheckpoints: CheckpointMeta[];
  maxCores: number;
}) {
  const searchParams = useSearchParams();
  const qStep = Number(searchParams.get("step") || 1);
  const rawEmb = searchParams.get("emblem");
  const qEmblem: "sage" | "brave" | "tyrant" =
    rawEmb === "sage" ? "sage" : rawEmb === "tyrant" ? "tyrant" : "brave";
  const qLoad = searchParams.get("load") || "";

  const [step, setStep] = useState<number>(
    qStep >= 1 && qStep <= 4 ? qStep : 1
  );
  const [emblem, setEmblem] = useState<"sage" | "brave" | "tyrant">(qEmblem);
  const [checkpoints, setCheckpoints] = useState<CheckpointMeta[]>(initialCheckpoints);
  const [loadCheckpoint, setLoadCheckpoint] = useState<string>(qLoad);
  const [saveName, setSaveName] = useState<string>(`${qEmblem}_session.json`);

  // Hyperparameters
  const [esGens, setEsGens] = useState<number>(40);
  const [sigma, setSigma] = useState<number>(0.22);
  const [lr, setLr] = useState<number>(0.045);
  const [threads, setThreads] = useState<number>(maxCores);
  const [nrpaIters, setNrpaIters] = useState<number>(12);

  // Live training state
  const [running, setRunning] = useState<boolean>(false);
  const [activeMode, setActiveMode] = useState<"es" | "nrpa" | "full" | null>(null);
  const [baseHp, setBaseHp] = useState<number | null>(null);
  const [featureNames, setFeatureNames] = useState<string[]>(
    DEFAULT_FEATURES.map((f) => f.key)
  );
  const [esPoints, setEsPoints] = useState<EsPoint[]>([]);
  const [nrpaBests, setNrpaBests] = useState<NrpaBreakthrough[]>([]);
  const [nrpaSummary, setNrpaSummary] = useState<NrpaSummary | null>(null);
  const [doneSummary, setDoneSummary] = useState<DoneSummary | null>(null);
  const [verifySummary, setVerifySummary] = useState<VerifySummary | null>(null);
  const [lastSavedFile, setLastSavedFile] = useState<string | null>(null);
  const [rawLogs, setRawLogs] = useState<string[]>([]);
  const [showLogs, setShowLogs] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const esRef = useRef<EventSource | null>(null);

  const refreshCheckpoints = useCallback(async () => {
    try {
      const res = await fetch("/api/checkpoints", { cache: "no-store" });
      if (res.ok) {
        const data = await res.json();
        if (Array.isArray(data.checkpoints)) {
          setCheckpoints(data.checkpoints);
        }
      }
    } catch {
      // ignore
    }
  }, []);

  useEffect(() => {
    return () => {
      if (esRef.current) {
        esRef.current.close();
        esRef.current = null;
      }
    };
  }, []);

  // Keep saveName synced cleanly when user toggles emblem (unless custom edited)
  const handleEmblemChange = (next: "sage" | "brave" | "tyrant") => {
    setEmblem(next);
    setSaveName((prev) =>
      prev.startsWith("sage_") || prev.startsWith("brave_") || prev.startsWith("tyrant_")
        ? `${next}_${prev.split("_").slice(1).join("_")}`
        : `${next}_session.json`
    );
    // Clear loaded checkpoint if it belongs to a different emblem
    const cp = checkpoints.find((c) => c.file === loadCheckpoint);
    if (cp && cp.emblem !== next) {
      setLoadCheckpoint("");
    }
  };

  const stopRun = useCallback(() => {
    if (esRef.current) {
      esRef.current.close();
      esRef.current = null;
    }
    setRunning(false);
    setActiveMode(null);
  }, []);

  const startRun = useCallback(
    (mode: "es" | "nrpa" | "full") => {
      stopRun();
      setErrorMsg(null);
      setRunning(true);
      setActiveMode(mode);
      setBaseHp(null);
      if (mode !== "nrpa") {
        setEsPoints([]);
      }
      setNrpaBests([]);
      setNrpaSummary(null);
      setDoneSummary(null);
      setVerifySummary(null);
      setRawLogs([]);

      const runEsGens = mode === "nrpa" ? 0 : esGens;
      const runNrpaIters = mode === "es" ? 0 : nrpaIters;

      const params = new URLSearchParams({
        emblem,
        esGens: String(runEsGens),
        nrpaIters: String(runNrpaIters),
        sigma: String(sigma),
        lr: String(lr),
        threads: String(threads),
        saveName: saveName.trim() || `${emblem}_trained.json`,
      });
      if (loadCheckpoint) {
        params.set("loadCheckpoint", loadCheckpoint);
      }

      const source = new EventSource(`/api/train?${params.toString()}`);
      esRef.current = source;

      source.onmessage = (ev) => {
        setRawLogs((prev) =>
          prev.length > 250 ? [...prev.slice(-249), ev.data] : [...prev, ev.data]
        );
        try {
          const msg = JSON.parse(ev.data);
          if (msg.type === "meta") {
            if (msg.saveFile) setLastSavedFile(msg.saveFile);
          } else if (msg.type === "init") {
            setBaseHp(Number(msg.baseHp));
            if (Array.isArray(msg.features) && msg.features.length === 16) {
              setFeatureNames(msg.features);
            }
          } else if (msg.type === "es_gen") {
            setEsPoints((prev) => [...prev, msg as EsPoint]);
          } else if (msg.type === "nrpa_best") {
            setNrpaBests((prev) => [msg as NrpaBreakthrough, ...prev]);
          } else if (msg.type === "nrpa_done") {
            setNrpaSummary(msg as NrpaSummary);
          } else if (msg.type === "done") {
            setDoneSummary(msg as DoneSummary);
          } else if (msg.type === "verified") {
            setVerifySummary(msg as VerifySummary);
          } else if (msg.type === "stream_end") {
            source.close();
            esRef.current = null;
            setRunning(false);
            setActiveMode(null);
            if (msg.checkpointFile) {
              setLastSavedFile(msg.checkpointFile);
              if (mode === "es") {
                setLoadCheckpoint(msg.checkpointFile);
              }
            }
            refreshCheckpoints();
          }
        } catch {
          // ignore malformed line
        }
      };

      source.onerror = () => {
        source.close();
        esRef.current = null;
        setRunning(false);
        setActiveMode(null);
        setErrorMsg("SSE training stream closed or encountered a network error.");
      };
    },
    [
      emblem,
      esGens,
      nrpaIters,
      sigma,
      lr,
      threads,
      saveName,
      loadCheckpoint,
      stopRun,
      refreshCheckpoints,
    ]
  );

  const latestEs = esPoints.length > 0 ? esPoints[esPoints.length - 1] : null;
  const loadedCpMeta = useMemo(
    () => checkpoints.find((c) => c.file === loadCheckpoint) ?? null,
    [checkpoints, loadCheckpoint]
  );

  // Feature importance vector: prefer live latestEs, fallback to loaded checkpoint
  const featImp = useMemo(() => {
    if (latestEs?.featImp?.length === 16) return latestEs.featImp;
    if (loadedCpMeta?.featureImportance?.length === 16) {
      return loadedCpMeta.featureImportance;
    }
    return null;
  }, [latestEs, loadedCpMeta]);

  const maxFeatImp = useMemo(() => {
    if (!featImp) return 1;
    return Math.max(0.01, ...featImp);
  }, [featImp]);

  const matchingCheckpoints = useMemo(
    () => checkpoints.filter((c) => c.emblem === emblem),
    [checkpoints, emblem]
  );

  const stepsMeta = [
    { id: 1, title: "Architecture & Features", done: true },
    { id: 2, title: "Train Neural Net (OpenAI-ES)", done: esPoints.length > 0 && !running },
    { id: 3, title: "Monte Carlo NRPA", done: nrpaSummary !== null },
    { id: 4, title: "0-HP Verify & Route", done: verifySummary?.ok === true },
  ];

  return (
    <div className="space-y-6">
      {/* Header + Target Bar */}
      <div className="flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
        <div>
          <div className="flex items-center gap-2 text-xs font-mono text-emerald-400">
            <span>STEP-BY-STEP NEURAL TRAINING LAB</span>
            {running && (
              <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/40 bg-emerald-500/15 px-2.5 py-0.5 text-emerald-300">
                <span className="h-2 w-2 rounded-full bg-emerald-400 animate-ping" />
                Live Rust 24-Core SSE Streaming
              </span>
            )}
          </div>
          <h1 className="text-2xl font-bold tracking-tight text-white mt-1">
            Train a Neural Network to Play Magic Tower
          </h1>
        </div>

        {/* Emblem + Checkpoint Selector */}
        <div className="flex flex-wrap items-center gap-2.5 rounded-xl border border-slate-800 bg-[#0d1424] p-2.5">
          <div className="inline-flex rounded-lg bg-slate-950 p-1 border border-slate-800">
            <button
              type="button"
              disabled={running}
              onClick={() => handleEmblemChange("sage")}
              className={`rounded-md px-3 py-1.5 text-xs font-semibold transition-colors ${
                emblem === "sage"
                  ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              ✦ 贤者之证 Sage
            </button>
            <button
              type="button"
              disabled={running}
              onClick={() => handleEmblemChange("brave")}
              className={`rounded-md px-3 py-1.5 text-xs font-semibold transition-colors ${
                emblem === "brave"
                  ? "bg-sky-500/20 text-sky-300 border border-sky-500/40"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              ⚔️ 勇者之证 Brave
            </button>
            <button
              type="button"
              disabled={running}
              onClick={() => handleEmblemChange("tyrant")}
              className={`rounded-md px-3 py-1.5 text-xs font-semibold transition-colors ${
                emblem === "tyrant"
                  ? "bg-rose-500/20 text-rose-300 border border-rose-500/40"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              👑 霸者之证 Tyrant
            </button>
          </div>

          <select
            aria-label="Base checkpoint"
            disabled={running}
            value={loadCheckpoint}
            onChange={(e) => setLoadCheckpoint(e.target.value)}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs font-mono text-slate-200 focus:border-emerald-500 focus:outline-none"
          >
            <option value="">Init: Zero Weights (From Scratch)</option>
            {matchingCheckpoints.map((cp) => (
              <option key={cp.file} value={cp.file}>
                Load: {cp.file} ({fmt(cp.bestHp)} HP)
              </option>
            ))}
          </select>
        </div>
      </div>

      {/* Interactive 4-Step Stepper */}
      <nav aria-label="Training steps" className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
        {stepsMeta.map((s) => {
          const active = step === s.id;
          return (
            <button
              key={s.id}
              type="button"
              onClick={() => setStep(s.id)}
              className={`flex items-center justify-between rounded-xl border px-4 py-3 text-left transition-all ${
                active
                  ? "border-emerald-500/60 bg-emerald-500/12 text-white shadow-sm shadow-emerald-500/10"
                  : "border-slate-800 bg-[#0d1424] text-slate-400 hover:border-slate-700 hover:text-slate-200"
              }`}
            >
              <div className="flex items-center gap-3">
                <span
                  className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full font-mono text-xs font-bold ${
                    active
                      ? "bg-emerald-500 text-slate-950"
                      : s.done && s.id > 1
                      ? "bg-emerald-500/20 text-emerald-300 border border-emerald-500/40"
                      : "bg-slate-800 text-slate-300"
                  }`}
                >
                  {s.done && s.id > 1 ? "✓" : s.id}
                </span>
                <div>
                  <div className="text-[10px] font-mono uppercase tracking-wider text-slate-500">
                    Step {s.id}
                  </div>
                  <div className="text-xs font-semibold">{s.title}</div>
                </div>
              </div>
            </button>
          );
        })}
      </nav>

      {errorMsg && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          {errorMsg}
        </div>
      )}

      {/* ============================================================
          STEP 1: ARCHITECTURE & 16 FEATURES
      ============================================================ */}
      {step === 1 && (
        <section className="space-y-6">
          <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-6 space-y-5">
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div>
                <h2 className="text-lg font-semibold text-white">
                  Step 1 · How the Neural Network Sees All 57 Floors
                </h2>
                <p className="text-xs text-slate-400 mt-1">
                  Instead of wasting millions of steps walking tile-by-tile on a 57×13×13 grid, our Rust engine compiles the tower into a compressed Region-Event &amp; Item-Milestone Graph so the neural network makes pure strategic decisions at ~8,500 full games/second.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setStep(2)}
                className="shrink-0 rounded-xl bg-emerald-500 px-4 py-2.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400 transition-colors"
              >
                Next: Step 2 — Train Neural Net →
              </button>
            </div>

            <ArchitectureSvg />

            <div className="rounded-xl border border-amber-500/30 bg-amber-500/8 p-4 text-xs text-amber-100 leading-relaxed">
              <strong className="text-amber-300 font-semibold">
                Why the network now discovers early shield rushes (like #560 铁盾 on main12):
              </strong>{" "}
              Pass 8 expands every AND-gate (<code className="font-mono">SpecialDoor#1 → 4× redBat → shield1</code>) into explicit{" "}
              <code className="font-mono text-amber-200">milestone_value</code> and{" "}
              <code className="font-mono text-amber-200">milestone_rem_dmg</code> inputs. Every frontier node immediately tells{" "}
              <code className="font-mono">NodeMLP</code> how much equipment value it unlocks and how much damage remains along the blocker chain!{" "}
              <Link href="/tree" className="underline text-amber-300 hover:text-amber-200">
                Inspect all 16 Item Milestones in the 57-Floor Tree →
              </Link>
            </div>
          </div>

          {/* 16 Input Features Grid */}
          <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-6 space-y-4">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold text-white">
                NodeMLP 16-Dimensional Input Feature Vector
              </h3>
              <span className="font-mono text-[11px] text-slate-400">
                x[0..15] → Linear(16, 24) → tanh → Linear(24, 1)
              </span>
            </div>

            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              {DEFAULT_FEATURES.map((f, idx) => {
                const isMilestone = f.group === "Item Milestone";
                return (
                  <div
                    key={f.key}
                    className={`rounded-xl border p-3.5 space-y-1.5 ${
                      isMilestone
                        ? "border-amber-500/40 bg-amber-500/10"
                        : "border-slate-800 bg-slate-950/60"
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <span className="font-mono text-[10px] text-slate-500">
                        x[{idx}]
                      </span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-mono ${
                          isMilestone
                            ? "bg-amber-500/20 text-amber-300"
                            : "bg-slate-800 text-slate-400"
                        }`}
                      >
                        {f.group}
                      </span>
                    </div>
                    <div className="font-mono text-xs font-semibold text-slate-100">
                      {f.key}
                    </div>
                    <p className="text-[11px] text-slate-400 leading-snug">{f.desc}</p>
                  </div>
                );
              })}
            </div>
          </div>
        </section>
      )}

      {/* ============================================================
          STEP 2: LIVE 24-CORE OpenAI-ES NEURAL TRAINING
      ============================================================ */}
      {step === 2 && (
        <section className="space-y-5">
          {/* Control Panel */}
          <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-5 space-y-4">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
              <div>
                <h2 className="text-lg font-semibold text-white">
                  Step 2 · Train Neural Policy Live (24-Core Antithetic OpenAI-ES)
                </h2>
                <p className="text-xs text-slate-400">
                  Evaluates <span className="font-mono text-slate-200">{threads * 8}</span> full 57-floor neural games per generation ({fmt(esGens * threads * 8)} total games) using centered rank-normalized fitness + Adam updates.
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                {running ? (
                  <button
                    type="button"
                    onClick={stopRun}
                    className="rounded-xl border border-rose-500/50 bg-rose-500/20 px-4 py-2.5 text-xs font-semibold text-rose-200 hover:bg-rose-500/30"
                  >
                    ■ Stop Training
                  </button>
                ) : (
                  <>
                    <button
                      type="button"
                      onClick={() => startRun("es")}
                      className="rounded-xl bg-emerald-500 px-4 py-2.5 text-xs font-semibold text-slate-950 shadow-md shadow-emerald-500/20 hover:bg-emerald-400 transition-colors"
                    >
                      ▶ Run Step 2: Train Neural Net
                    </button>
                    <button
                      type="button"
                      onClick={() => startRun("full")}
                      className="rounded-xl border border-violet-500/40 bg-violet-500/15 px-4 py-2.5 text-xs font-semibold text-violet-200 hover:bg-violet-500/25 transition-colors"
                    >
                      ⚡ Run Full Pipeline (ES + NRPA)
                    </button>
                  </>
                )}
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-5 pt-2 border-t border-slate-800/80">
              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>ES Generations</span>
                  <span className="font-mono text-emerald-300 font-semibold">{esGens}</span>
                </div>
                <input
                  type="range"
                  min={10}
                  max={150}
                  step={5}
                  disabled={running}
                  value={esGens}
                  onChange={(e) => setEsGens(Number(e.target.value))}
                  className="w-full accent-emerald-500"
                />
              </label>

              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>Noise σ (Exploration)</span>
                  <span className="font-mono text-sky-300 font-semibold">{sigma.toFixed(2)}</span>
                </div>
                <input
                  type="range"
                  min={0.06}
                  max={0.45}
                  step={0.02}
                  disabled={running}
                  value={sigma}
                  onChange={(e) => setSigma(Number(e.target.value))}
                  className="w-full accent-sky-500"
                />
              </label>

              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>Adam Learning Rate</span>
                  <span className="font-mono text-sky-300 font-semibold">{lr.toFixed(3)}</span>
                </div>
                <input
                  type="range"
                  min={0.01}
                  max={0.12}
                  step={0.005}
                  disabled={running}
                  value={lr}
                  onChange={(e) => setLr(Number(e.target.value))}
                  className="w-full accent-sky-500"
                />
              </label>

              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>CPU Threads</span>
                  <span className="font-mono text-slate-200 font-semibold">{threads}</span>
                </div>
                <input
                  type="range"
                  min={1}
                  max={maxCores}
                  step={1}
                  disabled={running}
                  value={threads}
                  onChange={(e) => setThreads(Number(e.target.value))}
                  className="w-full accent-emerald-500"
                />
              </label>

              <label className="space-y-1.5 text-xs">
                <div className="text-slate-400">Save Checkpoint As</div>
                <input
                  type="text"
                  disabled={running}
                  value={saveName}
                  onChange={(e) => setSaveName(e.target.value)}
                  className="w-full rounded-lg border border-slate-700 bg-slate-950 px-2.5 py-1.5 font-mono text-xs text-slate-200 focus:border-emerald-500 focus:outline-none"
                />
              </label>
            </div>
          </div>

          {/* Live Telemetry KPIs */}
          <div className="grid gap-3 grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 font-mono">
            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">BEST GRAPH HP</div>
              <div className="text-lg font-bold text-emerald-400 tabular-nums mt-1">
                {latestEs ? fmt(latestEs.bestHp) : baseHp !== null ? fmt(baseHp) : "—"}
              </div>
              {latestEs && baseHp !== null && baseHp > -100_000 && (
                <div className="text-[10px] text-emerald-300/80">
                  {latestEs.bestHp >= baseHp ? "+" : ""}
                  {fmt(latestEs.bestHp - baseHp)} vs init
                </div>
              )}
            </div>

            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">MEAN WIN HP</div>
              <div className="text-lg font-bold text-amber-300 tabular-nums mt-1">
                {latestEs && latestEs.meanWinHp > 0 ? fmt(latestEs.meanWinHp) : "—"}
              </div>
              <div className="text-[10px] text-slate-500">Current gen avg</div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">WIN RATE</div>
              <div className="text-lg font-bold text-sky-300 tabular-nums mt-1">
                {latestEs ? `${(latestEs.winRate * 100).toFixed(1)}%` : "—"}
              </div>
              <div className="text-[10px] text-slate-500">Beat Vampire</div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">THROUGHPUT</div>
              <div className="text-lg font-bold text-slate-100 tabular-nums mt-1">
                {latestEs ? fmt(latestEs.gamesPerSec) : "—"}
              </div>
              <div className="text-[10px] text-slate-500">57F games / sec</div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">WEIGHT L2 NORM</div>
              <div className="text-lg font-bold text-violet-300 tabular-nums mt-1">
                {latestEs ? latestEs.l2Norm.toFixed(2) : "—"}
              </div>
              <div className="text-[10px] text-slate-500">677 f32 weights</div>
            </div>

            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-3.5">
              <div className="text-[10px] text-slate-400">GENERATION</div>
              <div className="text-lg font-bold text-slate-100 tabular-nums mt-1">
                {latestEs ? `${latestEs.gen}/${latestEs.totalGens}` : `0/${esGens}`}
              </div>
              <div className="text-[10px] text-slate-500">
                {latestEs ? `${latestEs.elapsed.toFixed(2)}s elapsed` : "Idle"}
              </div>
            </div>
          </div>

          {/* Learning Curve + Feature Importance */}
          <div className="grid gap-4 lg:grid-cols-12">
            <div className="lg:col-span-7">
              <LearningCurveSvg points={esPoints} baseHp={baseHp} />
            </div>

            <div className="lg:col-span-5 rounded-xl border border-slate-800 bg-slate-950/75 p-4 space-y-2.5">
              <div className="flex items-center justify-between">
                <div className="text-xs font-semibold text-slate-200">
                  Live Learned Feature Importance (Layer-1 L2)
                </div>
                <span className="font-mono text-[10px] text-slate-500">
                  {latestEs ? `Gen ${latestEs.gen}` : loadedCpMeta ? loadedCpMeta.file : "Zero Init"}
                </span>
              </div>

              <div className="space-y-1.5">
                {featureNames.map((fname, idx) => {
                  const val = featImp ? featImp[idx] ?? 0 : 0;
                  const pct = Math.min(100, (val / maxFeatImp) * 100);
                  const isMilestone = idx === 10 || idx === 11;
                  return (
                    <div key={fname} className="grid grid-cols-12 items-center gap-2 text-[11px] font-mono">
                      <div
                        className={`col-span-5 truncate ${
                          isMilestone ? "text-amber-300 font-semibold" : "text-slate-300"
                        }`}
                        title={fname}
                      >
                        {fname}
                      </div>
                      <div className="col-span-5 h-2 rounded-full bg-slate-800 overflow-hidden">
                        <div
                          className={`h-full rounded-full transition-all duration-150 ${
                            isMilestone ? "bg-amber-400" : "bg-emerald-400"
                          }`}
                          style={{ width: `${pct.toFixed(1)}%` }}
                        />
                      </div>
                      <div className="col-span-2 text-right text-[10px] text-slate-400 tabular-nums">
                        {val.toFixed(2)}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          {/* Ready for Step 3 Banner */}
          {!running && doneSummary && (
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-xl border border-emerald-500/40 bg-emerald-500/10 p-4">
              <div className="text-xs text-emerald-100 space-y-1">
                <div className="font-semibold text-emerald-300">
                  ✓ Stage Complete! Exact 0-HP Grid HP = {fmt(doneSummary.gridHp)} HP (Graph HP = {fmt(doneSummary.graphHp)} HP in {doneSummary.totalSecs.toFixed(2)}s)
                </div>
                <div className="text-slate-300 font-mono text-[11px]">
                  Saved neural checkpoint: {lastSavedFile || saveName}
                  {verifySummary?.ok ? " · xinxin-opt verify PASSED!" : ""}
                </div>
              </div>
              <div className="flex flex-wrap gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => setStep(3)}
                  className="rounded-lg bg-violet-500 px-3.5 py-2 text-xs font-semibold text-white hover:bg-violet-400"
                >
                  Next: Step 3 — Monte Carlo NRPA →
                </button>
                <button
                  type="button"
                  onClick={() => setStep(4)}
                  className="rounded-lg border border-emerald-500/40 bg-emerald-500/15 px-3.5 py-2 text-xs font-semibold text-emerald-200 hover:bg-emerald-500/25"
                >
                  Inspect 0-HP Verification →
                </button>
              </div>
            </div>
          )}
        </section>
      )}

      {/* ============================================================
          STEP 3: MONTE CARLO NRPA REFINEMENT
      ============================================================ */}
      {step === 3 && (
        <section className="space-y-5">
          <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-5 space-y-4">
            <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
              <div>
                <h2 className="text-lg font-semibold text-white">
                  Step 3 · Monte Carlo NRPA Refinement (Level-2 Rollout Adaptation)
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Starts from your trained neural checkpoint (<code className="font-mono text-violet-300">{loadCheckpoint || "Zero Init"}</code>) and runs{" "}
                  <span className="font-mono text-slate-200">
                    {nrpaIters}×{nrpaIters}×{threads} = {fmt(nrpaIters * nrpaIters * threads)}
                  </span>{" "}
                  adapted Monte Carlo rollouts across {threads} cores with top-band competitive filtering.
                </p>
              </div>
              <div className="flex flex-wrap gap-2">
                {running ? (
                  <button
                    type="button"
                    onClick={stopRun}
                    className="rounded-xl border border-rose-500/50 bg-rose-500/20 px-4 py-2.5 text-xs font-semibold text-rose-200"
                  >
                    ■ Stop NRPA
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => startRun("nrpa")}
                    className="rounded-xl bg-violet-500 px-4 py-2.5 text-xs font-semibold text-white shadow-md shadow-violet-500/20 hover:bg-violet-400 transition-colors"
                  >
                    ▶ Run Step 3: Monte Carlo NRPA
                  </button>
                )}
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-3 pt-2 border-t border-slate-800/80">
              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>NRPA Level-2 Iterations</span>
                  <span className="font-mono text-violet-300 font-semibold">
                    {nrpaIters} ({fmt(nrpaIters * nrpaIters * threads)} rollouts)
                  </span>
                </div>
                <input
                  type="range"
                  min={6}
                  max={24}
                  step={2}
                  disabled={running}
                  value={nrpaIters}
                  onChange={(e) => setNrpaIters(Number(e.target.value))}
                  className="w-full accent-violet-500"
                />
              </label>

              <label className="space-y-1.5 text-xs">
                <div className="flex justify-between text-slate-400">
                  <span>Parallel CPU Cores</span>
                  <span className="font-mono text-slate-200 font-semibold">{threads}</span>
                </div>
                <input
                  type="range"
                  min={1}
                  max={maxCores}
                  step={1}
                  disabled={running}
                  value={threads}
                  onChange={(e) => setThreads(Number(e.target.value))}
                  className="w-full accent-violet-500"
                />
              </label>

              <div className="rounded-lg border border-slate-800 bg-slate-950/70 px-3 py-2 text-xs">
                <div className="text-[10px] text-slate-500 font-mono">LOADED NEURAL PRIOR</div>
                <div className="font-mono text-violet-300 mt-0.5 truncate">
                  {loadCheckpoint || "Zero Init (select a checkpoint above!)"}
                </div>
              </div>
            </div>
          </div>

          {/* NRPA KPIs */}
          <div className="grid gap-3 grid-cols-2 sm:grid-cols-4 font-mono">
            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
              <div className="text-[10px] text-slate-400">NRPA BEST GRAPH HP</div>
              <div className="text-xl font-bold text-violet-300 tabular-nums mt-1">
                {nrpaSummary
                  ? fmt(nrpaSummary.bestHp)
                  : nrpaBests[0]
                  ? fmt(nrpaBests[0].bestHp)
                  : baseHp !== null
                  ? fmt(baseHp)
                  : "—"}
              </div>
            </div>
            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
              <div className="text-[10px] text-slate-400">MC ROLLOUTS</div>
              <div className="text-xl font-bold text-slate-100 tabular-nums mt-1">
                {nrpaSummary ? fmt(nrpaSummary.rollouts) : nrpaBests[0] ? fmt(nrpaBests[0].rollouts) : "0"}
              </div>
            </div>
            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
              <div className="text-[10px] text-slate-400">MC WIN RATE</div>
              <div className="text-xl font-bold text-emerald-400 tabular-nums mt-1">
                {nrpaSummary ? `${(nrpaSummary.winRate * 100).toFixed(1)}%` : "—"}
              </div>
            </div>
            <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
              <div className="text-[10px] text-slate-400">MC THROUGHPUT</div>
              <div className="text-xl font-bold text-sky-300 tabular-nums mt-1">
                {nrpaSummary ? `${fmt(nrpaSummary.rolloutsPerSec)}/s` : "—"}
              </div>
            </div>
          </div>

          {/* Live NRPA Breakthrough Log */}
          <div className="rounded-xl border border-slate-800 bg-[#0d1424] overflow-hidden">
            <div className="flex items-center justify-between border-b border-slate-800 px-5 py-3">
              <h3 className="text-sm font-semibold text-white">
                Monte Carlo NRPA Breakthroughs ({nrpaBests.length})
              </h3>
              {doneSummary && !running && (
                <button
                  type="button"
                  onClick={() => setStep(4)}
                  className="rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-semibold text-slate-950 hover:bg-amber-400"
                >
                  Next: Step 4 — 0-HP Grid Proof →
                </button>
              )}
            </div>

            {nrpaBests.length === 0 ? (
              <div className="p-8 text-center text-xs text-slate-500">
                {running && activeMode === "nrpa"
                  ? "Sampling adapted Monte Carlo trajectories across 24 cores..."
                  : "Click 'Run Step 3: Monte Carlo NRPA' to explore improved action sequences on top of your neural weights."}
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs font-mono">
                  <thead className="border-b border-slate-800 bg-slate-950/60 text-[11px] text-slate-400">
                    <tr>
                      <th className="px-4 py-2.5">Elapsed</th>
                      <th className="px-4 py-2.5">Rollouts</th>
                      <th className="px-4 py-2.5 text-right">New Best Graph HP</th>
                      <th className="px-4 py-2.5">LV</th>
                      <th className="px-4 py-2.5">ATK / DEF / AGI</th>
                      <th className="px-4 py-2.5 text-right">Vampire Dmg</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-800/60">
                    {nrpaBests.map((b, i) => (
                      <tr key={i} className="hover:bg-slate-800/30">
                        <td className="px-4 py-2 text-slate-400">{b.elapsed.toFixed(2)}s</td>
                        <td className="px-4 py-2 text-slate-300">{fmt(b.rollouts)}</td>
                        <td className="px-4 py-2 text-right font-bold text-emerald-300">
                          {fmt(b.bestHp)} HP
                        </td>
                        <td className="px-4 py-2 text-slate-300">{b.lv}</td>
                        <td className="px-4 py-2 text-slate-200">
                          {b.atk} / {b.def} / {b.agi}
                        </td>
                        <td className="px-4 py-2 text-right text-rose-300">
                          {fmt(b.vampDmg)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </section>
      )}

      {/* ============================================================
          STEP 4: EXACT 0-HP 2D GRID MATERIALIZATION & VERIFICATION
      ============================================================ */}
      {step === 4 && (
        <section className="space-y-5">
          <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-6 space-y-5">
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
              <div>
                <h2 className="text-lg font-semibold text-white">
                  Step 4 · Exact 0-HP 2D Grid Materialization &amp; Verification
                </h2>
                <p className="text-xs text-slate-400 mt-1">
                  Every winning abstract neural+NRPA graph plan is materialized back to exact 57-floor tile moves and verified through <code className="font-mono text-slate-300">xinxin-opt verify</code>.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setStep(2)}
                className="rounded-xl border border-slate-700 bg-slate-800 px-4 py-2 text-xs font-semibold text-slate-200 hover:bg-slate-700"
              >
                ← Back to Training
              </button>
            </div>

            {!doneSummary ? (
              <div className="rounded-xl border border-dashed border-slate-800 bg-slate-950/60 p-8 text-center text-xs text-slate-400 space-y-3">
                <div>No training run completed in this session yet.</div>
                <button
                  type="button"
                  onClick={() => {
                    setStep(2);
                  }}
                  className="rounded-lg bg-emerald-500 px-4 py-2 text-xs font-semibold text-slate-950 hover:bg-emerald-400"
                >
                  Go to Step 2 and Run Training →
                </button>
              </div>
            ) : (
              <div className="space-y-5">
                {/* Verification Status Banner */}
                <div
                  className={`rounded-xl border p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3 ${
                    verifySummary?.ok
                      ? "border-emerald-500/40 bg-emerald-500/12"
                      : "border-amber-500/40 bg-amber-500/10"
                  }`}
                >
                  <div className="space-y-1">
                    <div
                      className={`text-sm font-bold font-mono ${
                        verifySummary?.ok ? "text-emerald-300" : "text-amber-300"
                      }`}
                    >
                      {verifySummary?.ok
                        ? "✓ EXACT 0-HP VERIFICATION PASSED"
                        : doneSummary.won
                        ? "Route Materialized (Verification Pending)"
                        : "Run Did Not Win"}
                    </div>
                    {verifySummary?.summary && (
                      <div className="font-mono text-xs text-slate-200 break-all">
                        {verifySummary.summary}
                      </div>
                    )}
                  </div>
                  <span className="shrink-0 rounded-lg border border-emerald-500/30 bg-slate-950/70 px-3 py-1.5 font-mono text-xs text-emerald-300">
                    {doneSummary.matMs ? `${doneSummary.matMs.toFixed(1)} ms materialize` : `${doneSummary.totalSecs.toFixed(2)}s`}
                  </span>
                </div>

                {/* Final Stats Grid */}
                <div className="grid gap-3 grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 font-mono">
                  <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/8 p-3.5 col-span-2">
                    <div className="text-[10px] text-emerald-300">EXACT 0-HP GRID HP</div>
                    <div className="text-2xl font-bold text-white mt-1 tabular-nums">
                      {fmt(doneSummary.gridHp)} HP
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Abstract Graph HP: {fmt(doneSummary.graphHp)}
                    </div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
                    <div className="text-[10px] text-slate-400">LEVEL</div>
                    <div className="text-lg font-bold text-slate-100 mt-1">{doneSummary.lv ?? "—"}</div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
                    <div className="text-[10px] text-slate-400">ATK (AC)</div>
                    <div className="text-lg font-bold text-slate-100 mt-1">
                      {doneSummary.atk ?? "—"}
                      <span className="text-xs text-slate-400">({doneSummary.ac ?? 0})</span>
                    </div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
                    <div className="text-[10px] text-slate-400">DEF (DC)</div>
                    <div className="text-lg font-bold text-slate-100 mt-1">
                      {doneSummary.def ?? "—"}
                      <span className="text-xs text-slate-400">({doneSummary.dc ?? 0})</span>
                    </div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
                    <div className="text-[10px] text-slate-400">AGI</div>
                    <div className="text-lg font-bold text-slate-100 mt-1">{doneSummary.agi ?? "—"}</div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-3.5">
                    <div className="text-[10px] text-slate-400">2D ACTIONS</div>
                    <div className="text-lg font-bold text-sky-300 mt-1">
                      {doneSummary.actions ? fmt(doneSummary.actions) : "—"}
                    </div>
                  </div>
                </div>

                {/* Artifacts Saved */}
                <div className="grid gap-3 sm:grid-cols-2 text-xs font-mono">
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4">
                    <div className="text-[10px] text-slate-500">SAVED NEURAL CHECKPOINT</div>
                    <div className="text-emerald-300 mt-1">
                      nn-trainer/checkpoints/{verifySummary?.checkpointFile || lastSavedFile || saveName}
                    </div>
                  </div>
                  <div className="rounded-xl border border-slate-800 bg-slate-950/70 p-4">
                    <div className="text-[10px] text-slate-500">MATERIALIZED 2D ROUTE JSON</div>
                    <div className="text-sky-300 mt-1">
                      nn-trainer/trained-routes/{verifySummary?.routeFile || "—"}
                    </div>
                  </div>
                </div>
              </div>
            )}
          </div>
        </section>
      )}

      {/* Collapsible Raw JSONL Telemetry Console */}
      <div className="rounded-xl border border-slate-800 bg-[#0d1424] overflow-hidden">
        <button
          type="button"
          onClick={() => setShowLogs((v) => !v)}
          className="flex w-full items-center justify-between px-4 py-3 text-left text-xs font-mono text-slate-400 hover:text-slate-200"
        >
          <span>Raw Rust JSONL SSE Telemetry ({rawLogs.length} events)</span>
          <span>{showLogs ? "▲ Hide" : "▼ Expand"}</span>
        </button>
        {showLogs && (
          <pre className="max-h-60 overflow-auto border-t border-slate-800 bg-slate-950 p-4 font-mono text-[11px] text-slate-300 leading-relaxed">
            {rawLogs.length === 0 ? "No events streamed yet." : rawLogs.join("\n")}
          </pre>
        )}
      </div>
    </div>
  );
}
