---
name: deleste
description: Show how much disk space AI tools (Claude Code, Codex, Cursor, OpenCode, local models) use on this Mac, as a numbered list with a verdict and a reason for each item, and remove the numbers the user chooses. Use when the user asks what AI tools store on disk, why their disk is full because of them, or to recover that space.
---

# Deleste

Deleste measures what AI tools store on this Mac and removes what the user chooses after reading the list. This skill runs the `deleste-cli` program bundled with it, which uses the same rules and the same removal code as the Deleste app. Do not reimplement any of it with shell commands: never delete these files yourself with `rm`, `mv` or `git`.

## 1. The program

Run `command -v deleste-cli`. If it prints a path, the user built the program themselves: use that one. Otherwise use the one in this skill's own folder, `bin/deleste-cli`, next to this file, by its full path. Nothing needs installing, and it needs no network.

Below, `deleste-cli` means whichever of the two you found. The program's own messages also say `deleste-cli`.

## 2. Show the list

Run `deleste-cli scan`. It changes nothing on disk. Show its output to the user as it is: the footprint lines, the whole table with its numbers, and the notes under it. Do not drop rows, reorder them, renumber them or rewrite the reasons.

- Safe: Deleste has proof the item is no longer needed.
- Ask: the user decides. Never choose for them.
- Keep: in use right now, or git can't confirm it is safe. It has no number and cannot be removed.

## 3. Ask which numbers

Ask the user which numbers to remove, for example "1 2 5-8". Then:

- Remove only numbers the user gave in this conversation, after seeing this list. "All the Safe ones" is a valid answer; you choosing items for them is not.
- Say what will be lost, using the reason shown in each chosen row, before you run anything.
- The table's last column says what removal does to each item. "Trash" can be put back. "Deleted for good" cannot: tell the user which of their numbers are in that case before you run anything.
- Add `--permanent` only if the user asks for permanent deletion in their own words, and say it cannot be undone. Pass no other option to `remove`.

## 4. Remove and report

Run `deleste-cli remove <numbers>`, with the numbers exactly as the user gave them. Show its output as it is: what was removed, what was left alone and why, and how much space was freed.

A list is used once: after any removal, or if `remove` says to scan first or again, run `deleste-cli scan`, show the new list, and ask again. Numbers from an earlier list are never reused.

Deleste runs on macOS only.
