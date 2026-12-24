# Shared shader sources

## Slang (`slang/`)

The game's shaders. `build.rs` expands the shared fragments of each family
(`#include "djk_shared/<name>.slang"`) into `$OUT_DIR/djk_slang/`; Rust embeds the
result and the Slang compiler DLL turns it into SPIR-V (Vulkan) or HLSL and DXIL
(DX12) at run time, with a disk cache. Files whose header says "Ported from WGSL"
are the source now: edit them directly. The `generate_*.py` scripts beside them
made the first version from WGSL files that no longer exist (git history before
2026-12-23), so they cannot be rerun; `sky_weather/generate_blue_water.py` still
can, its source is in `vendor/`.

There is no WGSL fallback. A shader that does not compile logs its error and the
pipeline is created from an empty module, which wgpu rejects by name.

## WGSL fragments

Only the Ninja volumetric smoke (HVOL) passes still use this. `manifest.txt` lists
their templates, relative to `src/`; `shader_source_codegen.rs` expands
`// @djk-include <file>.wgsl#<section>` lines into `$OUT_DIR/djk_shaders/`. A library
file holds each section between `// @djk-section <name>` and `// @djk-endsection`;
sections cannot nest, and a template includes one at most once.
