# The Deleste skill

Copy this folder into your agent's skills folder (for Claude Code: `~/.claude/skills/`). Copy it with `git clone` or `cp`, not as a zip downloaded in a browser: macOS blocks an unsigned program that arrived that way.

Then ask your agent what AI tools are taking on your disk.

## What `bin/deleste-cli` is and how it was built

It is the command-line form of Deleste, compiled from the `cli`, `adapters` and `core` folders of this repository. It is one file that runs on Apple silicon and Intel Macs, makes no network calls and needs nothing installed.

Nobody builds it by hand. The workflow `.github/workflows/skill-program.yml` runs the tests, builds it on GitHub's own machine, and commits it here together with:

- `bin/deleste-cli.sha256`: its checksum. Check yours with `shasum -a 256 bin/deleste-cli`.
- `bin/built-from-commit`: the commit of the source it was built from.

To check that the file really came from that workflow and that commit:

```sh
gh attestation verify bin/deleste-cli --repo mamadoudicko/deleste
```

## If you would rather build it yourself

```sh
cargo install --git https://github.com/mamadoudicko/deleste deleste-cli
```

The skill uses a `deleste-cli` already installed on your Mac in place of the bundled one.
