//! Small process-local cache of already remapped and validated capsule SPIR-V.
//! No device handles, pipeline objects, new disk keys or shader permutations.
//! Call under the existing per-digest disk lock; never hold this lock over a
//! compiler call, validator or device API. World slot-cache semantics remain
//! separate (a slot may be overwritten by a different source revision).
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Key {
    // Already covers exact source, defines, compiler version/profile/flags,
    // entry and stage. The disk record is LOGICAL, so its digest alone is not
    // sufficient for a cached PHYSICAL remap/validation result.
    pub digest: [u8; 32],
    pub groups: Vec<Vec<u32>>,
    pub bridge: bool,
    pub workgroup: (u32, u32, u32),
}

#[derive(Default)]
struct Cache {
    entries: VecDeque<(Key, Vec<u32>)>,
    bytes: usize,
    hits: u64,
    misses: u64,
    disk_hits: u64,
    compile_attempts: u64,
    evictions: u64,
}

impl Cache {
    fn get(&mut self, key: &Key) -> Option<Vec<u32>> {
        let Some(index) = self.entries.iter().position(|(k, _)| k == key) else {
            self.misses += 1;
            return None;
        };
        let entry = self.entries.remove(index).expect("known cache entry");
        let words = entry.1.clone();
        self.entries.push_back(entry);
        self.hits += 1;
        Some(words)
    }

    fn insert(&mut self, key: Key, words: &[u32], max_bytes: usize, max_entries: usize) {
        let bytes = words.len().saturating_mul(std::mem::size_of::<u32>());
        if bytes > max_bytes || max_entries == 0 { return; }
        if let Some(index) = self.entries.iter().position(|(k, _)| k == &key) {
            let old = self.entries.remove(index).expect("known cache entry");
            self.bytes -= old.1.len() * 4;
        }
        while self.entries.len() >= max_entries || self.bytes.saturating_add(bytes) > max_bytes {
            let old = self.entries.pop_front().expect("bounded cache is nonempty");
            self.bytes -= old.1.len() * 4;
            self.evictions += 1;
        }
        self.entries.push_back((key, words.to_vec()));
        self.bytes += bytes;
    }
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("DJK_SLANG_STAGE_RAM_CACHE").as_deref() != Ok("0"))
}

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache::default())).lock().unwrap_or_else(|p| p.into_inner())
}

pub(super) fn get(key: &Key) -> Option<Vec<u32>> {
    if !enabled() { return None; }
    cache().get(key)
}

pub(super) fn insert(key: Key, words: &[u32]) {
    if enabled() { cache().insert(key, words, MAX_BYTES, MAX_ENTRIES); }
}

// Count disk/compile work in both A/B modes. A compile attempt is counted even
// if Slang or validation rejects it. RAM hits do not increment disk hits.
pub(super) fn record_disk_hit() { cache().disk_hits += 1; }
pub(super) fn record_compile() { cache().compile_attempts += 1; }

pub(super) fn report() -> String {
    let c = cache();
    format!("enabled={} hits={} misses={} disk_hits={} compile_attempts={} evictions={} entries={} payload_bytes={}",
        enabled(), c.hits, c.misses, c.disk_hits, c.compile_attempts, c.evictions, c.entries.len(), c.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(n: u8) -> Key {
        Key { digest: [n; 32], groups: vec![vec![0, 2], vec![], vec![4]], bridge: false, workgroup: (1,1,1) }
    }
    #[test]
    fn exact_identity_includes_layout_backend_and_workgroup() {
        let mut c = Cache::default();
        let k = key(1);
        c.insert(k.clone(), &[1,2], 32, 8);
        let mut different = k.clone(); different.groups[0] = vec![0,1,2];
        assert_eq!(c.get(&different), None);
        different = k.clone(); different.groups.remove(1);
        assert_eq!(c.get(&different), None);
        different = k.clone(); different.bridge = true;
        assert_eq!(c.get(&different), None);
        different = k.clone(); different.workgroup = (8,8,1);
        assert_eq!(c.get(&different), None);
        assert_eq!(c.get(&key(2)), None);
        assert_eq!(c.get(&k), Some(vec![1,2]));
    }
    #[test]
    fn lru_and_payload_limit_and_oversize() {
        let mut c = Cache::default();
        c.insert(key(1), &[1,2], 16, 2);
        c.insert(key(2), &[3,4], 16, 2);
        assert_eq!(c.get(&key(1)), Some(vec![1,2]));
        c.insert(key(3), &[5,6], 16, 2);
        assert!(c.get(&key(2)).is_none());
        assert_eq!(c.bytes, 16);
        assert_eq!(c.evictions, 1);
        c.insert(key(4), &[0;5], 16, 2);
        assert!(c.get(&key(4)).is_none());
        assert_eq!(c.bytes, 16);
        c.insert(key(1), &[7], 16, 2);
        assert_eq!(c.bytes, 12);
        assert_eq!(c.get(&key(1)), Some(vec![7]));
        c.insert(key(5), &[9], 16, 2);
        assert!(c.get(&key(3)).is_none());
        assert_eq!(c.entries.len(), 2);
    }
}
