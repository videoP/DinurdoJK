//! Source.
use crate::scene::{BTreeMap, DirectionalSun, Shader, ShaderSun};

pub(in crate::scene) fn render_sun(sun: ShaderSun) -> DirectionalSun {
    DirectionalSun::from_q3_angles(sun.color, sun.intensity, sun.azimuth, sun.elevation)
}

pub(in crate::scene) fn authored_sun<'a>(
    shader_names: impl Iterator<Item = &'a str>,
    library: &BTreeMap<String, Shader>,
    warnings: &mut Vec<String>,
) -> Option<DirectionalSun> {
    let mut strongest: Option<(&str, ShaderSun)> = None;
    let mut count = 0usize;
    for name in shader_names {
        let Some(shader) = library.get(name) else {
            continue;
        };
        if !shader.sky {
            continue;
        }
        for &sun in &shader.suns {
            count += 1;
            if strongest.is_none_or(|(_, current)| sun.intensity > current.intensity) {
                strongest = Some((name, sun));
            }
        }
    }
    let (shader_name, sun) = strongest?;
    if count > 1 {
        warnings.push(format!(
            "{count} authored sky suns are referenced; using strongest sun from {shader_name} ({:.0} intensity)",
            sun.intensity
        ));
    }
    Some(render_sun(sun))
}

/// q3map2 sky `q3map_surfacelight` as a uniform sky radiance in engine light
/// units (lightmap value / 255, the same convention as the authored sun).
///
/// q3map2 (light_bounce.cpp RadSubdivideDiffuseLight, light.cpp exact area
/// branch) lights a sample with `formFactor * value * formFactorValueScale(3)
/// * areaScale(0.25)`; a fully open hemisphere has form factor 1. Its colour
/// (shaders.cpp LoadShaderImages) is the raw-byte average of q3map_lightimage,
/// else the shader image, normalized by its largest channel (ColorNormalize).
/// A uniform sky radiance L lights an open receiver the same in engine units.
/// Not modeled: q3map2's `-fast` point approximation and qer_editorimage
/// fallback; partial sky openings use the RC visibility instead of sky polygons.
pub(in crate::scene) fn authored_sky_light<'a>(
    shader_names: impl Iterator<Item = &'a str>,
    library: &BTreeMap<String, Shader>,
    assets: &mut jka_assets::pk3::AssetSearchPath,
    warnings: &mut Vec<String>,
) -> Option<[f32; 3]> {
    let (name, shader) = shader_names
        .filter_map(|name| library.get(name).map(|shader| (name, shader)))
        .filter(|(_, shader)| shader.sky && shader.surface_light > 0.0)
        .max_by(|a, b| a.1.surface_light.total_cmp(&b.1.surface_light))?;
    let radiance = q3map2_area_radiance(name, shader, assets);
    if radiance.is_none() {
        let image = shader.light_image.as_deref().unwrap_or(name);
        warnings.push(format!("sky surfacelight image {image} for {name} not found; no authored sky light"));
    }
    radiance
}

/// q3map2 area-light radiance of one `q3map_surfacelight` shader in engine
/// light units; see `authored_sky_light` for the derivation. The same exact
/// area-light path lights from sky and non-sky emitter surfaces.
fn q3map2_area_radiance(
    name: &str,
    shader: &Shader,
    assets: &mut jka_assets::pk3::AssetSearchPath,
) -> Option<[f32; 3]> {
    let image = shader.light_image.as_deref().unwrap_or(name);
    let color = crate::materials::texture_lookup_candidates(image).iter().find_map(|candidate| {
        let asset = assets.read(candidate, 64 * 1024 * 1024).ok()??;
        let data = crate::materials::decode_texture_data(candidate, &asset.bytes, false, false).ok()?;
        let texels = data.width as usize * data.height as usize;
        let mut sum = [0.0f64; 3];
        for pixel in data.rgba.get(..texels * 4)?.chunks_exact(4) {
            for (total, &byte) in sum.iter_mut().zip(pixel) { *total += f64::from(byte); }
        }
        let max = sum.iter().copied().fold(0.0, f64::max);
        Some(if max > 0.0 { sum.map(|c| (c / max) as f32) } else { [1.0; 3] })
    })?;
    let scale = 0.75 * shader.surface_light / 255.0;
    Some(color.map(|c| c * scale))
}

/// Emitted radiance of non-sky `q3map_surfacelight` shaders, indexed by BSP
/// shader-table index (the draw batches' `bsp_shader_index`). Empty when the
/// map has none. RC treats these surfaces as Lambertian emitters.
pub(in crate::scene) fn authored_surface_emission(
    bsp_shader_names: &[String],
    library: &BTreeMap<String, Shader>,
    assets: &mut jka_assets::pk3::AssetSearchPath,
    warnings: &mut Vec<String>,
) -> Vec<Option<[f32; 3]>> {
    let mut out = Vec::new();
    for (index, name) in bsp_shader_names.iter().enumerate() {
        let Some(shader) = library.get(name).filter(|s| !s.sky && s.surface_light > 0.0) else { continue };
        let Some(radiance) = q3map2_area_radiance(name, shader, assets) else {
            warnings.push(format!("surfacelight image for {name} not found; RC emission omitted"));
            continue;
        };
        if out.is_empty() { out.resize(bsp_shader_names.len(), None); }
        out[index] = Some(radiance);
    }
    out
}

pub(in crate::scene) fn validate_map_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.split('/').any(|segment| {
            segment.is_empty()
                || !segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        })
    {
        return Err("Use a map name such as mp/ffa3, optionally followed by .bsp or .map.".into());
    }
    Ok(())
}

pub(in crate::scene) fn map_asset_name(name: &str, extension: &str) -> Result<String, String> {
    validate_map_name(name)?;
    Ok(format!("maps/{name}.{extension}"))
}

/// Use authored compiler settings when present and standard JK defaults otherwise.
pub(in crate::scene) fn baked_sun_encoding(
    bsp: &jka_assets::bsp::Bsp,
    shader_names: &[String],
    library: &BTreeMap<String, Shader>,
) -> Option<crate::scene::BakedSunEncoding> {
    let command = bsp.entities.iter()
        .find(|entity| entity.get(b"classname") == Some(b"worldspawn"))
        .and_then(|world| world.get(b"_q3map2_cmdline"))
        .and_then(|bytes| std::str::from_utf8(bytes).ok());
    let sun = shader_names.iter().filter_map(|name| library.get(name)).filter(|s| s.sky)
        .flat_map(|s| s.suns.iter()).max_by(|a, b| a.intensity.total_cmp(&b.intensity))?;
    baked_sun_compiler_settings(command, sun.deviance, sun.samples)
}

fn baked_sun_compiler_settings(command: Option<&str>, deviance: f32, samples: u32) -> Option<crate::scene::BakedSunEncoding> {
    let command = command.unwrap_or("");
    let words: Vec<_> = command.split_whitespace().collect();
    let parameter = |name: &str, default: f32| -> Option<f32> {
        match words.iter().rposition(|word| *word == name) {
            Some(index) => words.get(index + 1)?.trim_end_matches(';').parse::<f32>().ok().filter(|v| v.is_finite()),
            None => Some(default),
        }
    };
    let exposure = parameter("-exposure", 0.0)?;
    // Zero exposure is the standard linear/clamped encoding, not a missing profile.
    if exposure < 0.0 { return None; }
    let gamma = parameter("-gamma", 1.0)?;
    let compensate = parameter("-compensate", 1.0)?;
    let brightness = parameter("-brightness", 1.0)?;
    if gamma <= 0.0 || compensate <= 0.0 || brightness <= 0.0 { return None; }
    Some(crate::scene::BakedSunEncoding {
        exposure, gamma, compensate, brightness,
        deviance, samples: samples.clamp(1, 64),
    })
}

#[cfg(test)]
mod baked_sun_tests {
    use super::baked_sun_compiler_settings;

    #[test]
    fn baked_sun_missing_compiler_metadata_uses_jk_defaults() {
        for command in [None, Some("q3map2 -light map.bsp")] {
            let settings = baked_sun_compiler_settings(command, 0.0, 1).unwrap();
            assert_eq!([settings.exposure, settings.gamma, settings.compensate, settings.brightness], [0.0, 1.0, 1.0, 1.0]);
        }
    }

    #[test]
    fn baked_sun_explicit_compiler_settings_override_defaults() {
        let settings = baked_sun_compiler_settings(Some("-exposure 260 -gamma 2.2 -compensate 2 -brightness 1.5"), 2.0, 12).unwrap();
        assert_eq!([settings.exposure, settings.gamma, settings.compensate, settings.brightness], [260.0, 2.2, 2.0, 1.5]);
        assert_eq!(settings.samples, 12);
        assert!(baked_sun_compiler_settings(Some("-gamma 0"), 0.0, 1).is_none());
        assert!(baked_sun_compiler_settings(Some("-exposure -1"), 0.0, 1).is_none());
    }
}
