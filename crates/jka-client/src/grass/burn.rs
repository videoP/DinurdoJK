//! Shared grass burn field, adapted from Tesseract-Sauerbraten grass.cpp:
//! rasterizeBurnEvent, applyBurnFieldUpdate, applyPendingBurnField, updateBurnField.
//! Cube's XY plane becomes render XZ. The BSP map bounds replace its world cube.
//! Two uint channels carry quantized ignition/recovery and coverage. Only dirty
//! tiles upload; the CPU retains sparse active cells instead of a full world array.
use super::{interaction::GrassImpact, GrassPatchGpu, TESSERACT_UNIT};
use glam::{Vec2, Vec3};
use std::collections::{BTreeMap, BTreeSet};

const SIZE: u32 = 1024;
const TILE: u32 = 16;
const PROPAGATE: i32 = 500;
const HOLD: i32 = 25_000;
const RECOVER: i32 = 15_000;
const BURN: i32 = 500;
const QUANTUM: i32 = 16;
const MAX_PENDING: usize = 65536;

#[derive(Clone, Copy, Default)]
struct Cell { ignition: i32, recover: i32, expiry: i32, mask: u16 }
impl Cell {
    fn encoded(self) -> [u32; 2] {
        let t = |ms: i32| ms.div_euclid(QUANTUM).rem_euclid(65536) as u32;
        [t(self.ignition) | (t(self.recover) << 16), self.mask as u32]
    }
}
#[derive(Clone, Copy)]
struct Update { x: u32, z: u32, cell: Cell }

pub(super) struct BurnField {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    enabled: bool,
    origin: Vec2,
    spacing: f32,
    bounds_valid: bool,
    tiles: BTreeMap<(u32,u32), Box<[Cell; 256]>>,
    dirty: BTreeSet<(u32,u32)>,
    pending: Vec<Update>,
    seen: Vec<(i32,[u32;3])>,
    last_time: Option<i32>,
    next_expiry: Option<i32>,
}

pub(super) fn layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 12,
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
            size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self { texture, view, enabled: false, origin: Vec2::ZERO, spacing: 1.0,
            bounds_valid: false, tiles: BTreeMap::new(), dirty: BTreeSet::new(),
            pending: Vec::new(), seen: Vec::new(), last_time: None, next_expiry: None }
    }
    pub fn enabled(&self) -> bool { self.enabled }
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled { self.clear(); self.enabled = enabled; }
    }
    pub fn clear(&mut self) {
        self.dirty.extend(self.tiles.keys().copied());
        self.tiles.clear(); self.pending.clear(); self.seen.clear();
        self.last_time = None; self.next_expiry = None; self.bounds_valid = false;
    }
    fn set_bounds(&mut self, patches: &[GrassPatchGpu]) {
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for p in patches {
            let c = Vec2::new(p.center.x, p.center.z);
            lo = lo.min(c - Vec2::splat(p.radius)); hi = hi.max(c + Vec2::splat(p.radius));
        }
        if !lo.is_finite() || !hi.is_finite() { return; }
        // Leave one texel of padding at each border; keep source 8-unit texels
        // unless the BSP extent requires a coarser field.
        self.spacing = (8.0 * TESSERACT_UNIT).max((hi-lo).max_element() / (SIZE-2) as f32);
        self.origin = lo - Vec2::splat(self.spacing);
        self.bounds_valid = true;
    }
    pub fn frame(&mut self, queue: &wgpu::Queue, patches: &[GrassPatchGpu], impacts: &[GrassImpact], now: Option<i32>) -> ([f32;4], bool) {
        if !self.enabled { return ([0.0;4], false); }
        let Some(now) = now else { self.clear(); return ([0.0;4], false); };
        if self.last_time.is_some_and(|p| now < p || now.saturating_sub(p) > 2000) { self.clear(); }
        let first = self.last_time.is_none();
        self.last_time = Some(now);
        if !self.bounds_valid { self.set_bounds(patches); }
        if !self.bounds_valid { return ([0.0;4], false); }
        let mut seen = Vec::with_capacity(impacts.len());
        for e in impacts.iter().filter(|e| e.ignites()) {
            let key = (e.time_ms, e.position().to_array().map(f32::to_bits));
            let age = now.saturating_sub(e.time_ms);
            if age < 0 { continue; }
            seen.push(key);
            if self.seen.contains(&key) || age > (if first { 500 } else { 2500 }) { continue; }
            // Source uses a projected field. Require a nearby actual grass root
            // before admitting an explosion (not just a horizontal overlap).
            let p = e.position(); let r = e.radius();
            if !patches.iter().any(|patch| {
                patch.center.distance_squared(p) <= (patch.radius+r).powi(2) &&
                    patch.effect_roots.iter().any(|root| root.distance_squared(p) <= r*r)
            }) { continue; }
            self.rasterize(p, r, e.time_ms, now);
        }
        self.seen = seen;
        let mut i = 0;
        while i < self.pending.len() {
            if self.pending[i].cell.ignition > now { i += 1; continue; }
            let update = self.pending.swap_remove(i);
            self.apply(update, now);
        }
        if self.next_expiry.is_some_and(|t| now >= t) {
            self.next_expiry = None;
            let (dirty, next) = (&mut self.dirty, &mut self.next_expiry);
            self.tiles.retain(|key, tile| {
                let mut alive = false;
                for cell in tile.iter_mut() {
                    if cell.mask == 0 { continue; }
                    if cell.expiry <= now { *cell = Cell::default(); dirty.insert(*key); }
                    else { alive = true; *next = Some((*next).map_or(cell.expiry, |n| n.min(cell.expiry))); }
                }
                alive
            });
        }
        for (tx,tz) in std::mem::take(&mut self.dirty) {
            let mut data = [[0u32;2];256];
            if let Some(tile) = self.tiles.get(&(tx,tz)) {
                for (out,cell) in data.iter_mut().zip(tile.iter()) { *out = cell.encoded(); }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.texture, mip_level: 0,
                    origin: wgpu::Origin3d { x: tx*TILE, y: tz*TILE, z: 0 }, aspect: wgpu::TextureAspect::All },
                bytemuck::cast_slice(&data),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TILE*8), rows_per_image: Some(TILE) },
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
        }
        let tick = now.div_euclid(QUANTUM).rem_euclid(65536) as f32;
        ([self.origin.x,self.origin.y,self.spacing,tick], !self.tiles.is_empty())
    }
    fn apply(&mut self, update: Update, now: i32) {
        if update.cell.expiry <= now { return; }
        let key = (update.x/TILE, update.z/TILE);
        let tile = self.tiles.entry(key).or_insert_with(|| Box::new([Cell::default();256]));
        let old = &mut tile[((update.z%TILE)*TILE + update.x%TILE) as usize];
        let mut c = update.cell;
        if old.mask != 0 && old.expiry > now {
            let remaining = u32::from(65535-old.mask)*u32::from(65535-c.mask);
            c.mask = (65535-(remaining+32767)/65535) as u16;
            c.ignition = c.ignition.max(old.ignition);
            c.recover = c.recover.max(old.recover);
            c.expiry = c.expiry.max(old.expiry);
        }
        *old = c;
        self.next_expiry = Some(self.next_expiry.map_or(c.expiry, |n| n.min(c.expiry)));
        self.dirty.insert(key);
    }
    fn rasterize(&mut self, center: Vec3, radius: f32, time: i32, now: i32) {
        let center = Vec2::new(center.x,center.z);
        let padding = 10.0*TESSERACT_UNIT;
        let reach = radius*1.4+padding+2.0*self.spacing;
        let lo = ((center-Vec2::splat(reach)-self.origin)/self.spacing).floor().max(Vec2::ZERO);
        let hi = ((center+Vec2::splat(reach)-self.origin)/self.spacing).ceil().min(Vec2::splat(SIZE as f32));
        let seed = hash(time as u32 ^ center.x.to_bits() ^ center.y.to_bits());
        let phase = unit(seed);
        let recover = time.saturating_add(PROPAGATE+BURN+HOLD);
        for z in lo.y as u32..hi.y as u32 { for x in lo.x as u32..hi.x as u32 {
            let offset = self.origin + Vec2::new(x as f32+0.5,z as f32+0.5)*self.spacing-center;
            let angle = offset.y.atan2(offset.x);
            let jitter = unit(combine(combine(seed,x),z))*2.0-1.0;
            let contour = 0.55*(angle*5.0+phase*std::f32::consts::TAU).sin()
                +0.30*(angle*9.0-phase*4.976).sin()+0.15*jitter;
            let r = (radius*(1.0+0.4*contour)+padding).max(0.0);
            let d = offset.length();
            let edge = ((r-d)/(self.spacing*1.5)+0.5).clamp(0.0,1.0);
            if r <= 0.0 || edge <= 0.0 { continue; }
            let update = Update { x,z,cell: Cell {
                ignition: time.saturating_add(((d/r).min(1.0)*PROPAGATE as f32) as i32),
                recover, expiry: recover.saturating_add(RECOVER), mask: (edge*65535.0+0.5) as u16,
            }};
            if update.cell.ignition <= now { self.apply(update, now); }
            else if self.pending.len() < MAX_PENDING { self.pending.push(update); }
        }}
    }
}
fn hash(mut n: u32) -> u32 { n ^= n>>16; n=n.wrapping_mul(0x7feb352d); n^=n>>15; n=n.wrapping_mul(0x846ca68b); n^(n>>16) }
fn combine(s:u32,v:u32)->u32 { hash(s^v.wrapping_add(0x9e3779b9).wrapping_add(s<<6).wrapping_add(s>>2)) }
fn unit(n:u32)->f32 { (hash(n)&0xffffff) as f32/16777216.0 }
