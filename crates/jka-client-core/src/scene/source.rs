//! Source.
use crate::map_jobs::{JobHandle, MapJobPool};
use crate::scene::{BTreeMap, DirectionalSun, Shader, ShaderSun};
use crate::thread_activity::Task;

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
    let strength = |s: &Shader| s.surface_light * 0.75 + s.sky_light.map_or(0.0, |(v, n)| {
        // CreateSkyLights: 4*(n-1)^2 equal-photon ring lights plus the zenith.
        // Match their total cosine-weighted flux on a horizontal receiver;
        // use the continuous hemisphere for the runtime's bounded ray budget.
        if n < 2 { return 0.0; }
        let n = f64::from(n);
        let m = n - 1.0;
        let step = std::f64::consts::FRAC_PI_2 / n;
        let sum_sin = (m * step * 0.5).sin().powi(2) / (step * 0.5).sin();
        v * ((4.0 * m * sum_sin + 1.0) / (4.0 * m * m + 1.0)) as f32
    });
    let (name, shader) = shader_names
        .filter_map(|name| library.get(name).map(|shader| (name, shader)))
        .filter(|(_, shader)| shader.sky && (shader.surface_light > 0.0 || shader.sky_light.is_some()))
        .max_by(|a, b| strength(a.1).total_cmp(&strength(b.1)))?;
    // Integrate the authored directional sky distribution with the existing
    // cosine-weighted sky-openness rays. Iterations remain metadata: the
    // runtime receiver sampling budget, not the compiler's light count, wins.
    let color = q3map2_light_color(name, shader, assets).unwrap_or_else(|| {
        warnings.push(format!("sky light image for {name} missing; using neutral compiler light"));
        [1.0; 3]
    });
    Some(color.map(|c| c * strength(shader) / 255.0))
}

fn q3map2_light_color(name: &str, shader: &Shader,
    assets: &mut jka_assets::pk3::AssetSearchPath) -> Option<[f32; 3]> {
    let normalize = |rgb: [f32; 3]| {
        let max = rgb.into_iter().fold(0.0f32, f32::max);
        if max > 0.0 { rgb.map(|c| c / max) } else { [0.0; 3] }
    };
    // q3map2 LoadShaderImages: a zero-length q3map_lightRGB falls back to the image average.
    if let Some(rgb) = shader.light_rgb.filter(|rgb| rgb.iter().any(|&c| c > 0.0)) { return Some(normalize(rgb)); }
    let image_color = |image: &str, assets: &mut jka_assets::pk3::AssetSearchPath| {
        if image.eq_ignore_ascii_case("$whiteimage") { return Some([1.0; 3]); }
        crate::materials::texture_lookup_candidates(image).iter().find_map(|candidate| {
            let asset = assets.read(candidate, 64 * 1024 * 1024).ok()??;
            let data = crate::materials::decode_texture_data(candidate, &asset.bytes, false, false).ok()?;
            let texels = data.width as usize * data.height as usize;
            let mut sum = [0.0f64; 3];
            for pixel in data.rgba.get(..texels * 4)?.chunks_exact(4) {
                for (total, &byte) in sum.iter_mut().zip(pixel) { *total += f64::from(byte); }
            }
            Some(normalize(sum.map(|c| (c / texels.max(1) as f64) as f32)))
        })
    };
    // q3map2: lightImagePath is q3map_lightImage, else skyParms "<base>_up";
    // only when that fails does it fall back to the shader image.
    shader.light_image.as_deref().and_then(|image| image_color(image, assets))
        .or_else(|| shader.sky_box.as_ref().and_then(|base| image_color(&format!("{base}_up"), assets)))
        .or_else(|| image_color(name, assets))
        // Not q3map2: retail paks omit some compiler-only light images
        // (textures/taspir/lava00). Same visible-image fallback as `SurfaceLight`.
        .or_else(|| shader.stages.iter().filter(|_| !shader.sky)
            .map(|stage| stage.image.as_str())
            .find(|image| !image.is_empty() && !image.starts_with('$'))
            .and_then(|image| image_color(image, assets)))
}

/// q3map2 area-light radiance in engine light units.
fn q3map2_area_radiance(name: &str, shader: &Shader,
    assets: &mut jka_assets::pk3::AssetSearchPath) -> Option<[f32; 3]> {
    let color = q3map2_light_color(name, shader, assets)?;
    Some(color.map(|c| c * (0.75 * shader.surface_light / 255.0)))
}

/// The non-sky `q3map_surfacelight` shaders of a BSP shader table, copied out so
/// their images can be averaged on a worker: nothing before upload reads the result.
pub(in crate::scene) struct SurfaceEmitters {
    table_len: usize,
    shaders: Vec<(usize, String, Shader)>,
}

impl SurfaceEmitters {
    pub(in crate::scene) fn collect(bsp_shader_names: &[String], library: &BTreeMap<String, Shader>) -> Self {
        Self {
            table_len: bsp_shader_names.len(),
            shaders: bsp_shader_names.iter().enumerate().filter_map(|(index, name)| {
                let shader = library.get(name).filter(|s| !s.sky && s.surface_light > 0.0)?;
                Some((index, name.clone(), shader.clone()))
            }).collect(),
        }
    }

    /// Average the images on a map worker, or right here without a pool.
    pub(in crate::scene) fn start(
        self,
        assets: &mut jka_assets::pk3::AssetSearchPath,
        jobs: Option<&MapJobPool>,
    ) -> Result<SurfaceEmissionJob, String> {
        Ok(match jobs {
            Some(jobs) if !self.shaders.is_empty() => {
                let mut assets = assets.fork();
                SurfaceEmissionJob::Worker(jobs.submit(Task::MapPrepare, move || self.radiance(&mut assets))?)
            }
            _ => SurfaceEmissionJob::Ready(self.radiance(assets)),
        })
    }

    fn radiance(&self, assets: &mut jka_assets::pk3::AssetSearchPath) -> SurfaceEmission {
        let (mut out, mut warnings) = (Vec::new(), Vec::new());
        for (index, name, shader) in &self.shaders {
            let Some(radiance) = q3map2_area_radiance(name, shader, assets) else {
                warnings.push(format!("surfacelight image for {name} not found; RC emission omitted"));
                continue;
            };
            if out.is_empty() { out.resize(self.table_len, None); }
            out[*index] = Some(radiance);
        }
        (out, warnings)
    }
}

/// Emitted radiance indexed by BSP shader-table index (the draw batches'
/// `bsp_shader_index`), and warnings. Empty when the map has none. RC treats
/// these surfaces as Lambertian emitters.
type SurfaceEmission = (Vec<Option<[f32; 3]>>, Vec<String>);

pub(in crate::scene) enum SurfaceEmissionJob {
    Ready(SurfaceEmission),
    Worker(JobHandle<SurfaceEmission>),
}

impl SurfaceEmissionJob {
    pub(in crate::scene) fn finish(self) -> Result<SurfaceEmission, String> {
        match self {
            Self::Ready(emission) => Ok(emission),
            Self::Worker(job) => job.join(),
        }
    }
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
