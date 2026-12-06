import { useCallback, useMemo, useState } from "react";
import type { Item } from "@/api";
import { defaultSort, nextSort, sortItems, type Sort, type SortKey } from "@/lib/items";

/// The list as the user sees it: its order and which items are ticked.
export function useSelection(scanned: Item[] | undefined) {
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [sort, setSort] = useState<Sort>(defaultSort);

  const items = useMemo(() => sortItems(scanned ?? [], sort), [scanned, sort]);
  // Keep items can't be selected, whatever `selected` holds.
  const selectable = items.filter((item) => item.verdict !== "keep");
  const undecided = items.filter((item) => item.verdict === "ask");
  const picked = selectable.filter((item) => selected[item.id]);

  /// After a scan: Safe items start selected. Ask items wait for the user.
  const reset = useCallback((fresh: Item[]) => {
    setSelected(Object.fromEntries(fresh.filter((item) => item.verdict === "safe").map((item) => [item.id, true])));
  }, []);

  const select = (id: string, on: boolean) => setSelected((was) => ({ ...was, [id]: on }));
  const selectAll = (on: boolean) => setSelected(Object.fromEntries(selectable.map((item) => [item.id, on])));
  const sortBy = (key: SortKey) => setSort((was) => nextSort(was, key));

  return { items, selectable, undecided, picked, selected, sort, reset, select, selectAll, sortBy };
}
