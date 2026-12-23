//! Optional local-only NWH module (src/net/nwh_private.rs).
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=DINURDOJK_UPDATE_PUBLIC_KEY_HEX");
    let nwh_private = Path::new("src/net/nwh_private.rs");
    println!("cargo:rerun-if-changed={}", nwh_private.display());
    println!("cargo:rustc-check-cfg=cfg(djk_nwh_private)");
    if nwh_private.is_file() {
        println!("cargo:rustc-cfg=djk_nwh_private");
    }
}
