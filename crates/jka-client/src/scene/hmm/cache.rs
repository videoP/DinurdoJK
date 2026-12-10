//! HMM source cache: in-memory LRU, `.acm` disk cache and parallel generation.
//!
//! Port of Tesseract-Sauerbraten 2840c2bb src_sauerract/renderer/hmm.cpp
//! sourceentry, resolvesourcemesh, hmmcachefilename, loadhmmcache,
//! savehmmcache, hmmcachepayload, prunehmmcache, hmmworker and
//! generateheightmaps, plus the slopes of uploadsource/wrapnormals.
//!
//! JKA adaptations: cache files live under `DinurdoJK/cache/hmm`, resource
//! names are JKA asset paths, the source-kind tag (authored red/alpha or the
//! generated-height version) takes the place of upstream's `<...>` texture
//! command prefix in the settings hash, and authored images are aliased by a
//! hash of their raw file bytes instead of upstream's per-session weak alias.

use super::algorithm::HmmAlgorithm;
use super::source::{self, Heightfield, SourceMesh, StopReason};
use super::{FNV_OFFSET, hash_bytes, hash_word};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

const CACHE_VERSION: u32 = 3;
const SAMPLING_VERSION: u32 = 3;
const HEADER_WORDS: usize = 13;
const MAGIC: u32 = 0x314D_4341;
const SOURCE_CACHE_LIMIT: usize = 64 << 20;
pub(super) const MAX_HEIGHTMAP_DIMENSION: u32 = 1 << 13;

/// Upstream `options` after `currentoptions`, plus the cache-key inputs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Options {
    pub max_error: f32,
    pub max_triangles: i32,
    pub quality: u8,
    pub hmm_max_tris: u32,
    pub max_tex_size: u32,
    pub threads: usize,
    pub algorithm: HmmAlgorithm,
}

pub(crate) struct SourceEntry {
    /// Unique for the process; keys the thread-local clipping cache.
    pub id: u64,
    pub resource: String,
    pub content: u64,
    pub width: i32,
    pub height: i32,
    pub geometry: SourceMesh,
    /// Per-vertex source slopes, upstream `uploadsource` (instance normal frame).
    pub slopes: Vec<[f32; 2]>,
    pub stopped: StopReason,
    pub disk_bytes: usize,
}

impl SourceEntry {
    fn new(resource: String, content: u64, width: i32, height: i32, mut geometry: SourceMesh, stopped: StopReason, disk_bytes: usize) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        geometry.build_uv_index();
        let slopes = slopes(&geometry);
        Self { id: NEXT.fetch_add(1, Ordering::Relaxed), resource, content, width, height, geometry, slopes, stopped, disk_bytes }
    }

    fn memory_usage(&self) -> usize {
        self.geometry.memory_usage() + self.slopes.capacity() * std::mem::size_of::<[f32; 2]>()
    }
}

/// Upstream `uploadsource` slopes, after `wrapnormals` sums normals of every
/// copy of a sample so repeats share one shading normal.
fn slopes(mesh: &SourceMesh) -> Vec<[f32; 2]> {
    let mut normals = vec![[0.0_f32; 3]; mesh.vertices.len()];
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        let (p, q, r) = (&mesh.vertices[a], &mesh.vertices[b], &mesh.vertices[c]);
        let ab = [q.uv[0] - p.uv[0], q.uv[1] - p.uv[1], q.height - p.height];
        let ac = [r.uv[0] - p.uv[0], r.uv[1] - p.uv[1], r.height - p.height];
        let normal = [ab[1] * ac[2] - ab[2] * ac[1], ab[2] * ac[0] - ab[0] * ac[2], ab[0] * ac[1] - ab[1] * ac[0]];
        for index in [a, b, c] {
            for k in 0..3 {
                normals[index][k] += normal[k];
            }
        }
    }
    let mut sums = BTreeMap::<(u32, u32), [f32; 3]>::new();
    for (vertex, normal) in mesh.vertices.iter().zip(&normals) {
        let sum = sums.entry((vertex.phase[0].to_bits(), vertex.phase[1].to_bits())).or_insert([0.0; 3]);
        for k in 0..3 {
            sum[k] += normal[k];
        }
    }
    mesh.vertices
        .iter()
        .map(|vertex| {
            let n = sums[&(vertex.phase[0].to_bits(), vertex.phase[1].to_bits())];
            if n[2] != 0.0 { [-n[0] / n[2], -n[1] / n[2]] } else { [0.0, 0.0] }
        })
        .collect()
}

struct Slot {
    entry: Arc<SourceEntry>,
    last_use: u64,
}

#[derive(Default)]
struct Cache {
    entries: BTreeMap<String, Slot>,
    /// (resource, settings hash, raw file hash) -> entry; skips image decode.
    aliases: BTreeMap<(String, u64, u64), Weak<SourceEntry>>,
    clock: u64,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache { entries: BTreeMap::new(), aliases: BTreeMap::new(), clock: 0 });

fn lock() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Upstream `cachestatistics`, reported like `reporthmmstatistics`/`listcache`.
#[derive(Default)]
pub(crate) struct Stats {
    pub heightmaps: BTreeSet<String>,
    pub files: BTreeMap<String, usize>,
    pub hits: usize,
    pub memory_hits: usize,
    pub misses: usize,
    pub jobs: usize,
    pub loading_ms: f64,
    pub generating_ms: f64,
    pub failed: Vec<String>,
}

pub(crate) struct Input {
    key: String,
    resource: String,
    filename: Option<PathBuf>,
    content: u64,
    settings_hash: u64,
    width: i32,
    height: i32,
    samples: Vec<u8>,
    alias: Option<(String, u64, u64)>,
}

pub(crate) enum Request {
    Ready(Arc<SourceEntry>),
    Queued(usize),
    Failed,
}

/// Resolves height sources for one map preparation: memory cache, then disk,
/// then queued generation (upstream `sourceinputs`).
pub(crate) struct Resolver {
    directory: PathBuf,
    options: Options,
    inputs: Vec<Input>,
    pub stats: Stats,
}

fn settings_hash(options: &Options, kind: &str) -> u64 {
    let mut hash = hash_word(FNV_OFFSET, SAMPLING_VERSION);
    hash = hash_word(hash, CACHE_VERSION);
    hash = hash_word(hash, options.max_error.to_bits());
    hash = hash_word(hash, options.max_triangles as u32);
    hash = hash_word(hash, options.hmm_max_tris);
    hash = hash_word(hash, u32::from(options.quality));
    hash = hash_word(hash, options.max_tex_size);
    let hash = hash_bytes(hash, kind.as_bytes());
    match options.algorithm {
        HmmAlgorithm::Upstream | HmmAlgorithm::Simplify => hash,
        HmmAlgorithm::Breaklines => hash_bytes(hash, b"\0breaklines-v2"),
        mode => hash_word(hash_bytes(hash, b"\0structural-v1"), mode as u32),
    }
}

/// Upstream `hmmcachefilename`: keep a readable relative path, otherwise a name
/// hash; the extension stays so brick.png and brick.jpg have distinct caches.
fn cache_filename(directory: &Path, resource: &str, quality: u8, settings_hash: u64) -> PathBuf {
    let resource = resource.replace('\\', "/").to_ascii_lowercase();
    let readable = !resource.is_empty()
        && !resource.contains(':')
        && !resource.starts_with('/')
        && resource.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
        && resource.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/_-.+ ()[]#".contains(&byte));
    let relative = if readable {
        resource
    } else {
        let hash = hash_bytes(FNV_OFFSET, resource.as_bytes());
        format!("names/{:08x}{:08x}", (hash >> 32) as u32, hash as u32)
    };
    const QUALITY_SUFFIX: [&str; 5] = [".sixteenth", ".eighth", ".quarter", ".half", ".high"];
    let suffix = QUALITY_SUFFIX[usize::from(quality).min(4)];
    directory.join(format!("{relative}{suffix}.{:08x}{:08x}.acm", (settings_hash >> 32) as u32, settings_hash as u32))
}

impl Resolver {
    pub(crate) fn new(root: &Path, options: Options) -> Self {
        Self {
            directory: jka_assets::pk3::dinurdojk_cache_directory(root).join("hmm"),
            options,
            inputs: Vec::new(),
            stats: Stats::default(),
        }
    }

    /// Upstream alias lookup in `preparesourcemesh`, keyed by the raw image bytes.
    pub(crate) fn alias(&mut self, resource: &str, kind: &str, raw: &[u8]) -> (Option<Arc<SourceEntry>>, (String, u64, u64)) {
        let key = (resource.to_owned(), settings_hash(&self.options, kind), hash_bytes(FNV_OFFSET, raw));
        let mut cache = lock();
        cache.clock += 1;
        let clock = cache.clock;
        let found = cache.aliases.get(&key).and_then(Weak::upgrade);
        if let Some(entry) = &found {
            if let Some(slot) = cache.entries.values_mut().find(|slot| Arc::ptr_eq(&slot.entry, entry)) {
                slot.last_use = clock;
            }
            self.stats.hits += 1;
            self.stats.memory_hits += 1;
            self.stats.heightmaps.insert(entry.resource.clone());
            self.stats.files.insert(entry.resource.clone(), entry.disk_bytes);
        }
        (found, key)
    }

    /// Upstream `resolvesourcemesh` for already extracted, scaled samples.
    pub(crate) fn request(&mut self, resource: &str, kind: &str, samples: Vec<u8>, width: u32, height: u32, alias: Option<(String, u64, u64)>) -> Request {
        let started = Instant::now();
        let request = self.resolve(resource, kind, samples, width, height, alias);
        self.stats.loading_ms += started.elapsed().as_secs_f64() * 1000.0;
        request
    }

    fn resolve(&mut self, resource: &str, kind: &str, samples: Vec<u8>, width: u32, height: u32, alias: Option<(String, u64, u64)>) -> Request {
        if width == 0 || height == 0 || width > MAX_HEIGHTMAP_DIMENSION || height > MAX_HEIGHTMAP_DIMENSION
            || samples.len() != width as usize * height as usize
        {
            return Request::Failed;
        }
        let settings_hash = settings_hash(&self.options, kind);
        let filename = cache_filename(&self.directory, resource, self.options.quality, settings_hash);
        let key = filename.to_string_lossy().into_owned();
        self.stats.heightmaps.insert(resource.to_owned());
        let mut content = hash_word(hash_word(FNV_OFFSET, width), height);
        content = hash_bytes(content, &samples);

        {
            let mut cache = lock();
            cache.clock += 1;
            let clock = cache.clock;
            if let Some(slot) = cache.entries.get_mut(&key).filter(|slot| slot.entry.content == content) {
                slot.last_use = clock;
                let entry = Arc::clone(&slot.entry);
                if let Some(alias) = alias {
                    cache.aliases.insert(alias, Arc::downgrade(&entry));
                }
                self.stats.hits += 1;
                self.stats.memory_hits += 1;
                self.stats.files.insert(key, entry.disk_bytes);
                return Request::Ready(entry);
            }
        }
        if self.options.max_triangles < 2 {
            println!("[HMM] cache: {resource} needs two triangles for its periodic base tile (budget {})", self.options.max_triangles);
            return Request::Failed;
        }
        let input = Input {
            key,
            resource: resource.to_owned(),
            filename: Some(filename),
            content,
            settings_hash,
            width: width as i32,
            height: height as i32,
            samples,
            alias,
        };
        if let Some((geometry, stopped, bytes)) = load(&input, &self.options) {
            self.stats.hits += 1;
            let entry = Arc::new(SourceEntry::new(input.resource.clone(), content, input.width, input.height, geometry, stopped, bytes));
            self.stats.files.insert(input.key.clone(), bytes);
            insert(input.key, input.alias, &entry);
            return Request::Ready(entry);
        }
        self.stats.misses += 1;
        // A repeated source within this preparation shares one generation job.
        if let Some(index) = self.inputs.iter().position(|queued| queued.key == input.key && queued.content == content) {
            return Request::Queued(index);
        }
        self.inputs.push(input);
        Request::Queued(self.inputs.len() - 1)
    }

    /// Upstream `generateheightmaps`: triangulate queued sources on workers,
    /// save each new mesh and publish it in the memory cache.
    pub(crate) fn generate(&mut self) -> Vec<Option<Arc<SourceEntry>>> {
        if self.inputs.is_empty() {
            return Vec::new();
        }
        let started = Instant::now();
        let inputs = std::mem::take(&mut self.inputs);
        let mut count = if self.options.threads > 0 {
            self.options.threads
        } else {
            std::thread::available_parallelism().map_or(1, usize::from)
        }
        .clamp(1, inputs.len());
        let mut max_scratch = 1_usize;
        for input in &inputs {
            let samples = input.samples.len();
            let sites = samples.min((self.options.max_triangles / 2).max(0) as usize);
            // Account for the nine planar copies and spare capacity in the triangulator's vectors.
            let sample_scratch = if self.options.algorithm.structural() { 64 } else { 16 };
            max_scratch = max_scratch.max(sample_scratch * samples + 2048 * sites);
        }
        count = count.min(((256_usize << 20) / max_scratch).max(1));
        let options = self.options;
        let next = AtomicUsize::new(0);
        let results = inputs.iter().map(|_| Mutex::new(None)).collect::<Vec<_>>();
        let work = || loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(input) = inputs.get(index) else { break };
            let field = Heightfield::from_samples(&input.samples, input.width, input.height);
            let (stopped, geometry) = source::generate_for_algorithm(&field, options.algorithm, options.max_error, options.max_triangles);
            *results[index].lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((stopped, geometry));
        };
        // One-shot map-load fan-out on the persistent rayon pool, limited to
        // upstream's worker count and 256 MiB triangulator scratch.
        rayon::scope(|scope| {
            for _ in 1..count {
                scope.spawn(|_| {
                    crate::thread_activity::label_rayon_worker();
                    work();
                });
            }
            work();
        });
        self.stats.jobs += inputs.len();
        self.stats.generating_ms += started.elapsed().as_secs_f64() * 1000.0;

        inputs
            .into_iter()
            .zip(results)
            .map(|(input, result)| {
                let (stopped, geometry) = result.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)?;
                if geometry.indices.is_empty() || stopped == StopReason::InvalidInput {
                    println!("[HMM] cache: refinement failed for {} ({}x{}, budget {})", input.resource, input.width, input.height, options.max_triangles);
                    self.stats.failed.push(input.resource.clone());
                    return None;
                }
                let bytes = save(&input, &geometry, stopped);
                if bytes == 0 {
                    rverbose!(1, "[HMM] cache: could not save {}", input.filename.as_deref().map_or_else(String::new, |path| path.display().to_string()));
                }
                self.stats.files.insert(input.key.clone(), bytes);
                let entry = Arc::new(SourceEntry::new(input.resource.clone(), input.content, input.width, input.height, geometry, stopped, bytes));
                insert(input.key, input.alias, &entry);
                Some(entry)
            })
            .collect()
    }
}

fn insert(key: String, alias: Option<(String, u64, u64)>, entry: &Arc<SourceEntry>) {
    let mut cache = lock();
    cache.clock += 1;
    let last_use = cache.clock;
    cache.entries.insert(key, Slot { entry: Arc::clone(entry), last_use });
    if let Some(alias) = alias {
        cache.aliases.insert(alias, Arc::downgrade(entry));
    }
}

/// Upstream `prunehmmcache`: evict unreferenced least-recently-used sources
/// above 64 MiB. Called after a preparation released its references.
pub(crate) fn prune() {
    let mut cache = lock();
    let mut memory = cache.entries.values().map(|slot| slot.entry.memory_usage()).sum::<usize>();
    if memory > SOURCE_CACHE_LIMIT {
        let mut evictable = cache
            .entries
            .iter()
            .filter(|(_, slot)| Arc::strong_count(&slot.entry) == 1)
            .map(|(key, slot)| (slot.last_use, key.clone()))
            .collect::<Vec<_>>();
        evictable.sort_unstable();
        for (_, key) in evictable {
            if memory <= SOURCE_CACHE_LIMIT {
                break;
            }
            if let Some(slot) = cache.entries.remove(&key) {
                memory -= slot.entry.memory_usage();
            }
        }
    }
    cache.aliases.retain(|_, entry| entry.strong_count() > 0);
}

/// Resident source meshes, vertices, stored triangles and bytes (`listcache`).
pub(crate) fn resident() -> (usize, usize, usize, usize) {
    let cache = lock();
    cache.entries.values().fold((0, 0, 0, 0), |(meshes, vertices, triangles, bytes), slot| {
        let geometry = &slot.entry.geometry;
        (meshes + 1, vertices + geometry.vertices.len(), triangles + geometry.indices.len() / 3, bytes + slot.entry.memory_usage())
    })
}

/// zlib CRC-32, as upstream `crc32`. Implemented here to avoid a new dependency.
fn crc32(mut crc: u32, bytes: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|n| {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            c
        })
    });
    crc = !crc;
    for &byte in bytes {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn file_size(vertices: usize, indices: usize) -> usize {
    (HEADER_WORDS + 3 * vertices + indices) * 4
}

/// Upstream `loadhmmcache` and `hmmcachepayload` (read).
fn load(input: &Input, options: &Options) -> Option<(SourceMesh, StopReason, usize)> {
    let bytes = std::fs::read(input.filename.as_ref()?).ok()?;
    let word = |index: usize| -> Option<u32> {
        bytes.get(index * 4..index * 4 + 4).map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
    };
    let header = (0..HEADER_WORDS).map(word).collect::<Option<Vec<_>>>()?;
    let pair = |low: u32, high: u32| u64::from(low) | (u64::from(high) << 32);
    let (width, height) = (input.width as u32, input.height as u32);
    let stopped = StopReason::from_word(header[10])?;
    let valid = header[0] == MAGIC
        && header[1] == CACHE_VERSION
        && pair(header[2], header[3]) == input.content
        && pair(header[4], header[5]) == input.settings_hash
        && header[6] == width
        && header[7] == height
        && header[8] >= 4
        && u64::from(header[8]) <= u64::from(width) * u64::from(height) * 9
        && header[9] >= 6
        && u64::from(header[9]) <= (options.max_triangles.max(0) as u64) * 3
        && header[9] % 3 == 0
        && header[8] <= header[9]
        && stopped.valid_for(options.algorithm)
        && header[11] <= 1.0_f32.to_bits();
    if !valid {
        return None;
    }
    let (vertex_count, index_count) = (header[8] as usize, header[9] as usize);
    let size = file_size(vertex_count, index_count);
    if bytes.len() != size {
        return None;
    }
    let checksum = crc32(crc32(0, &bytes[..(HEADER_WORDS - 1) * 4]), &bytes[HEADER_WORDS * 4..]);
    if checksum != header[12] {
        return None;
    }
    let mut geometry = SourceMesh::default();
    geometry.vertices.reserve(vertex_count);
    for vertex in 0..vertex_count {
        let base = HEADER_WORDS + vertex * 3;
        let words = [word(base)?, word(base + 1)?, word(base + 2)?];
        if words[2] > 0x3F80_0000 {
            return None;
        }
        geometry.vertices.push(source::SourceVertex {
            uv: [f32::from_bits(words[0]), f32::from_bits(words[1])],
            height: f32::from_bits(words[2]),
            ..Default::default()
        });
    }
    let first = HEADER_WORDS + vertex_count * 3;
    geometry.indices = (0..index_count).map(|index| word(first + index)).collect::<Option<Vec<_>>>()?;
    if !source::valid_cached_mesh(&mut geometry, input.width, input.height, stopped) {
        return None;
    }
    geometry.remaining_error = f32::from_bits(header[11]);
    Some((geometry, stopped, size))
}

/// Upstream `savehmmcache`: a private staging file on the destination volume,
/// then an atomic replace. Returns the stored size or 0.
fn save(input: &Input, geometry: &SourceMesh, stopped: StopReason) -> usize {
    let Some(destination) = input.filename.as_ref() else { return 0 };
    let Some(parent) = destination.parent() else { return 0 };
    if std::fs::create_dir_all(parent).is_err() {
        return 0;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos() as u64);
    let mut temporary = destination.as_os_str().to_owned();
    temporary.push(format!(".{:08x}{:08x}.{}.tmp", (stamp >> 32) as u32, stamp as u32, std::process::id()));
    let temporary = PathBuf::from(temporary);
    if std::fs::create_dir(&temporary).is_err() {
        return 0;
    }
    let staging = temporary.join("mesh");
    let mut words = vec![
        MAGIC,
        CACHE_VERSION,
        input.content as u32,
        (input.content >> 32) as u32,
        input.settings_hash as u32,
        (input.settings_hash >> 32) as u32,
        input.width as u32,
        input.height as u32,
        geometry.vertices.len() as u32,
        geometry.indices.len() as u32,
        stopped as u32,
        geometry.remaining_error.to_bits(),
        0,
    ];
    for vertex in &geometry.vertices {
        words.extend([vertex.uv[0].to_bits(), vertex.uv[1].to_bits(), vertex.height.to_bits()]);
    }
    words.extend_from_slice(&geometry.indices);
    let mut bytes = words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>();
    let checksum = crc32(crc32(0, &bytes[..(HEADER_WORDS - 1) * 4]), &bytes[HEADER_WORDS * 4..]);
    bytes[(HEADER_WORDS - 1) * 4..HEADER_WORDS * 4].copy_from_slice(&checksum.to_le_bytes());
    let written = std::fs::write(&staging, &bytes).is_ok() && std::fs::rename(&staging, destination).is_ok();
    let _ = std::fs::remove_file(&staging);
    let _ = std::fs::remove_dir(&temporary);
    if written { bytes.len() } else { 0 }
}
