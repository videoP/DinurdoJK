# World shader specialization / cache contract

The **active pipeline** is specialized with WGSL `override` constants. Disabled
features must be compile-time dead, not retained behind per-pixel uniform flags.

## Adding or changing a feature

1. Add its setting-to-`WorldShaderVariantKey` mapping in `settings.rs`.
2. Add its WGSL `override` and guarded implementation. If the shader introduces
   different bindings / generated WGSL, ensure its key also distinguishes its
   shader module and pipeline layout.
3. Add the compile constant in `WorldShaderVariantKey::compilation_constants`.
4. Define which pass uses the feature in `WorldPassPipelineIdentity::new`.
   Normalize a flag only if that pass **actually compiles with it disabled**.
5. If the setting changes GPU textures but not shader compilation, rebuild only
   the resources. Format/MSAA transitions must rebuild their compatible PSOs.
6. Run the `shader_audit` and pass identity regression tests. Verify output,
   including planar reflections, transparent materials, fog, and Legacy dlights.

## Runtime behavior

- Cache identity = exact pass + effective compile-time feature key + native PSO
  state + scene target format + sample count. The cache never stores a universal
  all-features shader. It reuses actual GPU `RenderPipeline` objects.
- A new variant only compiles missing PSOs and atomically activates once all
  passes have completed. Prior complete variants remain usable meanwhile.
- A superseded pending job checks cancellation *between* native PSOs. Native
  `create_render_pipeline` calls are never interrupted in progress.
- The reuse catalog is a cold-path snapshot from the current map's retained
  variants. Scene-format/MSAA changes rebuild the complete set and invalidate
  previous variants. Shader source/layout changes at runtime need their own
  identity/generation, not merely a reused settings key.

The cache does not eliminate the cost of a genuinely new, complex NVIDIA/Vulkan
fragment shader permutation. Native persistent pipeline caches are separate.

## Stage programs (r_fragmentShaderMode 3/4)

`programs.rs` derives structural vertex recipes from the uploaded material.
Numeric parameters and texture handles stay in uniforms/bind groups. Mode 3
shares basic/enhanced shader families with uniform material choices; mode 4
generates matching interfaces and unrolls only the encountered operations.

`program_key` and `program_variant` are the authoritative classification and
effective base-pass dependencies. Non-snow stages can drop snow deformation;
stages without PBR companions/detail/planar operations can drop those features.
Reflected views and authored fog/dlight/glow redraws retain their existing pass
implementations. Settings outside the experimental envelope retain mode 1.

The program tag and vertex recipe are part of material/cache/binding identity.
General pass cache identities normalize the mode policy out; managed base passes
retain their actual program tag and effective feature key. Sorting compares that
same identity. A mode switch activates the new complete variant atomically.

Generated source reuses the checked-in WGSL equations. Wave evaluation uses the
same evaluator in the vertex stage and a flat varying in the fragment stage.
All linked base/redraw position outputs must agree for depth-equal rendering.

`perfsample` and `renderperf` report requested/active modes and actual base-pass
program binds. Cold `[WORLD STAGE RECIPES]` logs report recipe/program-pair/PSO
counts and fallback reasons. These counts distinguish prepared recipes, bound
programs and GPU execution; none is a measurement of shader speed.

## Shader input format A/B (r_shaderInputMode 0..4)

Independent of `r_fragmentShaderMode` and part of the world variant/PSO key.
All choices are session-only. Mode 3 is the default selection. Without the native
Vulkan opt-in, the default uses WGSL.

- 0: unchanged WGSL with WGPU specialization constants.
- 1: Naga emits stage-specific SPIR-V; Khronos validates newly emitted bytes;
  WGPU imports and validates on submission. No separate Naga round-trip check.
- 2: experimental Vulkan native passthrough of Khronos-validated stage bytes.
- 3: mode 2 plus Khronos `spirv-opt` performance passes, followed by validation.
- 4: mode 1 plus Khronos `spirv-opt` performance passes, followed by validation.

Modes 2/3 require `JKA_EXPERIMENTAL_NATIVE_SPIRV=1` before device creation and
`PASSTHROUGH_SHADERS` support. Only common minimal/generated world entry pairs
on the exact registered lean BSP layout are eligible. Other layouts and RT
remain on WGSL. WGPU 30 packs native Vulkan descriptors in ascending binding
order; native compilation uses that physical mapping from the actual layout.
Safe import retains logical binding numbers. Both preserve the existing NDC
Y convention. Neither a SPIR-V validator nor WGPU error scopes can guarantee
native driver safety; the earlier NVIDIA access violation is not proven fixed.
Do not enable native modes for untrusted shaders or cache contents. Cache
checksums detect accidental corruption, not hostile local modifications.

The v5 stage cache keys on mode, native binding map, stage, source, entry point
and reachable specialization constants. Each entry point's dependency list
is cached separately and reused across modes. Native cache hits are revalidated
by Khronos before passthrough. Stage compilation or validation failures reject
the affected stage and fall back to WGSL. Pipeline validation failures use a
WGSL pipeline and leave reusable stages in the cache.
The Khronos tools are built into the application via the `spirv-tools` crate;
no `spirv-val.exe` or `spirv-opt.exe` is required at runtime.

This is still a first-use persistent cache, not exhaustive build-time shader
precompilation. Existing WGSL fallback modules may still be created. Native
pipeline compilation and all other shader subsystems are unchanged. Benchmark
cold and warm runs independently, including actual native pair counts and
fallback reasons. Re-evaluate the native mapping if upgrading WGPU/HAL.
