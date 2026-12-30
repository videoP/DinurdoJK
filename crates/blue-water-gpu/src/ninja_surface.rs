//! Bind groups the Fluid Ninja ocean surfaces share (`ninja_host.wgsl`): camera, surface inputs
//! (mesh frames, scene behind the water, admission boundary) and sky environment. The Ninja
//! renderers add their own simulation group after these three.
use crate::{
    bindings::{buffer, entry_buffer, entry_sampler, entry_texture, placeholder, roof_sampled, sampled, sampler,
        storage, uniform},
    clipmap::SurfaceClipmap,
    surface_inputs::{SurfaceBoundary, SurfaceCamera},
};
use bytemuck::{Pod, Zeroable};

/// `NinjaSurface` in ninja_host.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SurfaceParams {
    pub frames: [[f32; 4]; 10],
    pub clipmap: [f32; 4],
    pub detail: [f32; 4],
    /// rgb fog colour (linear), w depth in metres.
    pub fog_color: [f32; 4],
    /// x mode (0 none, 1 authored global, 2 manual), y distance scale.
    pub fog: [f32; 4],
    /// x -1 off, 0 sky only, 1 traced over the sky; y the longest ray (m).
    pub reflections: [f32; 4],
}

impl SurfaceParams {
    /// The mesh around `centre` (native xz metres); fog and reflections off.
    pub fn new(clipmap: &SurfaceClipmap, centre: [f64; 2], standoff_metres: f64) -> Self {
        let map = clipmap.clipmap();
        let detail = map.detail(standoff_metres);
        Self {
            frames: map.frames(centre[0], centre[1]),
            clipmap: [map.segments as f32, map.levels as f32, centre[0] as f32, centre[1] as f32],
            detail: [detail.first as f32, detail.morph, 0.0, 0.0],
            fog_color: [0.0; 4],
            fog: [0.0; 4],
            reflections: [-1.0, 0.0, 0.0, 0.0],
        }
    }
}

/// Layouts of groups 0 (camera), 1 (surface) and 2 (environment).
pub struct SurfaceLayouts {
    pub camera: wgpu::BindGroupLayout,
    pub surface: wgpu::BindGroupLayout,
    pub environment: wgpu::BindGroupLayout,
    /// Bound with the sky atlas: set the host's before the environment groups are built.
    pub grade: crate::water_grade::WaterGrade,
}

impl SurfaceLayouts {
    pub fn new(device: &wgpu::Device) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let both = wgpu::ShaderStages::VERTEX | fragment;
        let d2 = wgpu::TextureViewDimension::D2;
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        Self {
            camera: layout("Ninja ocean camera", &[uniform(0, both)]),
            surface: layout("Ninja ocean surface", &[
                uniform(0, both),
                sampled(3, fragment, d2, false),
                sampled(4, fragment, d2, true),
                sampler(8, fragment, false),
                storage(15, fragment),
                uniform(16, both),
                roof_sampled(fragment),
            ]),
            environment: layout("Ninja ocean environment", &[
                sampled(0, both, d2, false),
                sampler(1, both, false),
                uniform(2, both),
                uniform(3, fragment),
                sampled(4, fragment, wgpu::TextureViewDimension::D3, false),
            ]),
            grade: crate::water_grade::WaterGrade::new(device),
        }
    }

    /// The three shared groups in bind order.
    pub fn groups(&self) -> [&wgpu::BindGroupLayout; 3] { [&self.camera, &self.surface, &self.environment] }
}

/// Ambient fallback atlas (texels), the size `write_sun`'s uniform describes.
const AMBIENT_ATLAS: wgpu::Extent3d = wgpu::Extent3d { width: 384, height: 512, depth_or_array_layers: 1 };

/// The three shared groups of one water pool.
pub struct SurfaceBindings {
    pub camera_group: wgpu::BindGroup,
    pub surface_group: wgpu::BindGroup,
    pub environment_group: wgpu::BindGroup,
    camera: wgpu::Buffer,
    params: wgpu::Buffer,
    boundary: wgpu::Buffer,
    environment: wgpu::Buffer,
    ambient_atlas: wgpu::Texture,
    ambient: [f32; 3],
    sampler: wgpu::Sampler,
    scene: (wgpu::TextureView, wgpu::TextureView),
    reflection_table: wgpu::Buffer,
    sky_roof: wgpu::TextureView,
}

impl SurfaceBindings {
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let d2 = wgpu::TextureViewDimension::D2;
        let camera = buffer(device, "Ninja ocean camera", std::mem::size_of::<SurfaceCamera>() as u64, false);
        let params = buffer(device, "Ninja ocean surface", std::mem::size_of::<SurfaceParams>() as u64, false);
        let boundary = buffer(device, "Ninja ocean admission boundary", std::mem::size_of::<SurfaceBoundary>() as u64, false);
        let environment = buffer(device, "Ninja ocean environment", 80, false);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ambient_atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja ocean ambient atlas"),
            size: AMBIENT_ATLAS,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let scene = (placeholder(device, "no ocean scene color", wgpu::TextureFormat::Rgba16Float, d2, 1),
            placeholder(device, "no ocean scene depth", wgpu::TextureFormat::Depth32Float, d2, 1));
        // A zeroed table matches no depth copy: every ray is traced.
        let reflection_table = buffer(device, "Ninja ocean unpruned reflection table", 4096, true);
        let sky_roof = placeholder(device, "no BSP roof", wgpu::TextureFormat::Rgba32Float, d2, 1);
        let camera_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja ocean camera"),
            layout: &layouts.camera,
            entries: &[entry_buffer(0, &camera)],
        });
        let surface_group = Self::make_surface_group(device, layouts, &params, &boundary, &sampler, &scene,
            &reflection_table, &sky_roof);
        let environment_group = Self::make_environment_group(device, layouts,
            &ambient_atlas.create_view(&Default::default()), &sampler, &environment);
        Self {
            camera_group, surface_group, environment_group, camera, params, boundary, environment, ambient_atlas,
            ambient: [f32::NAN; 3], sampler, scene, reflection_table, sky_roof,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_surface_group(
        device: &wgpu::Device, layouts: &SurfaceLayouts, params: &wgpu::Buffer, boundary: &wgpu::Buffer,
        sampler: &wgpu::Sampler, scene: &(wgpu::TextureView, wgpu::TextureView), reflection_table: &wgpu::Buffer,
        sky_roof: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja ocean surface"),
            layout: &layouts.surface,
            entries: &[
                entry_buffer(0, params),
                entry_texture(3, &scene.0),
                entry_texture(4, &scene.1),
                entry_sampler(8, sampler),
                entry_buffer(15, reflection_table),
                entry_buffer(16, boundary),
                entry_texture(22, sky_roof),
            ],
        })
    }

    fn make_environment_group(
        device: &wgpu::Device, layouts: &SurfaceLayouts, atlas: &wgpu::TextureView, sampler: &wgpu::Sampler,
        uniforms: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja ocean environment"),
            layout: &layouts.environment,
            entries: &[
                entry_texture(0, atlas),
                entry_sampler(1, sampler),
                entry_buffer(2, uniforms),
                entry_buffer(3, &layouts.grade.uniform),
                entry_texture(4, &layouts.grade.lut),
            ],
        })
    }

    /// The scene behind the water, its reflection tile table (`crate::reflection_tiles`; `None` traces
    /// every ray) and the map's roof field (`None` = none). Rebuilds the group only when one changed.
    pub fn set_inputs(
        &mut self, device: &wgpu::Device, layouts: &SurfaceLayouts, color: &wgpu::TextureView,
        depth: &wgpu::TextureView, reflection_table: Option<&wgpu::Buffer>, sky_roof: Option<&wgpu::TextureView>,
    ) {
        let table = reflection_table.unwrap_or(&self.reflection_table);
        let roof = sky_roof.unwrap_or(&self.sky_roof);
        if self.scene.0 == *color && self.scene.1 == *depth && self.reflection_table == *table && self.sky_roof == *roof {
            return;
        }
        let (table, roof) = (table.clone(), roof.clone());
        self.scene = (color.clone(), depth.clone());
        self.reflection_table = table;
        self.sky_roof = roof;
        self.surface_group = Self::make_surface_group(device, layouts, &self.params, &self.boundary, &self.sampler,
            &self.scene, &self.reflection_table, &self.sky_roof);
    }

    pub fn boundary(&self) -> &wgpu::Buffer { &self.boundary }

    pub fn write_camera(&self, queue: &wgpu::Queue, camera: &SurfaceCamera) {
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(camera));
    }

    pub fn write_boundary(&self, queue: &wgpu::Queue, boundary: &SurfaceBoundary) {
        assert!(boundary.counts[0] <= 256 && boundary.counts[1] <= 16);
        queue.write_buffer(&self.boundary, 0, bytemuck::bytes_of(boundary));
    }

    pub fn write_params(&self, queue: &wgpu::Queue, params: &SurfaceParams) {
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(params));
    }

    /// Light the water with the map's sky atlas and its sun/moon block.
    pub fn set_sky_environment(
        &mut self, device: &wgpu::Device, layouts: &SurfaceLayouts, atlas: &wgpu::TextureView,
        sampler: &wgpu::Sampler, uniforms: &wgpu::Buffer,
    ) {
        self.environment_group = Self::make_environment_group(device, layouts, atlas, sampler, uniforms);
    }

    /// Light the water with `write_ambient` / `write_sun`, until a sky atlas is available.
    pub fn use_ambient_atlas(&mut self, device: &wgpu::Device, layouts: &SurfaceLayouts) {
        self.environment_group = Self::make_environment_group(device, layouts,
            &self.ambient_atlas.create_view(&Default::default()), &self.sampler, &self.environment);
    }

    pub fn write_ambient(&mut self, queue: &wgpu::Queue, ambient: [f32; 3]) {
        if self.ambient == ambient { return; }
        self.ambient = ambient;
        let [r, g, b] = ambient.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        let pixels = [r, g, b, 255].repeat((AMBIENT_ATLAS.width * AMBIENT_ATLAS.height) as usize);
        queue.write_texture(
            self.ambient_atlas.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(AMBIENT_ATLAS.width * 4),
                rows_per_image: Some(AMBIENT_ATLAS.height),
            },
            AMBIENT_ATLAS,
        );
    }

    pub fn write_sun(&self, queue: &wgpu::Queue, direction: [f32; 3], color: [f32; 3], intensity: f32) {
        // SkyEnvironment: atlas texels, max mip, generation, light, sun and moon.
        let mut data = [0.0f32; 20];
        data[0] = 1.0 / AMBIENT_ATLAS.width as f32;
        data[1] = 1.0 / AMBIENT_ATLAS.height as f32;
        data[2] = 7.0;
        data[4..7].copy_from_slice(&direction);
        data[7] = intensity;
        data[8..11].copy_from_slice(&color);
        data[12..15].copy_from_slice(&direction);
        data[15] = 0.5;
        data[17] = -1.0;
        data[19] = 1.0;
        queue.write_buffer(&self.environment, 0, bytemuck::cast_slice(&data));
    }
}
