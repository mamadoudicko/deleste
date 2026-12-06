# Deleste

Never run out of disk because of AI.

Deleste shows what your AI tools take on your disk and safely gives the space back. It is free, open source and fully local.

**Get the app**, which lives in your menu bar: [download the disk image](https://github.com/mamadoudicko/deleste/releases/latest), then see [Installation](#installation) for the first opening.

**Or add the skill to your coding agent**, with nothing else to install:

```sh
npx skills add mamadoudicko/deleste --skill deleste -g -a claude-code
```

Then ask your agent what AI tools are taking on your disk.

![Deleste's window: the AI footprint, free space, and a list of items with a verdict and a reason each](docs/screenshot.png)

- Nothing leaves your Mac. The app makes no network calls.
- Nothing is removed without your review.
- You choose each time: delete permanently, or move to the Trash so you can put things back.

## What it does

Deleste measures what Claude Code, Codex, Cursor and OpenCode store, and the models downloaded by Ollama, LM Studio and Hugging Face tools. It lists what can be removed. Each item gets a verdict and a one-line reason.

| Verdict | Meaning |
|---|---|
| Safe | Deleste has proof it is no longer needed: its tool recreates it, replaced it, or the project it belonged to is gone. Selected by default. |
| Ask | You decide. Listed, not selected. |
| Keep | In use right now, or git can't confirm it is safe. Cannot be selected until that changes. |

Deleste lists these for removal:

| Item | Action | Safe when |
|---|---|---|
| Claude Code conversations, with their side files | Deleted, or moved to the Trash if you prefer | The project folder is gone and the conversation is closed and unused for 7 days |
| Dependency and build folders inside work copies created by agents (`node_modules`, `.next`, `target`, `.venv` and similar) | Deleted | Git ignores the folder, tracks nothing in it, and the work copy is idle for 7 days |
| Cursor's old chat database backup | Deleted, or moved to the Trash if you prefer | Cursor is quit and the backup is at least 7 days older than the database |
| Cursor's caches and logs | Deleted | Cursor is quit |
| Older versions of Cursor extensions | Deleted, or moved to the Trash if you prefer | Cursor is quit, runs another version, and has marked this one as unused |
| Older versions of Claude Code's own program | Deleted, or moved to the Trash if you prefer | Never: always Ask |
| Codex conversations | Deleted, or moved to the Trash if you prefer | Never: always Ask |
| Codex's logs (`logs_*.sqlite` with their side files) | Deleted | Codex is not running |
| Codex's temporary files (`~/.codex/.tmp`) | Deleted | Never: always Ask, and Keep while Codex runs |
| Whole work copies created by agents | Deleted, or moved to the Trash if you prefer | Never: always Ask. The row says whether git found changes that were never committed. If some commits were never pushed, the row says so, and whether they sit on a branch (they stay in the repository) or on none (they would be lost). Git keeps a record of the removed folder; `git worktree prune` in the repository clears it, but only run it once no work copy of that repository is waiting in the Trash, because it forgets those too |
| OpenCode's logs | Deleted | OpenCode is not running |
| OpenCode's undo snapshots | Deleted, or moved to the Trash if you prefer | Never: always Ask, and Keep while OpenCode runs |
| Models downloaded by LM Studio or Hugging Face tools, one row each | Deleted, or moved to the Trash if you prefer | Never: always Ask |

Everything else is measured only, such as Cursor's chat database, OpenCode's conversations, Ollama's models, the extensions Cursor runs and each tool's settings. Where a tool has its own way to shrink these (Cursor's "Delete Old Chats", `opencode session delete`, `ollama rm`), Deleste names it. That is why the rows add up to less than the footprint.

What is left after that is each tool itself. Under "What makes this up", Deleste says how much each tool keeps of its own and that it only goes if you uninstall the tool and delete its folder yourself, which loses its settings, sign-in and conversations. Deleste never does that for you.

Cursor being open doesn't block removal by itself. The old backup and older extension versions stay listed as Ask while Cursor runs, never selected for you. Only its caches and logs are Keep then, because Cursor is reading and writing them.

Claude Code removes its own conversations after 30 days (its `cleanupPeriodDays` setting), so each conversation row says how long until that happens. A work copy with changes that were never committed says Claude Code won't remove it by itself.

Keep is only for what is in use right now (an open conversation, Cursor's caches while Cursor runs, a work copy an open conversation is using, a Codex conversation that changed in the last hour) and for folders git can't vouch for. A conversation whose id appears twice is also Keep, because Deleste can't tell the copies apart. Anything recent or unclear is Ask: it is listed and never selected for you.

Removal is permanent by default, since the point is to give space back. The review sheet has a "Delete permanently" box: untick it and everything except recreated folders goes to the Trash instead. Deleste remembers the choice.

Every item is checked again at the moment of removal. If it changed since the scan, it is left alone and the receipt says why. A record of what was removed is kept in `~/Library/Application Support/app.deleste.desktop/removed.log`.

The menu bar icon fills in when free space is low. If you turn the watch on, Deleste checks every few hours and sends one notification when free space is low and something can be recovered. It never removes anything on its own.

## What it never touches

- Anything outside these folders: `~/.claude/projects`, `~/.claude/file-history`, `~/.claude/session-env`, `~/.local/share/claude/versions`, `~/.codex` (only its logs, temporary files and conversations), `~/.cursor/extensions`, `~/Library/Application Support/Cursor`, `~/.local/share/opencode` (only its logs and undo snapshots), `~/.lmstudio/models`, `~/.cache/lm-studio/models`, `~/.cache/huggingface/hub`, and work copies created by agents (`.claude/worktrees` inside a project, `~/.cursor/worktrees`, `~/.codex/worktrees`).
- Cursor's chat database (`state.vscdb`), its settings and the extensions it runs.
- The version of Claude Code you use, and any tool's settings, memory or plugins.
- Codex's state, sign-in, plugins and program parts.
- OpenCode's conversations and its `auth.json`, which holds your keys.
- Ollama's models: a model there is split into shared pieces, so only `ollama rm` removes one cleanly.
- Your projects themselves: in a work copy, only the folders named above, or the whole work copy if you choose it.
- Anything reached through a link.

The list lives in `is_approved_root` in `core/src/domain.rs`.

## Installation

Deleste runs on macOS 11 or later. Download the disk image for your Mac from the [Releases page](https://github.com/mamadoudicko/deleste/releases):

- `Deleste_<version>_aarch64.dmg` for a Mac with Apple silicon (M1 or later).

Then:

1. Open the disk image and drag Deleste to Applications.
2. Open Deleste from Applications. macOS says it can't check the app, because Deleste isn't signed with a paid Apple developer account. Click Done.
3. Open System Settings, go to Privacy & Security, scroll down and click Open Anyway next to Deleste. This is needed once.

If you prefer the Terminal, this one command replaces steps 2 and 3. It takes less than a second:

```sh
xattr -dr com.apple.quarantine /Applications/Deleste.app
```

It only removes the mark macOS puts on downloaded files. You can check the download first: each release lists the SHA-256 of its disk image, and `shasum -a 256 <file>` prints yours.

On a Mac with an Intel processor, or to avoid the warning altogether, build Deleste from the source as described below.

## Without the app: command line and agent skill

`deleste-cli` does the same job from a terminal, with the same rules and the same removal code as the app.

```sh
cargo install --git https://github.com/mamadoudicko/deleste deleste-cli

deleste-cli scan            # a numbered list; changes nothing
deleste-cli remove 1 2 5-8  # remove those numbers as the list says for each
deleste-cli remove 3 --permanent   # delete for good, whatever the list says
```

Keep items get no number, so they can't be chosen. The last column of the list says what removal does to each item: most go to the Trash, and what a tool recreates (caches, logs, dependency folders) is deleted. `remove` only accepts numbers from the last list, refuses a list older than 30 minutes, refuses any option it doesn't know, and leaves alone anything that changed since it was shown. The list is kept in `cli-scan.json` next to `removed.log`, with the titles and paths it showed.

### The skill

The skill lets a coding agent do this for you. It carries its own copy of `deleste-cli`, so there is nothing else to install: no Rust, no Node, no settings.

```sh
npx skills add mamadoudicko/deleste --skill deleste -g -a claude-code
```

Or copy the `skills/deleste` folder into your agent's skills folder yourself (for Claude Code: `~/.claude/skills/`). Then ask your agent what AI tools are taking on your disk. It shows you the numbered list, asks which numbers you want, and never chooses for you.

[![skills.sh](https://skills.sh/b/mamadoudicko/deleste)](https://skills.sh/mamadoudicko/deleste)

The skill's page in the skills directory: <https://skills.sh/mamadoudicko/deleste>.

`skills/deleste/README.md` says how the bundled program was built and how to check it.

## Build and run

Requires macOS, Rust and Node.js.

```sh
npm install
npm run tauri dev     # run with live reload
npm run app           # build target/release/bundle/macos/Deleste.app
npm run check         # type-check, format check, lints, all tests
```

`Deleste.app/Contents/MacOS/deleste --print-scan` prints what a scan finds as JSON and exits. It changes nothing. The output holds conversation titles and paths from your Mac, so read it before pasting it into an issue.

## How the code is laid out

```
ui/        The window (React, shadcn/ui, Tailwind). It shows what the core
           decided and holds no rules.
desktop/   The app (Tauri, Rust): the commands the window calls, the menu bar,
           the background watch.
cli/       The same thing without a window: a numbered list and removal by number.
adapters/  The real machine behind the core's ports: disk, git, running apps,
           Trash. Shared by the app and the command-line tool.
core/      The rules (Rust). No file, network or process access: it sees the
           machine only through the traits in ports.rs.
skills/    A skill that lets a coding agent run the command-line tool for you.
```

Removal goes through one type, `AllowedPath`, which can only be built for a path strictly inside an approved folder. Links are never followed.

## Reporting a problem

If Deleste removed, or offered to remove, something it should not have, please report it privately: see `SECURITY.md`.

## Licence

MIT

## Working on Deleste with a coding agent

The rules for agents are in `AGENTS.md`, the shared convention read by Codex, Cursor, Copilot and others. `CLAUDE.md` imports the same file for Claude Code, so there is one set of rules to maintain.

## Supporting another AI tool

Each tool is one small module in `core/src/agents/` that implements `Agent`: what the tool has open, what could be removed and where its work copies are, and what it takes on disk. To add one, add it to `Tool` in `domain.rs`, write the module, list it in `agents::all()` and give it a name in `ui/format.ts`. A tool that stores nothing on a Mac is not shown. If the module lists anything from a new folder, that folder must also be approved in `domain.rs`, which needs a human review.
