import { getTreeSnapshot } from "@/lib/solver";

export async function GET() {
  try {
    const tree = getTreeSnapshot();
    return Response.json(tree);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return Response.json({ error: msg }, { status: 500 });
  }
}
