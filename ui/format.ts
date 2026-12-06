import type { Action, Kind, Tool } from "./api";

/// Sizes in decimal units, the way Finder shows them.
export function size(bytes: number): string {
  if (bytes >= 1e9) {
    const gb = bytes / 1e9;
    return `${gb >= 100 ? gb.toFixed(0) : gb.toFixed(1)} GB`;
  }
  if (bytes >= 1e6) return `${(bytes / 1e6).toFixed(0)} MB`;
  if (bytes >= 1e3) return `${(bytes / 1e3).toFixed(0)} KB`;
  return `${bytes} bytes`;
}

export function ago(then: number | null, now: number): string {
  if (then === null) return "unknown";
  const days = Math.floor((now - then) / 86_400);
  if (days <= 0) return "today";
  if (days === 1) return "yesterday";
  return `${days} days ago`;
}

export function count(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

export const toolName: Record<Tool, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  cursor: "Cursor",
  open_code: "OpenCode",
  ollama: "Ollama",
  lm_studio: "LM Studio",
  hugging_face: "Hugging Face",
};

/// Where each tool keeps everything of its own, for telling the user what Deleste leaves alone.
export const toolFolders: Record<Tool, string> = {
  claude_code: "~/.claude and ~/.local/share/claude",
  codex: "~/.codex",
  cursor: "~/.cursor and ~/Library/Application Support/Cursor",
  open_code: "~/.opencode, ~/.config/opencode and ~/.local/share/opencode",
  ollama: "~/.ollama",
  lm_studio: "~/.lmstudio and ~/.cache/lm-studio",
  hugging_face: "~/.cache/huggingface",
};

/// For a tool that can shrink what it keeps by itself: how, in its own words.
export const toolOwnWay: Partial<Record<Tool, string>> = {
  cursor: "To shrink its chat database, run “Developer: Delete Old Chats” from Cursor's command palette.",
  open_code: "To remove one conversation, run “opencode session delete” in the Terminal.",
  ollama: "To remove one model, run “ollama rm” followed by its name in the Terminal.",
};

/// What is lost when each kind of thing is removed. Every removal states this.
const lost: Record<Kind, string> = {
  conversation: "You won't be able to resume this conversation.",
  dependency_folder:
    "Your tools recreate it the next time you install or build in this work copy, which can take a few minutes.",
  worktree:
    "Everything in it goes, including changes that were never committed and files git ignores. Commits on its branch stay in the repository; commits on no branch are lost.",
  cache:
    "The tool rebuilds its caches the next time it opens, which makes that first start slower. Its logs are gone.",
  model: "You would have to download this model again to use it.",
  undo_history: "Changes OpenCode made in past conversations can no longer be undone from OpenCode.",
  old_extension:
    "The newer version of this extension stays installed. This older copy can only come back by reinstalling it.",
  app_version: "The version you use stays. This older copy is no longer there to fall back on.",
  cursor_backup: "It is an old copy; the chats you see in Cursor live in a different file and stay as they are.",
};

/// What removing an item does, given the user's choice between deleting and the Trash.
export function consequence(kind: Kind, action: Action, permanent: boolean): string {
  const how =
    permanent || action === "delete"
      ? "Deleted right away. It can't be put back."
      : "Goes to the Trash. You can put it back until the Trash is emptied.";
  return `${how} ${lost[kind]}`;
}
