//! Fish and coral shadows in water without Tidewater's lighting (stock water, lakes, Hybrid). That water's bed
//! carries only baked light, so their shadow maps are laid over the opaque scene through its depth, before the fish
//! and the water draw. Each caster's strength is the sun's part of the light where it is.
//! Nothing here exists until something casts a shadow, and no world shader knows about it.
use super::{marine_fish::MarineFish, world::{reef::ReefMap, seabed_rocks::SeabedRocks}, Renderer};
use crate::ocean::{DecalMaps, FishShadowWindow, DECAL_FORMAT};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec3};

const JOB: &str = "life-shadow-decal";

/// `slope[2]` of each window holds its water plane (map units).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params { inverse_view_projection: [[f32; 4]; 4], fish: FishShadowWindow, corals: FishShadowWindow, target: [f32; 4] }

/// Color format and samples of the scene.
type Key = (wgpu::TextureFormat, u32);
/// The fish's window and water plane.
pub(in crate::renderer) type FishPicture = (FishShadowWindow, f32);
/// The window, water plane and picture id of the corals and seabed rocks (`ReefMap::prepare_shadow`).
pub(in crate::renderer) type CoralPicture = (FishShadowWindow, f32, u64);

#[derive(Default)]
pub(in crate::renderer) struct LifeShadowDecal {
    gpu: Option<Gpu>,
    failed: Option<Key>,
    compiling: bool,
    /// What this frame draws.
    fish: Option<FishPicture>,
    corals: Option<CoralPicture>,
}
struct Gpu {
    key: Key, maps: DecalMaps, layout: wgpu::BindGroupLayout, pipeline: wgpu::RenderPipeline,
    params: wgpu::Buffer, sampler: wgpu::Sampler,
    /// With the depth and maps it was made for.
    group: Option<([wgpu::TextureView; 3], wgpu::BindGroup)>,
}

impl LifeShadowDecal {
    /// `wanted`: the shadows are on, the sun is up and the water has no receivers of its own. Without, all is freed.
    pub(in crate::renderer) fn prepare(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager, key: Key,
        wanted: bool, fish: Option<FishPicture>, corals: Option<CoralPicture>) {
        (self.fish, self.corals) = (None, None);
        if !wanted {
            if self.compiling { jobs.cancel_slot(JOB, 0); }
            *self = Default::default();
            return;
        }
        if fish.is_none() && corals.is_none() { return; }
        if self.gpu.as_ref().is_none_or(|gpu| gpu.key != key) {
            if self.failed == Some(key) { return; }
            let job = PipelineJobKey::new(JOB, 0, hash_config(&key));
            let built = jobs.take_ready::<Result<Gpu, String>>(job);
            self.compiling = built.is_none();
            match built {
                Some(Ok(gpu)) => self.gpu = Some(gpu),
                Some(Err(error)) => {
                    eprintln!("Fish and coral shadows unavailable: {error}");
                    self.failed = Some(key);
                    return;
                }
                None if jobs.is_failed(job) => { self.failed = Some(key); return; }
                None => {
                    if !jobs.is_compiling(job) {
                        let device = device.clone();
                        jobs.request(job, "fish and coral shadows", move || Gpu::new(&device, key));
                    }
                    return;
                }
            }
        }
        (self.fish, self.corals) = (fish, corals);
    }

    /// Whether `draw` has something to draw this frame.
    pub(in crate::renderer) fn ready(&self) -> bool { self.fish.is_some() || self.corals.is_some() }

    /// Draws the maps, then darkens `color` with them. In passes of its own: the scene depth is sampled here.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, depth: &wgpu::TextureView, size: [u32; 2], view_projection: Mat4,
        life: &mut MarineFish, reef: Option<&ReefMap>, rocks: Option<&SeabedRocks>) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let placed = |mut window: FishShadowWindow, plane: f32| { window.slope[2] = plane; window };
        let (mut fish, mut corals): (FishShadowWindow, FishShadowWindow) = bytemuck::Zeroable::zeroed();
        if let Some((window, plane)) = self.fish {
            life.prepare_shadows(device, queue, &window, plane, DECAL_FORMAT);
            gpu.maps.encode_fish(device, encoder, |pass| life.draw_shadows(pass));
            fish = placed(window, plane);
        }
        if let Some((window, plane, id)) = self.corals {
            gpu.maps.encode_corals(device, encoder, id, |pass| {
                if let Some(reef) = reef { reef.draw_shadow(pass); }
                if let Some(rocks) = rocks { rocks.draw_shadow(pass); }
            });
            corals = placed(window, plane);
        }
        let Some([fish_map, coral_map]) = gpu.maps.sampled() else { return };
        // Targets holding display values take the factor in display space.
        let linear = gpu.key.0.is_srgb() || gpu.key.0 == wgpu::TextureFormat::Rgba16Float || gpu.key.0 == wgpu::TextureFormat::Rg11b10Ufloat;
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&Params {
            inverse_view_projection: view_projection.inverse().to_cols_array_2d(), fish, corals,
            target: [2.0 / size[0].max(1) as f32, 2.0 / size[1].max(1) as f32, 0.0, if linear { 1.0 } else { 1.0 / 2.2 }],
        }));
        let views = [depth, fish_map, coral_map];
        if gpu.group.as_ref().is_none_or(|(bound, _)| bound.iter().ne(views)) {
            let texture = wgpu::BindingResource::TextureView;
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Life shadow decal"), layout: &gpu.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gpu.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: texture(depth) },
                wgpu::BindGroupEntry { binding: 2, resource: texture(fish_map) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: texture(coral_map) },
            ] });
            gpu.group = Some((views.map(Clone::clone), group));
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Life shadow decal"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.group.as_ref().expect("bound above").1, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Renderer {
    /// The shadows of the corals and the seabed rocks (those that are drawn) for `LifeShadowDecal`, along `to_sun`
    /// as the nearest water bends it.
    pub(in crate::renderer) fn coral_decal_picture(&mut self, eye: Vec3, to_sun: Vec3, corals: bool, rocks: bool) -> Option<CoralPicture> {
        let slope = crate::ocean::sun_slope(to_sun.to_array())?;
        let world = self.world.as_mut()?;
        let plane = world.ocean_surfaces.iter().zip(&world.ocean_bottoms).map(|(surface, &bottom)| {
            let low = Vec3::new(surface.minimum[0], bottom.min(surface.plane_height), surface.minimum[1]);
            let high = Vec3::new(surface.maximum[0], surface.plane_height, surface.maximum[1]);
            (surface.plane_height, eye.distance_squared(eye.max(low).min(high)))
        }).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
        // Out of the world while the light there is read.
        let (mut reef, mut stones) = (world.reef.take(), world.seabed_rocks.take());
        let sun_share = |at: Vec3| self.life_shadow_strength(at);
        let mut picture = reef.as_mut().filter(|_| corals).and_then(|reef| {
            let picture = reef.prepare_shadow(&self.device, &self.queue, self.ocean_settings.reef, eye, slope, plane,
                self.ocean_settings.blue_water_waves.height, Some(&sun_share));
            picture.filter(|_| reef.casts_shadows())
        });
        if let Some(stones) = stones.as_mut().filter(|_| rocks) {
            picture = stones.prepare_shadow(&self.device, &self.queue, picture, eye, slope, plane, Some(&sun_share));
        }
        if let Some(world) = self.world.as_mut() { (world.reef, world.seabed_rocks) = (reef, stones); }
        picture
    }
}

impl Gpu {
    fn new(device: &wgpu::Device, key: Key) -> Result<Self, String> {
        let (format, samples) = key;
        let source = format!("// DJK_ROW_MAJOR\n{}{}\n{}", if samples > 1 { "#define DJK_MSAA_DEPTH\n" } else { "" },
            include_str!("../shader_modules/slang/tidewater/djk_shared/tw_fish_shadow.slang"), include_str!("life_shadows.slang"));
        let vertex = crate::renderer::compile_host_slang(device, &source, "vs_main", Stage::Vertex)?;
        let fragment = crate::renderer::compile_host_slang(device, &source, "fs_main", Stage::Fragment)?;
        let maps = DecalMaps::new(device)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture { sample_type, multisampled, view_dimension: wgpu::TextureViewDimension::D2 };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Life shadow decal"), entries: &[
            entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, texture(wgpu::TextureSampleType::Depth, samples > 1)),
            entry(2, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
            entry(3, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(4, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
        ] });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Life shadow decal"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let blend = |src_factor, dst_factor| wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Life shadow decal"), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vertex, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fragment, entry_point: Some("fs_main"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, write_mask: wgpu::ColorWrites::COLOR,
                    // scene * (1 - alpha)
                    blend: Some(wgpu::BlendState { color: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::OneMinusSrcAlpha),
                        alpha: blend(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One) }) })] }),
            primitive: Default::default(), depth_stencil: None,
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None, cache: crate::pipeline_cache::get().as_ref(),
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Life shadow decal"), size: size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Life shadow decal"), mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(Self { key, maps, layout, pipeline, params, sampler, group: None }),
            Some(error) => Err(error.to_string()),
        }
    }
}
