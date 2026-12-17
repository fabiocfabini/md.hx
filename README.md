# md.hx

GitHub-style Markdown preview for the [Helix](https://helix-editor.com) Steel fork.
Press `Space m` on a Markdown file and it opens rendered in your browser; every save
updates the page in place, scroll position kept.

It renders what GitHub renders: GFM tables, task lists, footnotes, alerts
(`> [!NOTE]`), raw HTML (`<details>`, `<video>`, sized `<img>`), images, video and
audio (`![clip](demo.mp4)` becomes a player), KaTeX math (`$...$`, `$$...$$`),
highlighted code with line numbers, and diagrams (`mermaid`, `dot`/`graphviz`).
See [examples/showcase.md](examples/showcase.md).

## Install

Needs Rust (cargo) and forge. Graphviz diagrams need the `dot` binary.

```sh
./scripts/install.sh
```

This installs the `md-hx-server` binary into `~/.cargo/bin` and the Steel plugin
into `~/.local/share/steel/cogs/md-hx`. Then add to `~/.config/helix/init.scm`:

```scheme
(require "md-hx/md.scm")
(keymap (global) (normal (space (m ":md-preview"))))
```

## Commands I Like

| Command | What it does |
|---|---|
| `:md-preview` | Preview the current file. An open preview tab switches to it; a browser opens only if no tab is showing. |
| `:md-preview-browser` | Open the current file in a new browser tab. |
| `:md-preview-url` | Show the preview URL. |
| `:md-preview-stop` | Stop the server. It also stops by itself when Helix exits. |

Optional settings, all keywords optional:

```scheme
(md-configure! #:port 7878          ; first port tried; the next free one is used if busy
               #:host "127.0.0.1"   ; address to bind
               #:browser #t         ; #f: never open a browser, only show the URL
               #:server "md-hx-server")
```

Set `MD_HX_BROWSER` to choose the program that opens URLs (default `xdg-open`, `open` on macOS).

## Remote Helix (SSH)

When Helix runs over SSH (`SSH_CONNECTION` or `SSH_TTY` set) no browser is opened.
The status line shows the URL; forward the port and open it locally:

```sh
ssh -L 7878:localhost:7878 your-host     # or LocalForward 7878 localhost:7878 in ~/.ssh/config
```

All assets (Mermaid, KaTeX, fonts, CSS) are embedded in the server binary, so the
page needs no internet access, and images and video stream through the tunnel.

## How it works

`md.scm` spawns `md-hx-server` once per Helix session and drives it over stdin
(`open`, `reload`, `browser`). The server renders with comrak + syntect, runs `dot`
for Graphviz, serves the page and the files next to it, and pushes changes to the
page over server-sent events. Saves are caught both by Helix's `document-saved` hook
and by polling the file. The server exits when its stdin closes, so it never
outlives the editor.

Standalone use: `md-hx-server README.md` serves one file until interrupted.

## Development

```sh
./scripts/vendor.sh   # re-download the browser assets into vendor/
cargo test
```

## AI Disclosure

This plugin was developed with the help of Claude Opus 5.5. I write a lot of Markdown in Helix and
missed seeing it the way GitHub shows it while I edit. Claude did essentially all of the coding,
with only a few design decisions on my part. I'm making it available in case anyone else is
looking for a Markdown preview in Helix.

## License

[MIT](LICENSE)
