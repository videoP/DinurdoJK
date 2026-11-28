//! r_lavaEmbers: Fire_Smoke_Explosive turret embers and Burning Man sparks (the
//! r_ninjaFireEmbers GPU simulation and sprites, `embers.rs`) rising from the promoted lava
//! (r_lavaPromotion). Not part of FNL Lava_Sparse; added on request. Mode 1 scatters
//! them: every frame each of the three vents jumps to a new random spot on the open lava
//! on screen, so embers rise sparsely all over it (same pools and GPU cost as bursts).
//! Mode 3 keeps the earlier infrequent bursts from three spouts. While r_lavaBubbles is
//! on, three more vents ride the bubbles and burst at each rupture (mode 2: for the whole
//! bubble), on top of the mode's own vents. Embers that fall back
//! sink below the opaque lava, so no brush collision is gathered. Nothing is allocated
//! while lava or this option is off.
use glam::{Mat4, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};

use super::embers::{EmberCompute, EmberFrame, ParticlePool, PoolKind};
use super::{CM_PER_MAP_UNIT, FlameUniform, ADDITIVE_SPRITES, flame_pipeline, resolve_scopes};

/// 0 off, 1 scattered over the visible lava, 2 diagnostic: every vent emits continuously
/// in place, 3 infrequent bursts from three spouts.
static MODE: AtomicU8 = AtomicU8::new(1);
pub(crate) fn mode() -> u8 { MODE.load(Ordering::Relaxed) }
pub(crate) fn set_mode(value: u8) { MODE.store(value.min(3), Ordering::Relaxed) }
fn enabled() -> bool { mode() != 0 }

const VENTS: usize = 3;
/// One per lava bubble slot (`ninja_lava` BUBBLE_VENTS).
const BUBBLE_VENTS: usize = 3;
/// Length factor against the turret's 25 m field: jets of about 2 m, rates x s^2.
const SCALE: f32 = 0.35;
/// Lava-only sprite size on top of the pools' sqrt(s): at s .35 the turret's 2-16 cm
/// sprites are a pixel or less at lava-viewing distances.
const SPRITE_MULTIPLIER: f32 = 2.5;
/// Vents stay inside the embers' 35 m wake distance.
const REACH_UNITS: f32 = 3000.0 / CM_PER_MAP_UNIT;
/// Mode 1 emission strength (pool fuel): turret embers at their full rate (about 6/s per
/// vent at s .35), Burning Man sparks thinned so they stay occasional.
const SCATTER_EMBER_FUEL: f32 = 1.0;
const SCATTER_SPARK_FUEL: f32 = 0.2;
const BURST_SECONDS: f32 = 0.6;
const IDLE_SECONDS: (f32, f32) = (3.0, 9.0);
/// Burning Man sparks (NS_PASSIVE_Sparks, kind 2): authored scale, so a burst sends about
/// 30 sparks swirling up (constant 1000 cm/s^2 lift and curl noise) about 2 m.
const SPARK_SCALE: f32 = 1.0;
const SPARK_SPRITE_MULTIPLIER: f32 = 3.0;
/// The emitter spawns 160 cm below its anchor (the pawn's feet): lift the anchor by that
/// so the sparks start at the lava surface.
const SPARK_LIFT_UNITS: f32 = 160.0 * SPARK_SCALE / CM_PER_MAP_UNIT;
/// Spawn above the sheet's highest displacement (material WPO up to +30 cm, 12 units).
pub(in crate::renderer) const LIFT_UNITS: f32 = 14.0;
/// Air a vent needs above the plane (exposure mask): the spawn lift plus about 1.5 m of
/// jet, so bursts do not start inside caps or under terrain.
const CLEARANCE_UNITS: f32 = LIFT_UNITS + 150.0 / CM_PER_MAP_UNIT;

struct Vent {
    pool: ParticlePool,
    sparks: Option<ParticlePool>,
    anchor: Vec3,
    burst_until: f32,
    next_burst: f32,
}

struct Gpu {
    compute: EmberCompute,
    curl: wgpu::TextureView,
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
    _blank: wgpu::Texture,
    pipeline: Option<((wgpu::TextureFormat, u32), wgpu::RenderPipeline)>,
    vents: Vec<Vent>,
    /// r_lavaBubbles: one vent per bubble slot, released while bubbles are off.
    bubble_vents: Vec<Vent>,
}

#[derive(Default)]
pub(in crate::renderer) struct LavaEmbers {
    gpu: Option<Box<Gpu>>,
    failed: bool,
    rng: u32,
    time: f32,
    active: bool,
    reported_no_vent: bool,
    /// TilingCurl64 for the sparks (the Burning Man's field), loaded once.
    spark_curl: Option<wgpu::TextureView>,
    spark_curl_failed: bool,
}

impl crate::renderer::Renderer {
    /// Loads the sparks' TilingCurl64 once while lava embers run (none: embers only).
    pub(in crate::renderer) fn prepare_lava_spark_curl(&mut self) {
        let state = &self.ninja_lava_embers;
        if !enabled() || state.spark_curl.is_some() || state.spark_curl_failed {
            return;
        }
        match self.load_ninja_spark_curl() {
            Ok((curl, _)) => self.ninja_lava_embers.spark_curl = Some(curl),
            Err(error) => {
                log::warn!("[NINJA LAVA] Lava sparks unavailable ({error})");
                self.ninja_lava_embers.spark_curl_failed = true;
            }
        }
    }
}

impl LavaEmbers {
    /// Drops the vents (new mesh): they are re-placed lazily; pools and pipelines stay.
    pub(in crate::renderer) fn reset_vents(&mut self) {
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.vents.clear();
            gpu.bubble_vents.clear();
        }
        self.reported_no_vent = false;
    }

    /// Simulation ticks for this frame (frame encoder, before the colour passes).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        lava: &crate::renderer::ninja_lava::NinjaLavaState,
        camera: Vec3,
        forward: Vec3,
        view_proj: Mat4,
        target: (wgpu::TextureFormat, u32),
        dt: f32,
    ) {
        self.active = false;
        if !enabled() || self.failed {
            if !enabled() { self.gpu = None; }
            return;
        }
        if self.gpu.is_none() {
            match Gpu::new(device, queue) {
                Ok(gpu) => self.gpu = Some(Box::new(gpu)),
                Err(error) => {
                    log::warn!("[NINJA LAVA] Lava embers unavailable ({error})");
                    self.failed = true;
                    return;
                }
            }
        }
        let dt = dt.clamp(0.0, 0.25);
        self.time += dt;
        let time = self.time;
        let gpu = self.gpu.as_mut().expect("created above");
        if gpu.pipeline.as_ref().is_none_or(|(key, _)| *key != target) {
            let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Ninja lava ember sprites"),
                bind_group_layouts: &[Some(&gpu.layout), Some(&gpu.compute.draw_layout)],
                immediate_size: 0,
            });
            let pipeline = flame_pipeline(device, &layout, &gpu.shader,
                (target.0, target.1, Some(crate::renderer::depth_format())),
                "ember_vertex", &[], "spark_fragment", ADDITIVE_SPRITES);
            if let Err(error) = resolve_scopes(memory, validation) {
                log::warn!("[NINJA LAVA] Lava ember sprites unavailable ({error})");
                self.failed = true;
                self.gpu = None;
                return;
            }
            gpu.pipeline = Some((target, pipeline));
        }
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let uniform = FlameUniform {
            view_proj: view_proj.to_cols_array_2d(),
            centre: [0.0; 4],
            right_extent: right.extend(1.0).to_array(),
            up_extent: up.extend(1.0).to_array(),
            eye_time: camera.extend(time).to_array(),
            forward_and_units: forward.extend(CM_PER_MAP_UNIT).to_array(),
            airflow: [0.0; 4],
            crop: [1.0, 1.0, 0.0, 0.0],
        };
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&uniform));

        // Vents: created lazily at a first spot; a finished burst moves its vent while idle.
        while gpu.vents.len() < VENTS {
            let Some(anchor) = pick_vent(lava, camera, forward, view_proj, false, LIFT_UNITS, &mut self.rng) else {
                if !self.reported_no_vent {
                    log::debug!("[NINJA LAVA] no open ember vent within reach (camera {:?})", camera.to_array());
                    self.reported_no_vent = true;
                }
                break;
            };
            let seed = 0x9e37_79b9u32.wrapping_mul(gpu.vents.len() as u32 + 1) ^ self.rng;
            let next_burst = time + rand_range(&mut self.rng, 0.0, IDLE_SECONDS.1);
            match Vent::new(device, queue, gpu, self.spark_curl.as_ref(), anchor, seed, next_burst) {
                Ok(vent) => {
                    log::debug!("[NINJA LAVA] ember vent {} at {:?} (camera {:?})",
                        gpu.vents.len(), anchor.to_array(), camera.to_array());
                    gpu.vents.push(vent);
                }
                Err(error) => {
                    log::warn!("[NINJA LAVA] Lava ember pool failed ({error})");
                    self.failed = true;
                    self.gpu = None;
                    return;
                }
            }
        }
        // Bubble vents: created at the first live bubble, one per bubble slot.
        if lava.bubble_mode() {
            while gpu.bubble_vents.len() < BUBBLE_VENTS {
                let Some(anchor) = (0..BUBBLE_VENTS).find_map(|i| lava.bubble_vent(i)).map(|(anchor, _)| anchor) else { break; };
                let seed = 0x85eb_ca6bu32.wrapping_mul(gpu.bubble_vents.len() as u32 + 1) ^ self.rng;
                match Vent::new(device, queue, gpu, self.spark_curl.as_ref(), anchor, seed, 0.0) {
                    Ok(vent) => gpu.bubble_vents.push(vent),
                    Err(error) => {
                        log::warn!("[NINJA LAVA] Lava bubble ember pool failed ({error})");
                        self.failed = true;
                        self.gpu = None;
                        return;
                    }
                }
            }
        } else {
            gpu.bubble_vents.clear();
        }
        for vent in &mut gpu.vents {
            let (ember_fuel, spark_fuel) = match mode() {
                // Scattered: a new on-screen spot every frame, so each spawn starts
                // somewhere else; no spot this frame means no emission this frame.
                1 => match pick_vent(lava, camera, forward, view_proj, true, LIFT_UNITS, &mut self.rng) {
                    Some(anchor) => {
                        vent.anchor = anchor;
                        vent.pool.teleport();
                        if let Some(sparks) = &mut vent.sparks {
                            sparks.teleport();
                        }
                        (SCATTER_EMBER_FUEL, SCATTER_SPARK_FUEL)
                    }
                    None => (0.0, 0.0),
                },
                2 => (1.0, 1.0),
                _ => {
                    if time >= vent.next_burst {
                        vent.burst_until = time + BURST_SECONDS;
                        vent.next_burst = vent.burst_until + rand_range(&mut self.rng, IDLE_SECONDS.0, IDLE_SECONDS.1);
                    }
                    let bursting = time < vent.burst_until;
                    if !bursting && vent.burst_until > 0.0 {
                        // Relocate once per burst, with zero emission, so no embers spawn along the move.
                        if let Some(anchor) = pick_vent(lava, camera, forward, view_proj, false, LIFT_UNITS, &mut self.rng) {
                            vent.anchor = anchor;
                        }
                        vent.burst_until = 0.0;
                    }
                    if bursting { (1.0, 1.0) } else { (0.0, 0.0) }
                }
            };
            vent.encode(device, queue, encoder, &gpu.compute, camera, (ember_fuel, spark_fuel), time, dt);
        }
        for (index, vent) in gpu.bubble_vents.iter_mut().enumerate() {
            // Each rides its bubble and bursts at the rupture (mode 2: the whole bubble);
            // between bubbles it keeps ticking at zero fuel so airborne embers finish.
            let fuel = match lava.bubble_vent(index) {
                Some((anchor, rupturing)) => {
                    // Only a new bubble teleports; the dome's vertical collapse keeps
                    // the interpolated spawn path.
                    if anchor.x != vent.anchor.x || anchor.z != vent.anchor.z {
                        vent.pool.teleport();
                        if let Some(sparks) = &mut vent.sparks {
                            sparks.teleport();
                        }
                    }
                    vent.anchor = anchor;
                    if rupturing || mode() == 2 { 1.0 } else { 0.0 }
                }
                None => 0.0,
            };
            vent.encode(device, queue, encoder, &gpu.compute, camera, (fuel, fuel), time, dt);
        }
        self.active = !gpu.vents.is_empty() || !gpu.bubble_vents.is_empty();
    }

    /// Additive sprites in the main world pass after all world geometry (with the Ninja
    /// fire's sprites): additive sprites write no depth, so world surfaces drawn later in
    /// the pass would paint over them. True when it bound its own groups.
    pub(in crate::renderer) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) -> bool {
        if !self.active { return false; }
        let Some(gpu) = self.gpu.as_ref() else { return false; };
        let Some((_, pipeline)) = gpu.pipeline.as_ref() else { return false; };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &gpu.group, &[]);
        for vent in gpu.vents.iter().chain(&gpu.bubble_vents) {
            vent.pool.draw(pass);
            if let Some(sparks) = &vent.sparks {
                sparks.draw(pass);
            }
        }
        true
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, String> {
        let compute = EmberCompute::new(device, queue)?;
        let curl = compute.curl32.clone().ok_or("TilingCurl32 is not in this build")?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        // The fire draw module (its ember_vertex / spark_fragment entry points).
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ninja lava ember sprites"),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{}\n{}",
                include_str!("ember_common.wgsl"), include_str!("../ninja_fire.wgsl"),
                jka_ninja::flame_material_wgsl(jka_ninja::FlamePreset::Bonfire)).into()),
        });
        // Same layout as the flame draw group 0; only the uniform reaches the ember sprites.
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: if matches!(binding, 0 | 1 | 3) { wgpu::ShaderStages::VERTEX_FRAGMENT } else { wgpu::ShaderStages::FRAGMENT },
            ty,
            count: None,
        };
        let sample = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja lava ember draw"),
            entries: &[
                entry(0, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<FlameUniform>() as u64),
                }),
                entry(1, sample(true)),
                entry(2, sample(true)),
                entry(3, filtering),
                entry(4, filtering),
                entry(5, sample(false)),
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja lava ember view"),
            size: std::mem::size_of::<FlameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let blank = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja lava ember unused flame inputs"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(blank.as_image_copy(), &[0; 4], wgpu::TexelCopyBufferLayout::default(), blank.size());
        let blank_view = blank.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja lava ember draw"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&blank_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&blank_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&blank_view) },
            ],
        });
        resolve_scopes(memory, validation)?;
        Ok(Self { compute, curl, shader, layout, uniform, group, _blank: blank, pipeline: None,
            vents: Vec::new(), bubble_vents: Vec::new() })
    }
}

impl Vent {
    /// Ember pool at `anchor`, plus Burning Man sparks when their curl is loaded.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &Gpu, spark_curl: Option<&wgpu::TextureView>,
        anchor: Vec3, seed: u32, next_burst: f32) -> Result<Self, String> {
        let sparks = spark_curl.and_then(|curl| {
            ParticlePool::new(device, queue, &gpu.compute, curl, PoolKind::BurningManSparks,
                anchor + Vec3::Y * SPARK_LIFT_UNITS, SPARK_SCALE, seed ^ 0x5bd1_e995).ok()
        });
        if let Some(sparks) = &sparks {
            sparks.set_sprite_multiplier(queue, SPARK_SPRITE_MULTIPLIER);
        }
        let pool = ParticlePool::new(device, queue, &gpu.compute, &gpu.curl, PoolKind::TurretEmbers, anchor, SCALE, seed)?;
        pool.set_sprite_multiplier(queue, SPRITE_MULTIPLIER);
        Ok(Self { pool, sparks, anchor, burst_until: 0.0, next_burst })
    }

    #[allow(clippy::too_many_arguments)]
    fn encode(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        compute: &EmberCompute, camera: Vec3, (ember_fuel, spark_fuel): (f32, f32), time: f32, dt: f32) {
        self.pool.encode(device, queue, encoder, compute, &EmberFrame {
            anchor: self.anchor, camera, fuel: ember_fuel, time, dt, wind_cm_s: [0.0; 3], brushes: None,
        });
        if let Some(sparks) = &mut self.sparks {
            sparks.encode(device, queue, encoder, compute, &EmberFrame {
                anchor: self.anchor + Vec3::Y * SPARK_LIFT_UNITS, camera, fuel: spark_fuel, time, dt,
                wind_cm_s: [0.0; 3], brushes: None,
            });
        }
    }
}

fn next_random(state: &mut u32) -> f32 {
    // xorshift32; seeded lazily.
    if *state == 0 { *state = 0x1234_5678; }
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

fn rand_range(state: &mut u32, low: f32, high: f32) -> f32 {
    low + (high - low) * next_random(state)
}

/// A random point on the open lava (exposure mask clearance) within reach that projects
/// inside the screen, lifted above the displaced surface. Bursts sample the ground ahead and
/// fall back to a reachable off-screen point; `scatter` samples uniformly over the whole
/// reach disc (by area, any direction) and accepts on-screen points only, so successive
/// picks spread evenly over the visible lava. `lift`: map units above the authored sheet
/// (0 for the lava activity events, which displace the surface itself).
pub(in crate::renderer) fn pick_vent(lava: &crate::renderer::ninja_lava::NinjaLavaState, camera: Vec3, forward: Vec3,
    view_proj: Mat4, scatter: bool, lift: f32, rng: &mut u32) -> Option<Vec3> {
    let acid = lava.is_acid();
    let ahead = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let mut fallback = None;
    for _ in 0..64 {
        let ground = if scatter {
            let angle = rand_range(rng, 0.0, std::f32::consts::TAU);
            let distance = rand_range(rng, 0.01, 0.9).sqrt() * REACH_UNITS;
            camera + Vec3::new(angle.cos(), 0.0, angle.sin()) * distance
        } else {
            let distance = rand_range(rng, if acid { 0.005 } else { 0.15 }, 0.95) * REACH_UNITS;
            let distance = if acid { distance * rand_range(rng, 0.15, 1.0) } else { distance };
            let lateral = rand_range(rng, -0.7, 0.7) * distance;
            camera + ahead * distance + side * lateral
        };
        let Some(height) = lava.open_lava_height(ground.x, ground.z, if acid { 20.0 } else { CLEARANCE_UNITS }) else { continue; };
        let point = Vec3::new(ground.x, height + lift, ground.z);
        if point.distance(camera) > REACH_UNITS { continue; }
        let clip = view_proj * point.extend(1.0);
        if clip.w > 0.0 && (clip.x / clip.w).abs() < 0.95 && (clip.y / clip.w).abs() < 0.95 {
            return Some(point);
        }
        if !scatter {
            fallback.get_or_insert(point);
        }
    }
    fallback
}
