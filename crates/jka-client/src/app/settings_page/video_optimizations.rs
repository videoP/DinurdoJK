//! Setup > Video > Optimizations, natively: speed-ups and A/B switches
//! that should not change the picture (egui `egui_optimizations`). Quality
//! presets own none of these cvars.
use super::video::{act, step, VideoId};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{FxGeometryMode, Ghoul2BatchMode, Ghoul2SkinningMode, PvsMode, VideoSettings};

const PVS: [PvsMode; 4] = [PvsMode::Off, PvsMode::Minimal, PvsMode::Full, PvsMode::Auto];
const THREE: [&str; 3] = ["CPU", "CPU workers", "GPU"];
const MESH_SEGMENTS: [u32; 3] = [64, 128, 256];
const MESH_LEVELS: [u32; 4] = [6, 7, 8, 9];
const TOLERANCES: [f32; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];
const SCREEN_LOD: [f32; 5] = [0.0, 1.0, 2.0, 4.0, 8.0];
const SSR_STEPS: [u32; 6] = [4, 8, 12, 16, 24, 32];
const BOUNDARY: [(u8, &str); 4] = [(0, "Exact"), (3, "Exact binned"), (1, "Box/PVS"), (2, "Off/test")];

impl App {
    pub(super) fn optimization_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let differing = self.optimizations_off_default();
        rows.buttons("Restore defaults returns every row here to its shipped state. Disable all switches every optimization to its slow reference path, the fastest way to find out whether a visual bug comes from an optimization. Neither touches quality presets.", &[
            (act(|app, _| app.apply_optimization_values("Restore optimization defaults", false)).into(), "Restore defaults", false),
            (act(|app, _| app.apply_optimization_values("Disable all optimizations", true)).into(), "Disable all", false),
        ]);
        rows.note(&if differing == 0 { "All at defaults".to_owned() } else { format!("{differing} differ from default") },
            if differing == 0 { Tone::Faint } else { Tone::Warning });

        rows.section("World");
        let current = PVS.iter().position(|m| *m == v.pvs_mode).unwrap_or(3);
        rows.choice(step(u::VIDEO_ROW_PVS, current), "PVS portal culling",
            "Skips rooms the camera cannot see. Uses the map's precomputed visibility set; Off draws everything. Minimal draws the fewest batches; Full keeps every triangle of each visible batch. Auto precomputes merged batches per camera cluster at map load: the minimal draw count with the exact visible triangles. If a map shows missing geometry, try Full.",
            "r_pvsMode", &["Off", "Minimal", "Full", "Auto"], current);
        rows.reset_by(["Off", "Minimal", "Full", "Auto"][PVS.iter().position(|m| *m == d.pvs_mode).unwrap_or(3)], vreset(u::VIDEO_ROW_PVS));
        rows.switch(step(u::VIDEO_ROW_GPU_DRIVEN, usize::from(v.gpu_driven)), "GPU-driven draws",
            "Builds the draw list on the GPU. A compute pass instead of the CPU; helps on maps with many batches.",
            "r_gpuDriven", v.gpu_driven);
        rows.reset_by(on_off(d.gpu_driven), vreset(u::VIDEO_ROW_GPU_DRIVEN));
        rows.switch(step(u::VIDEO_ROW_HIZ, usize::from(v.hiz_occlusion)), "Hi-Z occlusion",
            "Skips geometry hidden behind walls. Tests batches against a hierarchical depth pyramid; needs GPU-driven draws.",
            "r_hizOcclusion", v.hiz_occlusion);
        rows.reset_by(on_off(d.hiz_occlusion), vreset(u::VIDEO_ROW_HIZ));
        rows.disable_last(!v.gpu_driven);
        rows.cvar_choice("Fragment shader mode",
            "World shaders: 0 general; 1 material specialization; 2 material + minimal entries; 3 shared families; 4 generated stage recipes; 5 hybrid (default): compact common stages, generated complex operations, specialized compatibility fallback. Mode changes compile in the background and preserve quality settings.",
            "r_fragmentShaderMode", &[("0", "General"), ("1", "Material"), ("2", "Material + minimal"), ("3", "Shared families"), ("4", "Generated pairs"), ("5", "Hybrid")], &self.cv("r_fragmentShaderMode"));
        rows.cvar_choice("Shader input (A/B)",
            "Native Vulkan modes require JKA_EXPERIMENTAL_NATIVE_SPIRV=1 before launch and an eligible lean BSP shader. Ineligible shaders and recoverable compilation errors use WGSL. This setting applies to the current session.",
            "r_shaderInputMode", &[("0", "WGSL"), ("1", "SPIR-V"), ("2", "Native (experimental)"),
                ("3", "Native optimized (default)"), ("4", "SPIR-V optimized")], &self.cv("r_shaderInputMode"));
        rows.cvar_choice("World colour clear",
            "0 always clears; 1 skips under authored sky when safe; 2 never clears the main world color attachment, even with fast sky. Mode 2 permits HOM/undefined pixels and may not reproduce old OpenGL framebuffer persistence on every WGPU backend. Depth and offscreen-effect clears are unchanged.",
            "r_colorClearMode", &[("0", "Always"), ("1", "Auto"), ("2", "Never (HOM)")], &self.cv("r_colorClearMode"));
        rows.cvar_switch("Additive stage fusion",
            "Fuse equivalent consecutive additive BSP shader stages into one draw. Toggling reuploads the cached render world and may briefly stall; no map reparse.",
            "r_additiveStageFusion", self.cv_on("r_additiveStageFusion"));
        rows.cvar_switch("Face-plane culling",
            "BSP plane culling. Packed-batch rejection plus CPU subrange rejection of planar faces (GPU-driven uses batch-only fallback).",
            "r_facePlaneCull", self.cv_on("r_facePlaneCull"));
        rows.cvar_switch("Sort by compiled pipeline (A/B)",
            "Additionally groups independent opaque/masked stages by their actual compiled pipeline inside the same authored shader sort bucket. Never reorders blended, sky, depth-equal, multi-stage, mover, water, mirror or ocean stages. Session only.",
            "r_worldSortMode", self.cv_on("r_worldSortMode"));
        rows.cvar_choice("CPU world compaction",
            "1 baseline, 2 draws singleton visible groups directly. Keeps map-load packing and GPU-driven behaviour. Session only.",
            "r_worldCompactMinDraws", &[("1", "Baseline"), ("2", "Singletons direct")], &self.cv("r_worldCompactMinDraws"));
        rows.cvar_choice("Encoder finish threads",
            "0 original encoder; 1 split world/model-post encoders finished serially; 2 finish world on a persistent worker concurrently with remaining recording (default). Same-frame ordered submit. Unified MSAA1 CPU raster only; not used with ocean/optics/RT/planar views. Session only.",
            "r_encoderFinishThreads", &[("0", "Original"), ("1", "Split"), ("2", "Concurrent")], &self.cv("r_encoderFinishThreads"));
        rows.cvar_switch("Reverse lightmap fold (experimental)",
            "Experimental OpenJK reverse lightmap modulation fold. Rebuilds GPU world batches from the cached source when toggled (no BSP/asset reparse); may briefly stall during upload.",
            "r_stageCollapseExtra", self.cv_on("r_stageCollapseExtra"));
        rows.cvar_switch("Collision merge (experimental)",
            "Merges perfectly flush solid box brushes into one at map load. Live A/B switch. Affects local movement prediction and may differ from vanilla servers.",
            "cm_collisionMerge", self.cv_on("cm_collisionMerge"));

        rows.section("Models");
        let current = Ghoul2SkinningMode::ALL.iter().position(|m| *m == v.ghoul2_skinning).unwrap_or(0);
        rows.choice(step(u::VIDEO_ROW_GHOUL2_SKINNING, current), "Ghoul2 skinning",
            "GLM vertex deformation path. GPU is the default and keeps JKA pose/bolt evaluation on the CPU while skinning bind-pose vertices in the vertex shader. CPU remains the fidelity reference.",
            "r_ghoul2Skinning", &THREE, current);
        rows.reset_by(THREE[Ghoul2SkinningMode::ALL.iter().position(|m| *m == d.ghoul2_skinning).unwrap_or(0)], vreset(u::VIDEO_ROW_GHOUL2_SKINNING));
        rows.cvar_choice("Inline mover transforms",
            "How BSP movers are transformed. Boats, doors and platforms: GPU (default) transforms vertices with compute, CPU is the reference, CPU workers splits large meshes across threads before upload. Applies immediately; collision and gameplay use the same poses in every mode.",
            "r_inlineTransform", &[("cpu", "CPU"), ("workers", "CPU workers"), ("gpu", "GPU")], v.inline_transform_mode.config_value());
        let current = Ghoul2BatchMode::ALL.iter().position(|m| *m == v.ghoul2_batch_draws).unwrap_or(1);
        rows.choice(step(u::VIDEO_ROW_GHOUL2_BATCH_DRAWS, current), "Ghoul2 draw batching",
            "GPU-skinning draw-call batching. Adaptive (default) skips batching below 32 GPU-skinned surfaces, samples at most 64 surfaces for a real 3-instance match, and only then groups matching opaque/masked mesh, material and LOD draws. Force always attempts compatible grouping.",
            "r_ghoul2BatchDraws", &["Off", "Adaptive", "Force"], current);
        rows.reset_by(["Off", "Adaptive", "Force"][Ghoul2BatchMode::ALL.iter().position(|m| *m == d.ghoul2_batch_draws).unwrap_or(1)],
            vreset(u::VIDEO_ROW_GHOUL2_BATCH_DRAWS));
        rows.cvar_switch("Static MD3 GPU instances (A/B)",
            "Instanced repeated map MD3s (experimental). Resident mesh + instance transforms for repeated misc_model_static MD3s through the Ghoul2 GPU batching path. CPU frustum/PVS/distance/LOD is unchanged; RT casters and complex shader stages stay on the baseline. Default off.",
            "r_staticMd3Instances", v.static_md3_instances);
        rows.cvar_switch("Static MD3 BVH (A/B)",
            "Spatial hierarchy for map MD3 culling. Conservative group-level PVS, frustum and distance pruning before the original MD3 tests; off is the reference scan. Unrelated to GPU Hi-Z; compare via occlusion stats.",
            "r_staticMd3Bvh", v.static_md3_bvh);
        rows.switch(step(u::VIDEO_ROW_GHOUL2_EARLY_CULL, usize::from(v.ghoul2_early_cull)), "Offscreen early cull",
            "Skips full Ghoul2 work offscreen. The final pose and render submission are skipped outside the view frustum, keeping the animation/angle state needed for smooth re-entry. Disable for A/B diagnostics.",
            "r_ghoul2EarlyCull", v.ghoul2_early_cull);
        rows.reset_by(on_off(d.ghoul2_early_cull), vreset(u::VIDEO_ROW_GHOUL2_EARLY_CULL));
        rows.cvar_switch("MD3 geometry cache",
            "Reuses unchanged transformed/lit MD3 geometry and resident GPU stream ranges. Animation, transforms and lights invalidate the exact cached inputs. Raster stream cache; RT keeps its original preparation. Session only.",
            "r_md3GeometryCache", self.cv_on("r_md3GeometryCache"));
        rows.cvar_switch("Model index upload cache",
            "Skips unchanged index uploads and uploads only a changed span on the raster CPU-model path. Session only.",
            "r_modelIndexUploadCache", self.cv_on("r_modelIndexUploadCache"));
        rows.cvar_switch("Model render bundles (prototype)",
            "Reusable opaque/masked indexed-model command recording with exact draw/resource checks and two-frame stability. RT, glow and excluded views keep direct submission. Session-only prototype.",
            "r_modelRenderBundles", self.cv_on("r_modelRenderBundles"));
        rows.cvar_switch("Model state cache",
            "Suppresses repeated texture and Ghoul2 mesh bindings in model/FX draw phases. Session only.",
            "r_modelStateCache", self.cv_on("r_modelStateCache"));
        rows.cvar_choice("Model prepare threads",
            "CPU model packing. 0 original serial path, 1 serial prepared jobs, 2 or 4 bounded worker threads for vertex lighting and index rebasing. Raster path only. Session only.",
            "r_modelPrepareThreads", &[("0", "Serial"), ("1", "Prepared"), ("2", "2 threads"), ("4", "4 threads")], &self.cv("r_modelPrepareThreads"));
        rows.cvar_switch("Dynamic draw batching",
            "Merges adjacent compatible CPU model index ranges and GPU FX instance ranges without reordering. Session only.",
            "r_dynamicBatchDraws", self.cv_on("r_dynamicBatchDraws"));
        rows.cvar_switch("Ghoul2 batch key cache",
            "Cached group IDs plus linear visible bucketing, instead of the legacy full-frame hash/sort. Session only.",
            "r_ghoul2BatchKeyCache", self.cv_on("r_ghoul2BatchKeyCache"));

        rows.section("Effects");
        let current = FxGeometryMode::ALL.iter().position(|m| *m == v.fx_geometry).unwrap_or(0);
        rows.choice(step(u::VIDEO_ROW_FX_GEOMETRY, current), "FX geometry",
            "Where view-dependent EFX geometry is built. CPU is the exact reference. CPU workers produces the same geometry in parallel. GPU keeps FX simulation on its CPU thread and packs particles, lines, tails and legacy saber glow into compact GPU instances (also under RT). Animated tcMod stages and complex primitives stay on the CPU; this is geometry acceleration, not GPU particle simulation.",
            "r_fxGeometry", &THREE, current);
        rows.reset_by(THREE[FxGeometryMode::ALL.iter().position(|m| *m == d.fx_geometry).unwrap_or(0)], vreset(u::VIDEO_ROW_FX_GEOMETRY));
        rows.cvar_switch("Map FX runner culling (A/B)",
            "Skips map fx_runners behind the camera. Stationary groups bounded by their live particles; simulation, lights and resident GPU particles continue. No wall occlusion.",
            "r_fxOcclusion", v.fx_occlusion == 1);
        rows.cvar_switch("Occlusion A/B diagnostics",
            "MD3 and FX broad-phase report each second. Disable while recording benchmark runs.",
            "r_occlusionStats", v.occlusion_stats);
        let gpu_fx = v.fx_geometry == FxGeometryMode::Gpu;
        rows.switch(step(u::VIDEO_ROW_FX_ZERO_ALPHA_DISCARD, usize::from(v.fx_zero_alpha_discard)), "FX zero-alpha discard (A/B)",
            "Discards fully transparent GPU FX fragments. Only fragments whose final source alpha is exactly zero on source-alpha sprite blends, before fog/blending; other edges and blend modes are unchanged. Needs FX geometry on GPU.",
            "r_fxZeroAlphaDiscard", v.fx_zero_alpha_discard);
        rows.reset_by(on_off(d.fx_zero_alpha_discard), vreset(u::VIDEO_ROW_FX_ZERO_ALPHA_DISCARD));
        rows.disable_last(!gpu_fx);
        rows.cvar_switch("GPU particle motion (experimental)",
            "GPU-resident motion for simple sprites. Compatible non-colliding EFX sprite primitives; others keep the CPU fallback. Needs FX geometry on GPU; experimental until visual parity and frame-time A/B testing are done.",
            "r_fxParticleSimulation", self.cv_on("r_fxParticleSimulation"));
        rows.disable_last(!gpu_fx);
        rows.cvar_switch("Event worker queue",
            "Client event preparation on workers. Multi-event receive batches are prepared on a worker pool, then all side effects apply in the original queue order; off does it on the CGame thread. Single-event batches stay inline.",
            "cg_eventWorkers", self.cg_event_workers);

        rows.section("Clouds");
        rows.switch(act(|app, value| if let Value::Bool(_) = value {
                app.apply_cloud_tuning(u::CLOUD_ROW_EMPTY_SKIP, true, None);
            }),
            "Empty-space skip (A/B)",
            "Larger cloud steps in clear sky. Only where the macro field is safely below the coverage threshold; fine stepping resumes near potential cloud.",
            "r_cloudEmptySkip", v.cloud_empty_skip);
        rows.reset_by(on_off(d.cloud_empty_skip), VideoId::Reset(R::CloudTuning(u::CLOUD_ROW_EMPTY_SKIP)));

        rows.section("Grass & rain");
        rows.note("Surface sprites, grass and rain passes. Runtime A/B switches; most are not saved.", Tone::Faint);
        rows.cvar_switch("Surface sprites on GPU",
            "Bakes native vertical/flattened/oriented surfaceSprites into GPU-resident instances at map load and only culls 512-unit chunks per frame. Off regenerates and uploads every sprite on the CPU each frame (the original path). Effect-kind sprites always use the CPU path.",
            "r_surfaceSpritesGpu", self.cv_on("r_surfaceSpritesGpu"));
        rows.cvar_switch("Grass front-to-back",
            "Orders opaque grass front to back for early-Z.",
            "r_grassFrontToBack", self.cv_on("r_grassFrontToBack"));
        rows.cvar_switch("Grass middle LOD",
            "Adds a 5-triangle middle blade LOD.",
            "r_grassMidLod", self.cv_on("r_grassMidLod"));
        rows.cvar_switch("Grass precompute",
            "Compute prepass for grass root wind and clump.",
            "r_grassPrecompute", self.cv_on("r_grassPrecompute"));
        rows.cvar_switch("Rain fast post",
            "Omits rain's linear-depth/full spatial post requirement and depth-aware haze.",
            "r_rainFastPost", self.cv_on("r_rainFastPost"));
        rows.cvar_switch("Rain fast vertex",
            "Squared compute bounds and early centre clip rejection before streak math.",
            "r_rainFastVertex", self.cv_on("r_rainFastVertex"));
        rows.cvar_switch("Rain lean depth",
            "When rain is the only linear-depth consumer, writes only linear depth plus hardware depth instead of motion/reflection targets. Dynamic models stay omitted unless Rain lean models is on.",
            "r_rainLeanDepth", self.cv_on("r_rainLeanDepth"));
        rows.cvar_switch("Rain lean models",
            "With Rain lean depth on, draws dynamic models into the lean R32 linear-depth target instead of omitting them.",
            "r_rainLeanModels", self.cv_on("r_rainLeanModels"));
        rows.cvar_switch("Rain lean post",
            "When rain is the only spatial post effect, uses the specialized rain-only fullscreen post shader.",
            "r_rainLeanPost", self.cv_on("r_rainLeanPost"));
        rows.cvar_switch("Rain opaque depth",
            "Skips alpha-tested BSP surfaces in a rain-only linear-depth prepass.",
            "r_rainOpaqueDepth", self.cv_on("r_rainOpaqueDepth"));
        rows.cvar_switch("Rain static depth",
            "Skips players, vehicles and dynamic models in a rain-only linear-depth prepass.",
            "r_rainStaticDepth", self.cv_on("r_rainStaticDepth"));
        rows.cvar_switch("Rain water field",
            "One prebaked water-height texture load instead of per-drop promoted-water outline scans.",
            "r_rainWaterField", self.cv_on("r_rainWaterField"));

        if v.ocean {
            self.ocean_optimization_rows(rows);
        }
        ("Optimizations".to_owned(), "Speed-ups and A/B switches. No quality preset changes these.".to_owned())
    }

    fn ocean_optimization_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = crate::ocean::OceanSettings::default();
        rows.section("Ocean");
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.surface_pixels = on) }),
            "Render ocean surface pixels (A/B)",
            "Turns off all ocean surface draws. Including native Blue Water and infinite water; FFT, wind foam, water interaction and CPU mesh updates keep running. For benchmarking.",
            "r_oceanSurfacePixels", o.surface_pixels);
        rows.set_default(Some(Value::Bool(d.surface_pixels)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.dynamic_update_rates = on) }),
            "Dynamic mesh LOD rates",
            "Slower updates for outer mesh rings. Nearest two rings use live FFT (48 Hz), the third a 32 Hz snapshot, outer rings 24 Hz; wind foam streaks follow. All cascades stay synchronized: less cached texture bandwidth, not fewer FFT dispatches.",
            "r_oceanDynamicUpdates", o.dynamic_update_rates);
        rows.set_default(Some(Value::Bool(d.dynamic_update_rates)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.wind_foam_sync = on) }),
            "Sync wind foam to waves",
            "Wind streaks advance with the fine FFT layer. Instead of every rendered frame; the mesh still renders each frame.",
            "r_oceanWindFoamSync", o.wind_foam_sync);
        rows.set_default(Some(Value::Bool(d.wind_foam_sync)));
        rows.cvar_switch("Skip idle underwater optics",
            "No optics capture when nothing can use it. Skips the underwater optics capture while the camera is dry and no ocean surface is on screen.",
            "r_oceanOpticsCull", self.cv_on("r_oceanOpticsCull"));
        if o.backend == 0 {
            return;
        }
        let labels = |values: &[u32]| values.iter().map(u32::to_string).collect::<Vec<_>>();
        let segments = labels(&MESH_SEGMENTS);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = MESH_SEGMENTS.get(k) { app.edit_shared_ocean(|o| o.blue_water_mesh_segments = n as _) }
            }),
            "Native mesh segments", "Blue Water mesh density. 64, 128 (reference) or 256; rebuilds native mesh buffers. Godot mesh quality does not affect this mesh.",
            "r_blueWaterMeshSegments", &segments.iter().map(String::as_str).collect::<Vec<_>>(),
            MESH_SEGMENTS.iter().position(|n| *n as f64 == o.blue_water_mesh_segments as f64).unwrap_or(usize::MAX));
        let levels = labels(&MESH_LEVELS);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = MESH_LEVELS.get(k) { app.edit_shared_ocean(|o| o.blue_water_mesh_levels = n as _) }
            }),
            "Native clipmap levels", "Blue Water clipmap rings. 6 to 9, reference 9; fewer rings reduce horizon reach.",
            "r_blueWaterMeshLevels", &levels.iter().map(String::as_str).collect::<Vec<_>>(),
            MESH_LEVELS.iter().position(|n| *n as f64 == o.blue_water_mesh_levels as f64).unwrap_or(usize::MAX));
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.adaptive_mesh = k.min(2) as _) }),
            "Adaptive ocean geometry",
            "Curvature-based mesh LOD. Rings is a conservative whole-ring LOD; Local is experimental per-tile wave-curvature LOD with GPU geomorph and stitched edges. All modes keep screen-space LOD.",
            "", &["Off", "Rings", "Local"], (o.adaptive_mesh as usize).min(2));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&t) = TOLERANCES.get(k) { app.edit_shared_ocean(|o| o.adaptive_mesh_tolerance = t) }
            }),
            "Local mesh tolerance",
            "Allowed geometric error in Local mode. Higher = fewer triangles, possibly more visible error; 1x keeps the original thresholds.",
            "", &["0.5x", "1x", "2x", "4x", "8x", "16x"], TOLERANCES.iter().position(|t| *t == o.adaptive_mesh_tolerance).unwrap_or(usize::MAX));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&t) = SCREEN_LOD.get(k) { app.edit_shared_ocean(|o| o.screen_lod_pixels = t) }
            }),
            "Screen-space mesh LOD",
            "Decimates outer rings at shallow angles. The nearest three rings are protected when adaptive mesh is Off; with it on, both combine. Boundary vertices stay stitched. Default Off.",
            "r_oceanScreenLodPixels", &["Off", "1px", "2px", "4px", "8px"], SCREEN_LOD.iter().position(|t| *t == o.screen_lod_pixels).unwrap_or(usize::MAX));
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_shared_ocean(|o| o.pixel_detail_mode = k.min(5) as _) }),
            "Expensive pixel detail",
            "Shades the water at reduced resolution. The original material on real 1/2 or 1/4 resolution targets, depth-aware upscaled against full-resolution geometry. Far modes blend to full shading near the camera. Adaptive 2x2 shades full resolution only where the 2x2 image would visibly differ (edges, crests, glints, foam lace); not hardware VRS.",
            "r_oceanPixelDetail", &["Full", "2x2", "4x4", "Far 2x2", "Far 4x4", "Adaptive 2x2"], (o.pixel_detail_mode as usize).min(5));
        if matches!(o.pixel_detail_mode, 3 | 4) {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.pixel_detail_distance = n) }),
                "Detail falloff distance", "Full shading within this many metres. Coarse shading outside.",
                "", o.pixel_detail_distance, 1.0, 1000.0, 1.0);
            rows.set_default(Some(Value::Number(d.pixel_detail_distance)));
            rows.display_last(&format!("{:.0} m", o.pixel_detail_distance));
        }
        if o.pixel_detail_mode == 5 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_shared_ocean(|o| o.pixel_detail_contrast = n) }),
                "Adaptive contrast", "How much a 2x2 block may bend before full shading. Lower = more full-resolution blocks: closer to Full, slower.",
                "", o.pixel_detail_contrast, 0.001, 0.2, 0.001);
            rows.set_default(Some(Value::Number(d.pixel_detail_contrast)));
            rows.display_last(&format!("{:.1} %", o.pixel_detail_contrast * 100.0));
        }
        let steps = labels(&SSR_STEPS);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&n) = SSR_STEPS.get(k) { app.edit_shared_ocean(|o| o.blue_water_ssr_steps = n as _) }
            }),
            "SSR trace steps", "Compile-time SSR ray budget. 16 is upstream; fewer can speed water-heavy views but reduce hit quality. Rebuilds only the native surface shader.",
            "r_blueWaterSSRSteps", &steps.iter().map(String::as_str).collect::<Vec<_>>(),
            SSR_STEPS.iter().position(|n| *n as f64 == o.blue_water_ssr_steps as f64).unwrap_or(usize::MAX));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&(mode, _)) = BOUNDARY.get(k) { app.edit_shared_ocean(|o| o.blue_water_boundary_mode = mode as _) }
            }),
            "JKA boundary tests", "Water footprint test. Exact binned uses per-tile triangle candidates and keeps the precise footprint/PVS test.",
            "r_blueWaterBoundaryMode", &BOUNDARY.iter().map(|(_, l)| *l).collect::<Vec<_>>(),
            BOUNDARY.iter().position(|(m, _)| *m as f64 == o.blue_water_boundary_mode as f64).unwrap_or(usize::MAX));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.blue_water_prepare_godot_mesh = on) }),
            "Update Godot mesh (A/B)", "Legacy clipmap index updates. Blue Water does not draw them; off avoids their CPU updates and uploads.",
            "r_blueWaterPrepareGodotMesh", o.blue_water_prepare_godot_mesh);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.blue_water_adapter = on) }),
            "Legacy wave adapter (A/B)", "Feeds old JKA water textures. Off leaves them stale; the native surface keeps using Blue Water waves.",
            "r_blueWaterAdapter", o.blue_water_adapter);
        if o.backend == 2 && o.hybrid_caustics_mode == 3 {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.hybrid_caustics_fast = on) }),
                "Fast caustic receiver (A/B)", "Three normal taps per caustic pixel instead of four. Slightly less stable focusing; keeps exact outline and scene-depth tests.",
                "", o.hybrid_caustics_fast);
        }
        rows.note("r_showtris 32 draws the native ocean mesh; render_perf_capture reports ocean GPU pass timings.", Tone::Faint);
    }
}
