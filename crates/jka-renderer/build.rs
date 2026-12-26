fn main() {
    // Use the one expansion produced by jka-client-core, including private modules.
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-env=DJK_SHADER_DIR={}", std::env::var("DEP_DJK_SHADERS_SHADER_DIR").expect("shader output"));
}
