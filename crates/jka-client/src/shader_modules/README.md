# Shared shader source modules

These are authoritative WGSL **source fragments**, not complete shaders or standalone SPIR-V libraries. The game still passes complete, ordinary WGSL to its existing composer, Naga, and wgpu. There is no runtime include resolver or new compiler dependency.

A template in `src/` references a named section at its original declaration position:

```wgsl
// @djk-include lighting/brdf.wgsl#distribution_ggx
```

The corresponding library file contains the section between `// @djk-section distribution_ggx` and `// @djk-endsection`. A section can contain several adjacent declarations. Its contents are inserted as written, excluding marker lines. An entry-point attribute on a preceding template line remains at that position. Do not insert nested directives in a section. A template may include a given section only once.

`manifest.txt` lists templates, relative to `src/`. The existing client `build.rs` invokes `shader_source_codegen.rs` to expand these into `$OUT_DIR/djk_shaders/`, using the same relative paths. The Rust loader uses `include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/<path>"))`. Static embeds, runtime composition, and shader tests must consume the expanded source, not the template. Modules are watched by the existing Cargo `src` change tracking. Output files are rewritten only when their bytes change.

## Module boundaries

- `common/`: common hash algorithms.
- `materials/`: authored texture/wave stages, additive and legacy color paths, PBR surface sampling, model disintegration.
- `lighting/`: BRDF, baked/dynamic lighting, shared light interfaces, shadow sampling/receivers, fog, reflections and model lighting.
- `geometry/`: camera interfaces, world vertices, sky, skinning/model passes and grass.
- `post/`, `ui/`, `effects/`, `weather/`, `diagnostics/`: shared code in those respective families.

Some sections are pure functions; others intentionally depend on the consumer's existing types, globals, helper functions, or entry-point attributes. Do not treat all sections as separately compilable libraries. In particular, do not move `@group`/`@binding` declarations, introduce resource aliases, or generalize different host ABIs just because the names match. Check all consuming shaders before changing a shared section. Keep genuinely different legacy/minimal/enhanced behaviors separate until verified.

The initial extraction preserved every assembled source byte-for-byte, including declaration order, comments, and line endings. Future functional edits can intentionally change those bytes. The external handoff's verifier and SHA-256 baseline are intended to verify the initial migration only.

## Slang BSP fragments

`materials/bsp_minimal.slang` is the source for the three optional opaque BSP fragment recipes. Ordinary builds embed the validated `materials/slang-bsp-minimal-*.spv` outputs compiled with Slang 2026.8 at `-O2`. Normal Cargo builds do not invoke a compiler. When editing the Slang source, use `tools/slang_integration/compile_minimal_spirv.ps1` with an explicit developer SDK path; validate and review all three generated modules before refreshing the bundled outputs together. Runtime-generated Vulkan BSP fragments use the pinned in-process compiler DLL and optimizer DLL in `DinurdoJK/dependencies`. The game uses the Slang modules only when `r_shaderInputMode 5` is selected and the active BSP material qualifies.

## Relationship to modular SPIR-V

This source layer is independent of the experimental Vulkan SPIR-V linker. Its existing pure BRDF group uses the same function names as `lighting/brdf.wgsl`. The compiled library cache still needs to establish safe dependency closure, specialization and physical bindings for each group. No compiled-size, pipeline-latency or FPS improvement is claimed merely from this source extraction. Keep the default WGSL path as parity reference.
