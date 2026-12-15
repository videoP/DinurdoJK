//! Ponlai's physical bloom (PhysicalBloom.ts) and the flare it carries (LightShafts.ts `flare`),
//! over the frame-graded scene: it replaces the host's modern bloom while `r_glow` holds the bloom
//! and the Ponlai frame grade is on. The scene is already exposed (the dome writes physical x 2^EV),
//! so the bloom's `exposure` is 1 and the flare's scene units take the sky's exposure. Its result,
//! times the display's factor (Pipeline.ts `u.bloom`), lands in the host bloom's half-resolution
//! level, which post adds once (post `color.z` 2). The sky mask reads the scene depth: the dome
//! draws where it holds the cleared reversed depth, which upstream's `surfaceDepth` sky is.
use super::cloud_runtime::ShaderLanguage;
use super::display_state::FrozenLook;
use glam::{Mat4, Vec3};

const LEVELS: usize = 8;
const SLANG: &str = include_str!("bloom.slang");
const WGSL: &str = include_str!("bloom.wgsl");
// LightShafts.ts `glare` (`post.glare`)
const GLARE: f64 = 0.0429;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Config { pub language: ShaderLanguage, pub samples: u32 }

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass { Visibility, Sky, Prefilter, Down, Up }
impl Pass {
    fn name(self) -> &'static str {
        match self { Pass::Visibility => "visibility", Pass::Sky => "sky", Pass::Prefilter => "prefilter", Pass::Down => "down", Pass::Up => "up" }
    }
    fn define(self) -> &'static str {
        match self { Pass::Visibility => "PASS_VISIBILITY", Pass::Sky => "PASS_SKY", Pass::Prefilter => "PASS_PREFILTER", Pass::Down => "PASS_DOWN", Pass::Up => "PASS_UP" }
    }
    fn bindings(self) -> &'static [u32] {
        match self { Pass::Visibility | Pass::Prefilter => &[0, 1, 2, 3, 4, 5], Pass::Sky | Pass::Down => &[0, 1], Pass::Up => &[0, 1, 2, 3] }
    }
}

struct Stage { pipeline: wgpu::RenderPipeline, layout: wgpu::BindGroupLayout }

/// The passes' pipelines, built on the pipeline worker for one shader language and depth sample count.
pub struct Pipelines {
    pub config: Config,
    visibility: Stage, sky: Stage, prefilter: Stage, down: Stage, up: Stage,
    sampler: wgpu::Sampler,
}

fn texture_entry(binding: u32, sample_type: wgpu::TextureSampleType, dimension: wgpu::TextureViewDimension, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type, view_dimension: dimension, multisampled }, count: None }
}
fn float_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    texture_entry(binding, wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2, false)
}
fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }
}
fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }
}

/// bloom.wgsl's common part and one pass's section, its depth type set.
fn wgsl_source(pass: Pass, multisampled: bool) -> String {
    let mut parts = WGSL.split("//#pass ");
    let common = parts.next().unwrap_or_default();
    let section = parts.find(|s| s.starts_with(pass.name())).expect("bloom.wgsl pass section");
    let body = section.split_once('\n').map_or("", |(_, body)| body);
    format!("{common}{body}")
        .replace("DEPTH_TYPE", if multisampled { "texture_depth_multisampled_2d" } else { "texture_depth_2d" })
        .replace("DEPTH_LOAD(px)", "textureLoad(scene_depth, px, 0)")
}

impl Pipelines {
    pub fn new(device: &wgpu::Device, config: Config) -> Result<Self, String> {
        use wgpu::TextureViewDimension as D;
        let multisampled = config.samples > 1;
        let depth = |binding| texture_entry(binding, wgpu::TextureSampleType::Depth, D::D2, multisampled);
        let array = |binding| texture_entry(binding, wgpu::TextureSampleType::Float { filterable: true }, D::D2Array, false);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertex = match config.language {
            ShaderLanguage::Wgsl => None,
            ShaderLanguage::SlangExperimental => Some(crate::renderer::world::shader_input::prepare_capsule_stage(
                device, SLANG, "vertex", crate::slang_runtime::Stage::Vertex, &Default::default(), &[&[]], (1, 1, 1))?),
        };
        let stage = |pass: Pass, entries: &[wgpu::BindGroupLayoutEntry], format: wgpu::TextureFormat| -> Result<Stage, String> {
            let label = format!("Ponlai bloom {}", pass.name());
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(&label), entries });
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(&label), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
            let (vs, fs) = match config.language {
                ShaderLanguage::Wgsl => {
                    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(&label), source: wgpu::ShaderSource::Wgsl(wgsl_source(pass, multisampled).into()) });
                    (module.clone(), module)
                }
                ShaderLanguage::SlangExperimental => {
                    let mut defines = std::collections::BTreeMap::new();
                    defines.insert(pass.define().to_owned(), "1".to_owned());
                    if multisampled { defines.insert("DEPTH_MS".to_owned(), "1".to_owned()); }
                    let fs = crate::renderer::world::shader_input::prepare_capsule_stage(
                        device, SLANG, "fragment", crate::slang_runtime::Stage::Fragment, &defines, &[pass.bindings()], (1, 1, 1))?;
                    (vertex.clone().expect("Slang bloom vertex"), fs)
                }
            };
            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&label), layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &vs, entry_point: Some("vertex"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState { module: &fs, entry_point: Some("fragment"), compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
                primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            });
            Ok(Stage { pipeline, layout })
        };
        let visibility = stage(Pass::Visibility, &[uniform_entry(0), array(1), array(2), sampler_entry(3), depth(4), uniform_entry(5)], HDR)?;
        let sky = stage(Pass::Sky, &[depth(0), uniform_entry(1)], wgpu::TextureFormat::R8Unorm)?;
        let prefilter = stage(Pass::Prefilter, &[float_entry(0), float_entry(1), float_entry(2), float_entry(3), sampler_entry(4), uniform_entry(5)], HDR)?;
        let down = stage(Pass::Down, &[float_entry(0), sampler_entry(1)], HDR)?;
        let up = stage(Pass::Up, &[float_entry(0), float_entry(1), sampler_entry(2), uniform_entry(3)], HDR)?;
        if let Some(e) = futures_lite::future::block_on(scope.pop()) { return Err(format!("Ponlai bloom pipelines: {e}")); }
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("Ponlai bloom clamp-linear"),
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Ok(Self { config, visibility, sky, prefilter, down, up, sampler })
    }
}

struct Target { _texture: wgpu::Texture, view: wgpu::TextureView }
fn target(device: &wgpu::Device, label: &str, (width, height): (u32, u32), format: wgpu::TextureFormat) -> Target {
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some(label),
        size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
    let view = texture.create_view(&Default::default());
    Target { _texture: texture, view }
}

/// The bloom's targets at one level-0 size (the host bloom's half level): the flare's visibility
/// texel, the sky mask, each level's downsample and the upsamples' sums of levels 1 to 6 (level
/// 0's is the host's), with the uniforms.
pub struct Bloom {
    size: (u32, u32),
    visibility: Target, sky: Target, down: Vec<Target>, up: Vec<Target>,
    params: wgpu::Buffer, levels: Vec<wgpu::Buffer>,
}

/// What one frame's bloom reads and writes.
pub struct Frame<'a> {
    /// the frame-graded scene post reads (exposed linear)
    pub scene: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    /// the stock glow stages (`r_glow combined`): joined after the threshold, at their own radiance
    pub authored: Option<&'a wgpu::TextureView>,
    /// the host bloom's half level
    pub output: &'a wgpu::TextureView,
    pub render_size: (u32, u32),
    /// the dome's camera uniform and its current and previous cloud layers (bsp_display)
    pub camera: &'a wgpu::Buffer,
    pub clouds: (&'a wgpu::TextureView, &'a wgpu::TextureView),
    pub look: &'a FrozenLook,
    /// 2^EV of the displayed sky: scene units to the exposed image
    pub sky_exposure: f32,
    pub view_projection: Mat4,
    pub projection: Mat4,
}

impl Bloom {
    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let mut level = size;
        let mut sizes = Vec::with_capacity(LEVELS);
        for _ in 0..LEVELS { sizes.push(level); level = ((level.0 / 2).max(1), (level.1 / 2).max(1)); }
        let down = sizes.iter().enumerate().map(|(i, &s)| target(device, &format!("Ponlai bloom down{i}"), s, HDR)).collect();
        let up = sizes[1..LEVELS - 1].iter().enumerate().map(|(i, &s)| target(device, &format!("Ponlai bloom up{}", i + 1), s, HDR)).collect();
        let uniform = |label: &str, size: u64| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Self { size,
            visibility: target(device, "Ponlai bloom flare visibility", (1, 1), HDR),
            sky: target(device, "Ponlai bloom sky mask", size, wgpu::TextureFormat::R8Unorm),
            down, up,
            params: uniform("Ponlai bloom params", 112),
            levels: (0..LEVELS - 1).map(|i| uniform(&format!("Ponlai bloom level {i}"), 16)).collect() }
    }
    pub fn size(&self) -> (u32, u32) { self.size }

    pub fn encode(&self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, p: &Pipelines, f: &Frame<'_>) {
        let (params, levels) = params(f);
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        for (buffer, values) in self.levels.iter().zip(levels) { queue.write_buffer(buffer, 0, bytemuck::cast_slice(&values)); }
        let view = |v| wgpu::BindingResource::TextureView(v);
        let group = |stage: &Stage, resources: Vec<wgpu::BindingResource<'_>>| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ponlai bloom"), layout: &stage.layout,
            entries: &resources.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect::<Vec<_>>() });
        let sampler = || wgpu::BindingResource::Sampler(&p.sampler);
        let draw = |encoder: &mut wgpu::CommandEncoder, stage: &Stage, group: &wgpu::BindGroup, output: &wgpu::TextureView, label: &str| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: output, depth_slice: None, resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            pass.set_pipeline(&stage.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        let visibility = group(&p.visibility, vec![f.camera.as_entire_binding(), view(f.clouds.0), view(f.clouds.1), sampler(), view(f.depth), self.params.as_entire_binding()]);
        draw(encoder, &p.visibility, &visibility, &self.visibility.view, "Ponlai bloom flare visibility");
        let sky = group(&p.sky, vec![view(f.depth), self.params.as_entire_binding()]);
        draw(encoder, &p.sky, &sky, &self.sky.view, "Ponlai bloom sky mask");
        let prefilter = group(&p.prefilter, vec![view(f.scene), view(&self.sky.view), view(f.authored.unwrap_or(f.scene)), view(&self.visibility.view), sampler(), self.params.as_entire_binding()]);
        draw(encoder, &p.prefilter, &prefilter, &self.down[0].view, "Ponlai bloom down0");
        for i in 1..LEVELS {
            let down = group(&p.down, vec![view(&self.down[i - 1].view), sampler()]);
            draw(encoder, &p.down, &down, &self.down[i].view, "Ponlai bloom down");
        }
        // up_i = w_i L_i + tent( up_(i+1) ), from the widest (whose smaller is down7) to level 0 (the host's)
        for i in (0..LEVELS - 1).rev() {
            let small = if i == LEVELS - 2 { &self.down[LEVELS - 1].view } else { &self.up[i].view };
            let output = if i == 0 { f.output } else { &self.up[i - 1].view };
            let up = group(&p.up, vec![view(small), view(&self.down[i].view), sampler(), self.levels[i].as_entire_binding()]);
            draw(encoder, &p.up, &up, output, "Ponlai bloom up");
        }
    }
}

/// The frame's uniforms: PhysicalBloom.ts `update`'s sets, the flare (LightShafts.ts `update`,
/// `flare`), the render's texel; and each upsample's weight, its smaller level's and its factor.
fn params(f: &Frame<'_>) -> ([f32; 28], Vec<[f32; 4]>) {
    let bloom = &f.look.bloom;
    let k = bloom.keys.map(|v| v as f32);
    let weights = &k[8..16];
    let gain = f64::from(weights.iter().sum::<f32>()) * bloom.factor;
    let flare = &bloom.flare;
    let direction = Vec3::from_array(flare.direction.map(|v| v as f32)).normalize_or_zero();
    let clip = f.view_projection * direction.extend(0.0);
    let forward = clip.w > 1e-6;
    let (x, y) = if forward { (clip.x / clip.w, clip.y / clip.w) } else { (0.0, 0.0) };
    let (e0, e5) = (f.projection.x_axis.x, f.projection.y_axis.y);
    let smooth = |v: f32, a: f32, b: f32| { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let share = |p: f32, r: f32| ((1.0 - p.abs() + r) / (2.0 * r)).clamp(0.0, 1.0);
    let radius = flare.radius as f32;
    let on_screen = if forward { share(x, radius * e0) * share(y, radius * e5) * smooth(direction.y, -0.02, 0.02) } else { 0.0 };
    // the flare's exposed colour over the bloom's gain (`flare`'s scale, its visibility read per pixel)
    let scale = if gain >= 1e-3 { f64::from(on_screen) * flare.transmittance * GLARE * flare.glow / gain * f64::from(f.sky_exposure) } else { 0.0 };
    let color = std::array::from_fn::<f32, 3, _>(|i| (flare.color[i] * flare.tint[i] * scale) as f32);
    let (rw, rh) = (f.render_size.0.max(1) as f32, f.render_size.1.max(1) as f32);
    let tan = radius.tan();
    let authored = f.authored.is_some();
    let mut params = [0f32; 28];
    params[0..4].copy_from_slice(&k[0..4]);
    params[4..8].copy_from_slice(&k[4..8]);
    params[8..12].copy_from_slice(&[x * 0.5 + 0.5, 0.5 - y * 0.5, rw / rh, flare.width as f32]);
    params[12..16].copy_from_slice(&[color[0], color[1], color[2], if gain >= 1e-3 { (1.0 / gain) as f32 } else { 0.0 }]);
    params[16..20].copy_from_slice(&[tan * e0 * 0.5, tan * e5 * 0.5, radius, 0.0]);
    params[20..24].copy_from_slice(&[direction.x, direction.y, direction.z, if authored { 1.0 } else { 0.0 }]);
    params[24..28].copy_from_slice(&[1.0 / rw, 1.0 / rh, rw, rh]);
    let levels = (0..LEVELS - 1).map(|i| [weights[i], if i == LEVELS - 2 { weights[LEVELS - 1] } else { 1.0 }, if i == 0 { bloom.factor as f32 } else { 1.0 }, 0.0]).collect();
    (params, levels)
}
