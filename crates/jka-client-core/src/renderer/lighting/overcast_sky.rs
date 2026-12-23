//! Share of the authored light that comes from the sky, per original lightmap
//! luxel, for the snow and sand Overcast (`r_snowGroundLight`). The surface
//! shader scales the overcast by it (`snow_overcast_share`), so rooms keep the
//! map's light. Uses the white-sky transport of the authored-room protection,
//! but needs no relighting and never changes with the sun.
use super::{
    alpha_transmission, collect_sun_trace_casters, direct_bake_cache, sky_transport, BakeProgress, Geometry, Key,
    SunTraceCasters,
};
use super::super::sky_openness_cache;
use crate::renderer::{Arc, GpuImage, Renderer, StaticAoBvh, SunVisibilityMode};
use std::hash::Hasher;
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
use std::time::Instant;

const DISK: (&str, &str) = ("relighting", "skyshare");
const DISK_VERSION: &[u8] = b"overcast-sky-share-v3 smooth";

struct Pending {
    sizes: Vec<[u32; 2]>,
    rx: mpsc::Receiver<Result<Vec<Vec<u8>>, String>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}

#[derive(Default)]
pub(in crate::renderer) struct OvercastSky {
    /// R8 share per lightmap page; empty until traced, and if that failed (the shader then uses the weather field).
    pub(in crate::renderer) pages: Vec<GpuImage>,
    /// Lightmap sizes the finished (or failed) trace was for.
    done: Option<Vec<[u32; 2]>>,
    pending: Option<Pending>,
}

/// `sky_transport_daylight_share` (vanilla_sky_lighting.wgsl).
fn daylight_share(response: [f32; 2]) -> f32 {
    let t = ((response[0] + response[1] - 0.01) / 0.07).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fixed choices, so one trace per map serves every relighting setting.
fn trace_key(sizes: &[[u32; 2]]) -> Key {
    Key {
        run: 0, cached_texel: 0, sun_authored: false, direction: [0.0, -1.0, 0.0],
        cloud_coverage_steps: 0, angular_diameter_cdeg: 0,
        visibility: SunVisibilityMode::Filtered, models: true, tinted: false,
        sizes: sizes.to_vec(), bake_sun: false, aa: 0, normals: 0, terminator: false, debug_layers: 0,
        sky: 2, sky_method: 0, sky_sizes: sizes.to_vec(), sky_transport: true,
        local_sources: 0, local_strengths: [0; 4], local_estimate: (0, 0), local_method: 0, lamp_shape_hash: 0,
        local_sizes: Vec::new(), local_total_sizes: Vec::new(), locals: Vec::new(), local_shapes: Vec::new(),
    }
}

fn trace(geometry: &Geometry, sizes: &[[u32; 2]], cancel: &AtomicBool) -> Result<Vec<Vec<u8>>, String> {
    let key = trace_key(sizes);
    let casters = collect_sun_trace_casters(geometry, &key)?;
    if casters.sky.is_empty() { return Err("the map has no sky surfaces".into()); }
    let disk = direct_bake_cache::geometry_key(geometry, &key, &casters).zip(geometry.disk_cache.as_ref())
        .map(|(inputs, cache)| {
            let mut hash = crate::scene::FoldHasher::default();
            hash.write(DISK_VERSION);
            hash.write(sky_transport::DISK_VERSION.as_bytes());
            hash.write(&inputs.to_le_bytes());
            hash.write(format!("{sizes:?}").as_bytes());
            let disk_key = hash.finish();
            (sky_openness_cache::path(cache, DISK, disk_key), disk_key, cache.map_name.as_str())
        });
    if let Some((path, disk_key, map)) = &disk {
        if let Some(pages) = sky_openness_cache::read(path, *disk_key, sizes, 1) {
            sky_openness_cache::prune(path, map, DISK);
            return Ok(pages.into_iter().map(|page| page.into_iter().map(|v| v as u8).collect()).collect());
        }
    }
    let SunTraceCasters { triangles, filters, bounce_normals, facing, patch_groups, sky } = casters;
    let solid = (!triangles.is_empty())
        .then(|| StaticAoBvh::build(Arc::new(triangles)).map(|bvh| bvh.with_facing(&facing).with_relight_patches(patch_groups)))
        .transpose()?;
    let sky = StaticAoBvh::build(Arc::new(sky))?;
    let transport = sky_transport::bake(
        &key, true, None, geometry.sun_receivers(key.normals), solid.as_ref(), Some(&sky), &bounce_normals,
        &|index, bary| alpha_transmission(geometry, &filters, index, bary),
        cancel, &BakeProgress::default(), &[], None,
    ).ok_or("cancelled or over the transport budget")?;
    let pages: Vec<Vec<u8>> = transport.pages.iter()
        .map(|page| page.iter().map(|&response| (daylight_share(response) * 255.0).round() as u8).collect())
        .collect();
    if let Some((path, disk_key, map)) = &disk {
        let floats: Vec<Vec<f32>> = pages.iter().map(|page| page.iter().map(|&v| f32::from(v)).collect()).collect();
        let layers: Vec<&[f32]> = floats.iter().map(Vec::as_slice).collect();
        match sky_openness_cache::write(path, *disk_key, sizes, 1, &layers) {
            Ok(_) => { sky_openness_cache::prune(path, map, DISK); }
            Err(error) => eprintln!("[OVERCAST SKY] disk cache write failed: {error}"),
        }
    }
    Ok(pages)
}

impl Renderer {
    /// Starts the sky share trace the first time a map needs it and installs
    /// the result. Polls only; never blocks on the worker.
    pub(in crate::renderer) fn sync_overcast_sky(&mut self) {
        let wanted = self.weather_snow_ground_wanted() && self.ninja_snow_volume.overcast_uses_sky();
        if wanted { self.step_overcast_sky(); }
        self.ninja_snow_volume.overcast_waiting = wanted
            && self.world.as_ref().is_some_and(|world| world.static_sun.overcast.pending.is_some());
    }

    fn step_overcast_sky(&mut self) {
        let Some(world) = self.world.as_mut().filter(|world| !world.source_map) else { return; };
        let images = world.baked_sun_cache.as_ref().map_or(&world.lightmaps, |cache| &cache.original);
        let count = world.baked_sun_lightmap_count.min(images.len());
        if count == 0 { return; }
        let same = |sizes: &[[u32; 2]]| sizes.len() == count && sizes.iter().zip(&images[..count])
            .all(|(size, image)| *size == [image._texture.width(), image._texture.height()]);
        let state = &mut world.static_sun;
        let Some(geometry) = state.geometry.as_ref() else { return; };
        let overcast = &mut state.overcast;
        if overcast.done.as_deref().is_some_and(same) { return; }
        if overcast.pending.as_ref().is_some_and(|pending| !same(&pending.sizes)) { overcast.pending = None; }
        let Some(pending) = overcast.pending.as_ref() else {
            let sizes: Vec<[u32; 2]> = images[..count].iter()
                .map(|image| [image._texture.width(), image._texture.height()]).collect();
            let (tx, rx) = mpsc::channel();
            let cancel = Arc::new(AtomicBool::new(false));
            let (geometry, worker_sizes, worker_cancel) = (geometry.clone(), sizes.clone(), Arc::clone(&cancel));
            let workers = super::bake_worker_count(0, 1);
            let spawned = std::thread::Builder::new().name("overcast-sky-share".into()).spawn(move || {
                let started = Instant::now();
                let result = rayon::ThreadPoolBuilder::new().num_threads(workers).build()
                    .map_err(|error| error.to_string())
                    .and_then(|pool| pool.install(|| trace(&geometry, &worker_sizes, &worker_cancel)));
                if result.is_ok() {
                    println!("[OVERCAST SKY] sky share ready in {:.2}s ({workers} workers)", started.elapsed().as_secs_f64());
                }
                let _ = tx.send(result);
            });
            match spawned {
                Ok(_) => overcast.pending = Some(Pending { sizes, rx, cancel }),
                Err(error) => {
                    eprintln!("[OVERCAST SKY] could not start worker: {error}");
                    overcast.done = Some(sizes);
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
        overcast.pending = None;
        overcast.pages = match result {
            Ok(pages) => pages.iter().zip(&sizes).map(|(pixels, size)| {
                use wgpu::util::DeviceExt;
                let texture = self.device.create_texture_with_data(
                    &self.queue,
                    &wgpu::TextureDescriptor {
                        label: Some("overcast sky share"),
                        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                        mip_level_count: 1, sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::R8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                    wgpu::util::TextureDataOrder::LayerMajor, pixels,
                );
                let view = texture.create_view(&Default::default());
                GpuImage::new(texture, view)
            }).collect(),
            Err(error) => {
                eprintln!("[OVERCAST SKY] {error}; overcast follows the weather cover instead");
                Vec::new()
            }
        };
        overcast.done = Some(sizes);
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
