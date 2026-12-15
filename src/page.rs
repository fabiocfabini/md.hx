//! The browser page and the assets embedded in the binary.

pub fn asset(name: &str) -> Option<(&'static [u8], &'static str)> {
    macro_rules! a {
        ($file:literal, $mime:literal) => {
            Some((include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/", $file)).as_slice(), $mime))
        };
    }
    match name {
        "github-markdown.css" => a!("github-markdown.css", "text/css"),
        "mermaid.min.js" => a!("mermaid.min.js", "text/javascript"),
        "katex/katex.min.js" => a!("katex/katex.min.js", "text/javascript"),
        "katex/katex.min.css" => a!("katex/katex.min.css", "text/css"),
        "app.js" => Some((APP_JS.as_bytes(), "text/javascript")),
        "app.css" => Some((APP_CSS.as_bytes(), "text/css")),
        _ => katex_font(name),
    }
}

include!(concat!(env!("OUT_DIR"), "/katex_fonts.rs"));

pub fn shell(title: &str, body: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<link rel="stylesheet" href="/_/github-markdown.css">
<link rel="stylesheet" href="/_/katex/katex.min.css">
<link rel="stylesheet" href="/_/highlight.css">
<link rel="stylesheet" href="/_/app.css">
</head>
<body>
<header id="bar"><span id="file">{title}</span><span id="status" title="live reload">●</span></header>
<main><article id="content" class="markdown-body">{body}</article></main>
<script src="/_/katex/katex.min.js"></script>
<script src="/_/mermaid.min.js"></script>
<script src="/_/app.js"></script>
</body>
</html>"#
    )
}

const APP_CSS: &str = r#"
body { margin: 0; background: #fff; }
@media (prefers-color-scheme: dark) { body { background: #0d1117; } }
#bar { position: sticky; top: 0; z-index: 10; display: flex; justify-content: space-between;
  padding: 6px 16px; font: 12px ui-monospace, SFMono-Regular, Menlo, monospace;
  background: #f6f8fa; color: #59636e; border-bottom: 1px solid #d1d9e0; }
@media (prefers-color-scheme: dark) { #bar { background: #151b23; color: #9198a1; border-color: #3d444d; } }
#status { color: #1a7f37; } #status.off { color: #cf222e; }
main { max-width: 980px; margin: 0 auto; padding: 32px 45px; box-sizing: border-box; }
@media (max-width: 767px) { main { padding: 16px; } }

.markdown-body pre.hx-code { position: relative; padding: 16px 0; }
.markdown-body pre.hx-code code { display: block; }
.markdown-body pre.hx-code .line { display: block; padding: 0 16px 0 0; }
.markdown-body pre.hx-code .line.hl { background: rgba(255, 212, 59, .25); }
.markdown-body pre.hx-code .ln::before { content: attr(data-n); display: inline-block; min-width: 3ch;
  padding: 0 12px 0 12px; margin-right: 4px; text-align: right; color: #8c959f; user-select: none;
  border-right: 1px solid rgba(140, 149, 159, .3); }
.markdown-body pre.hx-code .copy { position: absolute; top: 6px; right: 6px; opacity: 0; cursor: pointer;
  font: 12px system-ui, sans-serif; padding: 2px 8px; border-radius: 6px; border: 1px solid rgba(140,149,159,.4);
  background: inherit; color: inherit; }
.markdown-body pre.hx-code:hover .copy { opacity: 1; }
.markdown-body pre.hx-code code[data-lang]::after { content: attr(data-lang); position: absolute; top: 6px; right: 70px;
  font: 11px system-ui, sans-serif; color: #8c959f; opacity: .8; }

.markdown-body .diagram { margin-bottom: 16px; text-align: center; overflow-x: auto; }
.markdown-body .diagram pre.mermaid { background: transparent; }
.markdown-body .diagram svg { max-width: 100%; height: auto; }
@media (prefers-color-scheme: dark) { .markdown-body .diagram.graphviz svg { filter: invert(.9) hue-rotate(180deg); } }
.markdown-body .diagram-error { border: 1px solid #cf222e; border-radius: 6px; padding: 8px 12px; margin-bottom: 16px; }
.markdown-body video { max-width: 100%; }
.markdown-body .error { color: #cf222e; }
"#;

const APP_JS: &str = r#"
(() => {
  const content = document.getElementById('content');
  const status = document.getElementById('status');
  const dark = matchMedia('(prefers-color-scheme: dark)').matches;
  const VIDEO = /\.(mp4|webm|ogv|mov|m4v)(\?.*)?$/i;
  const AUDIO = /\.(mp3|ogg|oga|wav|flac|m4a)(\?.*)?$/i;
  mermaid.initialize({ startOnLoad: false, theme: dark ? 'dark' : 'default', securityLevel: 'strict' });

  function media(tag, src, alt) {
    const el = document.createElement(tag);
    el.src = src; el.controls = true; el.preload = 'metadata';
    if (alt) el.title = alt;
    return el;
  }

  async function postRender() {
    // ![alt](clip.mp4) and bare video/audio links become players, like GitHub attachments.
    content.querySelectorAll('img').forEach(img => {
      const src = img.getAttribute('src') || '';
      if (VIDEO.test(src)) img.replaceWith(media('video', src, img.alt));
      else if (AUDIO.test(src)) img.replaceWith(media('audio', src, img.alt));
    });
    content.querySelectorAll('p > a:only-child').forEach(a => {
      const href = a.getAttribute('href') || '';
      if (a.parentElement.childNodes.length !== 1 || a.textContent !== href) return;
      if (VIDEO.test(href)) a.parentElement.replaceWith(media('video', href));
      else if (AUDIO.test(href)) a.parentElement.replaceWith(media('audio', href));
    });
    content.querySelectorAll('[data-math-style]').forEach(el => {
      try {
        katex.render(el.textContent, el, { displayMode: el.dataset.mathStyle === 'display', throwOnError: false });
      } catch (e) { el.classList.add('error'); }
    });
    content.querySelectorAll('pre.hx-code').forEach(pre => {
      const b = document.createElement('button');
      b.className = 'copy'; b.textContent = 'Copy';
      b.onclick = () => {
        const text = Array.from(pre.querySelectorAll('.line'), l => l.textContent).join('');
        navigator.clipboard.writeText(text).then(() => { b.textContent = 'Copied'; setTimeout(() => b.textContent = 'Copy', 1200); });
      };
      pre.appendChild(b);
    });
    const diagrams = content.querySelectorAll('pre.mermaid');
    if (diagrams.length) {
      try { await mermaid.run({ nodes: diagrams }); } catch (e) { console.error(e); }
    }
  }

  // The page lives at the file's own path, so relative image and link URLs resolve like on GitHub.
  const path = decodeURIComponent(location.pathname);

  async function reload() {
    const y = scrollY;
    const r = await fetch('/_/render?path=' + encodeURIComponent(path));
    content.innerHTML = await r.text();
    await postRender();
    scrollTo(0, y);
  }

  function connect() {
    const es = new EventSource('/_/events');
    es.onopen = () => status.classList.remove('off');
    es.onerror = () => status.classList.add('off');
    es.addEventListener('changed', e => { if (e.data === path) reload(); });
    es.addEventListener('open', e => { if (e.data !== path) location.href = e.data.split('/').map(encodeURIComponent).join('/'); });
  }

  postRender().then(() => {
    if (location.hash) document.getElementById(decodeURIComponent(location.hash.slice(1)))?.scrollIntoView();
    connect();
  });
})();
"#;
