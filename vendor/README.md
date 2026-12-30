# SMAA vendor

The client uses the published **smaa 0.21.0** release from crates.io. Its Rust
implementation, GLSL shaders, lookup tables, README and license are unchanged.
Only `Cargo.toml` and `Cargo.toml.orig` disable WGPU's default features. The
upstream `glsl` input feature remains enabled; the client selects Vulkan/DX12.

Published archive:
`https://static.crates.io/crates/smaa/smaa-0.21.0.crate`

Archive SHA-256:
`70f1733b8fc96f93ad2ed99e81f6a3f1fc58a23ad1d8d764ed70016911005c27`

The source is included in this checkout, so normal builds are offline. Both
PowerShell builders call `scripts/ensure-smaa-vendor.ps1`. If the vendor is
missing, the helper copies Cargo's cached upstream source, or downloads and
verifies the pinned archive before installing it from a staging directory.
Already-correct manifests are not rewritten. Incomplete or incorrect vendor
trees cause an explicit error. GLSL input support and WGPU 30 are checked.

# wgpu-core vendor

`wgpu-core-30.0.1` is the crates.io release with one change in
`src/device/queue.rs` (`prepare_surface_texture_for_present`, marked
"DinurdoJK patch"). It is wired in through `[patch.crates-io]` in the root
`Cargo.toml`.

wgpu 30 added a step to `Queue::present` that moves the surface texture to
PRESENT and skips its own queue submit when nothing changed. PRESENT is not an
"ordered" texture use on Vulkan, so the tracker always reports a
PRESENT -> PRESENT transition. The skip never fires, and every frame pays a
redundant barrier plus a second `vkQueueSubmit`: about 20 us per present.
That is about 6% FPS on mp/ffa3 at roughly 2500 fps. The patch drops that no-op
transition. Clearing a never-rendered surface still works as upstream intends.

Measured 2026-10-11 with a bare clear+present loop (Vulkan, Immediate):
wgpu 29 present 72 us, wgpu 30 present 93 us, wgpu 30 patched present 72 us.
Remove the vendor and the patch entry once upstream wgpu fixes this.

# wgpu-hal vendor

`wgpu-hal-30.0.1` is the crates.io release with one change in
`src/vulkan/descriptor.rs` (`create_descriptor_pool`, marked "DinurdoJK
patch"). It is wired in through `[patch.crates-io]` in the root `Cargo.toml`.

wgpu-core's `Device::new` always creates an empty bind group layout, and
wgpu-hal's `register_layout` creates a descriptor pool up front for every new
layout type. For an empty layout every pool-size count is zero, so
`vkCreateDescriptorPool` was called with `poolSizeCount = 0`, which is invalid
usage. Some Intel Vulkan drivers (`igvk64.dll`, `iigd_dch` package) fault inside
that call, crashing every launch with `0xC0000005` at `igvk64.dll+0x6181c6`
during renderer init (minidumps 2026-10-12). The patch adds one placeholder
`UNIFORM_BUFFER` pool size when the list would be empty.
Remove the vendor and the patch entry once upstream wgpu fixes this.

Second change, in `src/vulkan/swapchain/native.rs` (`create_swapchain`, marked
"DinurdoJK patch"): on Windows, upstream creates an acquire fence for every
swapchain and makes each `acquire_texture` wait on it on the CPU (added for
vsync pacing, gfx-rs/wgpu#8310 and #8354). With IMMEDIATE/MAILBOX that wait
blocked the render thread until the presentation engine released the image:
on an Intel UHD 630 window the GPU worked ~2 ms per frame while acquire took
~7 ms, about half of TaystJK's Vulkan FPS with the same present mode and image
count. TaystJK passes only a semaphore. The patch keeps the fence for FIFO and
FIFO_RELAXED only. `JKA_VK_ACQUIRE_FENCE=1` restores upstream behaviour.

Third change, diagnostic only, in `src/vulkan/adapter.rs` (`open_with_callback`)
and `src/vulkan/device.rs` (`create_render_pipeline`, `log_shader_stats`), marked
"DinurdoJK patch": with `DINURDO_VK_SHADER_STATS=1` the device enables
`VK_KHR_pipeline_executable_properties`, creates render pipelines with
`CAPTURE_STATISTICS`, and prints each stage's driver statistics to stderr
(`[VK SHADER STATS] <label> FS: Register Count=128, Binary Size=...`). This is how
shader register pressure is measured without Nsight (NVIDIA reports registers;
it offers no internal representations). Without the variable nothing changes.
Example: `blue-water-gpu` test `surface_register_stats`.

Fourth change, in `src/dx12/mod.rs` (`CommandEncoder::raw_command_list`,
marked "DinurdoJK patch"): a borrow-only accessor for the recording
`ID3D12GraphicsCommandList`, used by the vendored `dlss_wgpu` DX12 path to
record NGX DLSS. wgpu 30 exposes no public way to reach it. Descriptor heaps
are set per pass in wgpu-hal DX12, so NGX changing them in a pass-free encoder
is harmless.

## NVIDIA key query clobbers `rdi` (2026-12-22)

`src/vulkan/pipeline_binaries.rs` calls `vkGetPipelineKeyKHR` only through
`call_get_key`. NVIDIA 32.0.16.2101 returns from the global key query with the low
32 bits of the callee-saved register `rdi` zeroed (checked with a debugger before and
after the call). The game then crashed at startup on Vulkan whenever rustc kept a live
pointer in `rdi` there. Keep the wrapper `inline(never)`.

# winit vendor

`winit-0.30.13` is the crates.io release with one change in
`src/platform_impl/windows/event_loop.rs` (`handle_raw_input`, marked
"DinurdoJK patch"). It is wired in through `[patch.crates-io]` in the root
`Cargo.toml`.

Upstream tests `has_flag(usFlags, MOUSE_MOVE_RELATIVE)`, but
`MOUSE_MOVE_RELATIVE` is 0, so the test is always true and
`MOUSE_MOVE_ABSOLUTE` raw reports (Remote Desktop, NoMachine, VMs, tablets:
`lLastX/lLastY` are 0..65535 positions) were delivered as
`DeviceEvent::MouseMotion` deltas. On a remote session the view spun at
"sensitivity 999999999" and pinned the pitch. The patch converts absolute
reports to the pixel delta from the previous absolute position (reset on focus)
and leaves relative reports untouched.
Remove the vendor and the patch entry once upstream winit fixes this.

wgpu-core also has a draw-validation patch in `src/command/render.rs`
(`VertexState`) and `src/command/bind.rs` (`BindGroupManager::last_assigned`),
both marked "DinurdoJK patch". wgpu 30 defers `set_vertex_buffer` to the next
draw. Each draw runs `VertexState::validate`, which scans all 16 vertex slots
and the bind-group slots, and `VertexState::flush`, which scans all 16 slots
again even when nothing changed. Render passes are replayed in
`CommandEncoder::finish`, so that is where the cost shows up. The patch keeps
two bitmasks of assigned and dirty slots, and scans the bind-group slots from
the end. Validation and the HAL calls are unchanged.

Measured 2026-10-14 with a headless AMJH3TE-shaped microbench (Vulkan, RTX 3060,
900 draws, 48 pipelines, 640 bind groups, 40 multi-draws): `finish` took
311-315 us on wgpu 29, 326-333 us on wgpu 30, and 315-319 us patched.
Remove this patch once upstream wgpu tracks vertex slots without per-draw scans.

wgpu-core also has a second DinurdoJK patch in `src/instance.rs`:
`Instance::new` logs "failed to create <backend> backend" at `warn` instead of
`debug`, so the reason a backend is unavailable reaches latest.log (otherwise
`create_surface` only reports "any enabled backend: {}").

wgpu-core also reuses upload buffers on Vulkan (`StagingPool` in
`src/resource.rs`, "DinurdoJK patch"). Upstream creates, binds and destroys one
staging buffer per queue write. `StagingBuffer::new_pooled` takes an idle one from
the device, and dropping the `FlushedStagingBuffer` returns it, which already waits
for the submission that reads it. Sizes are powers of two from 4 KiB to 1 MiB; idle
buffers are capped at about 20 MiB. Reused buffers hold old bytes, so only the queue
write paths, which fill everything they copy, use the pool. `mapped_at_creation`,
ray tracing and indirect validation still use `StagingBuffer::new`. DX12 is unchanged.

Measured 2026-12-30, old and new code swapped every 50 frames in one hidden `-Fast`
run (RTX 3060): about 6 us of CPU per frame at the t1_sour spot (3 uploads, 470 KiB)
and about 9 us in a two-player ffa3 duel (5-7 uploads). ffa3 standing still has no
uploads over 4 KiB. Frame time did not change measurably. Copying the bytes is most of
what is left.

# dlss_wgpu vendor

`dlss_wgpu-6.0.0` is the crates.io release (archive SHA-256
`c6d49749f048ae6512153417e1ca603417620f6024132a4bb6d7a52f138a8bea`, matching
`Cargo.lock`) without its `Dockerfile` and `Cargo.lock`. Only used by the
optional `nvidia-dlss` feature (`build.ps1 -Fast -Dlss`). Wired in through
`[patch.crates-io]`.

One change, marked "DinurdoJK patch": `DlssRenderPreset` (`src/nvsdk_ngx.rs`)
and `DlssSdk::set_render_preset` (`src/sdk.rs`) set NGX's
`DLSS.Hint.Render.Preset.*` parameter so the menu can pick the DLSS model
(E/F CNN, J/K transformer, L/M second-generation transformer). Upstream has no
preset API.

Second change (Patch20 `0001-dinurdojk-dlss-dx12.patch`, 2026-11-03): a D3D12
backend for Super Resolution/DLAA, chosen at runtime in `DlssSdk::new`
(`NgxBackend` in `src/sdk.rs`, NGX D3D12 calls in `src/dx12.rs`). Needs the
wgpu-hal `raw_command_list` accessor above and the `windows` 0.62 crate (same
version wgpu-hal uses). NGX records into its own fresh wgpu encoder; resource
states come from the existing `barrier_list` transitions (wgpu's `RESOURCE`
maps to D3D12 `NON_PIXEL_SHADER_RESOURCE`, `STORAGE_READ_WRITE` to UAV). Ray
Reconstruction stays Vulkan-only. Drops now wait via `Device::poll` instead
of `vkDeviceWaitIdle`. See `DX12_INTEGRATION.md`.

`Cargo.lock` pins `bindgen 0.73.2` to `prettyplease 0.3.0`: Cargo otherwise
pairs it with `prettyplease 0.2.37` (syn 2) while bindgen itself resolves to
syn 3, which fails to compile.

# naga vendor

naga 30.0.0 as published, with nine changes marked "DinurdoJK patch":

- `src/front/spv/image.rs`: a SPIR-V size query on an arrayed image returns the
  layer count after the size. Upstream returns the size alone, so reading the
  layer component fails validation on the Slang DX12/Metal bridge.
- `src/front/spv/image.rs`: a gather on a depth image is not splatted again.
  It already returns four values, so the splat made the module invalid.
- `src/front/spv/image.rs` (`patch_comparison_type`): an image the module already
  declares as depth is left alone. `adapt_for_naga` declares images that are both
  fetched and compared that way; upstream panics on them.
- `src/front/spv/mod.rs` (`parse_expr_binary_op`): `OpLogicalAnd` and
  `OpLogicalOr` on vectors of booleans become `And` and `InclusiveOr`. Upstream
  keeps the scalar-only operators and then rejects the module.
- `src/front/spv/image.rs` (`parse_image_load`) and `mod.rs`
  (`parse_atomic_expr_with_value`): a sample index or an atomic's value that was
  computed in a loop or branch goes through `get_expr_handle`, like every other
  operand. Upstream uses it directly and the backends print an undeclared name.
- `src/back/hlsl/writer.rs`: 32-bit float literals are written with an `f`
  suffix. Unsuffixed, DXC can type an all-literal expression as `double`, and
  `log` then fails DXIL validation.
- `src/front/spv` (`LoopBreak`, `LoopExit`): a SPIR-V branch out of a loop from
  inside a switch leaves the loop. Upstream turns it into a `break` of the
  switch, so the loop never ends and the GPU hangs (gfx-rs/wgpu#11163).
- `src/front/spv` (`in_scope`): loop-body values used by the loop's continuing
  block are spilled to locals. The backends print that block before the body and
  evaluated such values again, from phi variables that had already changed.
- `src/back/hlsl` (`FragmentInput`): a vertex stage can be paired with a
  fragment stage that did not come from Naga. Its unread outputs are dropped as
  usual, and the rest take the fragment stage's interpolation modes.

# wgpu-hal: source-numbered Slang SPIR-V on Vulkan (DinurdoJK patch)

`src/vulkan/logical_spirv.rs`: passthrough SPIR-V whose header schema word is
`DJK_LOGICAL_SPIRV_SCHEMA` keeps the binding numbers of its source. When a
pipeline is created they are renumbered to its layout's physical bindings, and
each resource is checked against the layout entry (kind, access, dimension,
format, visibility); a mismatch is a pipeline error. Naga is not involved.

`src/dx12/logical_hlsl.rs` is the DX12 counterpart, for HLSL printed by Slang
and wrapped by the client's `slang_hlsl.rs`. At pipeline creation it fills in
the registers, the sampler heap slots, the draw constants, and the vertex
outputs that the fragment stage reads. Arrays and dynamic storage offsets are
refused.

wgpu-core (`StageIo::unknown_varyings`): a fragment stage after a passthrough
vertex stage is no longer checked against the vertex buffer attributes.

# wgpu-core: depth bindings read as float (DinurdoJK patch)

`src/validation.rs` accepts a shader `texture_2d<f32>` (also multisampled)
against a `Depth` bind group layout entry. Slang declares a depth texture it
only loads as a float texture, and the DX12/Metal SPIR-V bridge is validated
by wgpu-core, unlike Vulkan passthrough.

# wgpu-core: bind groups and small buffer writes (DinurdoJK patch)

`src/command/bind.rs` (used by `pass.rs` and `bundle.rs`): upstream remembers
only the lowest bind group that changed and binds every group from there on. A
new texture group (1) also bound the lighting, shadow and reflection groups
(2-4) again, with their initialization checks, for every draw. The patch keeps
one bit per group. A pipeline layout change still binds from the first group
that differs.

`src/device/queue.rs` (`write_buffer_inline`) with `update_buffer_inline` in
wgpu-hal: on Vulkan, writes of up to 4 KiB are recorded with
`vkCmdUpdateBuffer`. Upstream creates, maps and destroys a staging buffer for
each one. DX12 has no such command and keeps the staging buffer.

Measured 2026-12-28, RTX 3060 / 7900X, `-Fast`, hidden, 1440p, `finish` per
frame: t1_sour 560 -> 442 us, t2_dpred 730 -> 605 us, mp/ffa3 with the Minimal
preset 183 -> 150 us. Small writes on mp/ffa3: 9.4 -> 6.0-6.7 us per frame.
Remove each part once upstream does the same.

# spirv-tools-sys vendor

`spirv-tools-sys-0.13.3` is the crates.io release with two changes, both marked
"DinurdoJK patch". It is wired in through `[patch.crates-io]` in the root
`Cargo.toml`.

- `build.rs`: upstream defines `SPIRV_CHECK_CONTEXT`, so the optimizer rebuilds
  its whole def-use index after every pass and compares it with the old one. It
  also never defines `NDEBUG`, so C++ asserts stay on in optimized builds. Both
  are developer checks. The patch drops the first and defines `NDEBUG`.
- `src/c/opt.cpp`: a run without options validated its input, although the Rust
  wrapper documents that only `validator_options` asks for that. World shaders
  are validated before they are stored and again after they are filled in.

Measured 2026-12-24 on 51 fills of world shaders (`slang_fill.rs`), heavy
settings: 448 -> 172 ms on average with 4 threads, 863 -> 371 ms with 24. The
output is byte-identical.
Remove the vendor and the patch entry once upstream makes these optional.
