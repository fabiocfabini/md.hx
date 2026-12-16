#!/usr/bin/env bash
# Installs md.hx: the md-hx-server binary (cargo) and the Steel plugin (forge).
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d vendor/katex ] || ./scripts/vendor.sh
cargo install --locked --path .
# forge copies the whole package directory, so stage only the plugin files.
stage=$(mktemp -d); trap 'rm -rf "$stage"' EXIT
mkdir "$stage/md-hx" && cp cog.scm md.scm "$stage/md-hx/"
(cd "$stage/md-hx" && forge install)
echo
echo "Add to ~/.config/helix/helix.scm:"
echo '  (require "md-hx/md.scm")'
echo '  (keymap (global) (normal (space (m ":md-preview"))))'
