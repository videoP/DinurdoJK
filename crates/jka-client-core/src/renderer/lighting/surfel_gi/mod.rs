//! Wicked surfel cache kernels and static-world experimental live integration.
//! See LIVE_STATUS.md for scope and limitations.
pub mod live;
pub mod atlas;
pub mod entity_probes;
pub mod material_atlas;
pub mod screen;
pub mod screen_stats;
use crate::renderer::screen_slang::{self, ComputeProgram as Program, SurfelShader};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

pub(in crate::renderer) const CAPACITY: u32 = 100_000;
/// A cache that is allocated but never recorded.
pub(super) const IDLE_CAPACITY: u32 = 64;
pub(in crate::renderer) const RAY_BUDGET: u32 = 100_000;
const TOTAL_CELLS: u32 = 128 * 64 * 128 * 8;
const MOMENTS: u64 = 16;
const MOMENT_TILES: u32 = CAPACITY.isqrt() + 1;
const MOMENT_ATLAS_SIDE: u32 = MOMENT_TILES * 4;
const PACKED_SURFEL_BYTES: u32 = 48;
pub(in crate::renderer) const ATLAS_PAGE_ID_BIT: u64 = 1 << 63;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct Receiver {
    pub position_valid: [f32; 4],
    pub normal: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct Gathered {
    pub irradiance_weight: [f32; 4],
    pub coverage_nearest: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameParams {
    camera_scale: [f32; 4],
    projection: [f32; 4],
    counts: [u32; 4],
    screen: [u32; 4],
}
const _: () = {
    assert!(std::mem::size_of::<Receiver>() == 32);
    assert!(std::mem::size_of::<Gathered>() == 32);
    assert!(std::mem::size_of::<FrameParams>() == 64);
};

/// Explicit frame parameters. `length_scale` converts upstream Wicked world
/// lengths into JKA world units; no engine-wide conversion is assumed here.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct FrameInput {
    pub camera: [f32; 3],
    pub length_scale: f32,
    pub projection_y: f32,
    pub screen_size: [u32; 2],
    /// Slot capacity; compacted live count is GPU-owned.
    pub alive_count: u32,
    pub frame_index: u32,
    pub ray_budget: u32,
}
/// Immutable per-dispatch parameters avoid queue.write_buffer aliasing when
/// several passes or frames are encoded before one queue submission.
pub(in crate::renderer) struct Frame {
    params: FrameParams,
    uniform: wgpu::Buffer,
}

pub(in crate::renderer) struct Core {
    surfels: wgpu::Buffer,
    pub alive: wgpu::Buffer,
    pub states: wgpu::Buffer,
    pub rays: wgpu::Buffer,
    pub counters: wgpu::Buffer,
    pub trace_args: wgpu::Buffer,
    dead: wgpu::Buffer,
    pool: wgpu::Buffer,
    attachments: wgpu::Buffer,
    prepare_pool: wgpu::ComputePipeline,
    update_pool: wgpu::ComputePipeline,
    pub grid: wgpu::Buffer,
    pub cell_ids: wgpu::Buffer,
    moments: Moments,
    previous_sh: wgpu::Buffer,
    variance: wgpu::Buffer,
    count_grid: wgpu::ComputePipeline,
    grid_offsets: wgpu::ComputePipeline,
    bin_grid: wgpu::ComputePipeline,
    schedule: wgpu::ComputePipeline,
    prepare_trace_args: wgpu::ComputePipeline,
    snapshot_radiance: wgpu::ComputePipeline,
    integrate: wgpu::ComputePipeline,
    capacity: u32,
    max_rays: u32,
    dispatch_limit: u32,
    pub bytes: u64,
}

enum Moments {
    Atlas(wgpu::TextureView, wgpu::Sampler),
    Buffer(wgpu::Buffer),
}

impl Moments {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
    const USAGE: wgpu::TextureUsages =
        wgpu::TextureUsages::TEXTURE_BINDING.union(wgpu::TextureUsages::STORAGE_BINDING);

    fn supports_atlas(device: &wgpu::Device, adapter: &wgpu::Adapter) -> bool {
        let features = adapter.get_texture_format_features(Self::FORMAT);
        device
            .features()
            .contains(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)
            && features.allowed_usages.contains(Self::USAGE)
            && features.flags.contains(
                wgpu::TextureFormatFeatureFlags::FILTERABLE
                    | wgpu::TextureFormatFeatureFlags::STORAGE_READ_WRITE,
            )
            && device.limits().max_texture_dimension_2d >= MOMENT_ATLAS_SIDE
            && device.limits().max_bindings_per_bind_group >= 32
    }

    fn new(device: &wgpu::Device, atlas: bool, bytes: u64) -> Self {
        if !atlas {
            return Self::Buffer(storage(device, "Surfel packed depth moments", bytes));
        }
        let view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("Wicked RG16F surfel depth moments"),
                size: wgpu::Extent3d {
                    width: MOMENT_ATLAS_SIDE,
                    height: MOMENT_ATLAS_SIDE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: Self::FORMAT,
                usage: Self::USAGE,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Wicked surfel bilinear depth moments"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self::Atlas(view, sampler)
    }

    fn shader_source(atlas: bool) -> String {
        let mut source =
            concat!(include_str!("core.wgsl"), include_str!("packing.wgsl")).to_owned();
        if atlas {
            use std::fmt::Write as _;
            writeln!(source, "const MOMENT_TILES: u32 = {MOMENT_TILES}u;").unwrap();
            source.push_str(include_str!("moments_atlas.wgsl"));
        } else {
            source.push_str(include_str!("moments_buffer.wgsl"));
        }
        source
    }

    fn sampled(&self) -> impl Iterator<Item = wgpu::BindGroupEntry<'_>> {
        match self {
            Self::Atlas(view, sampler) => [
                Some(image(9, view)),
                Some(wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::Sampler(sampler),
                }),
            ],
            Self::Buffer(buffer) => [Some(binding(9, buffer)), None],
        }
        .into_iter()
        .flatten()
    }

    fn storage(&self) -> wgpu::BindGroupEntry<'_> {
        match self {
            Self::Atlas(view, _) => image(31, view),
            Self::Buffer(buffer) => binding(9, buffer),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Atlas(..) => "RG16Float atlas",
            Self::Buffer(_) => "packed half2 buffer",
        }
    }
}

fn binding(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

fn image(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

fn storage(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn uniform(device: &wgpu::Device, params: &FrameParams) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Surfel frame params"),
        contents: bytemuck::bytes_of(params),
        usage: wgpu::BufferUsages::UNIFORM,
    })
}
fn pipeline(device: &wgpu::Device, program: &Program, name: &str) -> wgpu::ComputePipeline {
    program.pipeline(device, name)
}
fn dispatch(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    pipe: &wgpu::ComputePipeline,
    buffers: &[(u32, &wgpu::Buffer)],
    groups: [u32; 2],
) {
    if groups[0] == 0 || groups[1] == 0 {
        return;
    }
    let entries: Vec<_> = buffers
        .iter()
        .map(|&(slot, buffer)| binding(slot, buffer))
        .collect();
    dispatch_entries(device, encoder, pipe, &entries, groups);
}

fn dispatch_entries(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    pipe: &wgpu::ComputePipeline,
    entries: &[wgpu::BindGroupEntry<'_>],
    groups: [u32; 2],
) {
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Surfel cache pass"),
        layout: &pipe.get_bind_group_layout(0),
        entries,
    });
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("Wicked surfel cache"),
        timestamp_writes: None,
    });
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, &bind, &[]);
    pass.dispatch_workgroups(groups[0], groups[1], 1);
}

impl Core {
    /// The full upstream grid is retained even at a reduced surfel capacity.
    /// No renderer feature should call this when disabled.
    pub(in crate::renderer) fn new(
        device: &wgpu::Device,
        atlas: bool,
        source: &str,
        capacity: u32,
        max_rays: u32,
        max_bytes: u64,
    ) -> Result<Self, &'static str> {
        if capacity == 0 || capacity > CAPACITY || max_rays == 0 || max_rays > RAY_BUDGET {
            return Err("invalid Wicked surfel capacity/ray budget");
        }
        let n = u64::from(capacity);
        let moment_bytes = if atlas {
            u64::from(MOMENT_ATLAS_SIDE).pow(2) * 4
        } else {
            n * MOMENTS * 4
        };
        let sizes = [
            n * u64::from(PACKED_SURFEL_BYTES),
            n * 4,
            n * 12,
            u64::from(max_rays) * 16,
            16,
            // An idle cache is bound by nothing (live.rs, precomputed transport).
            if capacity == IDLE_CAPACITY { 8 } else { u64::from(TOTAL_CELLS) * 8 },
            n * 27 * 4,
            n * 24,
            n * MOMENTS * 16,
            24,
            n * 4,
            16,
            n * 16,
        ];
        let [
            surfels,
            alive,
            states,
            rays,
            counters,
            grid,
            cell_ids,
            previous_sh,
            variance,
            trace_args,
            dead,
            pool,
            attachments,
        ] = sizes;
        let bytes = sizes.iter().sum::<u64>() + moment_bytes;
        let limits = device.limits();
        let storage_limit = limits
            .max_buffer_size
            .min(u64::from(limits.max_storage_buffer_binding_size));
        if bytes > max_bytes
            || sizes.iter().any(|&size| size > storage_limit)
            || (!atlas && moment_bytes > storage_limit)
        {
            return Err("Wicked surfel cache exceeds budget or storage binding limits");
        }
        let dispatch_limit = limits.max_compute_workgroups_per_dimension;
        if limits.max_storage_buffers_per_shader_stage < 10
            || limits.max_bindings_per_bind_group < 19
            || limits.max_compute_invocations_per_workgroup < 256
            || limits.max_compute_workgroup_size_x < 256
            || limits.max_compute_workgroup_size_y < 4
            || dispatch_limit < TOTAL_CELLS.div_ceil(256)
        {
            return Err("Wicked surfel cache needs larger compute/binding limits");
        }
        let shader = screen_slang::surfel_program(device, "Wicked surfel cache core", SurfelShader::Core, source.to_owned());
        Ok(Self {
            surfels: storage(device, "Wicked packed surfels", surfels),
            alive: storage(device, "Surfel live IDs", alive),
            states: storage(device, "Surfel state", states),
            rays: storage(device, "Surfel packed rays", rays),
            counters: storage(device, "Surfel allocation counters", counters),
            grid: storage(device, "Surfel cascaded grid", grid),
            trace_args: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Surfel indirect ray dispatch"),
                size: trace_args,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::INDIRECT
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            dead: storage(device, "Surfel dead IDs", dead),
            pool: storage(device, "Surfel pool counters", pool),
            attachments: storage(device, "Surfel triangle attachments", attachments),
            prepare_pool: pipeline(device, &shader, "prepare_pool"),
            update_pool: pipeline(device, &shader, "update_pool"),
            cell_ids: storage(device, "Surfel cell IDs", cell_ids),
            moments: Moments::new(device, atlas, moment_bytes),
            previous_sh: storage(device, "Surfel previous packed SH", previous_sh),
            variance: storage(device, "Surfel packed variance", variance),
            count_grid: pipeline(device, &shader, "count_grid"),
            grid_offsets: pipeline(device, &shader, "grid_offsets"),
            bin_grid: pipeline(device, &shader, "bin_grid"),
            schedule: pipeline(device, &shader, "schedule_rays"),
            prepare_trace_args: pipeline(device, &shader, "prepare_trace_args"),
            snapshot_radiance: pipeline(device, &shader, "snapshot_radiance"),
            integrate: pipeline(device, &shader, "integrate"),
            capacity,
            max_rays,
            dispatch_limit,
            bytes,
        })
    }

    /// GPU compacted live IDs are rebuilt by record_pool before dispatch.
    pub(in crate::renderer) fn frame(
        &self,
        device: &wgpu::Device,
        input: FrameInput,
    ) -> Result<Frame, &'static str> {
        if !input.camera.iter().all(|v| v.is_finite())
            || !input.length_scale.is_finite()
            || input.length_scale <= 0.0
            || !input.projection_y.is_finite()
            || input.projection_y <= 0.0
            || input.screen_size.contains(&0)
            || input.alive_count > self.capacity
            || input.ray_budget > self.max_rays
        {
            return Err("invalid Wicked surfel frame inputs");
        }
        let [width, height] = input.screen_size;
        let params = FrameParams {
            camera_scale: [
                input.camera[0],
                input.camera[1],
                input.camera[2],
                input.length_scale,
            ],
            projection: [input.projection_y, height as f32, 0.0, 0.0],
            counts: [
                input.alive_count,
                input.frame_index,
                input.ray_budget,
                self.dispatch_limit.min(input.alive_count.max(1)),
            ],
            screen: [width, height, width.div_ceil(2), height.div_ceil(2)],
        };
        Ok(Frame {
            uniform: uniform(device, &params),
            params,
        })
    }

    fn reset(&self, encoder: &mut wgpu::CommandEncoder) {
        for b in [&self.surfels, &self.states, &self.counters, &self.pool] {
            encoder.clear_buffer(b, 0, None);
        }
    }

    fn record_pool(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        dispatch(
            device,
            encoder,
            &self.prepare_pool,
            &[(5, &self.counters), (16, &self.pool)],
            [1, 1],
        );
        dispatch(
            device,
            encoder,
            &self.update_pool,
            &[
                (0, &frame.uniform),
                (1, &self.surfels),
                (2, &self.alive),
                (5, &self.counters),
                (6, &self.states),
                (15, &self.dead),
                (16, &self.pool),
            ],
            [self.capacity.div_ceil(64), 1],
        );
    }

    /// Clear -> count -> atomic offsets -> bin, in separate WGPU compute passes.
    /// Geometry and live list must remain immutable through all three passes.
    pub(in crate::renderer) fn record_grid(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        encoder.clear_buffer(&self.grid, 0, None);
        encoder.clear_buffer(&self.counters, 0, Some(4));
        let groups = [frame.params.counts[0].div_ceil(32), 1];
        dispatch(
            device,
            encoder,
            &self.count_grid,
            &[
                (0, &frame.uniform),
                (1, &self.surfels),
                (2, &self.alive),
                (3, &self.grid),
                (5, &self.counters),
            ],
            groups,
        );
        dispatch(
            device,
            encoder,
            &self.grid_offsets,
            &[(3, &self.grid), (5, &self.counters)],
            [TOTAL_CELLS.div_ceil(256), 1],
        );
        dispatch(
            device,
            encoder,
            &self.bin_grid,
            &[
                (0, &frame.uniform),
                (1, &self.surfels),
                (2, &self.alive),
                (3, &self.grid),
                (4, &self.cell_ids),
                (5, &self.counters),
            ],
            groups,
        );
    }

    /// Initializes ray slots and per-surfel ranges. The live ray shader must then
    /// write every allocated ray's direction/depth/radiance before integrate.
    /// `trace_args` is produced on the GPU: dispatch_workgroups_indirect at 0
    /// with a 32-thread ray kernel. Clamp its tail to the budget/counter.
    pub(in crate::renderer) fn record_schedule(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        encoder.clear_buffer(&self.counters, 4, Some(4));
        dispatch(
            device,
            encoder,
            &self.schedule,
            &[
                (0, &frame.uniform),
                (1, &self.surfels),
                (2, &self.alive),
                (5, &self.counters),
                (6, &self.states),
                (7, &self.rays),
            ],
            [frame.params.counts[0].div_ceil(32), 1],
        );
        dispatch(
            device,
            encoder,
            &self.prepare_trace_args,
            &[
                (0, &frame.uniform),
                (5, &self.counters),
                (14, &self.trace_args),
            ],
            [1, 1],
        );
    }

    /// Snapshot SH before integration, so newborn seeds are always from the
    /// previous cache rather than racing neighboring workgroups' new writes.
    /// Call only after all scheduled rays have been traced and sanitized.
    pub(in crate::renderer) fn record_integrate(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        if frame.params.counts[0] == 0 {
            return;
        }
        let count = frame.params.counts[0];
        dispatch(
            device,
            encoder,
            &self.snapshot_radiance,
            &[
                (0, &frame.uniform),
                (1, &self.surfels),
                (2, &self.alive),
                (5, &self.counters),
                (10, &self.previous_sh),
            ],
            [count.div_ceil(64), 1],
        );
        let entries = [
            binding(0, &frame.uniform),
            binding(1, &self.surfels),
            binding(2, &self.alive),
            binding(3, &self.grid),
            binding(4, &self.cell_ids),
            binding(5, &self.counters),
            binding(6, &self.states),
            binding(7, &self.rays),
            binding(8, &self.variance),
            binding(10, &self.previous_sh),
            self.moments.storage(),
        ];
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Surfel integrate"),
            layout: &self.integrate.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Wicked surfel integrate"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.integrate);
        pass.set_bind_group(0, &bind, &[]);
        // Live surfel workgroups, written by prepare_trace_args after the ray args.
        pass.dispatch_workgroups_indirect(&self.trace_args, 12);
    }
}
