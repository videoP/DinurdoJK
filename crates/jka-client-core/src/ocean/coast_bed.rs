//! The seabed under the promoted ocean pools: the map's collision and drawn geometry rasterized to
//! heights, cached in world-anchored tiles. Fluid Ninja Coast, Tidewater's shoreline and the marine
//! fish read it.
use std::sync::{Arc, Mutex};
type Footprints = Vec<(
    u32,
    f32,
    Vec<jka_assets::bsp::bathymetry::FootprintTriangle>,
)>;
/// How far `Source::marine_fish_bed` is, in bands of rows. `total` is 0 until the map geometry is ready.
#[derive(Default)]
pub struct BedProgress {
    pub done: std::sync::atomic::AtomicU32,
    pub total: std::sync::atomic::AtomicU32,
    /// Set when nobody wants the bed any more.
    pub cancelled: std::sync::atomic::AtomicBool,
}
/// `work(0..count)` in order, on low-priority threads that leave half of the cores to the game.
pub fn background_map<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 8).min(count.max(1));
    let mut parts: Vec<(usize, T)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(|| {
            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
            }
            let mut parts = Vec::new();
            loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= count { return parts; }
                parts.push((i, work(i)));
            }
        })).collect();
        handles.into_iter().flat_map(|h| h.join().expect("background worker panicked")).collect()
    });
    parts.sort_unstable_by_key(|part| part.0);
    parts.into_iter().map(|part| part.1).collect()
}
pub struct Source {
    bsp: Arc<jka_assets::bsp::Bsp>,
    footprints: Footprints,
    /// Fluid Ninja Coast bed patches (`super::ninja_coast`), built on request.
    ninja: Mutex<NinjaPatchState>,
    /// Built once, by the first bed tile the disk cache cannot supply.
    ninja_geometry: Arc<std::sync::OnceLock<Result<Arc<jka_assets::bsp::bathymetry::Geometry>, String>>>,
    /// Per-map bed tile files under `cache_directory`.
    ninja_disk: Mutex<NinjaDisk>,
    cache_directory: Option<std::path::PathBuf>,
}
/// Fluid Ninja Coast bed samples are cached in world-anchored square tiles of
/// `NINJA_TILE` cells; a cell is `cell` map units and tile `t` covers cells
/// `t*NINJA_TILE ..`. Values come from `Geometry::upstream_shore_heights` at
/// cell centres, relative to the pool level, NaN for unknown columns.
pub const NINJA_TILE: i32 = 64;
type TileKey = (usize, u32, [i32; 2]);
#[derive(Default)]
struct NinjaPatchState {
    working: bool,
    failed: bool,
    tiles: std::collections::HashMap<TileKey, Arc<Vec<f32>>>,
    /// Missing tiles, nearest to the latest window first.
    wanted: Vec<TileKey>,
    /// Tiles a worker thread is reading or building now.
    in_flight: std::collections::HashSet<TileKey>,
}
/// Bump when `Geometry::upstream_shore_heights` (beach raster) output changes.
/// The containing `cache/coastal/v*-<map>-<footprints>` directory already keys
/// the BSP, the promoted pool footprints and their levels; the file name keys
/// the pool and cell size, the header the tile size and level.
const NINJA_BED_CACHE_VERSION: u32 = 1;
const NINJA_DISK_MAGIC: u32 = u32::from_le_bytes(*b"NJBD");
const NINJA_DISK_RECORD: u64 = 8 + (NINJA_TILE * NINJA_TILE) as u64 * 4;
#[derive(Default)]
struct NinjaDisk {
    files: std::collections::HashMap<(usize, u32), NinjaDiskFile>,
    failed: std::collections::HashSet<(usize, u32)>,
}
struct NinjaDiskFile {
    file: std::fs::File,
    index: std::collections::HashMap<[i32; 2], u64>,
    end: u64,
}
/// One assembled window: `heights[j * size + i]` is cell `origin + (i, j)`.
pub struct CoastPatch {
    pub level: f32,
    pub heights: Vec<f32>,
}
impl Source {
    pub(super) fn bsp(&self) -> Arc<jka_assets::bsp::Bsp> { Arc::clone(&self.bsp) }
    /// `same_map`: another source of this BSP, to share its geometry with.
    pub fn new(bsp: Arc<jka_assets::bsp::Bsp>, footprints: Footprints, cache_directory: Option<std::path::PathBuf>, same_map: Option<&Self>) -> Arc<Self> {
        Arc::new(Self {
            bsp,
            footprints,
            ninja: Mutex::new(NinjaPatchState::default()),
            ninja_geometry: same_map.map(|source| Arc::clone(&source.ninja_geometry)).unwrap_or_default(),
            ninja_disk: Mutex::new(NinjaDisk::default()),
            cache_directory,
        })
    }
    /// Marine habitat worker. Share the existing immutable BSP raster geometry,
    /// but never replace Ninja's live wanted-tile queue. Coordinates are render XZ;
    /// the bathymetry raster is JKA XY (Y = -render Z).
    pub fn marine_fish_bed(&self, slot: usize, plane: f32, origin: [f32; 2], size: [usize; 2], cell: f32, progress: &BedProgress) -> Result<Vec<f32>, String> {
        use jka_assets::bsp::bathymetry::{Geometry, SHORE_BAND_ROWS as ROWS};
        use std::sync::atomic::Ordering::Relaxed;
        let (_, level, triangles) = self.footprints.iter().find(|(s, _, _)| *s as usize == slot)
            .ok_or_else(|| "no promoted BSP footprint".to_owned())?;
        if (*level - plane).abs() > 1.0 { return Err("water plane mismatch".into()); }
        let geometry = self.ninja_geometry.get_or_init(||
            Geometry::from_bsp(&self.bsp).map(Arc::new)).clone()?;
        let [nx,nz] = size;
        if nx < 2 || nz < 2 || nx > 1025 || nz > 1025 || !cell.is_finite() || cell < 1.0 {
            return Err("invalid marine habitat bounds".into());
        }
        let start = [origin[0], -(origin[1] + (nz-1) as f32 * cell)];
        let bounds: Vec<[[f32; 2]; 2]> = triangles.iter().map(|t| [
            [0, 1].map(|a| t.iter().map(|p| p[a]).fold(f32::INFINITY, f32::min) - cell),
            [0, 1].map(|a| t.iter().map(|p| p[a]).fold(f32::NEG_INFINITY, f32::max) + cell),
        ]).collect();
        let bands = nz.div_ceil(ROWS);
        progress.total.store(bands as u32, Relaxed);
        let parts = background_map(bands, |band| {
            if progress.cancelled.load(Relaxed) { return Vec::new(); }
            let y0 = band*ROWS;
            let rows = ROWS.min(nz-y0);
            // Unlike the wave solver, fish may not use extrapolated depths beyond
            // the authored water polygon. Use the same signed-edge test as BSP.
            let at = |x: usize, y: usize| [origin[0]+x as f32*cell, -(origin[1]+(nz-1-y) as f32*cell)];
            let (low, high) = (at(0, y0)[1], at(0, y0+rows-1)[1]);
            let near: Vec<usize> = (0..triangles.len()).filter(|&i| bounds[i][1][1] >= low && bounds[i][0][1] <= high).collect();
            let mut wanted = vec![false; nx*rows];
            for x0 in (0..nx).step_by(16) {
                let x1 = (x0+16).min(nx);
                let (low, high) = (at(x0, y0)[0], at(x1-1, y0)[0]);
                let near: Vec<usize> = near.iter().copied().filter(|&i| bounds[i][1][0] >= low && bounds[i][0][0] <= high).collect();
                if near.is_empty() { continue; }
                for y in y0..y0+rows {
                    for x in x0..x1 {
                        let p = at(x, y);
                        wanted[(y-y0)*nx+x] = near.iter().any(|&i| {
                            let t = &triangles[i];
                            let mut pos=false; let mut neg=false; let mut area=0.0_f64;
                            for i in 0..3 {
                                let a=t[i]; let b=t[(i+1)%3];
                                let e=f64::from(b[0]-a[0])*f64::from(p[1]-a[1])-f64::from(b[1]-a[1])*f64::from(p[0]-a[0]);
                                pos|=e>1e-6; neg|=e< -1e-6;
                                area+=f64::from(a[0])*f64::from(b[1])-f64::from(a[1])*f64::from(b[0]);
                            }
                            area.abs()>1e-6 && !(pos&&neg)
                        });
                    }
                }
            }
            let mut heights = vec![f32::NAN; nx*rows];
            geometry.shore_band(start, size, cell, *level, triangles, true, band, Some(&wanted), &mut heights);
            progress.done.fetch_add(1, Relaxed);
            heights
        });
        if progress.cancelled.load(Relaxed) { return Err("cancelled".into()); }
        let raster = parts.concat();
        Ok(raster.chunks_exact(nx).rev().flatten().copied().collect())
    }
    /// Which cells are open sea: under the pool's own polygons, and no ground above its level there. Laid out and
    /// placed like `marine_fish_bed`; ground nobody knows the height of counts as deep.
    pub fn sea_mask(&self, slot: usize, plane: f32, origin: [f32; 2], size: [usize; 2], cell: f32) -> Result<Vec<bool>, String> {
        let bed = self.marine_fish_bed(slot, plane, origin, size, cell, &BedProgress::default())?;
        let (_, _, triangles) = self.footprints.iter().find(|(s, _, _)| *s as usize == slot)
            .ok_or_else(|| "no promoted BSP footprint".to_owned())?;
        let mut sea = vec![false; bed.len()];
        for t in triangles {
            // JKA y is minus render z.
            let p = [0, 1, 2].map(|i| [(t[i][0] - origin[0]) / cell, (-t[i][1] - origin[1]) / cell]);
            let range = |a: usize| {
                let (low, high) = p.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| (l.min(v[a]), h.max(v[a])));
                (low.ceil().max(0.0) as usize)..((high.floor() + 1.0).clamp(0.0, size[a] as f32) as usize)
            };
            for z in range(1) {
                for x in range(0) {
                    let side = |i: usize| {
                        let (a, b) = (p[i], p[(i + 1) % 3]);
                        (b[0] - a[0]) * (z as f32 - a[1]) - (b[1] - a[1]) * (x as f32 - a[0])
                    };
                    let sides = [side(0), side(1), side(2)];
                    let i = z * size[0] + x;
                    if (sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)) && !(bed[i] >= 0.0) { sea[i] = true; }
                }
            }
        }
        Ok(sea)
    }
    fn ninja_level(&self, slot: usize, plane: f32) -> f32 {
        self.footprints.iter().find(|(s, _, _)| *s as usize == slot).map_or(plane, |(_, level, _)| *level)
    }
    /// Nonblocking render-thread request for the Fluid Ninja Coast bed window of
    /// `size`^2 cells starting at cell `origin`. Missing tiles (plus a one-tile
    /// margin) are queued for the worker; `None` until the window's tiles exist.
    pub fn ninja_bed_window(self: &Arc<Self>, slot: usize, plane: f32, cell: f32, size: usize, origin: [i32; 2])
        -> Option<CoastPatch> {
        let mut state = self.ninja.try_lock().ok()?;
        if state.failed {
            return None;
        }
        let tile_of = |c: i32| c.div_euclid(NINJA_TILE);
        let lo = origin.map(tile_of);
        let hi = origin.map(|o| tile_of(o + size as i32 - 1));
        let centre = [(lo[0] + hi[0]) as f32 * 0.5, (lo[1] + hi[1]) as f32 * 0.5];
        let mut missing = Vec::new();
        let mut complete = true;
        for ty in lo[1] - 1..=hi[1] + 1 {
            for tx in lo[0] - 1..=hi[0] + 1 {
                let key = (slot, cell.to_bits(), [tx, ty]);
                if !state.tiles.contains_key(&key) {
                    missing.push(key);
                    complete &= tx < lo[0] || tx > hi[0] || ty < lo[1] || ty > hi[1];
                }
            }
        }
        let distance = |k: &TileKey| (k.2[0] as f32 - centre[0]).abs().max((k.2[1] as f32 - centre[1]).abs());
        missing.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        state.wanted = missing;
        // Bound the cache: forget tiles far from this window.
        if state.tiles.len() > 1024 {
            state.tiles.retain(|k, _| k.0 != slot || distance(k) <= 24.0);
        }
        if !state.wanted.is_empty() && !state.working {
            state.working = true;
            let source = Arc::clone(self);
            if let Err(e) = std::thread::Builder::new()
                .name("ninja-coast-bed".into())
                .spawn(move || source.ninja_work())
            {
                state.working = false;
                state.failed = true;
                eprintln!("NINJA COAST: bed worker failed: {e}");
            }
        }
        if !complete {
            return None;
        }
        let n = size;
        let mut heights = vec![f32::NAN; n * n];
        for j in 0..n {
            let cy = origin[1] + j as i32;
            // Copy contiguous rows of the cached tiles. Both renderers request
            // moving windows here, so avoid a hash lookup per individual cell.
            let mut i = 0;
            while i < n {
                let cx = origin[0] + i as i32;
                let tile = &state.tiles[&(slot, cell.to_bits(), [tile_of(cx), tile_of(cy)])];
                let (lx, ly) = (cx.rem_euclid(NINJA_TILE) as usize, cy.rem_euclid(NINJA_TILE) as usize);
                let len = (n - i).min(NINJA_TILE as usize - lx);
                let start = ly * NINJA_TILE as usize + lx;
                heights[j*n+i..j*n+i+len].copy_from_slice(&tile[start..start+len]);
                i += len;
            }
        }
        Some(CoastPatch { level: self.ninja_level(slot, plane), heights })
    }
    /// Bed worker: a few scoped threads drain `wanted` nearest-first. Each tile
    /// is read from the per-map disk cache when present, else rasterized and
    /// appended to it.
    fn ninja_work(self: Arc<Self>) {
        let started = std::time::Instant::now();
        let built = std::sync::atomic::AtomicUsize::new(0);
        let loaded = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1)).clamp(1, 8);
        let failure = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..threads).map(|_| scope.spawn(|| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.ninja_drain(&built, &loaded)))
            })).collect();
            handles.into_iter().map(|h| match h.join() {
                Ok(Ok(Ok(()))) => None,
                Ok(Ok(Err(e))) => Some(e),
                _ => Some("worker panicked".to_owned()),
            }).fold(None, |a: Option<String>, b| a.or(b))
        });
        let Ok(mut state) = self.ninja.lock() else { return };
        state.working = false;
        state.in_flight.clear();
        if let Some(e) = failure {
            eprintln!("NINJA COAST: bed unavailable; pools keep authored water: {e}");
            state.failed = true;
            return;
        }
        let (built, loaded) = (built.into_inner(), loaded.into_inner());
        if built + loaded > 0 {
            eprintln!("NINJA COAST: {built} bed tiles built, {loaded} from cache, {threads} threads, {:.0} ms ({} cached)",
                started.elapsed().as_secs_f64() * 1000.0, state.tiles.len());
        }
    }
    fn ninja_drain(&self, built: &std::sync::atomic::AtomicUsize, loaded: &std::sync::atomic::AtomicUsize) -> Result<(), String> {
        use std::sync::atomic::Ordering::Relaxed;
        loop {
            let key = {
                let mut state = self.ninja.lock().map_err(|_| "ninja bed state poisoned")?;
                let Some(at) = state.wanted.iter().position(|k| !state.tiles.contains_key(k) && !state.in_flight.contains(k)) else {
                    return Ok(());
                };
                let key = state.wanted.remove(at);
                state.in_flight.insert(key);
                key
            };
            let (slot, cell, tile) = (key.0, f32::from_bits(key.1), key.2);
            let heights = match self.footprints.iter().find(|(s, _, _)| *s as usize == slot) {
                // A pool without a promoted footprint has no bed: every column stays unknown.
                None => vec![f32::NAN; (NINJA_TILE * NINJA_TILE) as usize],
                Some((_, level, triangles)) => match self.ninja_disk_read(key, *level) {
                    Some(h) => { loaded.fetch_add(1, Relaxed); h }
                    None => {
                        let geometry = self.ninja_geometry.get_or_init(|| {
                            jka_assets::bsp::bathymetry::Geometry::from_bsp(&self.bsp).map(Arc::new)
                        }).clone()?;
                        let n = NINJA_TILE as usize;
                        let origin = tile.map(|t| (t * NINJA_TILE) as f32 * cell + cell * 0.5);
                        let h = geometry.upstream_shore_heights(origin, [n; 2], cell, *level, triangles, true)?;
                        self.ninja_disk_write(key, *level, &h);
                        built.fetch_add(1, Relaxed);
                        h
                    }
                },
            };
            let mut state = self.ninja.lock().map_err(|_| "ninja bed state poisoned")?;
            state.in_flight.remove(&key);
            state.tiles.insert(key, Arc::new(heights));
        }
    }
    /// The per-(pool, cell) tile file, opened (or reset when its header does not
    /// match) on first use. Records are append-only `[tx, ty, heights]`; a torn
    /// trailing record is truncated.
    fn ninja_disk_file<'a>(&self, disk: &'a mut NinjaDisk, slot: usize, cell: u32, level: f32) -> Option<&'a mut NinjaDiskFile> {
        use std::io::{Read, Seek, SeekFrom, Write};
        let directory = self.cache_directory.as_ref()?;
        if !disk.files.contains_key(&(slot, cell)) {
            if disk.failed.contains(&(slot, cell)) {
                return None;
            }
            let header: Vec<u8> = [NINJA_DISK_MAGIC, NINJA_BED_CACHE_VERSION, NINJA_TILE as u32, slot as u32, cell, level.to_bits()]
                .iter().flat_map(|v| v.to_le_bytes()).collect();
            let path = directory.join(format!("ninja-bed-v{NINJA_BED_CACHE_VERSION}-pool{slot}-cell{cell:08x}.bin"));
            let opened = (|| -> std::io::Result<NinjaDiskFile> {
                std::fs::create_dir_all(directory)?;
                let mut file = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path)?;
                let len = file.metadata()?.len();
                let mut existing = vec![0u8; header.len()];
                let valid = len >= header.len() as u64 && file.read_exact(&mut existing).is_ok() && existing == header;
                let mut index = std::collections::HashMap::new();
                let mut end = header.len() as u64;
                if valid {
                    let mut key = [0u8; 8];
                    while end + NINJA_DISK_RECORD <= len {
                        file.seek(SeekFrom::Start(end))?;
                        file.read_exact(&mut key)?;
                        let tx = i32::from_le_bytes([key[0], key[1], key[2], key[3]]);
                        let ty = i32::from_le_bytes([key[4], key[5], key[6], key[7]]);
                        index.insert([tx, ty], end);
                        end += NINJA_DISK_RECORD;
                    }
                    if end != len {
                        file.set_len(end)?;
                    }
                } else {
                    file.set_len(0)?;
                    file.seek(SeekFrom::Start(0))?;
                    file.write_all(&header)?;
                }
                Ok(NinjaDiskFile { file, index, end })
            })();
            match opened {
                Ok(f) => { disk.files.insert((slot, cell), f); }
                Err(e) => {
                    eprintln!("NINJA COAST: bed cache {} unavailable: {e}", path.display());
                    disk.failed.insert((slot, cell));
                    return None;
                }
            }
        }
        disk.files.get_mut(&(slot, cell))
    }
    fn ninja_disk_read(&self, key: TileKey, level: f32) -> Option<Vec<f32>> {
        use std::io::{Read, Seek, SeekFrom};
        let mut disk = self.ninja_disk.lock().ok()?;
        let entry = self.ninja_disk_file(&mut disk, key.0, key.1, level)?;
        let offset = *entry.index.get(&key.2)?;
        let mut bytes = vec![0u8; NINJA_DISK_RECORD as usize];
        entry.file.seek(SeekFrom::Start(offset)).ok()?;
        entry.file.read_exact(&mut bytes).ok()?;
        let word = |i: usize| [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
        if [i32::from_le_bytes(word(0)), i32::from_le_bytes(word(4))] != key.2 {
            return None;
        }
        Some((8..bytes.len()).step_by(4).map(|i| f32::from_le_bytes(word(i))).collect())
    }
    fn ninja_disk_write(&self, key: TileKey, level: f32, heights: &[f32]) {
        use std::io::{Seek, SeekFrom, Write};
        let Ok(mut disk) = self.ninja_disk.lock() else { return };
        let Some(entry) = self.ninja_disk_file(&mut disk, key.0, key.1, level) else { return };
        if entry.index.contains_key(&key.2) || heights.len() != (NINJA_TILE * NINJA_TILE) as usize {
            return;
        }
        let mut record = Vec::with_capacity(NINJA_DISK_RECORD as usize);
        record.extend(key.2[0].to_le_bytes());
        record.extend(key.2[1].to_le_bytes());
        for h in heights {
            record.extend(h.to_le_bytes());
        }
        match entry.file.seek(SeekFrom::Start(entry.end)).and_then(|_| entry.file.write_all(&record)) {
            Ok(()) => {
                entry.index.insert(key.2, entry.end);
                entry.end += NINJA_DISK_RECORD;
            }
            Err(e) => eprintln!("NINJA COAST: bed cache write failed: {e}"),
        }
    }
}
