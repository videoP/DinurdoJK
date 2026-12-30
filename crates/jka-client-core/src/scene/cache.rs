//! Cache.
use crate::scene::{
    Arc, DrawBatch, GpuVertex, Path, PathBuf, Pod, STATIC_BSP_AO_CACHE_VERSION,
};
use jka_assets::pk3::dinurdojk_cache_directory;

/// Images whose texels CPU sun work reads after upload: lightmap_sun traces
/// and original_sun masks sample alpha-tested and translucent casters plus
/// alphaShadow/lightFilter shadow images (also hashed by sun_bake). Remap
/// installs rebuild sun geometry from the restart cache's original table.
pub fn sun_caster_texture_mask<'a>(
    texture_count: usize,
    batches: impl IntoIterator<Item = &'a DrawBatch>,
) -> Vec<bool> {
    let mut needed = vec![false; texture_count];
    let mut mark = |index: Option<usize>| {
        if let Some(slot) = index.and_then(|index| needed.get_mut(index)) { *slot = true; }
    };
    for batch in batches {
        if batch.alpha_cutoff != 0.0 || batch.pipeline.class == super::DrawClass::Transparent {
            mark(batch.texture);
        }
        if batch.alpha_shadow || batch.light_filter {
            mark(batch.baked_shadow_texture);
        }
    }
    needed
}

impl super::PreparedMap {
    /// Restart-cache only: drop CPU pixels of plain decoded material images,
    /// which after upload live on the GPU and are reproducible from their
    /// provider (`restore_released_pixels`). Kept: images without a content
    /// hash (generated, shader-policy variants, sub-BSP/remap suffixes),
    /// videos, FP16 images and sun casters. Returns the bytes released.
    pub fn release_reloadable_pixels(&mut self) -> usize {
        let mut keep = sun_caster_texture_mask(self.textures.len(),
            self.batches.iter().chain(&self.pvs_batches).chain(&self.inline_batches));
        for video in &self.videos {
            if let Some(slot) = keep.get_mut(video.texture) { *slot = true; }
        }
        let releasable: Vec<usize> = self.textures.iter().enumerate()
            .filter(|&(index, image)| !keep[index]
                && self.texture_hashes.get(index).is_some_and(|&hash| hash != 0)
                && image.source.is_some() && image.rgba16f.is_none() && !image.rgba.is_empty())
            .map(|(index, _)| index)
            .collect();
        if releasable.is_empty() { return 0; }
        let empty = crate::materials::SharedPixels::<u8>::default();
        let textures = Arc::make_mut(&mut self.textures);
        releasable.into_iter().map(|index| {
            let image = &mut textures[index];
            let bytes = image.rgba.capacity();
            image.rgba = empty.clone();
            bytes
        }).sum()
    }

    fn released_pixel_indices(&self) -> Vec<usize> {
        (0..self.textures.len()).filter(|&index| self.pixels_released(index)).collect()
    }

    /// Whether `release_reloadable_pixels` emptied this image.
    pub fn pixels_released(&self, index: usize) -> bool {
        self.textures.get(index).is_some_and(|image| image.rgba.is_empty() && image.rgba16f.is_none()
            && image.width > 0 && image.height > 0 && image.source.is_some())
            && self.texture_hashes.get(index).is_some_and(|&hash| hash != 0)
    }

    /// A released image with its pixels decoded again. This map stays as it is.
    pub fn reload_released_texture(&self, index: usize, assets: &mut jka_assets::pk3::AssetSearchPath)
        -> Result<crate::materials::TextureData, String> {
        let hash = self.texture_hashes.get(index).copied().unwrap_or(0);
        crate::materials::reload_released_texture(assets, &self.textures[index], hash)
    }

    pub fn has_released_pixels(&self) -> bool {
        !self.released_pixel_indices().is_empty()
    }

    /// Re-decode every image `release_reloadable_pixels` emptied, in parallel,
    /// before this map is uploaded again. Fails if any provider changed.
    pub fn restore_released_pixels(&mut self, root: &Path, game: Option<&Path>) -> Result<usize, String> {
        use rayon::prelude::*;
        let missing = self.released_pixel_indices();
        if missing.is_empty() { return Ok(0); }
        let assets = jka_assets::pk3::AssetSearchPath::open_game(root, game)
            .map_err(|error| error.to_string())?;
        let restored = missing.par_iter()
            .map_init(|| assets.fork(), |assets, &index| {
                self.reload_released_texture(index, assets).map(|image| (index, image))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let count = restored.len();
        let textures = Arc::make_mut(&mut self.textures);
        for (index, image) in restored { textures[index] = image; }
        Ok(count)
    }

    /// Last resort when a provider changed under a released image: show the
    /// visible missing-texture checker rather than upload an empty buffer.
    pub fn placeholder_released_pixels(&mut self) {
        let missing = self.released_pixel_indices();
        if missing.is_empty() { return; }
        let textures = Arc::make_mut(&mut self.textures);
        for index in missing {
            let image = &mut textures[index];
            *image = crate::materials::TextureData {
                label: std::mem::take(&mut image.label),
                source: image.source.take(),
                clamp: image.clamp,
                srgb: image.srgb,
                ..crate::materials::missing_texture_data()
            };
        }
    }

    pub fn intern_images(&mut self) {
        for images in [&mut self.textures, &mut self.lightmaps, &mut self.deluxemaps] {
            for image in Arc::make_mut(images) { image.intern_pixels(); }
        }
    }
    /// Intern identical decoded images across independent demos. Lighting and
    /// remap edits still detach through Arc::make_mut.
    pub fn share_immutable_images_from(&mut self, previous: &Self) {
        self.intern_images();
        fn share(images: &mut Arc<Vec<super::TextureData>>, old: &Arc<Vec<super::TextureData>>) {
            if Arc::ptr_eq(images, old) { return; }
            if images.len() == old.len() && images.iter().zip(old.iter()).all(|(a, b)|
                a.label == b.label && a.source == b.source && a.width == b.width && a.height == b.height
                && a.mip_level_count == b.mip_level_count && a.clamp == b.clamp && a.srgb == b.srgb
                && a.rgba == b.rgba && a.rgba16f == b.rgba16f)
            { *images = Arc::clone(old); }
        }
        share(&mut self.textures, &previous.textures);
        share(&mut self.lightmaps, &previous.lightmaps);
        share(&mut self.deluxemaps, &previous.deluxemaps);
    }
}

#[derive(Debug, Clone)]
pub struct StaticBspAoCacheInfo {
    /// BSP AO output directory (may be further partitioned by geometry variant).
    pub directory: PathBuf,
    /// Independent relighting directory; never infer it from the AO path.
    pub relighting_directory: PathBuf,
    pub map_name: String,
    pub map_hash: u64,
    pub version: u32,
}

pub(in crate::scene) fn map_content_hash(bytes: &[u8]) -> u64 {
    // Deterministic FNV-1a: unlike DefaultHasher this remains stable across runs.
    let mut hash = 0xcbf29ce484222325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Fingerprints of the option-dependent stage inputs a prepared map was built
/// from. A later preparation of the same map compares its own inputs against
/// these and, on a match, copies the finished result out of the previous map
/// (the app's restart cache) instead of recomputing it. A hit is therefore
/// bit-identical to a rebuild; a changed input recomputes only that stage.
#[derive(Debug, Clone, Copy, Default)]
pub struct PrepStageKeys {
    pub grass: Option<u64>,
    pub portal: Option<u64>,
}

/// Input fingerprint for a reusable stage. `DefaultHasher::new()` is
/// deterministic within a process, which is all an in-memory comparison needs.
pub(in crate::scene) struct StageFingerprint(FoldHasher);

/// 64-bit multiply-fold hasher (wyhash style): one 128-bit multiply per eight
/// bytes. Fingerprints only ever compare against another fingerprint made by
/// this process, so speed matters and stability across builds does not; SipHash
/// was the bulk of the time spent keying stages over millions of vertices.
#[derive(Default)]
pub struct FoldHasher {
    pub(in crate::scene) state: u64,
    pub(in crate::scene) length: u64,
}

impl FoldHasher {
    pub(in crate::scene) const K1: u64 = 0x9e37_79b9_7f4a_7c15;
    pub(in crate::scene) const K2: u64 = 0xd6e8_feb8_6659_fd93;

    #[inline]
    pub(in crate::scene) fn round(&mut self, word: u64) {
        let product = u128::from(self.state ^ word ^ Self::K1) * u128::from(Self::K2);
        self.state = (product as u64) ^ ((product >> 64) as u64);
    }
}

impl std::hash::Hasher for FoldHasher {
    fn write(&mut self, bytes: &[u8]) {
        self.length = self.length.wrapping_add(bytes.len() as u64);
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.round(u64::from_le_bytes(
                chunk.try_into().expect("chunk of eight"),
            ));
        }
        let tail = chunks.remainder();
        if !tail.is_empty() {
            let mut padded = [0_u8; 8];
            padded[..tail.len()].copy_from_slice(tail);
            // The tail length keeps "ab" and "ab\0" apart.
            self.round(u64::from_le_bytes(padded) ^ ((tail.len() as u64) << 59));
        }
    }

    fn finish(&self) -> u64 {
        let product = u128::from(self.state ^ self.length) * u128::from(Self::K2);
        (product as u64) ^ ((product >> 64) as u64)
    }
}

impl StageFingerprint {
    pub(in crate::scene) fn new(stage: &str) -> Self {
        use std::hash::Hasher;
        let mut hasher = FoldHasher::default();
        hasher.write(stage.as_bytes());
        Self(hasher)
    }

    /// Hash draw batches. Their `Debug` text is cheap except for the PVS
    /// signature (dozens of words per batch), so each signature is set aside,
    /// hashed as raw bytes, and put back.
    pub(in crate::scene) fn draw_batches(&mut self, batches: &mut [DrawBatch]) -> &mut Self {
        use rayon::prelude::*;
        // Formatting tens of thousands of pieces is the slow part: hash each on
        // its own, then hash the hashes in order.
        let hashes = batches
            .par_iter_mut()
            .with_min_len(64)
            .map(|batch| {
                crate::thread_activity::label_rayon_worker();
                let mut hasher = StageFingerprint(FoldHasher::default());
                let signature = std::mem::replace(&mut batch.pvs_signature, Vec::new().into());
                hasher.debug(&*batch).pod(&signature);
                batch.pvs_signature = signature;
                hasher.finish()
            })
            .collect::<Vec<_>>();
        self.pod(&hashes)
    }

    /// Hash vertex positions only, in blocks so the hasher sees large writes.
    pub(in crate::scene) fn positions(&mut self, vertices: &[GpuVertex]) -> &mut Self {
        let mut block = [[0.0_f32; 3]; 512];
        for chunk in vertices.chunks(block.len()) {
            for (slot, vertex) in block.iter_mut().zip(chunk) {
                *slot = vertex.position;
            }
            self.pod(&block[..chunk.len()]);
        }
        self
    }

    pub(in crate::scene) fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        use std::hash::Hasher;
        self.0.write_usize(bytes.len());
        self.0.write(bytes);
        self
    }

    pub(in crate::scene) fn pod<T: Pod>(&mut self, values: &[T]) -> &mut Self {
        self.bytes(bytemuck::cast_slice(values))
    }

    /// Hash a value through its `Debug` text without allocating it.
    pub(in crate::scene) fn debug<T: std::fmt::Debug + ?Sized>(&mut self, value: &T) -> &mut Self {
        use std::fmt::Write;
        let _ = write!(self, "{value:?}");
        self
    }

    pub(in crate::scene) fn finish(&self) -> u64 {
        use std::hash::Hasher;
        self.0.finish()
    }
}

impl std::fmt::Write for StageFingerprint {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        use std::hash::Hasher;
        self.0.write(text.as_bytes());
        Ok(())
    }
}

pub(in crate::scene) fn static_bsp_ao_cache_info(
    root: &Path,
    _game: Option<&Path>,
    name: &str,
    map_hash: u64,
) -> StaticBspAoCacheInfo {
    let cache_root = dinurdojk_cache_directory(root);
    StaticBspAoCacheInfo {
        directory: cache_root.join("ao").join("bsp"),
        relighting_directory: cache_root.join("relighting"),
        map_name: name.to_string(),
        map_hash,
        version: STATIC_BSP_AO_CACHE_VERSION,
    }
}
