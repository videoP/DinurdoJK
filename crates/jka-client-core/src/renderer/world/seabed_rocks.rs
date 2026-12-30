//! Rocks, pebbles and shell grit on the ocean's bed (r_seabed): instanced stones on the ground seabed.slang paints.
//! Purely cosmetic; never modifies BSP or collision, so no stone stands higher than half a metre.
//! Ported from Tidewater (MIT, ocean/reef/LICENSE-Tidewater.txt): RockGeometry.js, Rocks.js, DebrisShapes.js and
//! PebbleField.js. Its pebbles stop at the waterline and its masks are baked from its island; here the shader's
//! own masks place them.
use super::reef::{cell, index_ground, is_solid, next_picture, to_jka, under_water, CoralLight, CoralLightKey, Frame, Piece, Rng, CELL,
    LIGHT_SECONDS, SHADOW_STEP, SHADOW_STREAM_SECONDS};
use crate::ocean::{volume::ocean_brushes, FishShadowWindow, WaterVolume, CORAL_SPAN_M, OCEAN_UNITS_PER_METER as U};
use crate::renderer::{life_shadows::CoralPicture, lighting::seabed::{detail_noise, hash2, smoothstep}};
use crate::renderer::{lighting::shadow_resources::TidewaterReceiverBinding, screen_slang::{self, ScreenShader}};
use crate::scene::{DirectionalSun, DrawBatch, GpuVertex};
use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat4, Quat, Vec3};
use jka_assets::bsp::Visibility;
use jka_movement::CollisionWorld;
use std::{collections::{BTreeMap, HashMap}, f32::consts::TAU, ops::Range, time::Instant};
use wgpu::util::DeviceExt;

type Key = (i32, i32);
/// Pebble trials per square metre at r_seabed 1 (PebbleField.js: 212 slots in 16 m²), and what a cell may hold.
const PEBBLES: f32 = 13.25;
const MAX_CELL_PEBBLES: f32 = 2400.0;
/// Rock trials per square metre at r_seabed 1.
const ROCKS: f32 = 0.6;
/// Radius of the largest rock: with its stretch it stands under half a metre out of the bed.
const MAX_ROCK: f32 = 0.42;
/// Metres at which the grit, the cobbles and a rock (in radii) have shrunk to nothing (`shrink` in the shader).
const GRIT_RANGE: f32 = 15.0;
const COBBLE_RANGE: f32 = 24.0;
const ROCK_RANGE_RADII: f32 = 250.0;
/// No rock is seen past this.
const RANGE: f32 = MAX_ROCK * ROCK_RANGE_RADII;
/// Radii at which a rock switches to its coarse mesh.
const ROCK_NEAR_RADII: f32 = 30.0;
/// Metres the eye moves before what it sees is chosen again.
const EYE_STEP: f32 = 0.5;
/// Smaller rocks cast no shadow: their map's texels are 3 cm.
const CASTER_RADIUS: f32 = 0.08;
/// Longest time a frame spends on new cells.
const STREAM_SECONDS: f32 = 0.001;
/// Cells whose light is read again in a frame after the map's light changed.
const RELIT_PER_FRAME: usize = 4;

// Meshes: pebbles, cobbles, shell grit, near rocks, far rocks.
const PEBBLE: usize = 0;
const COBBLE: usize = 4;
const CHIP: usize = 8;
const ROCK: usize = 11;
const ROCK_SHAPES: usize = 4;
const ROCK_FAR: usize = ROCK + ROCK_SHAPES;
const MESHES: usize = ROCK_FAR + ROCK_SHAPES;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    /// The ground under the stone, metres, and its radius.
    origin_radius: [f32; 4],
    q: [i16; 4],
    /// Stretch / 2, lift of the centre over the ground in half heights.
    shape: [u8; 4],
    /// Kind / 3, palette, seed.
    info: [u8; 4],
    /// The map's ambient light, linear; the shadow's strength.
    ambient: [u8; 4],
}
const INSTANCE: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Instance>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Snorm16x4, 5 => Unorm8x4, 6 => Unorm8x4, 7 => Unorm8x4] };
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex { position: [f32; 3], normal: [f32; 3], ao: f32 }
const VERTEX: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32] };

fn unorm(v: f32) -> u8 { (v.clamp(0.0, 1.0) * 255.0).round() as u8 }

/// What the ground is where a stone would lie, as seabed.slang paints it.
struct Ground { cover: f32, meadow: f32, rubble: f32, cluster: f32 }
impl Ground {
    /// `at`: metres; `up`: the ground normal's upward part.
    fn at(at: Vec3, depth: f32, up: f32) -> Self {
        let tap = |cos: f32, sin: f32, tile: f32, offset: f32|
            detail_noise([(cos * at.x - sin * at.z) / tile + offset, (sin * at.x + cos * at.z) / tile + offset]);
        let medium = tap(0.267_498_83, 0.963_558_2, 6.7, 0.21);
        let broad = tap(-0.504_846_1, 0.863_209_4, 47.0, 0.0);
        // seabed_cover.
        let edge = depth + (medium - 0.5) * 0.9 + (broad - 0.5) * 0.6;
        let cover = smoothstep(0.2, 1.0, edge) * smoothstep(0.02, 0.2, depth) * smoothstep(0.62, 0.8, up + (medium - 0.5) * 0.2);
        // seabed_surface.
        let noise = |v: f32| (v - 0.5) / 0.55;
        let (b, m) = (noise(broad), noise(medium));
        let dj = depth + b * 1.1 + m * 0.3;
        let window = smoothstep(1.7, 2.8, dj) * (1.0 - smoothstep(8.5, 12.5, dj)) * smoothstep(1.2, 1.6, depth);
        let f = noise(tap(0.921_061, 0.389_418_34, 120.0, 0.13)) + b * 0.22 + m * 0.08 + 0.12 * (1.0 - (depth - 5.5).abs() / 4.0);
        let hole = smoothstep(0.42, 0.62, noise(tap(-0.128_844_5, 0.991_664_8, 31.0, 0.61)) * 1.4 + m * 0.15);
        let meadow = smoothstep(0.1, 0.3, f) * window * (1.0 - hole * 0.95);
        let rubble = smoothstep(0.42, 0.56, noise(tap(-0.970_958_2, 0.239_249_33, 52.0, 0.37)) * 1.6 + m * 0.3)
            * smoothstep(1.8, 3.0, depth) * (1.0 - smoothstep(11.0, 14.0, depth)) * (1.0 - meadow * 0.6);
        // Loose stones gather in patches a few metres across.
        let cluster = smoothstep(0.52, 0.66, tap(0.764_842_2, 0.644_217_7, 17.0, 0.83));
        Self { cover, meadow, rubble, cluster }
    }
    fn pebbles(&self) -> f32 { (0.10 + 0.3 * self.cluster + 0.6 * self.rubble).min(1.0) * self.cover * (1.0 - self.meadow * 0.9) }
    fn rocks(&self) -> f32 { (0.012 + 0.06 * self.cluster + 0.55 * self.rubble).min(1.0) * self.cover * (1.0 - self.meadow * 0.8) }
}

struct Cell {
    /// By shape.
    rocks: Vec<(usize, Instance)>,
    /// By mesh, once the eye has come near.
    pebbles: Option<Vec<(usize, Instance)>>,
    /// Around the stones and the ground, engine units.
    min: Vec3,
    max: Vec3,
    clusters: Vec<Option<usize>>,
    /// The `light_pass` that lit the stones.
    lit: u64,
}

struct Site { at: Vec3, normal: Vec3, depth: f32 }

/// A random spot on the cell's ground under the sea. None on dry ground.
fn site(rng: &mut Rng, pieces: &[Piece], sea: &[WaterVolume]) -> Option<Site> {
    let pick = rng.next() * pieces.last()?.cumulative_area;
    let piece = &pieces[pieces.partition_point(|p| p.cumulative_area <= pick).min(pieces.len() - 1)];
    let [a, b, c] = piece.vertices;
    let (mut r, mut s) = (rng.next(), rng.next());
    if r + s > 1.0 { (r, s) = (1.0 - r, 1.0 - s); }
    let p = a + (b - a) * r + (c - a) * s;
    let probe = p + Vec3::Y * 2.0;
    let level = sea.iter().filter(|v| (0..3).all(|axis| probe[axis] >= v.minimum[axis] && probe[axis] <= v.maximum[axis]))
        .map(|v| v.maximum[1]).fold(f32::NEG_INFINITY, f32::max);
    let depth = (level - p.y) / U;
    (depth.is_finite() && depth > 0.05).then_some(Site { at: p, normal: piece.normal, depth })
}

/// `align`: how far the stone leans with the ground, `tilt`: radians it lies askew.
#[allow(clippy::too_many_arguments)]
fn stone(rng: &mut Rng, site: &Site, kind: u8, radius: f32, stretch: Vec3, lift: f32, palette: f32, align: f32, tilt: f32) -> Instance {
    let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::Y.lerp(site.normal, align).normalize_or(Vec3::Y));
    let askew = Quat::from_euler(EulerRot::YXZ, rng.next() * TAU, (rng.next() - 0.5) * tilt, (rng.next() - 0.5) * tilt);
    let at = site.at / U;
    Instance {
        origin_radius: [at.x, at.y, at.z, radius],
        q: (lean * askew).normalize().to_array().map(|v| (v * 32767.0).round() as i16),
        shape: [unorm(stretch.x * 0.5), unorm(stretch.y * 0.5), unorm(stretch.z * 0.5), unorm(lift)],
        info: [unorm(f32::from(kind) / 3.0), unorm(palette), unorm(rng.next()), 0],
        ambient: [0, 0, 0, 255],
    }
}

fn seed(key: Key, salt: u32) -> Rng {
    let hash = (key.0 as u32).wrapping_mul(0x9e37_79b9) ^ (key.1 as u32).wrapping_mul(0x85eb_ca6b);
    Rng((salt ^ hash).wrapping_mul(0x3c6e_f372) ^ 0xa54f_f53a)
}

fn grow_rocks(key: Key, pieces: &[Piece], sea: &[WaterVolume], collision: &mut CollisionWorld, visibility: Option<&Visibility>, amount: f32) -> Cell {
    let mut rng = seed(key, 0x524f_434b);
    let area = pieces.last().map_or(0.0, |p| p.cumulative_area);
    let mut rocks = Vec::new();
    // The ground's own box, so that a cell without rocks still shows its pebbles.
    let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    let mut clusters = Vec::new();
    for piece in pieces {
        for v in piece.vertices { (min, max) = (min.min(v), max.max(v)); }
        let middle = (piece.vertices[0] + piece.vertices[1] + piece.vertices[2]) / 3.0 + Vec3::Y * 2.0;
        let cluster = visibility.and_then(|v| v.cluster_at(to_jka(middle)));
        if !clusters.contains(&cluster) { clusters.push(cluster); }
    }
    for _ in 0..(area * ROCKS * amount + rng.next()) as usize {
        let Some(site) = site(&mut rng, pieces, sea) else { continue };
        let ground = Ground::at(site.at / U, site.depth, site.normal.y);
        if rng.next() >= ground.rocks() { continue; }
        let size = rng.next();
        let radius = if ground.rubble > 0.3 { 0.08 + size * size * (MAX_ROCK - 0.08) } else { 0.06 + size.powi(3) * (MAX_ROCK * 0.8 - 0.06) };
        // It stays under water, and out of walls. Not `is_water`: a map's water may stop above its bed, and
        // `site` already found the surface over it, as the shader does.
        let radius = radius.min(site.depth * 0.45);
        if radius < 0.05 || is_solid(collision, site.at + Vec3::Y * (radius * 1.3 * U).max(2.0)) { continue; }
        // Rocks.js weights [3, 3, 1, 0]: the boulder twice, a block, a slab. The spire is for cliffs.
        let shape = match rng.next() * 7.0 { w if w < 1.5 => 0, w if w < 3.0 => 1, w if w < 6.0 => 2, _ => 3 };
        let stretch = Vec3::new(0.8 + rng.next() * 0.4, 0.75 + rng.next() * 0.5, 0.8 + rng.next() * 0.4);
        rocks.push((shape, stone(&mut rng, &site, 3, radius, stretch, 0.2, 0.0, 0.6, 0.5)));
    }
    Cell { rocks, pebbles: None, min: min - Vec3::splat(8.0), max: max + Vec3::splat(MAX_ROCK * 1.4 * U), clusters, lit: 0 }
}

fn grow_pebbles(key: Key, pieces: &[Piece], sea: &[WaterVolume], collision: &mut CollisionWorld, amount: f32) -> Vec<(usize, Instance)> {
    let mut rng = seed(key, 0x5045_4242);
    let area = pieces.last().map_or(0.0, |p| p.cumulative_area);
    let mut out = Vec::new();
    for _ in 0..(area * PEBBLES * amount + rng.next()).min(MAX_CELL_PEBBLES) as usize {
        let Some(site) = site(&mut rng, pieces, sea) else { continue };
        let ground = Ground::at(site.at / U, site.depth, site.normal.y);
        let density = ground.pebbles();
        if rng.next() >= density || is_solid(collision, site.at + Vec3::Y * 2.0) { continue; }
        // PebbleField.js: 18 cobbles, 44 chips and 150 small ones of 212; denser patches have smaller stones.
        let (pick, h2, h3, h4) = (rng.next() * 212.0, rng.next(), rng.next(), rng.next());
        let (kind, first, count, radius) = if pick < 18.0 { (1, COBBLE, CHIP - COBBLE, 0.03 + h2 * h2 * 0.06) }
            else if pick < 62.0 { (2, CHIP, ROCK - CHIP, 0.008 + h2 * 0.014) }
            else { (0, PEBBLE, COBBLE - PEBBLE, 0.007 + h2 * h2 * 0.017) };
        let chip = kind == 2;
        let stretch = Vec3::new(1.0 + h3 * 0.55, if chip { 0.28 } else { 0.42 + h4 * 0.38 }, 1.0);
        // Dark basalt, grey, pale limestone in the proportions of a mixed shore.
        let (dark, grey) = (0.4, 0.28);
        let tone = rng.next();
        let palette = if h4 < dark { 0.02 + tone * 0.28 } else if h4 < dark + grey { 0.32 + tone * 0.24 } else { 0.6 + tone * 0.37 };
        let shape = first + ((rng.next() * count as f32) as usize).min(count - 1);
        let tilt = if chip { 0.5 } else { 0.9 };
        out.push((shape, stone(&mut rng, &site, kind, radius * (1.15 - density * 0.3), stretch, if chip { 0.35 } else { 0.15 }, palette, 1.0, tilt)));
    }
    out
}

/// What a shadow map picture was made for.
#[derive(Clone, Copy, PartialEq)]
struct PictureKey { over: Option<u64>, anchor: [f32; 2], slope: [f32; 2], plane: f32, amount: f32, lit: Option<u64>, ready: usize }
#[derive(Default)]
struct Shadow {
    key: Option<PictureKey>,
    shown: Option<(FishShadowWindow, u64, Instant)>,
    draws: Vec<(usize, Range<u32>)>,
}

pub(in crate::renderer) struct SeabedRocks {
    pieces: BTreeMap<Key, Vec<Piece>>,
    sea: Vec<WaterVolume>,
    cells: HashMap<Key, Cell>,
    /// The cells in range of `centre`, nearest first.
    order: Vec<Key>,
    centre: Option<(Key, i32)>,
    /// The r_seabed the cells were grown at.
    amount: f32,
    /// Some cell of `order` still has to grow.
    growing: bool,
    light: Option<(CoralLightKey, Instant)>,
    light_pass: u64,
    /// The cells and the eye the instance buffer was filled for.
    shown: Vec<Key>,
    shown_from: Vec3,
    stale: bool,
    draws: Vec<(usize, Range<u32>)>,
    shadow: Shadow,
    gpu: Option<Gpu>,
}

/// The view `prepare_frame` draws.
pub(in crate::renderer) struct View<'a> {
    pub format: wgpu::TextureFormat, pub samples: u32,
    pub view_proj: Mat4, pub eye: Vec3, pub time: f32, pub sun: DirectionalSun, pub light: CoralLight<'a>,
    /// None: no PVS test.
    pub visibility: Option<(&'a Visibility, Option<usize>)>,
    /// r_seabed.
    pub amount: f32,
    /// How far the eye sees here, metres.
    pub range: f32,
}

impl SeabedRocks {
    /// Indexes the ground at world upload. None on a map without an ocean.
    pub(in crate::renderer) fn prepare(vertices: &[GpuVertex], batches: &[DrawBatch], water: &[WaterVolume]) -> Option<Self> {
        let sea = ocean_brushes(water);
        if sea.is_empty() { return None; }
        let pieces = index_ground(vertices, batches.iter().filter(|b| b.seabed), &sea);
        eprintln!("[SEABED] stones: {} cells of ground", pieces.len());
        if pieces.is_empty() { return None; }
        Some(Self { pieces, sea, cells: HashMap::new(), order: Vec::new(), centre: None, amount: 0.0, growing: false, light: None,
            light_pass: 0, shown: Vec::new(), shown_from: Vec3::ZERO, stale: true, draws: Vec::new(), shadow: Shadow::default(), gpu: None })
    }

    /// Grows the cells round the eye, nearest first.
    fn stream(&mut self, eye: Vec3, range: f32, amount: f32, visibility: Option<&Visibility>, collision: &mut CollisionWorld) {
        if self.amount != amount {
            self.amount = amount;
            self.cells.clear();
            self.centre = None;
            self.stale = true;
        }
        let (at, reach) = (cell(eye / U), (range / CELL).ceil() as i32);
        if self.centre != Some((at, reach)) {
            self.centre = Some((at, reach));
            let near = |k: &Key, margin: i32| (k.0 - at.0).abs() <= reach + margin && (k.1 - at.1).abs() <= reach + margin;
            self.cells.retain(|k, _| near(k, 4));
            self.order = (at.0 - reach..=at.0 + reach).flat_map(|x| (at.1 - reach..=at.1 + reach).map(move |z| (x, z)))
                .filter(|k| self.pieces.contains_key(k)).collect();
            self.order.sort_unstable_by_key(|k| (k.0 - at.0).pow(2) + (k.1 - at.1).pow(2));
            self.growing = true;
        }
        // The eye nears a cell's pebbles without leaving its own cell.
        let start = Instant::now();
        let eye_m = eye / U;
        let mut done = true;
        for &k in &self.order {
            let near = gap(k, eye_m) < COBBLE_RANGE;
            if !near && !self.growing { continue; }
            let grown = self.cells.get(&k);
            if grown.is_some_and(|c| c.pebbles.is_some() || !near) { continue; }
            if start.elapsed().as_secs_f32() > STREAM_SECONDS { done = false; break; }
            let pieces = &self.pieces[&k];
            let cell = self.cells.entry(k).or_insert_with(|| grow_rocks(k, pieces, &self.sea, collision, visibility, amount));
            if near {
                cell.pebbles = Some(grow_pebbles(k, pieces, &self.sea, collision, amount));
                cell.lit = 0;
            }
            self.stale = true;
        }
        self.growing &= !done;
    }

    pub(in crate::renderer) fn prepare_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &View,
        collision: Option<&mut CollisionWorld>, detail: &wgpu::TextureView, receiver: &TidewaterReceiverBinding) {
        let Some(collision) = collision.filter(|_| view.amount > 0.0) else { self.draws.clear(); return };
        let range = view.range.clamp(COBBLE_RANGE, RANGE);
        self.stream(view.eye, range, view.amount, view.visibility.map(|v| v.0), collision);
        let key = view.light.key();
        if self.light.as_ref().is_none_or(|(held, at)| *held != key && at.elapsed().as_secs_f32() >= LIGHT_SECONDS) {
            self.light = Some((key, Instant::now()));
            self.light_pass += 1;
        }
        let gpu = match self.gpu.take() {
            Some(gpu) if gpu.format == view.format && gpu.samples == view.samples => gpu,
            _ => { self.stale = true; Gpu::new(device, view.format, view.samples, detail, receiver) }
        };
        let gpu = self.gpu.insert(gpu);
        gpu.sync(device, detail, receiver);

        let eye = view.eye / U;
        let frustum = crate::renderer::lighting::local_shadows::ClipFrustum::from_view_proj(view.view_proj);
        let mut visible = Vec::with_capacity(self.shown.len());
        let mut relit = 0;
        for &k in &self.order {
            if gap(k, eye) > range { continue; }
            let Some(cell) = self.cells.get_mut(&k) else { continue };
            if cell.rocks.is_empty() && cell.pebbles.as_ref().is_none_or(Vec::is_empty) { continue; }
            if !frustum.intersects_aabb(cell.min.to_array(), cell.max.to_array()) { continue; }
            if view.visibility.is_some_and(|(v, from)| !cell.clusters.iter().any(|&to| v.r_in_pvs(from, to))) { continue; }
            if cell.lit == 0 || (cell.lit != self.light_pass && relit < RELIT_PER_FRAME) {
                if cell.lit != 0 { relit += 1; }
                cell.lit = self.light_pass;
                for (_, stone) in cell.rocks.iter_mut().chain(cell.pebbles.iter_mut().flatten()) {
                    let [x, y, z, radius] = stone.origin_radius;
                    let [r, g, b, _] = view.light.ambient((Vec3::new(x, y, z) + Vec3::Y * radius.max(0.05)) * U);
                    stone.ambient = [r, g, b, 255];
                }
                self.stale = true;
            }
            visible.push(k);
        }
        if self.stale || visible != self.shown || eye.distance(self.shown_from) > EYE_STEP {
            self.stale = false;
            self.shown_from = eye;
            let mut groups: [Vec<Instance>; MESHES] = std::array::from_fn(|_| Vec::new());
            for k in &visible {
                let cell = &self.cells[k];
                for (shape, stone) in &cell.rocks {
                    let radii = Vec3::from_slice(&stone.origin_radius).distance(eye) / stone.origin_radius[3];
                    if radii > ROCK_RANGE_RADII + EYE_STEP / stone.origin_radius[3] { continue; }
                    groups[if radii < ROCK_NEAR_RADII { ROCK } else { ROCK_FAR } + shape].push(*stone);
                }
                let gap = gap(*k, eye) - EYE_STEP;
                if gap > COBBLE_RANGE { continue; }
                for (mesh, stone) in cell.pebbles.iter().flatten() {
                    if gap < GRIT_RANGE || (COBBLE..CHIP).contains(mesh) { groups[*mesh].push(*stone); }
                }
            }
            self.shown = visible;
            self.draws.clear();
            let mut all = Vec::with_capacity(groups.iter().map(Vec::len).sum());
            for (mesh, group) in groups.iter().enumerate().filter(|(_, group)| !group.is_empty()) {
                let start = all.len() as u32;
                all.extend_from_slice(group);
                self.draws.push((mesh, start..all.len() as u32));
            }
            fill(device, queue, &mut gpu.instances, &all);
        }
        if self.draws.is_empty() { return; }
        let (light, beam) = under_water(-Vec3::from_array(view.sun.direction).normalize_or_zero());
        let frame = Frame { view_proj: view.view_proj.to_cols_array_2d(), eye_time: [eye.x, eye.y, eye.z, view.time],
            sun: [light.x, light.y, light.z, (view.sun.intensity / 100.0).clamp(0.0, 2.0) * beam],
            sun_color: [view.sun.color[0], view.sun.color[1], view.sun.color[2], 0.0],
            wind: [0.0, f32::from(u8::from(view.format != wgpu::TextureFormat::Rgba16Float)), 0.0, 0.0] };
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&frame));
    }

    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(gpu) = self.gpu.as_ref().filter(|_| !self.draws.is_empty()) else { return };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.bind, &[]);
        pass.set_bind_group(1, &gpu.receiver_bind, &[]);
        gpu.submit(pass, &gpu.instances, &self.draws);
    }

    /// Adds the rocks to the corals' shadow map picture, or makes one round the eye when the corals have none
    /// (`ReefMap::prepare_shadow`, which explains `slope`, `plane` and `sun_share`). After `prepare_frame`.
    pub(in crate::renderer) fn prepare_shadow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, corals: Option<CoralPicture>, eye: Vec3,
        slope: [f32; 2], plane: f32, sun_share: Option<&dyn Fn(Vec3) -> f32>) -> Option<CoralPicture> {
        let Some(gpu) = self.gpu.as_mut().filter(|_| self.amount > 0.0) else { self.shadow.draws.clear(); return corals };
        let format = if sun_share.is_some() { crate::ocean::DECAL_FORMAT } else { crate::ocean::FISH_SHADOW_FORMAT };
        let shadow = &mut self.shadow;
        let eye_m = eye / U;
        let held = shadow.key;
        let anchor = match (corals, held) {
            (Some((window, ..)), _) => [window.at[0], window.at[1]],
            (None, Some(k)) if (k.anchor[0] - eye_m.x).hypot(k.anchor[1] - eye_m.z) < SHADOW_STEP => k.anchor,
            _ => [eye_m.x, eye_m.z],
        };
        let slope = held.filter(|k| (k.slope[0] - slope[0]).hypot(k.slope[1] - slope[1]) < 0.003).map_or(slope, |k| k.slope);
        let reach = ((CORAL_SPAN_M * 0.5 + 10.0 * slope[0].hypot(slope[1])) / CELL).ceil() as i32;
        let middle = cell(Vec3::new(anchor[0], 0.0, anchor[1]));
        let keys = (middle.0 - reach..=middle.0 + reach).flat_map(|x| (middle.1 - reach..=middle.1 + reach).map(move |z| (x, z)));
        let cells: Vec<&Cell> = keys.filter_map(|k| self.cells.get(&k)).collect();
        let key = PictureKey { over: corals.map(|c| c.2), anchor, slope, plane, amount: self.amount,
            lit: sun_share.map(|_| self.light_pass), ready: cells.len() };
        let now = Instant::now();
        if let (Some(held), Some((window, id, at))) = (held.filter(|_| gpu.shadow.as_ref().is_some_and(|s| s.format == format)), shadow.shown) {
            let streaming = self.growing && PictureKey { ready: key.ready, ..held } == key
                && now.duration_since(at).as_secs_f32() < SHADOW_STREAM_SECONDS;
            if held == key || streaming { return if shadow.draws.is_empty() { corals } else { Some((window, plane, id)) }; }
        }
        let plane_m = plane / U;
        let mut casters: Vec<(usize, Instance)> = cells.iter().flat_map(|c| &c.rocks)
            .filter(|(_, stone)| stone.origin_radius[3] >= CASTER_RADIUS).copied().collect();
        let window = corals.map_or_else(|| {
            let height = if casters.is_empty() { eye_m.y } else { casters.iter().map(|c| c.1.origin_radius[1]).sum::<f32>() / casters.len() as f32 };
            FishShadowWindow::corals(Vec3::new(anchor[0], height - plane_m, anchor[1]), slope)
        }, |c| c.0);
        casters.retain_mut(|(_, stone)| {
            let [x, y, z, radius] = stone.origin_radius;
            if !window.holds(Vec3::new(x, y - plane_m, z), radius * 1.4) { return false; }
            let strength = sun_share.map_or(1.0, |share| share((Vec3::new(x, y, z) + Vec3::Y * radius) * U));
            stone.ambient[3] = unorm(strength);
            strength >= 0.02
        });
        casters.sort_unstable_by_key(|c| c.0);
        shadow.draws.clear();
        for (i, (shape, _)) in casters.iter().enumerate() {
            match shadow.draws.last_mut() {
                Some((mesh, run)) if *mesh == ROCK_FAR + shape => run.end += 1,
                _ => shadow.draws.push((ROCK_FAR + shape, i as u32..i as u32 + 1)),
            }
        }
        let instances: Vec<Instance> = casters.iter().map(|c| c.1).collect();
        gpu.prepare_shadow(device, queue, &instances, &window, plane_m, format);
        let id = next_picture();
        shadow.key = Some(key);
        shadow.shown = Some((window, id, now));
        if shadow.draws.is_empty() { corals } else { Some((window, plane, id)) }
    }

    /// Into the picture `prepare_shadow` returned, beside the corals.
    pub(in crate::renderer) fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((gpu, shadow)) = self.gpu.as_ref().and_then(|g| g.shadow.as_ref().map(|s| (g, s))) else { return };
        if self.shadow.draws.is_empty() { return; }
        pass.set_pipeline(&shadow.pipeline);
        pass.set_bind_group(0, &shadow.bind, &[]);
        gpu.submit(pass, &shadow.instances, &self.shadow.draws);
    }
}

/// Metres from the eye to the cell's nearest side.
fn gap(k: Key, eye: Vec3) -> f32 {
    let along = |at: f32, low: f32| (low - at).max(at - low - CELL).max(0.0);
    along(eye.x, k.0 as f32 * CELL).hypot(along(eye.z, k.1 as f32 * CELL))
}

struct ShadowGpu { format: wgpu::TextureFormat, pipeline: wgpu::RenderPipeline, uniform: wgpu::Buffer, bind: wgpu::BindGroup, instances: wgpu::Buffer }
struct Gpu {
    format: wgpu::TextureFormat, samples: u32,
    shader: wgpu::ShaderModule, pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer, indices: wgpu::Buffer, meshes: Vec<(Range<u32>, i32)>,
    instances: wgpu::Buffer, uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout, bind: wgpu::BindGroup, detail: wgpu::TextureView,
    receiver_layout: wgpu::BindGroupLayout, receiver_bind: wgpu::BindGroup, receiver_generation: Option<u64>,
    shadow: Option<ShadowGpu>,
}

fn instance_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("Seabed stones"),
        size: (count.next_power_of_two().max(256) * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}
fn fill(device: &wgpu::Device, queue: &wgpu::Queue, buffer: &mut wgpu::Buffer, stones: &[Instance]) {
    if stones.is_empty() { return; }
    if buffer.size() < std::mem::size_of_val(stones) as u64 { *buffer = instance_buffer(device, stones.len()); }
    queue.write_buffer(buffer, 0, bytemuck::cast_slice(stones));
}
fn frame_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some("Seabed stones frame"), size: std::mem::size_of::<Frame>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}

impl Gpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32, detail: &wgpu::TextureView, receiver: &TidewaterReceiverBinding) -> Self {
        let (mut vertices, mut indices, mut meshes) = (Vec::<Vertex>::new(), Vec::<u32>::new(), Vec::with_capacity(MESHES));
        for mesh in meshes_in_order() {
            let start = indices.len() as u32;
            indices.extend_from_slice(&mesh.1);
            meshes.push((start..indices.len() as u32, vertices.len() as i32));
            vertices.extend_from_slice(&mesh.0);
        }
        let buffer = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let vertices = buffer("Seabed stone vertices", bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX);
        let indices = buffer("Seabed stone indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX);
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Seabed stones"), entries: &[
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
        ] });
        // The stones read the light maps per vertex (reef_tw::stillLight).
        let receiver_entries: Vec<_> = TidewaterReceiverBinding::layout_entries(0, [11, 12]).into_iter()
            .map(|entry| wgpu::BindGroupLayoutEntry { visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ..entry }).collect();
        let receiver_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Seabed stones receiver"), entries: &receiver_entries });
        let uniform = frame_buffer(device);
        let bind = Self::bind(device, &layout, &uniform, detail);
        let receiver_bind = Self::bind_receiver(device, &receiver_layout, receiver);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Seabed stones"),
            bind_group_layouts: &[Some(&layout), Some(&receiver_layout)], immediate_size: 0 });
        let shader = crate::renderer::slang_source::no_module(device);
        let pipeline = screen_slang::render(device, ScreenShader::SeabedRocks, &wgpu::RenderPipelineDescriptor {
            label: Some("Seabed stones"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), buffers: &[Some(VERTEX), Some(INSTANCE)], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: crate::renderer::depth_format(), depth_write_enabled: Some(true),
                depth_compare: Some(crate::renderer::camera_depth_compare()), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() }, multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        Self { format, samples, shader, pipeline, vertices, indices, meshes, instances: instance_buffer(device, 0), uniform, layout, bind,
            detail: detail.clone(), receiver_layout, receiver_bind, receiver_generation: receiver.generation(), shadow: None }
    }

    fn bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, uniform: &wgpu::Buffer, detail: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Seabed stones"), layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(detail) },
        ] })
    }
    fn bind_receiver(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, receiver: &TidewaterReceiverBinding) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Seabed stones receiver"), layout, entries: &receiver.entries(0, [11, 12]) })
    }
    fn sync(&mut self, device: &wgpu::Device, detail: &wgpu::TextureView, receiver: &TidewaterReceiverBinding) {
        if self.receiver_generation != receiver.generation() {
            self.receiver_bind = Self::bind_receiver(device, &self.receiver_layout, receiver);
            self.receiver_generation = receiver.generation();
        }
        if self.detail != *detail {
            self.bind = Self::bind(device, &self.layout, &self.uniform, detail);
            self.detail = detail.clone();
            self.shadow = None;
        }
    }

    fn submit(&self, pass: &mut wgpu::RenderPass<'_>, instances: &wgpu::Buffer, draws: &[(usize, Range<u32>)]) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (mesh, instances) in draws {
            let (indices, base) = &self.meshes[*mesh];
            pass.draw_indexed(indices.clone(), *base, instances.clone());
        }
    }

    fn prepare_shadow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, casters: &[Instance], window: &FishShadowWindow, plane: f32, format: wgpu::TextureFormat) {
        if self.shadow.as_ref().is_none_or(|s| s.format != format) {
            // Group 0 alone: the receiver reads the map this pass writes.
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Seabed stone shadows"),
                bind_group_layouts: &[Some(&self.layout)], immediate_size: 0 });
            // The highest caster wins, as with the corals.
            let max = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
            let pipeline = screen_slang::render(device, ScreenShader::SeabedRocksShadow, &wgpu::RenderPipelineDescriptor {
                label: Some("Seabed stone shadows"), layout: Some(&layout),
                vertex: wgpu::VertexState { module: &self.shader, entry_point: Some("vs_shadow"), buffers: &[Some(VERTEX), Some(INSTANCE)], compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &self.shader, entry_point: Some("fs_shadow"), compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: max, alpha: max }), write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() }, depth_stencil: None,
                multisample: Default::default(), multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
            });
            let uniform = frame_buffer(device);
            let bind = Self::bind(device, &self.layout, &uniform, &self.detail);
            self.shadow = Some(ShadowGpu { format, pipeline, uniform, bind, instances: instance_buffer(device, casters.len()) });
        }
        let Some(shadow) = self.shadow.as_mut() else { return };
        fill(device, queue, &mut shadow.instances, casters);
        let frame = Frame { eye_time: window.at, sun: [window.slope[0], window.slope[1], plane, 0.0], ..Zeroable::zeroed() };
        queue.write_buffer(&shadow.uniform, 0, bytemuck::bytes_of(&frame));
    }
}

// ---- Shapes. Unit radius, y up, wound outward.

type Shape = (Vec<Vertex>, Vec<u32>);

fn meshes_in_order() -> Vec<Shape> {
    let mut out: Vec<Shape> = (0..COBBLE).map(|k| pebble(20 + k, 0, if k % 3 == 0 { 0.8 } else { 0.1 })).collect();
    out.extend((0..CHIP - COBBLE).map(|k| pebble(30 + k, 1, if k % 2 == 1 { 0.5 } else { 0.05 })));
    out.extend((0..ROCK - CHIP).map(chip));
    for detail in [3, 2] { out.extend((0..ROCK_SHAPES).map(|k| rock(k, detail))); }
    out
}

fn icosphere(detail: u32) -> (Vec<Vec3>, Vec<u32>) {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [[-1.0, t, 0.0], [1.0, t, 0.0], [-1.0, -t, 0.0], [1.0, -t, 0.0], [0.0, -1.0, t], [0.0, 1.0, t],
        [0.0, -1.0, -t], [0.0, 1.0, -t], [t, 0.0, -1.0], [t, 0.0, 1.0], [-t, 0.0, -1.0], [-t, 0.0, 1.0]]
        .map(|p| Vec3::from_array(p).normalize()).to_vec();
    let mut faces: Vec<u32> = vec![0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8,
        3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5, 2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1];
    for _ in 0..detail {
        let mut halves = HashMap::new();
        let mut middle = |a: u32, b: u32| *halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
            points.push(((points[a as usize] + points[b as usize]) * 0.5).normalize());
            points.len() as u32 - 1
        });
        faces = faces.chunks_exact(3).flat_map(|f| {
            let [a, b, c] = [f[0], f[1], f[2]];
            let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
            [a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca]
        }).collect();
    }
    (points, faces)
}

fn smooth_normals(points: &[Vec3], faces: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; points.len()];
    for f in faces.chunks_exact(3) {
        let [a, b, c] = [f[0], f[1], f[2]].map(|i| i as usize);
        let n = (points[b] - points[a]).cross(points[c] - points[a]);
        for i in [a, b, c] { normals[i] += n; }
    }
    normals.into_iter().map(Vec3::normalize_or_zero).collect()
}

fn shape(points: &[Vec3], normals: &[Vec3], ao: impl Fn(usize) -> f32, faces: Vec<u32>) -> Shape {
    (points.iter().zip(normals).enumerate().map(|(i, (p, n))| Vertex { position: p.to_array(), normal: n.to_array(), ao: ao(i) }).collect(), faces)
}

/// DebrisShapes.js `stonePart`: a lumpy pebble, `angular` 0..1 of it broken flat.
fn pebble(variant: usize, detail: u32, angular: f32) -> Shape {
    let s = variant as i32 * 17 + 3;
    let hash1 = |n: f64| { let v = (n * 127.1 + 311.7).sin() * 43758.5453; (v - v.floor()) as f32 };
    let hash3 = |i: i32, j: i32, k: i32, s: i32| {
        let sum = i64::from(i) * 374_761_393 + i64::from(j) * 668_265_263 + i64::from(k) * 1_440_662_683 + i64::from(s) * 2_147_483_647;
        let mut h = sum as i32 as u32;
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        h ^= h >> 16;
        (f64::from(h) / 4_294_967_296.0) as f32
    };
    let planes: Vec<(Vec3, f32)> = (0..(angular * 6.0).round() as i32).map(|k| {
        let (s, k) = (f64::from(s), f64::from(k));
        let u = hash1(s + k * 3.1) * 2.0 - 1.0;
        let (sin, cos) = (hash1(s + k * 5.7) * TAU).sin_cos();
        let r = (1.0 - u * u).sqrt();
        (Vec3::new(r * cos, u * 0.7, r * sin), 0.68 + hash1(s + k * 9.3) * 0.22)
    }).collect();
    let (unit, faces) = icosphere(detail);
    let offset = s as f32;
    let points: Vec<Vec3> = unit.iter().map(|&v| {
        let broad = value_noise(Vec3::new(v.x * 1.3 + offset, v.y * 1.3, v.z * 1.3), |i, j, k| hash3(i, j, k, s));
        let fine = value_noise(Vec3::new(v.x * 3.1, v.y * 3.1 + offset, v.z * 3.1), |i, j, k| hash3(i, j, k, s + 1));
        let mut r = 1.0 + 0.13 * broad + 0.05 * fine;
        for &(normal, distance) in &planes {
            let d = v.dot(normal);
            if d > 0.05 {
                // A flat face with a rounded edge.
                let (rp, k) = (distance / d, 0.08);
                let h = (0.5 + 0.5 * (rp - r) / k).clamp(0.0, 1.0);
                r = rp + (r - rp) * h - k * h * (1.0 - h);
            }
        }
        v * r
    }).collect();
    let normals = smooth_normals(&points, &faces);
    shape(&points, &normals, |_| 1.0, faces)
}

/// Value noise on the integer lattice, -1..1.
fn value_noise(p: Vec3, hash: impl Fn(i32, i32, i32) -> f32) -> f32 {
    let base = p.floor();
    let f = p - base;
    let w = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let at = |a: i32, b: i32, c: i32| hash(base.x as i32 + a, base.y as i32 + b, base.z as i32 + c);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let layer = |c: i32| mix(mix(at(0, 0, c), at(1, 0, c), w.x), mix(at(0, 1, c), at(1, 1, c), w.x), w.y);
    mix(layer(0), layer(1), w.z) * 2.0 - 1.0
}

/// PebbleField.js `chipPart`: a flat, slightly domed flake with a ragged outline.
fn chip(variant: usize) -> Shape {
    const SIDES: usize = 6;
    let mut points = vec![Vec3::new(0.0, 0.3, 0.0)];
    for k in 0..SIDES {
        let angle = (k as f32 + ((variant * 7 + k * 3) % 5) as f32 * 0.12) / SIDES as f32 * TAU;
        let r = 0.65 + ((variant * 13 + k * 7) % 9) as f32 / 9.0 * 0.45;
        points.push(Vec3::new(angle.cos() * r, 0.0, angle.sin() * r));
    }
    let faces: Vec<u32> = (0..SIDES).flat_map(|k| [0, 1 + ((k + 1) % SIDES) as u32, 1 + k as u32]).collect();
    // Rounded edges read softer.
    let normals: Vec<Vec3> = smooth_normals(&points, &faces).into_iter().map(|n| (n + Vec3::Y * 0.6).normalize()).collect();
    shape(&points, &normals, |_| 1.0, faces)
}

/// RockGeometry.js: an icosphere cut by random fracture planes and roughened. Both details are cut alike.
fn rock(variant: usize, detail: u32) -> Shape {
    struct Style { scale: Vec3, planes: i32, cut: [f32; 2], soft: f32, rough: f32 }
    let style = match variant {
        0 | 1 => Style { scale: Vec3::new(1.0, 0.8, 0.9), planes: 10, cut: [0.62, 0.88], soft: 0.08, rough: 0.06 },
        2 => Style { scale: Vec3::new(1.1, 0.9, 0.95), planes: 13, cut: [0.58, 0.8], soft: 0.04, rough: 0.045 },
        _ => Style { scale: Vec3::new(1.35, 0.55, 1.0), planes: 11, cut: [0.6, 0.86], soft: 0.05, rough: 0.045 },
    };
    let seed = 17 + variant as i32 * 101;
    let mut planes: Vec<(Vec3, f32)> = (0..style.planes).map(|i| {
        let (sin, cos) = (hash2(seed, i, 1) * TAU).sin_cos();
        let y = (hash2(seed, i, 2) * 2.0 - 1.0) * 0.85;
        let r = (1.0 - y * y).sqrt();
        (Vec3::new(cos * r, y, sin * r), style.cut[0] + (style.cut[1] - style.cut[0]) * hash2(seed, i, 3))
    }).collect();
    // A flat base, so that it sits on the ground.
    planes.push((Vec3::NEG_Y, 0.62 + 0.15 * hash2(seed, 99, 4)));
    let noise = |p: Vec3, s: i32| value_noise(p, |i, j, k| hash2(i.wrapping_mul(73).wrapping_add(k.wrapping_mul(19_349_663)),
        j.wrapping_mul(31).wrapping_add(k.wrapping_mul(83_492_791)), s));
    let offset = seed as f32;
    let (unit, faces) = icosphere(detail);
    let points: Vec<Vec3> = unit.iter().map(|&v| {
        let cut = planes.iter().map(|&(n, d)| (v.dot(n), d)).filter(|&(c, _)| c > 1e-3).fold(1.6f32, |r, (c, d)| r.min(d / c));
        let h = (style.soft - (1.0 - cut).abs()).max(0.0) / style.soft;
        let mut r = cut.min(1.0) - h * h * style.soft * 0.25;
        let (mut sum, mut amp, mut f, mut weight) = (0.0, 1.0, 1.0, 0.0);
        let p = Vec3::new(v.x * 2.1 + offset, v.y * 2.1, v.z * 2.1);
        for octave in 0..4 {
            sum += noise(p * f, seed + octave * 7) * amp;
            weight += amp;
            amp *= 0.5;
            f *= 2.03;
        }
        r += sum / weight * style.rough;
        r -= noise(Vec3::new(v.x * 5.3, v.y * 5.3 + offset, v.z * 5.3), seed + 3).abs() * style.rough * 0.35;
        v * r * style.scale
    }).collect();
    // Hollows, the vertices below the average of their neighbours, are dark.
    let mut around = vec![(0.0f32, 0u32); points.len()];
    for f in faces.chunks_exact(3) {
        for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
            for (to, from) in [(a, b), (b, a)] {
                around[to as usize].0 += points[from as usize].length();
                around[to as usize].1 += 1;
            }
        }
    }
    let ao = |i: usize| (1.0 - (around[i].0 / around[i].1 as f32 - points[i].length()) * 9.0).clamp(0.35, 1.0);
    let normals = smooth_normals(&points, &faces);
    shape(&points, &normals, ao, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stones_are_closed_outward_and_low() {
        let meshes = meshes_in_order();
        assert_eq!(meshes.len(), MESHES);
        for (index, (vertices, faces)) in meshes.iter().enumerate() {
            for f in faces.chunks_exact(3) {
                let [a, b, c] = [f[0], f[1], f[2]].map(|i| Vec3::from_array(vertices[i as usize].position));
                let out = if (CHIP..ROCK).contains(&index) { Vec3::Y } else { a + b + c };
                assert!((b - a).cross(c - a).dot(out) > -1e-4, "mesh {index}");
            }
            if index >= ROCK {
                // Largest stretch and lift.
                let top = vertices.iter().map(|v| v.position[1]).fold(0.0, f32::max);
                assert!((top + 0.2) * 1.25 * MAX_ROCK < 0.6, "mesh {index}: {top}");
            }
        }
    }

    #[test]
    fn stones_keep_out_of_the_shallows_and_off_slopes() {
        let spots = || (0..400).map(|i| Vec3::new(i as f32 * 3.7, 0.0, i as f32 * -2.3));
        assert!(spots().all(|p| Ground::at(p, 0.02, 1.0).pebbles() == 0.0 && Ground::at(p, 5.0, 0.4).rocks() == 0.0));
        assert!(spots().any(|p| Ground::at(p, 5.0, 1.0).rocks() > 0.0));
    }
}
