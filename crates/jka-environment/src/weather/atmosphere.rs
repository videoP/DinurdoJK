//! Modern GPU presentation for the legacy `r_we spacedust` cloud. Sand weather
//! is the Fluid Ninja Sand level (`weather/snow.rs`, `renderer/ninja_snow_volume.rs`).
//!
//! Unlike rain this effect does not need per-particle collision state.  Its particles
//! are therefore generated analytically in the vertex shader from stable world-space
//! periodic cells.  That avoids a storage buffer and compute dispatch entirely while
//! preserving the useful legacy behaviour: spacedust stays almost fixed without wind
//! and remains camera-local in cost.

use crate::{
    pipeline_jobs::{hash_config as pipeline_hash, PipelineJobKey, PipelineJobManager},
};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

const MAX_SPACE_DUST: u32 = 16_384;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AtmosphereUniform {
    /// instantaneous wind X/Z, effect-local time, absolute frame time.
    wind_time: [f32; 4],
    /// spacedust strength, reserved x3.
    strength: [f32; 4],
}

pub struct AtmosphereSystem {
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    pipeline: Option<wgpu::RenderPipeline>,
    render_format: wgpu::TextureFormat,
    render_samples: u32,
    space_particles: u32,
    space_strength: f32,
    frozen: bool,
    effect_time: f32,
    previous_frame_time: f32,
    held_wind: [f32; 2],
}

impl AtmosphereSystem {
    pub fn new(
        device: &wgpu::Device,
        camera_layout: &wgpu::BindGroupLayout,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
    ) -> Self {
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA legacy atmosphere uniform"),
            contents: bytemuck::bytes_of(&AtmosphereUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA legacy atmosphere layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA legacy atmosphere bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA legacy atmosphere pipeline layout"),
            bind_group_layouts: &[Some(camera_layout), Some(&layout)],
            immediate_size: 0,
        });
        let shader = crate::renderer::slang_source::no_module(device);
        Self {
            uniform_buffer,
            bind_group,
            pipeline_layout,
            shader,
            pipeline: None,
            render_format: surface_format,
            render_samples: sample_count,
            space_particles: 0,
            space_strength: 0.0,
            frozen: false,
            effect_time: 0.0,
            previous_frame_time: 0.0,
            held_wind: [0.0; 2],
        }
    }

    pub fn active(&self) -> bool {
        self.space_particles != 0
    }

    pub fn space_strength(&self) -> f32 {
        self.space_strength
    }

    /// `r_we spacedust` mote count and `r_we freeze`.
    pub fn set_space_dust(&mut self, count: u32, frozen: bool) {
        self.space_particles = count.min(MAX_SPACE_DUST);
        self.space_strength = (count as f32 / 1800.0).clamp(0.0, 1.25);
        self.frozen = frozen;
    }

    pub fn rebuild_render_pipeline(
        &mut self,
        surface_format: wgpu::TextureFormat,
        sample_count: u32,
    ) {
        self.render_format = surface_format;
        self.render_samples = sample_count;
        self.pipeline = None;
    }

    /// Request the pipelines in use for another scene target. After the usual rebuild
    /// the owner finds them by their job key.
    pub fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        if self.pipeline.is_none() { return; }
        let current = (self.render_format, self.render_samples, self.pipeline.take());
        (self.render_format, self.render_samples) = (format, samples);
        self.ensure_pipeline(jobs, device);
        (self.render_format, self.render_samples, self.pipeline) = current;
    }

    pub fn ensure_pipeline(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if !self.active() || self.pipeline.is_some() {
            return;
        }
        let key = PipelineJobKey::new(
            "legacy-atmosphere",
            0,
            pipeline_hash(&(self.render_format, self.render_samples)),
        );
        if let Some(pipeline) = jobs.take_ready(key) {
            self.pipeline = Some(pipeline);
            return;
        }
        let device = device.clone();
        let layout = self.pipeline_layout.clone();
        let shader = self.shader.clone();
        let format = self.render_format;
        let samples = self.render_samples;
        jobs.request(key, "spacedust particles", move || {
            create_pipeline(&device, &layout, &shader, format, samples)
        });
    }

    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        frame_time: f32,
        weather_wind: crate::ocean::OceanWind,
    ) {
        let dt = if self.previous_frame_time > 0.0 {
            (frame_time - self.previous_frame_time).clamp(0.0, 0.05)
        } else {
            1.0 / 120.0
        };
        self.previous_frame_time = frame_time;
        if !self.frozen {
            self.effect_time += dt;
            self.held_wind = weather_wind.at(frame_time);
        }
        let uniform = AtmosphereUniform {
            wind_time: [self.held_wind[0], self.held_wind[1], self.effect_time, frame_time],
            strength: [self.space_strength, 0.0, 0.0, 0.0],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    pub fn render<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        camera_bind_group: &'a wgpu::BindGroup,
    ) {
        let Some(pipeline) = self.pipeline.as_ref().filter(|_| self.active()) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        pass.draw(0..4, 0..self.space_particles);
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::Atmosphere, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA spacedust particle pipeline"),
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
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}
