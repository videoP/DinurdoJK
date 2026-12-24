use crate::{
    camera::Camera,
    pipeline_jobs::{hash_config as pipeline_hash, PipelineJobKey, PipelineJobManager},
};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use super::rain::WeatherOcclusionInfo;

/// Retail `r_we snow` creates 1,000 particles per cloud, but that count was tuned
/// for much larger legacy flakes. Our smaller modern flakes need more samples to
/// preserve an equally full snow field without turning each particle into a card.
pub const SNOW_PARTICLES_PER_CLOUD: u32 = 1_600;
/// One cloud at the densest setting; stacked clouds share this cap.
pub const SNOW_MAX_PARTICLES: u32 = SNOW_PARTICLES_PER_CLOUD * super::SNOW_FLAKE_DENSITY_MAX as u32;
const SNOW_COMPUTE_GROUP_SIZE: u32 = 128;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
// Keep the slow snow volume on a coarse world-space lattice so flakes do not swim with ordinary camera motion.
const SNOW_WORLD_ANCHOR_STEP: f32 = 128.0;
const SNOW_WORLD_ANCHOR_DEADBAND: f32 = 96.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SnowParticle {
    position_state: [f32; 4],
    velocity_seed: [f32; 4],
    misc: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SnowSimUniform {
    camera_dt: [f32; 4],
    /// radius, below-camera extent, above-camera extent, base fall speed.
    spawn: [f32; 4],
    /// instantaneous weather wind X/Z, time, flutter strength.
    wind_time: [f32; 4],
    /// stable/base weather wind X/Z, live camera Y for roof tests, turbulence.
    /// The snow particle field itself uses the persistent world anchor.
    weather: [f32; 4],
    collision_uv: [f32; 4],
    /// active particles, heightfield width, heightfield height, reserved.
    counts: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SnowRenderUniform {
    /// minimum size, maximum size, opacity, viewport height.
    appearance: [f32; 4],
    color: [f32; 4],
    /// reserved, near fade end, far fade start, far fade end.
    motion: [f32; 4],
}

pub struct SnowGpuResources {
    particle_buffer: wgpu::Buffer,
    sim_uniform_buffer: wgpu::Buffer,
    sim_layout: wgpu::BindGroupLayout,
    sim_bind_group: wgpu::BindGroup,
    sim_pipeline: wgpu::ComputePipeline,
    render_uniform_buffer: wgpu::Buffer,
    render_bind_group: wgpu::BindGroup,
    render_pipeline_layout: wgpu::PipelineLayout,
    render_shader: wgpu::ShaderModule,
    render_pipeline: Option<wgpu::RenderPipeline>,
    render_format: wgpu::TextureFormat,
    render_samples: u32,
}

pub struct SnowSystem {
    gpu: SnowGpuResources,
    /// Sand while the Fluid Ninja Sand level serves JKA sand weather. It has
    /// no legacy particles to fall back to.
    level: jka_ninja::SnowLevel,
    pub enabled: bool,
    /// Number of stacked retail snow clouds, expressed as a density multiplier.
    pub density_scale: f32,
    /// `r_we freeze` keeps the current particle state on screen.
    pub frozen: bool,
    /// `r_snowFlakeDensity` 0..50: falling flake count (blizzard spawn rate or
    /// legacy particle count). It does not change whether it is snowing.
    pub flake_density: f32,
    /// Blizzard flakes drawn per simulated flake (`r_snowFlakeBatch`).
    pub flake_batch: u32,
    /// Blizzard: draw only the flakes in view (`r_snowFlakeCull`).
    pub flake_cull: bool,
    /// Previous precipitation anchor. Falling flakes are carried by ordinary
    /// horizontal camera translation so the local weather volume cannot develop
    /// a sparse leading edge while the player moves through it.
    world_anchor: Option<glam::Vec3>,
    /// FNL Snow blizzard (private Ninja build); replaces the flakes below while usable.
    blizzard: Option<super::blizzard::BlizzardSystem>,
}

impl SnowSystem {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
        collision_view: &wgpu::TextureView,
        air_gap_view: &wgpu::TextureView,
        wind_noise_view: &wgpu::TextureView,
        wind_noise_sampler: &wgpu::Sampler,
    ) -> Self {
        let blizzard = jka_ninja::snow_blizzard_assets(jka_ninja::SnowLevel::Snow).and_then(|assets| {
            super::blizzard::BlizzardSystem::new(
                device, queue, jka_ninja::SnowLevel::Snow, assets, camera_layout, surface_format, sample_count, collision_view, air_gap_view,
            )
            .map_err(|error| log::warn!("[NINJA SNOW] blizzard unavailable, legacy snow kept ({error})"))
            .ok()
        });
        Self {
            gpu: create_snow_gpu_resources(
                device,
                camera_layout,
                surface_format,
                sample_count,
                collision_view,
                wind_noise_view,
                wind_noise_sampler,
            ),
            level: jka_ninja::SnowLevel::Snow,
            enabled: false,
            density_scale: 1.0,
            flake_density: 1.0,
            flake_batch: 1,
            flake_cull: false,
            frozen: false,
            world_anchor: None,
            blizzard,
        }
    }

    pub fn set_level(&mut self, level: jka_ninja::SnowLevel) {
        self.level = level;
        if let Some(blizzard) = self.blizzard.as_mut() {
            blizzard.set_level(level);
        }
    }

    /// The legacy flakes may draw: snow weather without a usable blizzard.
    fn legacy_flakes(&self) -> bool {
        self.level == jka_ninja::SnowLevel::Snow && !self.blizzard_active()
    }

    fn blizzard_active(&self) -> bool {
        self.blizzard.as_ref().is_some_and(|blizzard| blizzard.usable())
    }

    fn world_anchor(&mut self, camera_position: glam::Vec3) -> glam::Vec3 {
        fn snapped(value: f32) -> f32 {
            (value / SNOW_WORLD_ANCHOR_STEP).round() * SNOW_WORLD_ANCHOR_STEP
        }

        fn advance_axis(anchor: f32, target: f32) -> f32 {
            let delta = target - anchor;
            if delta > SNOW_WORLD_ANCHOR_DEADBAND {
                let steps = ((delta - SNOW_WORLD_ANCHOR_DEADBAND) / SNOW_WORLD_ANCHOR_STEP)
                    .ceil()
                    .max(1.0);
                anchor + steps * SNOW_WORLD_ANCHOR_STEP
            } else if delta < -SNOW_WORLD_ANCHOR_DEADBAND {
                let steps = ((-delta - SNOW_WORLD_ANCHOR_DEADBAND) / SNOW_WORLD_ANCHOR_STEP)
                    .ceil()
                    .max(1.0);
                anchor - steps * SNOW_WORLD_ANCHOR_STEP
            } else {
                anchor
            }
        }

        let mut anchor = self.world_anchor.unwrap_or_else(|| {
            glam::Vec3::new(
                snapped(camera_position.x),
                snapped(camera_position.y),
                snapped(camera_position.z),
            )
        });
        anchor.x = advance_axis(anchor.x, camera_position.x);
        anchor.y = advance_axis(anchor.y, camera_position.y);
        anchor.z = advance_axis(anchor.z, camera_position.z);
        self.world_anchor = Some(anchor);
        anchor
    }
    fn particle_count(&self) -> u32 {
        let scale = if self.density_scale.is_finite() {
            self.density_scale
                .clamp(0.0, crate::world_effects::MAX_PARTICLE_CLOUDS as f32)
        } else {
            1.0
        };
        (SNOW_PARTICLES_PER_CLOUD as f32 * scale * self.flake_density.clamp(0.0, super::SNOW_FLAKE_DENSITY_MAX))
            .round()
            .clamp(0.0, SNOW_MAX_PARTICLES as f32) as u32
    }

    pub fn rebuild_collision_bind_group(
        &mut self,
        device: &wgpu::Device,
        collision_view: &wgpu::TextureView,
        air_gap_view: &wgpu::TextureView,
        wind_noise_view: &wgpu::TextureView,
        wind_noise_sampler: &wgpu::Sampler,
    ) {
        if let Some(blizzard) = self.blizzard.as_mut() {
            blizzard.rebuild_field(device, collision_view, air_gap_view);
        }
        self.gpu.sim_bind_group = create_snow_sim_bind_group(
            device,
            &self.gpu.sim_layout,
            &self.gpu.particle_buffer,
            &self.gpu.sim_uniform_buffer,
            collision_view,
            wind_noise_view,
            wind_noise_sampler,
        );
    }

    pub fn rebuild_render_pipeline(
        &mut self,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
    ) {
        self.gpu.render_format = surface_format;
        self.gpu.render_samples = sample_count;
        self.gpu.render_pipeline = None;
        if let Some(blizzard) = self.blizzard.as_mut() {
            blizzard.set_target(surface_format, sample_count);
        }
    }

    /// Request the pipelines in use for another scene target. After the usual rebuild
    /// the owner finds them by their job key.
    pub fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        if !self.enabled { return; }
        if let Some(blizzard) = self.blizzard.as_mut().filter(|blizzard| blizzard.usable()) {
            blizzard.prewarm_scene_target(jobs, device, format, samples);
        } else if self.gpu.render_pipeline.is_some() {
            let gpu = &mut self.gpu;
            let current = (gpu.render_format, gpu.render_samples, gpu.render_pipeline.take());
            (gpu.render_format, gpu.render_samples) = (format, samples);
            self.ensure_render_pipeline(jobs, device);
            let gpu = &mut self.gpu;
            (gpu.render_format, gpu.render_samples, gpu.render_pipeline) = current;
        }
    }

    pub fn ensure_render_pipeline(
        &mut self,
        jobs: &mut PipelineJobManager,
        device: &wgpu::Device,
    ) {
        let density = self.flake_density;
        let (batch, cull) = (self.flake_batch, self.flake_cull);
        if let Some(blizzard) = self.blizzard.as_mut().filter(|blizzard| blizzard.usable()) {
            blizzard.set_strategy(batch, cull);
            blizzard.reserve(device, density);
            blizzard.ensure_pipelines(jobs, device);
            if blizzard.usable() {
                return;
            }
        }
        if self.gpu.render_pipeline.is_some() || !self.legacy_flakes() {
            return;
        }
        let config = pipeline_hash(&(self.gpu.render_format, self.gpu.render_samples));
        let key = PipelineJobKey::new("snow", 0, config);
        if let Some(pipeline) = jobs.take_ready(key) {
            self.gpu.render_pipeline = Some(pipeline);
            return;
        }
        let device = device.clone();
        let layout = self.gpu.render_pipeline_layout.clone();
        let shader = self.gpu.render_shader.clone();
        let format = self.gpu.render_format;
        let samples = self.gpu.render_samples;
        jobs.request(key, "snow flakes", move || {
            create_snow_render_pipeline(&device, &layout, &shader, format, samples)
        });
    }

    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        camera: &Camera,
        frame_time: f32,
        previous_frame_time: f32,
        viewport_height: u32,
        weather_wind: crate::ocean::OceanWind,
        occlusion: Option<WeatherOcclusionInfo>,
        sun_color: [f32; 3],
        sun_intensity: f32,
        snow_color: [f32; 3],
    ) {
        if self.blizzard_active() {
            let frozen = self.frozen;
            let density = self.flake_density;
            if let Some(blizzard) = self.blizzard.as_mut() {
                blizzard.prepare(queue, camera, frame_time, previous_frame_time, frozen, occlusion, sun_color, sun_intensity, weather_wind, density, snow_color);
            }
            return;
        }
        if !self.legacy_flakes() {
            return;
        }
        let dt = if previous_frame_time > 0.0 {
            (frame_time - previous_frame_time).clamp(0.0, 0.05)
        } else {
            1.0 / 120.0
        };
        let (collision_uv, collision_width, collision_height) = occlusion.map_or(
            ([0.0; 4], 0, 0),
            |info| {
                (
                    [
                        info.min_xz[0],
                        info.min_xz[1],
                        info.inv_extent_xz[0],
                        info.inv_extent_xz[1],
                    ],
                    info.width,
                    info.height,
                )
            },
        );
        let wind = weather_wind.at(frame_time);
        let weather = weather_wind.sanitize();
        let angle = weather.direction.to_radians();
        let spawn_radius = 900.0;
        let anchor = self.world_anchor(camera.position);
        let sim = SnowSimUniform {
            // Persistent world anchor; the live camera Y is carried separately for roof tests.
            camera_dt: [anchor.x, anchor.y, anchor.z, dt],
            // A tighter/shallower local volume than rain keeps overdraw low while
            // still surrounding the player with enough slow-moving flakes.
            spawn: [spawn_radius, 300.0, 850.0, 145.0],
            wind_time: [wind[0], wind[1], frame_time, 26.0],
            weather: [
                angle.cos() * weather.speed,
                angle.sin() * weather.speed,
                camera.position.y,
                weather_wind.snow_turbulence(frame_time),
            ],
            collision_uv,
            counts: [self.particle_count(), collision_width, collision_height, 0],
        };
        queue.write_buffer(&self.gpu.sim_uniform_buffer, 0, bytemuck::bytes_of(&sim));

        // Snow is a bright high-albedo medium. Keep the flakes below pure white
        // so HDR/bloom has room for real highlights and does not turn every flake
        // into a glowing dot.
        let sun_scale = (sun_intensity / 250.0).max(0.0).sqrt().clamp(0.55, 1.12);
        let sun = glam::Vec3::from_array(sun_color).max(glam::Vec3::splat(0.10));
        let base = glam::Vec3::new(0.82, 0.87, 0.93);
        let lit = (base * 0.78 + sun * 0.22) * sun_scale;
        let render = SnowRenderUniform {
            appearance: [1.25, 3.35, 0.52, viewport_height.max(1) as f32],
            color: [lit.x, lit.y, lit.z, 1.0],
            motion: [0.0, 52.0, 900.0, 1_650.0],
        };
        queue.write_buffer(
            &self.gpu.render_uniform_buffer,
            0,
            bytemuck::bytes_of(&render),
        );
    }

    pub fn dispatch_simulation(&mut self, encoder: &mut wgpu::CommandEncoder, camera_bind_group: &wgpu::BindGroup) {
        if !self.enabled {
            if let Some(blizzard) = self.blizzard.as_mut() {
                blizzard.suspend();
            }
            return;
        }
        if self.blizzard_active() {
            if let Some(blizzard) = self.blizzard.as_mut() {
                blizzard.dispatch(encoder, camera_bind_group);
            }
            return;
        }
        if self.frozen || !self.legacy_flakes() {
            return;
        }
        let count = self.particle_count();
        if count == 0 {
            return;
        }
        let groups = (count + SNOW_COMPUTE_GROUP_SIZE - 1) / SNOW_COMPUTE_GROUP_SIZE;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("JKA GPU snow simulation"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.gpu.sim_pipeline);
        pass.set_bind_group(0, &self.gpu.sim_bind_group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
    }

    pub fn render<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera_bind_group: &'a wgpu::BindGroup,
    ) {
        if !self.enabled {
            return;
        }
        if let Some(blizzard) = self.blizzard.as_ref().filter(|blizzard| blizzard.usable()) {
            blizzard.render(pass, camera_bind_group);
            return;
        }
        let Some(pipeline) = self.gpu.render_pipeline.as_ref().filter(|_| self.legacy_flakes()) else {
            return;
        };
        let count = self.particle_count();
        if count == 0 {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, &self.gpu.render_bind_group, &[]);
        pass.draw(0..4, 0..count);
    }
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

use crate::gpu_bindings::storage_buffer_entry;

fn create_snow_sim_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    particle_buffer: &wgpu::Buffer,
    sim_uniform_buffer: &wgpu::Buffer,
    collision_view: &wgpu::TextureView,
    wind_noise_view: &wgpu::TextureView,
    wind_noise_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA GPU snow simulation bind group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: particle_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: sim_uniform_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(collision_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(wind_noise_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(wind_noise_sampler),
            },
        ],
    })
}

fn create_snow_gpu_resources(
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
    collision_view: &wgpu::TextureView,
    wind_noise_view: &wgpu::TextureView,
    wind_noise_sampler: &wgpu::Sampler,
) -> SnowGpuResources {
    let particles = vec![SnowParticle::zeroed(); SNOW_MAX_PARTICLES as usize];
    let particle_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU snow particle state"),
        contents: bytemuck::cast_slice(&particles),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    });
    let sim_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU snow simulation uniform"),
        contents: bytemuck::bytes_of(&SnowSimUniform {
            camera_dt: [0.0, 0.0, 0.0, 1.0 / 120.0],
            spawn: [900.0, 300.0, 850.0, 145.0],
            wind_time: [0.0, 0.0, 0.0, 26.0],
            weather: [0.0; 4],
            collision_uv: [0.0; 4],
            counts: [SNOW_PARTICLES_PER_CLOUD, 0, 0, 0],
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA GPU snow simulation layout"),
        entries: &[
            storage_buffer_entry(0, false, wgpu::ShaderStages::COMPUTE),
            uniform_entry(1, wgpu::ShaderStages::COMPUTE),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let sim_bind_group = create_snow_sim_bind_group(
        device,
        &sim_layout,
        &particle_buffer,
        &sim_uniform_buffer,
        collision_view,
        wind_noise_view,
        wind_noise_sampler,
    );
    let sim_shader = crate::renderer::slang_source::no_module(device);
    let sim_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA GPU snow simulation pipeline layout"),
        bind_group_layouts: &[Some(&sim_layout)],
        immediate_size: 0,
    });
    let sim_pipeline = crate::renderer::screen_slang::compute(device, crate::renderer::screen_slang::ComputeShader::SnowSim, &wgpu::ComputePipelineDescriptor {
        label: Some("JKA GPU snow simulation pipeline"),
        layout: Some(&sim_pipeline_layout),
        module: &sim_shader,
        entry_point: Some("cs_main"),
        compilation_options: Default::default(),
        cache: crate::pipeline_cache::get().as_ref(),
    });

    let render_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("JKA GPU snow render uniform"),
        contents: bytemuck::bytes_of(&SnowRenderUniform {
            appearance: [1.25, 3.35, 0.52, 1.0],
            color: [0.82, 0.87, 0.93, 1.0],
            motion: [0.0, 52.0, 900.0, 1_650.0],
        }),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let render_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("JKA GPU snow render layout"),
        entries: &[
            storage_buffer_entry(0, true, wgpu::ShaderStages::VERTEX),
            uniform_entry(1, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let render_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA GPU snow render bind group"),
        layout: &render_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: particle_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: render_uniform_buffer.as_entire_binding(),
            },
        ],
    });
    let render_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA GPU snow render pipeline layout"),
        bind_group_layouts: &[Some(camera_layout), Some(&render_layout)],
        immediate_size: 0,
    });
    let render_shader = crate::renderer::slang_source::no_module(device);

    SnowGpuResources {
        particle_buffer,
        sim_uniform_buffer,
        sim_layout,
        sim_bind_group,
        sim_pipeline,
        render_uniform_buffer,
        render_bind_group,
        render_pipeline_layout,
        render_shader,
        render_pipeline: None,
        render_format: surface_format,
        render_samples: sample_count,
    }
}

fn create_snow_render_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    let additive = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    };
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::Snow, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA GPU snow flake pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(additive),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

#[cfg(test)]
pub mod layout_tests {
    use super::*;
    use std::mem::size_of;

    #[test]
    fn gpu_structs_remain_vec4_aligned() {
        assert_eq!(size_of::<SnowParticle>(), 48);
        assert_eq!(size_of::<SnowSimUniform>(), 96);
        assert_eq!(size_of::<SnowRenderUniform>(), 48);
    }
}
