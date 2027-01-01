//! Share of the authored light that comes from the sky, per original lightmap
//! luxel, for the snow and sand Weather light (`r_snowWeatherLight`). The surface
//! shader scales the weather light by it (`surface_weather_light_share`), so rooms keep the
//! map's light. Uses the white-sky transport of the authored-room protection,
//! but needs no relighting and never changes with the sun. Ponlai's map grade
//! (`r_ponlaiMapGrade`) fades by the same share, so rooms keep their colours, and with
//! relighting off goes into the same copy of the lightmap (ponlai_map_grade.rs has the rest).
//!
//! The weather light itself (`weather_light.slang`) goes on the map's light once, in one of
//! three places. Relighting's compositors apply it before they add their own sun
//! and lamps. With relighting off, a copy of the lightmap takes it
//! (`sync_weather_lightmaps`); only the world's surface bind groups use the copy:
//! grass, GI and the clouds keep reading the map's own light. The surface shader
//! does what neither holds (`weather_light_baked_in`): live world shadows, moving
//! brushes, vertex light without relighting.
use super::{
    alpha_transmission, collect_sun_trace_casters, direct_bake_cache, sky_transport, BakeProgress, Geometry, Key,
    SunTraceCasters,
};
use super::super::sky_openness_cache;
use crate::renderer::environment::ponlai_map_grade;
use crate::renderer::{Arc, GpuImage, Renderer, StaticAoBvh, SunVisibilityMode, Vec3};
use jka_assets::bsp::OpenSpace;
use rayon::prelude::*;
use std::hash::Hasher;
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Instant;

#[path = "model_light_probes.rs"]
pub(in crate::renderer) mod model_light_probes;

const DISK: (&str, &str) = ("relighting", "skyshare");
const DISK_VERSION: &[u8] = b"overcast-sky-share-v4 smooth auto-normals";

/// What the worker hands back: RGBA8 pages, the vertices' shares and the pipeline that applies the pages.
struct Traced {
    pages: Vec<Vec<u8>>,
    vertices: Vec<(u32, u8)>,
    vertex_colors: Vec<[f32; 4]>,
    probes: Vec<u8>,
    pipeline: wgpu::ComputePipeline,
    grade_pipelines: ponlai_map_grade::Pipelines,
}

struct Pending {
    sizes: Vec<[u32; 2]>,
    rx: mpsc::Receiver<Result<Traced, String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}

#[derive(Default)]
pub(in crate::renderer) struct WeatherLightSky {
    /// Share (R) and receiver normal (GBA) per lightmap page; empty until traced, and if that failed
    /// (the shader then uses the weather field).
    pub(in crate::renderer) pages: Vec<GpuImage>,
    /// Share (0..255) of each static GPU vertex lit without a lightmap, by vertex index.
    pub(in crate::renderer) vertices: Vec<(u32, u8)>,
    /// Their own colors.
    pub(in crate::renderer) vertex_colors: Vec<[f32; 4]>,
    pub(in crate::renderer) map_grade: ponlai_map_grade::MapGrade,
    pub(in crate::renderer) model_light: model_light_probes::ModelLight,
    /// The trace found no sky surfaces: the map is all indoors.
    pub(in crate::renderer) skyless: bool,
    pipeline: Option<wgpu::ComputePipeline>,
    baked: Option<Baked>,
    /// Lightmap sizes the finished (or failed) trace was for.
    done: Option<Vec<[u32; 2]>>,
    pending: Option<Pending>,
}

/// The lightmap with the weather light applied.
struct Baked {
    /// The lightmaps it was made from.
    source: Vec<GpuImage>,
    /// One page per lightmap; those without a share page are the source's own.
    pages: Vec<GpuImage>,
    inputs: BakeInputs,
    grade: blue_water_gpu::water_grade::WaterGrade,
    at: Instant,
    /// Counts the rewrites, for the grass that reads the pages.
    revision: u64,
}

/// What the copy of the lightmap takes; one of the two at least.
#[derive(Clone, Copy, PartialEq)]
struct BakeInputs {
    weather: WeatherLightInputs,
    grade: Option<blue_water_gpu::water_grade::Values>,
}

/// `WeatherLight` of weather_light.slang; all zero is off.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(in crate::renderer) struct WeatherLightInputs {
    hue: [f32; 4],
    sun: [f32; 4],
}

impl WeatherLightInputs {
    /// For light that has already lost `removed` (0..1) of the map's sun.
    pub(in crate::renderer) fn after_sun_removal(mut self, removed: f32) -> Self {
        self.sun[3] *= 1.0 - removed.clamp(0.0, 1.0);
        self
    }

    pub(in crate::renderer) fn active(&self) -> bool { self.hue[..3] != [0.0; 3] }
}

impl WeatherLightSky {
    /// The lightmaps world surfaces show: the weather light copy while there is one.
    pub(in crate::renderer) fn lightmaps<'a>(&'a self, original: &'a [GpuImage]) -> &'a [GpuImage] {
        self.baked.as_ref().map_or(original, |baked| &baked.pages)
    }

    /// The surface shader must leave the lightmap alone (`surface_weather_light_in_lightmap`).
    pub(in crate::renderer) fn in_lightmap(&self) -> bool {
        self.baked.as_ref().is_some_and(|baked| baked.inputs.weather.active())
    }

    /// Counts the rewrites of the copy, 0 without one.
    pub(in crate::renderer) fn lightmap_revision(&self) -> u64 {
        self.baked.as_ref().map_or(0, |baked| baked.revision)
    }

    /// Set while the copy holds the map grade, which the grass on it has to show too.
    pub(in crate::renderer) fn graded_revision(&self) -> Option<u64> {
        // Apart from the relit pages' own count.
        self.baked.as_ref().filter(|baked| baked.inputs.grade.is_some()).map(|baked| baked.revision | 1 << 63)
    }
}

/// `sky_transport_daylight_share` (vanilla_sky_lighting.wgsl).
fn daylight_share(response: [f32; 2]) -> f32 {
    let t = ((response[0] + response[1] - 0.01) / 0.07).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fixed choices, so one trace per map serves every relighting setting. Normals are
/// auto-smoothed (mode 2): `daylight_share` is steep, so authored flat facets show as
/// hard color seams where a floor changes slope.
fn trace_key(sizes: &[[u32; 2]]) -> Key {
    Key {
        run: 0, cached_texel: 0, local_texel: 0, sun_authored: false, direction: [0.0, -1.0, 0.0],
        cloud_coverage_steps: 0, angular_diameter_cdeg: 0,
        visibility: SunVisibilityMode::Filtered, models: true, tinted: false,
        sizes: sizes.to_vec(), bake_sun: false, aa: 0, normals: 2, terminator: false, debug_layers: 0,
        sky: 2, sky_method: 0, sky_sizes: sizes.to_vec(), sky_transport: true,
        local_sources: 0, local_strengths: [0; 4], local_estimate: (0, 0), local_method: 0, lamp_shape_hash: 0,
        local_sizes: Vec::new(), local_total_sizes: Vec::new(), locals: Vec::new(), local_trace: Vec::new(), local_shapes: Vec::new(),
    }
}

const NO_SKY: &str = "the map has no sky surfaces";

/// Shares per lightmap luxel, per static vertex lit without one, and per light grid probe.
struct Shares {
    pages: Vec<Vec<u8>>,
    vertices: Vec<(u32, u8)>,
    vertex_colors: Vec<[f32; 4]>,
    probes: Vec<u8>,
}

/// Probes in solid take their neighbours' share, for the filtered light volume.
fn fill_probes(shares: &mut [u8], valid: &[bool], bounds: [u32; 3]) {
    let [bx, by, bz] = bounds.map(|v| v as usize);
    if bx * by * bz != shares.len() { return; }
    let source = shares.to_vec();
    for index in (0..shares.len()).filter(|&index| !valid[index]) {
        let at = [index % bx, index / bx % by, index / (bx * by)];
        let (mut sum, mut count) = (0u32, 0u32);
        for (axis, (step, bound)) in [(1, bx), (bx, by), (bx * by, bz)].into_iter().enumerate() {
            let below = (at[axis] > 0).then(|| index - step);
            let above = (at[axis] + 1 < bound).then(|| index + step);
            for near in [below, above].into_iter().flatten().filter(|&near| valid[near]) {
                sum += u32::from(source[near]);
                count += 1;
            }
        }
        shares[index] = sum.checked_div(count).unwrap_or(0) as u8;
    }
}

fn trace(geometry: &Geometry, sizes: &[[u32; 2]], probes: &Probes, cancel: &AtomicBool) -> Result<Shares, String> {
    let key = trace_key(sizes);
    let casters = collect_sun_trace_casters(geometry, &key)?;
    if casters.sky.is_empty() { return Err(NO_SKY.into()); }
    let receivers = super::vertex_sky_receivers(geometry, &key, false, &|_| false);
    // The vertices and the probes are one more layer each in the file.
    let layers: Vec<[u32; 2]> = sizes.iter().copied()
        .chain([[receivers.len() as u32, 1], [probes.positions.len() as u32, 1]]).collect();
    let split = |mut pages: Vec<Vec<u8>>| {
        let probes = pages.pop().unwrap_or_default();
        let shares = pages.pop().unwrap_or_default();
        Shares {
            pages, probes,
            vertices: receivers.iter().map(|receiver| receiver.0).zip(shares).collect(),
            vertex_colors: receivers.iter().map(|(_, (source, ..))| geometry.vertices[*source].color).collect(),
        }
    };
    let disk = direct_bake_cache::geometry_key(geometry, &key, &casters).zip(geometry.disk_cache.as_ref())
        .map(|(inputs, cache)| {
            let mut hash = crate::scene::FoldHasher::default();
            hash.write(DISK_VERSION);
            hash.write(sky_transport::DISK_VERSION.as_bytes());
            hash.write(&inputs.to_le_bytes());
            hash.write(format!("{layers:?}").as_bytes());
            for (gpu_index, (source, normal, _)) in &receivers {
                hash.write_u32(*gpu_index);
                hash.write_usize(*source);
                hash.write(bytemuck::cast_slice(&normal.to_array()));
            }
            for position in probes.positions.iter().map(|position| position.unwrap_or([f32::MAX; 3])) {
                hash.write(bytemuck::cast_slice(&position));
            }
            let disk_key = hash.finish();
            (sky_openness_cache::path(cache, DISK, disk_key), disk_key, cache.map_name.as_str())
        });
    if let Some((path, disk_key, map)) = &disk {
        if let Some(pages) = sky_openness_cache::read(path, *disk_key, &layers, 1) {
            sky_openness_cache::prune(path, map, DISK);
            return Ok(split(pages.into_iter().map(|page| page.into_iter().map(|v| v as u8).collect()).collect()));
        }
    }
    let SunTraceCasters { triangles, filters, bounce_normals, facing, patch_groups, sky, .. } = casters;
    let solid = (!triangles.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(triangles)).map(|bvh| bvh.with_facing(&facing).with_relight_patches(patch_groups)))
        .transpose()?;
    let sky = StaticAoBvh::build(Arc::new(sky))?;
    let transport = sky_transport::bake(
        &key, true, None, geometry.sun_receivers(key.normals), solid.as_ref(), Some(&sky), &bounce_normals,
        &|index, bary| alpha_transmission(geometry, &filters, index, bary),
        cancel, &BakeProgress::default(), &[], None,
    ).ok_or("cancelled or over the transport budget")?;
    let share = |response| (daylight_share(response) * 255.0).round() as u8;
    let vertices: Vec<u8> = receivers.par_iter().map(|&(gpu_index, (source, normal, _))| share(sky_transport::sample(
        Vec3::from_array(geometry.vertices[source].position), normal,
        super::patch_group_at(&geometry.patch_groups, source as u32), gpu_index, false, solid.as_ref(), Some(&sky),
        &bounce_normals, &|index, bary| alpha_transmission(geometry, &filters, index, bary), cancel,
    ))).collect();
    // A model stands in the open air: what reaches it from above.
    let mut in_air: Vec<u8> = probes.positions.par_iter().enumerate().map(|(index, position)| position.map_or(0, |position|
        share(sky_transport::sample(
            Vec3::from_array(crate::scene::render_position(position)), Vec3::Y, 0, index as u32, false, solid.as_ref(), Some(&sky),
            &bounce_normals, &|index, bary| alpha_transmission(geometry, &filters, index, bary), cancel,
        )))).collect();
    if cancel.load(Ordering::Relaxed) { return Err("cancelled".into()); }
    let valid: Vec<bool> = probes.positions.iter().map(Option::is_some).collect();
    fill_probes(&mut in_air, &valid, probes.bounds);
    let pages: Vec<Vec<u8>> = transport.pages.iter()
        .map(|page| page.iter().map(|&response| share(response)).collect())
        .chain([vertices, in_air])
        .collect();
    if let Some((path, disk_key, map)) = &disk {
        let floats: Vec<Vec<f32>> = pages.iter().map(|page| page.iter().map(|&v| f32::from(v)).collect()).collect();
        let floats: Vec<&[f32]> = floats.iter().map(Vec::as_slice).collect();
        match sky_openness_cache::write(path, *disk_key, &layers, 1, &floats) {
            Ok(_) => { sky_openness_cache::prune(path, map, DISK); }
            Err(error) => eprintln!("[WEATHER LIGHT] disk cache write failed: {error}"),
        }
    }
    Ok(split(pages))
}

/// Adds each luxel's normal, for the sun part of the weather light, to its sky share.
fn with_normals(geometry: &Geometry, sizes: &[[u32; 2]], shares: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let receivers = super::charted_receivers(geometry.sun_receivers(trace_key(sizes).normals));
    let (samples, _) = crate::renderer::static_ao::bvh::rasterize_lightmap_band(
        &receivers, sizes, super::LIGHTMAP_GUTTER_REACH,
    );
    let unorm = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
    shares.iter().zip(&samples).map(|(page, samples)| {
        page.iter().zip(samples).flat_map(|(&share, sample)| {
            let [x, y, z] = sample.as_ref().map_or([0.0; 3], |sample| sample.normal);
            [share, unorm(x), unorm(y), unorm(z)]
        }).collect()
    }).collect()
}

/// The light grid's probes.
struct Probes {
    positions: Vec<Option<[f32; 3]>>,
    bounds: [u32; 3],
    size: [f32; 3],
}

/// Not `sky_transport::hash`: that file is part of every sky cache's version.
fn scatter(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

impl Probes {
    /// Where q3map2 lit them (TraceGrid): a probe in solid, such as the row just under a floor, moves
    /// by growing random offsets of up to half a cell until it is out. One that finds no way out is unusable.
    fn leave_solid(&mut self, open: &OpenSpace) {
        const STEPS: u32 = 200;
        let size = self.size;
        self.positions.par_iter_mut().enumerate().for_each(|(index, probe)| {
            let Some(base) = *probe else { return; };
            if open.contains(base, OpenSpace::AT_PROBE) { return; }
            *probe = (1..=STEPS).map(|step| std::array::from_fn(|axis| {
                let random = scatter((index as u32).wrapping_mul(0x9e37_79b9) ^ (step * 3 + axis as u32));
                base[axis] + step as f32 / STEPS as f32 * ((random & 65535) as f32 / 65535.0 - 0.5) * size[axis]
            })).find(|&at| open.contains(at, OpenSpace::MOVED));
        });
    }
}

fn bake_pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    use blue_water_gpu::shader_host::entry::{loaded, output, sampled, sampler, uniform};
    use crate::renderer::slang_source::{slang_file, SlangSource};
    let view = wgpu::TextureViewDimension::D2;
    SlangSource::new(slang_file!("lighting/weather_lightmap")).compute_pipeline(device, "Weather light lightmap", "main", &[
        loaded(0, view), loaded(1, view), output(2, wgpu::TextureFormat::Rgba16Float, view), uniform(3),
        uniform(4), sampled(5, wgpu::TextureViewDimension::D3), sampler(6),
    ])
}

impl Renderer {
    /// Starts the sky share trace the first time a map needs it and installs
    /// the result. Polls only; never blocks on the worker.
    pub(in crate::renderer) fn sync_weather_light_sky(&mut self) {
        let wanted = (self.weather_snow_ground_wanted() && self.ninja_snow_volume.weather_light_selected())
            || self.rain_weather_light_wanted();
        // Ponlai's map grade fades by the same share.
        if wanted || self.ponlai_map_grade_values().is_some() { self.step_weather_light_sky(); }
        self.restore_graded_vertices();
        self.ninja_snow_volume.weather_light_waiting = wanted
            && self.world.as_ref().is_some_and(|world| world.static_sun.weather_light.pending.is_some());
        self.sync_weather_lightmaps();
        self.sync_rain_weather_light();
    }

    /// Which light holds the weather light already: the lightmap pages, the relit vertex colors.
    pub(in crate::renderer) fn weather_light_baked_in(&self) -> (bool, bool) {
        let Some(world) = self.world.as_ref() else { return (false, false); };
        let relit = world.baked_sun_cache.as_ref().map_or((false, false), |cache| cache.weather_light_baked_in());
        (relit.0 || world.static_sun.weather_light.in_lightmap(), relit.1)
    }

    /// The weather light for light baked per receiver, or None while it is off, its sky share is not
    /// traced, or live world shadows decide per pixel where the map's own sun is dimmed. A map grade
    /// overrides that last one: the weather tint replaces the light's colour, so the grade has to go on
    /// after it, in the same bake.
    pub(in crate::renderer) fn weather_light_inputs(&self) -> Option<WeatherLightInputs> {
        let world = self.world.as_ref()?;
        if world.static_sun.weather_light.pages.is_empty()
            || (self.cascaded_shadows_enabled && !self.sun_override && self.authored_map_grade().is_none()) { return None; }
        let weather_light = self.entity_weather_light()?;
        // Relighting moves its own sun; the light underneath still has the map's.
        let sun = if self.sun_override { world.sun } else { Some(self.snow_sun()) };
        let sun = sun.filter(|sun| sun.intensity > 0.0)
            .map(|sun| Vec3::from_array(sun.direction).normalize_or_zero())
            .filter(|travel| travel.y < 0.0);
        Some(WeatherLightInputs {
            hue: [weather_light.hue[0], weather_light.hue[1], weather_light.hue[2], weather_light.contribution.clamp(0.0, 1.0)],
            sun: sun.map_or([0.0; 4], |travel| [travel.x, travel.y, travel.z, self.weather_sun_cut()]),
        })
    }

    /// What to bake into the copy of the lightmap, or None while relighting's compositor writes the lightmaps.
    fn weather_light_bake_inputs(&self) -> Option<BakeInputs> {
        let world = self.world.as_ref()?;
        let grade = self.authored_map_grade();
        // The baked lighting shader can take the weather light itself but not the grade, and it
        // is selected without the compositor writing anything (sun cache with cascaded shadows).
        if self.sun_override || (grade.is_none() && self.baked_lighting_shader_needed())
            || world.baked_sun_cache.as_ref().is_some_and(|cache| cache.active)
            || world.lightmaps.iter().any(|page| page._texture.mip_level_count() > 1) { return None; }
        let weather = self.weather_light_inputs();
        if weather.is_none() && grade.is_none() { return None; }
        Some(BakeInputs { weather: weather.unwrap_or_default(), grade })
    }

    /// Keeps the weather light copy of the lightmap current. New colours rewrite it in place; only its
    /// appearing or going away rebinds the world.
    fn sync_weather_lightmaps(&mut self) {
        let inputs = self.weather_light_bake_inputs();
        let Some(world) = self.world.as_mut() else { return; };
        let weather_light = &mut world.static_sun.weather_light;
        // Another bake replaced the lightmaps: start over from the new ones.
        let stale = weather_light.baked.as_ref().is_some_and(|baked| baked.source.len() != world.lightmaps.len()
            || baked.source.iter().zip(&world.lightmaps).any(|(a, b)| !Arc::ptr_eq(&a.0, &b.0)));
        let had = weather_light.baked.is_some();
        let had_weather = weather_light.in_lightmap();
        if stale { weather_light.baked = None; }
        match (inputs, &weather_light.pipeline) {
            (Some(inputs), Some(pipeline)) => {
                if weather_light.baked.as_ref().is_some_and(|baked| baked.inputs == inputs || (baked.inputs.weather == inputs.weather
                    && ponlai_map_grade::drifted(baked.inputs.grade.as_ref(), inputs.grade.as_ref(), Some(baked.at)))) { return; }
                let created = weather_light.baked.is_none();
                let baked = weather_light.baked.get_or_insert_with(|| Baked {
                    source: world.lightmaps.clone(),
                    pages: world.lightmaps.iter().enumerate().map(|(index, source)| {
                        if index >= weather_light.pages.len() { return source.clone(); }
                        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("weather lightmap"),
                            size: source._texture.size(),
                            mip_level_count: 1, sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: wgpu::TextureFormat::Rgba16Float,
                            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                            view_formats: &[],
                        });
                        let view = texture.create_view(&Default::default());
                        GpuImage::new(texture, view)
                    }).collect(),
                    inputs, at: Instant::now(), revision: 0,
                    grade: blue_water_gpu::water_grade::WaterGrade::new(&self.device),
                });
                baked.inputs = inputs;
                baked.at = Instant::now();
                baked.revision += 1;
                baked.grade.lut = self.ponlai_grade_lut_view.clone();
                baked.grade.write(&self.queue, &inputs.grade.unwrap_or([[0.0; 4]; 15]));
                use wgpu::util::DeviceExt;
                let params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Weather light lightmap"), contents: bytemuck::bytes_of(&inputs.weather), usage: wgpu::BufferUsages::UNIFORM,
                });
                let layout = pipeline.get_bind_group_layout(0);
                let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("Weather light lightmap") });
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("Weather light lightmap"), timestamp_writes: None,
                    });
                    pass.set_pipeline(pipeline);
                    for ((source, share), page) in baked.source.iter().zip(&weather_light.pages).zip(&baked.pages) {
                        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("Weather light lightmap"), layout: &layout, entries: &[
                                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&source.view) },
                                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&share.view) },
                                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&page.view) },
                                wgpu::BindGroupEntry { binding: 3, resource: params.as_entire_binding() },
                                wgpu::BindGroupEntry { binding: 4, resource: baked.grade.uniform.as_entire_binding() },
                                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&baked.grade.lut) },
                                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.ponlai_grade_sampler) },
                            ],
                        });
                        pass.set_bind_group(0, &group, &[]);
                        pass.dispatch_workgroups(page._texture.width().div_ceil(8), page._texture.height().div_ceil(8), 1);
                    }
                }
                self.queue.submit([encoder.finish()]);
                if !created && weather_light.in_lightmap() == had_weather { return; }
            }
            _ => {
                if !had { return; }
                weather_light.baked = None;
            }
        }
        // The bind groups and the shader's "already applied" bit change together.
        if let Some(mut world) = self.world.take() {
            self.rebuild_world_surface_bind_groups(&mut world);
            self.world = Some(world);
        }
        self.update_weather_surface_uniform();
        self.history_valid = false;
    }

    fn step_weather_light_sky(&mut self) {
        let Some(world) = self.world.as_mut().filter(|world| !world.source_map) else { return; };
        let images = world.baked_sun_cache.as_ref().map_or(&world.lightmaps, |cache| &cache.original);
        let count = world.baked_sun_lightmap_count.min(images.len());
        if count == 0 { return; }
        let same = |sizes: &[[u32; 2]]| sizes.len() == count && sizes.iter().zip(&images[..count])
            .all(|(size, image)| *size == [image._texture.width(), image._texture.height()]);
        let state = &mut world.static_sun;
        let Some(geometry) = state.geometry.as_ref() else { return; };
        let weather_light = &mut state.weather_light;
        if weather_light.done.as_deref().is_some_and(same) { return; }
        if weather_light.pending.as_ref().is_some_and(|pending| !same(&pending.sizes)) { weather_light.pending = None; }
        let Some(pending) = weather_light.pending.as_ref() else {
            let sizes: Vec<[u32; 2]> = images[..count].iter()
                .map(|image| [image._texture.width(), image._texture.height()]).collect();
            let (tx, rx) = mpsc::channel();
            let cancel = Arc::new(AtomicBool::new(false));
            let (geometry, worker_sizes, worker_cancel) = (geometry.clone(), sizes.clone(), Arc::clone(&cancel));
            let workers = super::bake_worker_count(0, 1);
            let device = self.device.clone();
            let mut probes = world.entity_light_grid.as_ref().map_or(Probes { positions: Vec::new(), bounds: [0; 3], size: [0.0; 3] },
                |grid| Probes { positions: grid.probe_positions(), bounds: grid.layout().2, size: grid.layout().1 });
            let open = world.entity_light_grid.as_ref().and_then(|grid| grid.open_space.clone());
            let spawned = std::thread::Builder::new().name("weather-light-sky".into()).spawn(move || {
                let started = Instant::now();
                let result = rayon::ThreadPoolBuilder::new().num_threads(workers)
                    .start_handler(|_| crate::renderer::lighting::sun_bake::lower_priority()).build()
                    .map_err(|error| error.to_string())
                    .and_then(|pool| pool.install(|| {
                        if let Some(open) = &open { probes.leave_solid(open); }
                        trace(&geometry, &worker_sizes, &probes, &worker_cancel)
                            .map(|shares| Shares { pages: with_normals(&geometry, &worker_sizes, shares.pages), ..shares })
                    }))
                    .map(|Shares { pages, vertices, vertex_colors, probes }| Traced {
                        pages, vertices, vertex_colors, probes, pipeline: bake_pipeline(&device),
                        grade_pipelines: ponlai_map_grade::Pipelines::new(&device),
                    });
                if result.is_ok() {
                    println!("[WEATHER LIGHT] sky share ready in {:.2}s ({workers} workers)", started.elapsed().as_secs_f64());
                }
                let _ = tx.send(result);
            });
            match spawned {
                Ok(_) => weather_light.pending = Some(Pending { sizes, rx, cancel }),
                Err(error) => {
                    eprintln!("[WEATHER LIGHT] could not start worker: {error}");
                    weather_light.done = Some(sizes);
                }
            }
            return;
        };
        let result = match pending.rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err("worker disconnected".into()),
        };
        let sizes = pending.sizes.clone();
        weather_light.pending = None;
        weather_light.baked = None;
        weather_light.pages = match result {
            Ok(Traced { pages, vertices, vertex_colors, probes, pipeline, grade_pipelines }) => {
                weather_light.pipeline = Some(pipeline);
                (weather_light.vertices, weather_light.vertex_colors) = (vertices, vertex_colors);
                if let Some(grid) = world.entity_light_grid.as_mut() { grid.set_daylight(probes.clone()); }
                weather_light.map_grade.probes = probes;
                weather_light.map_grade.pipelines = Some(grade_pipelines);
                pages.iter().zip(&sizes).map(|(pixels, size)| {
                use wgpu::util::DeviceExt;
                let texture = self.device.create_texture_with_data(
                    &self.queue,
                    &wgpu::TextureDescriptor {
                        label: Some("weather light sky share"),
                        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                        mip_level_count: 1, sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor, pixels,
                );
                let view = texture.create_view(&Default::default());
                GpuImage::new(texture, view)
            }).collect() }
            Err(error) => {
                weather_light.vertices = Vec::new();
                weather_light.skyless = error == NO_SKY;
                eprintln!("[WEATHER LIGHT] {error}; weather light follows the weather cover instead");
                Vec::new()
            }
        };
        weather_light.done = Some(sizes);
        // The relit vertices hold their shares.
        if let Some(cache) = world.baked_sun_cache.as_mut() { cache.invalidate_vertex_sky(); }
        if let Some(mut world) = self.world.take() {
            self.rebuild_world_surface_bind_groups(&mut world);
            self.world = Some(world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::daylight_share;

    #[test]
    fn sealed_rooms_have_no_sky_share_and_open_ground_has_all_of_it() {
        assert_eq!(daylight_share([-1.0; 2]), 0.0);
        assert_eq!(daylight_share([0.0, 0.01]), 0.0);
        assert_eq!(daylight_share([0.5, 0.2]), 1.0);
        let doorway = daylight_share([0.03, 0.015]);
        assert!(doorway > 0.0 && doorway < 1.0);
    }
}
