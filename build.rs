// Embeds vendor/katex/fonts/*.woff2 as a lookup function (see src/page.rs).
use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/katex/fonts");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut arms = String::new();
    let mut names: Vec<_> = fs::read_dir(&dir)
        .expect("vendor/katex/fonts missing: run scripts/vendor.sh")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.ends_with(".woff2"))
        .collect();
    names.sort();
    for n in names {
        arms.push_str(&format!(
            "        \"katex/fonts/{n}\" => Some((include_bytes!(\"{}\").as_slice(), \"font/woff2\")),\n",
            dir.join(&n).display()
        ));
    }
    let code = format!(
        "fn katex_font(name: &str) -> Option<(&'static [u8], &'static str)> {{\n    match name {{\n{arms}        _ => None,\n    }}\n}}\n"
    );
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("katex_fonts.rs"), code).unwrap();
}
