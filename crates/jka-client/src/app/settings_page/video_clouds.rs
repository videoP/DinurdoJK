//! Setup > Video > Clouds: Blue Water cloud methods and tuning.
use super::video::{act, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{CloudRenderResolution, VideoSettings};

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

const RESOLUTIONS: [CloudRenderResolution; 4] = [
    CloudRenderResolution::Quarter, CloudRenderResolution::Half, CloudRenderResolution::ThreeQuarter, CloudRenderResolution::Full,
];
const RESOLUTION_LABELS: [&str; 4] = ["25%", "50%", "75%", "100%"];
const QUALITY: [&str; 5] = ["Low", "Medium", "High", "Ultra", "Match sky"];
const GENUS: [&str; 8] = ["Automatic weather", "Cumulus", "Stratus", "Cumulonimbus", "Stratocumulus", "Nimbostratus", "Altocumulus", "Altostratus"];
const HIGH_GENUS: [&str; 4] = ["Automatic", "Cirrus", "Cirrostratus", "Cirrocumulus"];

impl App {
    pub(super) fn clouds_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let on = v.clouds;

        rows.section("Cloud renderer");
        rows.cvar_switch("Clouds", "Enable Blue Water clouds.", "r_clouds", on);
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

        rows.section("Render cost");
        let current = RESOLUTIONS.iter().position(|r| *r == v.cloud_render_resolution).unwrap_or(1);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_environment_quality_segment(u::ENV_ROW_CLOUD_RENDER_RESOLUTION, k);
            }),
            "Render resolution",
            "Cloud buffer size per axis before upscaling. 50% processes a quarter of the cloud pixels; 25% a sixteenth. Lower softens fine detail. Blue Water keeps its 4×4 temporal reconstruction at this resolution; cloud quality is independent of the fixed Ultra sky.",
            "r_cloudRenderResolution", &RESOLUTION_LABELS, current);
        rows.reset_by(RESOLUTION_LABELS[RESOLUTIONS.iter().position(|r| *r == d.cloud_render_resolution).unwrap_or(1)],
            reset_env(u::ENV_ROW_CLOUD_RENDER_RESOLUTION));
        rows.disable_last(!on);

        if on { self.blue_cloud_rows(rows); }
        ("Clouds".to_owned(), "Cloud renderer and shaping controls.".to_owned())
    }

    fn blue_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Blue Water clouds");
        rows.note("Heights are metres above the map's main sea plane. Native Blue Water reconstructs a 4×4 temporal pattern.", Tone::Faint);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
            app.edit_sky_environment(|s| s.cloud_impostors = k == 1);
        }), "Cloud rendering method",
            "Native is unchanged. Cached panorama raymarches high-resolution HDR cloud textures over several seconds; BSP sky samples the cache with wind advection, approximate shell parallax and crossfades. Initial capture displays clear sky. Not a volumetric near-cloud or fog renderer.",
            "r_blueCloudImpostors", &["Realtime volumetric", "Cached panorama"], usize::from(s.cloud_impostors));
        rows.set_default(Some(Value::Index(usize::from(e.cloud_impostors))));
        if s.cloud_impostors {
            rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.edit_sky_environment(|s| s.cloud_panorama_size = [1024, 2048, 4096][k.min(2)]);
            }), "Panorama face resolution", "Independent of frame rate and picmip. Two HDR cubes use 96 MiB at 1K, 384 MiB at 2K, 1.5 GiB at 4K. Higher resolution takes longer to fill at the same budget.",
                "r_blueCloudPanoramaSize", &["1024", "2048", "4096"], match s.cloud_panorama_size { 1024 => 0, 4096 => 2, _ => 1 });
            rows.set_default(Some(Value::Index(1)));
        }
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

}
