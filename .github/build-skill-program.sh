#!/bin/sh
# Builds the program the skill runs, for Apple silicon and Intel Macs, and
# puts it in the skill folder with its checksum and the commit it came from.
set -eu

cargo build --release --locked -p deleste-cli --target aarch64-apple-darwin
cargo build --release --locked -p deleste-cli --target x86_64-apple-darwin

bin=skills/deleste/bin
mkdir -p "$bin"
lipo -create -output "$bin/deleste-cli" \
  target/aarch64-apple-darwin/release/deleste-cli \
  target/x86_64-apple-darwin/release/deleste-cli
chmod 755 "$bin/deleste-cli"
(cd "$bin" && shasum -a 256 deleste-cli > deleste-cli.sha256)
git rev-parse HEAD > "$bin/built-from-commit"
