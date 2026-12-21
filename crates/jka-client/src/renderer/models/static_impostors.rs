//! Instanced misc_model_static billboards: the impostor pass for the props cgame/static_impostor.rs turns into
//! billboards past their last MD3 LOD. One instance per placement, every model's bake a layer of two shared
//! atlas arrays, so all billboards on screen are one draw (plus one in the depth prepass). The shader
//! (models/djk_shared/model_impostor.slang) blends three views per pixel like boimp and shades through the masked
//! MD3 surface path, with the classic light grid sampled here per placement exactly as the meshes' CPU fold
//! does (EntityLightMemo, dynamic lights folded in).
//!
//! Native Slang only. Until the pass is ready (its PSOs compiled) the presenter keeps drawing CPU quads
//! (`static_impostors_ready`), and a WGSL fallback is never marked ready, so those backends keep the quads.
//! Not drawn: planar reflections, camera portals, authored glow and shadow maps (the props' LOD0 casters stay
//! with the meshes).
use crate::renderer::{
    camera_depth_compare, depth_format, pipeline_hash, scene, DynamicModelAlphaMode, DynamicModelRenderer,
    EntityAmbientLightingMode, EntityLightMemo, PipelineJobManager, StaticImpostorAtlas,
};
use crate::pipeline_jobs::PipelineJobKey;
use super::native::{self, Recipe};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::util::DeviceExt;

const SLANG: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/md3_impostor.slang"));
/// Required by the descriptor; used only if the Slang compile falls back, and then never marked ready.
const FALLBACK_WGSL: &str = "
@vertex fn vs_impostor() -> @builtin(position) vec4f { return vec4f(0.0, 0.0, 2.0, 1.0); }
@fragment fn fs_impostor() -> @location(0) vec4f { discard; return vec4f(0.0); }
struct P { @location(0) d: f32, @location(1) m: vec2f, @location(2) r: vec4f };
@fragment fn fs_impostor_prepass() -> P { discard; var p: P; return p; }
@fragment fn fs_wireframe() -> @location(0) vec4f { discard; return vec4f(0.0); }
";
const CAMERA: &[u32] = &[0, 1, 2, 3, 4];
/// Group 1: the material slots of model_camera.slang / model_lighting_interface.slang plus the two atlases and
/// the fitted-card data.
const MATERIAL: &[u32] = &[0, 1, 2, 5, 6, 7];
/// The card's triangles: a fan over the eight corners vs_impostor fits per placement.
/// float4s of fitted-card data per layer: cgame/static_impostor.rs PARAMS (16 x 16 views, 4 mips) at
/// `impostor::outline_stride` (9) each; model_impostor.slang IMP_STRIDE.
const OUTLINE_LEN: usize = 16 * 16 * 9;
const CARD_INDICES: [u16; 18] = [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6, 0, 6, 7];
const NONE: &[u32] = &[];
const LIGHTING: &[u32] = &[4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30];
/// Atlas layers kept at most (about 2.8 MB each at 512x512 with mips, albedo + normal). The presenter sends at most
/// this many models per frame (the rest keep CPU quads), so a frame's atlases always fit and never force a rebuild
/// every frame.
pub(crate) const MAX_LAYERS: usize = 64;
/// A layer unused for this many prepared frames is dropped at the next rebuild.
const LAYER_IDLE_FRAMES: u64 = 600;

static READY: AtomicBool = AtomicBool::new(false);

/// The impostor pass can draw (its PSOs are native Slang and built). Read by the presenter each frame.
pub fn static_impostors_ready() -> bool { READY.load(Ordering::Relaxed) }

/// model_impostor.slang ImpostorIn.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuInstance {
    centre_radius: [f32; 4],
    axis0: [f32; 4],
    axis1: [f32; 4],
    axis2: [f32; 4],
    ambient: [f32; 4],
    directed: [f32; 4],
    sun_directed: [f32; 4],
    sun_direction: [f32; 4],
}
const ATTRIBUTES: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
];

struct Layer { atlas: Arc<StaticImpostorAtlas>, seen: u64 }

struct Arrays {
    layers: Vec<Layer>,
    index: HashMap<u64, u32>,
    size: u32,
    mips: u32,
    gamma: Option<f32>,
    bind_group: wgpu::BindGroup,
    _albedo: wgpu::Texture,
    _normal: wgpu::Texture,
    _outline: wgpu::Buffer,
}

pub(in crate::renderer) struct StaticImpostorPass {
    material_layout: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    fallback: wgpu::ShaderModule,
    color: Option<(u64, wgpu::RenderPipeline, bool)>,
    prepass: Option<(u64, wgpu::RenderPipeline, bool)>,
    /// r_showtris entities: the billboard quads as lines (requested only while the wireframe is on).
    wire: Option<(u64, wgpu::RenderPipeline, bool)>,
    arrays: Option<Arrays>,
    instances: Option<wgpu::Buffer>,
    count: u32,
    draw: bool,
    frame: u64,
    scratch: Vec<GpuInstance>,
    dummy: wgpu::TextureView,
    card_indices: wgpu::Buffer,
}

impl StaticImpostorPass {
    fn new(device: &wgpu::Device, camera: &wgpu::BindGroupLayout, lighting: &wgpu::BindGroupLayout) -> Self {
        let tex = |binding, dimension| wgpu::BindGroupLayoutEntry {
            binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dimension, multisampled: false,
            },
        };
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA static impostor material layout"),
            entries: &[
                tex(0, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering) },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
                tex(5, wgpu::TextureViewDimension::D2Array),
                tex(6, wgpu::TextureViewDimension::D2Array),
                wgpu::BindGroupLayoutEntry { binding: 7, visibility: wgpu::ShaderStages::VERTEX, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None } },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA static impostor pipeline layout"),
            bind_group_layouts: &[Some(camera), Some(&material_layout), None, None, Some(lighting)],
            immediate_size: 0,
        });
        let fallback = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("JKA static impostor fallback"), source: wgpu::ShaderSource::Wgsl(FALLBACK_WGSL.into()),
        });
        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("JKA static impostor unused base texture"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        let card_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA static impostor card indices"), contents: bytemuck::cast_slice(&CARD_INDICES), usage: wgpu::BufferUsages::INDEX,
        });
        Self { material_layout, layout, fallback, color: None, prepass: None, wire: None, arrays: None, instances: None,
            count: 0, draw: false, frame: 0, scratch: Vec::new(), dummy, card_indices }
    }
}

fn color_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, fallback: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, legacy_fog: bool, wet: bool, tidewater: bool) -> native::TrackedPipeline {
    let constants = [
        ("ENABLE_LEGACY_FOG", f64::from(u8::from(legacy_fog))),
        ("FORCE_FOG_BLACK", 0.0),
        ("ENABLE_MODEL_WET", f64::from(u8::from(wet))),
    ];
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuInstance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRIBUTES,
    })];
    let cache = crate::pipeline_cache::get();
    native::render_tracked(device, Recipe { tidewater, vertex: SLANG, fragment: SLANG, groups: &[CAMERA, MATERIAL, NONE, NONE, LIGHTING] },
        &wgpu::RenderPipelineDescriptor {
            label: Some("JKA static impostor pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState { module: fallback, entry_point: Some("vs_impostor"), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format(), depth_write_enabled: Some(true), depth_compare: Some(camera_depth_compare()),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: fallback, entry_point: Some("fs_impostor"),
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: cache.as_ref(),
        })
}

/// r_showtris: the billboard quads as lines, the model wireframe's state (models/pipelines.rs
/// create_wireframe_pipeline: depth tested, no depth write, fs_wireframe green).
fn wire_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, fallback: &wgpu::ShaderModule,
    format: wgpu::TextureFormat, samples: u32, tidewater: bool) -> native::TrackedPipeline {
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuInstance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRIBUTES,
    })];
    let cache = crate::pipeline_cache::get();
    native::render_tracked(device, Recipe { tidewater, vertex: SLANG, fragment: SLANG, groups: &[CAMERA, MATERIAL, NONE, NONE, LIGHTING] },
        &wgpu::RenderPipelineDescriptor {
            label: Some("JKA static impostor wireframe pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState { module: fallback, entry_point: Some("vs_impostor"), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Line, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format(), depth_write_enabled: Some(false), depth_compare: Some(camera_depth_compare()),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: fallback, entry_point: Some("fs_wireframe"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: cache.as_ref(),
        })
}

/// The entity depth prepass targets (world/pipelines.rs create_entity_prepass_pipeline without object motion).
fn prepass_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, fallback: &wgpu::ShaderModule, tidewater: bool) -> native::TrackedPipeline {
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GpuInstance>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRIBUTES,
    })];
    let cache = crate::pipeline_cache::get();
    native::render_tracked(device, Recipe { tidewater, vertex: SLANG, fragment: SLANG, groups: &[CAMERA, MATERIAL, NONE, NONE, LIGHTING] },
        &wgpu::RenderPipelineDescriptor {
            label: Some("JKA static impostor depth prepass pipeline"),
            layout: Some(layout),
            vertex: wgpu::VertexState { module: fallback, entry_point: Some("vs_impostor"), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format(), depth_write_enabled: Some(true), depth_compare: Some(camera_depth_compare()),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: fallback, entry_point: Some("fs_impostor_prepass"), compilation_options: Default::default(),
                targets: &[
                    Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R32Float, blend: None, write_mask: wgpu::ColorWrites::ALL }),
                    Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rg16Float, blend: None, write_mask: wgpu::ColorWrites::empty() }),
                    Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL }),
                ],
            }),
            multiview_mask: None,
            cache: cache.as_ref(),
        })
}

fn gamma_bake(pixels: &[u8], gamma: Option<f32>) -> std::borrow::Cow<'_, [u8]> {
    let Some(gamma) = gamma else { return pixels.into() };
    let table = crate::renderer::brightness::gamma_table(gamma);
    let mut out = pixels.to_vec();
    for px in out.chunks_exact_mut(4) {
        for c in &mut px[..3] { *c = table[*c as usize]; }
    }
    out.into()
}

impl DynamicModelRenderer {
    /// Ready this frame's billboards (`static_impostor_frame`): PSOs (lazy jobs), atlas layers, instances with
    /// their classic lighting. Runs whether or not the frame draws them, so the pass is ready when the presenter
    /// switches from quads.
    pub(in crate::renderer) fn prepare_static_impostors(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        queue: &wgpu::Queue, gamma: Option<f32>, classic_grid: Option<&scene::ClassicEntityLightGrid>, render_height: u32) {
        let Some(frame) = self.static_impostor_frame.clone().filter(|f| !f.instances.is_empty()) else {
            if let Some(pass) = self.static_impostors.as_mut() { pass.count = 0; }
            return;
        };
        if self.static_impostors.is_none() {
            self.static_impostors = Some(StaticImpostorPass::new(device, &self.camera_layout, &self.lighting_layout));
        }
        let tidewater = self.tidewater_receiver.generation().is_some();
        let (format, samples, fog, wet) = (self.fx_sprite_surface_format, self.fx_sprite_samples, self.legacy_fog_compiled, self.model_wet_compiled);
        let pass = self.static_impostors.as_mut().expect("created above");
        pass.frame += 1;
        pass.count = 0;

        // PSOs: rebuilt when the model pipelines' configuration changes.
        let color_config = pipeline_hash(&(format, samples, fog, wet, tidewater));
        if pass.color.as_ref().is_some_and(|(config, ..)| *config != color_config) { pass.color = None; }
        if pass.color.is_none() {
            let key = PipelineJobKey::new("static-impostor", 0, color_config);
            if let Some(ready) = jobs.take_ready::<native::TrackedPipeline>(key) {
                if !ready.vertex.slang { eprintln!("[IMPOSTOR] static impostor pass unavailable (no native Slang); props keep CPU billboards"); }
                pass.color = Some((color_config, ready.pipeline, ready.vertex.slang));
            } else {
                let (device, layout, fallback) = (device.clone(), pass.layout.clone(), pass.fallback.clone());
                jobs.request(key, "static impostor", move || color_pipeline(&device, &layout, &fallback, format, samples, fog, wet, tidewater));
            }
        }
        let prepass_config = pipeline_hash(&tidewater);
        if pass.prepass.as_ref().is_some_and(|(config, ..)| *config != prepass_config) { pass.prepass = None; }
        if pass.prepass.is_none() {
            let key = PipelineJobKey::new("static-impostor", 1, prepass_config);
            if let Some(ready) = jobs.take_ready::<native::TrackedPipeline>(key) {
                pass.prepass = Some((prepass_config, ready.pipeline, ready.vertex.slang));
            } else {
                let (device, layout, fallback) = (device.clone(), pass.layout.clone(), pass.fallback.clone());
                jobs.request(key, "static impostor prepass", move || prepass_pipeline(&device, &layout, &fallback, tidewater));
            }
        }
        let ready = pass.color.as_ref().is_some_and(|c| c.2) && pass.prepass.as_ref().is_some_and(|p| p.2);
        READY.store(ready, Ordering::Relaxed);

        // Atlas layers: every atlas of this frame must have one.
        let Some(first) = frame.atlases.first() else { return };
        let (size, mips) = (first.albedo.width, first.albedo.mip_level_count.max(1));
        let usable = |a: &StaticImpostorAtlas| a.albedo.width == size && a.albedo.height == size && a.albedo.mip_level_count.max(1) == mips;
        let stale = pass.arrays.as_ref().is_none_or(|arrays| arrays.size != size || arrays.mips != mips || arrays.gamma != gamma
            || frame.atlases.iter().any(|a| usable(a) && !arrays.index.contains_key(&a.key)));
        if stale {
            let now = pass.frame;
            let mut layers: Vec<Layer> = Vec::new();
            for atlas in frame.atlases.iter().filter(|a| usable(a)) {
                if !layers.iter().any(|l| l.atlas.key == atlas.key) { layers.push(Layer { atlas: Arc::clone(atlas), seen: now }); }
            }
            // Keep recently used layers of the same size so models coming back into view need no rebuild.
            if let Some(old) = pass.arrays.take().filter(|old| old.size == size && old.mips == mips) {
                for layer in old.layers {
                    if layers.len() >= MAX_LAYERS { break; }
                    if now.saturating_sub(layer.seen) < LAYER_IDLE_FRAMES && !layers.iter().any(|l| l.atlas.key == layer.atlas.key) {
                        layers.push(layer);
                    }
                }
            }
            layers.truncate(MAX_LAYERS);
            let count = layers.len() as u32;
            let level_bytes: usize = (0..mips).map(|m| ((size >> m).max(1) as usize).pow(2) * 4).sum();
            let mut albedo = Vec::with_capacity(level_bytes * layers.len());
            let mut normal = Vec::with_capacity(level_bytes * layers.len());
            for layer in &layers {
                let a = layer.atlas.albedo.rgba.as_slice();
                let n = &layer.atlas.normal[..];
                if a.len() < level_bytes || n.len() < level_bytes { albedo.resize(albedo.len() + level_bytes, 0); normal.resize(normal.len() + level_bytes, 0); continue; }
                albedo.extend_from_slice(&gamma_bake(&a[..level_bytes], gamma));
                normal.extend_from_slice(&n[..level_bytes]);
            }
            let make = |label, format, data: &[u8]| device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
                label: Some(label), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: count.max(1) },
                mip_level_count: mips, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
            }, wgpu::util::TextureDataOrder::LayerMajor, data);
            if count == 0 { return; }
            let albedo_tex = make("JKA static impostor albedo", wgpu::TextureFormat::Rgba8UnormSrgb, &albedo);
            let normal_tex = make("JKA static impostor normal", wgpu::TextureFormat::Rgba8Unorm, &normal);
            let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
            let (albedo_view, normal_view) = (view(&albedo_tex), view(&normal_tex));
            // Fitted-card data per layer in layer order; a layer without it gets the full square (supports at the
            // tile border, the whole depth range).
            let stride = OUTLINE_LEN;
            let mut outline: Vec<[f32; 4]> = Vec::with_capacity(stride * layers.len());
            for layer in &layers {
                if layer.atlas.outline.len() == stride { outline.extend_from_slice(&layer.atlas.outline); continue; }
                let (a, d) = (1.0f32, std::f32::consts::SQRT_2);
                for k in 0..stride {
                    outline.push(if k % 9 == 8 { [-1.0, 1.0, 0.0, 0.0] } else { [a, d, a, d] });
                }
            }
            let outline_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA static impostor outlines"), contents: bytemuck::cast_slice(&outline), usage: wgpu::BufferUsages::STORAGE,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("JKA static impostor material"),
                layout: &pass.material_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&pass.dummy) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.clamp_sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: self.entity_lighting_buffer.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&albedo_view) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&normal_view) },
                    wgpu::BindGroupEntry { binding: 7, resource: outline_buffer.as_entire_binding() },
                ],
            });
            let index = layers.iter().enumerate().map(|(i, l)| (l.atlas.key, i as u32)).collect();
            pass.arrays = Some(Arrays { layers, index, size, mips, gamma, bind_group, _albedo: albedo_tex, _normal: normal_tex, _outline: outline_buffer });
        }
        let Some(arrays) = pass.arrays.as_mut() else { return };
        let now = pass.frame;
        let layer_of: Vec<Option<u32>> = frame.atlases.iter().map(|a| arrays.index.get(&a.key).copied()).collect();
        for layer in arrays.layers.iter_mut() {
            if frame.atlases.iter().any(|a| a.key == layer.atlas.key) { layer.seen = now; }
        }

        // Instances: the classic light as models/draw.rs folds it into an MD3 surface's vertices (same condition,
        // memo, sun relight and dynamic lights).
        let encoded = super::types::jk2_encoded_entity_light();
        let classic_mode = self.entity_ambient_lighting;
        let dlights = &self.entity_dlights[self.entity_dlights_fold_start.min(self.entity_dlights.len())..];
        let mut memo = EntityLightMemo::with_overcast(self.entity_snow_overcast);
        pass.scratch.clear();
        for instance in &frame.instances {
            let Some(Some(layer)) = layer_of.get(instance.atlas as usize) else { continue };
            let classic = (classic_mode == EntityAmbientLightingMode::BspLightgridClassic
                || (instance.authored_lighting && classic_mode == EntityAmbientLightingMode::Off))
                && super::prepare::classic_light_alpha_allowed(DynamicModelAlphaMode::Mask);
            let light = classic.then(|| classic_grid.and_then(|grid| memo.light(grid, instance.lighting_origin, self.entity_sun_relight, dlights))).flatten();
            let (ambient, directed, direction, sun_directed, sun_direction) = match light {
                Some(l) => (l.ambient, l.directed, l.direction, l.sun_directed, l.sun_direction),
                // No classic light: the meshes keep their vertex colour (white) for the shader's own lighting.
                None => ([255.0; 3], [0.0; 3], [0.0, 1.0, 0.0], [0.0; 3], [0.0, 1.0, 0.0]),
            };
            let [a0, a1, a2] = instance.axes;
            pass.scratch.push(GpuInstance {
                centre_radius: [instance.centre[0], instance.centre[1], instance.centre[2], instance.radius],
                axis0: [a0[0], a0[1], a0[2], *layer as f32],
                axis1: [a1[0], a1[1], a1[2], if encoded { 1.0 } else { 0.0 }],
                // axis2.w: the render height in pixels (vs_impostor's mip estimate for the fitted card).
                axis2: [a2[0], a2[1], a2[2], render_height as f32],
                ambient: [ambient[0], ambient[1], ambient[2], direction[0]],
                directed: [directed[0], directed[1], directed[2], direction[1]],
                sun_directed: [sun_directed[0], sun_directed[1], sun_directed[2], direction[2]],
                sun_direction: [sun_direction[0], sun_direction[1], sun_direction[2], 0.0],
            });
        }
        if pass.scratch.is_empty() { return; }
        let bytes: &[u8] = bytemuck::cast_slice(&pass.scratch);
        if pass.instances.as_ref().is_none_or(|b| b.size() < bytes.len() as u64) {
            pass.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("JKA static impostor instances"), size: (bytes.len() as u64).next_power_of_two().max(4096),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = pass.instances.as_ref() { queue.write_buffer(buffer, 0, bytes); }
        pass.count = pass.scratch.len() as u32;
        pass.draw = frame.draw;
    }

    /// The billboards in the scene colour pass (the opaque/alpha-tested model phase).
    pub(in crate::renderer) fn draw_static_impostors<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup) {
        let Some(p) = self.static_impostors.as_ref().filter(|p| p.draw && p.count > 0) else { return };
        let (Some((_, pipeline, true)), Some(arrays), Some(instances)) = (p.color.as_ref(), p.arrays.as_ref(), p.instances.as_ref()) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &arrays.bind_group, &[]);
        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.set_index_buffer(p.card_indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..CARD_INDICES.len() as u32, 0, 0..p.count);
    }

    /// Called by `ensure_wireframe_pipelines` (wireframe on): readies the billboard line pipeline for its target.
    pub(in crate::renderer) fn ensure_static_impostor_wire(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device,
        format: wgpu::TextureFormat, samples: u32) {
        let tidewater = self.tidewater_receiver.generation().is_some();
        let Some(pass) = self.static_impostors.as_mut().filter(|p| p.draw && p.count > 0) else { return };
        let config = pipeline_hash(&(format, samples, tidewater));
        if pass.wire.as_ref().is_some_and(|(c, ..)| *c != config) { pass.wire = None; }
        if pass.wire.is_some() { return; }
        let key = PipelineJobKey::new("static-impostor", 2, config);
        if let Some(ready) = jobs.take_ready::<native::TrackedPipeline>(key) {
            pass.wire = Some((config, ready.pipeline, ready.vertex.slang));
        } else {
            let (device, layout, fallback) = (device.clone(), pass.layout.clone(), pass.fallback.clone());
            jobs.request(key, "static impostor wireframe", move || wire_pipeline(&device, &layout, &fallback, format, samples, tidewater));
        }
    }

    /// r_showtris entities: each billboard as its fitted card's triangles.
    pub(in crate::renderer) fn draw_static_impostors_wire<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup) {
        let Some(p) = self.static_impostors.as_ref().filter(|p| p.draw && p.count > 0) else { return };
        let (Some((_, pipeline, true)), Some(arrays), Some(instances)) = (p.wire.as_ref(), p.arrays.as_ref(), p.instances.as_ref()) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &arrays.bind_group, &[]);
        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.set_index_buffer(p.card_indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..CARD_INDICES.len() as u32, 0, 0..p.count);
    }

    /// The billboards in the entity depth prepass.
    pub(in crate::renderer) fn draw_static_impostors_prepass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, camera: &'a wgpu::BindGroup) {
        let Some(p) = self.static_impostors.as_ref().filter(|p| p.draw && p.count > 0) else { return };
        let (Some((_, pipeline, true)), Some(arrays), Some(instances)) = (p.prepass.as_ref(), p.arrays.as_ref(), p.instances.as_ref()) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &arrays.bind_group, &[]);
        pass.set_bind_group(4, &self.lighting_bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.set_index_buffer(p.card_indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..CARD_INDICES.len() as u32, 0, 0..p.count);
    }
}
