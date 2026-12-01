//! Live river material authorship.
use super::*;

impl App {
    pub(in crate::app) fn commit_river_settings(&mut self) {
        self.mark_config_dirty();
        self.publish_ui();
    }
    pub(in crate::app) fn commit_river_defaults(&mut self, s: crate::river_settings::Settings) {
        if s.ninja_underwater != self.video.river_settings.ninja_underwater {
            self.video.river_settings.ninja_underwater = s.ninja_underwater;
            self.commit_river_settings();
        }
        if s.underwater_optics != self.video.river_settings.underwater_optics {
            let _ = self.set_console_cvar("r_riverUnderwaterOptics", &s.underwater_optics.to_string());
        }
        if s.foam_minimum_depth != self.video.river_settings.foam_minimum_depth {
            let _ = self.set_console_cvar("r_riverFoamMinimumDepth", &s.foam_minimum_depth.to_string());
        }
        if s.underwater_color != self.video.river_settings.underwater_color {
            let c = s.underwater_color;
            let _ = self.set_console_cvar("r_riverUnderwaterColor", &format!("{} {} {}", c[0], c[1], c[2]));
        }
        if s.underwater_visibility != self.video.river_settings.underwater_visibility {
            let _ = self.set_console_cvar("r_riverUnderwaterVisibility", &s.underwater_visibility.to_string());
        }
        if s.underwater_darkening != self.video.river_settings.underwater_darkening {
            let _ = self.set_console_cvar("r_riverUnderwaterDarkening", &s.underwater_darkening.to_string());
        }
        if s.water.scattering[..3] != self.video.river_settings.water.scattering[..3] {
            let c = s.water.scattering;
            let _ = self.set_console_cvar(
                "r_riverScatteringColor",
                &format!("{} {} {}", c[0], c[1], c[2]),
            );
        }
        if s.water.water_albedo[..3] != self.video.river_settings.water.water_albedo[..3] {
            let c = s.water.water_albedo;
            let _ =
                self.set_console_cvar("r_riverWaterAlbedo", &format!("{} {} {}", c[0], c[1], c[2]));
        }
        if s.foam.base_color[..3] != self.video.river_settings.foam.base_color[..3] {
            let c = s.foam.base_color;
            let _ =
                self.set_console_cvar("r_riverFoamColor", &format!("{} {} {}", c[0], c[1], c[2]));
        }
        if s.foam.scattering_color[..3] != self.video.river_settings.foam.scattering_color[..3] {
            let c = s.foam.scattering_color;
            let _ = self.set_console_cvar(
                "r_riverFoamScatteringColor",
                &format!("{} {} {}", c[0], c[1], c[2]),
            );
        }
        if s.water.scattering[3] != self.video.river_settings.water.scattering[3] {
            let _ = self.set_console_cvar(
                "r_riverScatteringStrength",
                &s.water.scattering[3].to_string(),
            );
        }
        if s.water.absorption[0] != self.video.river_settings.water.absorption[0] {
            let _ =
                self.set_console_cvar("r_riverAbsorptionRed", &s.water.absorption[0].to_string());
        }
        if s.water.absorption[1] != self.video.river_settings.water.absorption[1] {
            let _ =
                self.set_console_cvar("r_riverAbsorptionGreen", &s.water.absorption[1].to_string());
        }
        if s.water.absorption[2] != self.video.river_settings.water.absorption[2] {
            let _ =
                self.set_console_cvar("r_riverAbsorptionBlue", &s.water.absorption[2].to_string());
        }
        if s.water.absorption[3] != self.video.river_settings.water.absorption[3] {
            let _ =
                self.set_console_cvar("r_riverAbsorptionScale", &s.water.absorption[3].to_string());
        }
        if s.water.anisotropy != self.video.river_settings.water.anisotropy {
            let _ = self.set_console_cvar("r_riverAnisotropy", &s.water.anisotropy.to_string());
        }
        if s.water.water_roughness != self.video.river_settings.water.water_roughness {
            let _ = self.set_console_cvar("r_riverRoughness", &s.water.water_roughness.to_string());
        }
        if s.water.water_fresnel_roughness
            != self.video.river_settings.water.water_fresnel_roughness
        {
            let _ = self.set_console_cvar(
                "r_riverFresnelRoughness",
                &s.water.water_fresnel_roughness.to_string(),
            );
        }
        if s.water.water_specular != self.video.river_settings.water.water_specular {
            let _ = self.set_console_cvar("r_riverSpecular", &s.water.water_specular.to_string());
        }
        if s.water.water_fresnel_specular != self.video.river_settings.water.water_fresnel_specular
        {
            let _ = self.set_console_cvar(
                "r_riverFresnelSpecular",
                &s.water.water_fresnel_specular.to_string(),
            );
        }
        if s.water.refraction != self.video.river_settings.water.refraction {
            let _ = self.set_console_cvar("r_riverRefraction", &s.water.refraction.to_string());
        }
        if s.water.refraction_far != self.video.river_settings.water.refraction_far {
            let _ =
                self.set_console_cvar("r_riverRefractionFar", &s.water.refraction_far.to_string());
        }
        if s.water.depth_for_min_refraction
            != self.video.river_settings.water.depth_for_min_refraction
        {
            let _ = self.set_console_cvar(
                "r_riverRefractionDistance",
                &s.water.depth_for_min_refraction.to_string(),
            );
        }
        if s.wave_amount != self.video.river_settings.wave_amount {
            let _ = self.set_console_cvar("r_riverWaveAmount", &s.wave_amount.to_string());
        }
        if s.wave_height != self.video.river_settings.wave_height {
            let _ = self.set_console_cvar("r_riverWaveHeight", &s.wave_height.to_string());
        }
        if s.foam.gain != self.video.river_settings.foam.gain {
            let _ = self.set_console_cvar("r_riverFoamGain", &s.foam.gain.to_string());
        }
        if s.foam.opacity != self.video.river_settings.foam.opacity {
            let _ = self.set_console_cvar("r_riverFoamOpacity", &s.foam.opacity.to_string());
        }
        if s.foam.roughness != self.video.river_settings.foam.roughness {
            let _ = self.set_console_cvar("r_riverFoamRoughness", &s.foam.roughness.to_string());
        }
        if s.foam.specular != self.video.river_settings.foam.specular {
            let _ = self.set_console_cvar("r_riverFoamSpecular", &s.foam.specular.to_string());
        }
        if s.foam.normal_flatness != self.video.river_settings.foam.normal_flatness {
            let _ = self.set_console_cvar(
                "r_riverFoamNormalFlatness",
                &s.foam.normal_flatness.to_string(),
            );
        }
    }
}
