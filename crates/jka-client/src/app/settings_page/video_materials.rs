//! Setup > Video > Material rendering, natively (egui
//! `egui_material_rendering`).
use super::video::{act, modes, step};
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
            "Rend2 fallback for assets without normals. Synthesizes a normal map from diffuse luminance only when no authored normal map exists; with a map loaded, the pending renderer update reloads it. Useful for old assets, but authored normals are better.",
            "r_genNormalMaps", v.gen_normal_maps);
        rows.reset_by(on_off(d.gen_normal_maps), vreset(u::VIDEO_ROW_GEN_NORMAL_MAPS));
        rows.pending_key("gen_normal_maps");
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_POM, usize::from(v.pom)), "Parallax occlusion mapping (POM)",
            "Apparent depth on PBR materials with height data. Does not generate height maps and is not needed for deluxe mapping or generated normal maps. Live, session-only; changes apply immediately.",
            "r_pom", v.pom);
        rows.reset_by(on_off(d.pom), vreset(u::VIDEO_ROW_POM));
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_PBR_CUBEMAPS, usize::from(v.pbr_cubemaps)), "Cubemap reflections",
            "Rend2-style PBR environment lighting. Uses authored probes, or captures the map at probe/player-spawn positions with GGX roughness filtering. Does not require SSR. Reflection quality must also be above Off.",
            "r_cubeMapping", v.pbr_cubemaps);
        rows.reset_by(on_off(d.pbr_cubemaps), vreset(u::VIDEO_ROW_PBR_CUBEMAPS));
        rows.disable_last(!v.pbr);
        rows.switch(step(u::VIDEO_ROW_DELUXE_MAPPING, usize::from(v.deluxe_mapping)), "Deluxe mapping",
            "Reads q3map2 deluxemaps for the baked light direction. Off (or maps without deluxemaps) uses the BSP lightgrid direction instead; with this off, baked specular runs at full strength as in JKSunny's renderer.",
            "r_deluxeMapping", v.deluxe_mapping);
        rows.reset_by(on_off(d.deluxe_mapping), vreset(u::VIDEO_ROW_DELUXE_MAPPING));
        rows.disable_last(!v.pbr);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.video.deluxe_specular = n;
                app.sync_pbr();
                app.mark_config_dirty();
            }),
            "Deluxe specular",
            "Scales the baked-light specular lobe while Deluxe mapping is on. 0 removes it, which leaves fully metallic surfaces lit only by cubemap reflections.",
            "r_deluxeSpecular", v.deluxe_specular, 0.0, 1.0, 0.01);
        rows.display_last(&format!("{:.2}×", v.deluxe_specular));
        rows.reset_by(&format!("{:.2}×", d.deluxe_specular), vreset(u::VIDEO_ROW_DELUXE_SPECULAR));
        rows.disable_last(!v.pbr || !v.deluxe_mapping);
        rows.cvar_slider("Microshadows", "Small cracks and grooves in PBR materials also shadow direct light, not just ambient light. Affects only surfaces and models with an ambient occlusion map. 0 is off.",
            "r_microShadows", v.micro_shadows, 0.0, 1.0, 0.05);
        rows.disable_last(!v.pbr);

        rows.section("Texture sources");
        let labels = ["Off", "Only for PBR", "On"];
        let current = usize::from(v.asset_override_mode());
        rows.choice(step(u::VIDEO_ROW_ASSET_OVERRIDES, current), "Allow asset overrides",
            "Lets addons replace retail assets. JKA/OpenJK VFS policy: higher-priority addon PK3s and loose files may replace assets from retail assets0-3.pk3. When protected, ordinary lookups keep those retail paths; active PBR .mtr materials may still load their referenced textures from the material's own package. With a map loaded, the pending renderer update reloads it.",
            "fs_allowAssetOverrides", &labels, current);
        rows.append_help(&modes(&[
            ("Off", "Retail assets are never replaced."),
            ("Only for PBR", "Needs PBR on. A retail texture is replaced only by an addon that also ships PBR maps (_n, _rmo, _height, ...) for it; everything else stays retail. With PBR off this behaves like Off."),
            ("On", "Addons replace retail assets as in stock JKA."),
        ]));
        rows.reset_by(labels[usize::from(d.asset_override_mode())], vreset(u::VIDEO_ROW_ASSET_OVERRIDES));
        rows.pending_key("asset_overrides");

        ("Material rendering".to_owned(), "Physically based material shading and texture sources.".to_owned())
    }
}
