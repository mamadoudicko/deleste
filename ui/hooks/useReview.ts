import { type RefObject, useRef, useState } from "react";
import * as api from "@/api";
import type { Item, Receipt } from "@/api";

interface Options {
  /// Kept true while the sheet is open, so nothing rescans under it.
  isOpen: RefObject<boolean>;
  permanent: boolean;
  /// Called when the sheet closes after a removal ran.
  onDone: () => void;
  onProblem: (problem: string) => void;
}

/// The review sheet: what is about to be removed, the removal, and what happened.
export function useReview({ isOpen, permanent, onDone, onProblem }: Options) {
  const [open, setOpen] = useState(false);
  // What the sheet shows and what gets removed: a copy taken when the sheet
  // opens, so it can't change under the user.
  const [reviewing, setReviewing] = useState<{ items: Item[]; scannedAt: number }>({ items: [], scannedAt: 0 });
  const [removing, setRemoving] = useState(false);
  const [receipt, setReceipt] = useState<Receipt | null>(null);

  function show(on: boolean) {
    isOpen.current = on;
    setOpen(on);
  }

  /// Opens the sheet for these items, as found by the scan made at `scannedAt`.
  function start(items: Item[], scannedAt: number) {
    setReviewing({ items, scannedAt });
    setReceipt(null);
    show(true);
  }

  // One removal at a time, and only from an open sheet.
  const running = useRef(false);

  async function confirm() {
    if (running.current || !isOpen.current) return;
    running.current = true;
    setRemoving(true);
    try {
      setReceipt(
        await api.remove(
          reviewing.items.map((item) => item.id),
          reviewing.scannedAt,
          permanent,
        ),
      );
    } catch (error) {
      onProblem(String(error));
      show(false);
    } finally {
      running.current = false;
      setRemoving(false);
    }
  }

  function close() {
    const done = receipt !== null;
    show(false);
    setReceipt(null);
    if (done) onDone();
  }

  return { open, items: reviewing.items, removing, receipt, start, confirm, close };
}
