//! Selects the Fluid Ninja implementation, like jka-client's NWH module.
//!
//! The real implementation lives in the private DinurdoJK-ninja repository,
//! checked out beside this one (`<parent>/DinurdoJK-ninja`, i.e.
//! `D:\Code\DinurdoJK-ninja` locally; CI clones it there from a secret). When
//! its `src/lib.rs` exists this sets `cfg(djk_ninja_private)` and lib.rs
//! includes it; otherwise lib.rs compiles `src/stub.rs`.
//!
//! The private path is fixed because `#[path]` takes a literal. After cloning
//! the private repository for the first time, touch this file (or run
//! `cargo clean -p jka-ninja`) so Cargo re-runs this script.
#[path = "../jka-client-core/bsp_surface_codegen.rs"]
mod bsp_surface_codegen;
#[allow(dead_code)]
#[path = "../jka-client-core/shader_source_codegen.rs"]
mod shader_source_codegen;
use std::{fs, path::Path};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(djk_ninja_private)");
    println!("cargo:rustc-check-cfg=cfg(djk_ninja_blood_engine)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../jka-client-core/bsp_surface_codegen.rs");
    println!("cargo:rerun-if-changed=../jka-client-core/shader_source_codegen.rs");
    // CI sets DINURDOJK_NINJA=1 after cloning the private repository, so a
    // restored stub-built cache re-runs this script instead of keeping the stub.
    println!("cargo:rerun-if-env-changed=DINURDOJK_NINJA");
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    // Must match the #[path] in src/lib.rs (relative to src/, one level deeper).
    let private = Path::new(&manifest).join("../../../DinurdoJK-ninja/src");
    let required = std::env::var("DINURDOJK_NINJA").is_ok_and(|v| v == "1");
    if required && !private.join("lib.rs").is_file() {
        panic!("DINURDOJK_NINJA=1 but {} is missing", private.join("lib.rs").display());
    }
    if private.join("lib.rs").is_file() {
        // Presence only: rustc's own dep-info already tracks every included file.
        println!("cargo:rerun-if-changed={}", private.join("lib.rs").display());
        println!("cargo:rustc-cfg=djk_ninja_private");
        // Expand the private templates in this crate's OUT_DIR; no private
        // source is written into the public repository or loaded at runtime.
        let bsp = private.join("slang/bsp");
        let public_module = Path::new(&manifest).join("../jka-client-core/src/shader_modules/slang/bsp/djk_shared/bsp_surface_family.slang");
        let hook = bsp.join("djk_shared/djk_surface_private_before_sun.slang");
        println!("cargo:rerun-if-changed={}", bsp.display());
        // Track the entire shared directory, including nested helpers and the relight family.
        let public_helpers = public_module.parent().expect("public BSP shared directory");
        println!("cargo:rerun-if-changed={}", public_helpers.display());
        // The BSP helpers include the Tidewater receiver from this family (`tidewater_shared/`).
        println!("cargo:rerun-if-changed={}", public_helpers.join("../../tidewater/djk_shared").display());
        let out = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("djk_ninja_bsp");
        // Old Ninja checkouts can predate these templates; only create output
        // for files actually present. Their old include_str paths still work.
        if bsp.is_dir() {
            fs::create_dir_all(&out).expect("create Ninja BSP output");
            for entry in fs::read_dir(&bsp).expect("read Ninja BSP templates") {
                let source = entry.expect("read Ninja BSP entry").path();
                if !source.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with("_private.slang")) { continue; }
                let raw = fs::read_to_string(&source).expect("read Ninja BSP source");
                let expanded = bsp_surface_codegen::expand(&raw, &source, &public_module, Some(&hook))
                    .unwrap_or_else(|e| panic!("expand Ninja BSP {}: {e}", source.display()));
                let expanded = shader_source_codegen::expand_ninja_helpers(&expanded, &source, public_helpers, &bsp.join("djk_shared"))
                    .unwrap_or_else(|e| panic!("expand Ninja BSP helpers {}: {e}", source.display()));
                let dest = out.join(source.file_name().unwrap());
                if fs::read(&dest).ok().as_deref() != Some(expanded.as_bytes()) {
                    fs::write(dest, expanded.as_bytes()).expect("write Ninja BSP output");
                }
            }
        }
        // Watch the directory so adding or removing the optional shader
        // reconfigures the facade without watching a missing path.
        let blood_dir = private.join("blood");
        if blood_dir.is_dir() {
            println!("cargo:rerun-if-changed={}", blood_dir.display());
            if private.join("slang/material/blood.slang").is_file() {
                println!("cargo:rustc-cfg=djk_ninja_blood_engine");
            }
        }
    }
}
