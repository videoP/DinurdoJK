//! Setup > Video > Clouds, natively: cloud renderer, Blue Water clouds,
//! render cost, the JKA cloud model and its tuning (egui `egui_clouds`,
//! `egui_native_clouds`, `egui_cloud_tuning`).
use super::video::{act, act_n, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{CloudRenderResolution, CloudType, VideoSettings};

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn tune(app: &mut App, row: u32, value: Value) {
    match value {
        Value::Bool(_) => app.apply_cloud_tuning(row as usize, true, None),
        Value::Number(n) => app.apply_cloud_tuning(row as usize, false, Some(n)),
        _ => {}
    }
}

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

fn reset_tuning(row: usize) -> VideoId {
    VideoId::Reset(R::CloudTuning(row))
}

const RESOLUTIONS: [CloudRenderResolution; 4] = [
    CloudRenderResolution::Quarter, CloudRenderResolution::Half, CloudRenderResolution::ThreeQuarter, CloudRenderResolution::Full,
];
const RESOLUTION_LABELS: [&str; 4] = ["25%", "50%", "75%", "100%"];
const TYPES: [CloudType; 3] = [CloudType::Cumulus, CloudType::Stratus, CloudType::Storm];
const TYPE_LABELS: [&str; 3] = ["Cumulus", "Stratus", "Storm"];
const QUALITY: [&str; 5] = ["Low", "Medium", "High", "Ultra", "Match sky"];
const GENUS: [&str; 8] = ["Automatic weather", "Cumulus", "Stratus", "Cumulonimbus", "Stratocumulus", "Nimbostratus", "Altocumulus", "Altostratus"];
const HIGH_GENUS: [&str; 4] = ["Automatic", "Cirrus", "Cirrostratus", "Cirrocumulus"];

impl App {
    pub(super) fn clouds_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let on = v.clouds;

        rows.section("Cloud renderer");
        let mode = if !v.clouds { 0 } else if v.cloud_backend == 1 { 2 } else { 1 };
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.clouds = k != 0;
                app.video.cloud_backend = u8::from(k == 2);
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Cloud mode",
            "Volumetric cloud renderer. Off disables volumetric clouds. Legacy Volumetric is DinurdoJK's JKA-based cloud deck; Blue Water Volumetric uses the native Blue Water march and temporal reconstruction. Independent of Sky mode and the ocean.",
            "r_clouds", &["Off", "Legacy Volumetric", "Blue Water Volumetric"], mode);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.cloud_portal_depth = k.min(2) as u8;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Sky portal depth",
            "How clouds treat sky-portal terrain. Off draws clouds over misc_skyportal geometry. Redraw re-renders the portal view depth-only. Reuse has the portal pass write depth itself (needs MSAA off, otherwise Redraw).",
            "", &["Off", "Redraw", "Reuse"], usize::from(v.cloud_portal_depth.min(2)));
        rows.set_default(Some(Value::Index(usize::from(d.cloud_portal_depth.min(2)))));
        rows.disable_last(!on);
        rows.switch(env(u::ENV_ROW_CLOUD_SHADOWS, usize::from(v.cloud_shadows)), "Cloud shadows",
            "Moving cloud shadows on BSP surfaces.", "r_cloudShadows", v.cloud_shadows);
        rows.reset_by(on_off(d.cloud_shadows), reset_env(u::ENV_ROW_CLOUD_SHADOWS));
        rows.disable_last(!on);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_coverage(n) }),
            "Cloud coverage",
            "Fraction of sky filled with clouds. During Relight map, coverage also softens and weakens replacement sunlight and progressively removes the old baked direct sun. Static penumbrae require CSM.",
            "", v.cloud_coverage, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.cloud_coverage));
        rows.reset_by(&percent(d.cloud_coverage), reset_env(u::ENV_ROW_CLOUD_COVERAGE));
        rows.disable_last(!on);

        if on && v.cloud_backend == 1 {
            self.blue_cloud_rows(rows);
        }

        rows.section("Render cost");
        let current = RESOLUTIONS.iter().position(|r| *r == v.cloud_render_resolution).unwrap_or(1);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_environment_quality_segment(u::ENV_ROW_CLOUD_RENDER_RESOLUTION, k);
            }),
            "Render resolution",
            "Cloud buffer size per axis before upscaling. 50% processes a quarter of the cloud pixels; 25% a sixteenth. Lower softens fine detail. Blue Water keeps its 4×4 temporal reconstruction at this resolution; its shadow maps and sky bake follow the quality preset.",
            "r_cloudRenderResolution", &RESOLUTION_LABELS, current);
        rows.reset_by(RESOLUTION_LABELS[RESOLUTIONS.iter().position(|r| *r == d.cloud_render_resolution).unwrap_or(1)],
            reset_env(u::ENV_ROW_CLOUD_RENDER_RESOLUTION));
        rows.disable_last(!on);

        // The JKA cloud model only; hidden under Blue Water clouds.
        if v.cloud_backend == 0 {
            self.jka_cloud_rows(rows, &d);
        }
        ("Clouds".to_owned(), "Cloud renderer and shaping controls.".to_owned())
    }

    fn blue_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Blue Water clouds");
        rows.note("Heights are metres above the map's main sea plane. Blue Water always reconstructs a 4×4 temporal pattern.", Tone::Faint);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.cloud_quality = k.min(4) as u8) }),
            "Cloud quality",
            "Cloud detail and lighting budget. Independent of render resolution. Low uses coarser steps and simpler shapes; Medium restores fine shapes; High adds turbulence, accurate lighting and light shafts; Ultra uses finer steps and larger shadow maps. Match sky follows the sky quality.",
            "", &QUALITY, usize::from(s.cloud_quality.min(4)));
        rows.set_default(Some(Value::Index(usize::from(e.cloud_quality.min(4)))));
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.genus = k.min(GENUS.len() - 1) as u8) }),
            "Native cloud type", "Cloud genus of the main deck. Automatic weather picks it from the weather state.",
            "", &GENUS, usize::from(s.genus).min(GENUS.len() - 1));
        rows.set_default(Some(Value::Index(usize::from(e.genus))));
        macro_rules! cloud {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.$field = n) }),
                    $label, $help, "", s.$field, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(e.$field)));
            };
        }
        cloud!("Cloud base (m)", "Height of the deck's base. Metres above the main sea plane.", altitude, -1000.0, 15000.0, 10.0);
        cloud!("Cloud thickness (m)", "Vertical extent of the deck. In metres.", thickness, 50.0, 12000.0, 10.0);
        cloud!("Horizon coverage", "Cloud cover toward the horizon.", horizon, 0.0, 1.0, 0.01);
        cloud!("Cloud ambient light", "Ambient light inside the clouds.", ambient, 0.0, 3.0, 0.01);
        cloud!("Cloud base shadow", "Darkening of the deck's underside.", base_shadow, 0.0, 1.0, 0.01);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.high_genus = k.min(3) as u8) }),
            "High clouds", "Genus of the high cloud layer. Automatic picks it from the weather state.",
            "", &HIGH_GENUS, usize::from(s.high_genus.min(3)));
        rows.set_default(Some(Value::Index(usize::from(e.high_genus.min(3)))));
        cloud!("High cloud amount", "Cover of the high cloud layer.", high_amount, 0.0, 1.0, 0.01);
        cloud!("High cloud altitude (m)", "Height of the high cloud layer. In metres.", high_altitude, 2000.0, 20000.0, 10.0);
    }

    fn jka_cloud_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        let on = v.clouds;
        rows.section("Cloud model");
        let current = TYPES.iter().position(|t| *t == v.cloud_type).unwrap_or(0);
        rows.choice(env(u::ENV_ROW_CLOUD_TYPE, current), "Cloud type",
            "Shape preset for the deck. Puffy cumulus, flat stratus sheet, or a tall dark storm front.",
            "r_cloudType", &TYPE_LABELS, current);
        rows.reset_by(TYPE_LABELS[TYPES.iter().position(|t| *t == d.cloud_type).unwrap_or(0)], reset_env(u::ENV_ROW_CLOUD_TYPE));
        rows.disable_last(!on);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_quality(n) }),
            "Raymarch quality",
            "Work per cloud ray. Steps through the volume, shadow samples and detail distance; independent of render resolution (fewer rays).",
            "r_cloudQuality", v.cloud_quality, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.cloud_quality));
        rows.reset_by(&percent(d.cloud_quality), reset_env(u::ENV_ROW_CLOUD_QUALITY));
        rows.disable_last(!on);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_height(n) }),
            "Base height", "World height of the deck's bottom. In map units.",
            "", v.cloud_height, u::CLOUD_HEIGHT_MIN, u::CLOUD_HEIGHT_MAX, 1.0);
        rows.display_last(&format!("{:.0} u", v.cloud_height));
        rows.reset_by(&format!("{:.0} u", d.cloud_height), reset_env(u::ENV_ROW_CLOUD_HEIGHT));
        rows.disable_last(!on);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_thickness(n) }),
            "Thickness", "How tall the deck is. Thicker decks are darker underneath and cost more to march.",
            "", v.cloud_thickness, u::CLOUD_THICKNESS_MIN, u::CLOUD_THICKNESS_MAX, 1.0);
        rows.display_last(&format!("{:.0} u", v.cloud_thickness));
        rows.reset_by(&format!("{:.0} u", d.cloud_thickness), reset_env(u::ENV_ROW_CLOUD_THICKNESS));
        rows.disable_last(!on);
        rows.switch(env(u::ENV_ROW_CLOUD_TEMPORAL, usize::from(v.cloud_temporal)), "Temporal interleave",
            "March part of the buffer each frame. Reuses the rest: much cheaper, with some smearing when the camera whips around.",
            "r_cloudTemporal", v.cloud_temporal);
        rows.reset_by(on_off(d.cloud_temporal), reset_env(u::ENV_ROW_CLOUD_TEMPORAL));
        rows.disable_last(!on);

        rows.section("Cloud tuning");
        rows.switch(act_n(tune, u::CLOUD_ROW_TEMPORAL_DEPTH_FIX as u32), "Temporal depth fix",
            "Rejects stale reprojected samples. Samples whose depth no longer matches are dropped, removing ghosting behind moving geometry.",
            "r_cloudTemporalDepthFix", v.cloud_temporal_depth_fix);
        rows.reset_by(on_off(d.cloud_temporal_depth_fix), reset_tuning(u::CLOUD_ROW_TEMPORAL_DEPTH_FIX));
        rows.disable_last(!on);
        macro_rules! tuning {
            ($label:literal, $help:literal, $row:expr, $field:ident, $hi:expr) => {
                rows.slider(act_n(tune, $row as u32), $label, $help, "", v.$field, 0.0, $hi, 0.01);
                rows.display_last(&percent(v.$field));
                rows.reset_by(&percent(d.$field), reset_tuning($row));
                rows.disable_last(!on);
            };
        }
        tuning!("Wind shear", "Top of the deck moves faster than the bottom. Tilts and stretches the clouds.", u::CLOUD_ROW_SHEAR, cloud_shear, 1.0);
        tuning!("Base height variation", "Uneven deck underside. Raises and lowers the base so it is not one flat plane.", u::CLOUD_ROW_BASE_VARIATION, cloud_base_variation, 1.0);
        rows.slider(act_n(tune, u::CLOUD_ROW_SIZE as u32), "Cloud size",
            "Scales cloud masses in all directions. Width already tracks thickness so the shape stays constant; this multiplies on top.",
            "", v.cloud_size, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.2}x", 0.5 * 8.0f32.powf(v.cloud_size)));
        rows.reset_by(&format!("{:.2}x", 0.5 * 8.0f32.powf(d.cloud_size)), reset_tuning(u::CLOUD_ROW_SIZE));
        rows.disable_last(!on);
        tuning!("Thickness variation", "How much column depth varies. At zero every column fills the whole thickness; higher leaves some shallow and some towering.", u::CLOUD_ROW_THICKNESS_VARIATION, cloud_thickness_variation, 1.0);

        rows.section("Dynamics / A/B");
        rows.note("Independent experimental gates, all off by default.", Tone::Faint);
        rows.switch(act_n(tune, u::CLOUD_ROW_SHAPE_EVOLUTION as u32), "Shape evolution",
            "Cloud edges slowly reform. The high-frequency erosion field drifts through the macro weather field.",
            "", v.cloud_shape_evolution);
        rows.reset_by(on_off(d.cloud_shape_evolution), reset_tuning(u::CLOUD_ROW_SHAPE_EVOLUTION));
        rows.disable_last(!on);
        rows.switch(act_n(tune, u::CLOUD_ROW_TERRAIN_INTERACTION as u32), "Terrain interaction",
            "Low cloud rises over terrain. Uses the shared map weather heightfield for terrain and large solid geometry; no effect when the deck is well above the map.",
            "", v.cloud_terrain_interaction);
        rows.reset_by(on_off(d.cloud_terrain_interaction), reset_tuning(u::CLOUD_ROW_TERRAIN_INTERACTION));
        rows.disable_last(!on);
        tuning!("Aerial perspective", "Distant clouds fade into haze. Blends them toward the atmosphere colour.", u::CLOUD_ROW_AERIAL, cloud_aerial, 1.0);
        rows.switch(act_n(tune, u::CLOUD_ROW_SKY_AMBIENT as u32), "Sky-tinted ambient",
            "Shadowed sides take the sky colour. Instead of flat grey.",
            "", v.cloud_sky_ambient);
        rows.reset_by(on_off(d.cloud_sky_ambient), reset_tuning(u::CLOUD_ROW_SKY_AMBIENT));
        rows.disable_last(!on);
        tuning!("History blend", "Previous-frame weight per temporal sample. Higher is smoother and converges cheaper but holds mistakes longer.", u::CLOUD_ROW_HISTORY_BLEND, cloud_history_blend, 0.98);
        tuning!("Motion reject", "Camera movement discards history. At 100% any real movement falls back to a full march (the reference behavior, no smearing); lower keeps the interleave running while moving, at the cost of trails.", u::CLOUD_ROW_MOTION_REJECT, cloud_motion_reject, 1.0);
        rows.switch(act_n(tune, u::CLOUD_ROW_HISTORY_DEPTH_REJECT as u32), "History depth reject",
            "No silhouette drag across the sky. Discards history where solid geometry sits in front of the cloud layer.",
            "", v.cloud_history_depth_reject);
        rows.reset_by(on_off(d.cloud_history_depth_reject), reset_tuning(u::CLOUD_ROW_HISTORY_DEPTH_REJECT));
        rows.disable_last(!on);
    }
}
