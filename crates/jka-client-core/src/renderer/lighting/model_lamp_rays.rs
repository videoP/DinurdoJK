//! Which parts of each lamp every light grid probe sees.
//!
//! A lamp's strength, colour and faint-light cutoff decide which probes it reaches and how bright it is there, never
//! what stands in between. So the rays are kept per lamp and probe, and a new strength only recomputes the light:
//! new rays go to probes a stronger lamp reaches for the first time. One file per map holds them for every strength.
use super::super::super::direct_bake_cache;
use super::{lightmap_local, Lamps, SIDES};
use crate::renderer::{Arc, Vec3};
use crate::scene;
use rayon::prelude::*;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::hash::Hasher;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Rays past this are traced again when they are needed again.
const MEMORY: usize = 128 << 20;
/// Probes per task.
const CHUNK: usize = 1024;
/// Not traced yet; what a ray lets through is 0..=OPEN.
const UNSEEN: u8 = 255;
const OPEN: f32 = 254.0;

/// One lamp's rays: a row of `width` for each probe, in the order of `lightmap_local::fixture_targets`.
#[derive(Default)]
struct Rays {
    width: usize,
    /// Ascending.
    probes: Vec<u32>,
    seen: Vec<u8>,
}

impl Rays {
    fn bytes(&self) -> usize { self.probes.len() * 4 + self.seen.len() }

    fn row(&self, probe: u32) -> Option<&[u8]> {
        self.probes.binary_search(&probe).ok().map(|at| &self.seen[at * self.width..][..self.width])
    }

    fn push(&mut self, probe: u32, row: &[u8]) {
        self.probes.push(probe);
        self.seen.extend_from_slice(row);
    }

    /// `new`'s rows replace those of the same probes: they started from them.
    fn merged(&self, new: &Self) -> Self {
        let mut out = Self {
            width: new.width, probes: Vec::with_capacity(self.probes.len() + new.probes.len()),
            seen: Vec::with_capacity(self.seen.len() + new.seen.len()),
        };
        let mut old = self.probes.iter().copied().zip(self.seen.chunks_exact(self.width)).peekable();
        for (&probe, row) in new.probes.iter().zip(new.seen.chunks_exact(new.width)) {
            while let Some((before, row)) = old.next_if(|(at, _)| *at < probe) { out.push(before, row); }
            old.next_if(|(at, _)| *at == probe);
            out.push(probe, row);
        }
        for (probe, row) in old { out.push(probe, row); }
        out
    }
}

/// The rays of a map's lamps, by `lamp_key`.
#[derive(Clone, Default)]
pub(super) struct Records {
    /// The geometry and probes they were traced with.
    inputs: Option<u64>,
    lamps: HashMap<u64, Arc<Rays>>,
}

/// All of a lamp that a ray depends on.
fn lamp_key(index: usize, light: &scene::DynamicLight, shape: Option<&scene::LampShape>) -> u64 {
    let mut hash = scene::FoldHasher::default();
    hash.write(format!("{index} {:?} {:?} {:?} {} {shape:?}", light.falloff, light.position, light.emitter_normal,
        light.emitter_two_sided).as_bytes());
    hash.finish()
}

impl Records {
    pub(super) fn new(inputs: Option<u64>) -> Self { Self { inputs, ..Default::default() } }

    pub(super) fn made_with(&self, inputs: Option<u64>) -> bool { inputs.is_some() && self.inputs == inputs }

    fn bytes(&self) -> usize { self.lamps.values().map(|rays| rays.bytes()).sum() }

    /// Byte planes: probe steps, then what the rays let through.
    fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.bytes() + 4 + self.lamps.len() * 16);
        out.extend_from_slice(&(self.lamps.len() as u32).to_le_bytes());
        for (key, rays) in &self.lamps {
            out.extend_from_slice(&key.to_le_bytes());
            out.extend_from_slice(&(rays.width as u32).to_le_bytes());
            out.extend_from_slice(&(rays.probes.len() as u32).to_le_bytes());
            let mut last = 0;
            let steps: Vec<[u8; 4]> = rays.probes.iter()
                .map(|&probe| (probe - std::mem::replace(&mut last, probe)).to_le_bytes()).collect();
            for plane in 0..4 { out.extend(steps.iter().map(|step| step[plane])); }
            out.extend_from_slice(&rays.seen);
        }
        out
    }

    fn decode(inputs: Option<u64>, mut bytes: &[u8]) -> Option<Self> {
        fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
            let (taken, rest) = bytes.split_at_checked(count)?;
            *bytes = rest;
            Some(taken)
        }
        let word = |bytes: &mut &[u8]| Some(u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?) as usize);
        let mut lamps = HashMap::new();
        for _ in 0..word(&mut bytes)? {
            let key = u64::from_le_bytes(take(&mut bytes, 8)?.try_into().ok()?);
            let (width, count) = (word(&mut bytes)?, word(&mut bytes)?);
            if width == 0 { return None; }
            let steps = take(&mut bytes, count.checked_mul(4)?)?;
            let mut last = 0u32;
            let probes = (0..count).map(|i| {
                last = last.checked_add(u32::from_le_bytes(std::array::from_fn(|plane| steps[plane * count + i])))?;
                Some(last)
            }).collect::<Option<Vec<_>>>()?;
            let seen = take(&mut bytes, count.checked_mul(width)?)?.to_vec();
            lamps.insert(key, Arc::new(Rays { width, probes, seen }));
        }
        bytes.is_empty().then_some(Self { inputs, lamps })
    }

    pub(super) fn read(file: &direct_bake_cache::TraceFile, inputs: Option<u64>) -> Option<Self> {
        file.read(|bytes| Self::decode(inputs, bytes))
    }

    pub(super) fn write(&self, file: &direct_bake_cache::TraceFile) { file.write(&self.encode()); }

    /// Lamps that are switched off keep their rays while there is room.
    pub(super) fn make_room(&mut self, lamps: &Lamps) {
        if self.bytes() <= MEMORY / 2 { return; }
        let used: HashSet<u64> = lamps.lights.iter().zip(&lamps.shapes)
            .map(|((index, light), shape)| lamp_key(*index, light, shape.as_ref())).collect();
        self.lamps.retain(|key, _| used.contains(key));
    }

    fn add(&mut self, new: HashMap<u64, Rays>) {
        for (key, rays) in new {
            let rays = match self.lamps.get(&key).filter(|old| old.width == rays.width) {
                Some(old) => old.merged(&rays),
                None => rays,
            };
            self.lamps.insert(key, Arc::new(rays));
        }
    }
}

/// How much of the way from a probe (origin, direction, distance) is open.
pub(super) type Visibility<'a> = &'a (dyn Fn(Vec3, Vec3, f32) -> f32 + Sync);

/// The lamps' light on the six sides of each probe, and how many rays that took; they are added to `records`.
/// None when cancelled, or when rays are missing and there is no `visibility` to trace them with.
pub(super) fn light(
    lamps: &Lamps, probes: &[Option<Vec3>], records: &mut Records, visibility: Option<Visibility<'_>>, cancel: &AtomicBool,
) -> Option<(Vec<[f32; 18]>, usize)> {
    struct Lamp<'a> {
        light: &'a scene::DynamicLight,
        shape: Option<&'a scene::LampShape>,
        low: Vec3,
        high: Vec3,
        key: u64,
        width: usize,
        known: Option<&'a Rays>,
    }
    let mut targets = Vec::new();
    let all: Vec<Lamp> = lamps.lights.iter().zip(&lamps.shapes).map(|((index, light), shape)| {
        let shape = shape.as_ref();
        let (low, high) = if lamps.cutoff { lightmap_local::gpu_fixture_bounds(light, shape) }
            else { lightmap_local::fixture_bounds(light, shape) };
        lightmap_local::fixture_targets(light, shape, Vec3::ZERO, &mut targets);
        let (key, width) = (lamp_key(*index, light, shape), targets.len());
        let known = records.lamps.get(&key).filter(|rays| rays.width == width).map(|rays| &**rays);
        Lamp { light, shape, low, high, key, width, known }
    }).collect();
    let kept = AtomicUsize::new(records.bytes());
    let traced = AtomicUsize::new(0);
    let mut sides = vec![[0.0f32; 18]; probes.len()];
    let new: Vec<Vec<(usize, Rays)>> = sides.par_chunks_mut(CHUNK).zip(probes.par_chunks(CHUNK)).enumerate().map_init(
        || (Vec::<Vec3>::new(), Vec::<u8>::new()),
        |(targets, row), (chunk, (sides, probes))| {
            let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            for origin in probes.iter().flatten() { (low, high) = (low.min(*origin), high.max(*origin)); }
            let mut new = Vec::new();
            for (at, lamp) in all.iter().enumerate() {
                if !(low.cmple(lamp.high).all() && high.cmpge(lamp.low).all()) { continue; }
                if cancel.load(Ordering::Relaxed) { return None; }
                let mut rays = Rays { width: lamp.width, ..Default::default() };
                for (offset, origin) in probes.iter().enumerate() {
                    let Some(origin) = *origin else { continue; };
                    if !(origin.cmpge(lamp.low).all() && origin.cmple(lamp.high).all()) { continue; }
                    let probe = (chunk * CHUNK + offset) as u32;
                    row.clear();
                    match lamp.known.and_then(|known| known.row(probe)) {
                        Some(known) => row.extend_from_slice(known),
                        None => row.resize(lamp.width, UNSEEN),
                    }
                    lightmap_local::fixture_targets(lamp.light, lamp.shape, origin, targets);
                    let seen = Cell::from_mut(row.as_mut_slice()).as_slice_of_cells();
                    let (fresh, missing) = (Cell::new(0usize), Cell::new(false));
                    // The six sides ask for the same rays.
                    let through = |target: Vec3| {
                        let slot = targets.iter().position(|at| *at == target).map(|at| &seen[at]);
                        if let Some(part) = slot.map(Cell::get).filter(|&part| part != UNSEEN) { return f32::from(part) / OPEN; }
                        let Some(visibility) = visibility else { missing.set(true); return 0.0; };
                        let delta = target - origin;
                        let part = (visibility(origin, delta.normalize_or_zero(), delta.length()).clamp(0.0, 1.0) * OPEN).round();
                        if let Some(slot) = slot { slot.set(part as u8); }
                        fresh.set(fresh.get() + 1);
                        part / OPEN
                    };
                    for (side, normal) in SIDES.into_iter().enumerate() {
                        let whole = lightmap_local::fixture_unoccluded(lamp.light, lamp.shape, origin, normal);
                        let weight = if lamps.cutoff { lightmap_local::gpu_cutoff_weight(lamp.light, whole) } else { 1.0 };
                        if whole <= 0.0 || weight <= 0.0 { continue; }
                        let (_, part) = lightmap_local::fixture_irradiance(lamp.light, lamp.shape, origin, normal, 0, &through);
                        for c in 0..3 { sides[offset][side * 3 + c] += part * weight * lamp.light.color[c]; }
                    }
                    if missing.get() { return None; }
                    if fresh.get() != 0 {
                        traced.fetch_add(fresh.get(), Ordering::Relaxed);
                        rays.push(probe, row);
                    }
                }
                let bytes = rays.bytes();
                if bytes != 0 && kept.fetch_add(bytes, Ordering::Relaxed) + bytes <= MEMORY { new.push((at, rays)); }
            }
            Some(new)
        },
    ).collect::<Option<_>>()?;
    let mut added: HashMap<u64, Rays> = HashMap::new();
    // The chunks are in the probes' order.
    for (at, mut rays) in new.into_iter().flatten() {
        let all = added.entry(all[at].key).or_insert_with(|| Rays { width: rays.width, ..Default::default() });
        all.probes.append(&mut rays.probes);
        all.seen.append(&mut rays.seen);
    }
    records.add(added);
    Some((sides, traced.into_inner()))
}
