//! Tidewater's underwater view for the water that does not run Tidewater's simulation: the lakes and stock
//! JKA water. One pass over the finished scene, plus the shimmer. Rivers have the same medium in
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
/// The composite's phase function square to the sun.
const PHASE_SIDEWAYS: f32 = 0.0272;
/// Lake light fades with depth at this share of the fog's rate: a fog distance of a few feet
/// would otherwise leave a pond black at its own bed, unlike the same pond seen from above.
const LAKE_DOWNWELLING: f32 = 0.1;

/// The Source fog the lake surface draws from above (lake.slang `source_water_fog_mix`):
/// 95% at the fog distance in the brightest channel, faster in the others.
const FOG_BITS: f32 = 4.321928;
fn lake_fog_rate(color: [f32; 3]) -> Vec3 {
    let peak = color.iter().copied().fold(1e-4f32, f32::max);
    Vec3::from_array(color.map(|c| 1.0 + 4.0 * (1.0 - (c / peak).clamp(0.0, 1.0))))
}

/// Distance (render units) where a lake hides everything: 99.8% fog.
pub fn lake_cull_distance(lake: &super::LakeSettings) -> f32 {
    const T: f32 = 8.965784 / FOG_BITS; // log2(1 / 0.002) / 4.32
    T * (lake.opaque_depth * 0.3048 * super::OCEAN_UNITS_PER_METER).max(1.0)
}

impl Medium {
    /// Tidewater's own water colour, scattering and clarity.
    pub fn tidewater(settings: &super::OceanSettings, light: &Light) -> Self {
        let (absorption, scattering) = super::tidewater::medium(settings);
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

    /// The lake's own color and fog distance, so endless water just under the surface shows exactly the color
    /// the surface fades to from above. `body` is the light on that color (1 = as set).
    pub fn lake(settings: &super::OceanSettings, lake: &super::LakeSettings, body: Vec3, light: &Light) -> Self {
        let extinction = lake_fog_rate(lake.deep_color)
            * (FOG_BITS * std::f32::consts::LN_2 / (lake.opaque_depth.max(0.01) * 0.3048));
        // Tidewater's balance of scattering and absorption, equal in every channel to keep the hue.
        let (absorption, scattering) = super::tidewater::medium(settings);
        let albedo = ((0..3).map(|i| scattering[i] / (absorption[i] + scattering[i]).max(1e-6)).sum::<f32>() / 3.0)
            .clamp(0.05, 0.95);
        let back = albedo * BACKSCATTER;
        let even = back * MULTIPLE_GAIN / (1.0 - albedo + back) / std::f32::consts::PI;
        let sun = light.sun_share.clamp(0.0, 1.0);
        let sky = albedo / FOUR_PI + even;
        let gain = Vec3::from_array(lake.deep_color) * body * extinction
            / (sun * (albedo * PHASE_SIDEWAYS + even) + sky);
        Self {
            extinction,
            downwelling: extinction * LAKE_DOWNWELLING,
            sun_lobe: gain * sun * albedo,
            sun_even: gain * sun * even,
            sky_even: gain * sky,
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraMedium {
    pub medium: Medium,
    pub to_sun: Vec3,
    /// Render-space height of the surface.
    pub surface: f32,
    /// A promoted lake, whose scene copy the pass can use.
    pub lake: bool,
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

pub struct WaterMedium {
    /// Samples and format its pipelines draw into.
    config: (u32, wgpu::TextureFormat),
    layout: wgpu::BindGroupLayout,
    medium: wgpu::RenderPipeline,
    pot: wgpu::RenderPipeline,
    shimmer: wgpu::RenderPipeline,
    copy: SceneCopyPipelines,
    /// Stock water's scene copy; the lakes lend theirs.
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
            concat!("// DJK_ROW_MAJOR\n", include_str!("water_medium.slang")),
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
            size: [key.0 as f32, key.1 as f32, pot_size as f32, 0.0],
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

    fn light(sun_share: f32) -> Light {
        Light { to_sun: Vec3::Y, sun: Vec3::splat(3.0) * sun_share, sky: Vec3::splat(0.3), sun_share }
    }

    #[test]
    fn endless_lake_water_shows_the_lakes_own_color() {
        let settings = super::super::OceanSettings::default();
        let lake = super::super::LakeSettings { deep_color: [0.02, 0.1, 0.05], ..Default::default() };
        for share in [0.0, 0.4, 1.0] {
            let m = Medium::lake(&settings, &lake, Vec3::ONE, &light(share));
            let seen = (m.sun_lobe * PHASE_SIDEWAYS + m.sun_even + m.sky_even) / m.extinction;
            assert!((seen - Vec3::from_array(lake.deep_color)).abs().max_element() < 1e-5, "{share}: {seen}");
        }
    }

    #[test]
    fn lake_fog_is_95_percent_at_the_fog_distance() {
        let lake = super::super::LakeSettings::default();
        let m = Medium::lake(&Default::default(), &lake, Vec3::ONE, &light(1.0));
        let left = (-m.extinction.min_element() * lake.opaque_depth * 0.3048).exp();
        assert!((left - 0.05).abs() < 1e-3, "{left}");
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
