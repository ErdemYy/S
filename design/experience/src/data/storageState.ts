// Shared demo storage state: the tree can be changed by the (demo) cleanup; every screen that shows
// free space reads it from here so values never disagree. Nothing touches the real file system.
import { makeTree, DISK, type FNode } from "./world";

let tree: FNode = makeTree();
let freedMB = 0;
const ls = new Set<() => void>();

export const storage = {
  tree: () => tree,
  freeMB: () => DISK.C.freeMB + freedMB,
  usedMB: () => tree.size,
  freedMB: () => freedMB,
  /** Remove nodes (demo only); folder sizes are recomputed up to the root. */
  remove(ids: string[]) {
    const kill = new Set(ids); let removed = 0;
    const walk = (n: FNode): number => {
      if (!n.children) return n.size;
      n.children = n.children.filter((c) => { if (kill.has(c.id)) { removed += c.size; return false; } return true; });
      n.size = n.children.reduce((a, c) => a + walk(c), 0); return n.size;
    };
    walk(tree); freedMB += removed; ls.forEach((l) => l()); return removed;
  },
  reset() { tree = makeTree(); freedMB = 0; ls.forEach((l) => l()); },
  subscribe(l: () => void) { ls.add(l); return () => ls.delete(l); },
};
