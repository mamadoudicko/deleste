// Made-up test data for working on the window in a browser, without the app.
// Development only: it is never loaded in the built app.
import type { Item, Receipt, Scan } from "@/api";

const GB = 1_000_000_000;
const MB = 1_000_000;
const now = Math.floor(Date.now() / 1000);
const day = 86_400;

const items: Item[] = [
  {
    id: "cache",
    tool: "cursor",
    kind: "cache",
    action: "delete",
    verdict: "safe",
    reason: "Cursor rebuilds its caches the next time it opens. Its logs start again.",
    title: "Cursor’s caches and logs",
    place: "~/Library/Application Support/Cursor",
    last_used: now - 2 * day,
    bytes: 1.8 * GB,
    resume: null,
    targets: [{ path: "/Users/me/Library/Application Support/Cursor/Cache" }],
  },
  {
    id: "old-extension",
    tool: "cursor",
    kind: "old_extension",
    action: "trash",
    verdict: "safe",
    reason: "Cursor runs a newer version and has marked this one as unused.",
    title: "Older version of the extension ms-python.python-2025.6.1",
    place: "~/.cursor/extensions/ms-python.python-2025.6.1",
    last_used: now - 40 * day,
    bytes: 420 * MB,
    resume: null,
    targets: [{ path: "/Users/me/.cursor/extensions/ms-python.python-2025.6.1" }],
  },
  {
    id: "app-version",
    tool: "claude_code",
    kind: "app_version",
    action: "trash",
    verdict: "ask",
    reason: "Not the version Claude Code starts. It keeps older ones to fall back on.",
    title: "Claude Code 2.1.335, an older version",
    place: "~/.local/share/claude/versions/2.1.335",
    last_used: now - 6 * day,
    bytes: 404 * MB,
    resume: null,
    targets: [{ path: "/Users/me/.local/share/claude/versions/2.1.335" }],
  },
  {
    id: "cursor-backup",
    tool: "cursor",
    kind: "cursor_backup",
    action: "trash",
    verdict: "safe",
    reason: "A stale copy that Cursor no longer updates. Your chats aren't affected.",
    title: "Old backup of Cursor’s chat database",
    place: "~/Library/Application Support/Cursor/User/globalStorage/state.vscdb.backup",
    last_used: now - 196 * day,
    bytes: 5.8 * GB,
    resume: null,
    targets: [{ path: "/Users/me/Library/Application Support/Cursor/User/globalStorage/state.vscdb.backup" }],
  },
  {
    id: "dep-1",
    tool: "claude_code",
    kind: "dependency_folder",
    action: "delete",
    verdict: "safe",
    reason: "Recreated the next time you install or build.",
    title: "node_modules in work copy “fix-login”",
    place: "~/code/shop/.claude/worktrees/fix-login/node_modules",
    last_used: now - 21 * day,
    bytes: 640 * MB,
    resume: null,
    targets: [{ path: "/Users/me/code/shop/.claude/worktrees/fix-login/node_modules" }],
  },
  {
    id: "wt-1",
    tool: "claude_code",
    kind: "worktree",
    action: "trash",
    verdict: "ask",
    reason: "It has changes that were never committed. They would go with it.",
    title: "Work copy “fix-login”",
    place: "~/code/shop/.claude/worktrees/fix-login",
    last_used: now - 21 * day,
    bytes: 910 * MB,
    resume: null,
    targets: [{ path: "/Users/me/code/shop/.claude/worktrees/fix-login" }],
  },
  {
    id: "conv-1",
    tool: "claude_code",
    kind: "conversation",
    action: "trash",
    verdict: "safe",
    reason: "Its project folder no longer exists.",
    title: "Prototype the onboarding flow",
    place: "~/code/old-prototype",
    last_used: now - 29 * day,
    bytes: 93 * MB,
    resume: null,
    targets: [{ path: "/Users/me/.claude/projects/-Users-me-code-old-prototype/1f0c.jsonl" }],
  },
  {
    id: "conv-2",
    tool: "claude_code",
    kind: "conversation",
    action: "trash",
    verdict: "ask",
    reason: "Last used 24 days ago. Its project still exists.",
    title: "Migrate the billing tables",
    place: "~/code/shop",
    last_used: now - 24 * day,
    bytes: 48 * MB,
    resume: "cd '/Users/me/code/shop' && claude --resume 77aa",
    targets: [{ path: "/Users/me/.claude/projects/-Users-me-code-shop/77aa.jsonl" }],
  },
  {
    id: "conv-3",
    tool: "claude_code",
    kind: "conversation",
    action: "trash",
    verdict: "keep",
    reason: "Open in Claude Code right now. Close it, then click Scan Again.",
    title: "Design the settings screen",
    place: "~/code/shop",
    last_used: now - 2 * day,
    bytes: 12 * MB,
    resume: null,
    targets: [{ path: "/Users/me/.claude/projects/-Users-me-code-shop/9b21.jsonl" }],
  },
];

/// Takes a few seconds, as a real scan does, so the pending state can be seen.
export async function testScan(): Promise<Scan> {
  await new Promise((done) => setTimeout(done, 3000));
  return {
    footprint: [
      { tool: "claude_code", category: "Conversations", bytes: 0.9 * GB },
      { tool: "claude_code", category: "App versions", bytes: 1.1 * GB },
      { tool: "codex", category: "Conversations", bytes: 113 * MB },
      { tool: "codex", category: "Settings, caches and other", bytes: 280 * MB },
      { tool: "cursor", category: "Chat database", bytes: 5.9 * GB },
      { tool: "cursor", category: "Old backup of the chat database", bytes: 5.8 * GB },
      { tool: "cursor", category: "Extensions", bytes: 5.2 * GB },
      { tool: "cursor", category: "Settings, caches and other", bytes: 3.9 * GB },
    ],
    items,
    disk: { total: 494 * GB, available: 15 * GB },
    scanned_at: now,
    total: 23.2 * GB,
    recoverable: 6.53 * GB,
    floor_bytes: 49 * GB,
    low: true,
    watch: false,
    permanent: true,
  };
}

export function testRemove(ids: string[], permanent: boolean): Receipt {
  const picked = items.filter((item) => ids.includes(item.id));
  const sum = (action: string) => picked.filter((item) => item.action === action).reduce((total, item) => total + item.bytes, 0);
  return {
    freed_now: sum("delete") + (permanent ? sum("trash") : 0),
    in_trash: permanent ? 0 : sum("trash"),
    removed: picked.map(({ id, title, action, bytes }) => ({ id, title, action, bytes })),
    skipped: [],
  };
}
