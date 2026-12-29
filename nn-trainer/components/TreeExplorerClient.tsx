"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import type { TreeSnapshot } from "@/lib/solver";

function fmt(n: number): string {
  return n.toLocaleString("en-US");
}

export function TreeExplorerClient({ tree }: { tree: TreeSnapshot }) {
  const [tab, setTab] = useState<"milestones" | "dominators">("milestones");
  const [query, setQuery] = useState("");
  const [spineFilter, setSpineFilter] = useState<
    "all" | "pruned" | "main" | "shop" | "side"
  >("all");

  const autoPrunedCount = useMemo(
    () => tree.dominators.filter((d) => d.autoPrune).length,
    [tree.dominators]
  );

  const filteredMilestones = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return tree.milestones;
    return tree.milestones.filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        m.effect.toLowerCase().includes(q) ||
        m.floor.toLowerCase().includes(q) ||
        m.blockers.some((b) => b.label.toLowerCase().includes(q))
    );
  }, [tree.milestones, query]);

  const filteredDominators = useMemo(() => {
    const q = query.trim().toLowerCase();
    return tree.dominators.filter((d) => {
      if (spineFilter === "pruned" && !d.autoPrune) return false;
      if (spineFilter === "main" && d.spine !== "main") return false;
      if (spineFilter === "shop" && d.spine !== "shop") return false;
      if (spineFilter === "side" && d.spine !== "side") return false;
      if (!q) return true;
      return (
        d.floor.toLowerCase().includes(q) ||
        d.label.toLowerCase().includes(q) ||
        d.loot.toLowerCase().includes(q)
      );
    });
  }, [tree.dominators, query, spineFilter]);

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <div className="text-xs font-mono text-sky-400">
            57-FLOOR REGION-EVENT &amp; ITEM-MILESTONE TREE
          </div>
          <h1 className="text-2xl font-bold tracking-tight text-white mt-1">
            Whole-Game Dependency &amp; Equipment Unlock Tree
          </h1>
          <p className="text-xs text-slate-400 mt-1">
            Compiled directly from Rust <code className="font-mono text-slate-300">xinxin-opt tree-json</code> in ~4 ms — shows the exact AND/OR blocker chains feeding our neural network&apos;s inputs.
          </p>
        </div>

        <Link
          href="/train?step=1"
          className="shrink-0 rounded-xl bg-emerald-500 px-4 py-2.5 text-xs font-semibold text-slate-950 hover:bg-emerald-400 transition-colors"
        >
          Train Neural Net on This Tree →
        </Link>
      </div>

      {/* Summary Strip */}
      <div className="grid gap-3 grid-cols-2 lg:grid-cols-4 font-mono">
        <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
          <div className="text-[10px] text-slate-400">RAW 2D GRID TILES</div>
          <div className="text-xl font-bold text-slate-200 mt-1">{fmt(tree.rawTiles)}</div>
        </div>
        <div className="rounded-xl border border-slate-800 bg-[#0d1424] p-4">
          <div className="text-[10px] text-slate-400">ACTIVE REGIONS / NODES</div>
          <div className="text-xl font-bold text-emerald-400 mt-1">
            {fmt(tree.activeRegions)} / {fmt(tree.activeNodes)}
          </div>
        </div>
        <div className="rounded-xl border border-amber-500/30 bg-amber-500/8 p-4">
          <div className="text-[10px] text-amber-300">ITEM MILESTONES (AND/OR)</div>
          <div className="text-xl font-bold text-amber-300 mt-1">{tree.milestones.length}</div>
        </div>
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/8 p-4">
          <div className="text-[10px] text-rose-300">AUTO-PRUNED DEAD DOORS</div>
          <div className="text-xl font-bold text-rose-300 mt-1">{autoPrunedCount}</div>
        </div>
      </div>

      {/* Tabs + Search */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-3">
        <div className="inline-flex rounded-xl border border-slate-800 bg-[#0d1424] p-1">
          <button
            type="button"
            onClick={() => setTab("milestones")}
            className={`rounded-lg px-4 py-2 text-xs font-semibold transition-colors ${
              tab === "milestones"
                ? "bg-amber-500/20 text-amber-300 border border-amber-500/40"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            Equipment &amp; Item Milestones ({tree.milestones.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("dominators")}
            className={`rounded-lg px-4 py-2 text-xs font-semibold transition-colors ${
              tab === "dominators"
                ? "bg-sky-500/20 text-sky-300 border border-sky-500/40"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            Dominator Tree Doors ({tree.dominators.length})
          </button>
        </div>

        <input
          type="search"
          placeholder={
            tab === "milestones"
              ? "Filter milestones (e.g. shield1, main12, sword)..."
              : "Filter floor, door, enemy, or loot..."
          }
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className="w-full md:w-80 rounded-xl border border-slate-700 bg-slate-950 px-3.5 py-2 text-xs text-slate-200 placeholder:text-slate-500 focus:border-emerald-500 focus:outline-none"
        />
      </div>

      {/* Tab 1: Item Milestones */}
      {tab === "milestones" && (
        <div className="grid gap-4 md:grid-cols-2">
          {filteredMilestones.map((m) => {
            const isHighlight =
              m.name.includes("shield1") || m.name.includes("shield2");
            return (
              <div
                key={m.id}
                className={`rounded-xl border p-5 space-y-3 ${
                  isHighlight
                    ? "border-amber-500/50 bg-gradient-to-br from-amber-500/12 to-[#0d1424]"
                    : "border-slate-800 bg-[#0d1424]"
                }`}
              >
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs font-bold text-slate-500">
                        #{m.id}
                      </span>
                      <span className="text-sm font-bold text-white">{m.name}</span>
                      {m.isShield && (
                        <span className="rounded bg-sky-500/15 border border-sky-500/30 px-1.5 py-0.5 text-[10px] font-mono text-sky-300">
                          SHIELD
                        </span>
                      )}
                      {m.isSword && (
                        <span className="rounded bg-rose-500/15 border border-rose-500/30 px-1.5 py-0.5 text-[10px] font-mono text-rose-300">
                          SWORD
                        </span>
                      )}
                    </div>
                    <div className="text-xs text-emerald-300 font-mono mt-1">
                      {m.effect}
                    </div>
                  </div>

                  <div className="text-right font-mono shrink-0">
                    <div className="text-xs text-slate-300">
                      {m.floor} ({m.x},{m.y})
                    </div>
                    <div className="text-[11px] text-amber-300">
                      Val ≈ {fmt(m.goldVal)}g
                    </div>
                  </div>
                </div>

                {/* Blocker chain */}
                <div className="rounded-lg border border-slate-800/90 bg-slate-950/75 p-3 space-y-1.5">
                  <div className="text-[10px] font-mono uppercase tracking-wider text-slate-500">
                    Expanded Blocker Chain ({m.blockers.length} nodes)
                  </div>
                  {m.blockers.length === 0 ? (
                    <div className="text-xs font-mono text-emerald-400">
                      Direct pickup (no local gate)
                    </div>
                  ) : (
                    <div className="flex flex-wrap items-center gap-1.5 font-mono text-[11px]">
                      {m.blockers.map((b, idx) => (
                        <span key={`${b.nid}-${idx}`} className="inline-flex items-center gap-1.5">
                          <span className="rounded-md border border-slate-700 bg-slate-900 px-2 py-0.5 text-slate-200">
                            {b.label}{" "}
                            <span className="text-slate-500">
                              {b.floor}({b.x},{b.y})
                            </span>
                          </span>
                          {idx < m.blockers.length - 1 && (
                            <span className="text-amber-400">→</span>
                          )}
                        </span>
                      ))}
                      <span className="text-emerald-400">→ ★ {m.name}</span>
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Tab 2: Dominator Tree Doors */}
      {tab === "dominators" && (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-2">
            {(
              [
                ["all", "All"],
                ["pruned", "Auto-Pruned Dead Ends"],
                ["main", "Main-Spine"],
                ["shop", "Shop-Spine"],
                ["side", "Side Branches"],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                onClick={() => setSpineFilter(k)}
                className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
                  spineFilter === k
                    ? "border-sky-500/40 bg-sky-500/15 text-sky-300"
                    : "border-slate-800 bg-[#0d1424] text-slate-400 hover:text-slate-200"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="rounded-xl border border-slate-800 bg-[#0d1424] overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-800 bg-slate-950/60 font-mono text-[11px] text-slate-400">
                  <tr>
                    <th className="px-4 py-3">Location</th>
                    <th className="px-4 py-3">Blocker</th>
                    <th className="px-4 py-3">Spine</th>
                    <th className="px-4 py-3 text-right">Subtree</th>
                    <th className="px-4 py-3">Dominated Loot</th>
                    <th className="px-4 py-3 text-right">Val / Cost</th>
                    <th className="px-4 py-3 text-right">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60 font-mono">
                  {filteredDominators.slice(0, 150).map((d) => (
                    <tr key={d.nid} className="hover:bg-slate-800/30">
                      <td className="px-4 py-2.5 text-slate-300 whitespace-nowrap">
                        {d.floor} ({d.x},{d.y})
                      </td>
                      <td className="px-4 py-2.5 text-slate-100 whitespace-nowrap">
                        {d.label}
                      </td>
                      <td className="px-4 py-2.5">
                        <span
                          className={`rounded px-1.5 py-0.5 text-[10px] border ${
                            d.spine === "main"
                              ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-300"
                              : d.spine === "shop"
                              ? "border-sky-500/30 bg-sky-500/10 text-sky-300"
                              : "border-slate-700 bg-slate-800 text-slate-400"
                          }`}
                        >
                          {d.spine}
                        </span>
                      </td>
                      <td className="px-4 py-2.5 text-right text-slate-300">
                        {d.regions}r
                      </td>
                      <td className="px-4 py-2.5 text-slate-300 max-w-xs truncate" title={d.loot}>
                        {d.loot || "—"}
                      </td>
                      <td className="px-4 py-2.5 text-right whitespace-nowrap">
                        <span className="text-emerald-300">{d.val}</span>
                        <span className="text-slate-500"> / </span>
                        <span className="text-rose-300">{d.cost}</span>
                      </td>
                      <td className="px-4 py-2.5 text-right whitespace-nowrap">
                        {d.autoPrune ? (
                          <span className="rounded bg-rose-500/15 border border-rose-500/30 px-2 py-0.5 text-[10px] text-rose-300">
                            AUTO-PRUNED
                          </span>
                        ) : d.isProgression ? (
                          <span className="rounded bg-amber-500/15 border border-amber-500/30 px-2 py-0.5 text-[10px] text-amber-300">
                            PROGRESSION
                          </span>
                        ) : (
                          <span className="text-slate-500 text-[10px]">ACTIVE</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {filteredDominators.length > 150 && (
              <div className="border-t border-slate-800 px-4 py-2.5 text-center text-[11px] font-mono text-slate-500">
                Showing first 150 of {filteredDominators.length} matching dominator nodes — refine your search filter above.
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
