//! md-hx-server: a live Markdown preview server for Helix.
//!
//! Helix (through md.scm) spawns it once per session and drives it over stdin:
//!   open <absolute path>    show this file (switches the open tab, or opens a browser)
//!   reload <absolute path>  the file was saved: re-render it in the tabs showing it
//!   browser                 open the current file in a new browser tab
//! It prints one line, `listening <url>`, then nothing else on stdout. It exits
//! when stdin closes, so it never outlives the editor that started it.
//!
//! Standalone: `md-hx-server README.md` serves that file until interrupted.

mod page;
mod render;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, SocketAddr};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use tiny_http::{Header, Request, Response, Server, StatusCode};

struct State {
    /// Files are served from here; URL paths are relative to it.
    root: PathBuf,
    current: Option<PathBuf>,
    /// Files rendered at least once, with the modification time last seen.
    watched: HashMap<PathBuf, Option<SystemTime>>,
    clients: Vec<Box<dyn Write + Send>>,
    base_url: String,
    browser: bool,
}

type Shared = Arc<Mutex<State>>;

struct Args {
    host: IpAddr,
    port: u16,
    browser: bool,
    file: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut args = Args { host: [127, 0, 0, 1].into(), port: 7878, browser: true, file: None };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--port" => args.port = it.next().and_then(|p| p.parse().ok()).expect("--port <number>"),
            "--host" => args.host = it.next().and_then(|h| h.parse().ok()).expect("--host <ip>"),
            "--no-browser" => args.browser = false,
            "-h" | "--help" => {
                println!("usage: md-hx-server [--port N] [--host IP] [--no-browser] [FILE.md]");
                std::process::exit(0);
            }
            _ => args.file = Some(PathBuf::from(a)),
        }
    }
    args
}

/// A browser on this machine is useless when Helix runs over SSH or without a display.
fn local_display() -> bool {
    let set = |v: &str| std::env::var_os(v).is_some_and(|s| !s.is_empty());
    if set("SSH_CONNECTION") || set("SSH_TTY") {
        return false;
    }
    cfg!(target_os = "macos") || set("DISPLAY") || set("WAYLAND_DISPLAY")
}

fn launch_browser(url: &str) {
    let program = std::env::var("MD_HX_BROWSER")
        .unwrap_or_else(|_| if cfg!(target_os = "macos") { "open".into() } else { "xdg-open".into() });
    let _ = Command::new(program)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(b) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_path(p: &str) -> String {
    let mut out = String::new();
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// URL path ("/docs/a.md") of a file under root.
fn url_path(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    format!("/{}", rel.to_string_lossy())
}

/// The file a URL path names, if it stays under root.
fn resolve(root: &Path, url_path: &str) -> Option<PathBuf> {
    let rel = Path::new(url_path.trim_start_matches('/'));
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    let full = root.join(rel).canonicalize().ok()?;
    full.starts_with(root).then_some(full)
}

fn is_markdown(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("md" | "markdown" | "mdown" | "mkd")
    )
}

fn mime(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("mp3") => "audio/mpeg",
        Some("ogg" | "oga") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        Some("pdf") => "application/pdf",
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("json") => "application/json",
        Some("md" | "markdown" | "txt" | "rs" | "scm" | "toml" | "yaml" | "yml" | "py" | "sh") => {
            "text/plain; charset=utf-8"
        }
        _ => "application/octet-stream",
    }
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header")
}

fn send<R: Read>(req: Request, resp: Response<R>) {
    let _ = req.respond(resp);
}

fn text(status: u16, ctype: &str, body: impl Into<Vec<u8>>) -> Response<io::Cursor<Vec<u8>>> {
    Response::from_data(body.into())
        .with_status_code(status)
        .with_header(header("Content-Type", ctype))
        .with_header(header("Cache-Control", "no-store"))
}

/// Serves a file, honouring a single `Range: bytes=a-b` so video seeking works.
fn serve_file(req: Request, path: &Path) {
    let Ok(mut file) = File::open(path) else {
        return send(req, text(404, "text/plain", "not found"));
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let range = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Range"))
        .and_then(|h| h.value.as_str().strip_prefix("bytes=").map(str::to_string))
        .and_then(|r| {
            let (a, b) = r.split_once('-')?;
            let (start, end) = match (a.trim(), b.trim()) {
                ("", suffix) => (len.saturating_sub(suffix.parse().ok()?), len.checked_sub(1)?),
                (a, "") => (a.parse().ok()?, len.checked_sub(1)?),
                (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len.checked_sub(1)?)),
            };
            (start <= end && end < len).then_some((start, end))
        });
    let ctype = header("Content-Type", mime(path));
    let ranges = header("Accept-Ranges", "bytes");
    match range {
        Some((start, end)) if file.seek(SeekFrom::Start(start)).is_ok() => {
            let n = end - start + 1;
            let resp = Response::new(
                StatusCode(206),
                vec![ctype, ranges, header("Content-Range", &format!("bytes {start}-{end}/{len}"))],
                file.take(n),
                Some(n as usize),
                None,
            );
            send(req, resp)
        }
        _ => send(req, Response::new(StatusCode(200), vec![ctype, ranges], file, Some(len as usize), None)),
    }
}

/// Sends one server-sent event to every open tab; returns how many received it.
fn broadcast(state: &mut State, event: &str, data: &str) -> usize {
    let msg = format!("event: {event}\ndata: {data}\n\n");
    state.clients.retain_mut(|c| c.write_all(msg.as_bytes()).and_then(|_| c.flush()).is_ok());
    state.clients.len()
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn file_changed(state: &mut State, path: &Path) {
    state.watched.insert(path.to_path_buf(), mtime(path));
    let url = url_path(&state.root, path);
    broadcast(state, "changed", &url);
}

fn open_file(state: &mut State, path: &Path, force_browser: bool) {
    let Ok(path) = path.canonicalize() else { return };
    if !path.starts_with(&state.root) {
        // Outside the project: serve that file's directory instead.
        state.root = path.parent().unwrap_or(Path::new("/")).to_path_buf();
    }
    state.current = Some(path.clone());
    state.watched.insert(path.clone(), mtime(&path));
    let url = url_path(&state.root, &path);
    // Probe first so tabs closed since the last write drop out of the list.
    broadcast(state, "ping", "");
    let reached = broadcast(state, "open", &url);
    if force_browser || (reached == 0 && state.browser) {
        launch_browser(&format!("{}{}", state.base_url, percent_encode_path(&url)));
    }
}

fn highlight_css() -> &'static str {
    static CSS: OnceLock<String> = OnceLock::new();
    CSS.get_or_init(render::highlight_css)
}

fn handle(shared: &Shared, req: Request) {
    let raw_url = req.url().to_string();
    let (path_part, query) = raw_url.split_once('?').unwrap_or((&raw_url, ""));
    let path = percent_decode(path_part);

    if path == "/_/events" {
        let mut w = req.into_writer();
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\nretry: 1000\n\n";
        if w.write_all(head.as_bytes()).and_then(|_| w.flush()).is_ok() {
            shared.lock().unwrap().clients.push(w);
        }
        return;
    }
    if path == "/_/render" {
        let target = query
            .split('&')
            .find_map(|kv| kv.strip_prefix("path="))
            .map(percent_decode)
            .unwrap_or_default();
        let file = {
            let mut st = shared.lock().unwrap();
            let f = resolve(&st.root, &target);
            if let Some(f) = &f {
                st.watched.entry(f.clone()).or_insert_with(|| mtime(f));
            }
            f
        };
        let body = match file.map(std::fs::read_to_string) {
            Some(Ok(md)) => render::render(&md),
            Some(Err(e)) => format!("<p class=\"error\">Cannot read {}: {}</p>", render::escape(&target), e),
            None => format!("<p class=\"error\">Not found: {}</p>", render::escape(&target)),
        };
        return send(req, text(200, "text/html; charset=utf-8", body));
    }
    if path == "/_/highlight.css" {
        return send(req, text(200, "text/css", highlight_css()));
    }
    if let Some(name) = path.strip_prefix("/_/") {
        return match page::asset(name) {
            Some((bytes, ctype)) => send(
                req,
                Response::from_data(bytes)
                    .with_header(header("Content-Type", ctype))
                    .with_header(header("Cache-Control", "max-age=86400")),
            ),
            None => send(req, text(404, "text/plain", "no such asset")),
        };
    }

    let (root, current) = {
        let st = shared.lock().unwrap();
        (st.root.clone(), st.current.clone())
    };
    if path == "/" {
        return match current {
            Some(cur) => send(
                req,
                text(302, "text/plain", "").with_header(header("Location", &percent_encode_path(&url_path(&root, &cur)))),
            ),
            None => send(req, text(200, "text/html; charset=utf-8", "<p>No Markdown file open yet: run :md-preview in Helix.</p>")),
        };
    }
    match resolve(&root, &path) {
        Some(file) if is_markdown(&file) && !query.split('&').any(|q| q == "raw") => {
            let title = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            shared.lock().unwrap().watched.entry(file.clone()).or_insert_with(|| mtime(&file));
            let body = std::fs::read_to_string(&file).map(|md| render::render(&md)).unwrap_or_else(|e| {
                format!("<p class=\"error\">Cannot read {}: {}</p>", render::escape(&title), e)
            });
            send(req, text(200, "text/html; charset=utf-8", page::shell(&render::escape(&title), &body)))
        }
        Some(file) if file.is_file() => serve_file(req, &file),
        _ => send(req, text(404, "text/plain", "not found")),
    }
}

fn bind(host: IpAddr, port: u16) -> (Server, u16) {
    for p in port..port.saturating_add(20) {
        if let Ok(s) = Server::http(SocketAddr::new(host, p)) {
            return (s, p);
        }
    }
    let s = Server::http(SocketAddr::new(host, 0)).expect("cannot bind any port");
    let p = s.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    (s, p)
}

fn main() {
    let args = parse_args();
    let (server, port) = bind(args.host, args.port);
    let shown_host = if args.host.is_loopback() { "localhost".to_string() } else { args.host.to_string() };
    let base_url = format!("http://{shown_host}:{port}");
    let root = std::env::current_dir().and_then(|d| d.canonicalize()).unwrap_or_else(|_| PathBuf::from("/"));
    let shared: Shared = Arc::new(Mutex::new(State {
        root,
        current: None,
        watched: HashMap::new(),
        clients: Vec::new(),
        base_url: base_url.clone(),
        browser: args.browser && local_display(),
    }));

    println!("listening {base_url}");
    let _ = io::stdout().flush();

    // Poll watched files: catches saves from anywhere, not only from Helix.
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            let mut beat = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(400));
                let mut st = shared.lock().unwrap();
                let changed: Vec<PathBuf> =
                    st.watched.iter().filter(|(p, m)| mtime(p) != **m).map(|(p, _)| p.clone()).collect();
                for p in changed {
                    file_changed(&mut st, &p);
                }
                beat += 1;
                if beat % 38 == 0 {
                    broadcast(&mut st, "ping", ""); // ~15s keep-alive, also prunes closed tabs
                }
            }
        });
    }

    let standalone = args.file.is_some();
    if let Some(file) = &args.file {
        open_file(&mut shared.lock().unwrap(), file, false);
    }

    // Commands from Helix on stdin; EOF means the editor is gone.
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let (cmd, arg) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
                let mut st = shared.lock().unwrap();
                match cmd {
                    "open" => open_file(&mut st, Path::new(arg), false),
                    "browser" => match (arg, st.current.clone()) {
                        ("", Some(cur)) => open_file(&mut st, &cur, true),
                        ("", None) => {}
                        (p, _) => open_file(&mut st, Path::new(p), true),
                    },
                    "reload" => {
                        // Skip when the file poller already announced this version.
                        if let Ok(p) = Path::new(arg).canonicalize()
                            && st.watched.get(&p).copied().flatten() != mtime(&p)
                        {
                            file_changed(&mut st, &p);
                        }
                    }
                    _ => {}
                }
            }
            if !standalone {
                std::process::exit(0);
            }
        });
    }

    for req in server.incoming_requests() {
        let shared = shared.clone();
        std::thread::spawn(move || handle(&shared, req));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_stays_under_root() {
        let root = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert!(resolve(&root, "/Cargo.toml").is_some());
        assert!(resolve(&root, "/../etc/passwd").is_none());
        assert!(resolve(&root, "/src/../Cargo.toml").is_none());
    }

    #[test]
    fn decode() {
        assert_eq!(percent_decode("/a%20b/c%C3%A9.md"), "/a b/cé.md");
        assert_eq!(percent_encode_path("/a b/c.md"), "/a%20b/c.md");
    }
}
