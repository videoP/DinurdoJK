//! r_tidewaterSpray: water torn off the folding crests, all of it on the GPU. `WindSpray__Update` starts bursts of
//! drops where a crest folds and lays mist on the waves there; `WindSpray__Draw` flies the drops (drawn as ShoreBreak's)
//! and marches the mist, the ground fog's march over a layer that lies on the water's mesh.
use super::*;

/// Bursts in the square about the camera, at r_tidewaterSpray 1.
const BURSTS: f32 = 16384.0;
/// Its side (m). Further off a drop is much smaller than a pixel and only the mist shows.
const EXTENT_M: f32 = 120.0;
const BURST_BYTES: u64 = 32;
/// `DROPS`, `MIST_CELLS` and `MIST_CELL` of tw_wind_spray.slang.
const DROPS: u32 = 192;
const MIST_CELLS: u32 = 384;
const MIST_CELL_M: f64 = 0.75;
/// The mist's drift over the wind's speed.
const MIST_DRIFT: f64 = 0.7;
/// Where the drift starts over (m): a whole number of windows.
const MIST_WRAP: f64 = MIST_CELLS as f64 * MIST_CELL_M * 64.0;
/// Its pipeline job slot, past the water variants'.
pub(super) const JOB_SLOT: u32 = 8192;

/// `SprayParams` (djk_shared/tw_wind_spray.slang).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SprayParams {
    bounds: [f32; 4],
    wind_dir: [f32; 2],
    wind: f32,
    emit: f32,
    mist_offset: [f32; 2],
    mist_base: [i32; 2],
    mist_moved: [i32; 2],
    mist_dt: f32,
    lift: f32,
    cell: f32,
    side: u32,
    bounded: f32,
    room_light: f32,
    extent: f32,
    waves: f32,
    mist: f32,
    _pad: f32,
}

pub(super) struct Programs {
    update: Kernel,
    mist: Kernel,
    layout: wgpu::BindGroupLayout,
    draw_drops: wgpu::RenderPipeline,
    draw_mist: wgpu::RenderPipeline,
}

impl Programs {
    fn build(device: &wgpu::Device, frame: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let update = kernel(device, frame, "Tidewater wind spray", source!("WindSpray__Update"), &[
            (0, TextureArray), (1, TextureArray), (2, Uniform), (3, Uniform), (4, Uniform), (5, Storage), (6, Storage), (7, Storage),
        ], (64, 1, 1))?;
        let define = |name: &str| std::collections::BTreeMap::from([(name.to_owned(), "1".to_owned())]);
        let mist = kernel_with(device, frame, "Tidewater wind mist", source!("WindSpray__Update"), &define("SPRAY_MIST"), &[
            (0, TextureArray), (1, TextureArray), (2, Uniform), (3, Uniform), (4, Uniform), (5, Storage), (6, Store2D),
        ], (8, 8, 1))?;
        let depth = if samples > 1 { DepthMs } else { Unfilterable };
        let layout = group1_layout(device, "Tidewater wind spray", &[
            (0, ReadStorage), (1, ReadStorage), (2, depth), (3, Texture), (4, ReadStorage), (5, Uniform), (6, Texture),
            (18, Texture), (19, Uniform), // tw_cloud_shadow
        ], wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Tidewater wind spray"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let defines = if samples > 1 { define("SPRAY_MS") } else { Default::default() };
        let groups: &[&[u32]] = &[&GROUP0, &[0, 1, 2, 3, 4, 5, 6, 18, 19]];
        let source = source!("WindSpray__Draw");
        let draw = |label, vertex, fragment, depth_compare| -> Result<wgpu::RenderPipeline, String> {
            let vs = stage_with(device, source, vertex, Stage::Vertex, &defines, groups, (1, 1, 1))?;
            let fs = stage_with(device, source, fragment, Stage::Fragment, &defines, groups, (1, 1, 1))?;
            Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &vs, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &fs,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(depth_compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            }))
        };
        let draw_drops = draw("Tidewater wind spray", "vs", "fs", wgpu::CompareFunction::GreaterEqual)?;
        let draw_mist = draw("Tidewater wind mist", "mist_vs", "mist_fs", wgpu::CompareFunction::Always)?;
        if let Some(error) = futures_lite::future::block_on(scope.pop()) { return Err(error.to_string()); }
        Ok(Self { update, mist, layout, draw_drops, draw_mist })
    }
}

/// Where the mist's window is: it drifts with the wind, so that its history never has to be resampled.
#[derive(Clone, Copy)]
struct Drift {
    offset: [f64; 2],
    base: [i64; 2],
    time: f64,
}

/// The bursts, for one count of them, and the mist.
struct Pool {
    side: u32,
    params: wgpu::Buffer,
    bursts: wgpu::Buffer,
    live: wgpu::Buffer,
    args: wgpu::Buffer,
    mist: MipTexture,
    update_group: wgpu::BindGroup,
    mist_group: wgpu::BindGroup,
    drift: Option<Drift>,
    /// For the depth target and the cloud shadow map it reads.
    draw_group: Option<(wgpu::TextureView, wgpu::TextureView, wgpu::BindGroup)>,
}

#[derive(Default)]
pub(super) struct WindSpray {
    programs: Option<Programs>,
    failed: bool,
    pool: Option<Pool>,
    /// The pool of water whose spray this view prepared.
    slot: Option<usize>,
}

/// What this frame's spray needs of the sea.
pub(super) struct Sea {
    pub amount: f32,
    pub wind_dir: [f32; 2],
    pub slot: usize,
    pub wave_height: f32,
    /// The pool's footprint in metres (xz min, max) where it has one.
    pub bounds: Option<[f32; 4]>,
    pub room_light: bool,
    /// Camera position (m, xz) and the frame's clock.
    pub eye: [f32; 2],
    pub seconds: f64,
}

/// Share of the breaking crests that throw spray: none in a breeze, all from 13 m/s.
pub(in crate::ocean) fn gate(wind: f32) -> f32 {
    let t = ((wind - 5.0) / 8.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Pool {
    fn new(device: &wgpu::Device, programs: &Programs, res: &Resources, side: u32) -> Self {
        use wgpu::BufferUsages as U;
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let count = u64::from(side * side);
        let bursts = buffer("Tidewater wind spray bursts", count * BURST_BYTES, U::STORAGE);
        let live = buffer("Tidewater wind spray live bursts", count * 4, U::STORAGE);
        let args = buffer("Tidewater wind spray draw", 16, U::STORAGE | U::INDIRECT | U::COPY_DST);
        let history = buffer("Tidewater wind mist history", u64::from(MIST_CELLS * MIST_CELLS) * 4, U::STORAGE);
        let mist = mip_texture(device, "Tidewater wind mist", MIST_CELLS, 1, 1, false);
        let params = buffer("Tidewater wind spray params", std::mem::size_of::<SprayParams>() as u64, U::UNIFORM | U::COPY_DST);
        use wgpu::BindingResource::TextureView as V;
        let update_group = group(device, "Tidewater wind spray update", &programs.update.layout, &[
            V(&res.displacement.sampled), V(&res.derivatives.sampled), res.ocean.as_entire_binding(), res.surface.as_entire_binding(),
            params.as_entire_binding(), bursts.as_entire_binding(), live.as_entire_binding(), args.as_entire_binding(),
        ]);
        let mist_group = group(device, "Tidewater wind mist", &programs.mist.layout, &[
            V(&res.displacement.sampled), V(&res.derivatives.sampled), res.ocean.as_entire_binding(), res.surface.as_entire_binding(),
            params.as_entire_binding(), history.as_entire_binding(), V(&mist.mips[0]),
        ]);
        Self { side, params, bursts, live, args, mist, update_group, mist_group, drift: None, draw_group: None }
    }
}

impl TidewaterRenderer {
    /// Compile the spray's pipelines on a worker the first time it is wanted.
    pub(super) fn request_wind_spray(&mut self, jobs: &mut crate::pipeline_jobs::PipelineJobManager, device: &wgpu::Device, wanted: bool) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        if !wanted || self.spray.programs.is_some() || self.spray.failed { return; }
        let (samples, format) = (self.pipelines.samples, self.pipelines.format);
        let key = PipelineJobKey::new(JOB_FAMILY, JOB_SLOT, hash_config(&(samples, format)));
        match jobs.take_ready::<Result<Programs, String>>(key) {
            Some(Ok(programs)) => self.spray.programs = Some(programs),
            Some(Err(error)) => {
                self.spray.failed = true;
                eprintln!("[TIDEWATER] sea spray unavailable: {error}");
            }
            None if jobs.is_failed(key) => self.spray.failed = true,
            None if !jobs.is_compiling(key) => {
                let (device, frame) = (device.clone(), self.pipelines.group0.clone());
                jobs.request(key, "Tidewater wind spray", move || Programs::build(&device, &frame, format, samples));
            }
            None => {}
        }
    }

    /// Throw this view's spray. `sea` None: no spray this frame, and with it off its memory goes.
    pub(super) fn prepare_wind_spray(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, on: bool, sea: Option<Sea>) {
        self.spray.slot = None;
        if !on { self.spray.pool = None; }
        let emit = gate(self.wind_speed);
        let (Some(sea), Some(programs)) = (sea.filter(|sea| on && emit > 0.0 && sea.wave_height > 0.05), self.spray.programs.as_ref()) else { return };
        let Some(slot) = self.slots[sea.slot].as_ref() else { return };
        let side = ((BURSTS * sea.amount).sqrt().round() as u32).max(8);
        if self.spray.pool.as_ref().is_none_or(|pool| pool.side != side) {
            self.spray.pool = Some(Pool::new(device, programs, &self.res, side));
        }
        let Some(pool) = self.spray.pool.as_mut() else { return };
        // The mist's window drifts on with the wind and stays about the camera.
        let last = pool.drift.filter(|last| (0.0..1.0).contains(&(sea.seconds - last.time)));
        let dt = last.map_or(0.0, |last| sea.seconds - last.time);
        let mut drift = Drift { offset: [0.0; 2], base: [0; 2], time: sea.seconds };
        let mut moved = [MIST_CELLS as i32; 2];
        for i in 0..2 {
            let from = last.map_or(0.0, |last| last.offset[i]);
            let on = from + f64::from(sea.wind_dir[i]) * f64::from(self.wind_speed) * MIST_DRIFT * dt;
            drift.offset[i] = on % MIST_WRAP;
            let wrapped = ((on - drift.offset[i]) / MIST_CELL_M).round() as i64;
            drift.base[i] = ((f64::from(sea.eye[i]) - drift.offset[i]) / MIST_CELL_M).floor() as i64 - i64::from(MIST_CELLS / 2);
            if let Some(last) = last {
                let gone = drift.base[i] - (last.base[i] + wrapped);
                moved[i] = gone.clamp(-i64::from(MIST_CELLS), i64::from(MIST_CELLS)) as i32;
            }
        }
        pool.drift = Some(drift);
        queue.write_buffer(&pool.params, 0, bytemuck::bytes_of(&SprayParams {
            bounds: sea.bounds.unwrap_or_default(),
            wind_dir: sea.wind_dir,
            wind: self.wind_speed,
            emit,
            mist_offset: drift.offset.map(|v| v as f32),
            mist_base: drift.base.map(|v| v as i32),
            mist_moved: moved,
            mist_dt: dt as f32,
            lift: (sea.wave_height / 3.0).sqrt().clamp(0.35, 1.4),
            cell: EXTENT_M / side as f32,
            side,
            bounded: f32::from(sea.bounds.is_some()),
            room_light: f32::from(sea.room_light),
            extent: EXTENT_M,
            waves: sea.wave_height,
            mist: sea.amount,
            _pad: 0.0,
        }));
        queue.write_buffer(&pool.args, 0, bytemuck::cast_slice(&[6 * DROPS, 0, 0, 0]));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Tidewater wind spray"), timestamp_writes: None });
        pass.set_pipeline(&programs.update.pipeline);
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, &pool.update_group, &[]);
        pass.dispatch_workgroups((side * side).div_ceil(64), 1, 1);
        pass.set_pipeline(&programs.mist.pipeline);
        pass.set_bind_group(1, &pool.mist_group, &[]);
        pass.dispatch_workgroups(MIST_CELLS.div_ceil(8), MIST_CELLS.div_ceil(8), 1);
        drop(pass);
        self.spray.slot = Some(sea.slot);
    }
}

impl OceanGpu {
    pub fn tidewater_wind_spray_active(&self) -> bool {
        self.tidewater.as_ref().is_some_and(|r| r.spray.slot.is_some())
    }

    /// The spray over the finished scene, tested against and softened by its depth.
    pub fn draw_tidewater_wind_spray(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView, resolve: Option<&wgpu::TextureView>, depth: &wgpu::TextureView) {
        let Some(r) = self.tidewater.as_mut() else { return };
        let (Some(slot), Some(programs), Some(pool)) = (r.spray.slot.and_then(|i| r.slots[i].as_ref()), r.spray.programs.as_ref(), r.spray.pool.as_mut())
            else { return };
        if pool.draw_group.as_ref().is_none_or(|(view, cloud, _)| view != depth || *cloud != r.cloud.0) {
            use wgpu::BindingResource::TextureView as V;
            pool.draw_group = Some((depth.clone(), r.cloud.0.clone(), group(device, "Tidewater wind spray draw", &programs.layout, &[
                pool.bursts.as_entire_binding(), pool.live.as_entire_binding(), V(depth), V(&r.res.sea_noise),
                r.res.query_results.as_entire_binding(), pool.params.as_entire_binding(), V(&pool.mist.sampled),
                V(&r.cloud.0), r.cloud.1.as_entire_binding(),
            ])));
        }
        let Some((_, _, bind)) = pool.draw_group.as_ref() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Tidewater wind spray"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None, // read-only: the fragments read it too
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &slot.group0, &[]);
        pass.set_bind_group(1, bind, &[]);
        pass.set_pipeline(&programs.draw_mist);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&programs.draw_drops);
        pass.draw_indirect(&pool.args, 0);
    }
}
