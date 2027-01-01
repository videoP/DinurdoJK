//! Authored material parameters. Defaults remain the selected Unreal instance.
use jka_water::river::{foam, slw};

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub water: slw::Parameters,
    pub foam: foam::Settings,
    pub wave_amount: f32,
    pub wave_height: f32,
    /// The medium inside lava and slime; distances in JKA map units. Water uses Tidewater's.
    pub underwater_visibility: f32,
    pub underwater_darkening: f32,
    /// Start of foam generation's depth gate, in map units. Full strength is
    /// derived using the native 150:500 ratio (60:200 map units).
    pub foam_minimum_depth: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            water: slw::Parameters::default(),
            foam: foam::Settings::default(),
            wave_amount: 1.0,
            wave_height: 5.0,
            underwater_visibility: 2304.0,
            underwater_darkening: 2304.0,
            foam_minimum_depth: 60.0,
        }
    }
}
impl Settings {
    /// Reuse the native water medium for opaque/viscous fluids. Distances
    /// remain editable through the shared river settings, scaled for density.
    /// A reserved uniform component identifies the actual fluid to the probe.
    pub fn fluid_uniform(self, kind: crate::river_runtime::FluidKind, tint: Option<[f32; 3]>) -> [[f32; 4]; 26] {
        let mut values = self.uniform();
        if let Some(color) = kind.thick_medium_color() {
            values[16][..3].copy_from_slice(&tint.unwrap_or(color));
            values[16][3] *= 0.125;
            values[17][0] *= 0.125;
            values[17][2] = kind.index() as f32; // selects the shared spectral medium
        }
        values
    }

    /// RiverAuthored: SLW, foam, surface detail and submerged optics.
    pub fn uniform(self) -> [[f32; 4]; 26] {
        let p = self.water;
        let f = self.foam;
        // Treat the shared River controls as edits relative to their reset
        // values. At reset the Ninja material keeps its authored coefficients,
        // texture contrast, and highlights.
        let water_defaults = slw::Parameters::default();
        let foam_defaults = foam::Settings::default();
        let scatter_scale = p.scattering[3] / water_defaults.scattering[3];
        let absorption_distance_scale = water_defaults.absorption[3] / p.absorption[3].max(1.0e-6);
        let scatter: [f32; 3] = std::array::from_fn(|i| {
            p.scattering[i] / water_defaults.scattering[i] * scatter_scale
        });
        let absorb: [f32; 3] = std::array::from_fn(|i| {
            water_defaults.absorption[i] / p.absorption[i].max(1.0e-6) * absorption_distance_scale
        });
        let albedo: [f32; 3] =
            std::array::from_fn(|i| p.water_albedo[i] / water_defaults.water_albedo[i]);
        let foam_color: [f32; 3] =
            std::array::from_fn(|i| f.base_color[i] / foam_defaults.base_color[i]);
        [
            p.scattering,
            p.absorption,
            [
                p.water_albedo[0],
                p.water_albedo[1],
                p.water_albedo[2],
                p.caustics_max_intensity,
            ],
            [
                p.water_specular,
                p.water_fresnel_specular,
                p.water_roughness,
                p.water_fresnel_roughness,
            ],
            [
                p.water_fresnel_exponent,
                p.anisotropy,
                p.velocity_to_mask_waves,
                0.0,
            ],
            [
                p.refraction,
                p.refraction_far,
                p.depth_for_min_refraction,
                p.refraction_bottom_amount,
            ],
            [
                p.critical_angle_dot,
                p.critical_angle_width,
                p.critical_angle_bend_width,
                p.lip_refraction,
            ],
            [p.refraction_depth_bias, 0.0, 0.0, 0.0],
            [
                f.mask_fit,
                f.mask_power,
                f.scattering_fit,
                f.scattering_power,
            ],
            [
                f.low_velocity_scale,
                f.velocity_min,
                f.velocity_max,
                f.normal_flatness,
            ],
            [f.gain, f.power, f.black_point_to_mult, f.render_fit],
            [f.opacity, f.roughness, f.specular, 0.0],
            [f.base_color[0], f.base_color[1], f.base_color[2], 0.0],
            f.scattering_color,
            [
                f.scattering_velocity_min,
                f.scattering_velocity_max,
                0.0,
                0.0,
            ],
            [self.wave_amount, self.wave_height, 0.0, 0.0],
            {
                // Water: only the foam seen from below and the vanilla underside use the color.
                let c = jka_render_core::color::linear_color(jka_render_core::color::UNDERWATER_FOG_COLOR);
                [c[0], c[1], c[2], self.underwater_visibility * 2.5]
            },
            [self.underwater_darkening * 2.5, 0.0, 0.0, 0.0],
            [scatter[0], scatter[1], scatter[2], p.anisotropy - water_defaults.anisotropy],
            [absorb[0], absorb[1], absorb[2], 0.0],
            [
                albedo[0], albedo[1], albedo[2],
                (1.0 - f.normal_flatness) / (1.0 - foam_defaults.normal_flatness),
            ],
            [foam_color[0], foam_color[1], foam_color[2], f.gain],
            [
                p.water_roughness - water_defaults.water_roughness,
                p.water_fresnel_roughness - water_defaults.water_fresnel_roughness,
                p.water_specular / water_defaults.water_specular,
                p.water_fresnel_specular / water_defaults.water_fresnel_specular,
            ],
            [f.roughness - foam_defaults.roughness, f.specular / foam_defaults.specular, f.opacity, 0.0],
            // The map shader's water, per river (LiveRiver::set_source_hint).
            [0.0; 4],
            [0.0; 4],
        ]
    }
}

#[cfg(test)]
mod thick_medium_tests {
    use super::*;
    use crate::river_runtime::FluidKind;
    #[test]
    fn thick_medium_preserves_water_abi_and_overrides_only_medium() {
        let settings = Settings::default();
        let water = settings.uniform();
        assert_eq!(settings.fluid_uniform(FluidKind::Water, None), water);
        for kind in [FluidKind::Slime, FluidKind::Lava] {
            let thick = settings.fluid_uniform(kind, None);
            assert_eq!(&thick[..16], &water[..16]);
            assert_eq!(&thick[18..], &water[18..]);
            assert_eq!(&thick[16][..3], &kind.thick_medium_color().unwrap());
            assert_eq!(thick[17][2], kind.index() as f32);
            assert_eq!(thick[17][1], 0.0);
        }
    }
}
