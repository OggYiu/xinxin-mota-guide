import fs from "node:fs";
import path from "node:path";
import type { NextRequest } from "next/server";
import { CHECKPOINTS_DIR, listCheckpoints } from "@/lib/solver";

export async function GET(request: NextRequest) {
  try {
    const file = request.nextUrl.searchParams.get("file");
    if (file) {
      const safe = file.replace(/[^a-zA-Z0-9_\-.]/g, "");
      const full = path.join(CHECKPOINTS_DIR, safe);
      if (!safe.endsWith(".json") || !fs.existsSync(full)) {
        return Response.json({ error: "Checkpoint not found" }, { status: 404 });
      }
      const raw = JSON.parse(fs.readFileSync(full, "utf8"));
      return Response.json({ file: safe, ...raw });
    }
    return Response.json({ checkpoints: listCheckpoints() });
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return Response.json({ error: msg }, { status: 500 });
  }
}
