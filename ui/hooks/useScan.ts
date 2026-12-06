import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import * as api from "@/api";
import type { Scan } from "@/api";

interface Options {
  /// True while a scan must not start: the review sheet is open.
  blocked: RefObject<boolean>;
  /// Called with each new scan, before it is shown.
  onScanned: (scan: Scan) => void;
}

/// Runs the scan: once when the window opens, when asked, and when the menu bar asks.
export function useScan({ blocked, onScanned }: Options) {
  const [scan, setScan] = useState<Scan | null>(null);
  const [scanning, setScanning] = useState(false);
  const [problem, setProblem] = useState("");

  // `runScan` can be called from the menu bar at any moment, so it reads refs, not state.
  // `busy` is true from the instant a scan starts, a moment before `scanning` is shown.
  const busy = useRef(false);
  const scanned = useRef(onScanned);
  scanned.current = onScanned;

  const runScan = useCallback(async () => {
    // Never rescan under an open review sheet.
    if (busy.current || blocked.current) return;
    busy.current = true;
    setScanning(true);
    setProblem("");
    try {
      const result = await api.scan();
      setScan(result);
      scanned.current(result);
    } catch (error) {
      setProblem(String(error));
    } finally {
      busy.current = false;
      setScanning(false);
    }
  }, [blocked]);

  useEffect(() => {
    void runScan();
    return api.onRescan(() => void runScan());
  }, [runScan]);

  return { scan, setScan, scanning, busy, problem, setProblem, runScan };
}
