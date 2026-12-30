//! Tidewater's underwater view for the water that does not run Tidewater's simulation: the Ninja ocean,
//! the lakes and stock JKA water. One pass over the finished scene, with the waterline, plus the shimmer. Rivers have the same medium in
//! river_underwater.slang, the Tidewater ocean its full composite (`tidewater::post_effects`).
use blue_water_gpu::scene_copy::{SceneCopy, SceneCopyPipelines};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

/// `OceanSettings::underwater_effects`: stock JKA's screen tint, or Tidewater's medium.
pub const VANILLA: u8 = 0;
pub const TIDEWATER: u8 = 1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    inverse_view_projection: [[f32; 4]; 4],
    camera: [f32; 4],
    extinction: [f32; 4],
    downwelling: [f32; 4],
    to_sun: [f32; 4],
    sun_lobe: [f32; 4],
    sun_even: [f32; 4],
    sky_even: [f32; 4],
    size: [f32; 4],
    lamp_extinction: [f32; 4],
    lens: [f32; 4],
    line_sky: [f32; 4],
    line_sun: [f32; 4],
    lamps: super::DiveLampParams,
}

/// The shimmer's blurred copy is 1024x1024 unless that is larger than the
/// framebuffer, then halved until it fits (HL2's `_rt_PowerOfTwoFB`).
pub(super) fn power_of_two_size(width: u32, height: u32) -> u32 {
    let mut size = 1024;
    while size > 1 && (size > width || size > height) {
        size /= 2;
    }
    size
}

/// HL2's overlay strength at an r_tidewaterShimmer of 1.
pub const SHIMMER_UNIT: f32 = 0.4;

/// Light reaching the water at the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Toward the sun, render axes.
    pub to_sun: Vec3,
    /// Sun illuminance, already times `sun_share`.
    pub sun: Vec3,
    /// Diffuse light from above, radiance scale (illuminance / pi).
    pub sky: Vec3,
    /// 0..1: how much of the sun reaches here past the map.
    pub sun_share: f32,
}

/// The water's coefficients per metre with the light folded in (Underwater__tidewater_composite.slang).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    extinction: Vec3,
    downwelling: Vec3,
    sun_lobe: Vec3,
    sun_even: Vec3,
    sky_even: Vec3,
}

/// Backscattered share, and the gain of light scattered more than once (the composite's `bb` and `msAlb`).
const BACKSCATTER: f32 = 0.035;
const MULTIPLE_GAIN: f32 = 1.3;
const FOUR_PI: f32 = 4.0 * std::f32::consts::PI;
impl Medium {
    /// Perfectly clear water: the picture stays as it is.
    pub const CLEAR: Self = Self {
        extinction: Vec3::ZERO, downwelling: Vec3::ZERO, sun_lobe: Vec3::ZERO, sun_even: Vec3::ZERO, sky_even: Vec3::ZERO,
    };

    pub fn extinction(&self) -> Vec3 { self.extinction }

    /// Tidewater's own water colour, scattering and clarity.
    pub fn tidewater(settings: &super::OceanSettings, light: &Light) -> Self {
        Self::of(super::tidewater::medium(settings), light)
    }

    /// From absorption and scattering per metre (`tidewater::pool_medium`).
    pub fn of((absorption, scattering): ([f32; 3], [f32; 3]), light: &Light) -> Self {
        let (absorption, scattering) = (Vec3::from_array(absorption), Vec3::from_array(scattering));
        let extinction = absorption + scattering;
        let back = scattering * BACKSCATTER;
        let even = back * MULTIPLE_GAIN / (absorption + back) * extinction / std::f32::consts::PI;
        let (sun, sky) = (light.sun * 0.96, light.sky * std::f32::consts::PI * 0.9);
        Self {
            extinction,
            downwelling: extinction,
            sun_lobe: sun * scattering,
            sun_even: sun * even,
            sky_even: sky * (scattering / FOUR_PI + even),
        }
    }

}

const CONTENTS_SOLID: i32 = 0x1;
const CONTENTS_WATER: i32 = 0x4;

/// Height of the surface of the water at `eye`, looking straight up through `contents`. Something solid in the
/// water (a bridge, a tunnel roof) does not end it unless there is no water above.
pub fn surface_above(eye: f32, mut contents: impl FnMut(f32) -> i32) -> f32 {
    const REACH: f32 = 16384.0;
    let mut wet = eye;
    let mut dry = None;
    let mut step = 8.0;
    while step <= REACH {
        let found = contents(eye + step);
        if found & CONTENTS_WATER != 0 {
            wet = eye + step;
        } else if found & CONTENTS_SOLID == 0 {
            dry = Some(eye + step);
            break;
        }
        step *= 2.0;
    }
    // Only solid above the last water seen: the water ends at that ceiling.
    let end = if dry.is_some() { CONTENTS_WATER | CONTENTS_SOLID } else { CONTENTS_WATER };
    let mut dry = dry.unwrap_or(wet + (wet - eye).max(8.0));
    while dry - wet > 0.25 {
        let middle = (wet + dry) * 0.5;
        if contents(middle) & end != 0 { wet = middle } else { dry = middle }
    }
    wet
}

/// What the camera is under this frame, when `WaterMedium` draws its view.
#[derive(Clone, Copy)]
pub struct CameraMedium {
    pub medium: Medium,
    pub to_sun: Vec3,
    /// Render-space height of the surface.
    pub surface: f32,
    /// The light in the waterline's rim, while the lens can reach the surface. None: the whole view is under water.
    pub waterline: Option<Light>,
    /// Promoted water, whose scene copy the pass can use.
    pub promoted: bool,
    /// r_tidewaterDiveLamp, in map units; all zero where the water lights itself with it (Tidewater's receivers).
    pub lamps: super::DiveLampParams,
    /// What the water takes from the lamps' light, per metre. Not `medium`'s own in a river, which draws its
    /// medium itself: there only the lamps are left to this pass.
    pub lamp_extinction: Vec3,
}

impl CameraMedium {
    /// Only the lamps to draw: the vanilla tint or a river's own medium is the view.
    pub fn is_clear(&self) -> bool { self.medium == Medium::CLEAR }
}

pub struct View {
    pub view_projection: Mat4,
    pub eye: Vec3,
    pub seconds: f32,
    pub water: CameraMedium,
    /// Overlay strength, 0..1 (1 = HL2). 0 draws the medium alone.
    pub shimmer: f32,
    /// Eye distance (metres) of the full overlay; clear in its nearer half. 0 = everywhere.
    pub shimmer_distance: f32,
}

/// The waterline over the lens, in pixels: how far the first pixel's centre lies below it, and the change of that
/// per pixel to the right and down. The near plane and the water are both flat, so it is a straight line.
fn waterline(view_projection: Mat4, eye: Vec3, surface: f32, size: (u32, u32)) -> [f32; 4] {
    // Around the eye: map coordinates are too large for the few units before the lens.
    let inverse = (view_projection * Mat4::from_translation(eye)).inverse();
    let (w, h) = (size.0 as f32, size.1 as f32);
    // Reversed depth: 1 is the near plane.
    let below = |x: f32, y: f32| surface - eye.y - inverse.project_point3(Vec3::new(x / w * 2.0 - 1.0, 1.0 - y / h * 2.0, 1.0)).y;
    let first = below(0.5, 0.5);
    let step = [(below(w - 0.5, 0.5) - first) / (w - 1.0).max(1.0), (below(0.5, h - 0.5) - first) / (h - 1.0).max(1.0)];
    let slope = step[0].hypot(step[1]);
    // Looking straight up or down the lens is level too: all in one or the other.
    if !slope.is_finite() || slope < 1e-7 { return [if first > 0.0 { 1e6 } else { -1e6 }, 0.0, 0.0, 0.0]; }
    [first / slope, step[0] / slope, step[1] / slope, 0.0]
}

pub struct WaterMedium {
    /// Samples and format its pipelines draw into.
    config: (u32, wgpu::TextureFormat),
    layout: wgpu::BindGroupLayout,
    medium: wgpu::RenderPipeline,
    pot: wgpu::RenderPipeline,
    shimmer: wgpu::RenderPipeline,
    copy: SceneCopyPipelines,
    /// Stock water's scene copy; promoted water lends its own.
    scene: Option<SceneCopy>,
    idle_since: Option<std::time::Instant>,
    params: wgpu::Buffer,
    clamp_linear: wgpu::Sampler,
    repeat_linear: wgpu::Sampler,
    placeholder_2d: wgpu::TextureView,
    placeholder_array: wgpu::TextureView,
    target: Option<(u32, wgpu::TextureView)>,
}

impl WaterMedium {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        const BINDINGS: &[&[u32]] = &[&[0, 1, 2, 3, 4, 5, 6]];
        let compile = |entry: &str, stage| crate::renderer::prepare_slotted_slang_stage(device,
            concat!("// DJK_ROW_MAJOR\n",
                include_str!("../shader_modules/slang/tidewater/djk_shared/tw_dive_lamp.slang"),
                include_str!("../shader_modules/slang/tidewater/djk_shared/tw_meniscus.slang"),
                include_str!("water_medium.slang")),
            entry, stage, &Default::default(), BINDINGS, (1, 1, 1));
        let vertex = compile("vs_main", Stage::Vertex)?;
        let [medium, pot, shimmer] = ["medium_fragment", "pot_fragment", "shimmer_fragment"]
            .map(|entry| compile(entry, Stage::Fragment));
        let (medium, pot, shimmer) = (medium?, pot?, shimmer?);
        let copy = SceneCopyPipelines::new(device, samples);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frag = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false },
            count: None,
        };
        let sampler = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Water medium"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: frag,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture(1, float, wgpu::TextureViewDimension::D2),
                texture(2, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
                texture(3, float, wgpu::TextureViewDimension::D2),
                sampler(4),
                texture(5, float, wgpu::TextureViewDimension::D2Array),
                sampler(6),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Water medium"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |module: &wgpu::ShaderModule, entry: &str, format: wgpu::TextureFormat, samples: u32| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Water medium"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &vertex,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let placeholder = |label, layers, dimension| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: layers },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() })
        };
        let linear = |mode| wgpu::SamplerDescriptor {
            address_mode_u: mode,
            address_mode_v: mode,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        };
        let this = Self {
            config: (samples, format),
            medium: pipeline(&medium, "medium_fragment", format, samples),
            pot: pipeline(&pot, "pot_fragment", wgpu::TextureFormat::Rgba16Float, 1),
            shimmer: pipeline(&shimmer, "shimmer_fragment", format, samples),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Water medium params"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            clamp_linear: device.create_sampler(&linear(wgpu::AddressMode::ClampToEdge)),
            repeat_linear: device.create_sampler(&linear(wgpu::AddressMode::Repeat)),
            placeholder_2d: placeholder("Water medium placeholder", 1, wgpu::TextureViewDimension::D2),
            placeholder_array: placeholder("Water medium placeholder array", 1, wgpu::TextureViewDimension::D2Array),
            target: None,
            copy,
            scene: None,
            idle_since: None,
            layout,
        };
        match futures_lite::future::block_on(scope.pop()) {
            None => Ok(this),
            Some(error) => Err(error.to_string()),
        }
    }

    pub fn config(&self) -> (u32, wgpu::TextureFormat) { self.config }

    /// Called on frames that draw nothing: free the screen-size targets some time after the last dive.
    pub fn idle(&mut self) {
        if self.scene.is_none() && self.target.is_none() { return; }
        if self.idle_since.get_or_insert_with(std::time::Instant::now).elapsed().as_secs() >= 10 {
            self.scene = None;
            self.target = None;
        }
    }

    /// Copies the finished scene (into `lent`, or its own copy) and draws it back through the water.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        lent: Option<&SceneCopy>,
        normals: Option<&wgpu::TextureView>,
        view: View,
    ) {
        self.idle_since = None;
        let key = (size.0.max(1), size.1.max(1), self.config.0);
        let lent = lent.filter(|scene| scene.key == key);
        if lent.is_some() {
            self.scene = None;
        } else if self.scene.as_ref().is_none_or(|scene| scene.key != key) {
            self.scene = Some(SceneCopy::with_pipelines(device, key.0, key.1, self.copy.clone()));
        }
        let scene = lent.or(self.scene.as_ref()).expect("scene copy");
        scene.capture(device, encoder, color, depth);
        // The overlay samples the coast normal: the single array layer.
        let overlay = normals.filter(|_| view.shimmer > 0.0);
        let pot_size = power_of_two_size(key.0, key.1);
        let (medium, water) = (view.water.medium, view.water);
        // Refracted into the water, toward the sun.
        let down = -water.to_sun.normalize_or(Vec3::Y);
        let cosine = (-down.y).max(0.0);
        let eta = 1.0 / 1.333f32;
        let bent = down * eta + Vec3::Y * (eta * cosine - (1.0 - eta * eta * (1.0 - cosine * cosine)).sqrt());
        let params = Params {
            inverse_view_projection: view.view_projection.inverse().to_cols_array_2d(),
            camera: view.eye.extend(water.surface).to_array(),
            extinction: medium.extinction.extend(1.0 / super::OCEAN_UNITS_PER_METER).to_array(),
            downwelling: medium.downwelling.extend(view.seconds).to_array(),
            to_sun: (-bent).extend(view.shimmer).to_array(),
            sun_lobe: medium.sun_lobe.extend(view.shimmer_distance).to_array(),
            sun_even: medium.sun_even.extend(0.0).to_array(),
            sky_even: medium.sky_even.extend(0.0).to_array(),
            // An 8-bit target would clip what the lamps light.
            size: [key.0 as f32, key.1 as f32, pot_size as f32,
                f32::from(self.config.1 != wgpu::TextureFormat::Rgba16Float)],
            lamp_extinction: water.lamp_extinction.extend(0.0).to_array(),
            lens: if water.waterline.is_some() { waterline(view.view_projection, view.eye, water.surface, (key.0, key.1)) } else { [1e6, 0.0, 0.0, 0.0] },
            line_sky: water.waterline.map_or(Vec3::ZERO, |light| light.sky).extend(0.0).to_array(),
            line_sun: water.waterline.map_or(Vec3::ZERO, |light| light.sun).extend(0.0).to_array(),
            lamps: water.lamps.in_metres(view.eye),
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let group = |pot: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Water medium"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&scene.color) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&scene.depth) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(pot) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.clamp_linear) },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(overlay.unwrap_or(&self.placeholder_array)),
                    },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.repeat_linear) },
                ],
            })
        };
        let full_screen = |encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Water medium"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        };
        if overlay.is_none() {
            full_screen(encoder, &self.medium, &group(&self.placeholder_2d));
            return;
        }
        if self.target.as_ref().is_none_or(|(size, _)| *size != pot_size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Water medium shimmer blur"),
                size: wgpu::Extent3d { width: pot_size, height: pot_size, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.target = Some((pot_size, texture.create_view(&Default::default())));
        }
        let pot = &self.target.as_ref().expect("power-of-two target").1;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Water medium shimmer blur"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: pot,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pot);
            pass.set_bind_group(0, &group(&self.placeholder_2d), &[]);
            pass.draw(0..3, 0..1);
        }
        full_screen(encoder, &self.shimmer, &group(pot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_waterline_is_where_the_near_plane_crosses_the_surface() {
        let eye = Vec3::new(8000.0, 500.0, -6000.0);
        let projection = glam::camera::rh::proj::directx::perspective(1.2, 16.0 / 9.0, 60000.0, 4.0);
        let look = |forward: Vec3| projection * glam::camera::rh::view::look_to_mat4(eye, forward, Vec3::Y);
        let at = |line: [f32; 4], x: f32, y: f32| line[0] + line[1] * x + line[2] * y;
        // Level view, eye on the surface: the line runs through the middle, the lower half is wet.
        let line = waterline(look(Vec3::X), eye, eye.y, (1920, 1080));
        assert!((at(line, 960.0, 539.5)).abs() < 0.5, "{line:?}");
        assert!((at(line, 100.0, 1079.0) - 539.5).abs() < 1.0, "{line:?}");
        // Far above or below, no pixel is on the other side.
        assert!(at(waterline(look(Vec3::X), eye, eye.y - 20.0, (1920, 1080)), 960.0, 1079.0) < 0.0);
        assert!(at(waterline(look(Vec3::X), eye, eye.y + 20.0, (1920, 1080)), 960.0, 0.0) > 0.0);
    }

    #[test]
    fn surface_is_found_past_solids_in_the_water() {
        let pool = |top: f32, solid: std::ops::Range<f32>| move |z: f32| {
            if solid.contains(&z) { CONTENTS_SOLID } else if z < top { CONTENTS_WATER } else { 0 }
        };
        assert!((surface_above(0.0, pool(100.0, 0.0..0.0)) - 100.0).abs() < 0.5);
        assert!((surface_above(0.0, pool(3.0, 0.0..0.0)) - 3.0).abs() < 0.5);
        // A bridge in the water, and a flooded room under rock.
        assert!((surface_above(0.0, pool(300.0, 20.0..40.0)) - 300.0).abs() < 0.5);
        assert!((surface_above(0.0, pool(50.0, 50.0..1e9)) - 50.0).abs() < 0.5);
    }
}
