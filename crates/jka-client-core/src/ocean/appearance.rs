//! Authored water appearance reduced once at upload, without GPU readback.
//! Source images are analyzed at upload; only FFT data shades promoted water.
use crate::{
    materials::{BlendFactor, TextureData},
    scene::{BlendMode, DrawBatch, GpuVertex},
};
use jka_assets::shader::{AlphaGen, RgbGen, Shader, TcGen, TcMod};
pub use jka_render_core::source_water::SourceWater;

/// Ordinary promoted water should never collapse into an almost-flat sheet.
pub const DEFAULT_PROMOTED_AMPLITUDE: f32 = 10.0;
pub const MIN_PROMOTED_AMPLITUDE: f32 = 10.0;
/// Constant displacement offsets are not waves. An authored geometric wave
/// takes precedence over the image heuristic, but promotion still enforces the
/// minimum visible ocean amplitude.
pub fn deformation_amplitude(shader: &Shader) -> Option<f32> {
    let wave = shader.vertex_wave.map_or(0.0, |w| w.wave.amplitude.abs());
    let bulge = shader
        .bulge
        .filter(|b| !b.is_static())
        .map_or(0.0, |b| b.height.abs());
    let amplitude = wave.max(bulge);
    (amplitude.is_finite() && amplitude > 0.0).then_some(amplitude)
}

pub fn amplitude_from_shader(shader: &Shader) -> f32 {
    deformation_amplitude(shader).map_or(DEFAULT_PROMOTED_AMPLITUDE, |a| {
        a.clamp(MIN_PROMOTED_AMPLITUDE, 16384.0)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveHeuristic {
    pub variation: f32,
    pub amplitude: f32,
    pub chop: f32,
    pub foam: f32,
    pub wavelength: f32,
}

/// Bounded sampling of the original image, before its mip chain erases detail.
/// Color variation is a hint about the painted sea state, not a height map.
pub fn texture_variation(texture: &TextureData) -> f32 {
    let pixels = (texture.width as usize * texture.height as usize).min(texture.rgba.len() / 4);
    if pixels == 0 {
        return 0.0;
    }
    let count = pixels.min(4096);
    let mut sum = 0.0f64;
    let mut squared = 0.0f64;
    for i in 0..count {
        // Jitter within each stratum to avoid aliasing repeating textures
        // (a fixed stride can sample only dark squares of a checkerboard).
        let start = i * pixels / count;
        let end = (i + 1) * pixels / count;
        let mut hash = (i as u32).wrapping_add(0x9e3779b9);
        hash = (hash ^ (hash >> 16)).wrapping_mul(0x85ebca6b);
        hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2ae35);
        hash ^= hash >> 16;
        let offset = (start + hash as usize % (end - start).max(1)) * 4;
        let p = &texture.rgba[offset..offset + 4];
        let luma = (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64) / 255.0;
        sum += luma;
        squared += luma * luma;
    }
    let mean = sum / count as f64;
    (((squared / count as f64 - mean * mean).max(0.0).sqrt() * 4.0) as f32).clamp(0.0, 1.0)
}

pub fn wave_heuristic(variation: f32, deformation: Option<f32>) -> WaveHeuristic {
    let v = if variation.is_finite() {
        variation.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let amplitude = deformation
        .filter(|a| a.is_finite())
        .unwrap_or(8.0 + 24.0 * v)
        .clamp(MIN_PROMOTED_AMPLITUDE, 16384.0);
    // Deforms can imply a stronger sea than the painted texture alone.
    let activity = v.max((amplitude / 64.0).clamp(0.0, 1.0));
    WaveHeuristic {
        variation: v,
        amplitude,
        chop: 0.08 + 0.5 * activity,
        foam: 0.05 + 0.95 * activity,
        wavelength: 256.0 + 512.0 * activity,
    }
}

pub fn base_uv_scroll_velocity(mods: &[TcMod]) -> Option<[f32; 2]> {
    // final_uv = linear * base_uv + velocity * time + constant
    let mut linear = [[1.0f32, 0.0], [0.0, 1.0]];
    let mut velocity = [0.0f32; 2];
    let mut has_scroll = false;
    for modifier in mods {
        match *modifier {
            TcMod::Scroll(x, y) => {
                velocity[0] += x;
                velocity[1] += y;
                has_scroll |= x.abs() + y.abs() > 1.0e-6;
            }
            TcMod::Scale(x, y) => {
                linear[0][0] *= x;
                linear[0][1] *= x;
                linear[1][0] *= y;
                linear[1][1] *= y;
                velocity[0] *= x;
                velocity[1] *= y;
            }
            TcMod::Transform(v) => {
                let m = [[v[0], v[2]], [v[1], v[3]]];
                let old = linear;
                linear = [
                    [
                        m[0][0] * old[0][0] + m[0][1] * old[1][0],
                        m[0][0] * old[0][1] + m[0][1] * old[1][1],
                    ],
                    [
                        m[1][0] * old[0][0] + m[1][1] * old[1][0],
                        m[1][0] * old[0][1] + m[1][1] * old[1][1],
                    ],
                ];
                velocity = [
                    m[0][0] * velocity[0] + m[0][1] * velocity[1],
                    m[1][0] * velocity[0] + m[1][1] * velocity[1],
                ];
            }
            TcMod::Rotate(_) | TcMod::Stretch(_) => return None,
            TcMod::Turb { .. } => {}
        }
    }
    if !has_scroll {
        return None;
    }

    let det = linear[0][0] * linear[1][1] - linear[0][1] * linear[1][0];
    if !det.is_finite() || det.abs() < 1.0e-8 {
        return None;
    }
    // Quake samples base_uv + scroll*time; visible texture phase therefore
    // travels in the opposite direction in the unmodified base UVs.
    Some([
        -(linear[1][1] * velocity[0] - linear[0][1] * velocity[1]) / det,
        -(-linear[1][0] * velocity[0] + linear[0][0] * velocity[1]) / det,
    ])
}

fn swell_direction_from_base_uv_velocity(
    vertices: &[GpuVertex],
    base_velocity: [f32; 2],
) -> Option<f32> {
    for triangle in vertices.chunks_exact(3) {
        let du1 = [
            triangle[1].uv[0] - triangle[0].uv[0],
            triangle[1].uv[1] - triangle[0].uv[1],
        ];
        let du2 = [
            triangle[2].uv[0] - triangle[0].uv[0],
            triangle[2].uv[1] - triangle[0].uv[1],
        ];
        let uv_det = du1[0] * du2[1] - du2[0] * du1[1];
        if !uv_det.is_finite() || uv_det.abs() < 1.0e-8 {
            continue;
        }
        // Coefficients in the triangle's two world-space edge vectors.
        let c0 = (base_velocity[0] * du2[1] - du2[0] * base_velocity[1]) / uv_det;
        let c1 = (du1[0] * base_velocity[1] - base_velocity[0] * du1[1]) / uv_det;
        let world = [
            (triangle[1].position[0] - triangle[0].position[0]) * c0
                + (triangle[2].position[0] - triangle[0].position[0]) * c1,
            (triangle[1].position[2] - triangle[0].position[2]) * c0
                + (triangle[2].position[2] - triangle[0].position[2]) * c1,
        ];
        let length = world[0].hypot(world[1]);
        if length.is_finite() && length > 1.0e-6 {
            // OceanAuthoring direction maps to render XZ as [cos(a), -sin(a)].
            return Some(
                (-world[1])
                    .atan2(world[0])
                    .to_degrees()
                    .rem_euclid(360.0),
            );
        }
    }
    None
}

/// Recover the visible world-space travel direction of an authored `tcMod scroll`.
///
/// Quake stages sample `uv + scroll * time`, so the painted feature itself moves
/// in the opposite UV direction. We first undo affine tcMods around the scroll,
/// then use the face's actual base-UV mapping to turn that UV velocity into
/// renderer XZ motion. This avoids assuming that the texture's U/V axes line up
/// with world X/Z. Dynamic `tcMod rotate` has no fixed heading, so those stages
/// deliberately fall back to the map/shared swell direction.
pub fn swell_direction_from_stage(source: &DrawBatch, vertices: &[GpuVertex]) -> Option<f32> {
    if !matches!(source.tc_gen, TcGen::Base) {
        return None;
    }
    let base_velocity = base_uv_scroll_velocity(&source.tc_mods)?;
    let slice = &vertices[source.vertices.start as usize..source.vertices.end as usize];
    swell_direction_from_base_uv_velocity(slice, base_velocity)
}

/// The image of a water shader's `tcGen environment` stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentImage {
    /// Index into the world's textures.
    pub texture: usize,
    /// The stage's `tcMod scale`.
    pub scale: [f32; 2],
}

impl EnvironmentImage {
    /// The first such stage of a batch: its own, or one folded into it.
    pub fn of(batch: &crate::scene::DrawBatch) -> Option<Self> {
        std::iter::once(batch).chain(&batch.additive_companions)
            .find(|stage| matches!(stage.tc_gen, jka_assets::shader::TcGen::Environment)
                && !stage.texture_is_lightmap && stage.texture.is_some())
            .map(|stage| Self {
                texture: stage.texture.unwrap(),
                scale: stage.tc_mods.iter().fold([1.0; 2], |s, tc_mod| match tc_mod {
                    jka_assets::shader::TcMod::Scale(x, y) => [s[0] * x, s[1] * y],
                    _ => s,
                }),
            })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PromotedOcean {
    pub index: usize,
    pub name: String,
    pub surface: super::OceanSurface,
    pub kind: super::water_kind::WaterKind,
    pub heuristic: WaveHeuristic,
    /// Colour and clarity of the authored shader.
    pub water: Option<SourceWater>,
    pub roughness: Option<f32>,
    /// Geometric deformation as authored, without the ocean's minimum-height
    /// heuristic. A flat Quake pond must not inherit a 10-unit ocean swell.
    pub source_deformation: Option<f32>,
    /// Actual authored alpha, only for standard source-alpha blending. Additive,
    /// screen and opaque stages do not encode optical transparency in alpha.
    pub source_alpha: Option<f32>,
    /// World-space swell heading recovered from the authored water stage's
    /// tcMod scroll, when its base UV mapping gives us a stable direction.
    pub swell_direction: Option<f32>,
    /// What the authored shader reflects (`WaterReflections::MAP`).
    pub environment: Option<EnvironmentImage>,
}

impl PromotedOcean {
    pub fn label(&self) -> String {
        let x = (self.surface.minimum[0] + self.surface.maximum[0]) * 0.5;
        let y = -(self.surface.minimum[1] + self.surface.maximum[1]) * 0.5;
        format!(
            "Pool {} / {} / ({x:.0}, {y:.0}, {:.0})",
            self.index + 1,
            self.name,
            self.surface.plane_height
        )
    }
}


/// Stable shader ids; zero in ocean_waves.z means the physical ocean default,
/// otherwise z = source factor + 1 and w = destination factor.
pub fn blend_factors(blend: BlendMode) -> [f32; 2] {
    fn id(factor: BlendFactor) -> f32 {
        match factor {
            BlendFactor::Zero => 0.0,
            BlendFactor::One => 1.0,
            BlendFactor::SrcColor => 2.0,
            BlendFactor::OneMinusSrcColor => 3.0,
            BlendFactor::SrcAlpha => 4.0,
            BlendFactor::OneMinusSrcAlpha => 5.0,
            BlendFactor::DstColor => 6.0,
            BlendFactor::OneMinusDstColor => 7.0,
            BlendFactor::DstAlpha => 8.0,
            BlendFactor::OneMinusDstAlpha => 9.0,
            BlendFactor::SrcAlphaSaturate => 10.0,
        }
    }
    match blend {
        BlendMode::Opaque => [0.0; 2],
        BlendMode::Custom(src, dst) => [id(src) + 1.0, id(dst)],
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Appearance {
    pub color: [f32; 4],
    pub material: [f32; 4],
    pub waves: [f32; 4],
    pub heuristic: WaveHeuristic,
    /// Mean source color with baked stage brightness, for blend-mode transparency.
    pub blend_color: [f32; 4],
}

pub fn texture_mean(texture: &TextureData) -> [f32; 4] {
    let mut offset = 0;
    let mut width = texture.width.max(1);
    let mut height = texture.height.max(1);
    for _ in 1..texture.mip_level_count.max(1) {
        offset += (width * height * 4) as usize;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    let Some(bytes) = texture
        .rgba
        .get(offset..offset + (width * height * 4) as usize)
    else {
        return [1.0; 4];
    };
    let mut mean = [0.0; 4];
    for pixel in bytes.chunks_exact(4) {
        let rgb = [pixel[0], pixel[1], pixel[2]].map(|c| c as f32 / 255.0);
        let rgb = if texture.srgb {
            super::optics::linear_color(rgb)
        } else {
            rgb
        };
        for i in 0..3 {
            mean[i] += rgb[i];
        }
        mean[3] += pixel[3] as f32 / 255.0;
    }
    mean.map(|c| c / (width * height) as f32)
}

/// What the stages of a water shader add up to, drawn in their order over a dark bed the way the game blends them
/// (on encoded colours). Light is left out: lightmaps, baked vertex brightness and environment images.
/// `stages`: every batch of one surface. None without a picture to go by.
pub fn source_water<'a>(
    stages: impl IntoIterator<Item = &'a DrawBatch>, vertices: &[GpuVertex], textures: &[TextureData],
) -> Option<SourceWater> {
    /// Encoded brightness of the bed.
    const BED: f32 = 0.15;
    let mut added = [0.0f32; 3];
    let mut through = [1.0f32; 3];
    let mut painted = false;
    for stage in stages.into_iter().flat_map(|batch| std::iter::once(batch).chain(&batch.additive_companions)) {
        if matches!(stage.tc_gen, TcGen::Environment) { continue; }
        let (source, destination) = match stage.pipeline.blend {
            BlendMode::Opaque => (BlendFactor::One, BlendFactor::Zero),
            BlendMode::Custom(source, destination) => (source, destination),
        };
        let light = stage.texture_is_lightmap;
        let white = light || stage.texture_is_white;
        let texels = if white { vec![[1.0; 4]] } else {
            let Some(texels) = stage.texture.and_then(|i| textures.get(i)).and_then(small_mip) else { continue };
            texels
        };
        painted |= !white;
        let tint = if light { [1.0; 4] } else { stage_tint(stage, vertices) };
        // dst = plus + times * dst, averaged over the picture.
        let (mut plus, mut times) = ([0.0f32; 3], [0.0f32; 3]);
        for texel in &texels {
            let texel: [f32; 4] = std::array::from_fn(|i| (texel[i] * tint[i]).clamp(0.0, 1.0));
            for i in 0..3 {
                let factor = |factor| match factor {
                    BlendFactor::Zero => 0.0,
                    BlendFactor::One | BlendFactor::DstAlpha => 1.0,
                    BlendFactor::SrcColor => texel[i],
                    BlendFactor::OneMinusSrcColor => 1.0 - texel[i],
                    BlendFactor::SrcAlpha | BlendFactor::SrcAlphaSaturate => texel[3],
                    BlendFactor::OneMinusSrcAlpha => 1.0 - texel[3],
                    BlendFactor::OneMinusDstAlpha => 0.0,
                    BlendFactor::DstColor | BlendFactor::OneMinusDstColor => 0.5,
                };
                times[i] += factor(destination);
                match source {
                    BlendFactor::DstColor => times[i] += texel[i],
                    BlendFactor::OneMinusDstColor => { plus[i] += texel[i]; times[i] -= texel[i]; }
                    source => plus[i] += factor(source) * texel[i],
                }
            }
        }
        for i in 0..3 {
            let (plus, times) = (plus[i] / texels.len() as f32, times[i] / texels.len() as f32);
            added[i] = (plus + times * added[i]).clamp(0.0, 1.0);
            through[i] = (times * through[i]).clamp(0.0, 1.0);
        }
    }
    if !painted { return None; }
    // Light that covers nothing (additive stages) still drowns what lies under it.
    let covers = through.iter().map(|t| 1.0 - t).fold(0.0f32, f32::max);
    let glare = (added.iter().copied().fold(0.0f32, f32::max) - covers).max(0.0);
    Some(SourceWater {
        color: super::optics::linear_color(std::array::from_fn(|i| (added[i] + through[i] * BED).min(1.0))),
        through: through.map(|t| t * (1.0 - glare)),
    })
}

/// The constant and vertex tint of a stage, without baked brightness.
fn stage_tint(stage: &DrawBatch, vertices: &[GpuVertex]) -> [f32; 4] {
    let mut tint = stage.color;
    let drawn = vertices.get(stage.vertices.start as usize..stage.vertices.end as usize).unwrap_or(&[]);
    let mean: [f32; 4] = std::array::from_fn(|i| drawn.iter().map(|v| v.color[i]).sum::<f32>() / drawn.len().max(1) as f32);
    let hue = match stage.rgb_gen {
        RgbGen::Vertex | RgbGen::ExactVertex => Some([mean[0], mean[1], mean[2]]),
        RgbGen::OneMinusVertex => Some([1.0 - mean[0], 1.0 - mean[1], 1.0 - mean[2]]),
        _ => None,
    };
    if let Some(hue) = hue {
        let peak = hue.iter().copied().fold(0.0f32, f32::max);
        if peak > 0.001 { for i in 0..3 { tint[i] *= hue[i] / peak; } }
    }
    match stage.alpha_gen {
        AlphaGen::Vertex => tint[3] *= mean[3],
        AlphaGen::OneMinusVertex => tint[3] *= 1.0 - mean[3],
        _ => {}
    }
    tint
}

/// The texels as stored (0..1) of the first mip at most 64 wide, or of the smallest there is.
fn small_mip(texture: &TextureData) -> Option<Vec<[f32; 4]>> {
    let (mut offset, mut width, mut height) = (0, texture.width.max(1), texture.height.max(1));
    for _ in 1..texture.mip_level_count.max(1) {
        if width <= 64 { break; }
        offset += (width * height * 4) as usize;
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    let bytes = texture.rgba.get(offset..offset + (width * height * 4) as usize)?;
    Some(bytes.chunks_exact(4).map(|p| std::array::from_fn(|i| f32::from(p[i]) / 255.0)).collect())
}

/// Colour cue of one authored stage: its hue with peak 1, and how strong it is. Of a surface's
/// stages the strongest counts.
/// Multiplicative (DstColor/Zero source) shadow stages, lightmaps and environment
/// stages carry no body colour. For slime; water has `source_water`.
pub fn stage_hue(source: &DrawBatch, vertices: &[GpuVertex], textures: &[TextureData]) -> Option<([f32; 3], f32)> {
    if source.texture_is_lightmap || matches!(source.tc_gen, TcGen::Environment)
        || matches!(source.pipeline.blend, BlendMode::Custom(BlendFactor::DstColor | BlendFactor::Zero, _))
    {
        return None;
    }
    let color = from_stage(source, vertices, textures).color;
    let rgb = [color[0], color[1], color[2]];
    if !rgb.iter().all(|c| c.is_finite()) { return None; }
    let peak = rgb.iter().copied().fold(0.0f32, f32::max);
    let low = rgb.iter().copied().fold(1.0f32, f32::min);
    let saturation = if peak > 0.02 { (peak - low) / peak } else { 0.0 };
    if saturation <= 0.08 { return None; }
    // Mean texels are washed out by highlights: deepen the hue a little.
    let boost = ((saturation * 1.35).min(1.0)) / saturation;
    let hue = rgb.map(|c| ((peak + (c - peak) * boost) / peak).clamp(0.0, 1.0));
    Some((hue, saturation * peak))
}

pub fn from_stage(
    source: &DrawBatch,
    vertices: &[GpuVertex],
    textures: &[TextureData],
) -> Appearance {
    let mean = source
        .texture
        .and_then(|i| textures.get(i))
        .map(texture_mean)
        .unwrap_or([1.0; 4]);
    let mut color = mean;
    let slice = &vertices[source.vertices.start as usize..source.vertices.end as usize];
    let mut vertex = [0.0; 4];
    for v in slice {
        for i in 0..4 {
            vertex[i] += v.color[i];
        }
    }
    vertex = vertex.map(|c| c / slice.len().max(1) as f32);
    let mut tint = source.color;
    match source.rgb_gen {
        RgbGen::Vertex | RgbGen::ExactVertex => {
            // Preserve vertex chromaticity. Baked brightness is supplied by the
            // ocean lighting path, rather than charged a second time here.
            let peak = vertex[0].max(vertex[1]).max(vertex[2]).max(0.001);
            for i in 0..3 {
                tint[i] *= vertex[i] / peak;
            }
        }
        RgbGen::OneMinusVertex => {
            for i in 0..3 {
                tint[i] *= 1.0 - vertex[i];
            }
        }
        _ => {}
    }
    match source.alpha_gen {
        AlphaGen::Vertex => tint[3] *= vertex[3],
        AlphaGen::OneMinusVertex => tint[3] *= 1.0 - vertex[3],
        _ => {}
    }
    for i in 0..4 {
        color[i] = (color[i] * tint[i]).clamp(0.0, 1.0);
    }
    // The original blend stage already carries baked vertex brightness. Keep
    // that strength: alpha=1 in a JPEG does not make an additive/screen stage opaque.
    let mut stage_color = source.color;
    match source.rgb_gen {
        RgbGen::Vertex | RgbGen::ExactVertex => {
            for i in 0..3 {
                stage_color[i] *= vertex[i];
            }
        }
        RgbGen::OneMinusVertex => {
            for i in 0..3 {
                stage_color[i] *= 1.0 - vertex[i];
            }
        }
        _ => {}
    }
    match source.alpha_gen {
        AlphaGen::Vertex => stage_color[3] *= vertex[3],
        AlphaGen::OneMinusVertex => stage_color[3] *= 1.0 - vertex[3],
        _ => {}
    }
    let blend = blend_factors(source.pipeline.blend);
    let blend_color = std::array::from_fn(|i| mean[i] * stage_color[i]);
    let reflectance = source.specular_reflectance.unwrap_or([-1.0; 3]);
    let variation = source
        .texture
        .and_then(|i| textures.get(i))
        .map_or(0.0, texture_variation);
    let heuristic = wave_heuristic(
        variation,
        source.water_deformed.then_some(source.water_amplitude),
    );
    Appearance {
        color,
        material: [
            reflectance[0],
            reflectance[1],
            reflectance[2],
            source.roughness_override.unwrap_or(-1.0),
        ],
        // Amplitude is now set directly in the selected surface's render
        // uniform; no hidden multiplier attenuates the user's slider.
        waves: [1.0, heuristic.amplitude, blend[0], blend[1]],
        heuristic,
        blend_color,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    fn image(width: u32, height: u32, rgba: Vec<u8>) -> TextureData {
        TextureData {
            label: String::new(),
            source: None,
            width,
            height,
            rgba: (rgba).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: false,
            srgb: true,
        }
    }

    pub(in crate::ocean) fn pool(index: usize, variation: f32) -> PromotedOcean {
        PromotedOcean {
            index,
            name: format!("water{index}"),
            surface: super::super::OceanSurface {
                plane_height: 100.0,
                minimum: [0.0, 0.0],
                maximum: [1024.0, 1024.0],
            },
            kind: super::super::water_kind::WaterKind::Salt,
            heuristic: wave_heuristic(variation, None),
            water: Some(SourceWater { color: [0.01, 0.03, 0.07], through: [0.4; 3] }),
            roughness: Some(0.4),
            source_deformation: None, source_alpha: None,
            swell_direction: None,
            environment: None,
        }
    }

    fn vertex(position: [f32; 3], uv: [f32; 2]) -> GpuVertex {
        GpuVertex {
            position,
            uv,
            lightmap_uv: [0.0; 2],
            normal: [0.0, 1.0, 0.0],
            color: [1.0; 4],
            alpha_cutoff: 0.0,
        }
    }

    #[test]
    fn promoted_water_scroll_uses_actual_world_texture_axes() {
        let vertices = [
            vertex([0.0, 0.0, 0.0], [0.0, 0.0]),
            vertex([64.0, 0.0, 0.0], [1.0, 0.0]),
            vertex([0.0, 0.0, 64.0], [0.0, 1.0]),
        ];
        let u = base_uv_scroll_velocity(&[TcMod::Scroll(1.0, 0.0)]).unwrap();
        let v = base_uv_scroll_velocity(&[TcMod::Scroll(0.0, 1.0)]).unwrap();
        let u_direction = swell_direction_from_base_uv_velocity(&vertices, u).unwrap();
        let v_direction = swell_direction_from_base_uv_velocity(&vertices, v).unwrap();
        assert!((u_direction - 180.0).abs() < 0.001);
        assert!((v_direction - 90.0).abs() < 0.001);
    }

    #[test]
    fn promoted_water_scroll_respects_tcmod_scale_order() {
        assert_eq!(
            base_uv_scroll_velocity(&[TcMod::Scale(2.0, 1.0), TcMod::Scroll(1.0, 0.0)]),
            Some([-0.5, 0.0])
        );
        assert_eq!(
            base_uv_scroll_velocity(&[TcMod::Scroll(1.0, 0.0), TcMod::Scale(2.0, 1.0)]),
            Some([-1.0, 0.0])
        );
    }

    #[test]
    fn amplitude_links_equal_upstream_at_the_default_sea_and_scale_monotonically() {
        use super::super::authoring::derive_from_amplitude as derive;
        let d = derive(128.0);
        assert_eq!((d.wavelength, d.speed, d.steepness, d.wind_chop, d.foam, d.spray, d.roughness),
            (1400.0, 180.0, 0.65, 1.0, 1.0, 1.0, 0.2));
        let (small, large) = (derive(10.0), derive(400.0));
        assert!(small.roughness < d.roughness && d.roughness < large.roughness);
        assert!(small.wavelength < d.wavelength && d.wavelength < large.wavelength);
        assert!(small.foam < d.foam && small.steepness < d.steepness);
    }

    #[test]
    fn promoted_water_texture_variation_increases_waves_without_flat_calm_water() {
        let calm = image(256, 256, vec![96; 256 * 256 * 4]);
        let mut checker = Vec::new();
        for i in 0..256 * 256 {
            let v = if i % 2 == 0 { 0 } else { 255 };
            checker.extend([v, v, v, 255]);
        }
        let busy = image(256, 256, checker);
        let calm_score = texture_variation(&calm);
        let busy_score = texture_variation(&busy);
        assert_eq!(calm_score, 0.0);
        assert!(
            busy_score > 0.9,
            "sampling must not alias a repeated pattern"
        );
        let a = wave_heuristic(calm_score, None);
        let b = wave_heuristic(busy_score, None);
        assert!(a.amplitude >= MIN_PROMOTED_AMPLITUDE);
        assert!(b.amplitude > a.amplitude && b.chop > a.chop && b.foam > a.foam);
        assert_eq!(texture_variation(&image(0, 0, Vec::new())), 0.0);
    }

    #[test]
    fn promoted_water_deformation_overrides_image_amplitude() {
        assert_eq!(wave_heuristic(1.0, Some(2.0)).amplitude, MIN_PROMOTED_AMPLITUDE);
        assert_eq!(wave_heuristic(0.0, Some(80.0)).amplitude, 80.0);
        assert_eq!(
            wave_heuristic(1.0, Some(0.1)).amplitude,
            MIN_PROMOTED_AMPLITUDE
        );
        assert!(wave_heuristic(0.0, Some(80.0)).foam > wave_heuristic(0.0, None).foam);
    }

    #[test]
    fn texture_tint_uses_linear_rgb_and_unmodified_alpha() {
        let image = TextureData {
            label: String::new(),
            source: None,
            width: 2,
            height: 1,
            rgba: (vec![255, 128, 0, 64, 255, 128, 0, 64, 255, 128, 0, 64]).into(),
            rgba16f: None,
            mip_level_count: 2,
            clamp: false,
            srgb: true,
        };
        let mean = texture_mean(&image);
        assert_eq!(mean[0], 1.0);
        assert!((mean[1] - 0.21586).abs() < 0.0001);
        assert_eq!(mean[2], 0.0);
        assert!((mean[3] - 64.0 / 255.0).abs() < 0.0001);
    }
}
