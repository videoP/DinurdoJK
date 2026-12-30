//! Resident GPU records found by slot number. A mesh is looked up by the number of its
//! `MeshKey`, a texture by name; draws carry the resulting `SlotKey`.
use super::texture_keys::FastMap;
use crate::renderer::{Arc, MeshKey};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// A record's name and its slot in the `SlotMap` that issued the key.
#[derive(Clone, Debug)]
pub(in crate::renderer) struct SlotKey {
    name: Arc<str>,
    slot: u32,
}

impl std::ops::Deref for SlotKey {
    type Target = str;
    fn deref(&self) -> &str { &self.name }
}

// The name is the identity, so sorting, hashing and batching do not depend on slots.
impl PartialEq for SlotKey {
    fn eq(&self, other: &Self) -> bool { self.name == other.name }
}
impl Eq for SlotKey {}
impl Hash for SlotKey {
    fn hash<H: Hasher>(&self, state: &mut H) { self.name.hash(state); }
}

/// A key no map issued, for tests that only compare names.
#[cfg(test)]
impl From<&str> for SlotKey {
    fn from(name: &str) -> Self { Self { name: name.into(), slot: u32::MAX } }
}
#[cfg(test)]
impl From<String> for SlotKey {
    fn from(name: String) -> Self { name.as_str().into() }
}

/// `SlotMap::numbers` starts over beyond this; a forgotten number costs one lookup by name.
const MAX_NUMBERS: usize = 16 * 1024;

pub(in crate::renderer) struct SlotMap<T> {
    index: HashMap<Arc<str>, u32>,
    /// The slots of the `MeshKey` numbers seen so far. Only occupied slots.
    numbers: FastMap<u64, u32>,
    slots: Vec<Option<(Arc<str>, T)>>,
    free: Vec<u32>,
}

impl<T> Default for SlotMap<T> {
    fn default() -> Self { Self { index: HashMap::new(), numbers: FastMap::default(), slots: Vec::new(), free: Vec::new() } }
}

impl<T> SlotMap<T> {
    /// The key of a resident record. Hashes the name.
    pub(in crate::renderer) fn find(&self, name: &str) -> Option<SlotKey> {
        self.index.get_key_value(name).map(|(name, &slot)| SlotKey { name: Arc::clone(name), slot })
    }

    /// `find` by number. Hashes the name only for a number it has not seen.
    pub(in crate::renderer) fn find_mesh(&mut self, key: &MeshKey) -> Option<SlotKey> {
        let slot = match self.numbers.get(&key.number()) {
            Some(&slot) => slot,
            None => {
                let slot = *self.index.get(key.name())?;
                if self.numbers.len() >= MAX_NUMBERS { self.numbers.clear(); }
                self.numbers.insert(key.number(), slot);
                slot
            }
        };
        self.slots[slot as usize].as_ref().map(|(name, _)| SlotKey { name: Arc::clone(name), slot })
    }

    pub(in crate::renderer) fn get_mesh(&self, key: &MeshKey) -> Option<&T> {
        let slot = *self.numbers.get(&key.number()).or_else(|| self.index.get(key.name()))?;
        self.slots[slot as usize].as_ref().map(|(_, value)| value)
    }

    pub(in crate::renderer) fn get_by_name(&self, name: &str) -> Option<&T> {
        self.slots[*self.index.get(name)? as usize].as_ref().map(|(_, value)| value)
    }

    /// None once the record is gone, also when its slot holds another one.
    pub(in crate::renderer) fn get(&self, key: &SlotKey) -> Option<&T> {
        self.slots.get(key.slot as usize)?.as_ref()
            .filter(|(name, _)| Arc::ptr_eq(name, &key.name)).map(|(_, value)| value)
    }

    pub(in crate::renderer) fn get_mut(&mut self, key: &SlotKey) -> Option<&mut T> {
        self.slots.get_mut(key.slot as usize)?.as_mut()
            .filter(|(name, _)| Arc::ptr_eq(name, &key.name)).map(|(_, value)| value)
    }

    /// Adds a record, or replaces the one with this name; keys to that one stop resolving.
    pub(in crate::renderer) fn insert(&mut self, name: Arc<str>, value: T) -> SlotKey {
        if let Some(slot) = self.index.remove(&name) {
            self.slots[slot as usize] = None;
            self.free.push(slot);
            self.numbers.retain(|_, numbered| *numbered != slot);
        }
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slots.push(None);
            (self.slots.len() - 1) as u32
        });
        self.slots[slot as usize] = Some((Arc::clone(&name), value));
        self.index.insert(Arc::clone(&name), slot);
        SlotKey { name, slot }
    }

    pub(in crate::renderer) fn retain(&mut self, mut keep: impl FnMut(&str, &mut T) -> bool) {
        for (slot, entry) in self.slots.iter_mut().enumerate() {
            if entry.as_mut().is_some_and(|(name, value)| !keep(name, value)) {
                if let Some((name, _)) = entry.take() { self.index.remove(&name); }
                self.free.push(slot as u32);
            }
        }
        let slots = &self.slots;
        self.numbers.retain(|_, slot| slots[*slot as usize].is_some());
    }

    pub(in crate::renderer) fn values(&self) -> impl Iterator<Item = &T> {
        self.slots.iter().flatten().map(|(_, value)| value)
    }

    pub(in crate::renderer) fn clear(&mut self) {
        self.index.clear();
        self.numbers.clear();
        self.slots.clear();
        self.free.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_keys_never_reach_a_reused_slot() {
        let mut map = SlotMap::default();
        let a = map.insert(Arc::from("a"), 1);
        let b = map.insert(Arc::from("b"), 2);
        assert_eq!((map.get(&a), map.get(&b), map.get_by_name("b")), (Some(&1), Some(&2), Some(&2)));
        assert_eq!(map.find("a"), Some(a.clone()));
        map.retain(|name, _| name != "a");
        let c = map.insert(Arc::from("c"), 3);
        assert_eq!(c.slot, a.slot);
        assert_eq!((map.get(&a), map.get(&c), map.find("a")), (None, Some(&3), None));
        map.clear();
        assert_eq!(map.get(&b), None);
        assert_eq!(map.insert(Arc::from("b"), 4).slot, 0);
        assert_eq!((map.get(&b), map.get(&c)), (None, None));
        assert_eq!(map.values().copied().collect::<Vec<_>>(), [4]);
    }

    #[test]
    fn mesh_numbers_follow_the_name() {
        let mut map = SlotMap::default();
        let (a, reloaded, cut) = (MeshKey::new("a"), MeshKey::new("a"), MeshKey::new("cut"));
        assert_eq!((a == reloaded, a == cut, map.find_mesh(&a)), (true, false, None));
        let slot = map.insert(Arc::clone(a.name()), 1);
        assert_eq!((map.find_mesh(&a), map.find_mesh(&reloaded)), (Some(slot.clone()), Some(slot.clone())));
        map.retain(|_, _| false);
        assert_eq!(map.insert(Arc::clone(cut.name()), 2).slot, slot.slot);
        assert_eq!((map.find_mesh(&a), map.get_mesh(&reloaded), map.get_mesh(&cut)), (None, None, Some(&2)));
        assert!(map.find_mesh(&cut).is_some());
        map.insert(Arc::clone(cut.name()), 3);
        assert_eq!(map.get_mesh(&cut), Some(&3));
        map.clear();
        assert_eq!((map.find_mesh(&cut), map.get_mesh(&cut)), (None, None));
    }
}
