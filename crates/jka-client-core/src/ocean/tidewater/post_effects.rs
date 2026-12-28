//! WP13: optional Tidewater participating medium, shafts and marine snow.
//! No receiver bindings: shafts read the existing producer resources directly.
use super::*;
use crate::slang_runtime::Stage;

pub(super) const SHAFTS_OFF: u16 = 32;
pub(super) const SNOW_OFF: u16 = AB_NO_SNOW;
/// Scene pixels per shaft texel. The march only gives soft contrast that crosses depth edges smoothly and is averaged
/// over time, so 1/4 looks as 1/2 did (compared 2026-12-27).
const SHAFT_SCALE: u32 = 4;
const SHAFT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Seconds the shaft march is averaged over, and the longest gap its history survives.
const HISTORY_SECONDS: f32 = 0.12;
const HISTORY_GAP_SECONDS: f32 = 0.1;
/// UW_STRADDLE: closer to the surface than this the waterline can cross the lens.
const LENS_STRADDLE_M: f32 = 0.35;
const SNOW_BASE_INSTANCES: u32 = 6_000;

fn snow_instance_count(density: f32) -> u32 {
    (SNOW_BASE_INSTANCES as f32 * density.clamp(0.0, 4.0)).round() as u32
}

struct Fullscreen {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

fn optional<T>(device: &wgpu::Device, label: &str, build: impl FnOnce() -> Result<T, String>) -> Option<T> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = build();
    let error = futures_lite::future::block_on(scope.pop());
    match (result, error) {
        (Ok(value), None) => Some(value),
        (Err(e), _) => { eprintln!("[TIDEWATER] {label} unavailable: {e}"); None }
        (_, Some(e)) => { eprintln!("[TIDEWATER] {label} unavailable: {e}"); None }
    }
}

// Underwater__medium WP7 slots 0-13. The original 5-10 guard is retained.
#[derive(Clone, Copy, PartialEq)]
enum Pass { Medium, Shafts, Resolve, Composite, Shimmer }
impl Pass {
    /// Reads the caustics and sea detail (slots 5-10).
    fn deferred(self) -> bool { matches!(self, Self::Medium | Self::Shafts) }
}
fn post_table(samples: u32, pass: Pass) -> Vec<(u32, Kind)> {
    let mut t = vec![(0, ReadStorage), (1, TextureArray), (2, TextureArray), (3, Uniform), (4, Uniform)];
    if pass.deferred() {
        t.extend([(5, Texture), (6, Uniform), (7, Texture), (8, Texture), (9, Uniform), (10, Uniform)]);
    }
    t.extend([(11, if samples > 1 { DepthMs } else { Unfilterable }), (12, Texture), (13, Uniform)]);
    match pass {
        Pass::Medium => {}
        Pass::Shafts => t.extend([(19, Texture), (21, Texture)]),
        Pass::Resolve => t.extend([(14, Texture), (15, Texture)]),
        Pass::Composite => t.extend([(14, Texture), (15, Texture), (16, Texture), (17, Texture), (18, Uniform)]),
        Pass::Shimmer => t.extend([(14, Texture), (16, Texture), (20, TextureArray)]),
    }
    t
}

fn fullscreen(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, label: &'static str,
    source: &str, entry: &'static str, format: wgpu::TextureFormat, samples: u32,
    pass: Pass) -> Result<Fullscreen, String> {
    let table = post_table(samples, pass);
    let ids: Vec<u32> = table.iter().map(|e| e.0).collect();
    let groups: &[&[u32]] = &[&GROUP0, &ids];
    let defines = [("TW_DEPTH_SAMPLES".to_owned(), samples.to_string()),
        ("TW_MEDIUM_DEFERRED_DEPS".to_owned(), u8::from(pass.deferred()).to_string()),
        ("TW_POST_SCENE_CALLBACK".to_owned(), "0".to_owned())].into_iter().collect();
    let vs_entry = if pass == Pass::Composite { "vs_sky" } else { "vs" };
    let vs = stage_with(device, source, vs_entry, Stage::Vertex, &defines, groups, (1, 1, 1))?;
    let fs = stage_with(device, source, entry, Stage::Fragment, &defines, groups, (1, 1, 1))?;
    let layout = group1_layout(device, label, &table, wgpu::ShaderStages::VERTEX_FRAGMENT);
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label), bind_group_layouts: &[Some(group0), Some(&layout)], immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label), layout: Some(&pl),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some(vs_entry), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState { module: &fs, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
        primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    });
    Ok(Fullscreen { pipeline, layout })
}

pub(super) struct PostPipelines {
    composite: Option<Fullscreen>,
    medium: Option<Fullscreen>,
    /// The march and its average over time.
    shafts: Option<[Fullscreen; 2]>,
    /// The shimmer: its small blurred copy, then the bent picture.
    shimmer: Option<[Fullscreen; 2]>,
    snow: Option<SnowPipeline>,
}
impl PostPipelines {
    pub(super) fn build(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, format: wgpu::TextureFormat,
        samples: u32, lighting: bool) -> Self {
        let composite = optional(device, "participating medium composite", || fullscreen(device, group0,
            "Tidewater participating medium", source!("Underwater__tidewater_composite"), "fs_tidewater", format, samples, Pass::Composite));
        let medium = if lighting { optional(device, "deferred medium dependencies", || fullscreen(device, group0,
            "Tidewater lens medium (lighting)", source!("Underwater__medium"), "fs", MEDIUM_FORMAT, samples, Pass::Medium)) } else { None };
        let shafts = if lighting && composite.is_some() { optional(device, "light shafts", || Ok([
            fullscreen(device, group0, "Tidewater light shafts", source!("Underwater__shafts"), "fs_shafts", SHAFT_FORMAT, samples, Pass::Shafts)?,
            fullscreen(device, group0, "Tidewater light shafts over time", source!("Underwater__shaftsResolve"), "fs_resolve", SHAFT_FORMAT, samples, Pass::Resolve)?,
        ])) } else { None };
        let shimmer = if composite.is_some() { optional(device, "underwater shimmer", || Ok([
            fullscreen(device, group0, "Tidewater underwater shimmer blur", source!("Underwater__shimmer"), "fs_small", SHAFT_FORMAT, samples, Pass::Shimmer)?,
            fullscreen(device, group0, "Tidewater underwater shimmer", source!("Underwater__shimmer"), "fs_shimmer", format, samples, Pass::Shimmer)?,
        ])) } else { None };
        let snow = optional(device, "marine snow", || SnowPipeline::build(device, group0, format, samples));
        Self { composite, medium, shafts, shimmer, snow }
    }
    pub(super) fn medium_available(&self) -> bool { self.composite.is_some() }
}

/// The quarter-resolution march and its two histories, taking turns.
struct ShaftTargets {
    size: (u32, u32),
    march: wgpu::TextureView,
    history: [wgpu::TextureView; 2],
    /// The history written last, and when (`TidewaterRenderer::time`) and in which pool.
    latest: usize,
    written: Option<(f32, usize)>,
    frame: u32,
}

#[derive(Default)]
pub(super) struct PostResources {
    shafts: Option<ShaftTargets>,
    /// `_rt_PowerOfTwoFB` of the shimmer.
    shimmer: Option<(u32, wgpu::TextureView)>,
    local_lights: Option<wgpu::Buffer>,
    snow: Option<SnowDraw>,
}
impl PostResources {
    pub(super) fn trim(&mut self, ab: u16) {
        if ab & SNOW_OFF != 0 { self.snow = None; }
    }
    pub(super) fn update_snow_sky(&mut self, view: &wgpu::TextureView, uniforms: &wgpu::Buffer) {
        if self.snow.as_ref().is_some_and(|draw| &draw.sky_view != view || &draw.sky_uniforms != uniforms) {
            self.snow = None;
        }
    }
    fn shaft_target(&mut self, device: &wgpu::Device, size: (u32, u32), active: bool) {
        if !active { self.shafts = None; return; }
        let size = (size.0.max(1).div_ceil(SHAFT_SCALE), size.1.max(1).div_ceil(SHAFT_SCALE));
        if self.shafts.as_ref().map(|t| t.size) != Some(size) {
            let view = || device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Tidewater quarter-res light shafts"), size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: SHAFT_FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }).create_view(&Default::default());
            self.shafts = Some(ShaftTargets { size, march: view(), history: [view(), view()], latest: 0, written: None, frame: 0 });
        }
    }
    fn light_params(&mut self, device: &wgpu::Device, active: bool) {
        if !active { self.local_lights = None; return; }
        // WP7 LocalLightParams, 448 bytes. No torch and no local lights; count and flashOn are zero.
        self.local_lights.get_or_insert_with(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Tidewater no flashlight"), contents: &[0u8; 448], usage: wgpu::BufferUsages::UNIFORM,
        }));
    }
}

// A/B and dispatch state computed once before the UnderwaterParams upload.
// CPU height fallback 0 is App.js:637-658; the classification shader still reads same-frame GPU slot 0.
pub(super) fn prepare_post(r: &mut TidewaterRenderer, device: &wgpu::Device, size: (u32, u32), ab: u16, shafts_strength: f32, murk: f32) {
    let p = &r.pipelines.effects;
    let post = r.post.as_mut().expect("prepared post");
    let deps = r.res.lighting.as_ref().and_then(|l| l.post_caustics()).is_some();
    let cam_h = post.cam_h.unwrap_or(post.params.cam_pos[1]);
    let shafts_strength = if ab & SHAFTS_OFF == 0 { shafts_strength } else { 0.0 };
    let shafts = deps && (shafts_strength > 0.0 || murk > 0.0)
        && p.shafts.is_some() && cam_h < 0.35 + 1.0;
    r.effects.light_params(device, deps && (p.medium.is_some() || shafts));
    r.effects.shaft_target(device, size, shafts);
    post.params.shafts = shafts_strength; // 1 = Underwater.js:73
    post.params.torch_beam = 3.0; // Underwater.js:76, flashOn=0
    post.params.has_shafts = if shafts { 1.0 } else { 0.0 };
    post.params.murk = murk;
    post.params.dither = f32::from(r.pipelines.format != wgpu::TextureFormat::Rgba16Float);
    if let Some(t) = r.effects.shafts.as_mut() {
        t.frame = (t.frame + 1) % 64;
        post.params.noise_frame = t.frame as f32;
        post.params.history = t.written.filter(|&(_, slot)| slot == post.slot).map(|(at, _)| r.time - at)
            .filter(|gap| (0.0..HISTORY_GAP_SECONDS).contains(gap))
            .map_or(1.0, |gap| (1.0 - (-gap / HISTORY_SECONDS).exp()).max(0.03));
        t.latest ^= 1;
        t.written = Some((r.time, post.slot));
    }
}

/// `UnderwaterParams::shimmer` for this frame, all zero when it does not run.
pub(super) fn prepare_shimmer(r: &mut TidewaterRenderer, device: &wgpu::Device, size: (u32, u32), settings: &TidewaterSettings, normals: bool) -> [f32; 4] {
    // Tidewater's lens can straddle the surface: nothing bends until the waterline has left the view.
    let deep = r.post.as_ref().map_or(0.0, |post| -post.cam_h.unwrap_or(post.params.cam_pos[1]));
    let fade = ((deep - LENS_STRADDLE_M) / 0.4).clamp(0.0, 1.0);
    let strength = settings.shimmer * crate::ocean::water_medium::SHIMMER_UNIT * fade;
    if !normals || strength <= 0.0 || r.pipelines.effects.shimmer.is_none() {
        r.effects.shimmer = None;
        return [0.0; 4];
    }
    let small = crate::ocean::water_medium::power_of_two_size(size.0.max(1), size.1.max(1));
    if r.effects.shimmer.as_ref().is_none_or(|(size, _)| *size != small) {
        let view = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tidewater underwater shimmer blur"), size: wgpu::Extent3d { width: small, height: small, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: SHAFT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
        }).create_view(&Default::default());
        r.effects.shimmer = Some((small, view));
    }
    [strength, settings.shimmer_distance * 0.3048, 0.0, 0.0]
}
pub(super) fn shimmer_active(r: &TidewaterRenderer) -> bool {
    r.effects.shimmer.is_some() && r.pipelines.effects.shimmer.is_some()
}

fn post_group(device: &wgpu::Device, pipeline: &Fullscreen, r: &TidewaterRenderer,
    depth: &wgpu::TextureView, targets: &UnderwaterTargets, pass: Pass) -> wgpu::BindGroup {
    use wgpu::BindingResource::TextureView as V;
    let res = &r.res;
    let mut entries = vec![res.query_results.as_entire_binding(), V(&res.displacement.sampled), V(&res.derivatives.sampled),
        res.ocean.as_entire_binding(), res.surface.as_entire_binding()];
    if pass.deferred() {
        let (fine, broad, params) = res.lighting.as_ref().and_then(|l| l.post_caustics()).expect("checked producer readiness");
        entries.extend([V(&res.sea_noise), res.sea_detail.as_entire_binding(), V(fine), V(broad),
            params.as_entire_binding(), r.effects.local_lights.as_ref().unwrap().as_entire_binding()]);
    }
    entries.extend([V(depth), V(&targets.mask), r.underwater_params.as_entire_binding()]);
    if pass == Pass::Shafts {
        let lighting = res.lighting.as_ref().expect("checked producer readiness");
        entries.extend([V(&lighting.fish_shadow().sampled), V(lighting.coral_shadow())]);
    }
    if let (Pass::Resolve, Some(t)) = (pass, r.effects.shafts.as_ref()) {
        entries.extend([V(&t.march), V(&t.history[t.latest ^ 1])]);
    }
    if pass == Pass::Composite {
        // No allocation for disabled shafts: valid filterable dummy (the already allocated medium).
        // hasShafts=0 guarantees this view is never read by the shader's shaft branch.
        let shafts = r.effects.shafts.as_ref().map_or(&targets.medium, |t| &t.history[t.latest]);
        entries.extend([V(&targets.medium), V(shafts), V(&targets.copy),
            V(r.environment_view.as_ref().expect("prepared Tidewater sky")),
            r.environment_uniforms.as_ref().expect("prepared Tidewater sky uniforms").as_entire_binding()]);
    }
    group(device, "Tidewater post effect", &pipeline.layout, &entries)
}

// Called after the existing mask, uses the same fullscreen encoder as M2.
pub(super) fn encode_medium(device: &wgpu::Device, r: &TidewaterRenderer, depth: &wgpu::TextureView,
    targets: &UnderwaterTargets, draw: &mut impl FnMut(&'static str, &wgpu::TextureView, wgpu::LoadOp<wgpu::Color>, &wgpu::RenderPipeline, &wgpu::BindGroup)) -> bool {
    let Some(p) = r.pipelines.effects.medium.as_ref() else { return false };
    if r.effects.local_lights.is_none() { return false; }
    let bind = post_group(device, p, r, depth, targets, Pass::Medium);
    draw("Tidewater lens medium (lighting)", &targets.medium, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), &p.pipeline, &bind);
    true
}
pub(super) fn encode_shafts(device: &wgpu::Device, r: &TidewaterRenderer, depth: &wgpu::TextureView,
    targets: &UnderwaterTargets, draw: &mut impl FnMut(&'static str, &wgpu::TextureView, wgpu::LoadOp<wgpu::Color>, &wgpu::RenderPipeline, &wgpu::BindGroup)) {
    let (Some([march, resolve]), Some(t)) = (r.pipelines.effects.shafts.as_ref(), r.effects.shafts.as_ref()) else { return };
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    let bind = post_group(device, march, r, depth, targets, Pass::Shafts);
    draw("Tidewater light shafts", &t.march, clear, &march.pipeline, &bind);
    let bind = post_group(device, resolve, r, depth, targets, Pass::Resolve);
    draw("Tidewater light shafts over time", &t.history[t.latest], clear, &resolve.pipeline, &bind);
}
pub(super) fn encode_composite(device: &wgpu::Device, r: &TidewaterRenderer, depth: &wgpu::TextureView,
    targets: &UnderwaterTargets, scene: &wgpu::TextureView,
    draw: &mut impl FnMut(&'static str, &wgpu::TextureView, wgpu::LoadOp<wgpu::Color>, &wgpu::RenderPipeline, &wgpu::BindGroup)) {
    let p = r.pipelines.effects.composite.as_ref().expect("checked composite");
    let bind = post_group(device, p, r, depth, targets, Pass::Composite);
    draw("Tidewater participating medium composite", scene, wgpu::LoadOp::Load, &p.pipeline, &bind);
}

/// Over the composite, whose result `targets.copy` holds by now.
pub(super) fn encode_shimmer(device: &wgpu::Device, r: &TidewaterRenderer, depth: &wgpu::TextureView,
    targets: &UnderwaterTargets, scene: &wgpu::TextureView, normals: &wgpu::TextureView,
    draw: &mut impl FnMut(&'static str, &wgpu::TextureView, wgpu::LoadOp<wgpu::Color>, &wgpu::RenderPipeline, &wgpu::BindGroup)) {
    use wgpu::BindingResource::TextureView as V;
    let (Some([blur, bend]), Some((_, small))) = (r.pipelines.effects.shimmer.as_ref(), r.effects.shimmer.as_ref()) else { return };
    let res = &r.res;
    // The blur pass writes `small`; its own slot 14 is unused.
    let bind = |pipeline: &Fullscreen, small: &wgpu::TextureView| group(device, "Tidewater underwater shimmer", &pipeline.layout, &[
        res.query_results.as_entire_binding(), V(&res.displacement.sampled), V(&res.derivatives.sampled),
        res.ocean.as_entire_binding(), res.surface.as_entire_binding(), V(depth), V(&targets.mask),
        r.underwater_params.as_entire_binding(), V(small), V(&targets.copy), V(normals),
    ]);
    draw("Tidewater underwater shimmer blur", small, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), &blur.pipeline, &bind(blur, &targets.copy));
    draw("Tidewater underwater shimmer", scene, wgpu::LoadOp::Load, &bend.pipeline, &bind(bend, small));
}

// MarineSnow.js:22-41,72-77,128-165. The source's PlaneGeometry(1,1).
const SNOW_VERTICES: [[f32; 5]; 4] = [
    [-0.5, 0.5, 0.0, 0.0, 1.0], [0.5, 0.5, 0.0, 1.0, 1.0],
    [-0.5, -0.5, 0.0, 0.0, 0.0], [0.5, -0.5, 0.0, 1.0, 0.0],
];
const SNOW_INDICES: [u16; 6] = [0, 2, 1, 2, 3, 1];
const SNOW_TABLE: &[(u32, Kind)] = &[(0, ReadStorage), (1, TextureArray), (2, TextureArray), (3, Uniform), (4, Uniform), (5, Uniform), (6, Uniform), (7, Texture), (8, Uniform)];
struct SnowPipeline { pipeline: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout }
impl SnowPipeline {
    fn build(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        let ids: Vec<_> = SNOW_TABLE.iter().map(|e| e.0).collect();
        let groups: &[&[u32]] = &[&GROUP0, &ids];
        let vs = stage(device, source!("MarineSnow"), "vs", Stage::Vertex, groups, (1, 1, 1))?;
        let fs = stage(device, source!("MarineSnow"), "fs", Stage::Fragment, groups, (1, 1, 1))?;
        let layout = group1_layout(device, "Tidewater snow", SNOW_TABLE, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tidewater snow"), bind_group_layouts: &[Some(group0), Some(&layout)], immediate_size: 0,
        });
        const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Tidewater marine snow"), layout: Some(&pl),
            vertex: wgpu::VertexState { module: &vs, entry_point: Some("vs"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 20, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRS })] },
            fragment: Some(wgpu::FragmentState { module: &fs, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, front_face: wgpu::FrontFace::Ccw, cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() }, multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        Ok(Self { pipeline, layout })
    }
}
struct SnowDraw { vertices: wgpu::Buffer, indices: wgpu::Buffer, params: wgpu::Buffer, _flash: wgpu::Buffer, bind: wgpu::BindGroup, sky_view: wgpu::TextureView, sky_uniforms: wgpu::Buffer }
impl SnowDraw {
    fn new(device: &wgpu::Device, p: &SnowPipeline, res: &Resources, sky_view: &wgpu::TextureView, sky_uniforms: &wgpu::Buffer) -> Self {
        use wgpu::BindingResource::TextureView as V;
        use wgpu::BufferUsages as U;
        let init = |label, contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let vertices = init("Tidewater snow plane", bytemuck::cast_slice(&SNOW_VERTICES), U::VERTEX);
        let indices = init("Tidewater snow plane indices", bytemuck::cast_slice(&SNOW_INDICES), U::INDEX);
        let params = init("Tidewater SnowParams", bytemuck::cast_slice(&[0.0f32,0.0,0.0,1.0,8.0,0.0,0.0,0.0, 0.9,1.0,0.95,1.0]), U::UNIFORM | U::COPY_DST);
        let flash = init("Tidewater SnowFlash off", bytemuck::cast_slice(&[0.0f32,0.0,0.0,0.0, 0.0,0.0,-1.0,0.0, 0.0,0.0,0.0,0.0, 0.99,0.82,0.0,0.0]), U::UNIFORM);
        let bind = group(device, "Tidewater snow resources", &p.layout, &[res.query_results.as_entire_binding(),
            V(&res.displacement.sampled), V(&res.derivatives.sampled), res.ocean.as_entire_binding(), res.surface.as_entire_binding(), flash.as_entire_binding(), params.as_entire_binding(), V(sky_view), sky_uniforms.as_entire_binding()]);
        Self { vertices, indices, params, _flash: flash, bind, sky_view: sky_view.clone(), sky_uniforms: sky_uniforms.clone() }
    }
}
impl TidewaterRenderer {
    pub(super) fn prepare_snow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, ab: u16, color: [f32; 3], density: f32, depth_darkening: f32) {
        let (Some(post), Some(p)) = (self.post.as_ref(), self.pipelines.effects.snow.as_ref()) else { self.effects.snow = None; return };
        if ab & SNOW_OFF != 0 || snow_instance_count(density) == 0 || post.cam_h.unwrap_or(post.params.cam_pos[1]) >= 0.35 { self.effects.snow = None; return; }
        let (Some(sky_view), Some(sky_uniforms)) = (&self.environment_view, &self.environment_uniforms) else { self.effects.snow = None; return };
        let draw = self.effects.snow.get_or_insert_with(|| SnowDraw::new(device, p, &self.res, sky_view, sky_uniforms));
        let eye = post.params.cam_pos;
        queue.write_buffer(&draw.params, 0, bytemuck::cast_slice(&[eye[0],eye[1],eye[2],1.0,8.0,0.0,0.0,0.0, color[0],color[1],color[2],depth_darkening]));
    }
}
impl OceanGpu {
    pub fn tidewater_medium_ready(&self) -> bool {
        self.backend() == 4 && self.tidewater.as_ref().is_some_and(|r| r.pipelines.underwater.is_some() && r.pipelines.effects.medium_available())
    }
    pub fn draw_tidewater_snow<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, format: wgpu::TextureFormat, samples: u32) {
        if self.backend() != 4 || self.settings.tidewater.ab & SNOW_OFF != 0 { return; }
        let instances = snow_instance_count(self.settings.tidewater.snow_density);
        if instances == 0 { return; }
        let Some(r) = self.tidewater.as_ref() else { return };
        if (format, samples) != (r.pipelines.format, r.pipelines.samples) { return; }
        let (Some(post), Some(p), Some(draw)) = (r.post.as_ref(), r.pipelines.effects.snow.as_ref(), r.effects.snow.as_ref()) else { return };
        let Some(slot) = r.slots[post.slot].as_ref().filter(|s| s.ready) else { return };
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, &draw.bind, &[]);
        pass.set_vertex_buffer(0, draw.vertices.slice(..));
        pass.set_index_buffer(draw.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..6, 0, 0..instances);
    }
}
