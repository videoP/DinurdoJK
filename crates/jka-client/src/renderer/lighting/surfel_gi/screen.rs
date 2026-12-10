use super::{
    Core, Frame, PACKED_SURFEL_BYTES, Program, binding, dispatch_entries, image, pipeline,
    screen_stats, storage,
};
use crate::renderer::screen_slang::SurfelShader;
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

const ATROUS_STRIDES: [u32; 3] = [1, 2, 4];
// 128 packed surfels and indices, plus six vote words.
const COVERAGE_SHARED_BYTES: u32 = 128 * (PACKED_SURFEL_BYTES + 4) + 6 * 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ScreenParams {
    previous_view_projection: [[f32; 4]; 4],
    current_depth_row: [f32; 4],
    scale: [f32; 4],
    controls: [u32; 4],
}

pub(super) struct Screen {
    pub(super) coverage: wgpu::Buffer,
    history: [wgpu::TextureView; 2],
    history_depth: wgpu::Buffer,
    history_sampler: wgpu::Sampler,
    scratch: [wgpu::TextureView; 2],
    guides: wgpu::Buffer,
    gather: wgpu::ComputePipeline,
    denoise: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    strides: [wgpu::Buffer; ATROUS_STRIDES.len()],
    previous_view_projection: Option<Mat4>,
    coverage_shader: Program,
    stats_pipeline: Option<wgpu::ComputePipeline>,
    stats_capture: Option<screen_stats::Capture>,
    pub(super) bytes: u64,
}

pub(super) enum Output<'a> {
    Raw(&'a wgpu::Buffer),
    Shaded(&'a wgpu::TextureView, &'a wgpu::TextureView),
}

impl Screen {
    pub(super) fn new(
        device: &wgpu::Device,
        adapter: &wgpu::Adapter,
        core_source: &str,
        size: [u32; 2],
        shaded: bool,
    ) -> Result<Self, String> {
        let limits = device.limits();
        let binding_limit = if shaded { 30 } else { 28 };
        if limits.max_bindings_per_bind_group < binding_limit
            || limits.max_compute_workgroup_size_y < 16
            || limits.max_compute_workgroup_storage_size < COVERAGE_SHARED_BYTES
        {
            return Err("Wicked coverage needs 16x16 workgroups and shared surfel storage".into());
        }
        let [width, height] = size.map(u64::from);
        let half_bytes = width.div_ceil(2) * height.div_ceil(2) * 16;
        let depth_bytes = width * height * 4;
        let texture_usage =
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING;
        let packed = wgpu::TextureFormat::Rg11b10Ufloat;
        let features = adapter.get_texture_format_features(packed);
        let use_packed = device
            .features()
            .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
            && features.allowed_usages.contains(texture_usage)
            && features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
        let format = if use_packed {
            packed
        } else {
            wgpu::TextureFormat::Rgba16Float
        };
        let coverage_source = include_str!("screen.wgsl");
        let mut source = core_source.to_owned();
        if use_packed {
            source.push_str(coverage_source);
        } else {
            source.push_str(&coverage_source.replace("rg11b10ufloat", "rgba16float"));
        }
        let shader = crate::renderer::screen_slang::surfel_program(device, "Wicked surfel coverage and denoise", SurfelShader::Screen, source);
        let image_extent = wgpu::Extent3d {
            width: size[0].div_ceil(2),
            height: size[1].div_ceil(2),
            depth_or_array_layers: 1,
        };
        let create_image = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: image_extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: texture_usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let strides = ATROUS_STRIDES.map(|stride| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Wicked a-trous tap stride"),
                contents: bytemuck::bytes_of(&[stride, 0, 0, 0]),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        });
        Ok(Self {
            coverage: storage(device, "Wicked surfel coverage", half_bytes),
            history: std::array::from_fn(|_| create_image("Wicked GI history")),
            history_depth: storage(device, "Wicked GI previous linear depth", depth_bytes),
            history_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Wicked GI history linear clamp"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            scratch: std::array::from_fn(|_| create_image("Wicked GI denoise")),
            guides: storage(device, "Wicked half-resolution geometry guides", half_bytes),
            gather: pipeline(device, &shader, "gather_receivers"),
            denoise: pipeline(device, &shader, "denoise"),
            resolve: pipeline(
                device,
                &shader,
                if shaded {
                    "resolve_forward"
                } else {
                    "resolve_irradiance"
                },
            ),
            strides,
            previous_view_projection: None,
            coverage_shader: shader,
            stats_pipeline: None,
            stats_capture: None,
            bytes: half_bytes * (if use_packed { 3 } else { 4 }) + depth_bytes,
        })
    }

    pub(super) fn reset(&mut self) {
        self.previous_view_projection = None;
        if self.stats_capture.take().is_some() {
            eprintln!(
                "[SurfelStats] Coverage changed during capture. Run surfel_stats again at the new view."
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
        core: &Core,
        receivers: &wgpu::Buffer,
        output: Output<'_>,
        view_projection: Mat4,
        upstream_units_per_map_unit: f32,
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool),
    ) {
        let [width, height, half_width, half_height] = frame.params.screen;
        let groups = [half_width.div_ceil(16), half_height.div_ceil(16)];
        if crate::renderer::take_surfel_stats_request() && self.stats_capture.is_none() {
            let limits = device.limits();
            if limits.max_bindings_per_bind_group < 31
                || limits.max_compute_workgroup_storage_size < COVERAGE_SHARED_BYTES + 10 * 4
            {
                eprintln!("[SurfelStats] Coverage diagnostics exceed device compute limits.");
            } else {
                self.stats_pipeline.get_or_insert_with(|| {
                    pipeline(device, &self.coverage_shader, "inspect_coverage")
                });
                self.stats_capture = Some(screen_stats::Capture::new(device, groups));
            }
        }
        let depth_row = view_projection.transpose().w_axis * upstream_units_per_map_unit;
        let params = ScreenParams {
            previous_view_projection: self
                .previous_view_projection
                .unwrap_or(view_projection)
                .to_cols_array_2d(),
            current_depth_row: depth_row.to_array(),
            scale: [upstream_units_per_map_unit, 0.0, 0.0, 0.0],
            controls: [
                u32::from(self.previous_view_projection.is_some()),
                u32::from(
                    matches!(output, Output::Raw(_)) || crate::renderer::surfel_force_refresh(),
                ),
                self.stats_capture
                    .as_ref()
                    .map_or(0, |capture| capture.frame),
                0,
            ],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Wicked surfel screen history parameters"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let history_index = (frame.params.counts[1] & 1) as usize;
        let current = &self.history[history_index];
        let mut coverage_bindings = Vec::from([
            binding(0, &frame.uniform),
            binding(1, &core.surfels),
            binding(3, &core.grid),
            binding(4, &core.cell_ids),
            binding(6, &core.states),
            binding(12, receivers),
            binding(13, &self.coverage),
            image(19, &self.history[history_index ^ 1]),
            image(20, current),
            binding(21, &self.history_depth),
            binding(22, &uniform),
            binding(26, &self.guides),
            wgpu::BindGroupEntry {
                binding: 27,
                resource: wgpu::BindingResource::Sampler(&self.history_sampler),
            },
        ]);
        coverage_bindings.extend(core.moments.sampled());
        let gather = match (&self.stats_capture, &self.stats_pipeline) {
            (Some(capture), Some(pipeline)) => {
                coverage_bindings.push(binding(30, &capture.buffer));
                pipeline
            }
            _ => &self.gather,
        };
        timer(encoder, 4, false);
        dispatch_entries(device, encoder, gather, &coverage_bindings, groups);
        timer(encoder, 4, true);
        if self
            .stats_capture
            .as_mut()
            .is_some_and(|capture| capture.advance(device, encoder))
        {
            self.stats_capture = None;
        }

        // Only the unfiltered coverage is reprojected next frame.
        timer(encoder, 5, false);
        let mut filtered = current;
        for (pass, stride) in self.strides.iter().enumerate() {
            let destination = &self.scratch[pass & 1];
            dispatch_entries(
                device,
                encoder,
                &self.denoise,
                &[
                    binding(0, &frame.uniform),
                    image(23, filtered),
                    image(24, destination),
                    binding(25, stride),
                    binding(26, &self.guides),
                ],
                [half_width.div_ceil(8), half_height.div_ceil(8)],
            );
            filtered = destination;
        }
        timer(encoder, 5, true);

        let mut bindings = Vec::from([
            binding(0, &frame.uniform),
            binding(1, &core.surfels),
            binding(3, &core.grid),
            binding(4, &core.cell_ids),
            binding(6, &core.states),
            binding(12, receivers),
            binding(21, &self.history_depth),
            binding(22, &uniform),
            image(23, filtered),
        ]);
        bindings.extend(core.moments.sampled());
        match output {
            Output::Raw(out) => bindings.push(binding(18, out)),
            Output::Shaded(light, receiver) => {
                bindings.extend([image(28, light), image(29, receiver)])
            }
        }
        timer(encoder, 6, false);
        dispatch_entries(
            device,
            encoder,
            &self.resolve,
            &bindings,
            [width.div_ceil(8), height.div_ceil(8)],
        );
        timer(encoder, 6, true);
        self.previous_view_projection = Some(view_projection);
    }
}
