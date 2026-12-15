//! Markdown to HTML: comrak (GFM), syntect code highlighting with line numbers,
//! and diagram fences (mermaid in the browser, graphviz through the `dot` binary).

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Write as _};
use std::hash::{Hash, Hasher};
use std::io::Write as _;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

use comrak::adapters::{CodefenceMeta, CodefenceRendererAdapter, SyntaxHighlightMeta, SyntaxHighlighterAdapter};
use comrak::options::Plugins;
use comrak::{Options, markdown_to_html_with_plugins};
use syntect::html::{ClassStyle, css_for_theme_with_class_style, line_tokens_to_classed_spans};
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};
use syntect::highlighting::ThemeSet;

const CLASS_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

fn syntax_set() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// CSS for code highlighting: a light theme, and a dark one under prefers-color-scheme.
pub fn highlight_css() -> String {
    let themes = ThemeSet::load_defaults();
    let light = css_for_theme_with_class_style(&themes.themes["InspiredGitHub"], CLASS_STYLE).unwrap_or_default();
    let dark = css_for_theme_with_class_style(&themes.themes["base16-ocean.dark"], CLASS_STYLE).unwrap_or_default();
    // The themes also style the block background; GitHub's CSS owns that.
    let strip = |css: String| css.replace(".hl-code {", ".hl-code-unused {");
    format!("{}\n@media (prefers-color-scheme: dark) {{\n{}\n}}\n", strip(light), strip(dark))
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn find_syntax(lang: &str) -> &'static SyntaxReference {
    let ss = syntax_set();
    let lang = lang.trim();
    let alias = match lang.to_ascii_lowercase().as_str() {
        "sh" | "shell" | "zsh" | "console" => "bash".to_string(),
        "js" | "jsx" | "ts" | "tsx" | "typescript" | "mjs" => "js".to_string(),
        "py" => "python".to_string(),
        "rs" => "rust".to_string(),
        "yml" => "yaml".to_string(),
        "scm" | "scheme" | "racket" | "steel" => "lisp".to_string(),
        "c++" => "cpp".to_string(),
        "golang" => "go".to_string(),
        other => other.to_string(),
    };
    if alias.is_empty() {
        return ss.find_syntax_plain_text();
    }
    ss.find_syntax_by_token(&alias)
        .or_else(|| ss.find_syntax_by_name(lang))
        .unwrap_or_else(|| ss.find_syntax_plain_text())
}

/// Parses `hl_lines=1,3-5` / `{hl_lines=[1, 3-5]}` / `hl_lines="1 3-5"` out of a fence's info string.
fn highlighted_lines(meta: &str) -> Vec<(usize, usize)> {
    let Some(i) = meta.find("hl_lines") else { return Vec::new() };
    let rest = &meta[i + "hl_lines".len()..];
    let rest = rest.trim_start().trim_start_matches(['=', ':']).trim_start();
    let rest = rest.trim_start_matches(['[', '"', '\'']);
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-' || c == ',' || c == ' ')).unwrap_or(rest.len());
    rest[..end]
        .split([',', ' '])
        .filter_map(|part| {
            let mut it = part.splitn(2, '-');
            let a: usize = it.next()?.trim().parse().ok()?;
            let b: usize = it.next().and_then(|b| b.trim().parse().ok()).unwrap_or(a);
            Some((a.min(b), a.max(b)))
        })
        .collect()
}

fn scope_classes(scope: &syntect::parsing::Scope) -> String {
    scope
        .build_string()
        .split('.')
        .map(|atom| format!("hl-{atom}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Highlights `code` and returns one self-contained HTML fragment per line.
fn highlight_lines(code: &str, lang: &str) -> Vec<String> {
    let syntax = find_syntax(lang);
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out = Vec::new();
    for line in code.split_inclusive('\n') {
        let mut html = String::new();
        // Reopen the scopes still open from the previous line, so each line stands alone.
        for scope in stack.as_slice() {
            let _ = write!(html, "<span class=\"{}\">", scope_classes(scope));
        }
        let text = line.strip_suffix('\n').unwrap_or(line);
        let spans = state
            .parse_line(line, syntax_set())
            .ok()
            .and_then(|ops| line_tokens_to_classed_spans(line, &ops, CLASS_STYLE, &mut stack).ok())
            // Op offsets count the newline, so highlight the whole line, then drop the newline.
            .map(|(s, _)| match s.rfind('\n') {
                Some(i) => format!("{}{}", &s[..i], &s[i + 1..]),
                None => s,
            });
        match spans {
            Some(s) => html.push_str(&s),
            None => html.push_str(&escape(text)),
        }
        for _ in 0..stack.len() {
            html.push_str("</span>");
        }
        out.push(html);
    }
    out
}

struct Highlighter;

impl SyntaxHighlighterAdapter for Highlighter {
    fn write_highlighted(&self, output: &mut dyn fmt::Write, h: &SyntaxHighlightMeta<'_>) -> fmt::Result {
        let marked = highlighted_lines(h.meta);
        for (i, line) in highlight_lines(h.code, h.lang).iter().enumerate() {
            let n = i + 1;
            let class = if marked.iter().any(|&(a, b)| n >= a && n <= b) { "line hl" } else { "line" };
            write!(output, "<span class=\"{class}\"><span class=\"ln\" data-n=\"{n}\"></span>{line}\n</span>")?;
        }
        Ok(())
    }

    fn write_pre_tag(
        &self,
        output: &mut dyn fmt::Write,
        _h: &SyntaxHighlightMeta<'_>,
        attributes: BTreeMap<&str, Cow<'_, str>>,
    ) -> fmt::Result {
        output.write_str("<pre class=\"hx-code\"")?;
        for (k, v) in attributes {
            if k != "class" {
                write!(output, " {}=\"{}\"", k, escape(&v))?;
            }
        }
        output.write_str(">")
    }

    fn write_code_tag(
        &self,
        output: &mut dyn fmt::Write,
        h: &SyntaxHighlightMeta<'_>,
        _attributes: BTreeMap<&str, Cow<'_, str>>,
    ) -> fmt::Result {
        if h.lang.is_empty() {
            output.write_str("<code>")
        } else {
            write!(output, "<code class=\"language-{}\" data-lang=\"{}\">", escape(h.lang), escape(h.lang))
        }
    }
}

struct Mermaid;

impl CodefenceRendererAdapter for Mermaid {
    fn write(&self, output: &mut dyn fmt::Write, f: &CodefenceMeta<'_>) -> fmt::Result {
        write!(output, "<div class=\"diagram\"><pre class=\"mermaid\">{}</pre></div>", escape(f.code))
    }
}

struct Graphviz;

fn graphviz_cache() -> &'static Mutex<HashMap<u64, Result<String, String>>> {
    static CACHE: OnceLock<Mutex<HashMap<u64, Result<String, String>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn run_dot(code: &str) -> Result<String, String> {
    let mut child = Command::new("dot")
        .arg("-Tsvg")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run `dot` (install Graphviz): {e}"))?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let input = code.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let svg = String::from_utf8_lossy(&out.stdout);
    // Drop the XML prolog and doctype; keep the <svg> element only.
    Ok(svg.find("<svg").map(|i| svg[i..].to_string()).unwrap_or_else(|| svg.to_string()))
}

impl CodefenceRendererAdapter for Graphviz {
    fn write(&self, output: &mut dyn fmt::Write, f: &CodefenceMeta<'_>) -> fmt::Result {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        f.code.hash(&mut hasher);
        let key = hasher.finish();
        let cached = graphviz_cache().lock().unwrap().get(&key).cloned();
        let result = cached.unwrap_or_else(|| {
            let r = run_dot(f.code);
            graphviz_cache().lock().unwrap().insert(key, r.clone());
            r
        });
        match result {
            Ok(svg) => write!(output, "<div class=\"diagram graphviz\">{svg}</div>"),
            Err(e) => write!(
                output,
                "<div class=\"diagram-error\"><strong>Graphviz error:</strong> {}<pre>{}</pre></div>",
                escape(&e),
                escape(f.code)
            ),
        }
    }
}

pub fn render(markdown: &str) -> String {
    let mut options = Options::default();
    let ext = &mut options.extension;
    ext.strikethrough = true;
    ext.table = true;
    ext.autolink = true;
    ext.tasklist = true;
    ext.footnotes = true;
    ext.alerts = true;
    ext.math_dollars = true;
    ext.math_code = true;
    ext.superscript = false;
    ext.header_id_prefix = Some(String::new());
    ext.front_matter_delimiter = Some("---".to_string());
    ext.description_lists = true;
    options.render.r#unsafe = true; // raw HTML (<video>, <details>, <img width>): GitHub allows a sanitized subset
    options.render.github_pre_lang = false;
    options.render.sourcepos = true;
    options.render.tasklist_classes = true;
    options.render.figure_with_caption = false;

    let mermaid = Mermaid;
    let graphviz = Graphviz;
    let highlighter = Highlighter;
    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&highlighter);
    plugins.render.codefence_renderers.insert("mermaid".into(), &mermaid);
    for lang in ["dot", "graphviz", "gv"] {
        plugins.render.codefence_renderers.insert(lang.into(), &graphviz);
    }
    markdown_to_html_with_plugins(markdown, &options, &plugins)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hl_lines_forms() {
        assert_eq!(highlighted_lines("{hl_lines=[1, 3-5]}"), vec![(1, 1), (3, 5)]);
        assert_eq!(highlighted_lines("hl_lines=\"2 4\""), vec![(2, 2), (4, 4)]);
        assert!(highlighted_lines("title=x").is_empty());
    }

    #[test]
    fn code_has_line_numbers() {
        let html = render("```rust\nfn main() {\n    let s = \"a\nb\"; // c\n}\n```\n\n```python\ndef f(n):\n    return n\n```\n");
        assert!(html.contains("data-n=\"1\""));
        assert!(html.contains("data-n=\"4\""));
        assert_eq!(html.matches("<span").count(), html.matches("</span>").count());
    }

    #[test]
    fn gfm_basics() {
        let html = render("| a | b |\n|---|--:|\n| 1 | 2 |\n\n- [x] done\n\n> [!NOTE]\n> hi\n\n$x^2$\n");
        assert!(html.contains("<table"));
        assert!(html.contains("type=\"checkbox\""));
        assert!(html.contains("markdown-alert"));
        assert!(html.contains("data-math-style"));
    }
}
