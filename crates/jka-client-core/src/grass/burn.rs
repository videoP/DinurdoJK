//! Shared grass burn field (`r_grassBurning`).
//!
//! From Tesseract-Sauerbraten grass.cpp: the scorched contour of an explosion
//! (rasterizeBurnEvent), two uint channels of quantized ignition/recovery times, the
//! hold and recovery times and the dirty tile upload. Cube's XY plane is render XZ.
//!
//! HOST ADDITIONS (neither Tesseract nor the Fluid Ninja demo spreads a fire):
//! - the texture is a window that follows the player and wraps, so its cells stay 8
//!   units on every map;
//! - from the contour the fire creeps on over cells that hold grass (`GrassCover`), as a
//!   shortest-time front whose speed varies with a billow noise and the wind;
//! - cells it does not reach but lights carry the front's time (`Kind::Lit`).
use super::{interaction::GrassImpact, TESSERACT_UNIT};
use crate::scene::GrassPatch;
use glam::{Vec2, Vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

const SIZE: i32 = 1024;
const TILE: i32 = 16;
const TILES: i32 = SIZE / TILE;
/// Side of a cell, map units.
const CELL: f32 = 8.0;
const PROPAGATE: i32 = 500;
const HOLD: i32 = 25_000;
const RECOVER: i32 = 15_000;
const QUANTUM: i32 = 16;
/// How long a cell stands in flames.
pub(super) const FLAME_MS: i32 = 3000;
/// The front creeps on this long after the blast, at about this speed (units/s).
const SPREAD_MS: i32 = 9500;
const SPREAD_SPEED: f32 = 27.0;
/// Cells are decided this far ahead: grass is lit before the fire reaches it.
const LOOKAHEAD: i32 = 3200;
/// `Lit` cells: as if the front came on at this speed, for this long.
const LIGHT_SPEED: f32 = 28.0;
const LIGHT_MS: i32 = 3200;
/// Steepest step of the front, units of height a cell.
const MAX_STEP: f32 = 20.0;
const MAX_FIRES: usize = 32;
/// One flame per block of this many cells a side.
const FLAME_BLOCK: i32 = 3;

/// Which cells hold grass, and the ground under it: read from the map's planted records
/// around a fire, tile by tile as it comes there, and dropped with the last of it.
#[derive(Default)]
struct GrassCover {
    tiles: HashMap<[i32; 2], Vec<CoverTile>>,
    /// Patches in reach of a fire that are not read yet.
    pending: Vec<usize>,
    loaded: HashSet<[i32; 2]>,
}

/// 16 x 16 cells of one floor.
struct CoverTile { height: [f32; 256], count: [u8; 256], sum: f32, cells: f32 }

impl GrassCover {
    /// Farthest a fire comes from its blast.
    const REACH: f32 = 1400.0;

    fn approach(&mut self, source: &[GrassPatch], center: Vec3) {
        self.pending.extend(source.iter().enumerate()
            .filter(|(_, patch)| Vec3::from_array(patch.center).distance(center) < Self::REACH + patch.radius)
            .map(|(index, _)| index));
        self.pending.sort_unstable();
        self.pending.dedup();
        // What was read once stays; a second fire asks for new tiles only.
        self.loaded.retain(|tile| self.tiles.contains_key(tile));
    }

    fn load(&mut self, source: &[GrassPatch], tile: [i32; 2]) {
        if !self.loaded.insert(tile) || self.tiles.contains_key(&tile) && self.pending.is_empty() { return; }
        const SIDE: f32 = CELL * TILE as f32;
        let mut pending = std::mem::take(&mut self.pending);
        pending.retain(|&index| {
            let Some(patch) = source.get(index) else { return false };
            let apart = |at: f32, tile: i32| (at - (tile as f32 + 0.5) * SIDE).abs() > patch.radius + SIDE * 0.5 + CELL;
            if apart(patch.center[0], tile[0]) || apart(patch.center[2], tile[1]) { return true; }
            self.add(patch);
            false
        });
        self.pending = pending;
    }

    fn add(&mut self, patch: &GrassPatch) {
        const SAMPLES: usize = 2048;
        /// Floors of a building at least this far apart are separate.
        const FLOOR: f32 = 96.0;
        let clumps = patch.tuft.is_ninja_clump();
        let step = patch.instances.len().div_ceil(SAMPLES).max(1);
        for record in patch.instances.iter().step_by(step) {
            let [x, y, z] = record.position;
            let y = if clumps { y + super::ninja_clumps::clump_sink(record.height) } else { y };
            for [dx, dz] in [[0.0, 0.0], [CELL, 0.0], [-CELL, 0.0], [0.0, CELL], [0.0, -CELL]] {
                let cell = [((x + dx) / CELL).floor() as i32, ((z + dz) / CELL).floor() as i32];
                let floors = self.tiles.entry(cell.map(|v| v.div_euclid(TILE))).or_default();
                let index = (cell[1].rem_euclid(TILE) * TILE + cell[0].rem_euclid(TILE)) as usize;
                let floor = floors.iter().position(|tile| (tile.sum / tile.cells - y).abs() < FLOOR).unwrap_or_else(|| {
                    floors.push(CoverTile { height: [0.0; 256], count: [0; 256], sum: 0.0, cells: 0.0 });
                    floors.len() - 1
                });
                let tile = &mut floors[floor];
                tile.sum += y;
                tile.cells += 1.0;
                if tile.count[index] < u8::MAX {
                    tile.count[index] += 1;
                    tile.height[index] += (y - tile.height[index]) / f32::from(tile.count[index]);
                }
            }
        }
    }

    /// Ground height of the grass in a cell, on the floor nearest `y`.
    /// Height of the grass ground in a cell; a clearing that grass encloses on all four
    /// sides counts (the fire runs through its litter), a path or a ledge does not.
    fn ground(&mut self, source: &[GrassPatch], x: i32, z: i32, y: f32) -> Option<f32> {
        /// Cells to each side.
        const CLEARING: i32 = 10;
        if let Some(height) = self.grass(source, x, z, y) { return Some(height); }
        let mut across = [0.0; 2];
        for (axis, height) in across.iter_mut().enumerate() {
            let mut side = |sign: i32| (1..=CLEARING).find_map(|step| {
                let [dx, dz] = if axis == 0 { [step * sign, 0] } else { [0, step * sign] };
                Some((step as f32, self.grass(source, x + dx, z + dz, y)?))
            });
            let ((left, a), (right, b)) = (side(-1)?, side(1)?);
            if (a - b).abs() > (left + right) * CELL * 0.5 { return None; }
            *height = a + (b - a) * left / (left + right);
        }
        Some((across[0] + across[1]) * 0.5)
    }

    fn grass(&mut self, source: &[GrassPatch], x: i32, z: i32, y: f32) -> Option<f32> {
        let tile = [x.div_euclid(TILE), z.div_euclid(TILE)];
        if !self.loaded.contains(&tile) { self.load(source, tile); }
        let index = (z.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) as usize;
        self.tiles.get(&tile)?.iter()
            .filter(|tile| tile.count[index] > 0)
            .map(|tile| tile.height[index])
            .min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()))
    }

    fn clear(&mut self) { *self = Self::default(); }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind { #[default] Empty, Lit, Burnt }

/// `end`: when a burnt cell starts to recover, or when the front that lights this
/// one stopped.
#[derive(Clone, Copy, Default)]
struct Cell { ignition: i32, end: i32, expiry: i32, kind: Kind }

impl Cell {
    fn encoded(self) -> [u32; 2] {
        let t = |ms: i32| ms.div_euclid(QUANTUM).rem_euclid(65536) as u32;
        match self.kind {
            Kind::Empty => [0; 2],
            // The low half is Tesseract's coverage: its shaders skip the lit cells.
            Kind::Lit => [t(self.ignition) | t(self.end) << 16, 1 << 16],
            Kind::Burnt => [t(self.ignition) | t(self.end) << 16, 65535],
        }
    }
}

/// Earliest first. `stopped`: when the front ended, for a node that only lights.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Node { time: i32, stopped: Option<i32>, x: i32, z: i32, y: i32 }

struct Fire { nodes: BinaryHeap<Reverse<Node>>, start: i32, end: i32, seed: u32 }

/// A burning spot that feeds the flames. `blast`: lit by the explosion itself.
#[derive(Clone, Copy)]
pub(super) struct Flame { pub position: Vec3, pub ignition: i32, pub size: f32, pub blast: bool }

/// A burnt cell of the ground: cell xz, then the ground height at its corners (-x-z, +x-z,
/// -x+z, +x+z).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Scorch { cell: [i32; 2], corners: [f32; 4] }

pub(super) struct BurnField {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    enabled: bool,
    tiles: HashMap<[i32; 2], Box<[Cell; 256]>>,
    dirty: HashSet<[i32; 2]>,
    /// World tile each non-empty texture slot holds.
    resident: HashMap<u32, [i32; 2]>,
    fires: Vec<Fire>,
    flames: Vec<Flame>,
    cover: GrassCover,
    /// Burnt ground with the time it is gone, and how much of it is unchanged since the
    /// last `take_scorched`.
    scorched: Vec<Scorch>,
    scorched_until: Vec<i32>,
    scorched_kept: usize,
    seen: Vec<(i32, [u32; 3])>,
    last_time: Option<i32>,
    next_expiry: Option<i32>,
}

pub(super) fn layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl BurnField {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Shared grass burn field"),
            size: wgpu::Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture, view, enabled: false, tiles: HashMap::new(), dirty: HashSet::new(), resident: HashMap::new(),
            fires: Vec::new(), flames: Vec::new(), cover: GrassCover::default(),
            scorched: Vec::new(), scorched_until: Vec::new(), scorched_kept: 0, seen: Vec::new(), last_time: None, next_expiry: None,
        }
    }

    pub fn enabled(&self) -> bool { self.enabled }
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled { self.clear(); self.enabled = enabled; }
    }
    /// The texture is emptied by the next upload.
    pub fn clear(&mut self) {
        self.tiles.clear();
        self.dirty.clear();
        self.fires.clear();
        self.flames.clear();
        self.cover.clear();
        self.scorched.clear();
        self.scorched_until.clear();
        self.scorched_kept = 0;
        self.seen.clear();
        self.last_time = None;
        self.next_expiry = None;
    }

    /// Spots in flames, and the time they are at.
    pub fn flames(&self) -> (&[Flame], i32) { (&self.flames, self.last_time.unwrap_or(0)) }

    /// Burnt ground, and how many of its cells were there at the last call.
    pub fn take_scorched(&mut self) -> (&[Scorch], usize) {
        let kept = std::mem::replace(&mut self.scorched_kept, self.scorched.len());
        (&self.scorched, kept.min(self.scorched.len()))
    }

    /// `burn_params` (window corner xz, cell size, time tick) and whether anything burns
    /// or is burnt. `wind`: UE heading and strength.
    pub fn frame(
        &mut self, queue: &wgpu::Queue, source: &[GrassPatch], impacts: &[GrassImpact], now: Option<i32>, follow: Vec3,
        wind: ([f32; 2], f32),
    ) -> ([f32; 4], bool) {
        if !self.enabled && self.resident.is_empty() { return ([0.0; 4], false); }
        match now.filter(|_| self.enabled) {
            Some(now) => self.advance(source, impacts, now, wind),
            None => self.clear(),
        }
        let base = [follow.x, follow.z].map(|v| (v / (CELL * TILE as f32)).floor() as i32 - TILES / 2);
        self.upload(queue, base);
        let tick = now.unwrap_or(0).div_euclid(QUANTUM).rem_euclid(65536) as f32;
        let corner = base.map(|v| (v * TILE) as f32 * CELL);
        ([corner[0], corner[1], CELL, tick], !self.tiles.is_empty())
    }

    fn advance(&mut self, source: &[GrassPatch], impacts: &[GrassImpact], now: i32, wind: ([f32; 2], f32)) {
        if self.last_time.is_some_and(|p| now < p.saturating_sub(250) || now.saturating_sub(p) > 2000) { self.clear(); }
        let first = self.last_time.is_none();
        // The presented clock may step back a little: hold still.
        let now = now.max(self.last_time.unwrap_or(now));
        self.last_time = Some(now);
        let mut seen = Vec::with_capacity(impacts.len());
        for impact in impacts.iter().filter(|impact| impact.ignites()) {
            let key = (impact.time_ms, impact.position().to_array().map(f32::to_bits));
            let age = now.saturating_sub(impact.time_ms);
            if age < 0 { continue; }
            seen.push(key);
            if self.seen.contains(&key) || age > (if first { 500 } else { 2500 }) || self.fires.len() >= MAX_FIRES { continue; }
            self.cover.approach(source, impact.position());
            self.fires.extend(ignite(&mut self.cover, source, impact.position(), impact.radius(), impact.time_ms));
        }
        self.seen = seen;

        let mut fires = std::mem::take(&mut self.fires);
        for fire in &mut fires {
            while fire.nodes.peek().is_some_and(|Reverse(node)| node.time <= now.saturating_add(LOOKAHEAD)) {
                if let Some(Reverse(node)) = fire.nodes.pop() { self.visit(source, fire, node, now, wind); }
            }
        }
        fires.retain(|fire| !fire.nodes.is_empty());
        self.fires = fires;
        if self.fires.is_empty() && self.tiles.is_empty() { self.cover.clear(); }
        self.flames.retain(|flame| now.saturating_sub(flame.ignition) < FLAME_MS);

        if self.next_expiry.is_some_and(|t| now >= t) {
            let mut next = None;
            let dirty = &mut self.dirty;
            self.tiles.retain(|key, tile| {
                let mut alive = false;
                for cell in tile.iter_mut().filter(|cell| cell.kind != Kind::Empty) {
                    if cell.expiry <= now {
                        *cell = Cell::default();
                        dirty.insert(*key);
                    } else {
                        alive = true;
                        next = Some(next.map_or(cell.expiry, |t: i32| t.min(cell.expiry)));
                    }
                }
                alive
            });
            let until = &self.scorched_until;
            let mut index = 0;
            self.scorched.retain(|_| { index += 1; until[index - 1] > now });
            self.scorched_until.retain(|until| *until > now);
            self.scorched_kept = 0;
            // Recovering cells expire one by one: gather them a while.
            self.next_expiry = next.map(|t: i32| t.max(now + 250));
        }
    }

    /// The front, or its light, reaches a cell.
    fn visit(&mut self, source: &[GrassPatch], fire: &mut Fire, node: Node, now: i32, wind: ([f32; 2], f32)) {
        let key = [node.x.div_euclid(TILE), node.z.div_euclid(TILE)];
        let index = (node.z.rem_euclid(TILE) * TILE + node.x.rem_euclid(TILE)) as usize;
        let old = self.tiles.get(&key).map_or(Cell::default(), |tile| tile[index]);
        if old.expiry > now {
            match (old.kind, node.stopped) {
                (Kind::Burnt, _) => return,
                // Only a clearly later front lights it again.
                (Kind::Lit, Some(stopped)) if stopped <= old.end + 500 => return,
                _ => {}
            }
        }
        let cell = match node.stopped {
            None => {
                let end = node.time + FLAME_MS + HOLD;
                Cell { ignition: node.time, end, expiry: end + RECOVER, kind: Kind::Burnt }
            }
            Some(stopped) => Cell { ignition: node.time, end: stopped, expiry: stopped + FLAME_MS + 1500, kind: Kind::Lit },
        };
        if cell.expiry <= now || node.stopped.is_some_and(|stopped| node.time - stopped > LIGHT_MS) { return; }
        self.tiles.entry(key).or_insert_with(|| Box::new([Cell::default(); 256]))[index] = cell;
        self.dirty.insert(key);
        self.next_expiry = Some(self.next_expiry.map_or(cell.expiry, |next| next.min(cell.expiry)));

        let y = node.y as f32;
        // The ground around: [dz + 1][dx + 1].
        let around: [[Option<f32>; 3]; 3] = std::array::from_fn(|dz| std::array::from_fn(|dx| {
            self.cover.ground(source, node.x + dx as i32 - 1, node.z + dz as i32 - 1, y)
                .filter(|ground| (ground - y).abs() <= MAX_STEP + CELL)
        }));
        if node.stopped.is_none() {
            let corner = |cx: usize, cz: usize| {
                let known = [(cx, cz), (cx + 1, cz), (cx, cz + 1), (cx + 1, cz + 1)].map(|(x, z)| around[z][x]);
                let (sum, count) = known.iter().flatten().fold((0.0, 0.0), |(sum, count), height| (sum + height, count + 1.0));
                if count > 0.0 { sum / count } else { y }
            };
            self.scorched.push(Scorch { cell: [node.x, node.z], corners: [corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)] });
            self.scorched_until.push(cell.expiry);
        }
        let progress = ((node.time - fire.start) as f32 / (fire.end - fire.start) as f32).clamp(0.0, 1.0);
        let block = [node.x, node.z].map(|v| v.div_euclid(FLAME_BLOCK));
        let pick = combine(block[0] as u32, block[1] as u32);
        let place = [node.x, node.z].map(|v| v.rem_euclid(FLAME_BLOCK) as u32);
        if node.stopped.is_none() && place == [pick % FLAME_BLOCK as u32, pick / 16 % FLAME_BLOCK as u32] {
            let jitter = |salt| unit(pick ^ salt);
            self.flames.push(Flame {
                position: Vec3::new((node.x as f32 + jitter(0x51)) * CELL, y, (node.z as f32 + jitter(0xa7)) * CELL),
                ignition: node.time, size: 1.0 - 0.35 * progress, blast: node.time - fire.start <= PROPAGATE,
            });
        }

        let ([ue_x, ue_y], strength) = wind;
        let heading = Vec2::new(ue_x, -ue_y) * (0.6 * strength.clamp(0.0, 1.5));
        let ragged = billow(Vec2::new(node.x as f32, node.z as f32) * CELL / 72.0, fire.seed);
        for (dx, dz) in [(1_i32, 0_i32), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x, z) = (node.x + dx, node.z + dz);
            let away = Vec2::new(dx as f32, dz as f32);
            let distance = away.length() * CELL;
            let after = |speed: f32| node.time + (distance / speed * 1000.0) as i32;
            let next = |time, stopped, y: f32| Reverse(Node { time, stopped, x, z, y: y.round() as i32 });
            let ground = around[(dz + 1) as usize][(dx + 1) as usize];
            if node.stopped.is_none() {
                let downwind = (1.0 + away.normalize().dot(heading)).clamp(0.35, 2.0);
                let scatter = 0.75 + 0.5 * unit(combine(combine(x as u32, z as u32), fire.seed));
                let speed = SPREAD_SPEED * (0.3 + 1.7 * ragged) * downwind * scatter * (1.0 - 0.5 * progress);
                let time = after(speed.max(5.0));
                if let Some(ground) = ground.filter(|_| time <= fire.end) {
                    fire.nodes.push(next(time, None, ground));
                    continue;
                }
            }
            // Bare ground, or burnt out: the light goes on where the fire does not.
            fire.nodes.push(next(after(LIGHT_SPEED), Some(node.stopped.unwrap_or(node.time)), ground.unwrap_or(y)));
        }
    }

    /// Bring the texture to the window whose first tile is `base`.
    fn upload(&mut self, queue: &wgpu::Queue, base: [i32; 2]) {
        let slot = |key: [i32; 2]| (key[1].rem_euclid(TILES) * TILES + key[0].rem_euclid(TILES)) as u32;
        let inside = |key: &[i32; 2]| (0..2).all(|axis| (0..TILES).contains(&(key[axis] - base[axis])));
        let write = |slot: u32, data: &[[u32; 2]; 256]| queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture, mip_level: 0,
                origin: wgpu::Origin3d { x: slot % TILES as u32 * TILE as u32, y: slot / TILES as u32 * TILE as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(data),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TILE as u32 * 8), rows_per_image: Some(TILE as u32) },
            wgpu::Extent3d { width: TILE as u32, height: TILE as u32, depth_or_array_layers: 1 },
        );
        let tiles = &self.tiles;
        self.resident.retain(|slot, key| {
            let kept = inside(key) && tiles.contains_key(key);
            if !kept { write(*slot, &[[0; 2]; 256]); }
            kept
        });
        for (key, tile) in tiles.iter().filter(|(key, _)| inside(key)) {
            let slot = slot(*key);
            if self.resident.insert(slot, *key) == Some(*key) && !self.dirty.contains(key) { continue; }
            write(slot, &std::array::from_fn(|index| tile[index].encoded()));
        }
        self.dirty.clear();
    }
}

/// The blast's scorched contour (Tesseract's rasterizeBurnEvent) over the grass near it.
fn ignite(cover: &mut GrassCover, source: &[GrassPatch], center: Vec3, radius: f32, time: i32) -> Option<Fire> {
    let padding = 10.0 * TESSERACT_UNIT;
    let seed = hash(time as u32 ^ center.x.to_bits() ^ center.z.to_bits());
    let phase = unit(seed);
    let reach = radius * 1.4 + padding;
    let range = |at: f32| ((at - reach) / CELL).floor() as i32..=((at + reach) / CELL).ceil() as i32;
    let mut nodes = BinaryHeap::new();
    for z in range(center.z) { for x in range(center.x) {
        let offset = Vec2::new((x as f32 + 0.5) * CELL - center.x, (z as f32 + 0.5) * CELL - center.z);
        let angle = offset.y.atan2(offset.x);
        let jitter = unit(combine(combine(seed, x as u32), z as u32)) * 2.0 - 1.0;
        let contour = 0.55 * (angle * 5.0 + phase * std::f32::consts::TAU).sin()
            + 0.30 * (angle * 9.0 - phase * 4.976).sin() + 0.15 * jitter;
        let r = (radius * (1.0 + 0.4 * contour) + padding).max(0.0);
        let distance = offset.length();
        if distance >= r { continue; }
        // In reach of the blast itself, not only above or below it.
        let Some(ground) = cover.ground(source, x, z, center.y).filter(|ground| (ground - center.y).abs() <= radius) else { continue };
        nodes.push(Reverse(Node {
            time: time.saturating_add((distance / r * PROPAGATE as f32) as i32), stopped: None, x, z, y: ground.round() as i32,
        }));
    }}
    (!nodes.is_empty()).then(|| Fire { nodes, start: time, end: time.saturating_add(PROPAGATE + SPREAD_MS), seed })
}

/// Two octaves of billow noise, 0..1 (glsl-studies fn-053 `billowFbm`, MIT, © 2026
/// Gökay Aydoğan): creases where the fire hangs back, lobes where it runs ahead.
fn billow(p: Vec2, seed: u32) -> f32 {
    let octave = |p: Vec2, seed: u32| {
        let cell = p.floor();
        let f = p - cell;
        let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
        let corner = |dx: i32, dz: i32| unit(combine(combine(seed, (cell.x as i32 + dx) as u32), (cell.y as i32 + dz) as u32));
        let row = |dz| corner(0, dz) + (corner(1, dz) - corner(0, dz)) * f.x;
        (2.0 * (row(0) + (row(1) - row(0)) * f.y) - 1.0).abs()
    };
    (octave(p, seed) * 2.0 + octave(p * 2.3, seed ^ 0x5bd1)) / 3.0
}

fn hash(mut n: u32) -> u32 { n ^= n>>16; n=n.wrapping_mul(0x7feb352d); n^=n>>15; n=n.wrapping_mul(0x846ca68b); n^(n>>16) }
fn combine(s:u32,v:u32)->u32 { hash(s^v.wrapping_add(0x9e3779b9).wrapping_add(s<<6).wrapping_add(s>>2)) }
pub(super) fn unit(n:u32)->f32 { (hash(n)&0xffffff) as f32/16777216.0 }
