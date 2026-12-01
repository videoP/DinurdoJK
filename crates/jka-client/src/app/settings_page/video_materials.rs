//! Setup > Video > Material rendering, natively (egui
//! `egui_material_rendering`).
use super::video::{act, step};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::App;
use crate::ui as u;

impl App {
    pub(super) fn materials_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = u::VideoSettings::default();

        rows.section("Material shading");
        rows.switch(step(u::VIDEO_ROW_PBR, usize::from(v.pbr)), "Physically based rendering (PBR)",
            "Master switch for Rend2-style PBR materials. Off turns off PBR companion-map shading, parallax occlusion, PBR lightgrid/probe response, dynamic-light PBR BRDF shading and emissive companion shading together.",
            "r_pbr", v.pbr);
        rows.reset_by(on_off(d.pbr), vreset(u::VIDEO_ROW_PBR));
        rows.pending_key("pbr");
        rows.switch(step(u::VIDEO_ROW_GEN_NORMAL_MAPS, usize::from(v.gen_normal_maps)), "Generate normal maps",
            "Rend2 fallback for assets without normals. Synthesizes a normal map from diffuse luminance only when no authored normal map exists; with a map loaded, Apply Video Settings reloads it. Useful for old assets, but authored normals are better.",
            "r_genNormalMaps", v.gen_normal_maps);
        rows.reset_by(on_off(d.gen_normal_maps), vreset(u::VIDEO_ROW_GEN_NORMAL_MAPS));
        rows.pending_key("gen_normal_maps");
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_POM, usize::from(v.pom)), "Parallax occlusion mapping (POM)",
            "Apparent depth on PBR materials with height data. Does not generate height maps and is not needed for deluxe mapping or generated normal maps. Live, session-only; changes apply immediately.",
            "r_pom", v.pom);
        rows.reset_by(on_off(d.pom), vreset(u::VIDEO_ROW_POM));
        rows.pending_key("pom");
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_PBR_CUBEMAPS, usize::from(v.pbr_cubemaps)), "Cubemap reflections",
            "Rend2-style PBR environment lighting. Uses authored probes, or captures the map at probe/player-spawn positions with GGX roughness filtering. Does not require SSR. Reflection quality must also be above Off.",
            "r_cubeMapping", v.pbr_cubemaps);
        rows.reset_by(on_off(d.pbr_cubemaps), vreset(u::VIDEO_ROW_PBR_CUBEMAPS));
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_DELUXE_MAPPING, usize::from(v.deluxe_mapping)), "Deluxe mapping",
            "Directional lightmaps for normal and specular response. Uses q3map2 deluxemaps when present; maps without them keep the BSP-lightgrid directional fallback.",
            "r_deluxeMapping", v.deluxe_mapping);
        rows.reset_by(on_off(d.deluxe_mapping), vreset(u::VIDEO_ROW_DELUXE_MAPPING));
        rows.disable_last(!v.pbr);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.video.deluxe_specular = n;
                app.sync_pbr();
                app.mark_config_dirty();
            }),
            "Deluxe specular",
            "Specular from directional baked lighting. Scales only that lobe; 0 disables baked-direction specular while keeping diffuse deluxe relighting.",
            "r_deluxeSpecular", v.deluxe_specular, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.2}×", v.deluxe_specular));
        rows.reset_by(&format!("{:.2}×", d.deluxe_specular), vreset(u::VIDEO_ROW_DELUXE_SPECULAR));
        rows.disable_last(!v.pbr || !v.deluxe_mapping);

        rows.section("Texture sources");
        rows.switch(step(u::VIDEO_ROW_ASSET_OVERRIDES, usize::from(v.allow_asset_overrides)), "Allow asset overrides",
            "Lets addons replace retail assets. JKA/OpenJK VFS policy: higher-priority addon PK3s and loose files may replace assets from retail assets0-3.pk3. When off, ordinary lookups protect those retail paths; active PBR .mtr materials may still load their referenced textures from the material's own package. Also applies without PBR. With a map loaded, Apply Video Settings reloads it.",
            "", v.allow_asset_overrides);
        rows.reset_by(on_off(d.allow_asset_overrides), vreset(u::VIDEO_ROW_ASSET_OVERRIDES));
        rows.pending_key("asset_overrides");

        ("Material rendering".to_owned(), "Physically based material shading and texture sources.".to_owned())
    }
}
