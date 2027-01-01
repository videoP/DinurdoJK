//! r_lavaLights: dynamic lights from promoted lava (r_lavaPromotion).
//! 1: the bubble ruptures, their Ninja fire pops and the upwelling.
//! 2: also up to four area lights over the open lava near the camera, coloured and
//!    scaled by the lava tile's live molten level (black crust .. red .. yellow). The
//!    level is read back from the tile asynchronously a few times a second (16 small
//!    patches per light, 32 KB in all), never stalling the frame.
//! The lava surface itself never receives these lights (its own shader); they light
//! the surroundings, players and models through the renderer's transient lights.
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

use super::{NinjaLavaState, BUBBLE_VENTS};
use crate::ninja_fire_debug::CM_PER_MAP_UNIT;
use crate::renderer::TransientLight;

/// 0 off, 1 bubbles/fire pops/upwelling, 2 also lava area lights. Session only.
static MODE: AtomicU8 = AtomicU8::new(1);
pub fn mode() -> u8 { MODE.load(Ordering::Relaxed) }
pub fn set_mode(value: u8) { MODE.store(value.min(2), Ordering::Relaxed) }

/// r_lavaLightScale: intensity multiplier on every lava light (f32 bits, default 1).
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);
pub fn scale() -> f32 { f32::from_bits(SCALE.load(Ordering::Relaxed)) }
pub fn set_scale(value: f32) {
    SCALE.store(if value.is_finite() { value.clamp(0.0, 10.0) } else { 1.0 }.to_bits(), Ordering::Relaxed);
}

const AREA_LIGHTS: usize = 4;
/// Candidate grid spacing and reach around the camera, map units. Placement is
/// recomputed only when the camera enters another grid cell.
const AREA_SPACING: f32 = 480.0;
const AREA_REACH: f32 = 1500.0;
const AREA_RADIUS: f32 = 640.0;
/// Above the authored sheet, so walls and players around the pool are lit.
const AREA_LIFT: f32 = 64.0;
/// Air required above a candidate (exposure mask), map units.
const AREA_CLEARANCE: f32 = 48.0;
const AREA_INTENSITY: f32 = 4.0;
/// Bubble glow / fire pop and upwelling peak intensities.
const BUBBLE_INTENSITY: f32 = 6.0;
const UPWELL_INTENSITY: f32 = 2.5;
const READBACK_SECONDS: f64 = 0.2;
/// Level smoothing time constant, seconds.
const LEVEL_SECONDS: f32 = 0.35;
/// Readback patch: 32 x 2 Rgba16Float texels (256-byte rows), 4 x 4 per light.
const PATCH: [u32; 2] = [32, 2];
const PATCH_GRID: usize = 4;
const TEXEL_BYTES: u32 = 8;
const PATCH_BYTES: u64 = (PATCH[0] * PATCH[1] * TEXEL_BYTES) as u64;
const READBACK_BYTES: u64 = PATCH_BYTES * (AREA_LIGHTS * PATCH_GRID * PATCH_GRID) as u64;
/// TileMap1UV: world cm * .0001 * TilingXYMap1 4; panning (.001, -.001) per second.
const TILE_UV_PER_CM: f32 = 0.0004;
const TILE_PAN: [f32; 2] = [0.001, -0.001];
/// Brightest tile texel's molten share (B = 1), for normalizing to 0..1.
const MOLTEN_MAX: f32 = 0.69;

#[derive(Default)]
pub(in crate::renderer) struct LavaLights {
    area: Vec<AreaLight>,
    cell: Option<(i32, i32)>,
    readback: Option<Readback>,
    last_copy: f64,
    last_time: f64,
}

#[derive(Clone, Copy)]
struct AreaLight {
    /// Light position, renderer space.
    position: glam::Vec3,
    /// Smoothed and target molten level, 0..1.
    level: f32,
    target: f32,
}

struct Readback {
    buffer: wgpu::Buffer,
    state: ReadbackState,
    /// Placement the copied patches belong to.
    cell: Option<(i32, i32)>,
    lights: usize,
}

enum ReadbackState {
    Idle,
    /// Copies recorded in the frame encoder; mapped next frame, after submission.
    Copied,
    /// 0 pending, 1 mapped, 2 failed.
    Mapping(Arc<AtomicU8>),
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * mantissa * 2f32.powi(-24),
        31 => if mantissa == 0.0 { sign * f32::INFINITY } else { f32::NAN },
        _ => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

/// Where the lava tile lies at material time `time`: offset, then repeats per map unit
/// along render x and against render z.
pub(in crate::renderer) fn tile_mapping(time: f32) -> [f32; 3] {
    [(TILE_PAN[0] * time).rem_euclid(1.0), (TILE_PAN[1] * time).rem_euclid(1.0), CM_PER_MAP_UNIT * TILE_UV_PER_CM]
}

/// The material's tone for a tile texel (idle pawn-trail sim density 1):
/// combined = 1 - .5 B^2, alpha ~ 1.04 combined^1.75 (flow detail averaged),
/// molten = 1 - alpha (Color 2 share). 0 = black crust, MOLTEN_MAX = brightest.
fn molten(b: f32) -> f32 {
    let b = if b.is_finite() { b.clamp(0.0, 1.0) } else { 0.0 };
    // The pools' crust breaks up over a narrow span of density (fitted to its flow map's mean over B).
    if super::lava_material() == 1 { return MOLTEN_MAX * smoothstep(0.5, 0.85, b); }
    (1.0 - 1.04 * (1.0 - 0.5 * b * b).powf(1.75)).clamp(0.0, 1.0)
}

impl NinjaLavaState {
    /// Up to AREA_LIGHTS open-lava points nearest the camera on the placement grid.
    fn area_light_positions(&self, cell: (i32, i32), camera: glam::Vec3) -> Vec<glam::Vec3> {
        let steps = (AREA_REACH / AREA_SPACING).ceil() as i32;
        let mut candidates = Vec::new();
        for dz in -steps..=steps {
            for dx in -steps..=steps {
                let x = (cell.0 + dx) as f32 * AREA_SPACING + AREA_SPACING * 0.5;
                let z = (cell.1 + dz) as f32 * AREA_SPACING + AREA_SPACING * 0.5;
                let Some(height) = self.open_lava_height(x, z, AREA_CLEARANCE) else { continue; };
                let position = glam::Vec3::new(x, height + AREA_LIFT, z);
                let distance = position.distance_squared(camera);
                if distance <= AREA_REACH * AREA_REACH {
                    candidates.push((distance, position));
                }
            }
        }
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        candidates.into_iter().take(AREA_LIGHTS).map(|(_, position)| position).collect()
    }

    /// Per lava encode, after the tile generator: area placement, level smoothing and
    /// the asynchronous tile readback.
    pub(super) fn update_lights(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, camera: glam::Vec3) {
        let time = self.time;
        let dt = (time - self.lights.last_time).max(0.0) as f32;
        self.lights.last_time = time;
        if mode() < 2 {
            self.lights = LavaLights { last_time: time, ..Default::default() };
            return;
        }
        let cell = ((camera.x / AREA_SPACING).floor() as i32, (camera.z / AREA_SPACING).floor() as i32);
        if self.lights.cell != Some(cell) {
            let positions = self.area_light_positions(cell, camera);
            let old = std::mem::take(&mut self.lights.area);
            self.lights.area = positions.into_iter().map(|position| {
                old.iter().find(|light| light.position == position).copied()
                    .unwrap_or(AreaLight { position, level: 0.0, target: 0.5 })
            }).collect();
            self.lights.cell = Some(cell);
        }
        let k = 1.0 - (-dt / LEVEL_SECONDS).exp();
        for light in &mut self.lights.area {
            light.level += (light.target - light.level) * k;
        }

        let Some(tile) = self.gpu.as_ref().map(|gpu| gpu.field.tile_texture()) else { return; };
        if tile.format() != wgpu::TextureFormat::Rgba16Float || tile.width() < PATCH[0] || tile.height() < PATCH[1] {
            return;
        }
        let lights = &mut self.lights;
        let readback = lights.readback.get_or_insert_with(|| Readback {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Ninja lava light levels"),
                size: READBACK_BYTES,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            state: ReadbackState::Idle,
            cell: None,
            lights: 0,
        });
        match &readback.state {
            ReadbackState::Idle => {
                if lights.area.is_empty() || time - lights.last_copy < READBACK_SECONDS { return; }
                let material_time = (time % 4096.0) as f32;
                let spread = AREA_RADIUS * 0.6 * CM_PER_MAP_UNIT * TILE_UV_PER_CM;
                let (width, height) = (tile.width(), tile.height());
                let mut offset = 0;
                for light in &lights.area {
                    let [x, y, _] = crate::scene::jka_position(light.position.to_array());
                    let base = [
                        x * CM_PER_MAP_UNIT * TILE_UV_PER_CM + TILE_PAN[0] * material_time,
                        y * CM_PER_MAP_UNIT * TILE_UV_PER_CM + TILE_PAN[1] * material_time,
                    ];
                    for gy in 0..PATCH_GRID {
                        for gx in 0..PATCH_GRID {
                            let grid = |g: usize| ((g as f32 + 0.5) / PATCH_GRID as f32 * 2.0 - 1.0) * spread;
                            let u = (base[0] + grid(gx)).rem_euclid(1.0);
                            let v = (base[1] + grid(gy)).rem_euclid(1.0);
                            let px = ((u * width as f32) as u32).min(width - PATCH[0]);
                            let py = ((v * height as f32) as u32).min(height - PATCH[1]);
                            encoder.copy_texture_to_buffer(
                                wgpu::TexelCopyTextureInfo {
                                    texture: tile, mip_level: 0,
                                    origin: wgpu::Origin3d { x: px, y: py, z: 0 },
                                    aspect: wgpu::TextureAspect::All,
                                },
                                wgpu::TexelCopyBufferInfo {
                                    buffer: &readback.buffer,
                                    layout: wgpu::TexelCopyBufferLayout {
                                        offset,
                                        bytes_per_row: Some(PATCH[0] * TEXEL_BYTES),
                                        rows_per_image: Some(PATCH[1]),
                                    },
                                },
                                wgpu::Extent3d { width: PATCH[0], height: PATCH[1], depth_or_array_layers: 1 },
                            );
                            offset += PATCH_BYTES;
                        }
                    }
                }
                readback.cell = lights.cell;
                readback.lights = lights.area.len();
                readback.state = ReadbackState::Copied;
                lights.last_copy = time;
            }
            ReadbackState::Copied => {
                let flag = Arc::new(AtomicU8::new(0));
                let callback = Arc::clone(&flag);
                readback.buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                    callback.store(if result.is_ok() { 1 } else { 2 }, Ordering::Release);
                });
                readback.state = ReadbackState::Mapping(flag);
            }
            ReadbackState::Mapping(flag) => match flag.load(Ordering::Acquire) {
                0 => {}
                1 => {
                    let used = PATCH_BYTES * (readback.lights * PATCH_GRID * PATCH_GRID) as u64;
                    let fresh = readback.cell == lights.cell && readback.lights == lights.area.len() && used > 0;
                    if let Some(data) = fresh.then(|| readback.buffer.slice(..used).get_mapped_range().ok()).flatten() {
                        let per_light = PATCH_BYTES as usize * PATCH_GRID * PATCH_GRID;
                        for (light, bytes) in lights.area.iter_mut().zip(data.chunks_exact(per_light)) {
                            // B channel: bytes 4..6 of each 8-byte texel.
                            let (sum, count) = bytes.chunks_exact(TEXEL_BYTES as usize).fold((0.0f32, 0u32), |(sum, count), texel| {
                                (sum + molten(half_to_f32(u16::from_le_bytes([texel[4], texel[5]]))), count + 1)
                            });
                            light.target = (sum / count.max(1) as f32 / MOLTEN_MAX).clamp(0.0, 1.0);
                        }
                        drop(data);
                    }
                    readback.buffer.unmap();
                    readback.state = ReadbackState::Idle;
                }
                _ => readback.state = ReadbackState::Idle,
            },
        }
    }

    /// Transient lights for this frame (one frame behind the lava encode).
    pub(in crate::renderer) fn append_lights(&self, lights: &mut Vec<TransientLight>) {
        let mode = mode();
        let gain = scale();
        if mode == 0 || gain <= 0.0 || !super::replaces_authored() {
            return;
        }
        let time = self.time as f32;
        let light = |position: glam::Vec3, color: [f32; 3], radius: f32, intensity: f32| TransientLight {
            kind: crate::fx::system::FxLightKind::AuthoredEffect,
            position: position.to_array(), color, radius, source_radius: 0.0, intensity,
            radial_exponent: None, spot: None, segment: None, blade_segments: None,
        };
        // Bubbles: a warm glow through the rupture, then the fire pop's flash and drain.
        for index in 0..BUBBLE_VENTS {
            let mut glow = 0.0;
            let mut source = None;
            let event = self.activity[index];
            if self.bubble_mode && event.live {
                let phase = ((self.time - event.start) / event.duration) as f32;
                // Brief glow only as the dome tears; the pop flash takes over at rupture.
                glow = 0.35 * smoothstep(0.45, 0.55, phase) * (1.0 - smoothstep(0.58, 0.68, phase));
                source = Some((event.anchor, event.scale));
            }
            if let Some(burst) = self.bursts[index] {
                let age = (self.time - burst.start) as f32;
                // Pop: ~50 ms rise, sharp flash decay plus a short sustain; dark by ~0.6 s
                // even though the flame itself drains for longer.
                let flash = 0.7 * (-age / 0.14).exp();
                let sustain = 0.3 * (1.0 - smoothstep(0.25, 0.6, age));
                let fire = smoothstep(0.0, 0.05, age) * (flash + sustain);
                if fire > glow {
                    glow = fire;
                    source = Some((burst.anchor, burst.scale));
                }
            }
            let Some((anchor, scale)) = source else { continue; };
            let flicker = 0.88 + 0.12 * (time * 23.0 + index as f32 * 2.1).sin();
            let intensity = glow * flicker * BUBBLE_INTENSITY * gain;
            if glow > 0.02 && intensity > 0.01 {
                lights.push(light(anchor + glam::Vec3::Y * (32.0 + 24.0 * scale), [1.0, 0.2, 0.012],
                    300.0 + 300.0 * scale, intensity));
            }
        }
        let upwell = self.activity[BUBBLE_VENTS];
        if upwell.live {
            let phase = ((self.time - upwell.start) / upwell.duration) as f32;
            let intensity = UPWELL_INTENSITY * (std::f32::consts::PI * phase.clamp(0.0, 1.0)).sin() * gain;
            if intensity > 0.01 {
                lights.push(light(upwell.anchor + glam::Vec3::Y * 48.0, [1.0, 0.22, 0.02], 520.0, intensity));
            }
        }
        if mode >= 2 {
            for area in &self.lights.area {
                let level = area.level;
                let color = [1.0, 0.12 + 0.36 * level, 0.01 + 0.07 * level];
                lights.push(light(area.position, color, AREA_RADIUS, AREA_INTENSITY * (0.2 + 0.8 * level) * gain));
            }
        }
    }
}
