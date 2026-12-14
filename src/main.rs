//! md-hx-server: renders a Markdown file to a standalone HTML page on stdout.

mod render;

fn main() {
    let path = std::env::args().nth(1).expect("usage: md-hx-server FILE.md");
    let md = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    print!(
        "<!DOCTYPE html>\n<meta charset=\"utf-8\">\n<style>\n{}</style>\n{}",
        render::highlight_css(),
        render::render(&md)
    );
}
