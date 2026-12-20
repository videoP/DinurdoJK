//! r_glowLightEstimate runtime side: per-fixture gains for shader-promoted
//! lamps (see `scene::glow_estimate` for the modes; all are DinurdoJK
//! approximations, no upstream reference). Mode 3 fits the ORIGINAL lightmap
//! around each fixture in a one-shot background job per map, using the same
//! luxel rasterizer, occluder BVH and compiler-photon decode as the authored
//! sun reconstruction (`original_sun`).
use crate::renderer::{scene, DrawClass, Renderer, Vec3};
use scene::glow_estimate::{fit_slope, gain_from_slope, is_estimated_fixture, unit_response, FitSample, FIT_RADIUS};
use std::collections::HashMap;
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};

pub(in crate::renderer) const MODE_AREA_FLOOR: u8 = 1;
pub(in crate::renderer) const MODE_LIGHTGRID: u8 = 2;
pub(in crate::renderer) const MODE_LIGHTMAP_FIT: u8 = 3;

/// Luxels traced per fixture; denser neighbourhoods are strided.
const MAX_FIT_LUXELS: usize = 6000;
const HASH_CELL: f32 = 128.0;

#[derive(Default)]
pub(in crate::renderer) struct GlowFit {
    /// Fitted gains by `dynamic_lights` index (fixtures without a reliable
    /// fit are absent and keep their texture-statistics value).
    pub(in crate::renderer) gains: HashMap<usize, f32>,
    pending: Option<(mpsc::Receiver<HashMap<usize, f32>>, Arc<AtomicBool>)>,
    /// One job per map, whatever its outcome.
    started: bool,
    /// Bumped when gains arrive; part of the lamp bake key.
    pub(in crate::renderer) generation: u32,
}

impl Drop for GlowFit {
    fn drop(&mut self) {
        if let Some((_, cancelled)) = &self.pending { cancelled.store(true, Ordering::Relaxed); }
    }
}

impl Renderer {
    /// Estimate gain for one static light (1.0 for everything but promoted
    /// fixtures, and for fixtures the selected mode could not fit).
    pub(in crate::renderer) fn glow_estimate_gain(
        &self, world: &crate::renderer::WorldGpu, index: usize, light: &scene::DynamicLight,
    ) -> f32 {
        fixture_gain(self.glow_light_estimate, &world.glow_grid_gains, &world.glow_fit.gains, index, light)
    }

    /// Lamp bake identity: the mode, plus the fit generation in mode 3.
    pub(in crate::renderer) fn glow_estimate_key(&self) -> (u8, u32) {
        let generation = if self.glow_light_estimate == MODE_LIGHTMAP_FIT {
            self.world.as_ref().map_or(0, |world| world.glow_fit.generation)
        } else { 0 };
        (self.glow_light_estimate, generation)
    }

    /// Start the mode-3 job once per map when it is selected with any shader
    /// promotion enabled, and adopt its result. Called every frame from the
    /// static sun sync; a finished fit re-uploads lights, and the changed
    /// bake key re-bakes the lamp lightmap.
    pub(in crate::renderer) fn poll_glow_fit(&mut self) {
        self.sync_lamp_shadow_gains();
        let wanted = self.glow_light_estimate == MODE_LIGHTMAP_FIT
            && self.added_map_light_sources() & crate::materials::SHADER_LIGHT_ALL != 0;
        let Some(world) = self.world.as_mut() else { return; };
        if wanted && !world.glow_fit.started {
            world.glow_fit.started = true;
            let fixtures: Vec<_> = world.static_bake_sources.iter()
                .filter(|(_, light)| is_estimated_fixture(light)).copied().collect();
            if !fixtures.is_empty() {
                world.glow_fit.pending = world.sun_bake.spawn_glow_fit(fixtures);
                if world.glow_fit.pending.is_none() {
                    println!("[GLOW ESTIMATE] lightmap fit unavailable (no LDR lightmaps)");
                }
            }
        }
        let Some((rx, _)) = &world.glow_fit.pending else { return; };
        let gains = match rx.try_recv() {
            Ok(gains) => gains,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => { world.glow_fit.pending = None; return; }
        };
        world.glow_fit.pending = None;
        world.glow_fit.gains = gains;
        world.glow_fit.generation = world.glow_fit.generation.wrapping_add(1);
        if self.glow_light_estimate == MODE_LIGHTMAP_FIT {
            if let Some(world) = &mut self.world { world.local_shadows.selection_position = None; }
            self.upload_light_buffer();
            self.history_valid = false;
        }
    }
}

impl Renderer {
    /// Lamp shadows follow the drawn lamp strength: refresh the per-light
    /// shadow gains when sources, steps, estimate mode or the fit change
    /// (including the first frame of a new map).
    fn sync_lamp_shadow_gains(&mut self) {
        let (mask, strengths, mode) = (self.added_map_light_sources(), self.added_map_light_strengths, self.glow_light_estimate);
        let Some(world) = self.world.as_mut() else { return; };
        let key = (mask, strengths, mode, world.glow_fit.generation);
        if world.lamp_shadow_gains_key == Some(key) { return; }
        world.lamp_shadow_gains = world.dynamic_lights.iter().enumerate().map(|(index, light)| {
            let estimate = fixture_gain(mode, &world.glow_grid_gains, &world.glow_fit.gains, index, light);
            super::lightmap_local::source_gain(light, mask, strengths, estimate)
                .map_or(1.0, super::lightmap_local::shadow_gain)
        }).collect();
        world.lamp_shadow_gains_key = Some(key);
        world.local_shadows.selection_position = None;
    }
}

/// Field-level form of `Renderer::glow_estimate_gain` for callers holding
/// other parts of the world mutably.
pub(in crate::renderer) fn fixture_gain(
    mode: u8, grid: &HashMap<usize, f32>, fit: &HashMap<usize, f32>, index: usize, light: &scene::DynamicLight,
) -> f32 {
    if !is_estimated_fixture(light) { return 1.0; }
    match mode {
        MODE_AREA_FLOOR => scene::glow_estimate::area_floor_gain(light),
        MODE_LIGHTGRID => grid.get(&index).copied().unwrap_or(1.0),
        MODE_LIGHTMAP_FIT => fit.get(&index).copied().unwrap_or(1.0),
        _ => 1.0,
    }
}

/// Mode 3 worker body. Observed luminance is the original texel in lightmap
/// units (the bake's `intensity` domain): compiler photons / 255 for byte
/// pages; float pages (external HDR, already radiance / pi as rend2 loads
/// them, or LDR promoted as byte / 255) are used as stored, with no q3map2
/// output-transform inverse. Only luxels with an unoccluded line to the lamp
/// point take part.
pub(in crate::renderer) fn lightmap_fit_gains(
    vertices: &[scene::GpuVertex],
    batches: &[scene::DrawBatch],
    lightmaps: &[crate::materials::TextureData],
    encoding: scene::BakedSunEncoding,
    fixtures: &[(usize, scene::DynamicLight)],
    cancelled: &AtomicBool,
) -> HashMap<usize, f32> {
    use rayon::prelude::*;
    let started = std::time::Instant::now();
    let mut seen = std::collections::BTreeSet::new();
    let mut casters = Vec::new();
    for batch in batches {
        if batch.pipeline.class != DrawClass::Opaque || !seen.insert((batch.vertices.start, batch.vertices.end)) { continue; }
        for t in vertices[batch.vertices.start as usize..batch.vertices.end as usize].chunks_exact(3) {
            casters.push(crate::renderer::StaticAoRenderTriangle { positions: [t[0].position, t[1].position, t[2].position] });
        }
    }
    let Ok(solid) = crate::renderer::StaticAoBvh::build(Arc::new(casters)) else { return HashMap::new(); };
    let triangles = crate::renderer::collect_static_ao_lightmap_triangles(vertices, batches);
    let sizes: Vec<_> = lightmaps.iter().map(|lm| [lm.width, lm.height]).collect();
    let texels = crate::renderer::static_ao::bvh::rasterize_lightmap_texels(&triangles, &sizes, 1);
    let cell = |p: Vec3| (p / HASH_CELL).floor().as_ivec3().to_array();
    let mut hash: HashMap<[i32; 3], Vec<(u32, u32)>> = HashMap::new();
    for (page, page_texels) in texels.iter().enumerate() {
        if lightmaps.get(page).is_none() { continue; }
        for (index, sample) in page_texels.iter().enumerate() {
            if let Some(sample) = sample {
                hash.entry(cell(Vec3::from_array(sample.position))).or_default().push((page as u32, index as u32));
            }
        }
    }
    let luma = Vec3::new(0.2126, 0.7152, 0.0722);
    let reach = (FIT_RADIUS / HASH_CELL).ceil() as i32;
    let gains: HashMap<usize, f32> = fixtures.par_iter().filter_map(|(index, light)| {
        if cancelled.load(Ordering::Relaxed) { return None; }
        let lamp = Vec3::from_array(light.position);
        let center = cell(lamp);
        let mut candidates = Vec::new();
        for dz in -reach..=reach { for dy in -reach..=reach { for dx in -reach..=reach {
            let Some(list) = hash.get(&[center[0] + dx, center[1] + dy, center[2] + dz]) else { continue; };
            for &(page, texel) in list {
                let Some(sample) = &texels[page as usize][texel as usize] else { continue; };
                let position = Vec3::from_array(sample.position);
                if position.distance(lamp) > FIT_RADIUS { continue; }
                let normal = Vec3::from_array(sample.normal);
                let response = unit_response(light, position, Some(normal));
                if response > 0.0 { candidates.push((page, texel, position, normal, response)); }
            }
        }}}
        let stride = candidates.len().div_ceil(MAX_FIT_LUXELS).max(1);
        let samples: Vec<_> = candidates.iter().step_by(stride).filter_map(|&(page, texel, position, normal, response)| {
            let origin = position + normal;
            let to = lamp - origin;
            let distance = to.length();
            if distance <= 1.0 || solid.trace(origin, to / distance, distance - 1.0).is_some() { return None; }
            let image = &lightmaps[page as usize];
            let range = texel as usize * 4..texel as usize * 4 + 3;
            let observed = if let Some(float) = &image.rgba16f {
                let p = float.get(range)?;
                Vec3::new(crate::materials::f16_bits_to_f32(p[0]), crate::materials::f16_bits_to_f32(p[1]),
                    crate::materials::f16_bits_to_f32(p[2])).max(Vec3::ZERO).dot(luma)
            } else {
                let p = image.rgba.get(range)?;
                encoding.compiled_photons([p[0], p[1], p[2]]).dot(luma) / 255.0
            };
            Some(FitSample { response, observed })
        }).collect();
        let gain = fit_slope(&samples).and_then(|slope| gain_from_slope(light, slope))?;
        Some((*index, gain))
    }).collect();
    println!("[GLOW ESTIMATE] lightmap fit: {} of {} promoted fixtures, {:.1} ms",
        gains.len(), fixtures.len(), started.elapsed().as_secs_f64() * 1000.0);
    gains
}
