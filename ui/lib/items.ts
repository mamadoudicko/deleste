// How the window orders and adds up what a scan returned. No rules here:
// verdicts, reasons and sizes are decided in Rust.
import type { Item } from "@/api";
import { toolName } from "@/format";

export type SortKey = "verdict" | "name" | "used" | "tool" | "size";
export interface Sort {
  key: SortKey;
  down: boolean;
}

export const columns: { key: SortKey; label: string; right?: boolean }[] = [
  { key: "verdict", label: "Verdict" },
  { key: "name", label: "Name" },
  { key: "used", label: "Last used" },
  { key: "tool", label: "Tool" },
  { key: "size", label: "Size", right: true },
];

/// Largest first by default.
export const defaultSort: Sort = { key: "size", down: true };

const verdictOrder = { safe: 0, ask: 1, keep: 2 };

function compare(a: Item, b: Item, key: SortKey): number {
  switch (key) {
    case "verdict":
      return verdictOrder[a.verdict] - verdictOrder[b.verdict];
    case "name":
      return a.title.localeCompare(b.title);
    case "used":
      return (a.last_used ?? 0) - (b.last_used ?? 0);
    case "tool":
      return toolName[a.tool].localeCompare(toolName[b.tool]);
    case "size":
      return a.bytes - b.bytes;
  }
}

export function sortItems(items: Item[], sort: Sort): Item[] {
  return [...items].sort((a, b) => {
    const order = compare(a, b, sort.key) * (sort.down ? -1 : 1);
    // Ties fall back to largest first.
    return order || b.bytes - a.bytes;
  });
}

/// Clicking the active column reverses it. A first click on Size or Last used
/// shows the largest or most recent first.
export function nextSort(sort: Sort, key: SortKey): Sort {
  return sort.key === key ? { key, down: !sort.down } : { key, down: key === "size" || key === "used" };
}

/// A folder inside a work copy that is also in the list goes with it: count and remove it once.
export function once(list: Item[]): Item[] {
  const copies = list.filter((item) => item.kind === "worktree").map((item) => item.targets[0].path + "/");
  return list.filter((item) => !item.targets.every((target) => copies.some((copy) => target.path.startsWith(copy))));
}

export const sum = (list: Item[]) => list.reduce((total, item) => total + item.bytes, 0);
