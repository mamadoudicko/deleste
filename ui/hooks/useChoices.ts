import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "@/api";
import type { Scan } from "@/api";

interface Options {
  /// True once the footer with the amount field is on screen.
  shown: boolean;
  /// Called after the watch setting is saved, with what changed.
  onSaved: (change: Partial<Scan>) => void;
  onProblem: (problem: string) => void;
}

/// What the user chose and Deleste remembers: the low-space watch, the amount
/// to keep free, and whether removals skip the Trash. Each scan returns the saved values.
export function useChoices({ shown, onSaved, onProblem }: Options) {
  const [watch, setWatch] = useState(false);
  const [floorGb, setFloorGb] = useState("");
  // Skip the Trash. On by default; the user's choice in the review sheet is remembered.
  const [permanent, setPermanent] = useState(true);

  const load = useCallback((scan: Scan) => {
    setWatch(scan.watch);
    setPermanent(scan.permanent);
    setFloorGb(String(Math.round(scan.floor_bytes / 1e9)));
  }, []);

  function choosePermanent(on: boolean) {
    setPermanent(on);
    void api.setPermanent(on);
  }

  /// Saves the watch setting. The amount is only sent when the user changed it,
  /// so the default keeps following the size of the disk.
  async function saveWatch(enabled: boolean, amountChanged: boolean) {
    const gb = Math.min(2000, Math.max(1, Math.round(Number(floorGb)) || 1));
    setFloorGb(String(gb));
    try {
      await api.setWatch(enabled, amountChanged ? gb : null);
      onSaved({ watch: enabled, ...(amountChanged ? { floor_bytes: gb * 1e9 } : {}) });
    } catch (error) {
      onProblem(String(error));
    }
  }

  function chooseWatch(on: boolean) {
    setWatch(on);
    void saveWatch(on, false);
  }

  // The amount is saved when the browser says it changed (leaving the field,
  // Enter, the arrows), not on every key. React's onChange can't tell those apart.
  const amountField = useRef<HTMLInputElement>(null);
  const saveAmount = useRef(() => {});
  useEffect(() => {
    saveAmount.current = () => void saveWatch(watch, true);
  });
  useEffect(() => {
    const field = amountField.current;
    const changed = () => saveAmount.current();
    field?.addEventListener("change", changed);
    return () => field?.removeEventListener("change", changed);
  }, [shown]);

  return { watch, floorGb, permanent, load, chooseWatch, choosePermanent, setFloorGb, amountField };
}
