import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { spawn, execFileSync } from "node:child_process";
import type { NextRequest } from "next/server";
import {
  CHECKPOINTS_DIR,
  SOLVER_BIN,
  SOLVER_DIR,
  TRAINED_ROUTES_DIR,
} from "@/lib/solver";

function sanitizeName(raw: string | null, fallback: string): string {
  const cleaned = (raw || "").replace(/[^a-zA-Z0-9_\-.]/g, "");
  if (!cleaned) return fallback;
  return cleaned.endsWith(".json") ? cleaned : `${cleaned}.json`;
}

export async function GET(request: NextRequest) {
  const sp = request.nextUrl.searchParams;
  const rawEmb = sp.get("emblem");
  const emblem = rawEmb === "sage" ? "sage" : rawEmb === "tyrant" ? "tyrant" : "brave";
  const esGens = Math.max(0, Math.min(200, Number(sp.get("esGens") ?? 40) || 0));
  const nrpaIters = Math.max(0, Math.min(28, Number(sp.get("nrpaIters") ?? 0) || 0));
  const sigma = Math.max(0.02, Math.min(1.0, Number(sp.get("sigma") ?? 0.22) || 0.22));
  const lr = Math.max(0.002, Math.min(0.3, Number(sp.get("lr") ?? 0.045) || 0.045));
  const maxCores = os.cpus().length;
  const threads = Math.max(1, Math.min(maxCores, Number(sp.get("threads") ?? maxCores) || maxCores));
  const loadFile = sp.get("loadCheckpoint");
  const stamp = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
  const saveFile = sanitizeName(sp.get("saveName"), `${emblem}_${stamp}.json`);
  const routeFile = saveFile.replace(/\.json$/, "_route.json");

  fs.mkdirSync(CHECKPOINTS_DIR, { recursive: true });
  fs.mkdirSync(TRAINED_ROUTES_DIR, { recursive: true });

  const saveWeightsPath = path.join(CHECKPOINTS_DIR, saveFile);
  const outRoutePath = path.join(TRAINED_ROUTES_DIR, routeFile);

  const args = [
    "neural-mc",
    emblem,
    "--es-gens",
    String(esGens),
    "--nrpa-iters",
    String(nrpaIters),
    "--sigma",
    sigma.toFixed(4),
    "--lr",
    lr.toFixed(4),
    "--threads",
    String(threads),
    "--jsonl",
    "--save-weights",
    saveWeightsPath,
    "--out",
    outRoutePath,
  ];

  if (loadFile) {
    const safeLoad = sanitizeName(loadFile, "");
    const loadPath = path.join(CHECKPOINTS_DIR, safeLoad);
    if (safeLoad && fs.existsSync(loadPath)) {
      args.push("--load-weights", loadPath);
    }
  }

  const encoder = new TextEncoder();

  const stream = new ReadableStream({
    start(controller) {
      const send = (obj: unknown) => {
        try {
          controller.enqueue(encoder.encode(`data: ${JSON.stringify(obj)}\n\n`));
        } catch {
          // stream already closed
        }
      };

      send({
        type: "meta",
        emblem,
        esGens,
        nrpaIters,
        sigma,
        lr,
        threads,
        saveFile,
        routeFile,
      });

      const child = spawn(SOLVER_BIN, args, {
        cwd: SOLVER_DIR,
        stdio: ["ignore", "pipe", "pipe"],
      });

      let buf = "";
      child.stdout.on("data", (chunk: Buffer) => {
        buf += chunk.toString("utf8");
        const lines = buf.split(/\r?\n/);
        buf = lines.pop() ?? "";
        for (const line of lines) {
          const trimmed = line.trim();
          if (!trimmed) continue;
          try {
            send(JSON.parse(trimmed));
          } catch {
            send({ type: "log", text: trimmed });
          }
        }
      });

      child.stderr.on("data", (chunk: Buffer) => {
        const text = chunk.toString("utf8").trim();
        if (text) send({ type: "stderr", text });
      });

      child.on("close", (code) => {
        if (buf.trim()) {
          try {
            send(JSON.parse(buf.trim()));
          } catch {
            send({ type: "log", text: buf.trim() });
          }
        }
        // Instantly run exact 0-HP Rust verification on the materialized route!
        if (code === 0 && fs.existsSync(outRoutePath)) {
          try {
            const verOut = execFileSync(SOLVER_BIN, ["verify", outRoutePath], {
              cwd: SOLVER_DIR,
              encoding: "utf8",
            }).trim();
            send({
              type: "verified",
              ok: verOut.startsWith("VERIFY OK"),
              summary: verOut,
              checkpointFile: saveFile,
              routeFile,
            });
          } catch (ve) {
            send({
              type: "verified",
              ok: false,
              summary: ve instanceof Error ? ve.message : String(ve),
            });
          }
        }
        send({ type: "stream_end", exitCode: code ?? 0, checkpointFile: saveFile });
        try {
          controller.close();
        } catch {
          // already closed
        }
      });

      request.signal.addEventListener("abort", () => {
        if (!child.killed) child.kill();
      });
    },
  });

  return new Response(stream, {
    headers: {
      "Content-Type": "text/event-stream; charset=utf-8",
      "Cache-Control": "no-cache, no-transform",
      Connection: "keep-alive",
    },
  });
}
