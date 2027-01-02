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
            "Tests world batches for visibility in a compute pass. Usually slower than Off on Jedi Academy maps, where PVS and merged batches already leave few draws.",
            "r_gpuDriven", v.gpu_driven);
        rows.pending_key("gpu_driven");
        rows.reset_by(on_off(d.gpu_driven), vreset(u::VIDEO_ROW_GPU_DRIVEN));
        rows.switch(step(u::VIDEO_ROW_HIZ, usize::from(v.hiz_occlusion)), "Hi-Z occlusion",
            "Skips batches hidden behind walls, using a depth pyramid; needs GPU-driven draws. The pyramid usually costs more than it saves on Jedi Academy maps.",
            "r_hizOcclusion", v.hiz_occlusion);
        rows.reset_by(on_off(d.hiz_occlusion), vreset(u::VIDEO_ROW_HIZ));
        rows.disable_last(!v.gpu_driven);
        rows.cvar_choice("BSP fragment program",
            "Specialized builds a compact program per kind of material and draws fastest. With Ubershader fallback, surfaces whose program is still compiling are drawn by one program that holds every feature. Ubershader always uses that one, which is slow. General builds one program per map and settings. Changes apply after background compilation.",
            "r_fragmentShaderMode", &[("0", "General"), ("7", "Ubershader"), ("5", "Specialized"), ("8", "Specialized + Ubershader fallback")], &self.cv("r_fragmentShaderMode"));
        rows.cvar_choice("World colour clear",
            "0 always clears; 1 skips under authored sky when safe; 2 never clears the main world color attachment, even with fast sky. Mode 2 permits HOM/undefined pixels and may not reproduce old OpenGL framebuffer persistence on every WGPU backend. Depth and offscreen-effect clears are unchanged.",
            "r_colorClearMode", &[("0", "Always"), ("1", "Auto"), ("2", "Never (HOM)")], &self.cv("r_colorClearMode"));
        rows.cvar_switch("Stage fusion",
            "Draw consecutive additive shader stages in one pass. Toggling reuploads the cached render world and may briefly stall; no map reparse.",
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
            "0 original encoder; 1 split world/model-post encoders finished serially; 2 finish world on a persistent worker concurrently with remaining recording (default). Same-frame ordered submit. CPU raster at any MSAA level; not used with RT. Session only.",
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
        rows.cvar_switch("Static MD3 GPU buffer",
            "Keeps the map's MD3 props on the GPU, already lit, instead of sending the visible ones every frame. The picture is the same. Ray-traced shadows and Render Studio use the per-frame path.",
            "r_staticMd3Buffer", v.static_md3_buffer);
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
            "Client event preparation on workers. Multi-event receive batches are prepared on a worker pool, then all side effects apply in the original queue order; off does it on the CGame thread. Small batches (below cg_eventWorkerMin) stay inline.",
            "cg_eventWorkers", self.cg_event_workers);

        rows.section("Grass & rain");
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
            "Reject off-screen drops before computing streak geometry.",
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
        self.river_optimization_rows(rows);
        ("Optimizations".to_owned(), "Speed-ups and A/B switches. No quality preset changes these.".to_owned())
    }

    /// River and placed-fluid A/B switches.
    fn river_optimization_rows(&self, rows: &mut Rows) {
        rows.section("River solver");
        rows.cvar_switch("Spread solver over frames",
            "Even solver cost per frame. Each 1/60 s solver frame's substeps run as their time comes due; off runs whole solver frames at once (a GPU spike every 1/60 s, the original). Same simulation either way.",
            "r_riverSolverSpread", crate::river_runtime::solver_spread());

        rows.section("Pourovers (A/B)");
        rows.cvar_choice("Surface smoothing",
            "Render-height smoothing over drops. Unreal default ramps the surface across drops, so it can dip under a ledge. Edge-preserving ignores neighbours beyond the height cutoff and keeps drops sharp. None and Blur are for comparison.",
            "r_riverSmoothing", &[("2", "Unreal default"), ("1", "Edge-preserving"), ("3", "Blur"), ("0", "None")],
            &crate::river_runtime::smoothing_method().to_string());
        let cutoff = crate::river_runtime::smoothing_cutoff_cm() / jka_water::river::CENTIMETRES_PER_MAP_UNIT;
        rows.cvar_slider("Smoothing height cutoff",
            "Neighbour height difference that is ignored. Map units (Unreal SmoothingHeightCutoff; 200 = 5 m). Edge-preserving ignores neighbours this much higher or lower; Unreal default weights them fully at this difference. Small values with Edge-preserving keep pourovers crisp.",
            "r_riverSmoothingCutoff", cutoff, 0.0, 1000.0, 1.0);
        rows.set_default(Some(Value::Number(200.0)));
        rows.cvar_switch("Bed clamp (pourover fix)",
            "Water falls in front of ledges. Not an Unreal feature: keeps drawn water on or above the bed it covers and lifts mesh vertices on drops steeper than 45° to the upper water.",
            "r_riverBedClamp", crate::river_runtime::bed_clamp());

        rows.section("Near water mesh (A/B)");
        let adaptive = jka_river::river_blocks::adaptive();
        rows.cvar_switch("Adaptive water mesh (B)",
            "Mesh detail from turbulence, not distance. Each 16x16-cell block gets its mesh from how turbulent its water is (surface bends, steps, flow speed): turbulent water keeps your tile resolution, calmer water uses fewer triangles. Never adds triangles; banks stay at least 4-cell; blocks hold detail briefly to avoid flicker.",
            "r_riverAdaptiveMesh", adaptive);
        rows.cvar_slider("Turbulence sensitivity",
            "How much water keeps full resolution. Higher keeps more of the river at full tile resolution; lower uses the coarse meshes more.",
            "r_riverMeshTurbulence", jka_river::river_blocks::sensitivity(), 0.0, 8.0, 0.01);
        rows.disable_last(!adaptive);

        rows.section("River detail (A/B)");
        let lod = crate::river_runtime::material_lod();
        rows.cvar_choice("Fragment detail (A/B)",
            "Screen-space texture-footprint LOD. Fragment work only; no solver or mesh changes.",
            "r_riverMaterialLOD", &[("0", "Original"), ("1", "Adaptive waves"), ("2", "Adaptive waves + foam")], &lod.to_string());
        rows.cvar_slider("Cheap-path cutoff (mips)",
            "Where the cheap path starts. Lower starts it on nearer water: 0 = all river pixels, 2 = default, 4 = original patch (far/grazing only). Watch for seams as you lower it.",
            "r_riverMaterialLODCutoff", crate::river_runtime::material_lod_cutoff(), 0.0, 8.0, 0.25);
        rows.disable_last(lod == 0);
    }

    fn ocean_optimization_rows(&self, rows: &mut Rows) {
        let o = &self.video.ocean_settings;
        let d = crate::ocean::OceanSettings::default();
        rows.section("Ocean");
        rows.note("Restore defaults and Disable all above leave the ocean and river switches below as they are.", Tone::Faint);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_shared_ocean(|o| o.surface_pixels = on) }),
            "Render ocean surface pixels (A/B)",
            "Turns off all ocean surface draws. The simulation keeps running. For benchmarking.",
            "r_oceanSurfacePixels", o.surface_pixels);
        rows.set_default(Some(Value::Bool(d.surface_pixels)));
        if o.backend != 4 { return; }
        self.ab_row(rows, 16, "Faster caustics", "In waves over 0.6 m, draw the wide parts of the caustics at half size. Off draws them as upstream does.");
        // The ShoreBreak bits have no surf to act on over a flat sea.
        if o.waves.height > 0.0 {
            self.ab_row(rows, 8192, "ShoreBreak lip LOD", "Fewer lip and curl triangles with distance. Off keeps full density everywhere.");
            self.ab_row(rows, 16384, "ShoreBreak crest light LOD", "Fewer steps for the sunlight through breaking crests far away. Off keeps 8 everywhere.");
            self.ab_row(rows, 32768, "ShoreBreak exit pass: shore only", "Draw the breaking-wave back faces only over the shore field. Off draws all water within 50 m.");
        }
    }
}
