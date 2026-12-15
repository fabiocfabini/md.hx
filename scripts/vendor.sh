#!/usr/bin/env bash
# Downloads the browser-side assets into vendor/ (they are embedded in the binary at build time).
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fetch() { # name version
  curl -fsSL "https://registry.npmjs.org/$1/-/$(basename "$1")-$2.tgz" | tar -xz -C "$tmp" && mv "$tmp/package" "$tmp/$(basename "$1")"
}
fetch mermaid 13.0.0
fetch katex 0.19.1
fetch github-markdown-css 5.9.0
rm -rf vendor && mkdir -p vendor/katex/fonts
cp "$tmp/mermaid/dist/mermaid.min.js" vendor/
cp "$tmp/katex/dist/katex.min.js" "$tmp/katex/dist/katex.min.css" vendor/katex/
cp "$tmp/katex/dist/contrib/auto-render.min.js" vendor/katex/
cp "$tmp/katex/dist/fonts/"*.woff2 vendor/katex/fonts/
cp "$tmp/github-markdown-css/github-markdown.css" vendor/
ls -la vendor vendor/katex | head -40
