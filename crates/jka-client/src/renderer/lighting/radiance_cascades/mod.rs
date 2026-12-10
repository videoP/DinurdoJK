//! DX12 SPWI cascade core with experimental main-view BSP receivers.
//! See STAGE6_HANDOFF.md for the supported path and remaining integration.
use crate::renderer::screen_slang::{ComputeProgram, RcShader, rc_program};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    screen: [u32; 2], probes: [u32; 2], upper_probes: [u32; 2],
    ray_dim: u32, spacing: u32, ray_count: u32, dispatch_width: u32,
    t_min: f32, t_max: f32, normal_bias: f32, depth_aware: u32, _pad2: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct Receiver {
    pub position: [f32; 4], // xyz in world units; w=1 for valid opaque receiver
    pub normal: [f32; 4],   // xyz world normal, w unused
}
/// One cascade's fused generate/trace/merge dispatch (trace.wgsl): trace this
/// level's intervals and merge them with `far`, the merged upper cascade,
/// into `dest`. `far` holds no data when `last` (the outermost cascade).
#[derive(Clone, Copy)]
pub(in crate::renderer) struct Interval<'a> {
    pub params: &'a wgpu::Buffer,
    pub far: &'a wgpu::Buffer,
    pub dest: &'a wgpu::Buffer,
    pub count: u32,
    pub width: u32,
    pub last: bool,
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct Config {
    pub screen: [u32; 2],
    pub base_spacing: u32,
    pub base_ray_dim: u32,
    pub levels: u32,
    pub base_range: f32,
    /// Interval length growth per cascade (DX12 4, rc_3d 2).
    pub range_scale: f32,
    pub normal_bias: f32,
    /// Upstream world-position guided interpolation for merge and resolve.
    pub depth_aware: bool,
    pub max_bytes: u64,
}

struct Level {
    params: Params,
    uniform: wgpu::Buffer,
}

pub(in crate::renderer) struct Cascades {
    resolve: wgpu::ComputePipeline,
    levels: Vec<Level>,
    scratch: [wgpu::Buffer; 2],
    output: wgpu::Buffer,
}

fn storage(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label), size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}
fn pipeline(device: &wgpu::Device, program: &ComputeProgram, entry: &str) -> wgpu::ComputePipeline {
    program.pipeline(device, entry)
}
fn dispatch(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::ComputePipeline,
            bindings: &[(u32, &wgpu::Buffer)], count: u32, dispatch_width: u32) {
    let entries: Vec<_> = bindings.iter().map(|(binding, buffer)| wgpu::BindGroupEntry {
        binding: *binding, resource: buffer.as_entire_binding(),
    }).collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("RC stage bindings"), layout: &pipeline.get_bind_group_layout(0), entries: &entries,
    });
    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("RC stage"), timestamp_writes: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.dispatch_workgroups(count.min(dispatch_width).div_ceil(64), count.div_ceil(dispatch_width), 1);
}

impl Cascades {
    /// Lazily instantiate only for an enabled RC backend; no persistent scene state.
    pub(in crate::renderer) fn new(device: &wgpu::Device, cfg: Config) -> Result<Self, &'static str> {
        if cfg.screen.contains(&0) || cfg.base_spacing == 0 || cfg.base_ray_dim == 0
            || !(1..=8).contains(&cfg.levels) || !cfg.base_range.is_finite() || cfg.base_range <= 0.0
            || !cfg.normal_bias.is_finite() || cfg.normal_bias < 0.0
            || !cfg.range_scale.is_finite() || cfg.range_scale < 1.0 {
            return Err("invalid RC configuration");
        }
        let factor = 1u32 << (cfg.levels - 1);
        let round = |n: u32| n.div_ceil(cfg.base_spacing).div_ceil(factor).checked_mul(factor);
        let base = [round(cfg.screen[0]).ok_or("RC probe overflow")?, round(cfg.screen[1]).ok_or("RC probe overflow")?];
        let count = base[0].checked_mul(base[1]).and_then(|n| n.checked_mul(cfg.base_ray_dim))
            .and_then(|n| n.checked_mul(cfg.base_ray_dim)).ok_or("RC atlas overflow")?;
        let pixels = cfg.screen[0].checked_mul(cfg.screen[1]).ok_or("RC screen overflow")?;
        let limits = device.limits();
        let groups_x = count.max(pixels).div_ceil(64).min(limits.max_compute_workgroups_per_dimension);
        let dispatch_width = groups_x.checked_mul(64).ok_or("RC dispatch overflow")?;
        if dispatch_width == 0 || count.max(pixels).div_ceil(dispatch_width) > limits.max_compute_workgroups_per_dimension {
            return Err("RC dispatch exceeds device limits");
        }
        // Avoid overflowing linear id in the padded final workgroup row.
        if count.max(pixels).div_ceil(dispatch_width).checked_mul(dispatch_width).is_none() {
            return Err("RC dispatch indexing overflow");
        }
        let sample_bytes = u64::from(count) * 16;
        let output_bytes = u64::from(pixels) * 16;
        let receiver_bytes = u64::from(pixels) * 32;
        let total = sample_bytes * 2 + output_bytes;
        if total > cfg.max_bytes || [sample_bytes, output_bytes, receiver_bytes].into_iter().any(|b| {
            b > limits.max_buffer_size || b > u64::from(limits.max_storage_buffer_binding_size)
        }) { return Err("RC storage exceeds budget or device limits"); }
        let mut parameters = Vec::new();
        let mut start = 0.0f32;
        let mut range = cfg.base_range;
        for c in 0..cfg.levels {
            let step = 1u32 << c;
            let probes = [base[0] / step, base[1] / step];
            let end = start + range;
            let ray_dim = cfg.base_ray_dim.checked_mul(step).ok_or("RC angular overflow")?;
            let spacing = cfg.base_spacing.checked_mul(step).ok_or("RC spacing overflow")?;
            if !end.is_finite() || end <= start || probes[0].checked_mul(spacing).is_none() || probes[1].checked_mul(spacing).is_none() {
                return Err("RC interval or probe overflow");
            }
            parameters.push(Params {
                screen: cfg.screen, probes, upper_probes: [(probes[0]/2).max(1), (probes[1]/2).max(1)],
                ray_dim, spacing, ray_count: count, dispatch_width,
                t_min: start, t_max: end, normal_bias: cfg.normal_bias, depth_aware: u32::from(cfg.depth_aware), _pad2: [0; 2],
            });
            start = end;
            range *= cfg.range_scale;
        }
        let module = rc_program(device, "RC SPWI resolve", RcShader::Core,
            concat!(include_str!("core_lib.wgsl"), include_str!("core.wgsl")).to_owned());
        let levels = parameters.into_iter().map(|params| Level {
            uniform: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("RC immutable cascade params"), contents: bytemuck::bytes_of(&params), usage: wgpu::BufferUsages::UNIFORM,
            }),
            params,
        }).collect();
        Ok(Self { resolve: pipeline(device, &module, "resolve_diffuse"), levels,
            scratch: std::array::from_fn(|_| storage(device, "RC merged intervals", sample_bytes)),
            output: storage(device, "RC diffuse irradiance", output_bytes) })
    }

    /// Record the caller's fused generate/trace/merge pass per cascade, far to
    /// near, then the diffuse resolve. Each pass must write EVERY element of
    /// `dest` (zero for invalid probes) on the same encoder, without submitting.
    /// A hit interval is [outgoing radiance.rgb, 0], a miss [0,0,0,1] (plus sky
    /// radiance only when `last`). No implicit light or BRDF evaluation.
    pub(in crate::renderer) fn record(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        receivers: &wgpu::Buffer,
        mut trace: impl FnMut(&mut wgpu::CommandEncoder, Interval<'_>),
    ) -> Result<&wgpu::Buffer, &'static str> {
        let base = &self.levels[0];
        let pixels = base.params.screen[0] * base.params.screen[1];
        if receivers.size() != u64::from(pixels) * 32 || !receivers.usage().contains(wgpu::BufferUsages::STORAGE) {
            return Err("RC receiver buffer must contain one 32-byte receiver per pixel");
        }
        // Ping-pong two merged atlases; the outermost cascade writes scratch[0].
        let last = self.levels.len() - 1;
        for i in (0..=last).rev() {
            let level = &self.levels[i];
            trace(encoder, Interval {
                params: &level.uniform, far: &self.scratch[(last-i+1)%2], dest: &self.scratch[(last-i)%2],
                count: level.params.ray_count, width: level.params.dispatch_width, last: i == last,
            });
        }
        let merged = &self.scratch[last%2];
        dispatch(device,encoder,&self.resolve,&[(0,&base.uniform),(1,receivers),(3,merged),(6,&self.output)],pixels,base.params.dispatch_width);
        Ok(&self.output)
    }
}

pub(in crate::renderer) mod static_scene;
pub(in crate::renderer) mod trace;
pub(in crate::renderer) mod split;
pub(in crate::renderer) mod rnm_bake;
pub(in crate::renderer) mod receivers;

pub(in crate::renderer) mod emitters;

pub(in crate::renderer) mod rigid_scene;

pub(in crate::renderer) mod preview;
pub(in crate::renderer) mod hybrid;
// Storage-only phase; no producer/receiver hookup yet.
#[allow(dead_code)]
pub(in crate::renderer) mod cached_world;
mod cached_bake;

pub(in crate::renderer) mod sky_bake;

pub(in crate::renderer) mod forward;
