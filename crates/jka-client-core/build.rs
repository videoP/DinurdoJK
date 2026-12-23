mod shader_source_codegen;
use std::{env, fs, path::{Path, PathBuf}};

fn main() {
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
    println!("cargo:rerun-if-env-changed=DINURDOJK_UPDATE_PUBLIC_KEY_HEX");
    shader_source_codegen::generate(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_shaders"),
    ).expect("expand shared WGSL source modules");
    shader_source_codegen::generate_slang(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("djk_slang"),
    ).expect("expand shared Slang source modules");
    build_slang_bsp_fragment();
}

fn build_slang_bsp_fragment() {
    const SOURCE: &str = "src/shader_modules/materials/bsp_minimal.slang";
    println!("cargo:rerun-if-changed={SOURCE}");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    // Normal builds never execute Slang. Refresh the reviewed SPIR-V artifacts
    // explicitly with tools/slang_integration/compile_minimal_spirv.ps1.
    // Absolute paths: the table is included by source files whose
    // CARGO_MANIFEST_DIR may not be this crate's.
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let artifacts: Vec<_> = (0..3).map(|recipe| format!(
        "include_bytes!({:?}) as &[u8]",
        format!("{manifest}/src/shader_modules/materials/slang-bsp-minimal-{recipe}.spv")
    )).collect();
    let table = format!("const MODULES: Option<[&[u8]; 3]> = Some([{}]);", artifacts.join(", "));
    // DXIL is not automatically trusted just because slangc compiled it.
    // Only fixed first-party source-tree paths are embedded; the runtime
    // requires a reviewed SHA-256 allowlist entry before passthrough.
    // Watch the directory so adding an optional artifact triggers a rebuild
    // without marking each missing artifact as a stale build input.
    println!("cargo:rerun-if-changed=src/shader_modules/materials");
    let mut dxil = Vec::new();
    for recipe in 0..3 {
        let filename = format!("src/shader_modules/materials/slang-bsp-minimal-{recipe}.dxil");
        if Path::new(&filename).is_file() {
            dxil.push(format!("Some(include_bytes!({:?}) as &[u8])", format!("{manifest}/{filename}")));
        } else {
            dxil.push("None".to_owned());
        }
    }
    let table = format!("{table}\nconst DXIL_MODULES: [Option<&[u8]>; 3] = [{}];", dxil.join(", "));
    fs::write(out.join("slang_bsp_minimal.rs"), table).expect("write Slang BSP fragment table");
}
