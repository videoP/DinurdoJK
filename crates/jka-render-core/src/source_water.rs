//! What a map's own water shader says about its water, as the medium that the promoted waters (ocean, lakes, rivers)
//! draw with. One rule for all of them: the shader's colour is what deep water looks like, its opacity how clear it is.

/// The composite of a water shader's stages.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceWater {
    /// Linear colour of the water where its bed is out of sight.
    pub color: [f32; 3],
    /// Share of the bed's light that comes through, per channel.
    pub through: [f32; 3],
}

/// Painted water is as clear in a puddle as in a lake: it is taken to be this deep (metres).
const PAINTED_DEPTH: f32 = 3.0;
/// The least and the most that shaders let through, and what `PAINTED_DEPTH` of water lets through for them. Maps paint
/// most water nearly opaque, which says little of how murky it is, so the murkiest still shows half of its bed.
const PAINTED: [f32; 2] = [0.1, 0.95];
const THROUGH: [f32; 2] = [0.5, 0.95];
/// The brightest that deep water gets. Whiter paint is foam and highlights, which the water draws itself.
const BRIGHTEST: f32 = 0.5;

impl SourceWater {
    /// Extinction per metre at a `clarity` of 1, divided by it.
    pub fn extinction(&self, clarity: f32) -> [f32; 3] {
        self.through.map(|t| {
            let clear = (t.clamp(PAINTED[0], PAINTED[1]) - PAINTED[0]) / (PAINTED[1] - PAINTED[0]);
            -(THROUGH[0] + (THROUGH[1] - THROUGH[0]) * clear).ln() / PAINTED_DEPTH / clarity.max(0.1)
        })
    }

    /// Absorption and scattering per metre of Tidewater's water (`waterAbsorption`, `waterScattering`).
    pub fn medium(&self, clarity: f32) -> ([f32; 3], [f32; 3]) {
        let extinction = self.extinction(clarity);
        let color = self.shown();
        let albedo: [f32; 3] = std::array::from_fn(|i| albedo_of(color[i]));
        (std::array::from_fn(|i| extinction[i] * (1.0 - albedo[i])), std::array::from_fn(|i| extinction[i] * albedo[i]))
    }

    /// The same of Unreal's single layer water, which scatters once and evenly: a quarter of its albedo comes back.
    pub fn single_layer(&self, clarity: f32) -> ([f32; 3], [f32; 3]) {
        let extinction = self.extinction(clarity);
        let color = self.shown();
        let peak = color.iter().copied().fold(0.0f32, f32::max);
        let gain = 4.0 * (0.245 / peak.max(1e-4)).min(1.0);
        let albedo = color.map(|c| c * gain);
        (std::array::from_fn(|i| extinction[i] * (1.0 - albedo[i])), std::array::from_fn(|i| extinction[i] * albedo[i]))
    }

    fn shown(&self) -> [f32; 3] {
        let peak = self.color.iter().copied().fold(0.0f32, f32::max);
        self.color.map(|c| c.max(0.0) * (BRIGHTEST / peak.max(1e-4)).min(1.0))
    }
}

/// Share of an even sky that endless water of this single scattering albedo sends straight up
/// (`jka_lake_scatter` of lake.slang, and Tidewater's).
fn reflectance(albedo: f32) -> f32 {
    let back = albedo * 0.035;
    (albedo * 0.25 + back * (0.33 * 4.0) / (1.0 - albedo + back).max(1e-6)) / (1.0 + 1.0 / 0.75)
}

/// The inverse of `reflectance`, which grows with the albedo.
fn albedo_of(color: f32) -> f32 {
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let middle = (low + high) * 0.5;
        if reflectance(middle) < color { low = middle } else { high = middle }
    }
    (low + high) * 0.5
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_water_has_the_painted_color_and_opacity_sets_its_clarity() {
        let water = SourceWater { color: [0.17, 0.2, 0.23], through: [0.13; 3] };
        let (absorption, scattering) = water.medium(1.0);
        for i in 0..3 {
            let extinction = absorption[i] + scattering[i];
            assert!((reflectance(scattering[i] / extinction) - water.color[i]).abs() < 1e-3);
            assert!((0.5..0.55).contains(&(-extinction * PAINTED_DEPTH).exp()));
        }
        let clear = SourceWater { through: [0.8; 3], ..water };
        assert!(clear.extinction(1.0)[0] < water.extinction(1.0)[0]);
        assert!(water.extinction(2.0)[0] < water.extinction(1.0)[0]);
        // Opaque and black paint stay finite.
        let (absorption, scattering) = SourceWater { color: [0.0; 3], through: [0.0; 3] }.single_layer(1.0);
        assert!(absorption.iter().chain(&scattering).all(|v| v.is_finite() && *v >= 0.0));
    }
}
