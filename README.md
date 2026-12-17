# md.hx

Markdown Viewer Plugin for the Helix Editor. See [examples/showcase.md](examples/showcase.md).

## Installation and Plugin Registration

md.hx requires [Helix's Steel fork](https://github.com/mattwparas/helix), by `mattwparas`, and
**Rust** (cargo) to build the preview server. Graphviz diagrams need the `dot` binary.

### Installation

```sh
forge pkg install --git https://github.com/fabiocfabini/md.hx.git
cargo install --locked --git https://github.com/fabiocfabini/md.hx.git
```

The first command installs the plugin. The second builds the preview server, `md-hx-server`, into
`~/.cargo/bin`, which must be on your `PATH`.

### Registration

Add the following to your `init.scm`:

```scheme
(require "md-hx/md.scm")

;; Optional: settings (these are the defaults; see Configuration below)
(md-configure! #:port 7878
               #:host "127.0.0.1"
               #:browser #t
               #:server "md-hx-server")

;; Optional: Space m opens the preview (see Keybindings below)
(require "helix/keymaps.scm")
(keymap (global) (normal (space (m ":md-preview"))))
```

## Usage

| Command | Function |
| --- | --- |
| `:md-preview` | Preview the current file. An open preview tab switches to it; a browser opens only if no tab is showing. |
| `:md-preview-browser` | Open the current file in a new browser tab. |
| `:md-preview-url` | Show the preview URL. |
| `:md-preview-stop` | Stop the server. It also stops by itself when Helix exits. |

Every save updates the page in place and keeps the scroll position.

Set `MD_HX_BROWSER` to choose the program that opens URLs (default `xdg-open`, `open` on macOS).

### Remote Helix (SSH)

When Helix runs over SSH (`SSH_CONNECTION` or `SSH_TTY` set), no browser is opened. The status
line shows the URL; forward the port and open it locally:

```sh
ssh -L 7878:localhost:7878 your-host     # or LocalForward 7878 localhost:7878 in ~/.ssh/config
```

All assets (Mermaid, KaTeX, fonts, CSS) are embedded in the server binary, so the page needs no
internet access, and images and video stream through the tunnel.

## Keybindings

md.hx binds no keys by itself. The Registration example above binds `Space m`:

| Keys | Command |
| --- | --- |
| `Space m` | `:md-preview` |

## Configuration

`md-configure!` takes these optional keyword arguments:

| Option | Default | Values |
| --- | --- | --- |
| `#:port` | `7878` | The first port tried; the next free one is used if it is busy. |
| `#:host` | `"127.0.0.1"` | The address the server binds to. |
| `#:browser` | `#t` | `#f`: never open a browser, only show the URL. |
| `#:server` | `"md-hx-server"` | The path to the server binary. The default is looked up on `PATH`. |

**Limitations:**
* Only saved changes are shown; unsaved edits aren't.
* The page doesn't scroll along with Helix's cursor.
* Graphviz blocks need `dot` installed where Helix runs; without it they show an error.
* Raw HTML isn't sanitized, so only preview files you trust.
* The server serves the files under Helix's working directory, on `127.0.0.1` only.
* Tested on Linux x86_64.

## Dependencies

- [Helix Steel fork](https://github.com/mattwparas/helix)
- [Steel](https://github.com/mattwparas/steel)
- [Rust](https://www.rust-lang.org/tools/install) (cargo)
- [Graphviz](https://graphviz.org/) (optional, for `dot` diagrams)

## AI Disclosure

This plugin was developed with the help of Claude Opus 5.5. I write a lot of Markdown in Helix and
missed seeing it the way GitHub shows it while I edit. Claude did essentially all of the coding,
with only a few design decisions on my part. I'm making it available in case anyone else is
looking for a Markdown preview in Helix.

## License

[MIT](LICENSE)
