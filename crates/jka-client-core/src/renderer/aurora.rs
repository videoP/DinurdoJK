//! The aurora layer over any sky (`r_aurora`).
//!
//! A style is a function of direction and time. It is drawn into a sky texture
//! a few rows per frame, so its cost is spread evenly and does not depend on
//! resolution, MSAA or how often the sky is drawn. The sky polygons then add a
//! crossfade of the last two finished textures.
use super::slang_source::{slang_file, SlangSource};
use super::world::draw::{draw_world_batch, draw_world_batch_secondary};
use super::{GpuVertex, Renderer, WorldBatch};
use crate::aurora::Settings;
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// `DOME_SIZE` and `FOOTPRINT_SIZE` in aurora.slang.
const DOME_SIZE: u32 = 1024;
const FOOTPRINT_SIZE: u32 = 1024;
const NOISE_SIZE: u32 = 256;
/// Seconds one sky texture is drawn over, then crossfaded to.
const CYCLE: f32 = 1.0 / 20.0;
/// The clock restarts here to keep shader precision.
const CLOCK_WRAP: f64 = 7200.0;

type Target = (wgpu::TextureFormat, u32);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Bake {
    /// Seconds, activity, height, amount.
    time_activity: [f32; 4],
    /// Lower colour, then 1 when the palette replaces the style's own colours.
    low: [f32; 4],
    /// Upper colour, then ray sharpness.
    high: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View {
    view_projection: [[f32; 4]; 4],
    inverse_view_projection: [[f32; 4]; 4],
    viewport_brightness_blend: [f32; 4],
    /// 1 for a display-range target, saturation, horizon fade.
    options: [f32; 4],
    /// Cosine and sine of the direction.
    turn: [f32; 4],
}

#[derive(Default)]
pub(in crate::renderer) struct AuroraState {
    pub settings: Settings,
    warm: Option<Receiver<Result<AuroraGpu, String>>>,
    gpu: Option<AuroraGpu>,
    /// A failed preparation is reported once, not retried every frame.
    failed: bool,
    active: bool,
    clock: Clock,
}

/// The layer's time: the frame time at a speed, shifted so that a new speed carries on from the same moment.
#[derive(Default)]
struct Clock {
    speed: Option<f32>,
    shift: f64,
}

impl Clock {
    fn at(&mut self, time: f32, speed: f32) -> f32 {
        let time = f64::from(time);
        if let Some(old) = self.speed.replace(speed).filter(|old| *old != speed) {
            self.shift = (self.shift + time * f64::from(old - speed)).rem_euclid(CLOCK_WRAP);
        }
        (time * f64::from(speed) + self.shift).rem_euclid(CLOCK_WRAP) as f32
    }
}

/// What a frame needs from the renderer to prepare the layer.
pub(in crate::renderer) struct Frame {
    pub target: Target,
    pub size: [u32; 2],
    pub view_proj: Mat4,
    pub portal_view_proj: Option<Mat4>,
    pub time: f32,
    pub dt: f32,
}

struct AuroraGpu {
    device: wgpu::Device,
    shader: SlangSource,
    display_layout: wgpu::BindGroupLayout,
    /// Per target format, sample count, and whether the cached clouds cover the layer.
    display: Vec<(Target, bool, wgpu::RenderPipeline)>,
    footprint_pipeline: wgpu::RenderPipeline,
    /// In `r_auroraStyle` order.
    styles: [wgpu::RenderPipeline; 3],
    bake: wgpu::Buffer,
    footprint_group: wgpu::BindGroup,
    bake_group: wgpu::BindGroup,
    footprint: wgpu::TextureView,
    domes: [wgpu::TextureView; 3],
    screen: wgpu::Buffer,
    portal: wgpu::Buffer,
    /// By the index of the dome being drawn: screen and portal views of the other two.
    display_groups: [[wgpu::BindGroup; 2]; 3],
    /// The dome being drawn; the next index is the older finished one, then the newer.
    drawing: usize,
    rows_done: u32,
    elapsed: f32,
    /// Style of the finished domes; `None` until the first.
    shown: Option<u8>,
}

impl Renderer {
    /// 0 by day, 1 at night. A vanilla sky without relighting has no clock: a
    /// dark skybox counts as night.
    fn aurora_darkness(&self) -> f32 {
        if self.aurora.settings.mode == 2 {
            return 1.0;
        }
        if self.sun_override || self.sky_backend != 0 {
            return super::lighting::sun::vanilla_sky_night_fraction(self.active_sun().direction[1]);
        }
        self.world.as_ref().filter(|world| world.primary_skybox.is_some()).map_or(0.0, |world| {
            let peak = world.sky_average.into_iter().fold(0.0, f32::max);
            1.0 - ((peak - 0.04) / 0.06).clamp(0.0, 1.0)
        })
    }

    /// Advances the sky texture and uploads the views, before the colour passes.
    pub(in crate::renderer) fn encode_aurora(&mut self, encoder: &mut wgpu::CommandEncoder, sky_visible: bool, frame: &Frame) {
        self.aurora.active = false;
        let settings = self.aurora.settings;
        if settings.mode == 0 || self.fast_sky != 0 || !sky_visible {
            return;
        }
        let look = *settings.look();
        let brightness = look.brightness * self.aurora_darkness();
        if brightness <= 0.0 {
            return;
        }
        if self.aurora.gpu.is_none() && !self.aurora.prepare(&self.device, &self.queue) {
            return;
        }
        let time = self.aurora.clock.at(frame.time, look.speed);
        let clouds = self.blue_water_sky.as_ref().and_then(|sky| sky.cloud_panorama());
        let gpu = self.aurora.gpu.as_mut().expect("prepared above");
        if !gpu.ensure_display(frame.target, clouds.map(|(layout, _)| layout)) {
            self.aurora.gpu = None;
            self.aurora.failed = true;
            return;
        }
        self.gpu_profiler.write_encoder_timestamp(encoder, super::GpuPass::Aurora, false);
        gpu.advance(&self.queue, encoder, settings, time, frame.dt);
        self.gpu_profiler.write_encoder_timestamp(encoder, super::GpuPass::Aurora, true);
        let blend = (gpu.elapsed / CYCLE).clamp(0.0, 1.0);
        let (sin, cos) = look.direction.to_radians().sin_cos();
        for (buffer, view_proj) in [(&gpu.screen, Some(frame.view_proj)), (&gpu.portal, frame.portal_view_proj)] {
            let Some(view_proj) = view_proj else { continue };
            self.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&View {
                view_projection: view_proj.to_cols_array_2d(),
                inverse_view_projection: view_proj.inverse().to_cols_array_2d(),
                viewport_brightness_blend: [frame.size[0].max(1) as f32, frame.size[1].max(1) as f32, brightness, blend],
                options: [f32::from(!float_target(frame.target.0)), look.saturation, look.horizon.max(0.001), 0.0],
                turn: [cos, sin, 0.0, 0.0],
            }));
        }
        self.aurora.active = true;
    }
}

impl AuroraState {
    pub(in crate::renderer) fn active(&self) -> bool {
        self.active
    }

    /// Adds the layer over `batches`, the sky polygons of this view. Replaces bind groups 0 and 1.
    pub(in crate::renderer) fn draw<'b>(
        &self, pass: &mut wgpu::RenderPass<'_>, target: Target, portal: bool,
        clouds: Option<(&wgpu::BindGroupLayout, &wgpu::BindGroup)>, batches: impl Iterator<Item = &'b WorldBatch>,
    ) {
        let Some(gpu) = self.gpu.as_ref().filter(|_| self.active) else { return };
        let Some((_, _, pipeline)) = gpu.display.iter().find(|(t, clouded, _)| *t == target && *clouded == clouds.is_some())
            else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &gpu.display_groups[gpu.drawing][usize::from(portal)], &[]);
        if let Some((_, group)) = clouds {
            pass.set_bind_group(1, group, &[]);
        }
        for batch in batches {
            if portal { draw_world_batch_secondary(pass, batch, 0..1) } else { draw_world_batch(pass, batch, 0..1) }
        }
    }

    /// Builds the resources on a worker. True once they are ready.
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if self.failed {
            return false;
        }
        let Some(warm) = &self.warm else {
            let (device, queue) = (device.clone(), queue.clone());
            let (tx, rx) = mpsc::sync_channel(1);
            let spawned = std::thread::Builder::new().name("aurora".into()).spawn(move || {
                let _ = tx.send(AuroraGpu::new(&device, &queue));
            });
            match spawned {
                Ok(_) => self.warm = Some(rx),
                Err(error) => {
                    log::warn!("[AURORA] cannot start preparation: {error}");
                    self.failed = true;
                }
            }
            return false;
        };
        match warm.try_recv() {
            Ok(Ok(gpu)) => self.gpu = Some(gpu),
            Err(TryRecvError::Empty) => return false,
            Ok(Err(error)) => {
                log::warn!("[AURORA] unavailable: {error}");
                self.failed = true;
            }
            Err(TryRecvError::Disconnected) => self.failed = true,
        }
        self.warm = None;
        self.gpu.is_some()
    }
}

/// A float scene is tone mapped later; other targets hold display-range colour.
fn float_target(format: wgpu::TextureFormat) -> bool {
    matches!(format, wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba32Float | wgpu::TextureFormat::Rg11b10Ufloat)
}

/// Random values whose green channel is the red one of the next z slice, as the arc's 3D noise expects.
fn value_noise() -> Vec<u8> {
    let size = NOISE_SIZE as usize;
    let mut state = 0x9e37_79b9_u32;
    let red: Vec<u8> = (0..size * size).map(|_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 24) as u8
    }).collect();
    (0..size * size).flat_map(|i| {
        let (x, y) = (i % size, i / size);
        // The shader reads green at z and red at z + 1, 37 and 17 texels further on.
        [red[i], red[((y + size - 17) % size) * size + (x + size - 37) % size]]
    }).collect()
}

impl AuroraGpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, String> {
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let shader = SlangSource::new(slang_file!("sky_weather/aurora"));
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let uniform = |binding, visibility| entry(binding, visibility, wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
        });
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding| entry(binding, fragment, wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        });
        let sampler = |binding| entry(binding, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]|
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let footprint_layout = layout("Aurora footprint", &[uniform(0, fragment)]);
        let bake_layout = layout("Aurora sky texture", &[uniform(0, fragment), texture(1), sampler(2), texture(3), sampler(4)]);
        let display_layout = layout("Aurora display",
            &[uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT), texture(1), texture(2), sampler(3)]);

        let target_view = |label, size, format| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }).create_view(&Default::default());
        let format = wgpu::TextureFormat::Rgba16Float;
        let footprint = target_view("Aurora footprint", FOOTPRINT_SIZE, format);
        let domes = std::array::from_fn(|_| target_view("Aurora sky texture", DOME_SIZE, format));
        let noise_size = wgpu::Extent3d { width: NOISE_SIZE, height: NOISE_SIZE, depth_or_array_layers: 1 };
        let noise = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Aurora value noise"),
            size: noise_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(noise.as_image_copy(), &value_noise(),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(NOISE_SIZE * 2), rows_per_image: None }, noise_size);
        let linear = |address| device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Aurora"),
            address_mode_u: address,
            address_mode_v: address,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let clamp = linear(wgpu::AddressMode::ClampToEdge);
        let buffer = |label, size: usize| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bake = buffer("Aurora clock", std::mem::size_of::<Bake>());
        let screen = buffer("Aurora view", std::mem::size_of::<View>());
        let portal = buffer("Aurora portal view", std::mem::size_of::<View>());
        let bind = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let footprint_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Aurora footprint"),
            layout: &footprint_layout,
            entries: &[bind(0, bake.as_entire_binding())],
        });
        let (noise, repeat) = (noise.create_view(&Default::default()), linear(wgpu::AddressMode::Repeat));
        let bake_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Aurora sky texture"),
            layout: &bake_layout,
            entries: &[
                bind(0, bake.as_entire_binding()),
                bind(1, wgpu::BindingResource::TextureView(&footprint)),
                bind(2, wgpu::BindingResource::Sampler(&clamp)),
                bind(3, wgpu::BindingResource::TextureView(&noise)),
                bind(4, wgpu::BindingResource::Sampler(&repeat)),
            ],
        });
        let display_groups = std::array::from_fn(|drawing| [&screen, &portal].map(|view| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Aurora display"),
                layout: &display_layout,
                entries: &[
                    bind(0, view.as_entire_binding()),
                    bind(1, wgpu::BindingResource::TextureView(&domes[(drawing + 1) % 3])),
                    bind(2, wgpu::BindingResource::TextureView(&domes[(drawing + 2) % 3])),
                    bind(3, wgpu::BindingResource::Sampler(&clamp)),
                ],
            })
        }));
        let vertex = shader.vertex(device, "aurora_bake_vertex");
        let bake_pipeline = |entry: &str, layout: &wgpu::BindGroupLayout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry), bind_group_layouts: &[Some(layout)], immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &vertex, entry_point: Some("aurora_bake_vertex"), buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader.fragment(device, entry),
                    entry_point: Some(entry),
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let footprint_pipeline = bake_pipeline("aurora_footprint", &footprint_layout);
        let styles = ["aurora_curtains", "aurora_nimitz", "aurora_arc"].map(|entry| bake_pipeline(entry, &bake_layout));
        super::ninja_fire::resolve_scopes(memory, validation)?;
        Ok(Self {
            device: device.clone(),
            shader: SlangSource::new(slang_file!("sky_weather/aurora_display")),
            display_layout, display: Vec::new(), footprint_pipeline, styles,
            bake, footprint_group, bake_group, footprint, domes, screen, portal, display_groups,
            drawing: 0, rows_done: 0, elapsed: 0.0, shown: None,
        })
    }

    /// The pipelines of this target, for a plain sky and for one with cached clouds. False when they do not build.
    fn ensure_display(&mut self, target: Target, clouds: Option<&wgpu::BindGroupLayout>) -> bool {
        for clouded in [false, true] {
            if clouded && clouds.is_none() || self.display.iter().any(|(t, c, _)| *t == target && *c == clouded) {
                continue;
            }
            // Only the current target is used; a resize or MSAA change starts over.
            self.display.retain(|(t, _, _)| *t == target);
            let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            let memory = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let pipeline = self.display_pipeline(target, clouds.filter(|_| clouded));
            if let Err(error) = super::ninja_fire::resolve_scopes(memory, validation) {
                log::warn!("[AURORA] unavailable: {error}");
                return false;
            }
            self.display.push((target, clouded, pipeline));
        }
        true
    }

    fn display_pipeline(&self, target: Target, clouds: Option<&wgpu::BindGroupLayout>) -> wgpu::RenderPipeline {
        let device = &self.device;
        let entry = if clouds.is_some() { "aurora_sky_behind_clouds" } else { "aurora_sky" };
        let mut groups = vec![Some(&self.display_layout)];
        groups.extend(clouds.map(Some));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry), bind_group_layouts: &groups, immediate_size: 0,
        });
        // Display-range targets clip: a screen blend keeps the moon and bright stars.
        let dst_factor = if float_target(target.0) { wgpu::BlendFactor::One } else { wgpu::BlendFactor::OneMinusSrc };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.shader.vertex(device, "aurora_sky_vertex"),
                entry_point: Some("aurora_sky_vertex"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                })],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: super::depth_format(),
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: target.1, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader.fragment(device, entry),
                entry_point: Some(entry),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target.0,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One, dst_factor, operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        })
    }

    /// Draws the rows this frame's share of the cycle asks for.
    fn advance(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, settings: Settings, time: f32, dt: f32) {
        let style = settings.style;
        // First use or another style: fill all three at once, so nothing stale is faded from.
        if self.shown != Some(style) {
            self.shown = Some(style);
            self.start(queue, settings, time);
            for dome in 0..3 {
                self.drawing = dome;
                self.rows_done = 0;
                self.draw_rows(encoder, style, self.total_rows(style));
            }
            self.drawing = 0;
            self.rows_done = 0;
            self.elapsed = 0.0;
            return;
        }
        self.elapsed += dt.max(0.0);
        let total = self.total_rows(style);
        // The clock is written once per texture; every row of it shows the same moment.
        if self.rows_done == 0 {
            self.start(queue, settings, time);
        }
        if self.elapsed >= CYCLE {
            self.draw_rows(encoder, style, total);
            self.drawing = (self.drawing + 1) % 3;
            self.rows_done = 0;
            // After a long frame one cycle is enough: the clock is absolute.
            self.elapsed = (self.elapsed - CYCLE).min(CYCLE * 0.5);
            return;
        }
        self.draw_rows(encoder, style, ((self.elapsed / CYCLE * total as f32).ceil() as u32).clamp(1, total));
    }

    fn start(&self, queue: &wgpu::Queue, settings: Settings, time: f32) {
        let look = settings.look();
        let [low, high] = look.colors().unwrap_or_default();
        queue.write_buffer(&self.bake, 0, bytemuck::bytes_of(&Bake {
            time_activity: [time, settings.activity, look.height, settings.amount],
            low: [low[0], low[1], low[2], f32::from(look.palette != 0)],
            high: [high[0], high[1], high[2], settings.sharpness],
        }));
    }

    /// The curtains draw their footprint first, then the sky texture that reads it.
    fn total_rows(&self, style: u8) -> u32 {
        if style == 1 { FOOTPRINT_SIZE + DOME_SIZE } else { DOME_SIZE }
    }

    fn draw_rows(&mut self, encoder: &mut wgpu::CommandEncoder, style: u8, until: u32) {
        let footprint_rows = self.total_rows(style) - DOME_SIZE;
        let (from, until) = (self.rows_done, until.max(self.rows_done));
        self.rows_done = until;
        let parts = [
            (&self.footprint, &self.footprint_pipeline, &self.footprint_group, FOOTPRINT_SIZE,
                from.min(footprint_rows)..until.min(footprint_rows)),
            (&self.domes[self.drawing], &self.styles[usize::from(style.clamp(1, 3)) - 1], &self.bake_group, DOME_SIZE,
                from.saturating_sub(footprint_rows)..until.saturating_sub(footprint_rows)),
        ];
        for (view, pipeline, group, width, rows) in parts {
            if rows.is_empty() {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Aurora sky texture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_scissor_rect(0, rows.start, width, rows.end - rows.start);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
