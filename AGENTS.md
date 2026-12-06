# Deleste: rules for coding agents

This file follows the AGENTS.md convention, so any coding agent that works in this repository reads it. `CLAUDE.md` only imports it. People are welcome to read it too: it is the short version of how this project is built.

A small macOS app that shows what AI tools store on disk and removes some of it after the user reviews it. A mistake here deletes someone's files. Keep the product and the code very simple.

## Check

`npm run check` runs the type-check, format check, clippy and every test. Run it before saying a change is done. One Rust test: `cargo test -p deleste-core <name>`.

`main` is protected: every change goes through a pull request, and it can only be merged, by rebase, once the `check` job passes there. Each pull request also builds the app and the skill, attached to its run so the change can be tried. After each merge, a workflow opens or refreshes one release pull request: the next version number and the skill's program, rebuilt from `main`. Merging that pull request publishes the release, with the app and the skill. The program in `skills/deleste/bin` and the version numbers are never changed by hand outside it.

## Layout and the one dependency rule

- `core` holds every rule and does no I/O. It may depend only on `serde` and `serde_json`. It reaches the machine through the traits in `ports.rs`.
- `adapters` holds the real adapters, one file per port, with their tests in `tests/`, plus `machine.rs` (a scan or a removal on the real Mac) and `removed_log.rs`. It is shared by the two shells, so the app and the command line remove things the same way.
- `desktop` is the Tauri shell. No rules there. `commands/` has one file per group of calls from the window, `tests/` the shell's tests (kept apart from the code), and each other concern its own small file (`scanning`, `menu_bar`, `watch`, `settings`, `state`).
- `cli` is the shell without a window: a numbered list and removal by number. `skills/deleste` tells a coding agent how to run it; it must never describe a way to remove files other than `deleste-cli`.
- `ui` is the window, in React with shadcn/ui. It renders what Rust returns. `api.ts` is the only file that imports `@tauri-apps/api`. State lives in `ui/hooks`, one hook per file; `ui/components/ui` is shadcn's generated code (add more with `npx shadcn add`); colours are set in `ui/index.css`.

## Safety rules that must hold

1. Unknown, unreadable or recent is never Safe. It is Ask, so the user can still decide. Keep is only for what is in use right now, or a folder git can't vouch for. A tool being open is not enough for Keep: only the files it is using are kept.
2. Only `Remover` removes anything, and it accepts only `AllowedPath`.
3. Approved folders are listed in `domain.rs`. Do not widen them without asking.
4. Removal is permanent by default, because the point is to give space back. The review sheet always shows the "Delete permanently" choice and says what can't be put back; unticking it sends everything except folders a tool recreates to the Trash. The choice is remembered in `settings.rs`. The command line has no sheet, so there the Trash is the default and `--permanent` is the explicit choice.
5. Links are never followed.
6. `execute` checks each item again and skips anything that changed since the scan.
7. Nothing is ever removed automatically, and the app makes no network calls.

Never weaken or delete a test to make the check pass. Changes to `execute.rs`, `domain.rs`, the `Remover` adapter or the folder allowlist in `scan.rs` need a human review.

## Words

Say "conversations" and "work copies created by agents". Use: footprint, recover, safe, review, keep. Avoid: clean, junk, boost, optimize. Every removal states what is lost.

## Simplicity

No new dependency, port, setting or screen without asking. Each AI tool is one module in `core/src/agents/` implementing `Agent`: what that tool stores and where. To support a tool: add it to `Tool`, write its module, list it in `agents::all()`, and name it in `ui/format.ts`. These are not adapters: they do no I/O and reach the disk only through the ports. "Adapter" here means only the `adapters` crate, the code that touches the real machine. Checking and listing work copies stays in `scan.rs`, shared by every tool.

## Code style

- Return early. Handle the special cases first and return; leave the main path unindented at the bottom. No `else if` chains and no nested ternaries: use early returns, a `match`, or a small named function.
- A two-way value (`let x = if a { b } else { c }`, `a ? b : c`) is fine. Anything with a third case becomes a function.
- Names say what the thing is, in full words: `ports`, `facts`, `item`, `entry`, not `p`, `f`, `i`, `e`. Single letters are only for a sort comparator's `a` and `b`.
- Functions are named for what they do or return (`summary`, `confirm_label`, `worktrees_under`), booleans read as a statement (`in_use`, `is_open`, `permanent`).
- One concern per file. If a file needs a comment to separate its parts, split it.
- Comments say why, or what would go wrong, never what the next line does.
- Tests sit apart from the code in each crate's `src/tests` and are named as a sentence about behaviour (`a_keep_item_is_never_removed`).
