import { getTreeSnapshot } from "@/lib/solver";
import { TreeExplorerClient } from "@/components/TreeExplorerClient";

export default function TreePage() {
  const tree = getTreeSnapshot();
  return <TreeExplorerClient tree={tree} />;
}
