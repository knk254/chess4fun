use std::env;
use std::fs;
use std::path::Path;

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let abs = fs::canonicalize(&path)
                .unwrap_or(path)
                .to_string_lossy()
                .to_string();
            // Strip Windows verbatim prefix \\?\ if present
            let clean_abs = abs.strip_prefix(r"\\?\").unwrap_or(&abs).to_string();
            out.push((format!("/{}", rel), clean_abs));
        }
    }
}

fn mime_for(path: &str) -> &'static str {
    if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".json") {
        "application/json"
    } else {
        "application/octet-stream"
    }
}

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let dist_dir = Path::new(&manifest_dir).join("..").join("ui").join("dist");
    println!("cargo:rerun-if-changed={}", dist_dir.display());

    let mut files = Vec::new();
    if dist_dir.is_dir() {
        collect_files(&dist_dir, &dist_dir, &mut files);
        files.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, abs) in &files {
            println!("cargo:rerun-if-changed={}", abs);
        }
    }

    let mut code = String::from(
        "pub fn get_asset(path: &str) -> Option<(&'static str, &'static [u8])> {\n    match path {\n",
    );
    for (url_path, abs_path) in &files {
        let mime = mime_for(url_path);
        code.push_str(&format!(
            "        {:?} => Some(({:?}, include_bytes!({:?}))),\n",
            url_path, mime, abs_path
        ));
    }
    if files.iter().any(|(u, _)| u == "/index.html") {
        code.push_str("        \"/\" => get_asset(\"/index.html\"),\n");
    }
    code.push_str("        _ => None,\n    }\n}\n");

    let out_dir = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out_dir).join("embedded_ui.rs"), code).unwrap();
}
