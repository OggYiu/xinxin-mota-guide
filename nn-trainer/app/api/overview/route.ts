import { connection } from "next/server";
import {
  getEmblemRecords,
  getSystemStatus,
  getTreeSnapshot,
  listCheckpoints,
} from "@/lib/solver";

export async function GET() {
  await connection();
  try {
    const status = getSystemStatus();
    const records = getEmblemRecords();
    const checkpoints = listCheckpoints();
    const tree = status.solverReady ? getTreeSnapshot() : null;

    return Response.json({
      status,
      records,
      checkpoints,
      graphSummary: tree
        ? {
            rawTiles: tree.rawTiles,
            activeRegions: tree.activeRegions,
            prunedRegions: tree.prunedRegions,
            activeNodes: tree.activeNodes,
            prunedNodes: tree.prunedNodes,
            milestoneCount: tree.milestones.length,
            autoPrunedDoors: tree.dominators.filter((d) => d.autoPrune).length,
          }
        : null,
    });
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return Response.json({ error: msg }, { status: 500 });
  }
}
