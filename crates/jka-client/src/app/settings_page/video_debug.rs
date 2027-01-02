//! Setup > Video > Debug & tools, natively: diagnostic output, wireframes,
//! debug volumes, the performance overlay, prediction diagnostics and
//! reflection debug views (egui `egui_debug_tools`).
use super::video::{act, act_n, act_text, step};
use super::video_lighting::{on_off, vreset};
use super::{Id, Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::performance::overlay;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::PlanarReflectionDebugMode;

const LEVELS: [(&str, &str); 4] = [("0", "Off"), ("1", "Basic"), ("2", "Verbose"), ("3", "Trace")];
const CULL_LABELS: [&str; 4] = ["Off", "Counters only", "Hi-Z only", "Rejection reasons"];
const WIREFRAME: [(u32, &str, &str); 13] = [
    (u::wireframe::MAP, "Wireframe: map", "BSP/map triangles (excluding promoted ocean clipmaps)."),
    (u::wireframe::PLAYERS, "Wireframe: players", "Player Ghoul2/MD3 geometry, including GPU-skinned surfaces."),
    (u::wireframe::ENTITIES, "Wireframe: entities", "Items, vehicles, model entities and inline BSP brush movers."),
    (u::wireframe::EFFECTS, "Wireframe: effects", "Transient FX/event geometry plus map-authored surface sprites."),
    (u::wireframe::GRASS, "Wireframe: procedural grass", "The animated per-blade grass mesh after LOD/wind deformation."),
    (u::wireframe::OCEAN, "Wireframe: ocean", "Promoted ocean clipmap triangles after wave displacement."),
    (u::wireframe::RIVER, "Wireframe: river", "The river grid after solved surface and wave displacement, including dry cells."),
    (u::wireframe::LAVA, "Wireframe: lava", "The promoted lava mesh after wave displacement: only the chunks drawn this frame."),
    (u::wireframe::REEF, "Wireframe: coral reef", "Actual visible coral and sponge triangles at their selected LOD, after sway and deformation."),
    (u::wireframe::FISH, "Wireframe: fish", "Animated marine fish triangles, using the same instances and LOD as the shaded pass."),
    (u::wireframe::DEFORMATION, "Wireframe: surface deformation", "3D Snowflow/footprint shell geometry after deformation."),
    (u::wireframe::SNOW, "Wireframe: deep snow", "The snow mesh around the player, with its tracks and detail levels."),
    (u::wireframe::RELIEF, "Wireframe: mesh relief", "Only the triangles of Texture Relief set to Mesh, without the rest of the map."),
];

impl App {
    pub(super) fn debug_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("Diagnostics");
        rows.cvar_choice("Developer output",
            "Global diagnostic gate. Off keeps routine engine/cgame diagnostics out of the console; Basic shows lifecycle/setup information; Verbose adds per-entity and worker/job diagnostics; Trace is reserved for very noisy tracing. Any non-zero level also enables developer-only inspector tools.",
            "developer", &LEVELS, &v.developer_level.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_DEVELOPER_TOOLS));
        if self.audio.positional_audio == jka_audio::audio::PositionalAudio::Vercidium
            && jka_audio::eal_worker::vercidium_viewer_installed()
        {
            rows.action(act(|app, _| app.execute_command_line("vercidium_viewer 1")), "Vercidium viewer",
                "Inspect the acoustic mesh and simulation rays. Opens a separate window for the current map.",
                "Open viewer", false, self.game_session.is_some());
        }
        rows.cvar_dropdown("Material map view",
            "Shows one kind of texture data on the map instead of the normal picture. Not saved between sessions.",
            "r_materialMapDebug", &[("0", "Off"), ("3", "Surface normals"), ("1", "Normal maps"), ("2", "Height maps")],
            &v.material_map_debug.to_string());
        rows.append_help(&super::video::modes(&[
            ("Surface normals", "The direction each surface faces, bumps included: blue is up, red and green are sideways."),
            ("Normal maps", "The normal map itself. Magenta means the surface has none. Needs PBR."),
            ("Height maps", "The height used for relief. Magenta means the surface has none."),
        ]));
        rows.cvar_choice("Renderer verbose output",
            "Renderer-only diagnostic gate. Like the classic JKA renderer cvar: allocation/pipeline/material diagnostics without cgame/client developer spew. Developer output at the same level also enables these lines.",
            "r_verbose", &LEVELS, &v.renderer_verbose.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_RENDERER_VERBOSE));
        rows.cvar_switch("Shader compile trace",
            "Print background jobs and pipeline compiles. Each queued/started/finished job and each native BSP/RT pipeline BEGIN/END, with its key; a BEGIN without END identifies a compiler stall. Runtime-only, negligible overhead while off. Enable before changing a setting.",
            "r_pipelineTrace", v.pipeline_trace);
        rows.cvar_choice("Hide client FX (A/B)",
            "Hide or disable client FX. Hide visuals hides FX geometry, trails, decals and FX lights while keeping FX simulation, sounds and shake; Disable FX also skips worker simulation and per-frame geometry, suppressing FX-authored sounds/shake but not gameplay or normal audio. Session-only.",
            "r_hidefx", &[("0", "Normal"), ("1", "Hide visuals"), ("2", "Disable FX")], &crate::fx::hide_mode().to_string());
        rows.switch(step(u::VIDEO_ROW_LIGHTMAP_ONLY, usize::from(v.lightmap_only)), "Lightmap-only debug view",
            "Classic lightmap debug view. Shows the baked lightmap/vertex-light contribution without the diffuse texture where available.",
            "r_lightmap", v.lightmap_only);
        rows.reset_by(on_off(d.lightmap_only), vreset(u::VIDEO_ROW_LIGHTMAP_ONLY));
        rows.cvar_switch("BSP shader complexity heatmap",
            "Estimated per-stage material cost. Adds per-fragment estimated stage cost into a separate GPU buffer, including overlapping BSP stages. BSP-only; not hardware GPU time or instructions. Off adds no passes or diagnostic shaders.",
            "r_shaderComplexity", v.shader_complexity);

        rows.section("Shader cache");
        let cache = self.shader_cache_status();
        rows.status(Id::None, "Shader cache",
            "Precompile every installed map's shaders for the current video settings. Loads each map behind the menu in turn, with the map loader and pipeline compiler using all cores but one, so its world, Slang and driver pipelines land in the disk caches and later loads of that map start warm. Changing video settings (quality, RT, shader mode, MSAA) needs a new build. Main menu only; starting a game cancels it.",
            &cache.text, cache.tone);
        if let Some((fraction, text)) = &cache.progress {
            rows.progress(*fraction, text);
        }
        if cache.running {
            rows.action(act(|app, _| app.cancel_shader_cache_build()), "Cancel shader cache build",
                "Stop now and return to the normal menu scene. Pipelines already compiled stay cached.",
                "Cancel", false, true);
        } else {
            rows.action(act(|app, _| app.start_shader_cache_build()), "Build shader cache",
                "Compile shaders for every installed map now. Takes several minutes for a large map library; the progress bar shows the current map and an estimate.",
                "Build", true, cache.available);
        }

        rows.section("Wireframe");
        let supported = self.wireframe_supported;
        if !supported {
            rows.note("Wireframe categories are unavailable on this adapter (no non-solid polygon fill).", Tone::Faint);
        }
        for (bit, label, help) in WIREFRAME {
            rows.switch(act_n(|app, bit, value| if let Value::Bool(_) = value {
                    app.video.wireframe_mask ^= bit;
                    app.render_command(crate::renderer::RenderCommand::SetWireframeMask(app.video.wireframe_mask));
                    app.mark_config_dirty();
                }, bit),
                label, help, "r_showtris", v.wireframe_mask & bit != 0);
            rows.set_default(Some(Value::Bool(false)));
            rows.disable_last(!supported);
        }

        rows.section("Debug volumes & culling");
        rows.switch(step(u::VIDEO_ROW_DRAW_TRIGGERS, usize::from(v.draw_triggers)), "Draw triggers",
            "Every trigger_* volume as a coloured brush. Push green, teleport purple, hurt red, multiple blue, once cyan, other yellow. Built once per map and drawn from static buffers in two draws: free while off. Not saved between sessions.",
            "r_drawTriggers", v.draw_triggers);
        rows.reset_by(on_off(d.draw_triggers), vreset(u::VIDEO_ROW_DRAW_TRIGGERS));
        rows.switch(step(u::VIDEO_ROW_DRAW_CLIP_BRUSHES, usize::from(v.draw_clip_brushes)), "Draw clip brushes",
            "Invisible collision brushes. Player clip orange, shot clip magenta, monster/bot clip yellow. Static buffers, two draws, no cost while off. Not saved between sessions.",
            "r_drawClipBrushes", v.draw_clip_brushes);
        rows.reset_by(on_off(d.draw_clip_brushes), vreset(u::VIDEO_ROW_DRAW_CLIP_BRUSHES));
        rows.switch(step(u::VIDEO_ROW_DRAW_SLICKS, usize::from(v.draw_slicks)), "Draw slicks",
            "Highlight brush faces marked SURF_SLICK in ice blue. Available offline or on cheats-enabled servers. Resets when you quit.",
            "r_drawSlicks", v.draw_slicks);
        rows.reset_by(on_off(d.draw_slicks), vreset(u::VIDEO_ROW_DRAW_SLICKS));
        rows.switch(step(u::VIDEO_ROW_DRAW_ENTITIES, usize::from(v.draw_entities)), "Draw entities",
            "NetRadiant-style entity overlay. A colored box and classname label above every map entity, colored by category, with lines to its target/targetname links. Rebuilt every tick while on. Not saved between sessions.",
            "r_drawEntities", v.draw_entities);
        rows.reset_by(on_off(d.draw_entities), vreset(u::VIDEO_ROW_DRAW_ENTITIES));
        rows.choice(step(u::VIDEO_ROW_CULL_DEBUG, v.cull_debug.index()), "Cull rejection debug",
            "Why geometry was culled. Counters only keeps the scene unobstructed. Hi-Z only shows magenta dots for GPU wall occlusion; Rejection reasons also shows frustum, PVS and area rejections. Dots never accumulate into a solid fill.",
            "r_cullDebug", &CULL_LABELS, v.cull_debug.index());
        rows.reset_by(CULL_LABELS[d.cull_debug.index().min(3)], vreset(u::VIDEO_ROW_CULL_DEBUG));

        rows.section("Performance");
        let fps = v.draw_fps;
        let mut labels: Vec<&str> = overlay::PRESETS.iter().map(|(_, label)| *label).collect();
        // A hand-picked mask shows as its own, inert segment.
        let level = overlay::PRESETS.iter().position(|(flags, _)| *flags == fps)
            .unwrap_or_else(|| { labels.push("Custom"); labels.len() - 1 });
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&(flags, _)) = overlay::PRESETS.get(k) {
                    app.video_selected = u::VIDEO_ROW_DRAW_FPS;
                    app.video.draw_fps = overlay::sanitize(flags);
                    app.mark_config_dirty();
                    app.publish_ui();
                }
            }),
            "Performance overlay",
            "How much to show. Each level turns on a set of the sections below; change any of them for a custom mix.",
            "cg_drawFPS", &labels, level);
        rows.reset_by(overlay::preset_label(d.draw_fps).unwrap_or(""), vreset(u::VIDEO_ROW_DRAW_FPS));
        for (bit, label, tip) in overlay::SECTIONS {
            rows.switch(act_n(|app, bit, value| if let Value::Bool(_) = value {
                    app.video_selected = u::VIDEO_ROW_DRAW_FPS;
                    app.video.draw_fps = overlay::sanitize(app.video.draw_fps ^ bit as u16);
                    app.mark_config_dirty();
                    app.publish_ui();
                }, u32::from(bit)),
                &format!("Overlay: {label} ({bit})"), tip, "cg_drawFPS", fps & bit != 0);
            rows.set_default(Some(Value::Bool(d.draw_fps & bit != 0)));
        }
        rows.switch(step(u::VIDEO_ROW_PERF_TRACE, usize::from(v.perf_trace)), "Perf console trace",
            "Per-frame timing lines in the console and log. Noisy, and it costs frame time itself.",
            "r_perfTrace", v.perf_trace);
        rows.reset_by(on_off(d.perf_trace), vreset(u::VIDEO_ROW_PERF_TRACE));
        rows.switch(step(u::VIDEO_ROW_GPU_TIMINGS, usize::from(v.gpu_timings)), "GPU timestamps",
            "Real per-pass GPU durations. Overlay sections that show GPU times turn this on by themselves; use this switch for the console trace and captures. Session-only; starts off after restart.",
            "r_gpuTimings", v.gpu_timings);
        rows.reset_by(on_off(d.gpu_timings), vreset(u::VIDEO_ROW_GPU_TIMINGS));

        let n = &self.network;
        rows.section("Prediction");
        rows.cvar_switch("Correct mispredicted events",
            "Re-fire events a replay corrected. When a replay or server snapshot puts a different event where this client already played one, plays the corrected event (OpenJK CG_CheckChangedPredictableEvents). Raven shipped that call commented out and JKA forks inherited it, so off matches them; Quake 3 ran it. Unlike the diagnostics below, this changes what you see and hear. It never affects Pmove or the command sent to the server.",
            "cg_correctPredictedEvents", n.correct_predicted_events);
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_cv("cg_predictionDebug", if on { "1" } else { "0" });
                app.publish_transient_ui();
            }),
            "Prediction diagnostics",
            "Predicted state and the last miss on screen. Current predicted origin/ground state, view correction, the OpenJK 0.25-unit ground trace and 64-unit ground probe; rich miss details also go to the console.",
            "cg_predictionDebug", n.prediction_debug);
        rows.cvar_switch("Print prediction misses",
            "Compact OpenJK-style miss lines. Prediction diagnostics adds richer state/trace lines.",
            "cg_showMiss", n.show_miss);
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_cv("cg_predictionMissHighlight", if on { "1" } else { "0" });
                app.publish_transient_ui();
            }),
            "Highlight prediction misses",
            "Red border flash on a large correction. 350 ms when a correction exceeds the threshold, making rare one/few-frame failures easy to spot.",
            "cg_predictionMissHighlight", n.prediction_miss_highlight);
        rows.text(act_text(|app, text| {
                if let Ok(value) = text.trim().trim_end_matches('u').trim().parse::<f32>() {
                    app.set_cv("cg_predictionMissThreshold", &format!("{:.2}", value.clamp(0.0, 4096.0)));
                    app.publish_transient_ui();
                }
            }),
            "Miss highlight threshold",
            "Correction distance in JKA units. 8 filters tiny routine corrections while still catching visible positional failures.",
            "cg_predictionMissThreshold", &format!("{:.2}", n.prediction_miss_threshold), "units", None, false);
        rows.current_last(&format!("{:.2}", n.prediction_miss_threshold));
        if n.no_predict {
            rows.note("cg_noPredict is on, so the live predictor and its ground traces are inactive.", Tone::Faint);
        }

        rows.section("Reflection debug");
        rows.switch(step(u::VIDEO_ROW_PLANAR_REFLECTIONS, usize::from(v.reflection_debug)), "Reflection resolver debug",
            "Shows each surface's reflection source. Magenta = planar, green = valid SSR hit, blue = cubemap/probe fallback, gray = SSR-eligible surface with no valid hit, black = no enhanced reflection path.",
            "r_reflectionDebug", v.reflection_debug);
        rows.reset_by(on_off(d.reflection_debug), vreset(u::VIDEO_ROW_PLANAR_REFLECTIONS));
        let planar: Vec<&str> = PlanarReflectionDebugMode::ALL.iter().map(|mode| mode.label()).collect();
        let current = PlanarReflectionDebugMode::ALL.iter().position(|m| *m == v.planar_reflection_debug).unwrap_or(0);
        rows.dropdown(step(u::VIDEO_ROW_PLANAR_REFLECTION_DEBUG, current), "Planar reflection debug",
            "Planar-pass diagnostics. Candidates, selected plane, render target, applied sample or binding test.",
            "r_planardebug", &planar, current);
        rows.reset_by(d.planar_reflection_debug.label(), vreset(u::VIDEO_ROW_PLANAR_REFLECTION_DEBUG));

        ("Debug & tools".to_owned(), "Renderer diagnostics and instrumentation.".to_owned())
    }
}
