mod shader_source_codegen;
use std::{env, fs, path::{Path, PathBuf}};

fn main() {
    println!("cargo:rustc-env=DJK_SHADER_DIR={}", env::var("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:shader_dir={}", env::var("OUT_DIR").expect("OUT_DIR"));
    // Only shader inputs rerun this script: the shader library, the templates
    // the manifest names, and the optional private NWH module. Ordinary Rust
    // edits under src skip it. The build timestamp lives in the binary crate.
    println!("cargo:rerun-if-changed=src/shader_modules");
    if let Ok(manifest) = fs::read_to_string("src/shader_modules/manifest.txt") {
        for line in manifest.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            for root in ["src", "../jka-client-game/src"] {
            if Path::new(root).join(line).is_file() {
                println!("cargo:rerun-if-changed={root}/{line}");
            }
        }
        }
    }
    println!("cargo:rerun-if-changed=shader_source_codegen.rs");
    println!("cargo:rerun-if-changed=bsp_surface_codegen.rs");
    shader_source_codegen::generate(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_shaders"),
    ).expect("expand shared WGSL source modules");
    shader_source_codegen::generate_slang(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_slang"),
    ).expect("expand shared Slang source modules");
}
