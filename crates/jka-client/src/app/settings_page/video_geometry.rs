//! Setup > Video > Geometry, natively: world visibility, curved surfaces
//! and models (egui `egui_visibility`, `egui_patches`, `egui_models`).
use super::video::{act, step, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::ui as u;

const CURVE_DETAIL: [(&str, &str); 3] = [("20", "Low"), ("12", "Medium"), ("4", "High")];

impl App {
    pub(super) fn geometry_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("World visibility");
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_distance_cull_scale(n) }),
            "Distance cull",
            "How far away geometry is still drawn. Leave at the map default unless a map pops in too aggressively.",
            "r_distanceCullScale", v.distance_cull_scale, 0.0, u::MAX_DISTANCE_CULL_SCALE, 0.05);
        rows.display_last(&if v.distance_cull_scale <= 0.001 { "Map default".to_owned() }
            else { format!("{:.2}×", v.distance_cull_scale) });
        rows.reset_to(R::Video(u::VIDEO_ROW_DISTANCE_CULL), &[]);

        rows.section("Curved surfaces");
        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_cv("r_nocurves", if on { "0" } else { "1" });
            }),
            "Draw curved surfaces",
            "Shows the map's curved surfaces. Turning this off is a rendering diagnostic and does not change collision.",
            "r_nocurves", !v.no_curves);
        rows.reset_by(if d.no_curves { "Off" } else { "On" }, VideoId::Reset(R::Video(u::VIDEO_ROW_DRAW_CURVES)));

        let requested = f32::from_bits(self.active_map_prepare_options().patch_subdivisions_bits).to_string();
        let labels: Vec<&str> = CURVE_DETAIL.iter().map(|(_, label)| *label).collect();
        let selected = CURVE_DETAIL.iter()
            .position(|(value, _)| crate::app::quality::cvar_values_match(value, &requested)).unwrap_or(usize::MAX);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some((text, _)) = CURVE_DETAIL.get(k) {
                    app.set_patch_menu_cvar("r_subdivisions", text);
                }
            }),
            "Curve detail",
            "Smoothness of curved walls and surfaces. Higher quality generates more geometry when the map loads. Applies with Apply Video Settings or the next map load; lower console values give more detail.",
            "r_subdivisions", &labels, selected);
        rows.reset_to(R::Video(u::VIDEO_ROW_PATCH_SUBDIVISIONS), &["20", "12", "4"]);
        rows.pending_key("patch_subdivisions");

        rows.cvar_choice("Curve detail distance",
            "Keeps curved-surface detail farther away. Higher settings draw more triangles. Changes immediately.",
            "r_lodCurveError", &[("125", "Short"), ("250", "Normal"), ("1000", "Far"), ("2500", "Very far")],
            &v.lod_curve_error.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_PATCH_LOD_ERROR));

        rows.cvar_switch("Stitch patch edges",
            "Closes gaps between neighbouring curves. Repairs compatible mismatched edges between neighbouring curved surfaces. Recommended on at every quality level. Applies with Apply Video Settings or the next map load.",
            "r_patchStitching", v.patch_stitching);
        rows.preset_key(R::Video(u::VIDEO_ROW_PATCH_STITCHING));
        rows.pending_key("patch_stitching");

        rows.switch(act(|app, value| if let Value::Bool(on) = value {
                app.set_cv("r_speeds", if on { "8" } else { "0" });
            }),
            "Patch statistics",
            "Prints patch counts once per second. Patch triangle counts, index uploads and CPU LOD time go to the console. Diagnostic only; presets leave this preference unchanged.",
            "r_speeds", v.speeds == 8);
        rows.reset_to(R::Video(u::VIDEO_ROW_PATCH_STATS), &[]);

        rows.section("Models");
        rows.cvar_switch("Smooth emotes",
            "Cubic interpolation for emotes. Four-frame cubic interpolation for emote body, props and grounding at render rate (including 60 FPS and above). Keeps authored timing and audio; off uses linear interpolation.",
            "cg_emoteCubic", v.emote_cubic);
        rows.cvar_switch("Emote effects",
            "Niagara effects baked into emotes. Particles, smoke, sparkles, mesh debris and lights compiled offline from each emote's Niagara systems and played back with the animation clock.",
            "cg_emoteEffects", v.emote_effects);
        rows.switch(step(u::VIDEO_ROW_DRAW_MAP_MODELS, usize::from(v.draw_map_models)), "Map models",
            "MD3 props placed by map entities. Draws misc_model_* and func_static models. Off removes them for a cleaner or faster view. Brush models such as doors and platforms are controlled by Inline BSP models below; static BSP geometry is unaffected.",
            "", v.draw_map_models);
        rows.reset_by(if d.draw_map_models { "On" } else { "Off" }, VideoId::Reset(R::Video(u::VIDEO_ROW_DRAW_MAP_MODELS)));
        rows.cvar_switch("Static MD3 PVS bounds fallback (A/B)",
            "Recovers wall props culled by origin PVS. OpenJK #1358, BSP/map misc_model_static props only. Off = legacy origin PVS; on = also test the cached rotated/scaled model bounds centre. Changes immediately, with or without the static MD3 BVH; no server entity/mover changes.",
            "r_staticMd3PvsFallback", v.static_md3_pvs_fallback);
        rows.cvar_switch("Inline BSP models",
            "Render-only A/B for brush movers. Server-controlled BSP brush movers (fish, doors, platforms, rotating objects). Does not change collision, server gameplay or BSP static world geometry.",
            "r_drawInlineModels", v.draw_inline_models);
        rows.cvar_switch("Built-in model surfaces",
            "Static BSP surfaces using models/* materials. A render-only shader-path filter (e.g. compiled Costa del Sol trees). This is not true model provenance: map geometry sharing a models/* shader also disappears. Does not affect collision or runtime MD3s.",
            "r_drawBspModelSurfaces", v.draw_bsp_model_surfaces);
        rows.cvar_slider("Model LOD scale",
            "Distance at which models keep detail. Controls Ghoul2, MD3 and compiled BSP-model LODs (default 5). Larger values keep higher-detail meshes farther away; model detail is applied afterwards. Medium, High and Ultra presets use the supported maximum of 100.",
            "r_lodScale", v.lod_scale, crate::fx::LOD_SCALE_MIN, crate::fx::LOD_SCALE_MAX, 0.1);
        rows.preset_key(R::Video(u::VIDEO_ROW_MODEL_LOD_SCALE));
        rows.cvar_choice("Model detail",
            "Bias models toward cheaper LODs. Applies to Ghoul2, MD3 and baked BSP models after projected-size selection. Highest is the default.",
            "r_lodbias", &[("3", "Low"), ("2", "Medium"), ("1", "High"), ("0", "Highest")], &v.ghoul2_lod_bias.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_GHOUL2_LOD_BIAS));
        rows.cvar_switch("Generate missing model LODs",
            "Builds LODs models lack. Generates missing MD3 LODs and eligible compiled BSP-model LODs (default off; independent of graphics presets). Authored _1/_2.md3 variants are always used. Off performs no BSP simplification work at map load; enabling it for a loaded map takes effect on the next map load.",
            "r_md3AutoLod", v.md3_auto_lod);

        ("Geometry".to_owned(), "World visibility, curved surfaces and model rendering.".to_owned())
    }
}
