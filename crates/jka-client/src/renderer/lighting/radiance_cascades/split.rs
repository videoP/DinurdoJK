//! Split Radiance Cascades (Chandra, arXiv 2607.20384): world-space sparse
//! hashed probe cascades fed by one full-length ray per receiver pixel.
//! Port of chandra src/main.rs (split path), algorithm/{rc,trace,splat}.rs,
//! cache.rs and table.rs; copied with the author's permission. The WGSL is in
//! split_cache.wgsl, split_bindings.wgsl, split_kernels.wgsl (cache upkeep,
//! merge, irradiance) and split_trace.wgsl (rays; compiled with trace.wgsl).
//! Differences from upstream: GPU indirect sizes instead of reading the
//! probe counts back each frame, deposits fused into the tracing kernel,
//! workgroup memory instead of warp operations, valid flags instead of NaN,
//! probe_quality counted in the merge from per-direction weights instead of
//! one contended atomic per deposit, zero deposit components skipped,
//! sample_secondary read from the irradiance atlas (same sums, bilinear).
//! Measured at 1440p on an RTX 3060 (render_lab): those three took the
//! multi-bounce frame from 20 to 31 FPS and single bounce from 53 to 72.
use crate::renderer::screen_slang::{RcShader, rc_program};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SplitParams {
    view_pos: [f32; 4],
    screen: [u32; 2], cascade: u32, tick: u32,
    log2_probes: u32, num_cascades: u32, entry_capacity: u32, total_probes: u32,
    base_grid_size: f32, base_radius: f32, blending_log2: f32, c0_len: f32,
    length_scale: f32, quality_decay: f32, min_direction_weight: f32, normal_bias: f32,
    max_lifetime: u32, secondary_lifetime: u32, flags: u32, cm1_len: f32,
}
const SLOT: u64 = 256;
const MAX_CASCADES: u32 = 8;
/// Chandra RcConfig default base_grid_size 10 and base_radius 1200 are in
/// the units of its (centimetre-scale) scenes; map units are inches.
pub(in crate::renderer) const DEFAULT_GRID: f32 = 10.0 / 2.54;
const BASE_RADIUS_PER_GRID: f32 = 1200.0 / 10.0;

#[derive(Clone, Copy)]
pub(in crate::renderer) struct SplitConfig {
    pub screen: [u32; 2],
    /// base_probes = 1 << log2_probes (RcConfig::base_probes).
    pub log2_probes: u32,
    pub base_grid_size: f32,
    pub cascades: u32,
}

/// One ray-tracing dispatch; the caller binds the scene as group 0.
pub(in crate::renderer) struct SplitTrace<'a> {
    pub pipeline: &'a wgpu::ComputePipeline,
    pub split_group: &'a wgpu::BindGroup,
    /// Whether the pipeline reads the receivers (group 0 binding 18).
    pub receivers: bool,
    pub workgroups: [u32; 3],
}

struct Kernels {
    reset_state: wgpu::ComputePipeline, clear_entries: wgpu::ComputePipeline,
    build_freelists: wgpu::ComputePipeline, finish_freelists: wgpu::ComputePipeline,
    reset_rays: wgpu::ComputePipeline,
    init_probes_base: wgpu::ComputePipeline, init_probes_secondary: wgpu::ComputePipeline, init_probes: wgpu::ComputePipeline,
    set_lifetime_base: wgpu::ComputePipeline, set_lifetime_secondary: wgpu::ComputePipeline, set_lifetime: wgpu::ComputePipeline,
    compute_ray_count_base: wgpu::ComputePipeline, compute_ray_count: wgpu::ComputePipeline,
    compute_ray_offset_last: wgpu::ComputePipeline, compute_ray_offset: wgpu::ComputePipeline,
    merge_cache: wgpu::ComputePipeline, calculate_irradiance: wgpu::ComputePipeline, shade: wgpu::ComputePipeline,
}

pub(in crate::renderer) struct Split {
    cfg: SplitConfig,
    total_probes: u32,
    entry_capacity: u32,
    layout: wgpu::BindGroupLayout,
    kernels: Kernels,
    rays: wgpu::ComputePipeline,
    secondary_rays: wgpu::ComputePipeline,
    /// Group bindings 1..=14 of split_bindings.wgsl, in order.
    storage: Vec<wgpu::Buffer>,
    args: wgpu::Buffer,
    output: wgpu::Buffer,
    weight_base: wgpu::Buffer,
    group_args: wgpu::BindGroup,
    group_store: wgpu::BindGroup,
    group_shade: wgpu::BindGroup,
    atlas_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    tick: u32,
    initialized: bool,
    hits_valid: bool,
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, count: None,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None } }
}
fn flat(n: u32) -> [u32; 3] {
    let groups = n.div_ceil(64).max(1);
    let x = groups.min(32768);
    [x, groups.div_ceil(x), 1]
}

impl Split {
    pub(in crate::renderer) fn new(device: &wgpu::Device, cfg: SplitConfig) -> Result<Self, String> {
        let needed = wgpu::Features::SHADER_INT64 | wgpu::Features::SHADER_INT64_ATOMIC_ALL_OPS
            | wgpu::Features::SHADER_FLOAT32_ATOMIC | wgpu::Features::EXPERIMENTAL_RAY_QUERY;
        if !device.features().contains(needed) {
            return Err("Split RC needs 64-bit atomics, float atomics and ray queries (Vulkan)".into());
        }
        if !(10..=20).contains(&cfg.log2_probes) || !(2..=MAX_CASCADES).contains(&cfg.cascades)
            || cfg.log2_probes < 2 * (cfg.cascades - 1) || !(cfg.base_grid_size.is_finite() && cfg.base_grid_size > 0.0) {
            return Err("Split RC invalid configuration".into());
        }
        let probes = 1u64 << cfg.log2_probes;
        let total_probes: u64 = (0..cfg.cascades).map(|c| probes >> (2 * c)).sum();
        let entry_capacity = probes * 4;
        let directions = probes * 32 * u64::from(cfg.cascades);
        let pixels = u64::from(cfg.screen[0]) * u64::from(cfg.screen[1]);
        let sizes = [entry_capacity * u64::from(cfg.cascades) * 16, total_probes * 4, total_probes * 8, 64 * 4,
            directions * 16, directions * 4, directions / 4 * 16, probes * 32 * 16,
            total_probes * 4, total_probes * 4, total_probes * 4, total_probes * 4, probes * 4, pixels.max(1) * 16];
        let limits = device.limits();
        let max_binding = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
        if sizes.iter().chain([&(pixels * 16)]).any(|s| *s > max_binding) {
            return Err(format!("Split RC buffer exceeds the storage binding limit ({max_binding} bytes); lower r_rcSplitProbes"));
        }
        let x_size = 1u32 << (cfg.log2_probes / 2);
        let y_size = (1u32 << cfg.log2_probes).div_ceil(x_size);
        if x_size * 8 > limits.max_texture_dimension_2d || y_size * 8 > limits.max_texture_dimension_2d {
            return Err("Split RC irradiance atlas exceeds the texture limit".into());
        }
        let total_bytes: u64 = sizes.iter().sum::<u64>() + directions * 4 + pixels * 16 + u64::from(x_size * 8) * u64::from(y_size * 8) * 8;
        eprintln!("[RC] split cache: {} base probes, {} cascades, grid {:.2} units, {:.0} MiB",
            probes, cfg.cascades, cfg.base_grid_size, total_bytes as f64 / 1048576.0);

        let labels = ["entries", "freelist", "data key", "state", "weighted fluence", "weights", "radiance",
            "base radiance", "probe quality", "probe lifetime", "ray count", "ray offset", "base ray index", "traced hits"];
        let storage: Vec<wgpu::Buffer> = labels.iter().zip(sizes).enumerate().map(|(i, (label, size))| {
            if i == 2 {
                // data_key starts INVALID_KEY (u64::MAX) everywhere.
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("RC split data key"),
                    contents: &vec![0xffu8; size as usize], usage: wgpu::BufferUsages::STORAGE })
            } else {
                device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size,
                    usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false })
            }
        }).collect();
        let args = device.create_buffer(&wgpu::BufferDescriptor { label: Some("RC split indirect sizes"),
            size: u64::from(cfg.cascades + 1) * 12, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT, mapped_at_creation: false });
        let weight_base = device.create_buffer(&wgpu::BufferDescriptor { label: Some("RC split weight base"),
            size: directions * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let output = device.create_buffer(&wgpu::BufferDescriptor { label: Some("RC split irradiance"),
            size: pixels.max(1) * 16, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let atlas = device.create_texture(&wgpu::TextureDescriptor { label: Some("RC split irradiance atlas"),
            size: wgpu::Extent3d { width: x_size * 8, height: y_size * 8, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let atlas_view = atlas.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("RC split irradiance"),
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });

        let mut entries = vec![wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::COMPUTE, count: None,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<SplitParams>() as u64) } }];
        entries.extend((1..=14).map(|b| storage_entry(b, false)));
        entries.push(storage_entry(15, true));
        entries.push(storage_entry(17, false));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("RC split cache"), entries: &entries });
        let layout_args = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("RC split args"),
            entries: &[storage_entry(0, false)] });
        let layout_store = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("RC split atlas store"),
            entries: &[wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::COMPUTE, count: None,
                ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 } }] });
        let layout_shade = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("RC split shade"),
            entries: &[wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::COMPUTE, count: None,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false } },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::COMPUTE, count: None,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering) },
                storage_entry(4, false)] });
        let group_args = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RC split args"), layout: &layout_args,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: args.as_entire_binding() }] });
        let group_store = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RC split atlas store"), layout: &layout_store,
            entries: &[wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas_view) }] });
        let group_shade = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RC split shade"), layout: &layout_shade,
            entries: &[wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&atlas_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 4, resource: output.as_entire_binding() }] });

        let source = format!("{}{}{}", include_str!("split_cache.wgsl"),
            include_str!("split_bindings.wgsl").replace("SPLIT_GROUP", "0"), include_str!("split_kernels.wgsl"));
        let module = rc_program(device, "RC split cache kernels", RcShader::SplitKernels, source);
        let pipeline_layout = |extra: Option<&wgpu::BindGroupLayout>| {
            let mut groups = vec![Some(&layout)];
            if extra.is_some() { groups.push(extra); }
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("RC split"), bind_group_layouts: &groups, immediate_size: 0 })
        };
        let plain = pipeline_layout(None);
        let with_args = pipeline_layout(Some(&layout_args));
        let with_store = pipeline_layout(Some(&layout_store));
        let with_shade = pipeline_layout(Some(&layout_shade));
        // The bindings of `layout`, then of the one extra group, for the native stages.
        const CACHE: &[u32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17];
        let kernel = |layout: &wgpu::PipelineLayout, entry: &str| {
            let groups: &[&[u32]] = match entry {
                "finish_freelists" => &[CACHE, &[0]],
                "calculate_irradiance" => &[CACHE, &[1]],
                "shade" => &[CACHE, &[2, 3, 4]],
                _ => &[CACHE],
            };
            let workgroup = match entry {
                "reset_state" | "finish_freelists" => 1,
                "merge_cache" => 32,
                _ => 64,
            };
            module.pipeline_with(device, layout, groups, (workgroup, 1, 1), entry)
        };
        let kernels = Kernels {
            reset_state: kernel(&plain, "reset_state"), clear_entries: kernel(&plain, "clear_entries"),
            build_freelists: kernel(&plain, "build_freelists"), finish_freelists: kernel(&with_args, "finish_freelists"),
            reset_rays: kernel(&plain, "reset_rays"),
            init_probes_base: kernel(&plain, "init_probes_base"), init_probes_secondary: kernel(&plain, "init_probes_secondary"),
            init_probes: kernel(&plain, "init_probes"),
            set_lifetime_base: kernel(&plain, "set_lifetime_base"), set_lifetime_secondary: kernel(&plain, "set_lifetime_secondary"),
            set_lifetime: kernel(&plain, "set_lifetime"),
            compute_ray_count_base: kernel(&plain, "compute_ray_count_base"), compute_ray_count: kernel(&plain, "compute_ray_count"),
            compute_ray_offset_last: kernel(&plain, "compute_ray_offset_last"), compute_ray_offset: kernel(&plain, "compute_ray_offset"),
            merge_cache: kernel(&plain, "merge_cache"), calculate_irradiance: kernel(&with_store, "calculate_irradiance"),
            shade: kernel(&with_shade, "shade"),
        };
        let trace_module = super::trace::split_module(device)?;
        let rays = super::pipeline(device, &trace_module, "split_compute_rays");
        let secondary_rays = super::pipeline(device, &trace_module, "split_compute_secondary_rays");
        Ok(Self { cfg, total_probes: total_probes as u32, entry_capacity: entry_capacity as u32, layout, kernels, rays, secondary_rays,
            storage, args, output, weight_base, group_args, group_store, group_shade, atlas_view, sampler, tick: 0, initialized: false, hits_valid: false })
    }

    fn params(&self, view_pos: [f32; 3], cascade: u32) -> SplitParams {
        let angular = 4.0f32; // base_angular_resolution
        SplitParams {
            view_pos: [view_pos[0], view_pos[1], view_pos[2], 0.0],
            screen: self.cfg.screen, cascade, tick: self.tick,
            log2_probes: self.cfg.log2_probes, num_cascades: self.cfg.cascades,
            entry_capacity: self.entry_capacity, total_probes: self.total_probes,
            base_grid_size: self.cfg.base_grid_size, base_radius: self.cfg.base_grid_size * BASE_RADIUS_PER_GRID,
            blending_log2: 1.1f32.log2(),
            // main.rs c0_len mode 0, inv_arc_size_accurate: ray-end spacing
            // equals probe spacing for 2 * res^2 directions.
            c0_len: (2.0 * angular * angular / (4.0 * std::f32::consts::PI)).sqrt(),
            length_scale: 4.0, quality_decay: 0.97, min_direction_weight: 2.0, normal_bias: 0.5,
            max_lifetime: 1, secondary_lifetime: 10, flags: 0, cm1_len: 0.0,
        }
    }

    /// Chandra's per-frame split-mode sequence (main.rs). `trace` runs the
    /// two ray-tracing dispatches with the scene bound as group 0. `timer`
    /// brackets the cache (0), ray (1) and resolve (2) passes for GPU timing.
    /// Returns the per-pixel irradiance (rgb, w = 1 for a valid receiver).
    pub(in crate::renderer) fn record(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        receivers: &wgpu::Buffer, view_pos: [f32; 3], secondary: bool,
        mut trace: impl FnMut(&mut wgpu::ComputePass<'_>, SplitTrace<'_>),
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool)) -> &wgpu::Buffer {
        self.tick = self.tick.wrapping_add(1);
        let cascades = self.cfg.cascades;
        let mut bytes = vec![0u8; (SLOT * u64::from(cascades)) as usize];
        for c in 0..cascades {
            let start = (SLOT * u64::from(c)) as usize;
            bytes[start..start + std::mem::size_of::<SplitParams>()].copy_from_slice(bytemuck::bytes_of(&self.params(view_pos, c)));
        }
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("RC split params"),
            contents: &bytes, usage: wgpu::BufferUsages::UNIFORM });
        let uniform_binding = |offset: u64| wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &uniform, offset,
            size: wgpu::BufferSize::new(std::mem::size_of::<SplitParams>() as u64) });
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform_binding(0) }];
        entries.extend(self.storage.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32 + 1, resource: b.as_entire_binding() }));
        entries.push(wgpu::BindGroupEntry { binding: 15, resource: receivers.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 17, resource: self.weight_base.as_entire_binding() });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RC split cache"), layout: &self.layout, entries: &entries });
        // Auto layouts of the tracing pipelines: only the bindings each uses.
        let trace_group = |pipeline: &wgpu::ComputePipeline, bindings: &[u32]| {
            let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform_binding(0) }];
            entries.extend(bindings.iter().map(|&b| wgpu::BindGroupEntry { binding: b, resource: self.storage[b as usize - 1].as_entire_binding() }));
            entries.push(wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(&self.atlas_view) });
            entries.push(wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::Sampler(&self.sampler) });
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("RC split trace"),
                layout: &pipeline.get_bind_group_layout(1), entries: &entries })
        };
        let rays_group = trace_group(&self.rays, &[1, 5, 6, 12, 13, 14]);
        let secondary = secondary && self.hits_valid;
        let secondary_group = secondary.then(|| trace_group(&self.secondary_rays, &[1, 5, 6, 14]));

        let pixels = self.cfg.screen[0] * self.cfg.screen[1];
        let capacity = |c: u32| (1u32 << self.cfg.log2_probes) >> (2 * c);
        let k = &self.kernels;
        let run = |pass: &mut wgpu::ComputePass<'_>, pipeline: &wgpu::ComputePipeline, cascade: u32, size: [u32; 3]| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[(SLOT * u64::from(cascade)) as u32]);
            pass.dispatch_workgroups(size[0], size[1], size[2]);
        };
        let reset_table = |pass: &mut wgpu::ComputePass<'_>| {
            run(pass, &k.reset_state, 0, [1, 1, 1]);
            run(pass, &k.clear_entries, 0, flat(self.entry_capacity * cascades));
            run(pass, &k.build_freelists, 0, flat(self.total_probes));
            pass.set_pipeline(&k.finish_freelists);
            pass.set_bind_group(0, &group, &[0]);
            pass.set_bind_group(1, &self.group_args, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        };
        timer(encoder, 0, false);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RC split cache"), timestamp_writes: None });
            if !self.initialized { reset_table(&mut pass); }
            run(&mut pass, &k.init_probes_base, 0, flat(pixels));
            if secondary { run(&mut pass, &k.init_probes_secondary, 0, flat(pixels)); }
            for c in 1..cascades { run(&mut pass, &k.init_probes, c - 1, flat(capacity(c - 1))); }
            run(&mut pass, &k.set_lifetime_base, 0, flat(pixels));
            if secondary { run(&mut pass, &k.set_lifetime_secondary, 0, flat(pixels)); }
            for c in 1..cascades { run(&mut pass, &k.set_lifetime, c - 1, flat(capacity(c - 1))); }
            reset_table(&mut pass);
            run(&mut pass, &k.reset_rays, 0, flat(self.total_probes));
            run(&mut pass, &k.compute_ray_count_base, 0, flat(pixels));
            for c in 1..cascades { run(&mut pass, &k.compute_ray_count, c - 1, flat(capacity(c - 1))); }
            run(&mut pass, &k.compute_ray_offset_last, cascades - 1, flat(capacity(cascades - 1)));
            for c in (0..cascades - 1).rev() { run(&mut pass, &k.compute_ray_offset, c + 1, flat(capacity(c + 1))); }
        }
        timer(encoder, 0, true);
        timer(encoder, 3, false);
        if let Some(g) = &secondary_group {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RC split secondary rays"), timestamp_writes: None });
            trace(&mut pass, SplitTrace { pipeline: &self.secondary_rays, split_group: g, receivers: false, workgroups: flat(pixels) });
        }
        timer(encoder, 3, true);
        timer(encoder, 1, false);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RC split rays"), timestamp_writes: None });
            trace(&mut pass, SplitTrace { pipeline: &self.rays, split_group: &rays_group, receivers: true, workgroups: flat(pixels) });
        }
        timer(encoder, 1, true);
        timer(encoder, 2, false);
        {
            // Separate pass: the indirect sizes were written as storage above.
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("RC split merge"), timestamp_writes: None });
            for c in (0..cascades).rev() {
                pass.set_pipeline(&k.merge_cache);
                pass.set_bind_group(0, &group, &[(SLOT * u64::from(c)) as u32]);
                pass.dispatch_workgroups_indirect(&self.args, u64::from(c) * 12);
            }
            pass.set_pipeline(&k.calculate_irradiance);
            pass.set_bind_group(0, &group, &[0]);
            pass.set_bind_group(1, &self.group_store, &[]);
            pass.dispatch_workgroups_indirect(&self.args, u64::from(cascades) * 12);
            pass.set_pipeline(&k.shade);
            pass.set_bind_group(1, &self.group_shade, &[]);
            let size = flat(pixels);
            pass.dispatch_workgroups(size[0], size[1], size[2]);
        }
        timer(encoder, 2, true);
        self.initialized = true;
        self.hits_valid = true;
        &self.output
    }
}
