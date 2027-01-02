//! Steady-flow detection for every river: occasional GPU state comparisons and
//! a tiny *asynchronous* readback. No per-step overhead and no blocking GPU
//! waits. It answers two questions, one after the other: is the flow solved
//! (fast solving ends, a map river may be shown), and has it settled for good
//! (the solver stops until something disturbs the water).
use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crate::river_gpu::Simulation;
use crate::river_tiles::{CollisionBody, SparseSimulation};

const DENSE_SHADER: &str = concat!(include_str!("slang/river_solve_dense.slang"), include_str!("slang/river_solve_probe.slang"));
const POOL_SHADER: &str = concat!(include_str!("slang/river_solve_pool.slang"), include_str!("slang/river_solve_probe.slang"));
/// Cells per side of a summarized block; tiles are whole blocks.
const BLOCK: u32 = 8;
const BLOCK_BYTES: u64 = 32;
const SAMPLE_INTERVAL: Duration = Duration::from_millis(850);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const REQUIRED_STEADY_SAMPLES: u32 = 4;
/// About ten seconds: what still moves then is the river's own rapids.
const RESTLESS_SAMPLES: u32 = 10;
/// A river that takes this long to get steady is reported without r_riverDebug (about a minute).
const SLOW_SAMPLES: u32 = 60;
/// A river that is not steady by then (about two minutes) never will be.
const MAX_SAMPLES: u32 = 120;
/// A new flow rests once the amount of water has held for about 30 seconds.
const REST_SAMPLES: u32 = 35;
/// Water that was at rest before only has to lose the ripples of what touched it.
const REST_AGAIN_SAMPLES: u32 = 6;
const RIPPLE_TIME: Duration = Duration::from_secs(6);
/// Change of the whole volume that still counts as held. Single places may
/// swirl for ever: water this fast sheds eddies behind every rock.
const REST_VOLUME_CHANGE: f64 = 0.01;
/// A block that was dry and now holds this much on average (cm) is a front on its way.
const FRONT_DEPTH_CM: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default)]
struct FlowMetrics {
    depth_change_cm: f64,
    velocity_change_cm_s: f64,
    wet_cells: f64,
    water_depth_sum_cm: f64,
}

impl FlowMetrics {
    /// A moving river may be stable: we measure *change* in the depth and
    /// velocity field, never require velocity itself to be zero. Guard against
    /// the completely dry (all-zero) grid falsely qualifying as stable.
    fn qualifies(self) -> bool {
        let wet = self.wet_cells.max(1.0);
        self.wet_cells >= 2.0
            && self.depth_change_cm.is_finite()
            && self.velocity_change_cm_s.is_finite()
            && self.water_depth_sum_cm.is_finite()
            && self.water_depth_sum_cm > 1.0
            && self.depth_change_cm / wet < 0.5
            && self.depth_change_cm / self.water_depth_sum_cm < 0.005
            && self.velocity_change_cm_s / wet < 10.0
    }

    /// An authored channel starts full, so it only has to look calm: the level
    /// moves by less than about a centimetre per sample and the river is
    /// neither draining nor flooding. A share of the volume would ask too much
    /// of a shallow stream. Rapids never calm down: after `samples` enough of
    /// them it is steady when its volume is.
    fn presentable(self, authored_wet: f64, authored_depth_sum_cm: f64, samples: u32) -> bool {
        let wet = self.wet_cells.max(1.0);
        let (depth_change, velocity_change) = if samples < RESTLESS_SAMPLES { (1.0, 10.0) }
            else { ((self.water_depth_sum_cm / wet * 0.05).max(1.0), 120.0) };
        self.wet_cells >= authored_wet * 0.85
            && self.water_depth_sum_cm >= authored_depth_sum_cm * 0.75
            && self.water_depth_sum_cm <= authored_depth_sum_cm * 1.25
            && self.depth_change_cm / wet < depth_change
            && self.velocity_change_cm_s / wet < velocity_change
    }
}

/// The hydraulic state the probe reads.
#[derive(Clone, Copy)]
pub(super) enum Field<'a> {
    Dense(&'a Simulation),
    Pool(&'a SparseSimulation),
}

/// Samples compare only while the state keeps its storage:
/// (pool buffers, slot numbering, slots).
type Identity = (u64, u64, u32);

impl Field<'_> {
    fn identity(self) -> Identity {
        match self {
            Self::Dense(_) => (0, 0, 0),
            Self::Pool(pool) => pool.state_identity(),
        }
    }

    /// Workgroups of one comparison.
    fn groups(self) -> [u32; 3] {
        match self {
            Self::Dense(simulation) => {
                let size = simulation.state().size();
                [size.width.div_ceil(BLOCK), size.height.div_ceil(BLOCK), 1]
            }
            Self::Pool(pool) => {
                let side = pool.lattice().tile().div_ceil(BLOCK);
                [side, side, pool.state_identity().2]
            }
        }
    }

    fn block_position(self, index: usize) -> [i32; 2] {
        let [w, h, _] = self.groups().map(|v| v as usize);
        let (layer, at) = (index / (w * h), index % (w * h));
        let origin = match self {
            Self::Dense(_) => [0; 2],
            Self::Pool(pool) => pool.slot_tile(layer as u32).map(|v| v * w as i32),
        };
        [origin[0] + (at % w) as i32, origin[1] + (at / w) as i32]
    }
}

/// The water when the current steady spell began.
struct Spell {
    depth_sum_cm: f64,
    /// Mean depth of each block.
    depths: Vec<f32>,
}

impl Spell {
    fn new(depth_sum_cm: f64, blocks: &[[f32; 8]]) -> Self {
        Self { depth_sum_cm, depths: blocks.iter().map(|b| b[3] / (BLOCK * BLOCK) as f32).collect() }
    }

    fn holds(&self, now: &Self) -> bool {
        now.depth_sum_cm > 1.0
            && (now.depth_sum_cm - self.depth_sum_cm).abs() <= self.depth_sum_cm * REST_VOLUME_CHANGE
            && self.depths.iter().zip(&now.depths).all(|(before, now)| *before > 0.01 || *now < FRONT_DEPTH_CM)
    }
}

/// Lowest and highest water surface of every wet block (grid-local cm), to
/// tell whether a body touches the water.
#[derive(Default)]
pub(super) struct Levels(BTreeMap<[i32; 2], [f32; 2]>);

impl Levels {
    pub(super) fn touches(&self, body: &CollisionBody, dx_cm: f32) -> bool {
        let range = |a: usize| {
            let block = |v: f32| (v / dx_cm).floor() as i32;
            let (lo, hi) = (body.centre[a] - 0.5 * body.extent[a], body.centre[a] + 0.5 * body.extent[a]);
            (block(lo) - 1).div_euclid(BLOCK as i32)..=(block(hi) + 1).div_euclid(BLOCK as i32)
        };
        let margin = 0.5 * dx_cm;
        let (low, high) = (body.centre[2] - 0.5 * body.extent[2] - margin, body.centre[2] + 0.5 * body.extent[2] + margin);
        range(1).any(|y| range(0).any(|x| self.0.get(&[x, y]).is_some_and(|l| l[0] <= high && l[1] >= low)))
    }
}

pub(super) enum Event {
    /// Steady enough to run at normal speed and to be shown.
    Solved,
    /// Nothing new will come of it: the solver may stop.
    AtRest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Goal {
    Solved,
    Rest,
}

enum Readback {
    Idle,
    Copied,
    Mapping(Receiver<Result<(), wgpu::BufferAsyncError>>),
}

enum Snapshot {
    Texture(wgpu::Texture),
    Buffer(wgpu::Buffer),
}

/// Buffers for one set of state storage; the solver keeps its own state.
struct Storage {
    generation: u64,
    groups: [wgpu::BindGroup; 2],
    snapshot: Snapshot,
    summaries: wgpu::Buffer,
    readback: wgpu::Buffer,
}

pub(super) struct Probe {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    storage: Option<Storage>,
    readback_state: Readback,
    /// What the outstanding sample or the snapshot was taken from.
    sampled: Identity,
    has_snapshot: bool,
    discard_pending: bool,
    last_sample: Instant,
    last_poll: Instant,
    last_sim_seconds: f64,
    consecutive: u32,
    samples: u32,
    goal: Goal,
    required: u32,
    spell: Option<Spell>,
    /// From the latest sample.
    levels: Levels,
    last_touch: Option<Instant>,
    authored_reference: Option<(f64, f64)>,
    inflow: Option<Inflow>,
}

/// A source above its drain pours whatever it is allowed to, and no fixed rate suits every stream: too much fills
/// the low end like a bath, too little leaves a trickle. So its rate follows the water the river holds.
struct Inflow {
    /// Share of the sources' full rate.
    rate: f32,
    /// Water in the river over the map's own amount: wanted, and in the last sample.
    wanted: f64,
    last: Option<f64>,
}

impl Inflow {
    fn sample(&mut self, volume: f64) {
        // Where the water is heading, not where it is: a river answers late.
        let heading = volume + 10.0 * (volume - self.last.replace(volume).unwrap_or(volume));
        let change = (-0.5 * (heading - self.wanted).clamp(-1.0, 1.0)).exp();
        self.rate = (self.rate * change as f32).clamp(0.02, 1.0);
    }
}

impl Probe {
    pub(super) fn new(device: &wgpu::Device, field: Field<'_>, goal: Goal) -> Self {
        let dense = matches!(field, Field::Dense(_));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let state = if dense {
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            }
        } else {
            buffer(wgpu::BufferBindingType::Storage { read_only: true })
        };
        let mut entries = vec![entry(0, state), entry(1, state), entry(2, buffer(wgpu::BufferBindingType::Storage { read_only: false }))];
        if !dense { entries.push(entry(3, buffer(wgpu::BufferBindingType::Uniform))); }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("River solve probe layout"), entries: &entries });
        let shader_source = if dense { DENSE_SHADER } else { POOL_SHADER };
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("River solve probe pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("River solve convergence probe"),
            layout: Some(&pipeline_layout),
            module: &crate::shader_host::compute(device, &shader_source, "main"),
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let now = Instant::now();
        Self {
            pipeline, layout, storage: None,
            readback_state: Readback::Idle, sampled: field.identity(), has_snapshot: false, discard_pending: false,
            last_sample: now, last_poll: now, last_sim_seconds: 0.0,
            consecutive: 0, samples: 0, goal, required: required(goal),
            spell: None, levels: Levels::default(), last_touch: None, authored_reference: None, inflow: None,
        }
    }

    fn create_storage(&self, device: &wgpu::Device, field: Field<'_>) -> Storage {
        use wgpu::util::DeviceExt;
        let blocks = match field {
            Field::Dense(_) => field.groups(),
            // Room for every slot of this pool, so that only a new pool needs new buffers.
            Field::Pool(pool) => { let [x, y, _] = field.groups(); [x, y, pool.pool_capacity()] }
        };
        let bytes = blocks.iter().map(|v| u64::from(*v)).product::<u64>() * BLOCK_BYTES;
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let summaries = buffer("River solve per-block change summaries", bytes, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let readback = buffer("River solve async summary readback", bytes, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        let group = |current: wgpu::BindingResource<'_>, prior: wgpu::BindingResource<'_>, tile: Option<&wgpu::Buffer>| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: current },
                wgpu::BindGroupEntry { binding: 1, resource: prior },
                wgpu::BindGroupEntry { binding: 2, resource: summaries.as_entire_binding() },
            ];
            entries.extend(tile.map(|tile| wgpu::BindGroupEntry { binding: 3, resource: tile.as_entire_binding() }));
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("River solve hydraulic state + previous snapshot"), layout: &self.layout, entries: &entries,
            })
        };
        let (snapshot, groups) = match field {
            Field::Dense(simulation) => {
                let snapshot = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("River solve previous hydraulic state"),
                    size: simulation.state().size(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: crate::river_gpu::WATER_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = |texture: &wgpu::Texture| texture.create_view(&wgpu::TextureViewDescriptor::default());
                let prior = view(&snapshot);
                let groups = simulation.state_textures().each_ref().map(|state| {
                    group(wgpu::BindingResource::TextureView(&view(state)), wgpu::BindingResource::TextureView(&prior), None)
                });
                (Snapshot::Texture(snapshot), groups)
            }
            Field::Pool(pool) => {
                let (state, _) = pool.state_buffers();
                let snapshot = buffer("River solve previous tile pool state", state[0].size(), wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST);
                let tile = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("River solve probe tile size"),
                    contents: bytemuck::cast_slice(&[pool.lattice().tile(), 0, 0, 0]),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let groups = state.each_ref().map(|state| group(state.as_entire_binding(), snapshot.as_entire_binding(), Some(&tile)));
                (Snapshot::Buffer(snapshot), groups)
            }
        };
        Storage { generation: field.identity().0, groups, snapshot, summaries, readback }
    }

    /// Reject convergence to a mostly drained or overfilled authored channel.
    pub(super) fn expect_authored(&mut self, wet: f64, depth_sum_cm: f64) {
        self.authored_reference = Some((wet, depth_sum_cm));
    }

    /// Keep the river at `wanted` times the map's own water from now on. Returns the sources' rate (0-1).
    pub(super) fn regulate(&mut self, wanted: f64) -> f32 {
        let inflow = self.inflow.get_or_insert(Inflow { rate: 1.0, wanted, last: None });
        inflow.wanted = wanted;
        inflow.rate
    }

    /// Steps done and in total: the first snapshot, then the steady samples in a row.
    pub(super) fn progress(&self) -> (u32, u32) {
        (u32::from(self.has_snapshot) + self.consecutive, 1 + REQUIRED_STEADY_SAMPLES)
    }

    pub(super) fn goal(&self) -> Goal { self.goal }

    pub(super) fn hopeless(&self) -> bool { self.goal == Goal::Solved && self.samples >= MAX_SAMPLES }

    /// Comparisons with the old flow are void. Reuse the probe allocation and
    /// drain any outstanding async map without counting it.
    pub(super) fn restart(&mut self, simulated_seconds: f64, goal: Goal) {
        self.goal = goal;
        self.required = required(goal);
        self.void();
        self.samples = 0;
        self.last_sample = Instant::now();
        self.last_sim_seconds = simulated_seconds;
        self.discard_pending = !matches!(&self.readback_state, Readback::Idle);
    }

    pub(super) fn levels(&self) -> &Levels { &self.levels }

    /// A body moves in the water; `resting`: whose solver was stopped.
    pub(super) fn touched(&mut self, simulated_seconds: f64, resting: bool) {
        self.last_touch = Some(Instant::now());
        if resting {
            self.restart(simulated_seconds, Goal::Rest);
            self.required = REST_AGAIN_SAMPLES;
        }
    }

    fn void(&mut self) {
        self.has_snapshot = false;
        self.spell = None;
        self.consecutive = 0;
    }

    /// Poll only occasionally and never Wait. Called each render frame; async
    /// callbacks complete as WGPU is polled normally. Returns an event exactly
    /// when the sample streak reaches the goal.
    pub(super) fn poll(&mut self, device: &wgpu::Device, field: Field<'_>, solve_speed: f32, river: u64, debug: u8) -> Option<Event> {
        let readback = &self.storage.as_ref()?.readback;
        if matches!(&self.readback_state, Readback::Copied) {
            let (tx, rx) = mpsc::channel();
            readback.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
            self.readback_state = Readback::Mapping(rx);
        }
        if matches!(&self.readback_state, Readback::Mapping(_)) && self.last_poll.elapsed() >= POLL_INTERVAL {
            let _ = device.poll(wgpu::PollType::Poll);
            self.last_poll = Instant::now();
        }
        let Readback::Mapping(rx) = &self.readback_state else { return None };
        let result = rx.try_recv().ok()?;
        self.readback_state = Readback::Idle;
        let moved = self.sampled != field.identity();
        if std::mem::take(&mut self.discard_pending) || moved {
            if result.is_ok() { readback.unmap(); }
            if moved { self.void(); }
            return None;
        }
        if let Err(error) = result {
            self.consecutive = 0;
            if debug > 0 { eprintln!("[RIVER SOLVE] async readback failed: {error}"); }
            return None;
        }
        // Even after a successful map_async, wgpu 30 returns a Result here.
        // Handle a failed view acquisition without attempting to read it.
        let used = field.groups().iter().map(|v| u64::from(*v)).product::<u64>() * BLOCK_BYTES;
        let blocks: Vec<[f32; 8]> = match readback.slice(..used).get_mapped_range() {
            Ok(view) => view.chunks_exact(BLOCK_BYTES as usize)
                .map(|chunk| std::array::from_fn(|i| f32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap())))
                .collect(),
            Err(error) => {
                readback.unmap();
                self.consecutive = 0;
                if debug > 0 {
                    eprintln!("[RIVER SOLVE] mapped readback access failed: {error:?}");
                }
                return None;
            }
        };
        readback.unmap();
        let mut metrics = FlowMetrics::default();
        for block in &blocks {
            let [depth_change, velocity_change, wet, depth, ..] = block.map(f64::from);
            metrics.depth_change_cm += depth_change;
            metrics.velocity_change_cm_s += velocity_change;
            metrics.wet_cells += wet;
            metrics.water_depth_sum_cm += depth;
        }
        self.samples += 1;
        if let (Some(inflow), Some((_, authored))) = (&mut self.inflow, self.authored_reference) {
            inflow.sample(metrics.water_depth_sum_cm / authored.max(1.0));
        }
        self.levels = Levels(blocks.iter().enumerate()
            .filter(|(_, block)| block[2] > 0.0)
            .map(|(i, block)| (field.block_position(i), [block[4], block[5]]))
            .collect());
        let now = Spell::new(metrics.water_depth_sum_cm, &blocks);
        let net_change = self.spell.as_ref().map_or(0.0, |s| now.depth_sum_cm / s.depth_sum_cm.max(1.0) - 1.0);
        let qualifies = match (self.goal, self.authored_reference) {
            (Goal::Rest, _) => self.spell.as_ref().is_some_and(|spell| spell.holds(&now)),
            (Goal::Solved, Some((wet, depth))) => metrics.presentable(wet, depth, self.samples),
            (Goal::Solved, None) => metrics.qualifies(),
        };
        self.consecutive = if qualifies { self.consecutive + 1 } else { 0 };
        if !qualifies || self.spell.is_none() { self.spell = Some(now); }
        let done = self.consecutive >= self.required
            && (self.goal == Goal::Solved || self.last_touch.is_none_or(|t| t.elapsed() >= RIPPLE_TIME));
        let slow = self.goal == Goal::Solved && self.samples % SLOW_SAMPLES == 0;
        if debug > 0 || slow {
            let mean_depth = metrics.depth_change_cm / metrics.wet_cells.max(1.0);
            let mean_velocity = metrics.velocity_change_cm_s / metrics.wet_cells.max(1.0);
            eprintln!("[RIVER SOLVE] river={river} goal={} state={} speed={solve_speed}x wet_cells={:.0} depth_change={mean_depth:.3}cm/cell ({:.3}% volume) velocity_change={mean_velocity:.2}cm/s net_volume={:+.3}% steady={}/{} samples={}{}{}",
                if self.goal == Goal::Rest { "REST" } else { "SOLVED" },
                if qualifies { "SETTLING" } else if metrics.wet_cells < 2.0 { "DRY" } else { "CHANGING" },
                metrics.wet_cells,
                100.0 * metrics.depth_change_cm / metrics.water_depth_sum_cm.max(1.0),
                100.0 * net_change,
                self.consecutive, self.required, self.samples,
                self.authored_reference.map_or_else(String::new, |(wet, depth)| format!(" map_water=[{:.0}% cells, {:.0}% volume] inflow={:.2}",
                    100.0 * metrics.wet_cells / wet.max(1.0), 100.0 * metrics.water_depth_sum_cm / depth.max(1.0),
                    self.inflow.as_ref().map_or(1.0, |inflow| inflow.rate))),
                if done { " -> DONE" } else { "" });
        }
        done.then_some(match self.goal {
            Goal::Solved => Event::Solved,
            Goal::Rest => Event::AtRest,
        })
    }

    /// Queue one GPU comparison per ~850 ms real time. One group per 8x8
    /// hydraulic cells; a copy of the full state is kept GPU-only. The first
    /// sample establishes the baseline and never counts as steady.
    pub(super) fn encode_sample(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, field: Field<'_>, simulated_seconds: f64) {
        if !matches!(&self.readback_state, Readback::Idle)
            || self.last_sample.elapsed() < SAMPLE_INTERVAL
            || simulated_seconds - self.last_sim_seconds < 0.5
        {
            return;
        }
        let identity = field.identity();
        if identity != self.sampled { self.void(); }
        if self.storage.as_ref().is_none_or(|s| s.generation != identity.0) {
            self.storage = Some(self.create_storage(device, field));
            self.void();
        }
        self.sampled = identity;
        self.last_sim_seconds = simulated_seconds;
        self.last_sample = Instant::now();
        let storage = self.storage.as_ref().expect("created above");
        let groups = field.groups();
        if self.has_snapshot {
            let parity = match field {
                Field::Dense(simulation) => simulation.state_index(),
                Field::Pool(pool) => pool.state_buffers().1,
            };
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("River solve steady flow comparison"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &storage.groups[parity], &[]);
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
            drop(pass);
            let bytes = groups.iter().map(|v| u64::from(*v)).product::<u64>() * BLOCK_BYTES;
            encoder.copy_buffer_to_buffer(&storage.summaries, 0, &storage.readback, 0, bytes);
            self.readback_state = Readback::Copied;
        }
        match (&storage.snapshot, field) {
            (Snapshot::Texture(snapshot), Field::Dense(simulation)) => encoder.copy_texture_to_texture(
                simulation.state().as_image_copy(),
                snapshot.as_image_copy(),
                simulation.state().size(),
            ),
            (Snapshot::Buffer(snapshot), Field::Pool(pool)) => {
                let (state, current) = pool.state_buffers();
                let tile = u64::from(pool.lattice().tile());
                encoder.copy_buffer_to_buffer(&state[current], 0, snapshot, 0, u64::from(identity.2) * tile * tile * 16);
            }
            _ => unreachable!("a river keeps its solver kind"),
        }
        self.has_snapshot = true;
    }
}

fn required(goal: Goal) -> u32 {
    match goal {
        Goal::Solved => REQUIRED_STEADY_SAMPLES,
        Goal::Rest => REST_SAMPLES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_needs_a_held_volume_and_no_wet_front() {
        let blocks = |depths: [f32; 3]| depths.map(|d| [0.0, 0.0, 64.0, d * 64.0, 0.0, 0.0, 0.0, 0.0]);
        let spell = |depths: [f32; 3]| Spell::new(depths.iter().map(|d| f64::from(*d) * 64.0).sum(), &blocks(depths));
        let start = spell([300.0, 200.0, 0.0]);
        // Eddies move water around without changing its amount.
        assert!(start.holds(&spell([320.0, 180.0, 0.0])));
        assert!(!start.holds(&spell([310.0, 200.0, 0.0])));
        assert!(!start.holds(&spell([298.0, 199.0, 3.0])));
        assert!(!spell([0.0; 3]).holds(&spell([0.0; 3])));
    }

    #[test]
    fn dry_or_still_filling_never_counts_as_stable() {
        assert!(!FlowMetrics::default().qualifies());
        assert!(!FlowMetrics { depth_change_cm: 20.0, velocity_change_cm_s: 0.0, wet_cells: 10.0, water_depth_sum_cm: 100.0 }.qualifies());
        assert!(FlowMetrics { depth_change_cm: 0.01, velocity_change_cm_s: 10.0, wet_cells: 30.0, water_depth_sum_cm: 1200.0 }.qualifies());
        assert!(!FlowMetrics { depth_change_cm: f64::NAN, velocity_change_cm_s: 0.0, wet_cells: 30.0, water_depth_sum_cm: 1200.0 }.qualifies());
    }

}
