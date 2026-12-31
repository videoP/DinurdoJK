//! Rend2 local environment captures. See PROVENANCE.md in this directory.
use crate::renderer::models::pipelines::create_reflection_world_pipeline;
use crate::renderer::world::pipelines::{compile_pipeline_jobs, reflected_pipeline_key};
use crate::renderer::{
    aabb_intersects_clip_frustum, camera_depth_clear, depth_format, pipeline_hash, BTreeMap, BTreeSet,
    CameraUniform, DrawClass, Mat4, PipelineJobKey, PipelineKey, Renderer, Vec3, WorldGpu, WorldShaderVariantKey,
};
use wgpu::util::DeviceExt;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
use crate::renderer::screen_slang::{self, ScreenShader};
#[path = "cubemap_view.rs"]
pub mod view;

pub(super) fn texture(device: &wgpu::Device, label: &str, size: u32, layers: u32, mips: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

pub(super) fn face_view(texture: &wgpu::Texture, face: u32, mip: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

pub(super) fn cube_view(texture: &wgpu::Texture, mip: Option<u32>) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: mip.unwrap_or(0),
        mip_level_count: mip.map(|_| 1),
        array_layer_count: Some(6),
        ..Default::default()
    })
}

pub(super) fn filter_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    entry: &str,
) -> wgpu::RenderPipeline {
    let (slang, layout) = if entry == "fs_brdf" {
        let empty = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        (ScreenShader::CubemapBrdf, empty)
    } else {
        let filter = screen_slang::single_group_layout(
            device,
            entry,
            wgpu::ShaderStages::FRAGMENT,
            &[
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::Cube,
                    multisampled: false,
                },
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                screen_slang::buffer(wgpu::BufferBindingType::Uniform),
            ],
        );
        (ScreenShader::CubemapFilter, filter)
    };
    screen_slang::render(device, slang, &wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    })
}

pub(super) fn filter_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    view: &wgpu::TextureView,
    group: Option<&wgpu::BindGroup>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Rend2 cubemap filter"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    if let Some(group) = group {
        pass.set_bind_group(0, group, &[]);
    }
    pass.draw(0..3, 0..1);
}

pub(in crate::renderer) fn create_brdf_lut(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> wgpu::TextureView {
    let shader = crate::renderer::slang_source::no_module(device);
    let pipeline = filter_pipeline(device, &shader, "fs_brdf");
    let lut = texture(device, "Rend2 environment BRDF LUT", 128, 1, 1);
    let view = lut.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    filter_pass(&mut encoder, &pipeline, &view, None);
    queue.submit([encoder.finish()]);
    view
}

pub(super) fn filter_group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    values: [f32; 4],
) -> wgpu::BindGroup {
    let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Rend2 cubemap face/mip"),
        contents: bytemuck::cast_slice(&values),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Rend2 cubemap filter inputs"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: params.as_entire_binding(),
            },
        ],
    })
}

fn submit_capture_work(device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
    // Rend2 issues pending commands per probe. Keep a map with many captures
    // from becoming one enormous GPU command buffer, while preserving queue
    // order with the lightmap work already recorded for this frame.
    let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("JKA frame after cubemap work") });
    let completed = std::mem::replace(encoder, next);
    queue.submit([completed.finish()]);
}

/// What the captures depend on.
#[derive(Clone, Copy, PartialEq)]
struct LightKey {
    variant: WorldShaderVariantKey,
    /// Relighting only: coarse sun direction, sky and sky strength.
    sky: [i32; 5],
    bakes: u32,
    /// Coarse colour of the light on the map: the sun's, then the ambient.
    colors: [i32; 6],
    /// Rewrites of the relit and the weather light lightmaps. They land after the colour that
    /// asked for them, so the colour alone would capture the old pages.
    pages: [u64; 2],
}

struct Pipelines {
    variant: WorldShaderVariantKey,
    world: BTreeMap<PipelineKey, wgpu::RenderPipeline>,
    downsample: wgpu::RenderPipeline,
    prefilter: wgpu::RenderPipeline,
}

struct Running {
    key: LightKey,
    raw: wgpu::Texture,
    depth: wgpu::TextureView,
    probe: usize,
    face: usize,
}

/// `ReflectionProbeGpuSet::refresh`: the probes are drawn at map load, before the relit light is there, and
/// again whenever that light has changed, one cube face per frame.
#[derive(Default)]
pub(in crate::renderer) struct ProbeRefresh {
    pipelines: Option<Pipelines>,
    job: Option<(WorldShaderVariantKey, PipelineJobKey)>,
    captured: Option<LightKey>,
    /// Drawn once: the second pass bounces this light between the probes, not the one before it.
    bounced: Option<LightKey>,
    running: Option<Running>,
    started: Option<std::time::Instant>,
    bakes: u32,
    baking: bool,
}

/// Least time between two refreshes under a moving sun.
const REFRESH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

fn capture_depth(device: &wgpu::Device, size: u32) -> wgpu::TextureView {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Rend2 capture depth"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: depth_format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    }).create_view(&Default::default())
}

fn raw_cube(device: &wgpu::Device, size: u32) -> wgpu::Texture {
    texture(device, "Rend2 raw capture", size, 6, size.ilog2() + 1)
}

impl Renderer {
    /// The existing world material shader performs the capture, with the
    /// main-camera-only effects disabled just as in a reflected view.
    fn probe_variant(&self, world: &WorldGpu) -> WorldShaderVariantKey {
        WorldShaderVariantKey {
            pbr: true,
            pom: self.pom_enabled,
            pom_mip_aware: true,
            deluxe: true,
            deluxe_specular: self.effective_deluxe_specular() > 0.0,
            pbr_vertex_lightgrid: world.active_pipeline_variant.pbr_vertex_lightgrid,
            baked_sun_relight: world.active_pipeline_variant.baked_sun_relight,
            ..Default::default()
        }
    }

    fn probe_light_key(&self, world: &WorldGpu, bakes: u32) -> LightKey {
        let sky = if self.sun_override {
            let [x, y, z] = self.active_sun().direction.map(|v| (v * 12.0).round() as i32);
            [x, y, z, i32::from(self.sky_backend), (self.sky_world_lighting_strength * 8.0).round() as i32]
        } else { [0; 5] };
        let colors = if self.sun_override {
            let sun = self.relit_celestial();
            let ambient = self.relight_ambient_target();
            std::array::from_fn(|i| {
                let light = if i < 3 { sun.color[i] * sun.intensity.max(0.0) / 255.0 } else { ambient[i - 3] / 255.0 };
                (light * 32.0).round() as i32
            })
        } else { [0; 6] };
        let pages = [
            world.baked_sun_cache.as_ref().and_then(|cache| cache.grass_revision()).unwrap_or(0),
            world.static_sun.weather_light.lightmap_revision(),
        ];
        LightKey { variant: self.probe_variant(world), sky, bakes, colors, pages }
    }

    fn probe_camera(&self, position: Vec3, face: usize, time: f32) -> (Mat4, wgpu::BindGroup) {
        let (matrix, direction) = view::view_projection(position, face);
        let uniform = CameraUniform {
            view_proj: matrix.to_cols_array_2d(),
            camera_pos_time: position.extend(time).to_array(),
            clip_plane: [0.0; 4],
            render_flags: [1, 0, 0, 0],
            camera_forward: direction.extend(0.0).to_array(),
            unjittered_view_proj: matrix.to_cols_array_2d(),
            previous_unjittered_view_proj: matrix.to_cols_array_2d(),
            jump_shade: [0.0; 4],
            foliage_wind: [0.0; 4],
            world_features: [0; 4],
        };
        let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Rend2 capture camera"),
            contents: bytemuck::bytes_of(&uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = crate::foliage::scene_camera_group(&self.device, Some("Rend2 capture camera"), &self.camera_layout, &buffer,
            &self.weather.rain.gpu.wind_noise_view,
            &self.weather.rain.gpu.wind_noise_sampler, Some(self.vanilla_wake_gpu.bindings()));
        (matrix, group)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_probe_face(
        &self,
        world: &WorldGpu,
        pipelines: &BTreeMap<PipelineKey, wgpu::RenderPipeline>,
        position: [f32; 3],
        face: usize,
        (matrix, camera): &(Mat4, wgpu::BindGroup),
        raw: &wgpu::Texture,
        depth_view: &wgpu::TextureView,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let cluster = world
            .visibility
            .as_ref()
            .and_then(|v| v.cluster_at(crate::scene::jka_position(position)));
        let indices = cluster
            .and_then(|c| world.coarse_visible_batches_by_cluster.get(c))
            .unwrap_or(&world.coarse_all_batches);
        let view = face_view(raw, face as u32, 0);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Rend2 cubemap capture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(camera_depth_clear()),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(2, &world.lighting_bind_group, &[]);
        pass.set_bind_group(3, &self.shadow_resources.receiver_bind_group, &[]);
        pass.set_bind_group(4, &self.planar_reflection.reflection_pass_bind_group, &[]);
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for &index in indices {
            let batch = &world.coarse_batches[index];
            // Captures contain static BSP scenery, not players or
            // moving entities, promoted FFT water or Force-only art.
            if batch.is_inline_entity || batch.source.force_sight_only {
                continue;
            }
            if batch.source.pipeline.class != DrawClass::Sky
                && !aabb_intersects_clip_frustum(batch.bounds_min, batch.bounds_max, *matrix)
            {
                continue;
            }
            let Some(pipeline) = pipelines.get(&batch.source.pipeline) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &batch.bind_group, &[]);
            pass.draw_indexed(batch.full_indexed_range.clone(), 0, 0..1);
        }
    }

    /// Filters a complete raw capture into the probe the surfaces read.
    #[allow(clippy::too_many_arguments)]
    fn filter_probe(
        &self,
        world: &WorldGpu,
        downsample: &wgpu::RenderPipeline,
        prefilter: &wgpu::RenderPipeline,
        index: usize,
        position: [f32; 3],
        raw: &wgpu::Texture,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        for mip in 1..raw.mip_level_count() {
            let previous = cube_view(raw, Some(mip - 1));
            let width = (raw.width() >> mip).max(1);
            for face in 0..6 {
                let group = filter_group(
                    &self.device,
                    downsample,
                    &previous,
                    &world.reflection_probes.sampler,
                    [width as f32, face as f32, 0.0, 1.0],
                );
                filter_pass(encoder, downsample, &face_view(raw, face, mip), Some(&group));
            }
        }
        let destination = &world.reflection_probes.probes[index]._texture;
        let luma = world
            .entity_light_grid
            .as_ref()
            .and_then(|g| g.sample_classic_entity_light(crate::scene::jka_position(position)))
            .map(|light| {
                let luminance = |rgb: [f32; 3]| {
                    (rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722) / 255.0
                };
                luminance(light.directed)
                    .max(luminance(light.ambient))
                    .max(0.0001)
            })
            .unwrap_or(1.0);
        let source = cube_view(raw, None);
        for mip in 0..destination.mip_level_count() {
            let roughness = mip as f32 / (destination.mip_level_count() - 1).max(1) as f32;
            let width = (destination.width() >> mip).max(1);
            for face in 0..6 {
                let group = filter_group(
                    &self.device,
                    prefilter,
                    &source,
                    &world.reflection_probes.sampler,
                    [width as f32, face as f32, roughness, luma],
                );
                filter_pass(encoder, prefilter, &face_view(destination, face, mip), Some(&group));
            }
        }
    }

    pub(in crate::renderer) fn encode_generated_cubemaps(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        time: f32,
    ) {
        if !self.pbr_enabled || !self.pbr_cubemaps || !self.reflection_quality.pbr_probes_enabled()
        {
            return;
        }
        let Some(world) = self.world.as_ref() else { return };
        if !world.reflection_probes.capture_pending {
            if world.reflection_probes.probes.iter().any(|probe| probe.capture_position.is_some()) {
                self.refresh_generated_cubemaps(encoder, time);
            }
            return;
        }
        let started = std::time::Instant::now();
        let captures: Vec<_> = world
            .reflection_probes
            .probes
            .iter()
            .enumerate()
            .filter_map(|(index, probe)| {
                probe.capture_position
                    .map(|position| (index, position, raw_cube(&self.device, probe._texture.width())))
            })
            .collect();
        if captures.is_empty() {
            return;
        }
        let key = self.probe_light_key(world, 0);
        let pipelines = crate::renderer::world::pipelines::create_reflection_pipelines(
            &self.device,
            &self.world_pipeline_layout_lean,
            FORMAT,
            &world.coarse_batches,
            true,
            key.variant,
        );
        let shader = crate::renderer::slang_source::no_module(&self.device);
        let downsample = filter_pipeline(&self.device, &shader, "fs_downsample");
        let prefilter = filter_pipeline(&self.device, &shader, "fs_prefilter");
        let size = captures[0].2.width();
        let depth_view = capture_depth(&self.device, size);
        let cameras: Vec<Vec<_>> = captures.iter()
            .map(|&(_, position, _)| (0..6).map(|face| self.probe_camera(Vec3::from_array(position), face, time)).collect())
            .collect();
        // One direct capture plus two reflection bounces, matching the user's
        // TaystJK r_cubeMappingBounces=2. All faces of a bounce finish before
        // any destination probe is updated: never read and render one texture.
        for _bounce in 0..=2 {
            for ((_, position, raw), faces) in captures.iter().zip(&cameras) {
                for (face, camera) in faces.iter().enumerate() {
                    self.draw_probe_face(world, &pipelines, *position, face, camera, raw, &depth_view, encoder);
                }
                submit_capture_work(&self.device, &self.queue, encoder);
            }
            for (index, position, raw) in &captures {
                self.filter_probe(world, &downsample, &prefilter, *index, *position, raw, encoder);
                submit_capture_work(&self.device, &self.queue, encoder);
            }
        }
        println!("[PBR CUBEMAPS] generated {} local probes, six {}x{} faces, GGX mips, 2 bounces; CPU encode {:.1} ms",
            captures.len(), size, size, started.elapsed().as_secs_f64()*1000.0);
        let baking = self.probe_light_baking(world);
        let probes = &mut self.world.as_mut().unwrap().reflection_probes;
        probes.capture_pending = false;
        probes.refresh = ProbeRefresh {
            pipelines: Some(Pipelines { variant: key.variant, world: pipelines, downsample, prefilter }),
            captured: Some(key),
            baking,
            ..Default::default()
        };
    }

    /// The relit light is still being traced. Live never reads the authored lightmap, so its sun search is no wait.
    fn probe_light_baking(&self, world: &WorldGpu) -> bool {
        self.sun_override
            && (world.static_sun.capture_pending() || (!self.fully_realtime_world() && world.sun_bake.capture_pending()))
    }

    /// Draws at most one cube face, and only while the probes hold an older light than the world's.
    fn refresh_generated_cubemaps(&mut self, encoder: &mut wgpu::CommandEncoder, time: f32) {
        let Some(world) = self.world.as_mut() else { return };
        let mut state = std::mem::take(&mut world.reflection_probes.refresh);
        self.advance_probe_refresh(&mut state, encoder, time);
        if let Some(world) = self.world.as_mut() { world.reflection_probes.refresh = state; }
    }

    fn advance_probe_refresh(&mut self, state: &mut ProbeRefresh, encoder: &mut wgpu::CommandEncoder, time: f32) {
        let Some(world) = self.world.as_ref() else { return };
        let baking = self.probe_light_baking(world);
        if state.baking && !baking { state.bakes += 1; }
        state.baking = baking;
        if baking { return; }
        let key = self.probe_light_key(world, state.bakes);
        if state.running.as_ref().is_some_and(|running| running.key.variant != key.variant) { state.running = None; }
        if state.running.is_none() {
            if state.captured == Some(key) || state.started.is_some_and(|at| at.elapsed() < REFRESH_INTERVAL) { return; }
            if !self.probe_refresh_pipelines(state, key.variant) { return; }
            let Some(world) = self.world.as_ref() else { return };
            let Some(size) = world.reflection_probes.probes.iter()
                .find(|probe| probe.capture_position.is_some()).map(|probe| probe._texture.width()) else { return };
            state.started = Some(std::time::Instant::now());
            state.running = Some(Running {
                key, raw: raw_cube(&self.device, size), depth: capture_depth(&self.device, size), probe: 0, face: 0,
            });
        }
        let Some(world) = self.world.as_ref() else { return };
        let (Some(running), Some(pipelines)) = (state.running.as_mut(), state.pipelines.as_ref()) else { return };
        let probes = &world.reflection_probes.probes;
        while probes.get(running.probe).is_some_and(|probe| probe.capture_position.is_none()) { running.probe += 1; }
        let Some(position) = probes.get(running.probe).and_then(|probe| probe.capture_position) else {
            (state.captured, state.bounced) = if state.bounced == Some(running.key) {
                (Some(running.key), None)
            } else {
                (None, Some(running.key))
            };
            state.running = None;
            rverbose!(1, "[PBR CUBEMAPS] refreshed the local probes for the current light");
            return;
        };
        // The other probes' present contents are this capture's bounce light.
        if running.face < 6 {
            let camera = self.probe_camera(Vec3::from_array(position), running.face, time);
            self.draw_probe_face(world, &pipelines.world, position, running.face, &camera, &running.raw, &running.depth, encoder);
            running.face += 1;
            return;
        }
        self.filter_probe(world, &pipelines.downsample, &pipelines.prefilter, running.probe, position, &running.raw, encoder);
        running.probe += 1;
        running.face = 0;
    }

    /// Whether the capture's shaders for this lighting are there; compiles them in the background.
    fn probe_refresh_pipelines(&mut self, state: &mut ProbeRefresh, variant: WorldShaderVariantKey) -> bool {
        if state.pipelines.as_ref().is_some_and(|pipelines| pipelines.variant == variant) { return true; }
        if let Some((_, job)) = state.job.filter(|(wanted, _)| *wanted == variant) {
            if let Some(ready) = self.pipeline_jobs.take_ready::<Pipelines>(job) {
                state.pipelines = Some(ready);
                state.job = None;
                return true;
            }
            if self.pipeline_jobs.is_compiling(job) || self.pipeline_jobs.is_failed(job) { return false; }
        }
        let Some(world) = self.world.as_ref() else { return false };
        let keys: Vec<PipelineKey> = world.coarse_batches.iter()
            .map(|batch| batch.source.pipeline).collect::<BTreeSet<_>>().into_iter().collect();
        let job = PipelineJobKey::new("pbr-cubemap", 0, pipeline_hash(&(variant, &keys)));
        state.job = Some((variant, job));
        let device = self.device.clone();
        let layout = self.world_pipeline_layout_lean.clone();
        self.pipeline_jobs.request(job, "PBR cubemap refresh", move || {
            let world = compile_pipeline_jobs("pbr-cubemap", keys.clone(), |&key| create_reflection_world_pipeline(
                &device, &layout, reflected_pipeline_key(key), true, variant));
            let shader = crate::renderer::slang_source::no_module(&device);
            Pipelines {
                variant,
                world: keys.into_iter().zip(world).collect(),
                downsample: filter_pipeline(&device, &shader, "fs_downsample"),
                prefilter: filter_pipeline(&device, &shader, "fs_prefilter"),
            }
        });
        false
    }
}
