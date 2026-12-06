// The only file that talks to the Rust side. Everything the window knows
// comes through here: verdicts, reasons and sizes are decided in Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Tool = "claude_code" | "codex" | "cursor" | "open_code" | "ollama" | "lm_studio" | "hugging_face";
export type Verdict = "safe" | "ask" | "keep";
export type Kind =
  | "conversation"
  | "dependency_folder"
  | "cursor_backup"
  | "worktree"
  | "cache"
  | "old_extension"
  | "app_version"
  | "model"
  | "undo_history";
export type Action = "trash" | "delete";

export interface Item {
  id: string;
  tool: Tool;
  kind: Kind;
  action: Action;
  verdict: Verdict;
  reason: string;
  title: string;
  place: string | null;
  last_used: number | null;
  bytes: number;
  resume: string | null;
  targets: { path: string }[];
}

export interface Footprint {
  tool: Tool;
  category: string;
  bytes: number;
}

export interface Scan {
  footprint: Footprint[];
  items: Item[];
  disk: { total: number; available: number };
  scanned_at: number;
  total: number;
  recoverable: number;
  floor_bytes: number;
  low: boolean;
  watch: boolean;
  /// The user's saved choice: delete outright instead of moving to the Trash.
  permanent: boolean;
}

export interface Receipt {
  freed_now: number;
  in_trash: number;
  removed: { id: string; title: string; action: Action; bytes: number }[];
  skipped: { id: string; title: string; reason: string }[];
}

const inApp = "__TAURI_INTERNALS__" in window;

export async function scan(): Promise<Scan> {
  if (!inApp && import.meta.env.DEV)
    return (await import("./tests/fixtures")).testScan();
  return invoke<Scan>("scan");
}

/// `scannedAt` names the scan the user reviewed. If the list has changed since, nothing is removed.
/// `permanent` deletes outright instead of moving to the Trash. It is the user's explicit choice.
export async function remove(
  ids: string[],
  scannedAt: number,
  permanent: boolean,
): Promise<Receipt> {
  if (!inApp && import.meta.env.DEV)
    return (await import("./tests/fixtures")).testRemove(ids, permanent);
  return invoke<Receipt>("remove", { ids, scannedAt, permanent });
}

export async function setWatch(
  enabled: boolean,
  floorGb: number | null,
): Promise<void> {
  if (!inApp) return;
  await invoke("set_watch", { enabled, floorGb });
}

/// Remembers the choice between deleting outright and moving to the Trash.
export async function setPermanent(permanent: boolean): Promise<void> {
  if (!inApp) return;
  await invoke("set_permanent", { permanent });
}

export async function openTrash(): Promise<void> {
  if (!inApp) return;
  await invoke("open_trash");
}

export async function reveal(id: string): Promise<void> {
  if (!inApp) return;
  await invoke("reveal", { id });
}

/// Calls back when the menu bar asks for a new scan. Returns how to stop listening.
export function onRescan(run: () => void): () => void {
  if (!inApp) return () => {};
  const stop = listen("rescan", run);
  return () => void stop.then((unlisten) => unlisten());
}
