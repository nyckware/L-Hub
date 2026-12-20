use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    generate_embedded_tomls(
        &manifest_dir.join("../../devices"),
        &out_dir.join("builtin_catalog.rs"),
        "BUILTIN_TOMLS",
    );

    generate_embedded_tomls(
        &manifest_dir.join("../../locales"),
        &out_dir.join("builtin_locales.rs"),
        "BUILTIN_LOCALES",
    );
}

fn generate_embedded_tomls(dir: &Path, dest: &Path, const_name: &str) {
    println!("cargo:rerun-if-changed={}", dir.display());

    let mut toml_files = Vec::new();
    collect_tomls(dir, &mut toml_files);
    toml_files.sort();

    let mut code = format!("const {const_name}: &[(&str, &str)] = &[\n");
    for path in &toml_files {
        println!("cargo:rerun-if-changed={}", path.display());
        let rel = path
            .strip_prefix(dir)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let abs = fs::canonicalize(path).unwrap();
        code.push_str(&format!(
            "    ({:?}, include_str!({:?})),\n",
            rel,
            abs.to_string_lossy()
        ));
    }
    code.push_str("];\n");

    fs::write(dest, code).unwrap();
}

fn collect_tomls(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_tomls(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            out.push(path);
        }
    }
}
