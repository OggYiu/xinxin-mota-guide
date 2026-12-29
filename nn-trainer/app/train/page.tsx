import { Suspense } from "react";
import { connection } from "next/server";
import { getSystemStatus, listCheckpoints } from "@/lib/solver";
import { TrainLabClient } from "@/components/TrainLabClient";

async function TrainLabLoader() {
  await connection();
  const checkpoints = listCheckpoints();
  const status = getSystemStatus();
  return (
    <TrainLabClient
      initialCheckpoints={checkpoints}
      maxCores={status.cpuCores}
    />
  );
}

export default function TrainPage() {
  return (
    <Suspense
      fallback={
        <div className="rounded-2xl border border-slate-800 bg-[#0d1424] p-8 text-center text-sm text-slate-400">
          Loading Neural Training Lab...
        </div>
      }
    >
      <TrainLabLoader />
    </Suspense>
  );
}
