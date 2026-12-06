#!/bin/sh
# Writes one version number everywhere the project states it.
set -eu
version="$1"

npm version "$version" --no-git-tag-version --allow-same-version > /dev/null
sed -i '' -E "1,/\"version\"/ s/\"version\": \"[^\"]*\"/\"version\": \"$version\"/" desktop/tauri.conf.json
for crate in core adapters desktop cli; do
  sed -i '' -E "1,/^version = / s/^version = \"[^\"]*\"/version = \"$version\"/" "$crate/Cargo.toml"
done
# Only the project's own entries in the lock file change.
cargo update --workspace
