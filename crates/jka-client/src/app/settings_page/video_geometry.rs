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
            "Smoothness of curved walls and surfaces. Higher quality generates more geometry when the map loads. Applies with the pending renderer update or the next map load; lower console values give more detail.",
            "r_subdivisions", &labels, selected);
        rows.reset_to(R::Video(u::VIDEO_ROW_PATCH_SUBDIVISIONS), &["20", "12", "4"]);
        rows.pending_key("patch_subdivisions");

        rows.cvar_choice("Curve detail distance",
            "Keeps curved-surface detail farther away. Higher settings draw more triangles. Changes immediately.",
            "r_lodCurveError", &[("125", "Short"), ("250", "Normal"), ("1000", "Far"), ("2500", "Very far")],
            &v.lod_curve_error.to_string());
        rows.preset_key(R::Video(u::VIDEO_ROW_PATCH_LOD_ERROR));

        rows.section("Texture Relief");
        rows.cvar_dropdown("Relief method",
            "Gives flat map textures real depth. Works with and without PBR, and never changes collision.",
            "r_relief", &[("0", "Off"), ("1", "Parallax"), ("2", "Mesh")], &v.relief.to_string());
        rows.append_help(&super::video::modes(&[
            ("Parallax", "Shifts the texture so it looks deep. The surface and its edges stay flat."),
            ("Mesh", "Builds real bumps out of triangles near the camera. Turning it on reloads the map."),
        ]));
        rows.pending_key("hmm");
        rows.subsettings(|rows| {
            rows.cvar_choice("Relief source",
                "Authored uses only the height maps that come with textures; other textures stay flat. Authored + generated also makes heights from the texture itself where there is no height map.",
                "r_reliefSource", &[("0", "Authored"), ("1", "Authored + generated")], &v.relief_source.to_string());
            rows.pending_key("hmm");
            rows.disable_last(v.relief == 0);
            if v.parallax_relief() {
                rows.cvar_slider("Relief strength",
                    "Depth of the parallax. 1 is the depth set by the material, 0 is flat. Changes immediately.",
                    "r_parallaxScale", v.parallax_scale, 0.0, 4.0, 0.05);
            }
            if v.relief == 2 {
                rows.cvar_slider("Relief strength",
                    "Height of the bumps. 1 is the original material relief, 0 is flat. Nearby meshes are rebuilt when you release the slider, without a reload.",
                    "r_hmmGlobalScale", v.hmm_scale, 0.0, 8.0, 0.01);
                rows.defer_last();
                rows.cvar_choice("Mesh quality",
                    "Quarter, half or full triangle budget, with corresponding error thresholds. Applies with the pending renderer update or the next map load.",
                    "r_hmmQuality", &[("0", "Low"), ("1", "Medium"), ("2", "High")], &self.cv("r_hmmQuality"));
                rows.cvar_dropdown("Mesh algorithm",
                    "How the mesh is built. Original Tesseract is the default; other methods simplify or reconstruct structural features. Applies with the pending renderer update or the next map load.",
                    "r_hmmAlgorithm", &[("0", "Original Tesseract"), ("1", "Simplify"), ("2", "Ribs and bevels"),
                        ("3", "Feature-aligned"), ("4", "Regularized shapes"), ("5", "Primitive prior")],
                    &self.cv("r_hmmAlgorithm"));
                rows.cvar_slider("Mesh distance",
                    "Maximum relief draw distance in world units. 0 draws no relief. Changes immediately; click the value to enter an exact distance.",
                    "r_hmmDistance", v.hmm_distance, 0.0, 1_000_000.0, 1.0);
                rows.logarithmic_last();
                rows.cvar_slider("Mesh fade distance",
                    "Distance in world units over which relief fades to zero before the maximum draw distance. 0 cuts off sharply. Changes immediately; click the value to enter an exact distance.",
                    "r_hmmFadeDistance", v.hmm_fade_distance, 0.0, 1_000_000.0, 1.0);
                rows.logarithmic_last();
            }
        });

        rows.section("Models");
        rows.cvar_switch("Emote effects",
            "Niagara effects baked into emotes. Particles, smoke, sparkles, mesh debris and lights compiled offline from each emote's Niagara systems and played back with the animation clock.",
            "cg_emoteEffects", v.emote_effects);
        rows.switch(step(u::VIDEO_ROW_DRAW_MAP_MODELS, usize::from(v.draw_map_models)), "Map models",
            "MD3 props placed by map entities. Draws misc_model_* and func_static models. Off removes them for a cleaner or faster view. Brush models such as doors and platforms are controlled by Inline BSP models below; static BSP geometry is unaffected.",
            "r_drawMapModels", v.draw_map_models);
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
        rows.pending_key("md3_auto_lod");

        ("Geometry".to_owned(), "World visibility, curved surfaces, heightmap meshing and model rendering.".to_owned())
    }
}
