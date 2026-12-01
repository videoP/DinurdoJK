//! Compile upstream PresentMon PresentData (vendor/presentmon, unmodified
//! v2.3.0) plus the C ABI bridge into a static library linked into the game.
//! A separate crate so this C++ only rebuilds when its own sources change,
//! not on every jka-client source edit.
use std::env;

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=../../vendor/presentmon");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let pd = "../../vendor/presentmon/PresentData";
    // Source list and flags from upstream PresentData.vcxproj (as the former
    // CMake bridge project used); no ETW decoding is reimplemented here.
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .include(pd)
        .include("native")
        .files([
            "native/bridge.cpp".to_owned(),
            format!("{pd}/Debug.cpp"),
            format!("{pd}/GpuTrace.cpp"),
            format!("{pd}/PresentMonTraceConsumer.cpp"),
            format!("{pd}/TraceConsumer.cpp"),
            format!("{pd}/PresentMonTraceSession.cpp"),
        ])
        .define("WIN32_LEAN_AND_MEAN", None)
        .define("NOMINMAX", None)
        .define("UNICODE", None)
        .define("_UNICODE", None)
        .define("_WIN32_WINNT", "0x0A00")
        .define("NTDDI_VERSION", "0x0A000000")
        // Release configuration in every Cargo profile, as the CMake build had:
        // upstream's verbose trace (on without NDEBUG) prints to stdout and its
        // Debug.cpp switch casts don't build with current MSVC.
        .define("NDEBUG", None)
        .define("PRESENTMON_ENABLE_DEBUG_TRACE", "0")
        .flag("/EHsc")
        .flag("/bigobj")
        .flag("/FIcondition_variable")
        // Upstream code is compiled as-is; its warnings are not ours to fix.
        .warnings(false)
        .compile("djk_presentmon");
    for lib in ["advapi32", "tdh", "user32", "shell32"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
