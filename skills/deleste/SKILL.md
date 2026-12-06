---
name: deleste
description: Show how much disk space AI tools (Claude Code, Codex, Cursor, OpenCode, local models) use on this Mac, as a numbered list with a verdict and a reason for each item, and remove the numbers the user chooses. Use when the user asks what AI tools store on disk, why their disk is full because of them, or to recover that space.
---

# Deleste

Deleste measures what AI tools store on this Mac and removes what the user chooses after reading the list. This skill runs `deleste-cli`, which uses the same rules and the same removal code as the Deleste app. Do not reimplement any of it with shell commands: never delete these files yourself with `rm`, `mv` or `git`.

## 1. Find the tool

Run `deleste-cli` with no arguments. If the command is not found, tell the user it is needed and how to get it, and wait for them to agree before installing:

```sh
cargo install --git https://github.com/mamadoudicko/deleste deleste-cli
```

## 2. Show the list

Run `deleste-cli scan`. It changes nothing on disk. Show its output to the user as it is: the footprint line, then the whole table with its numbers. Do not drop rows, reorder them, renumber them or rewrite the reasons.

- Safe: Deleste has proof the item is no longer needed.
- Ask: the user decides. Never choose for them.
- Keep: in use right now. It has no number and cannot be removed.

## 3. Ask which numbers

Ask the user which numbers to remove, for example "1 2 5-8". Then:

- Remove only numbers the user gave in this conversation, after seeing this list. "All the Safe ones" is a valid answer; you choosing items for them is not.
- Say what will be lost, using the reason shown in each chosen row, before you run anything.
- By default items go to the Trash and can be put back. Add `--permanent` only if the user asks for permanent deletion in their own words, and say it cannot be undone.

## 4. Remove and report

Run `deleste-cli remove <numbers>`, with the numbers exactly as the user gave them. Show its output as it is: what was removed, what was left alone and why, and the space that is free now.

If it says the list is too old or has changed, run `deleste-cli scan` again, show the new list, and ask again. Numbers from an earlier list are never reused.
