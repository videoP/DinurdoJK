//! UE 5.6 Niagara Heterogeneous Volumes live shading (lighting cache, ray
//! march at LightingDownsampleFactor, HeterogeneousVolumesComposite), shared
//! by the Ninja flame smoke and lava steam volumes.
//! Each instance supplies a shader module built from the froxel lighting
//! library (group 0), its material bindings (group 1), the instance hooks
//! documented in `ninja_hvol.wgsl`, and that stage (`STAGE_WGSL`).
//!
//! Host addition (not UE live shading): optional temporal accumulation per instance
//! (`History`, NinjaVolumeParams frame.z/w). The march target ping-pongs; each pixel
//! reprojects last frame's radiance/transmittance through the depth its volume
//! contribution was centred at, clamps it to this frame's 3x3 neighbourhood and blends at
//! UE VolumetricFog's 0.9 history weight, while marching with `TEMPORAL_STEP_SCALE` x the
//! step (the 8-frame blue-noise start jitter fills the gaps over frames). r_hvolTemporal 0
//! restores the per-frame march. Instances that leave frame.z at 0 are unchanged.
use super::AssetSearchPath;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use jka_ninja::FogImage;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static TEMPORAL: AtomicBool = AtomicBool::new(true);
pub fn temporal_enabled() -> bool { TEMPORAL.load(Ordering::Relaxed) }
pub fn set_temporal_enabled(value: bool) { TEMPORAL.store(value, Ordering::Relaxed) }

pub(in crate::renderer) const VOLUME_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(in crate::renderer) fn volume_composite_target(format: wgpu::TextureFormat) -> wgpu::ColorTargetState {
    wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::SrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        }),
        write_mask: wgpu::ColorWrites::ALL,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct VolumeParams {
    pub(in crate::renderer) unjittered_inv_view_proj: [[f32; 4]; 4],
    pub(in crate::renderer) prev_view_proj: [[f32; 4]; 4],
    pub(in crate::renderer) view_proj: [[f32; 4]; 4],
    pub(in crate::renderer) jitter: [[f32; 4]; 4],
    pub(in crate::renderer) grid: [u32; 4],
    pub(in crate::renderer) grid_z: [f32; 4],
    pub(in crate::renderer) view: [f32; 4],
    pub(in crate::renderer) misc: [f32; 4],
    pub(in crate::renderer) frame: [u32; 4],
}

/// An authored Ninja texture: a 2D image, or (depth set) a volume in UE's DDS export.
pub(in crate::renderer) fn image_view(
    assets: &mut AssetSearchPath,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    spec: FogImage,
) -> Result<wgpu::TextureView, String> {
    let asset = assets
        .read(spec.qpath, 16 * 1024 * 1024)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("required local texture missing: {}", spec.qpath))?;
    let [width, height, depth] = spec.size;
    if depth == 0 {
        let data = crate::materials::decode_texture_data_with_color_space(
            spec.qpath,
            &asset.bytes,
            false,
            false,
            spec.srgb,
        )?;
        if [data.width, data.height] != [width, height] {
            return Err(format!("{} requires {width}x{height}", spec.qpath));
        }
        return Ok(super::textures::upload_texture(device, queue, &data)
            .view
            .clone());
    }
    // Source export from UE's DDS exporter. This asset contract uses one
    // uncompressed BGRA8 volume mip with the DX10 header.
    let bytes = &asset.bytes;
    let word = |offset| {
        bytes
            .get(offset..offset + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
    };
    const DDS_HEADER_BYTES: usize = 148;
    let expected_format = if spec.srgb { 91 } else { 87 };
    let valid_header = bytes.starts_with(b"DDS ")
        && word(4) == Some(124)
        && word(12) == Some(height)
        && word(16) == Some(width)
        && word(24) == Some(depth)
        && word(28) == Some(1)
        && bytes.get(84..88) == Some(&b"DX10"[..])
        && word(128) == Some(expected_format)
        && word(132) == Some(4)
        && word(140) == Some(1);
    let expected_bytes =
        DDS_HEADER_BYTES as u64 + u64::from(width) * u64::from(height) * u64::from(depth) * 4;
    if !valid_header || bytes.len() as u64 != expected_bytes {
        return Err(format!(
            "{} requires a {width}x{height}x{depth} BGRA8 DDS volume",
            spec.qpath
        ));
    }
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: depth,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(spec.qpath),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: if spec.srgb {
            wgpu::TextureFormat::Bgra8UnormSrgb
        } else {
            wgpu::TextureFormat::Bgra8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        &bytes[DDS_HEADER_BYTES..],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        size,
    );
    Ok(texture.create_view(&Default::default()))
}

/// March step multiplier while history accumulates.
const TEMPORAL_STEP_SCALE: u32 = 2;
/// History older than this (instance skipped frames, or a very low frame rate) is dropped.
const HISTORY_MAX_GAP: Duration = Duration::from_millis(100);
/// A camera jump past this (teleport, spectator switch, respawn) drops the history.
const HISTORY_MAX_JUMP_UNITS: f32 = 96.0;

/// Per-instance temporal state: the view last frame's radiance was rendered with.
#[derive(Default)]
pub(in crate::renderer) struct History {
    last: Option<(Instant, Mat4, Vec3)>,
}

impl History {
    pub(in crate::renderer) fn reset(&mut self) {
        self.last = None;
    }

    /// `prev_view_proj` and NinjaVolumeParams frame.z (bit 0 temporal, bit 1 history valid)
    /// and frame.w (step scale) for this frame; zero (per-frame march) with r_hvolTemporal 0.
    pub(in crate::renderer) fn frame_params(&self, view_proj: Mat4, camera: Vec3) -> ([[f32; 4]; 4], [u32; 2]) {
        if !temporal_enabled() {
            return (view_proj.to_cols_array_2d(), [0, 0]);
        }
        let valid = self.last.filter(|&(time, _, eye)| {
            time.elapsed() <= HISTORY_MAX_GAP && eye.distance(camera) <= HISTORY_MAX_JUMP_UNITS
        });
        let previous = valid.map_or(view_proj, |(_, previous, _)| previous);
        (previous.to_cols_array_2d(), [1 | (u32::from(valid.is_some()) << 1), TEMPORAL_STEP_SCALE])
    }

    /// After the march was encoded with this view.
    pub(in crate::renderer) fn encoded(&mut self, view_proj: Mat4, camera: Vec3) {
        self.last = temporal_enabled().then(|| (Instant::now(), view_proj, camera));
    }
}

/// The selected EffectsQuality@3 downsample (UE LightingDownsampleFactor 2).
pub(in crate::renderer) const DOWNSAMPLE: u32 = 2;
pub(in crate::renderer) const STAGE_WGSL: &str = concat!(
    include_str!("ninja_hvol.wgsl"), "\n", include_str!("ninja_hvol_default.wgsl")
);
/// Shared `NinjaVolumeParams` struct and view-ray helpers.
pub(in crate::renderer) const COMMON_WGSL: &str = include_str!("ninja_hvol_common.wgsl");

pub(in crate::renderer) struct Pipeline {
    cache_pipeline: wgpu::ComputePipeline,
    march_pipeline: wgpu::ComputePipeline,
    composite: wgpu::RenderPipeline,
    cache_layout: wgpu::BindGroupLayout,
    march_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    blue_noise: wgpu::TextureView,
    upsample: wgpu::Sampler,
    cache_sampler: wgpu::Sampler,
    cache_size: [u32; 3],
    cache_groups: [u32; 3],
}

pub(in crate::renderer) struct Target {
    size: [u32; 2],
    cache: wgpu::TextureView,
    /// Ping-pong: `current` is written next, the other one is its history.
    radiance: [wgpu::TextureView; 2],
    current: std::cell::Cell<usize>,
    cache_group: wgpu::BindGroup,
    composite_groups: [wgpu::BindGroup; 2],
}

impl Pipeline {
    /// `source` is the complete instance module ending with `STAGE_WGSL`.
    /// `cache_size` is the lighting cache: the voxel resolution over the
    /// lighting downsample at LOD 0.
    pub(in crate::renderer) fn new(
        device: &wgpu::Device,
        lights: &wgpu::BindGroupLayout,
        material: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        blue_noise: wgpu::TextureView,
        source: String,
        cache_size: [u32; 3],
    ) -> Self {
        let cache_groups = cache_size.map(|n| n.div_ceil(4));
        let compute = wgpu::ShaderStages::COMPUTE;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let d2 = wgpu::TextureViewDimension::D2;
        let d3 = wgpu::TextureViewDimension::D3;
        let uniform = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: compute,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<VolumeParams>() as u64),
            },
            count: None,
        };
        let read = |binding, visibility, view_dimension, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let write = |binding, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: VOLUME_FORMAT,
                view_dimension,
            },
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let cache_layout = layout("Ninja HVOL lighting cache", &[uniform, write(3, d3)]);
        let march_layout = layout("Ninja HVOL ray march", &[
            uniform, read(1, compute, d2, false), read(2, compute, d2, false),
            read(4, compute, d3, true), write(5, d2),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: compute,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            // Last frame's radiance/transmittance (temporal instances).
            read(7, compute, d2, true),
        ]);
        let composite_layout = layout("Ninja HVOL composite", &[
            read(0, fragment, d2, true),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: fragment,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ]);
        let upsample = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja HVOL bilinear upsample"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // Trilinear clamp lighting-cache lookups.
        let cache_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja HVOL lighting cache sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ninja HVOL live shading"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let pipeline = |entry, layout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout(entry, &[Some(lights), Some(material), Some(layout)])),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let cache_pipeline = pipeline("hv_build_lighting_cache", &cache_layout);
        let march_pipeline = pipeline("hv_render", &march_layout);
        let apply = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Ninja HVOL scene composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ninja_hvol_composite.wgsl").into()),
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Ninja HVOL scene composite"),
            layout: Some(&pipeline_layout("Ninja HVOL scene composite", &[Some(&composite_layout)])),
            vertex: wgpu::VertexState {
                module: &apply,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &apply,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(volume_composite_target(format))],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        Self {
            cache_pipeline, march_pipeline, composite, cache_layout, march_layout, composite_layout,
            blue_noise, upsample, cache_sampler, cache_size, cache_groups,
        }
    }

    pub(in crate::renderer) fn create_target(&self, device: &wgpu::Device, params: &wgpu::Buffer, viewport: [u32; 2]) -> Target {
        let size = viewport.map(|n| n.div_ceil(DOWNSAMPLE));
        let texture = |label, [width, height, depth_or_array_layers]: [u32; 3], dimension| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension,
                format: VOLUME_FORMAT,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            }).create_view(&Default::default())
        };
        let cache = texture("Ninja HVOL lighting cache", self.cache_size, wgpu::TextureDimension::D3);
        let radiance = [
            texture("Ninja HVOL radiance and transmittance A", [size[0], size[1], 1], wgpu::TextureDimension::D2),
            texture("Ninja HVOL radiance and transmittance B", [size[0], size[1], 1], wgpu::TextureDimension::D2),
        ];
        let cache_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja HVOL lighting cache"),
            layout: &self.cache_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                view_entry(3, &cache),
            ],
        });
        let composite_group = |view: &wgpu::TextureView| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja HVOL composite"),
            layout: &self.composite_layout,
            entries: &[
                view_entry(0, view),
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.upsample) },
            ],
        });
        let composite_groups = [composite_group(&radiance[0]), composite_group(&radiance[1])];
        Target { size, cache, radiance, current: std::cell::Cell::new(0), cache_group, composite_groups }
    }

    pub(in crate::renderer) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        params: &wgpu::Buffer,
        target: &Target,
        lights: &wgpu::BindGroup,
        material: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        scene: &wgpu::TextureView,
    ) {
        let current = target.current.get();
        target.current.set(1 - current);
        let march_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja HVOL ray march"),
            layout: &self.march_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
                view_entry(1, depth),
                view_entry(2, &self.blue_noise),
                view_entry(4, &target.cache),
                view_entry(5, &target.radiance[current]),
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.cache_sampler) },
                view_entry(7, &target.radiance[1 - current]),
            ],
        });
        {
            let [x, y, z] = self.cache_groups;
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Ninja HVOL lighting cache"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.cache_pipeline);
            pass.set_bind_group(0, lights, &[]);
            pass.set_bind_group(1, material, &[]);
            pass.set_bind_group(2, &target.cache_group, &[]);
            pass.dispatch_workgroups(x, y, z);
        }
        {
            let [x, y] = target.size.map(|axis| axis.div_ceil(8));
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Ninja HVOL ray march"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.march_pipeline);
            pass.set_bind_group(0, lights, &[]);
            pass.set_bind_group(1, material, &[]);
            pass.set_bind_group(2, &march_group, &[]);
            pass.dispatch_workgroups(x, y, 1);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Ninja HVOL scene composite"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: scene,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.composite);
        pass.set_bind_group(0, &target.composite_groups[current], &[]);
        pass.draw(0..3, 0..1);
    }
}

fn view_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}
