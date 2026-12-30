//! Finds a model material's bind group by the addresses of its `TextureData`.
use super::slots::SlotKey;
use crate::renderer::{Arc, TextureData};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Weak;

/// Colour map, normal map, `_rmo`; 0 = none.
type Addresses = [usize; 3];

struct CachedKey {
    key: SlotKey,
    binding_id: u64,
    /// A `Weak` keeps each address from being reused while this entry exists,
    /// so a hit is always the same image. It does not keep the pixels in RAM.
    sources: [Option<Weak<TextureData>>; 3],
}

/// Kept across frames. Every entry names a record in
/// `DynamicModelRenderer::textures`: whoever drops records there calls `clear`.
/// `prune` drops entries whose images are gone.
#[derive(Default)]
pub(in crate::renderer) struct TextureKeyCache {
    entries: FastMap<Addresses, CachedKey>,
}

impl TextureKeyCache {
    fn addresses(maps: [Option<&Arc<TextureData>>; 3]) -> Addresses {
        maps.map(|map| map.map_or(0, |map| Arc::as_ptr(map) as usize))
    }

    /// The texture key and its `binding_id`.
    pub(in crate::renderer) fn get(&self, maps: [Option<&Arc<TextureData>>; 3]) -> Option<(SlotKey, u64)> {
        self.entries.get(&Self::addresses(maps)).map(|entry| (entry.key.clone(), entry.binding_id))
    }

    pub(in crate::renderer) fn insert(&mut self, maps: [Option<&Arc<TextureData>>; 3], key: SlotKey, binding_id: u64) {
        let sources = maps.map(|map| map.map(Arc::downgrade));
        self.entries.insert(Self::addresses(maps), CachedKey { key, binding_id, sources });
    }

    pub(in crate::renderer) fn prune(&mut self) {
        self.entries.retain(|_, entry| entry.sources.iter().flatten().all(|source| source.strong_count() != 0));
    }

    pub(in crate::renderer) fn clear(&mut self) { self.entries.clear(); }
}

/// For small keys made of addresses and ids, looked up for every model surface.
pub(in crate::renderer) type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;

/// Multiply-rotate hash; the standard hasher costs more than the lookup.
#[derive(Default)]
pub(in crate::renderer) struct FastHasher(u64);

impl Hasher for FastHasher {
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }
    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_usize(&mut self, word: usize) { self.write_u64(word as u64); }
    fn finish(&self) -> u64 {
        (self.0 ^ (self.0 >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(26)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_separate_every_map_and_are_pruned_with_their_images() {
        let [base, normal] = [(); 2].map(|()| Arc::new(crate::materials::missing_texture_data()));
        let mut cache = TextureKeyCache::default();
        cache.insert([Some(&base), None, None], "base".into(), 1);
        cache.insert([Some(&base), Some(&normal), None], "base+normal".into(), 2);
        assert_eq!(cache.get([Some(&base), None, None]), Some(("base".into(), 1)));
        assert_eq!(cache.get([Some(&base), Some(&normal), None]), Some(("base+normal".into(), 2)));
        assert_eq!(cache.get([Some(&base), None, Some(&normal)]), None);
        drop(normal);
        cache.prune();
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.get([Some(&base), None, None]).is_some());
    }
}
