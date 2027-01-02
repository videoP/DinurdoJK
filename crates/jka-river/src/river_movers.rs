//! Moving brush models that stir a promoted river (r_riverMovers; not an Unreal feature): wheels, paddles, lifts.
//! Every solver frame marks how much of each water column they fill and how fast they move there
//! (river_movers.slang); `source_and_sink` in shallow.slang drags the water along.
use crate::river_promotion::Mover;
use jka_water::river::CENTIMETRES_PER_MAP_UNIT;
use std::sync::Arc;

const SHADER: &str = include_str!("slang/river_movers.slang");
/// Movers that stir one river at a time.
pub const MAX_MOVERS: usize = 8;
/// Time between two poses that a speed is taken from: single frames are too short for it.
const SPEED_SECONDS: f32 = 1.0 / 60.0;
/// Faster than this it did not move but was put elsewhere (map units/s).
const MAX_SPEED: f32 = 2000.0;
const WORDS: usize = 8 + MAX_MOVERS * 44;

/// Where a brush model is this frame, in map space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Draw slot: several entities may show one model.
    pub slot: usize,
    pub model: u32,
    pub origin: [f32; 3],
    /// Forward, left, up.
    pub axis: [[f32; 3]; 3],
}

impl Pose {
    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|k| self.origin[k] + (0..3).map(|a| self.axis[a][k] * p[a]).sum::<f32>())
    }
}

struct Track {
    /// Index in the river's movers.
    mover: usize,
    /// The pose its speed is measured from.
    last: Pose,
    now: Pose,
    seconds: f32,
    /// Change of origin and axes per second; `None` while it stands still.
    speed: Option<[[f32; 3]; 4]>,
}

/// Which movers are in the water of one river, and how they move.
#[derive(Default)]
pub(crate) struct Tracks {
    movers: Arc<Vec<Mover>>,
    tracks: Vec<Track>,
}

/// A moving mover: its pose, its speed (origin, axes) and its brushes.
#[derive(Clone, Copy)]
pub(crate) struct Stir {
    pub mover: usize,
    pub pose: Pose,
    pub speed: [[f32; 3]; 4],
    pub center: [f32; 3],
    pub radius: f32,
}

impl Tracks {
    pub(crate) fn new(movers: Arc<Vec<Mover>>) -> Self {
        Self { movers, tracks: Vec::new() }
    }

    pub(crate) fn movers(&self) -> &[Mover] { &self.movers }

    pub(crate) fn is_empty(&self) -> bool { self.movers.is_empty() }

    pub(crate) fn clear(&mut self) { self.tracks.clear(); }

    /// This frame's poses; `minimum`/`maximum` bound the river. Returns what moves in it.
    pub(crate) fn update(&mut self, poses: &[Pose], seconds: f32, minimum: [f32; 3], maximum: [f32; 3]) -> Vec<Stir> {
        let Self { movers, tracks } = self;
        let place = |pose: &Pose| {
            let mover = movers.iter().position(|m| m.model == pose.model)?;
            let center = pose.point(movers[mover].center);
            let radius = movers[mover].radius;
            (0..3).all(|k| center[k] + radius > minimum[k] && center[k] - radius < maximum[k]).then_some((mover, center))
        };
        let near: Vec<_> = poses.iter().filter_map(|pose| place(pose).map(|(mover, center)| (pose, mover, center))).collect();
        tracks.retain(|t| near.iter().any(|(pose, ..)| pose.slot == t.now.slot && pose.model == t.now.model));
        let mut out = Vec::new();
        for (&pose, mover, center) in near {
            let Some(track) = tracks.iter_mut().find(|t| t.now.slot == pose.slot) else {
                tracks.push(Track { mover, last: pose, now: pose, seconds: 0.0, speed: None });
                continue;
            };
            track.now = pose;
            track.seconds += seconds;
            if track.seconds >= SPEED_SECONDS {
                let rate = 1.0 / track.seconds;
                let change = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| (a[k] - b[k]) * rate) };
                let old = track.last.point(movers[mover].center);
                let travel = change(center, old);
                let jumped = travel.iter().map(|v| v * v).sum::<f32>() > MAX_SPEED * MAX_SPEED;
                track.speed = (!jumped && (pose.origin != track.last.origin || pose.axis != track.last.axis)).then(|| [
                    change(pose.origin, track.last.origin),
                    change(pose.axis[0], track.last.axis[0]),
                    change(pose.axis[1], track.last.axis[1]),
                    change(pose.axis[2], track.last.axis[2]),
                ]);
                track.last = pose;
                track.seconds = 0.0;
            }
            if let Some(speed) = track.speed {
                out.push(Stir { mover: track.mover, pose, speed, center, radius: movers[mover].radius });
            }
        }
        out.truncate(MAX_MOVERS);
        out
    }
}

/// The GPU side: one river's movers over its dense grid.
pub(crate) struct Stamp {
    uniform: wgpu::Buffer,
    clear: wgpu::ComputePipeline,
    stamp: wgpu::ComputePipeline,
    /// By state parity.
    groups: [wgpu::BindGroup; 2],
    /// First vector and brushes of every mover.
    brushes: Vec<[u32; 2]>,
    dims: [u32; 2],
    dx: f32,
    words: [u32; WORDS],
    /// Cells of this frame's stamps, and of the ones the grid still holds.
    current: Vec<[i32; 4]>,
    stamped: Vec<[i32; 4]>,
}

impl Stamp {
    pub(crate) fn new(device: &wgpu::Device, movers: &[Mover], dims: [u32; 2], dx_cm: f32,
        geometry: &wgpu::Buffer, water_info: &wgpu::Buffer, state: &[wgpu::Texture; 2]) -> Self {
        use wgpu::util::DeviceExt;
        let mut planes: Vec<[f32; 4]> = Vec::new();
        let mut brushes = Vec::with_capacity(movers.len());
        for mover in movers {
            brushes.push([planes.len() as u32, mover.brushes.len() as u32]);
            for brush in &mover.brushes {
                planes.push([brush.len() as f32, 0.0, 0.0, 0.0]);
                planes.extend(brush);
            }
        }
        let planes = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("river mover brushes"), contents: bytemuck::cast_slice(&planes), usage: wgpu::BufferUsages::STORAGE,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("river movers"), size: 4 * WORDS as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let buffer = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding, visibility: wgpu::ShaderStages::COMPUTE, count: None,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        };
        let storage = |read_only| wgpu::BufferBindingType::Storage { read_only };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("river movers"),
            entries: &[buffer(0, wgpu::BufferBindingType::Uniform), buffer(1, storage(true)), buffer(2, storage(false)),
                buffer(3, storage(false)), wgpu::BindGroupLayoutEntry {
                    binding: 4, visibility: wgpu::ShaderStages::COMPUTE, count: None,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false,
                    },
                }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("river movers"), bind_group_layouts: &[Some(&layout)], immediate_size: 0,
        });
        let pipeline = |entry: &str| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry), layout: Some(&pipeline_layout), module: &crate::shader_host::compute(device, SHADER, entry),
            entry_point: Some(entry), compilation_options: Default::default(), cache: None,
        });
        let groups = state.each_ref().map(|state| {
            let view = state.create_view(&wgpu::TextureViewDescriptor::default());
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("river movers"), layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: planes.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: geometry.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: water_info.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&view) },
                ],
            })
        });
        Self {
            clear: pipeline("clear_movers"), stamp: pipeline("stamp_movers"), uniform, groups, brushes, dims,
            dx: dx_cm / CENTIMETRES_PER_MAP_UNIT, words: [0; WORDS], current: Vec::new(), stamped: Vec::new(),
        }
    }

    /// `origin`: the grid's corner and zero height in map units.
    pub(crate) fn set(&mut self, stirs: &[Stir], origin: [f32; 3]) {
        let float = |w: &mut [u32], at: usize, v: [f32; 3]| for (to, v) in w[at..].iter_mut().zip(v) { *to = v.to_bits() };
        self.current.clear();
        self.words = [0; WORDS];
        for (k, stir) in stirs.iter().take(MAX_MOVERS).enumerate() {
            let cell = |a: usize, side: f32| ((stir.center[a] + stir.radius * side - origin[a]) / self.dx).floor() as i32;
            let low: [i32; 2] = std::array::from_fn(|a| cell(a, -1.0).clamp(0, self.dims[a] as i32));
            let size: [i32; 2] = std::array::from_fn(|a| (cell(a, 1.0) + 1).clamp(low[a], self.dims[a] as i32) - low[a]);
            let rect = [low[0], low[1], size[0], size[1]];
            self.current.push(rect);
            let w = &mut self.words[8 + k * 44..][..44];
            for (to, v) in w.iter_mut().zip(rect) { *to = v as u32; }
            w[8..10].copy_from_slice(&self.brushes[stir.mover]);
            float(w, 12, std::array::from_fn(|a| stir.pose.origin[a] - origin[a]));
            for a in 0..3 {
                float(w, 16 + a * 4, stir.pose.axis[a]);
                float(w, 32 + a * 4, stir.speed[a + 1]);
            }
            float(w, 28, stir.speed[0]);
        }
    }

    /// Replace what the grid holds by the movers of the last `set`.
    pub(crate) fn encode(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, parity: usize) {
        use wgpu::util::DeviceExt;
        if self.current.is_empty() && self.stamped.is_empty() { return; }
        self.words[..4].copy_from_slice(&[self.current.len() as u32, self.stamped.len() as u32, self.dims[0], self.dims[1]]);
        self.words[4] = self.dx.to_bits();
        self.words[5] = CENTIMETRES_PER_MAP_UNIT.to_bits();
        for (k, rect) in self.stamped.iter().enumerate() {
            for (to, v) in self.words[8 + k * 44 + 4..].iter_mut().zip(rect) { *to = *v as u32; }
        }
        // Several solver frames may share one submission.
        let upload = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("river movers upload"), contents: bytemuck::cast_slice(&self.words), usage: wgpu::BufferUsages::COPY_SRC,
        });
        encoder.copy_buffer_to_buffer(&upload, 0, &self.uniform, 0, 4 * WORDS as u64);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("river movers"), timestamp_writes: None });
        pass.set_bind_group(0, &self.groups[parity], &[]);
        for (pipeline, rects) in [(&self.clear, &self.stamped), (&self.stamp, &self.current)] {
            let side = |a: usize| rects.iter().map(|r| r[a] as u32).max().unwrap_or(0).div_ceil(8);
            if side(2) * side(3) == 0 { continue; }
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(side(2), side(3), rects.len() as u32);
        }
        drop(pass);
        self.stamped.clone_from(&self.current);
    }
}
