//! Reusable per-lamp visibility for the path-traced lamp bake (method 3).
//!
//! Rays decide only how much of a lamp a receiver sees. Its strength, colour,
//! envelope and faint-light cutoff are analytic, so they are applied when a
//! traced lamp is composed. One disk record per lamp and lightmap page therefore
//! serves every strength step, and grows by the luxels a stronger step reaches.
//!
//! Lamps trace as their `trace_source`: the highest strength step, no cutoff.
//! Each stored value depends only on that lamp and its own luxel, never on the
//! other lamps or on the shared fine-detail budget. Fresh values pass through the
//! same quantization as stored ones, so a cached bake equals a cold one.
use super::{adaptive_sun, adaptive_sun_work, aa_offset, continuous_neighbors, direct_bake_cache, direct_edge_indices,
    local_sparse_gutters, subluxel_receiver_owned, Geometry, HashMap, Key, LocalReceiverIndex, StaticAoTexelSample, Vec3};
use super::super::{cached_world_layout::resolved_aa_grid, lightmap_local as local};
use crate::renderer::{static_ao::adaptive_density::refine_edge, StaticAoLightmapTriangle};
use rayon::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// Lamps prepared together: disk reads run in parallel and small lamps share a
/// GPU submission. Bounds the traces held in memory at once.
const GROUP: usize = 16;
/// Receivers per submission and the cells whose 16 first samples fill one.
const BATCH: usize = super::direct_gpu::PATH_RECEIVER_BATCH;
const CELLS: usize = BATCH / PILOT;
const PILOT: usize = 16;
/// 4x4 first samples followed by the 8x8 refined ones of a fine cell.
const SLOTS: usize = PILOT + 64;
/// Relative and absolute contrast that refines a fine cell.
const CONTRAST: f32 = 0.015625;

#[derive(Clone, Debug, PartialEq)]
struct Cell {
    index: u32,
    /// Refinement threshold and chart triangle this cell was traced with. Both
    /// follow from neighbouring luxels, which a stronger lamp can extend.
    tag: u32,
    /// Brightest sample. The rest are 1/255 steps of it, well below `CONTRAST`.
    scale: f32,
    values: [u8; 64],
}
impl Cell {
    fn new(index: usize, tag: u32, fine: &[f32; 64]) -> Self {
        let scale = fine.iter().copied().fold(0.0f32, f32::max);
        let values = fine.map(|v| if scale > 0.0 { (v / scale * 255.0).round() as u8 } else { 0 });
        Self { index: index as u32, tag, scale, values }
    }
    fn average(&self) -> f32 {
        self.values.iter().map(|&v| u32::from(v)).sum::<u32>() as f32 * self.scale / (255.0 * 64.0)
    }
}

#[derive(Default, Debug, PartialEq)]
struct Record {
    /// Visible share at the luxel centre.
    centers: Vec<(u32, u16)>,
    /// Edge luxels without retained detail: share of the unshadowed centre.
    averages: Vec<(u32, f32)>,
    cells: Vec<Cell>,
}

/// Replace or insert; both sides are sorted by luxel.
fn merge<T>(old: &mut Vec<T>, new: Vec<T>, key: impl Fn(&T) -> u32) {
    if new.is_empty() { return; }
    let mut out = Vec::with_capacity(old.len() + new.len());
    let mut kept = std::mem::take(old).into_iter().peekable();
    for value in new {
        while let Some(v) = kept.next_if(|v| key(v) < key(&value)) { out.push(v); }
        kept.next_if(|v| key(v) == key(&value));
        out.push(value);
    }
    out.extend(kept);
    *old = out;
}

impl Record {
    /// Byte planes: neighbouring luxels differ mostly in their low bytes.
    fn encode(&self) -> Vec<u8> {
        fn planes<const N: usize>(out: &mut Vec<u8>, values: impl Iterator<Item = [u8; N]> + Clone) {
            for byte in 0..N { out.extend(values.clone().map(|v| v[byte])); }
        }
        fn indices(out: &mut Vec<u8>, values: impl Iterator<Item = u32>) {
            let mut last = 0;
            let steps: Vec<_> = values.map(|v| { let step = v - last; last = v; step.to_le_bytes() }).collect();
            planes(out, steps.iter().copied());
        }
        let mut out = Vec::new();
        for len in [self.centers.len(), self.averages.len(), self.cells.len()] { out.extend((len as u32).to_le_bytes()); }
        indices(&mut out, self.centers.iter().map(|v| v.0));
        planes(&mut out, self.centers.iter().map(|v| v.1.to_le_bytes()));
        indices(&mut out, self.averages.iter().map(|v| v.0));
        planes(&mut out, self.averages.iter().map(|v| v.1.to_le_bytes()));
        indices(&mut out, self.cells.iter().map(|v| v.index));
        planes(&mut out, self.cells.iter().map(|v| v.tag.to_le_bytes()));
        planes(&mut out, self.cells.iter().map(|v| v.scale.to_le_bytes()));
        for cell in &self.cells { out.extend(cell.values); }
        out
    }
    fn decode(mut bytes: &[u8], luxels: usize) -> Option<Self> {
        fn planes<const N: usize>(bytes: &mut &[u8], len: usize) -> Option<Vec<[u8; N]>> {
            let (head, rest) = bytes.split_at_checked(len.checked_mul(N)?)?;
            *bytes = rest;
            Some((0..len).map(|i| std::array::from_fn(|byte| head[byte * len + i])).collect())
        }
        fn indices(bytes: &mut &[u8], len: usize, luxels: usize) -> Option<Vec<u32>> {
            let mut last = 0u32;
            planes::<4>(bytes, len)?.into_iter().enumerate().map(|(i, step)| {
                let step = u32::from_le_bytes(step);
                if i > 0 && step == 0 { return None; }
                last = last.checked_add(step)?;
                ((last as usize) < luxels).then_some(last)
            }).collect()
        }
        let lens: Vec<_> = planes::<1>(&mut bytes, 12)?.chunks_exact(4)
            .map(|v| u32::from_le_bytes([v[0][0], v[1][0], v[2][0], v[3][0]]) as usize).collect();
        let centers = indices(&mut bytes, lens[0], luxels)?.into_iter()
            .zip(planes(&mut bytes, lens[0])?.into_iter().map(u16::from_le_bytes)).collect();
        let averages: Vec<_> = indices(&mut bytes, lens[1], luxels)?.into_iter()
            .zip(planes(&mut bytes, lens[1])?.into_iter().map(f32::from_le_bytes)).collect();
        let index = indices(&mut bytes, lens[2], luxels)?;
        let tag = planes::<4>(&mut bytes, lens[2])?;
        let scale = planes::<4>(&mut bytes, lens[2])?;
        if bytes.len() != lens[2].checked_mul(64)? { return None; }
        let cells: Vec<_> = index.into_iter().zip(tag).zip(scale).zip(bytes.chunks_exact(64))
            .map(|(((index, tag), scale), values)| Cell {
                index, tag: u32::from_le_bytes(tag), scale: f32::from_le_bytes(scale), values: values.try_into().unwrap(),
            }).collect();
        let valid = |v: f32| v.is_finite() && v >= 0.0;
        (averages.iter().all(|v| valid(v.1)) && cells.iter().all(|c| valid(c.scale))).then_some(Self { centers, averages, cells })
    }
}

pub(super) struct Page<'a> {
    pub receivers: &'a [StaticAoLightmapTriangle],
    pub ids: &'a [usize],
    pub samples: &'a [Option<StaticAoTexelSample>],
    pub owners: &'a [u32],
    pub index: &'a LocalReceiverIndex,
    pub size: [u32; 2],
    pub number: usize,
}
/// Fine runtime tiles, shared by every lamp of the page.
pub(super) struct Detail {
    pub rgb: adaptive_sun::RgbFine,
    pub budget: adaptive_sun::LocalFineBudget,
    pub cap: usize,
    pub new_cell_cap: usize,
}
#[derive(Default)]
pub(super) struct Stats { reused: AtomicU64, traced: AtomicU64, lamps: AtomicU64, traced_lamps: AtomicU64 }
impl Stats {
    pub(super) fn report(&self) {
        let n = |v: &AtomicU64| v.load(Ordering::Relaxed);
        println!("[LAMP TRACE CACHE] {} of {} lamp pages needed new rays; luxels reused {}, traced {}",
            n(&self.traced_lamps), n(&self.lamps), n(&self.reused), n(&self.traced));
    }
}
/// Unshadowed and visible light of each job's `trace_source` lamp.
pub(super) type Trace<'a> = dyn Fn(&[(usize, &[StaticAoTexelSample])]) -> Vec<Vec<(f32, f32)>> + Sync + 'a;

struct Lamp {
    /// Lit luxels, their unshadowed traced light, and displayed / traced light.
    ids: Vec<u32>,
    reference: Vec<f32>,
    weight: Vec<f32>,
    record: Record,
    file: Option<direct_bake_cache::TraceFile>,
    changed: bool,
}

/// Dense lookups for the luxels of one lamp, cleared after each lamp.
struct Scratch { reference: Vec<f32>, weight: Vec<f32>, visible: Vec<f32>, layer: Vec<f32> }

fn window(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    (y.saturating_sub(1)..=(y + 1).min(h - 1)).flat_map(move |y| (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |x| y * w + x))
}
fn slot([dx, dy]: [f32; 2]) -> usize {
    // Sixteenths of a luxel: first samples at 2, 6, 10, 14, refined ones at odd steps.
    let (x, y) = (((dx + 0.5) * 16.0) as usize, ((dy + 0.5) * 16.0) as usize);
    if x % 4 == 2 { y / 4 * 4 + x / 4 } else { PILOT + y / 2 * 8 + x / 2 }
}
fn cell_tag(threshold: f32, reference: usize) -> u32 {
    let mut x = (u64::from(threshold.to_bits()) << 32) ^ reference as u64;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    (x ^ (x >> 31)) as u32
}

#[derive(Clone, Copy)]
struct Wanted { index: usize, reference: usize, threshold: f32, center: f32 }

fn trace_cells(page: &Page, terminator: bool, cells: &[Wanted], trace: &(dyn Fn(&[StaticAoTexelSample]) -> Vec<(f32, f32)> + Sync)) -> Vec<Cell> {
    cells.par_chunks(CELLS).flat_map_iter(|chunk| {
        // Samples off the receiving surface keep the centre's light.
        let mut table: Vec<[f32; SLOTS]> = chunk.iter().map(|c| [c.center; SLOTS]).collect();
        let fill = |table: &mut Vec<[f32; SLOTS]>, wanted: Vec<(usize, [f32; 2])>| {
            let hits: Vec<_> = wanted.par_iter().with_min_len(512).filter_map(|&(c, at)| {
                subluxel_receiver_owned(page.receivers, page.ids, page.size, chunk[c].index, at[0], at[1], terminator, chunk[c].reference, true)
                    .map(|sample| (c, slot(at), sample))
            }).collect();
            let points: Vec<_> = hits.iter().map(|h| h.2).collect();
            for ((c, slot, _), (_, lit)) in hits.into_iter().zip(trace(&points)) { table[c][slot] = lit.max(0.0); }
        };
        let first = |v: usize| (v as f32 + 0.5) * 0.25 - 0.5;
        fill(&mut table, (0..chunk.len()).flat_map(|c| (0..PILOT).map(move |i| (c, [first(i % 4), first(i / 4)]))).collect());
        let mut refined = Vec::new();
        for (c, cell) in chunk.iter().enumerate() {
            // Only the first samples decide which quarters are refined.
            refine_edge(cell.threshold, CONTRAST, |at| {
                let slot = slot(at);
                if slot >= PILOT { refined.push((c, at)); }
                [table[c][slot]]
            }, |_, _| {});
        }
        fill(&mut table, refined);
        chunk.iter().zip(table).map(|(cell, table)| {
            let mut fine = [0.0f32; 64];
            refine_edge(cell.threshold, CONTRAST, |at| [table[slot(at)]], |area, [value]| {
                for y in area.y0..area.y1 { for x in area.x0..area.x1 { fine[(y * 8 + x) as usize] = value; } }
            });
            Cell::new(cell.index, cell_tag(cell.threshold, cell.reference), &fine)
        }).collect::<Vec<_>>()
    }).collect()
}

/// AA 2/3 average visibility over 2x2 samples; the resolved modes average the
/// light itself over their larger grid.
fn trace_averages(page: &Page, terminator: bool, resolved: Option<usize>, luxels: &[usize], scratch: &Scratch,
    trace: &(dyn Fn(&[StaticAoTexelSample]) -> Vec<(f32, f32)> + Sync)) -> Vec<(u32, f32)> {
    let grid = resolved.unwrap_or(2);
    luxels.par_chunks(BATCH / (grid * grid)).flat_map_iter(|chunk| {
        let hits: Vec<_> = chunk.par_iter().with_min_len(128).flat_map_iter(|&i| (0..grid * grid).map(move |s| {
            subluxel_receiver_owned(page.receivers, page.ids, page.size, i, aa_offset(s % grid, grid), aa_offset(s / grid, grid), terminator, page.ids[i], true)
        })).collect();
        let points: Vec<_> = hits.iter().flatten().copied().collect();
        let mut values = trace(&points).into_iter();
        chunk.iter().zip(hits.chunks_exact(grid * grid)).map(|(&i, hits)| {
            let sum = hits.iter().map(|hit| match hit.and_then(|_| values.next()) {
                Some((_, lit)) if resolved.is_some() => lit.max(0.0) / scratch.reference[i],
                Some((incident, lit)) if incident > 1e-8 => (lit / incident).clamp(0.0, 1.0),
                _ => scratch.visible[i],
            }).sum::<f32>();
            (i as u32, sum / (grid * grid) as f32)
        }).collect::<Vec<_>>()
    }).collect()
}

/// Luxels the lamp lights at its current strength, and what is known of them.
fn prepare(geometry: &Geometry, common: Option<u64>, key: &Key, li: usize, bounds: (Vec3, Vec3), page: &Page) -> Lamp {
    let light = &key.locals[li].1;
    let source = &key.local_trace[li];
    let shape = key.local_shapes.get(li).and_then(Option::as_ref);
    let lit: Vec<_> = page.index.candidates(bounds.0, bounds.1, page.samples).into_par_iter().with_min_len(1024).filter_map(|i| {
        let sample = page.samples[i]?;
        let (shown, traced) = local::strength_pair(light, source, shape, Vec3::from_array(sample.position), Vec3::from_array(sample.normal));
        let weight = shown * local::gpu_cutoff_weight(light, shown) / traced;
        (shown > 1e-8 && traced > 1e-8 && weight > 0.0).then_some((i as u32, traced, weight))
    }).collect();
    let file = (!lit.is_empty()).then(|| direct_bake_cache::lamp_trace(geometry, common, key, li, page.number, page.size)).flatten();
    let record = file.as_ref().and_then(|f| f.read(|bytes| Record::decode(bytes, page.samples.len()))).unwrap_or_default();
    Lamp {
        ids: lit.iter().map(|v| v.0).collect(), reference: lit.iter().map(|v| v.1).collect(), weight: lit.iter().map(|v| v.2).collect(),
        record, file, changed: false,
    }
}

/// Trace the centres no record holds yet. False when the bake stopped.
fn trace_centers(lamps: &mut [Lamp], start: usize, page: &Page, stats: &Stats, trace: &Trace, stopped: &(dyn Fn() -> bool + Sync)) -> bool {
    let missing: Vec<Vec<u32>> = lamps.par_iter().map(|lamp| {
        let mut known = lamp.record.centers.iter().map(|v| v.0).peekable();
        lamp.ids.iter().copied().filter(|&i| {
            while known.next_if(|&k| k < i).is_some() {}
            known.peek() != Some(&i)
        }).collect()
    }).collect();
    for (lamp, missing) in lamps.iter().zip(&missing) {
        stats.reused.fetch_add((lamp.ids.len() - missing.len()) as u64, Ordering::Relaxed);
        stats.traced.fetch_add(missing.len() as u64, Ordering::Relaxed);
    }
    let points: Vec<Vec<_>> = missing.iter().map(|ids| ids.iter().filter_map(|&i| page.samples[i as usize]).collect()).collect();
    let mut from = 0;
    while from < lamps.len() {
        // Small lamps share a submission; one that exceeds it goes alone.
        let mut to = from + 1;
        let mut total = points[from].len();
        while to < lamps.len() && total + points[to].len() <= BATCH { total += points[to].len(); to += 1; }
        if total > 0 {
            if stopped() { return false; }
            let jobs: Vec<_> = (from..to).map(|n| (start + n, points[n].as_slice())).collect();
            let values = trace(&jobs);
            if stopped() { return false; }
            for (n, values) in (from..to).zip(values) {
                if missing[n].is_empty() { continue; }
                let new = missing[n].iter().zip(values).map(|(&i, (incident, lit))| {
                    let visible = if incident > 1e-8 { (lit / incident).clamp(0.0, 1.0) } else { 0.0 };
                    (i, (visible * 65535.0).round() as u16)
                }).collect();
                merge(&mut lamps[n].record.centers, new, |v| v.0);
                lamps[n].changed = true;
            }
        }
        from = to;
    }
    true
}

/// Fill `scratch.layer` with the lamp's displayed light. Returns the written
/// luxels and the retained fine cells; None when the bake stopped.
fn compose(lamp: &mut Lamp, li: usize, key: &Key, page: &Page, scratch: &mut Scratch, detail: Option<&mut Detail>, stats: &Stats,
    trace: &Trace, stopped: &(dyn Fn() -> bool + Sync)) -> Option<(Vec<usize>, Vec<(usize, [f32; 64])>)> {
    let [w, h] = page.size.map(|v| v as usize);
    let mut centers = lamp.record.centers.iter().peekable();
    for ((&i, &reference), &weight) in lamp.ids.iter().zip(&lamp.reference).zip(&lamp.weight) {
        while centers.next_if(|v| v.0 < i).is_some() {}
        let visible = centers.peek().filter(|v| v.0 == i).map_or(0.0, |v| f32::from(v.1) / 65535.0);
        let i = i as usize;
        scratch.reference[i] = reference;
        scratch.weight[i] = weight;
        scratch.visible[i] = visible;
        scratch.layer[i] = reference * weight * visible;
    }
    let mut touched: Vec<usize> = lamp.ids.iter().map(|&i| i as usize).collect();
    if key.aa == 0 { return Some((touched, Vec::new())); }
    let view = &*scratch;
    let visibility = |i: usize| (view.weight[i] > 0.0).then(|| view.visible[i]);
    let edges: Vec<usize> = touched.par_chunks(8192).flat_map_iter(|chunk| {
        direct_edge_indices(page.receivers, page.ids, page.samples, page.size, key.aa >= 2, 0.0625, chunk.iter().copied(), |i, _| visibility(i))
    }).collect();
    let work = if let Some(detail) = detail {
        // Spend the shared detail budget on the strongest displayed edges first.
        let color = key.locals[li].1.color.into_iter().fold(0.0f32, f32::max);
        let shown = |i: usize| view.reference[i] * view.weight[i] * color;
        let mut priority = HashMap::<usize, f32>::new();
        for &i in &edges {
            let mut error = 0.0f32;
            for j in window(i, w, h) {
                let same = page.receivers.get(page.ids[i]).zip(page.receivers.get(page.ids[j]))
                    .is_some_and(|(a, b)| a.owner == b.owner && a.texture == b.texture && a.patch_group == b.patch_group);
                if !same && !continuous_neighbors(page.receivers, page.ids, page.samples, i, j) { continue; }
                if let Some(other) = visibility(j) { error = error.max((view.visible[i] - other).abs() * shown(i).max(shown(j))); }
            }
            // Preserve the supporting guard cells around the actual edge.
            for j in window(i, w, h) { let e = priority.entry(j).or_default(); *e = e.max(error); }
        }
        let mut ranked: Vec<_> = adaptive_sun_work(page.receivers, page.ids, page.size, &edges).into_iter()
            .map(|(i, r)| (i, r, priority.get(&i).copied().unwrap_or(0.0))).collect();
        ranked.sort_unstable_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        // Avoid letting the first large lamp claim all detail before later
        // ones are evaluated. Cells another lamp already claimed are free.
        let mut remaining = detail.cap.saturating_sub(detail.rgb.len()).min(detail.new_cell_cap);
        ranked.into_iter().map(|(i, r, _)| {
            if r.is_some() && !detail.rgb.contains_key(&i) {
                if remaining == 0 || !detail.budget.admit(i) { return (i, None); }
                remaining -= 1;
            }
            (i, r)
        }).collect()
    } else { edges.into_iter().map(|i| (i, None)).collect::<Vec<_>>() };

    let (mut cells, mut averages) = (Vec::new(), Vec::new());
    for (i, reference) in work {
        if let Some(reference) = reference {
            let strongest = window(i, w, h).map(|j| view.reference[j]).fold(0.0f32, f32::max);
            cells.push(Wanted { index: i, reference, threshold: (strongest * CONTRAST).max(1e-8), center: view.reference[i] * view.visible[i] });
        } else if view.weight[i] > 0.0 { averages.push(i); }
    }
    cells.sort_unstable_by_key(|c| c.index);
    averages.sort_unstable();
    let find = |record: &Record, c: &Wanted| record.cells.binary_search_by_key(&(c.index as u32), |v| v.index).ok()
        .filter(|&n| record.cells[n].tag == cell_tag(c.threshold, c.reference));
    let new_cells: Vec<_> = cells.iter().filter(|c| find(&lamp.record, c).is_none()).copied().collect();
    let known = |record: &Record, i: usize| record.averages.binary_search_by_key(&(i as u32), |v| v.0).ok();
    let new_averages: Vec<_> = if key.aa == 1 { Vec::new() }
        else { averages.iter().filter(|&&i| known(&lamp.record, i).is_none()).copied().collect() };
    stats.reused.fetch_add((cells.len() - new_cells.len() + averages.len() - new_averages.len()) as u64, Ordering::Relaxed);
    stats.traced.fetch_add((new_cells.len() + new_averages.len()) as u64, Ordering::Relaxed);
    if !new_cells.is_empty() || !new_averages.is_empty() {
        let one = |samples: &[StaticAoTexelSample]| trace(&[(li, samples)]).pop().unwrap_or_default();
        let traced_cells = trace_cells(page, key.terminator, &new_cells, &one);
        let traced_averages = trace_averages(page, key.terminator, resolved_aa_grid(key.aa).map(|g| g as usize), &new_averages, view, &one);
        if stopped() { return None; }
        merge(&mut lamp.record.cells, traced_cells, |v| v.index);
        merge(&mut lamp.record.averages, traced_averages, |v| v.0);
        lamp.changed = true;
    }

    let mut updates = Vec::with_capacity(cells.len() + averages.len());
    let mut fine = Vec::with_capacity(cells.len());
    for c in &cells {
        let Some(cell) = find(&lamp.record, c).map(|n| &lamp.record.cells[n]) else { continue; };
        // A guard cell without its own lit centre follows its neighbours.
        let own = view.weight[c.index];
        let weight = if own > 0.0 { own } else { window(c.index, w, h).map(|j| view.weight[j]).fold(0.0f32, f32::max) };
        updates.push((c.index, weight * cell.average()));
        let step = weight * cell.scale / 255.0;
        fine.push((c.index, cell.values.map(|v| f32::from(v) * step)));
    }
    for &i in &averages {
        let share = if key.aa == 1 {
            let (x, y) = (i % w, i / w);
            let (mut sum, mut weights) = (0.0, 0.0);
            for j in window(i, w, h) {
                if !continuous_neighbors(page.receivers, page.ids, page.samples, i, j) { continue; }
                if let Some(v) = visibility(j) {
                    let weight = (if j % w == x { 2.0 } else { 1.0 }) * (if j / w == y { 2.0 } else { 1.0 });
                    sum += v * weight; weights += weight;
                }
            }
            if weights > 0.0 { sum / weights } else { view.visible[i] }
        } else { known(&lamp.record, i).map_or(view.visible[i], |n| lamp.record.averages[n].1) };
        updates.push((i, view.reference[i] * view.weight[i] * share));
    }
    for (i, value) in updates { scratch.layer[i] = value; touched.push(i); }
    Some((touched, fine))
}

/// Bake every lamp of one page in order. `layer` receives each lamp's scalar
/// light (negative = no receiver) and the luxels it wrote.
#[allow(clippy::too_many_arguments)]
pub(super) fn bake_page(geometry: &Geometry, common: Option<u64>, key: &Key, bounds: &[(Vec3, Vec3)], page: &Page, mut detail: Option<&mut Detail>,
    stats: &Stats, trace: &Trace, stopped: &(dyn Fn() -> bool + Sync), advance: impl Fn(usize), mut layer: impl FnMut(usize, &[f32], &[usize])) {
    let luxels = page.samples.len();
    let mut scratch = Scratch { reference: vec![0.0; luxels], weight: vec![0.0; luxels], visible: vec![0.0; luxels], layer: page.index.zero_layer.clone() };
    for start in (0..key.locals.len()).step_by(GROUP) {
        if stopped() { return; }
        let mut lamps: Vec<_> = (start..(start + GROUP).min(key.locals.len())).into_par_iter()
            .map(|li| prepare(geometry, common, key, li, bounds[li], page)).collect();
        let complete = trace_centers(&mut lamps, start, page, stats, trace, stopped);
        for (n, mut lamp) in lamps.into_iter().enumerate() {
            let li = start + n;
            let result = if complete { compose(&mut lamp, li, key, page, &mut scratch, detail.as_deref_mut(), stats, trace, stopped) } else { None };
            if let Some((touched, fine)) = result {
                let affected = local_sparse_gutters(&mut scratch.layer, page.size, page.owners, touched);
                if let Some(detail) = detail.as_deref_mut() {
                    adaptive_sun::add_local_fine(page.size, &scratch.layer, key.locals[li].1.color, fine, &mut detail.rgb, detail.cap);
                }
                layer(li, &scratch.layer, &affected);
                for i in affected { scratch.layer[i] = page.index.zero_layer[i]; }
                for &i in &lamp.ids {
                    let i = i as usize;
                    scratch.reference[i] = 0.0; scratch.weight[i] = 0.0; scratch.visible[i] = 0.0;
                }
                advance(li);
            }
            if !lamp.ids.is_empty() {
                stats.lamps.fetch_add(1, Ordering::Relaxed);
                stats.traced_lamps.fetch_add(u64::from(lamp.changed), Ordering::Relaxed);
            }
            // Every stored value is complete on its own, so a stopped bake
            // still keeps what it traced.
            if let (true, Some(file)) = (lamp.changed, lamp.file) {
                let record = lamp.record;
                rayon::spawn(move || file.write(&record.encode()));
            }
        }
        if !complete || stopped() { return; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_roundtrip_merge_and_slots() {
        let cell = |index: usize, v: f32| Cell::new(index, cell_tag(v, index), &std::array::from_fn(|i| v * i as f32));
        let mut record = Record { centers: vec![(0, 7), (300, 65535)], averages: vec![(5, 0.25)], cells: vec![cell(2, 0.0), cell(70, 1.5)] };
        assert_eq!(Record::decode(&record.encode(), 301).as_ref(), Some(&record));
        assert!(Record::decode(&record.encode(), 300).is_none());
        assert!(Record::decode(&record.encode()[1..], 301).is_none());
        merge(&mut record.centers, vec![(0, 1), (4, 2), (400, 3)], |v| v.0);
        assert_eq!(record.centers, [(0, 1), (4, 2), (300, 65535), (400, 3)]);
        assert_eq!(slot([-0.375, -0.375]), 0);
        assert_eq!(slot([0.375, 0.375]), PILOT - 1);
        assert_eq!(slot([-0.4375, -0.4375]), PILOT);
        assert_eq!(slot([0.4375, 0.4375]), SLOTS - 1);
    }
}
