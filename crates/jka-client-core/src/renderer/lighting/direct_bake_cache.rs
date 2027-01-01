//! Lossless, independently keyed direct-lighting CPU bake results. All disk
//! work runs on the existing bake worker; a miss/corrupt file is a normal bake.
use super::{Geometry, Key, SunTraceCasters, StaticSun, GpuImage, VertexSkySample, TransportBake, Arc, scene};
use std::{collections::HashSet, hash::Hasher, io::{self, Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, AtomicU64, Ordering}};

const MAGIC: &[u8; 8] = b"JKADIR01";
pub(super) fn version() -> u64 {
    static V: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *V.get_or_init(|| super::super::cache_compat::fingerprint(&[
        b"direct-cache-v2", include_bytes!("direct_bake_cache.rs"), include_bytes!("lightmap_sun.rs"),
        include_bytes!("lightmap_local.rs"), include_bytes!("adaptive_sun.rs"), include_bytes!("lamp_trace.rs"), include_bytes!("sky_transport.rs"), include_bytes!("buried_luxels.rs"),
        include_bytes!("../static_ao/bvh.rs"), include_bytes!("../static_ao/adaptive_density.rs"),
    ]))
}
const RESIDENT_BYTES: u64 = 256 * 1024 * 1024;
const RESIDENT_COUNT: usize = 4;
const DISK_BYTES_PER_KIND: u64 = 512 * 1024 * 1024;
// Direct bakes can contain one full float layer per static lamp. Budget
// compressed disk storage, not the uncompressed solver output. Keep the
// existing smaller budget for other cache types sharing prune().
const DIRECT_DISK_BYTES_PER_KIND: u64 = 4 * 1024 * 1024 * 1024;
const DISK_COUNT_PER_KIND: usize = 64;
// Combined lamp files are per-map and change with every gain edit; keep only a
// small hot set. Reusable scalar fixture pages have their own per-map budget.
const LAMP_HOT_COUNT: usize = 4;
// Each of `sun` and `sun-authored`, global across maps (one entry per map).
const SUN_DISK_BYTES: u64 = 1024 * 1024 * 1024;
const SUN_DISK_COUNT: usize = 32;
// Global across all maps (not per map): reusable scalar fixture pages.
const FIXTURE_DISK_BYTES: u64 = 1024 * 1024 * 1024;
const FIXTURE_DISK_COUNT: usize = 8192;

// Cache only completed immutable GPU pages. The active state remains the
// authoritative shader input. Generation is deliberately NOT restored.
pub(super) struct Resident {
    key: Key,
    adaptive_sun: Vec<Arc<[u32]>>,
    adaptive_local: Vec<Arc<[u32]>>,
    flux: Vec<GpuImage>, local_flux: Vec<GpuImage>, local_totals: Vec<GpuImage>,
    sky_normals: Vec<GpuImage>, sky_transport: Vec<GpuImage>,
    vertex_sky: Vec<VertexSkySample>, transport: Option<Arc<TransportBake>>,
    bytes: u64,
}

fn image_bytes(images: &[GpuImage], bpp: u64) -> u64 {
    images.iter().map(|i| {
        let s = i._texture.size();
        u64::from(s.width) * u64::from(s.height) * u64::from(s.depth_or_array_layers) * bpp
    }).sum()
}

pub(super) fn remember(state: &mut StaticSun) {
    let Some(key) = state.key.as_ref() else { return; };
    if key.debug_layers != 0 { return; }
    // Include retained CPU transport and vertices as well as texture storage.
    // Conservative accounting double-counts pages shared by multiple entries.
    let bytes = state.adaptive_sun.iter().chain(&state.adaptive_local).map(|p| p.len() as u64 * 4).sum::<u64>() + image_bytes(&state.flux, 4) + image_bytes(&state.local_flux, 4)
        + image_bytes(&state.local_totals, 4) + image_bytes(&state.sky_normals, 4)
        + image_bytes(&state.sky_transport, 8)
        + state.transport.as_ref().map_or(0, |t| t.pages.iter().map(|p| p.len() as u64 * 8).sum::<u64>())
        + state.vertex_sky.len() as u64 * (std::mem::size_of::<VertexSkySample>() as u64 + 16);
    if bytes > RESIDENT_BYTES { return; }
    state.resident.retain(|e| e.key != *key);
    state.resident.push_back(Resident {
        key: key.clone(), adaptive_sun: state.adaptive_sun.clone(), adaptive_local: state.adaptive_local.clone(), flux: state.flux.clone(), local_flux: state.local_flux.clone(),
        local_totals: state.local_totals.clone(), sky_normals: state.sky_normals.clone(),
        sky_transport: state.sky_transport.clone(), vertex_sky: state.vertex_sky.clone(),
        transport: state.transport.clone(), bytes,
    });
    while state.resident.len() > RESIDENT_COUNT || state.resident.iter().map(|e| e.bytes).sum::<u64>() > RESIDENT_BYTES {
        state.resident.pop_front();
    }
}

pub(super) fn restore(state: &mut StaticSun, key: &Key) -> bool {
    let Some(index) = state.resident.iter().position(|e| e.key == *key) else {
        remember(state);
        return false;
    };
    let Some(e) = state.resident.remove(index) else { return false; };
    // Remove the requested entry before archiving the departing one; the
    // eviction budget must not evict the very entry we are switching to.
    remember(state);
    state.adaptive_sun = e.adaptive_sun; state.adaptive_local=e.adaptive_local;
    state.flux = e.flux; state.local_flux = e.local_flux; state.local_totals = e.local_totals;
    state.sky_normals = e.sky_normals; state.sky_transport = e.sky_transport;
    state.vertex_sky = e.vertex_sky; state.transport = e.transport;
    state.local_lights = key.locals.clone();
    state.local_from = (!state.local_flux.is_empty()).then(|| key.clone());
    state.sky_from = (!state.sky_normals.is_empty()).then(|| key.clone());
    state.key = Some(key.clone()); state.failed = None;
    state.bake_started = None;
    // Force the compositor and world bindings to consume the restored pages.
    state.generation = state.generation.wrapping_add(1).max(1);
    println!("[DIRECT LIGHTMAP CACHE] resident hit: {} lamps, {} sun pages, {} sky pages", key.locals.len(), state.flux.len(), state.sky_normals.len());
    true
}

pub(super) fn reuse_components(state: &mut StaticSun, key: &Key) {
    if key.debug_layers != 0 { return; }
    if !key.locals.is_empty() && !state.local_from.as_ref().is_some_and(|k| super::same_local_inputs(k, key)) {
        if let Some(i) = state.resident.iter().rposition(|e| !e.local_flux.is_empty() && super::same_local_inputs(&e.key, key)) {
            let e = state.resident.remove(i).unwrap();
            state.adaptive_local=e.adaptive_local.clone(); state.local_flux = e.local_flux.clone(); state.local_totals = e.local_totals.clone();
            state.local_from = Some(e.key.clone());
            state.resident.push_back(e);
        }
    }
    if key.sky != 0 && !state.sky_from.as_ref().is_some_and(|k| super::same_sky_inputs(k, key)) {
        if let Some(i) = state.resident.iter().rposition(|e| !e.sky_normals.is_empty() && super::same_sky_inputs(&e.key, key)) {
            let e = state.resident.remove(i).unwrap();
            state.sky_normals = e.sky_normals.clone(); state.sky_from = Some(e.key.clone());
            if key.sky_transport && e.transport.as_ref().is_some_and(|t| t.matches(key)) {
                state.transport = e.transport.clone(); state.sky_transport = e.sky_transport.clone();
            }
            state.resident.push_back(e);
        }
    }
}

/// Hash exactly the static trace inputs, including material remaps and actual
/// alpha image bytes (map name/BSP hash alone is not enough). No camera or
/// celestial radiance. Source bytes version the direct bake implementation,
/// including locally applied area-light patches, without a manual ABI guess.
pub(super) fn geometry_key(geometry: &Geometry, key: &Key, casters: &SunTraceCasters) -> Option<u64> {
    let cache = geometry.disk_cache.as_ref()?;
    let mut h = scene::FoldHasher::default();
    h.write(b"direct-geometry-v2-patch-twins"); h.write_u64(cache.map_hash);
    h.write(include_bytes!("lightmap_sun.rs")); h.write(include_bytes!("lightmap_local.rs"));
    h.write(include_bytes!("../static_ao/adaptive_density.rs"));
    h.write(include_bytes!("../static_ao/bvh.rs"));
    h.write(include_bytes!("sky_transport.rs"));
    h.write(bytemuck::cast_slice(&casters.facing));
    h.write(bytemuck::cast_slice(&casters.patch_groups));
    h.write(key.visibility.config_value().as_bytes()); h.write_u8(key.models as u8); h.write_u8(key.tinted as u8);
    h.write_usize(casters.triangles.len()); h.write_usize(casters.sky.len());
    for t in casters.triangles.iter().chain(&casters.sky) { h.write(bytemuck::cast_slice(&t.positions)); }
    let mut batches = HashSet::new(); let mut images = HashSet::new();
    for f in &casters.filters {
        let Some((i, vertices, translucent)) = f else { h.write_u8(0); continue; };
        h.write_u8(1 + u8::from(*translucent)); h.write_usize(*i);
        h.write(bytemuck::cast_slice(vertices));
        if batches.insert(*i) {
            let b = &geometry.batches[*i];
            h.write(format!("{:?} {:?} {:?} {:?} {:?} {:?}", b.alpha_cutoff, b.tc_gen, b.tc_mods, b.alpha_gen, b.color, b.texture).as_bytes());
            if let Some(t) = b.texture.filter(|t| images.insert(*t)).and_then(|t| geometry.textures.get(t)) {
                h.write_u32(t.width); h.write_u32(t.height); h.write_u8(t.clamp as u8);
                h.write(t.rgba.as_slice());
            }
        }
    }
    for t in geometry.receivers.iter() {
        h.write_u32(t.material); h.write_usize(t.texture); h.write_u32(t.owner); h.write_u32(t.patch_group);
        h.write(bytemuck::cast_slice(&t.positions)); h.write(bytemuck::cast_slice(&t.normals)); h.write(bytemuck::cast_slice(&t.uvs));
    }
    Some(h.finish())
}

pub(super) struct FileKey { path: PathBuf, key: u64, counts: Vec<usize>, variable_pages: usize }
fn page_counts(sizes: &[[u32; 2]], channels: usize) -> Option<Vec<usize>> {
    sizes.iter().map(|s| (s[0] as usize).checked_mul(s[1] as usize)?.checked_mul(channels)).collect()
}
fn file_key(geometry: &Geometry, common: Option<u64>, kind: &str, inputs: &str, counts: Vec<usize>) -> Option<FileKey> {
    let cache = geometry.disk_cache.as_ref()?;
    let mut h = scene::FoldHasher::default(); h.write_u64(common?); h.write(kind.as_bytes()); h.write(inputs.as_bytes());
    for &n in &counts { h.write_usize(n); }
    let key = h.finish();
    // Dimensions come from the current bake, not from the cache file. The
    // payload is streamed through DEFLATE; there is no 256 MiB format limit.
    let Some(bytes) = counts.iter().try_fold(0usize, |n, &c| n.checked_add(c.checked_mul(std::mem::size_of::<f32>())?)) else {
        eprintln!("[DIRECT LIGHTMAP CACHE] skip {kind}: payload size overflow");
        return None;
    };
    if bytes == 0 {
        eprintln!("[DIRECT LIGHTMAP CACHE] skip {kind}: empty payload");
        return None;
    }
    let map = crate::renderer::lighting::sky_openness_cache::safe_map_name(&cache.map_name);
    let path = cache.relighting_directory.join("direct").join(kind).join(format!("{map}-{:016x}", cache.map_hash)).join(format!("v{:016x}-{map}-{:016x}-{key:016x}.direct", version(), cache.map_hash));
    Some(FileKey { path, key, counts, variable_pages: 0 })
}
pub(super) fn lamps(geometry: &Geometry, common: Option<u64>, key: &Key) -> Option<FileKey> {
    if key.locals.is_empty() || key.debug_layers != 0 { return None; }
    let mut counts = page_counts(&key.local_sizes, key.locals.len().min(super::super::lightmap_local::MAX_LAYERS)+3)?;
    counts.extend(page_counts(&key.local_total_sizes, 3)?);
    let adaptive=!super::local_photons::is_photon(key.local_method) && super::adaptive_sun::enabled(key.local_texel,key.aa,key.debug_layers);
    let photon_version=if key.local_method==7 {super::super::cache_compat::fingerprint(&[include_bytes!("local_photons.rs"),include_bytes!("direct_gpu.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_rays.slang"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_fixture.slang"),include_bytes!("resident_photons.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_photons.slang")])} else if super::local_photons::is_photon(key.local_method) {super::super::cache_compat::fingerprint(&[include_bytes!("local_photons.rs")])} else if key.local_method==2 {super::super::cache_compat::fingerprint(&[include_bytes!("direct_gpu.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_rays.slang"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_fixture.slang")])} else if key.local_method==3 {super::super::cache_compat::fingerprint(&[include_bytes!("direct_gpu.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_rays.slang"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_fixture.slang"),include_bytes!("path_traced_direct.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_paths.slang")])} else {0};
    let mut file=file_key(geometry, common, "lamps", &format!("{:?} {:?} {:?} {:016x} aa={} normals={} terminator={} adaptive={adaptive} local-source-index-v1 method={} photon={photon_version:016x}", key.local_sizes, key.local_total_sizes, key.locals, key.lamp_shape_hash, key.aa, key.normals, key.terminator,key.local_method), counts)?;
    if adaptive {file.variable_pages=key.local_total_sizes.len();}
    Some(file)
}
// A scalar irradiance layer, not RGB. Photon transport never reads emitted
// RGB; gain changes can reuse its exact result. Receiver modes 2/3 have a
// radiance-dependent cutoff, so their keys retain color. Method 3 stores
// strength-independent visibility instead (`lamp_trace`).
pub(super) fn fixture(geometry: &Geometry, common: Option<u64>, key: &Key,
    li: usize, page: usize, sizes: &[[u32; 2]], product: &str, hardware: bool) -> Option<FileKey> {
    if key.run != 0 || key.debug_layers != 0 { return None; }
    let (index, light) = *key.locals.get(li)?;
    let light = fixture_key_light(light, key.local_method);
    let shape = key.local_shapes.get(li)?;
    let backend = lamp_backend();
    let inputs = format!("fixture-v1 {product} page={page} sizes={sizes:?} texel={} index={index} light={light:?} shape={shape:?} aa={} normals={} terminator={} method={} hardware={hardware} backend={backend:016x}", key.local_texel,key.aa,key.normals,key.terminator,key.local_method);
    file_key(geometry, common, "fixtures", &inputs, page_counts(sizes, 1)?)
}

fn lamp_backend() -> u64 {
    static BACKEND: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *BACKEND.get_or_init(|| super::super::cache_compat::fingerprint(&[
        include_bytes!("local_photons.rs"), include_bytes!("direct_gpu.rs"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_rays.slang"),include_bytes!("../../shader_modules/slang/lighting/direct_bake_fixture.slang"),
        include_bytes!("resident_photons.rs"), include_bytes!("../../shader_modules/slang/lighting/direct_bake_photons.slang"),
        include_bytes!("path_traced_direct.rs"), include_bytes!("../../shader_modules/slang/lighting/direct_bake_paths.slang"),
    ]))
}

/// One lamp's traced visibility on one page (`lamp_trace.rs`). The key holds the
/// lamp's `trace_source`, so no strength step or colour is part of it.
pub(super) struct TraceFile { path: PathBuf, key: u64 }
pub(super) fn lamp_trace(geometry: &Geometry, common: Option<u64>, key: &Key, li: usize, page: usize, size: [u32; 2]) -> Option<TraceFile> {
    if key.run != 0 || key.debug_layers != 0 { return None; }
    let source = key.local_trace.get(li)?;
    let shape = key.local_shapes.get(li)?;
    let inputs = format!("lamp-trace-v1 page={page} size={size:?} texel={} light={source:?} shape={shape:?} aa={} normals={} terminator={} backend={:016x}",
        key.local_texel, key.aa, key.normals, key.terminator, lamp_backend());
    let file = file_key(geometry, common, "fixtures", &inputs, page_counts(&[size], 1)?)?;
    Some(TraceFile { path: file.path, key: file.key })
}
/// The rays from the light grid's probes to the lamps (`model_lamp_rays.rs`), one file per map.
/// `inputs` covers the geometry and the probes; the lamps are told apart inside the file.
pub(super) fn model_lamps(geometry: &Geometry, inputs: Option<u64>) -> Option<TraceFile> {
    let file = file_key(geometry, inputs, "fixtures", "model-lamps-v1", vec![1])?;
    Some(TraceFile { path: file.path, key: file.key })
}
impl TraceFile {
    const MAGIC: &'static [u8; 8] = b"JKALMP01";
    /// Quiet on a miss. `decode` rejects a payload that does not fit the page.
    pub(super) fn read<T>(&self, decode: impl FnOnce(&[u8]) -> Option<T>) -> Option<T> {
        let file = std::fs::File::open(&self.path).ok()?;
        let result = (|| -> io::Result<T> {
            let bad = || io::Error::new(io::ErrorKind::InvalidData, "lamp trace payload");
            let mut file = io::BufReader::new(file);
            let mut header = [0u8; 24]; file.read_exact(&mut header)?;
            if &header[..8] != Self::MAGIC || header[8..16] != self.key.to_le_bytes() { return Err(bad()); }
            let mut payload = Vec::new();
            flate2::read::DeflateDecoder::new(file).read_to_end(&mut payload)?;
            let mut hash = scene::FoldHasher::default(); hash.write(&payload);
            if header[16..] != hash.finish().to_le_bytes() { return Err(bad()); }
            decode(&payload).ok_or_else(bad)
        })();
        match result {
            Ok(value) => { touch(&self.path); Some(value) }
            Err(e) => {
                eprintln!("[LAMP TRACE CACHE] read failed {}: {e}", self.path.display());
                super::super::cache_compat::remove_invalid(&self.path, &e);
                None
            }
        }
    }
    pub(super) fn write(&self, payload: &[u8]) {
        let tmp = temporary(&self.path);
        let result = (|| -> io::Result<()> {
            std::fs::create_dir_all(self.path.parent().unwrap())?;
            let mut file = io::BufWriter::new(std::fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?);
            let mut hash = scene::FoldHasher::default(); hash.write(payload);
            file.write_all(Self::MAGIC)?; file.write_all(&self.key.to_le_bytes())?; file.write_all(&hash.finish().to_le_bytes())?;
            let mut w = flate2::write::DeflateEncoder::new(file, flate2::Compression::fast());
            w.write_all(payload)?;
            let mut file = w.finish()?; file.flush()?; drop(file);
            publish(&tmp, &self.path)
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&tmp);
            eprintln!("[LAMP TRACE CACHE] save failed {}: {e}", self.path.display());
        } else { bound_fixture_writes(&self.path); }
    }
}

/// Scalar fixture layers never multiply by RGB. The only color dependence is
/// the GPU receiver cutoff of promoted fixtures (modes 2/3), which reads
/// max(RGB) for its weight and support (`gpu_cutoff_weight`,
/// `gpu_fixture_bounds`, direct_gpu/path_traced_direct parameters). Photon
/// transport and mode 0 read no color at all. Keep exactly that dependence.
fn fixture_key_light(mut light: scene::DynamicLight, method: u8) -> scene::DynamicLight {
    let cutoff = matches!(method, 2 | 3) && super::super::lightmap_local::gpu_promoted(&light);
    light.color = if cutoff { [light.color.into_iter().fold(0.0f32, f32::max); 3] } else { [1.0; 3] };
    light
}

/// Static BSP vertex receivers: sky openness sum and sky transport response
/// (3 floats per receiver). Independent of sun and lamps.
pub(super) fn vertex_sky(geometry: &Geometry, common: Option<u64>, key: &Key, count: usize, receivers: u64, rays: usize) -> Option<FileKey> {
    if key.run != 0 || key.debug_layers != 0 || count == 0 { return None; }
    let inputs = format!("vertex-sky-v1 receivers={receivers:016x} rays={rays} sky={} sky_method={} transport={}", key.sky, key.sky_method, key.sky_transport);
    file_key(geometry, common, "fixtures", &inputs, vec![count.checked_mul(3)?])
}

/// One fixture's scalar irradiance (lit * cutoff weight) at static BSP
/// vertex receivers; RGB is applied when composing.
pub(super) fn vertex_fixture(geometry: &Geometry, common: Option<u64>, key: &Key, li: usize, count: usize, receivers: u64) -> Option<FileKey> {
    if key.run != 0 || key.debug_layers != 0 || count == 0 { return None; }
    let (index, light) = *key.locals.get(li)?;
    let light = fixture_key_light(light, key.local_method);
    let shape = key.local_shapes.get(li)?;
    let inputs = format!("vertex-fixture-v1 receivers={receivers:016x} index={index} light={light:?} shape={shape:?} aa={} cutoff={}", key.aa, matches!(key.local_method, 2 | 3));
    file_key(geometry, common, "fixtures", &inputs, vec![count])
}

pub(super) fn maintain_fixtures(geometry: &Geometry) {
    let Some(cache) = geometry.disk_cache.as_ref() else { return; };
    prune_kind(&cache.relighting_directory.join("direct").join("fixtures"), None, FIXTURE_DISK_BYTES, FIXTURE_DISK_COUNT);
}
pub(super) fn sun(geometry: &Geometry, common: Option<u64>, key: &Key) -> Option<FileKey> {
    if !key.bake_sun || key.debug_layers != 0 { return None; }
    let counts=page_counts(&key.sizes,2)?;
    let adaptive=super::adaptive_sun::enabled(key.cached_texel,key.aa,key.debug_layers);
    // Separate folders so retention can keep the authored sun next to the
    // latest other direction; the cache key itself is unchanged.
    let kind = if key.sun_authored { "sun-authored" } else { "sun" };
    let mut file=file_key(geometry, common, kind, &format!("{:?} {:?} {} {} {} {} adaptive={adaptive} {}", key.sizes, key.direction, key.cloud_coverage_steps, key.aa, key.normals, key.terminator, include_str!("adaptive_sun.rs")), counts)?;
    if adaptive { file.variable_pages=key.sizes.len(); }
    Some(file)
}

impl FileKey {
    fn maintain_combined(&self) {
        touch(&self.path);
        let Some(dir) = self.path.parent() else { return; };
        let Some(root) = dir.parent() else { return; };
        let kind = root.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // Per map: a small hot set of composed lamp configurations; for the
        // sun, one authored-direction entry ("sun-authored") plus the single
        // latest other direction ("sun"). Each is a full-resolution flux copy.
        let (per_map, bytes, count) = match kind {
            "lamps" => (LAMP_HOT_COUNT, DIRECT_DISK_BYTES_PER_KIND, DISK_COUNT_PER_KIND),
            "sun" | "sun-authored" => (1, SUN_DISK_BYTES, SUN_DISK_COUNT),
            _ => (DISK_COUNT_PER_KIND, DIRECT_DISK_BYTES_PER_KIND, DISK_COUNT_PER_KIND),
        };
        prune_dir(dir, "direct", Some(&self.path), bytes, per_map);
        // Global across maps.
        prune_kind(root, Some(&self.path), bytes, count);
    }
    pub(super) fn read(&self) -> Option<Vec<Vec<f32>>> { self.read_impl(true) }
    /// Per-fixture scalar layer: quiet on miss (one probe per fixture page),
    /// rejects non-finite data, and leaves directory maintenance to the bake.
    pub(super) fn read_layer(&self) -> Option<Vec<Vec<f32>>> {
        let pages = self.read_impl(false)?;
        if pages.iter().flatten().all(|x| x.is_finite()) { Some(pages) }
        else { super::super::cache_compat::discard(&self.path); None }
    }
    fn read_impl(&self, maintain: bool) -> Option<Vec<Vec<f32>>> {
        let started = std::time::Instant::now();
        if maintain { if let Some(parent) = self.path.parent() {
            super::super::cache_compat::prune_versions(parent, "direct", version(), super::super::cache_compat::named_key);
        }}
        let file = match std::fs::File::open(&self.path) {
            Ok(file) => file,
            Err(e) => {
                if maintain { eprintln!("[DIRECT LIGHTMAP CACHE] disk miss {}: {e}", self.path.display()); }
                return None;
            }
        };
        let result = self.decode(io::BufReader::new(file));
        match result {
            Ok(pages) => {
                if maintain { self.maintain_combined(); println!("[DIRECT LIGHTMAP CACHE] disk hit {} in {:.2}s", self.path.display(), started.elapsed().as_secs_f64()); }
                else { touch(&self.path); }
                Some(pages)
            }
            Err(e) => {
                eprintln!("[DIRECT LIGHTMAP CACHE] read failed {}: {e}", self.path.display());
                super::super::cache_compat::remove_invalid(&self.path, &e);
                None
            }
        }
    }
    // Avoid an abort on allocation failure when restoring a large valid bake.
    // The caller must not discard the file for a transient memory failure.
    fn allocate_page(n: usize) -> io::Result<Vec<f32>> {
        let mut page = Vec::new();
        page.try_reserve_exact(n).map_err(|e| io::Error::new(io::ErrorKind::Other, format!("direct cache page allocation ({n} floats): {e}")))?;
        page.resize(n, 0.0);
        Ok(page)
    }
    fn decode(&self, mut file: impl Read) -> io::Result<Vec<Vec<f32>>> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData,"direct cache payload");
        let mut header = [0u8; 16]; file.read_exact(&mut header)?;
        if &header[..8] != MAGIC || u64::from_le_bytes(header[8..].try_into().map_err(|_|bad())?) != self.key { return Err(bad()); }
        let mut r = flate2::read::DeflateDecoder::new(file);
        let mut hash = scene::FoldHasher::default(); let mut pages = Vec::with_capacity(self.counts.len()+self.variable_pages);
        for &n in &self.counts {
            let mut page = Self::allocate_page(n)?; let bytes = bytemuck::cast_slice_mut(&mut page);
            r.read_exact(bytes)?; hash.write(bytes); pages.push(page);
        }
        let mut total=0usize;
        for _ in 0..self.variable_pages {
            let mut len=[0u8;4]; r.read_exact(&mut len)?; hash.write(&len);
            let n=u32::from_le_bytes(len) as usize;
            if n>super::adaptive_sun::MAX_PAGE_WORDS { return Err(bad()); }
            total=total.checked_add(super::adaptive_sun::physical_words(n)).ok_or_else(bad)?;
            if total>super::adaptive_sun::MAX_TOTAL_WORDS { return Err(bad()); }
            let mut page=Self::allocate_page(n)?; let bytes=bytemuck::cast_slice_mut(&mut page);
            r.read_exact(bytes)?; hash.write(bytes); pages.push(page);
        }
        let mut sum = [0;8]; r.read_exact(&mut sum)?;
        if hash.finish() != u64::from_le_bytes(sum) || r.read(&mut [0])? != 0 { return Err(bad()); }
        Ok(pages)
    }
    pub(super) fn write(&self, pages: &[&[f32]], cancel: &AtomicBool) { self.write_impl(pages, cancel, true); }
    pub(super) fn write_layer(&self, pages: &[&[f32]], cancel: &AtomicBool) {
        if pages.iter().flat_map(|p| p.iter()).all(|x| x.is_finite()) { self.write_impl(pages, cancel, false); }
    }
    fn write_impl(&self, pages: &[&[f32]], cancel: &AtomicBool, maintain: bool) {
        if cancel.load(Ordering::Relaxed) {
            if maintain { println!("[DIRECT LIGHTMAP CACHE] save skipped (cancelled) {}", self.path.display()); }
            return;
        }
        if pages.len() != self.counts.len()+self.variable_pages || pages.iter().zip(&self.counts).any(|(p,n)| p.len()!=*n) {
            eprintln!("[DIRECT LIGHTMAP CACHE] save skipped (page layout mismatch: expected {:?} plus {} adaptive pages, got {:?}) {}", self.counts, self.variable_pages, pages.iter().map(|p| p.len()).collect::<Vec<_>>(), self.path.display());
            return;
        }
        let variable=&pages[self.counts.len()..];
        if variable.iter().any(|p|p.len()>super::adaptive_sun::MAX_PAGE_WORDS)
            || variable.iter().try_fold(0usize, |total,p| total.checked_add(super::adaptive_sun::physical_words(p.len()))).map_or(true, |total| total>super::adaptive_sun::MAX_TOTAL_WORDS) {
            eprintln!("[DIRECT LIGHTMAP CACHE] save skipped (adaptive atlas limits) {}", self.path.display());
            return;
        }
        let tmp = temporary(&self.path);
        let result = (|| -> io::Result<()> {
            std::fs::create_dir_all(self.path.parent().unwrap())?;
            let mut file = io::BufWriter::new(std::fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?);
            file.write_all(MAGIC)?; file.write_all(&self.key.to_le_bytes())?;
            let mut w = flate2::write::DeflateEncoder::new(file, flate2::Compression::fast());
            let mut hash = scene::FoldHasher::default();
            for (index,p) in pages.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) { return Err(io::Error::new(io::ErrorKind::Interrupted,"cancelled")); }
                if index>=self.counts.len() {
                    let len=(p.len() as u32).to_le_bytes(); hash.write(&len); w.write_all(&len)?;
                }
                let bytes = bytemuck::cast_slice(*p); hash.write(bytes); w.write_all(bytes)?;
            }
            w.write_all(&hash.finish().to_le_bytes())?;
            let mut file = w.finish()?; file.flush()?; drop(file);
            if cancel.load(Ordering::Relaxed) { return Err(io::Error::new(io::ErrorKind::Interrupted,"cancelled")); }
            publish(&tmp, &self.path)
        })();
        if let Err(e) = result {
            let _ = std::fs::remove_file(&tmp);
            if maintain || e.kind() != io::ErrorKind::Interrupted { eprintln!("[DIRECT LIGHTMAP CACHE] save failed {}: {e}", self.path.display()); }
        } else if maintain {
            let raw_bytes = pages.iter().map(|p| p.len() as u64 * 4).sum::<u64>();
            let disk_bytes = std::fs::metadata(&self.path).map(|m| m.len()).ok();
            println!("[DIRECT LIGHTMAP CACHE] saved {} raw_bytes={raw_bytes} disk_bytes={disk_bytes:?}", self.path.display());
            self.maintain_combined();
        } else {
            bound_fixture_writes(&self.path);
        }
    }
}
fn temporary(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    path.with_extension(format!("direct.{}.{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)))
}
fn publish(tmp: &Path, path: &Path) -> io::Result<()> {
    // On Windows rename cannot replace an existing corrupt cache. Only
    // replace our own exact key, never a sibling or arbitrary file.
    if let Err(e) = std::fs::rename(tmp, path) {
        if !path.is_file() { return Err(e); }
        std::fs::remove_file(path)?; std::fs::rename(tmp, path)?;
    }
    Ok(())
}
/// Bound the fixture directory periodically during a long bake;
/// maintain_fixtures() also runs at the start and end.
fn bound_fixture_writes(path: &Path) {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    if WRITES.fetch_add(1, Ordering::Relaxed) % 16 == 15 {
        if let Some(dir) = path.parent() { prune_dir(dir, "direct", Some(path), FIXTURE_DISK_BYTES, FIXTURE_DISK_COUNT); }
    }
}
fn touch(path: &Path) {
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(path) { let _ = f.set_modified(std::time::SystemTime::now()); }
}
/// LRU only in the new cache-owned directories. Never deletes legacy files or
/// other extensions. Protect the entry just written/read during eviction.
pub(in crate::renderer::lighting) fn prune(keep: &Path, extension: &str) -> usize {
    touch(keep);
    let Some(dir) = keep.parent() else { return 0; };
    let budget = if extension == "direct" { DIRECT_DISK_BYTES_PER_KIND } else { DISK_BYTES_PER_KIND };
    prune_dir(dir, extension, Some(keep), budget, DISK_COUNT_PER_KIND)
}
fn prune_dir(dir: &Path, extension: &str, keep: Option<&Path>, budget: u64, count_limit: usize) -> usize {
    prune_files(std::slice::from_ref(&dir.to_path_buf()), extension, keep, budget, count_limit)
}
/// One budget for a whole cache kind (`direct/sun`, `direct/lamps`,
/// `direct/fixtures`) across every per-map folder, as before maps had their
/// own folders: disk use does not grow with the number of maps played.
/// Incompatible-version files, including the pre-per-map flat layout left in
/// the kind root, are removed exactly as `prune_versions` always did.
fn prune_kind(root: &Path, keep: Option<&Path>, budget: u64, count_limit: usize) -> usize {
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        dirs.extend(entries.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()));
    }
    for dir in &dirs { super::super::cache_compat::prune_versions(dir, "direct", version(), super::super::cache_compat::named_key); }
    prune_files(&dirs, "direct", keep, budget, count_limit)
}
fn prune_files(dirs: &[PathBuf], extension: &str, keep: Option<&Path>, budget: u64, count_limit: usize) -> usize {
    // Parallel fixture-page writers may prune the same directory.
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut entries: Vec<_> = dirs.iter().filter_map(|dir| std::fs::read_dir(dir).ok()).flat_map(|entries| entries.flatten()).filter_map(|e| {
        let p = e.path(); if p.extension()?.to_str()? != extension { return None; }
        if !e.file_type().ok()?.is_file() { return None; }
        let m = e.metadata().ok()?;
        Some((p,m.len(),m.modified().unwrap_or(std::time::UNIX_EPOCH)))
    }).collect();
    entries.sort_by_key(|e| e.2);
    let mut bytes = entries.iter().map(|e| e.1).sum::<u64>(); let mut count=entries.len(); let mut removed=0;
    for (path,size,_) in entries {
        if bytes <= budget && count <= count_limit { break; }
        if keep == Some(path.as_path()) { continue; }
        match std::fs::remove_file(&path) {
            Ok(()) => {
                bytes=bytes.saturating_sub(size); count-=1; removed+=1;
                if extension == "direct" { println!("[DIRECT LIGHTMAP CACHE] evicted {} disk_bytes={size}", path.display()); }
            }
            Err(e) => {
                if extension == "direct" { eprintln!("[DIRECT LIGHTMAP CACHE] eviction failed {}: {e}", path.display()); }
            }
        }
    }
    removed
}

#[cfg(test)]
mod adaptive_cache_tests {
    use super::*;
    #[test]
    fn fixture_color_key_only_ignores_rgb_for_photon_methods() {
        let a=scene::DynamicLight {position:[1.0,2.0,3.0],color:[0.5,0.4,0.3],radius:128.0,intensity:1.0,
            shadow_power:0.0,falloff:scene::DynamicLightFalloff::Smooth,surface_lighting:true,emitter_normal:[0.0;3],
            emitter_two_sided:false,angle_attenuation:true,angle_scale:0.0,extra_distance:0.0,shader_promotion_mask:1};
        let b=scene::DynamicLight {color:a.color.map(|c|c*3.0),..a};
        for method in [0,1,4,5,6,7] {assert_eq!(fixture_key_light(a,method),fixture_key_light(b,method));}
        for method in [2,3] {assert_ne!(fixture_key_light(a,method),fixture_key_light(b,method));}
        // Modes 2/3 cutoff reads only max(RGB); authored (unpromoted) lights ignore color.
        let hue=scene::DynamicLight {color:[0.3,0.5,0.4],..a};
        assert_eq!(fixture_key_light(a,3),fixture_key_light(hue,3));
        let authored=|l:scene::DynamicLight|scene::DynamicLight{shader_promotion_mask:0,..l};
        assert_eq!(fixture_key_light(authored(a),3),fixture_key_light(authored(b),3));
        assert_ne!(fixture_key_light(a,7),fixture_key_light(scene::DynamicLight{radius:256.0,..a},7));
    }
    #[test]
    fn scalar_fixture_roundtrip_and_cancel() {
        let dir=std::env::temp_dir().join(format!("jka-fixture-cache-test-{}",std::process::id()));
        let _=std::fs::remove_dir_all(&dir);
        let file=FileKey{path:dir.join("fixture.direct"),key:42,counts:vec![4,2],variable_pages:0};
        let cancel=AtomicBool::new(true);
        file.write_layer(&[&[0.0,1.0,-1.0,0.25],&[0.5,0.0]],&cancel);
        assert!(file.read_layer().is_none());
        cancel.store(false,Ordering::Relaxed);
        file.write_layer(&[&[0.0,1.0,-1.0,0.25],&[0.5,0.0]],&cancel);
        let p=file.read_layer().unwrap();assert_eq!(p,vec![vec![0.0,1.0,-1.0,0.25],vec![0.5,0.0]]);
        let _=std::fs::remove_dir_all(dir);
    }
    #[test]
    fn variable_tail_roundtrip_and_empty_page() {
        let dir=std::env::temp_dir().join(format!("jka-adaptive-cache-test-{}",std::process::id()));
        let file=FileKey {path:dir.join("test.direct"),key:1234,counts:vec![2,1],variable_pages:2};
        let base0=[0.25,0.75]; let base1=[1.0];
        let bits=[0x33414e53u32,0x7fc00001,0xffffffff,0x01020304];
        let tail:Vec<f32>=bits.iter().copied().map(f32::from_bits).collect();
        let cancel=AtomicBool::new(false);
        file.write(&[&base0,&base1,&tail,&[]],&cancel);
        let read=file.read().expect("variable pages roundtrip");
        assert_eq!(read[0],base0); assert_eq!(read[1],base1);
        assert_eq!(read[2].iter().map(|x|x.to_bits()).collect::<Vec<_>>(),bits);
        assert!(read[3].is_empty());
        let _=std::fs::remove_dir_all(dir);
    }
}
