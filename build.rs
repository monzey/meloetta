#[path = "src/build_version.rs"]
mod build_version;

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-env-changed=MELOETTA_VERSION");
    let explicit = env::var("MELOETTA_VERSION").ok();
    let version = build_version::resolve(explicit.as_deref(), env!("CARGO_PKG_VERSION"));
    println!("cargo:rustc-env=MELOETTA_VERSION={version}");

    let dist = Path::new("dashboard/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut assets = String::from("const ASSETS: &[(&str, &str, &[u8])] = &[\n");
    if dist.join("index.html").is_file() {
        add_asset(
            &mut assets,
            dist,
            &dist.join("index.html"),
            "text/html; charset=utf-8",
        );
        for entry in fs::read_dir(dist.join("assets")).expect("Vite assets") {
            let path = entry.expect("Vite asset").path();
            let content_type = match path.extension().and_then(|ext| ext.to_str()) {
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                _ => continue,
            };
            add_asset(&mut assets, dist, &path, content_type);
        }
    }
    assets.push_str("];\n");
    let out = env::var_os("OUT_DIR").expect("Cargo build directory");
    fs::write(Path::new(&out).join("dashboard_assets.rs"), assets).expect("write assets");
}

fn add_asset(assets: &mut String, root: &Path, path: &Path, content_type: &str) {
    let name = path.strip_prefix(root).expect("relative asset path");
    let path = path.canonicalize().expect("resolve asset");
    assets.push_str(&format!(
        "({name:?}, {content_type:?}, include_bytes!({path:?})),\n"
    ));
}
