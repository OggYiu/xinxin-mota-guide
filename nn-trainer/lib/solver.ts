import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFileSync } from "node:child_process";

export const REPO_ROOT = path.resolve(process.cwd(), "..");
export const SOLVER_DIR = path.join(REPO_ROOT, "solver-rs");
export const SOLVER_BIN = path.join(
  SOLVER_DIR,
  "target",
  "release",
  process.platform === "win32" ? "xinxin-opt.exe" : "xinxin-opt"
);
export const DATA_DIR = path.join(REPO_ROOT, "data");
export const CHECKPOINTS_DIR = path.join(process.cwd(), "checkpoints");
export const TRAINED_ROUTES_DIR = path.join(process.cwd(), "trained-routes");

export interface CheckpointMeta {
  file: string;
  emblem: string;
  bestHp: number;
  paramCount: number;
  l2Norm: number;
  featureImportance: number[];
  updatedAt: string;
}

export interface EmblemRecord {
  key: "sage" | "brave" | "tyrant";
  name: string;
  ending: string;
  hp: number;
  lv: number;
  atk: number;
  def: number;
  agi: number;
  actions: number;
  steps: number;
  h5routeChars: number;
}

export interface TreeSnapshot {
  rawTiles: number;
  activeRegions: number;
  prunedRegions: number;
  activeNodes: number;
  prunedNodes: number;
  milestones: Array<{
    id: number;
    name: string;
    effect: string;
    floor: string;
    x: number;
    y: number;
    goldVal: number;
    isShield: boolean;
    isSword: boolean;
    blockers: Array<{
      nid: number;
      floor: string;
      x: number;
      y: number;
      label: string;
    }>;
  }>;
  dominators: Array<{
    nid: number;
    label: string;
    floor: string;
    x: number;
    y: number;
    spine: "shop" | "main" | "side";
    regions: number;
    loot: string;
    val: number;
    cost: number;
    autoPrune: boolean;
    isProgression: boolean;
  }>;
}

let cachedTree: TreeSnapshot | null = null;

export function getTreeSnapshot(): TreeSnapshot {
  if (cachedTree) return cachedTree;
  const out = execFileSync(SOLVER_BIN, ["tree-json"], {
    cwd: SOLVER_DIR,
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  });
  cachedTree = JSON.parse(out) as TreeSnapshot;
  return cachedTree;
}

export function getEmblemRecords(): EmblemRecord[] {
  const specs: Array<{
    key: "sage" | "brave" | "tyrant";
    name: string;
    guideFile: string;
    routeFile: string;
    h5File: string;
  }> = [
    {
      key: "sage",
      name: "贤者之证 (Sage)",
      guideFile: "guide_steps.json",
      routeFile: "route_optimal.json",
      h5File: "route_optimal.h5route",
    },
    {
      key: "brave",
      name: "勇者之证 (Brave)",
      guideFile: "guide_brave.json",
      routeFile: "route_brave.json",
      h5File: "route_brave.h5route",
    },
    {
      key: "tyrant",
      name: "霸者之证 (Tyrant)",
      guideFile: "guide_tyrant.json",
      routeFile: "route_tyrant.json",
      h5File: "route_tyrant.h5route",
    },
  ];

  const out: EmblemRecord[] = [];
  for (const s of specs) {
    const gp = path.join(DATA_DIR, s.guideFile);
    const rp = path.join(DATA_DIR, s.routeFile);
    const hp = path.join(DATA_DIR, s.h5File);
    if (!fs.existsSync(gp)) continue;
    const g = JSON.parse(fs.readFileSync(gp, "utf8"));
    const lastStep = g.steps[g.steps.length - 1];
    const st = lastStep[11] as number[];
    const actions = fs.existsSync(rp)
      ? (JSON.parse(fs.readFileSync(rp, "utf8")) as unknown[]).length
      : (g.meta?.totalActions ?? 0);
    const h5chars = fs.existsSync(hp)
      ? fs.readFileSync(hp, "utf8").trim().length
      : (g.meta?.h5routeChars ?? 0);
    out.push({
      key: s.key,
      name: s.name,
      ending: g.meta?.ending || `${s.name}（最高血量）`,
      hp: st[0],
      lv: st[1],
      atk: st[2],
      def: st[3],
      agi: st[4],
      actions,
      steps: g.steps.length,
      h5routeChars: h5chars,
    });
  }
  return out;
}

export function listCheckpoints(): CheckpointMeta[] {
  if (!fs.existsSync(CHECKPOINTS_DIR)) return [];
  const files = fs
    .readdirSync(CHECKPOINTS_DIR)
    .filter((f) => f.endsWith(".json"));
  const list: CheckpointMeta[] = [];
  for (const file of files) {
    try {
      const full = path.join(CHECKPOINTS_DIR, file);
      const stat = fs.statSync(full);
      const raw = JSON.parse(fs.readFileSync(full, "utf8"));
      list.push({
        file,
        emblem: raw.emblem || "brave",
        bestHp: Number(raw.bestHp || 0),
        paramCount: Number(raw.paramCount || 677),
        l2Norm: Number(raw.l2Norm || 0),
        featureImportance: Array.isArray(raw.featureImportance)
          ? raw.featureImportance
          : [],
        updatedAt: stat.mtime.toISOString(),
      });
    } catch {
      // ignore malformed file
    }
  }
  list.sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  return list;
}

export function getSystemStatus() {
  return {
    solverReady: fs.existsSync(SOLVER_BIN),
    solverBin: SOLVER_BIN,
    cpuCores: os.cpus().length,
    platform: `${os.platform()} ${os.arch()}`,
    paramCount: 677,
    architecture: {
      nodeMlp: "16 → 24 (tanh) → 1 (433 weights)",
      econMlp: "10 → 16 (tanh) → 4 (244 weights)",
      mcPolicy: "NRPA Level-2 Softmax Policy (9,216 slots)",
    },
  };
}
