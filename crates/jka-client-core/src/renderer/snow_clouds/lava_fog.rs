//! `r_lavaSteam 4`: the ground fog's look over promoted lava. It shares the noise and
//! the wind drift with ground_fog.rs. The lava plane and its exposure mask stand in for the
//! weather field, so it needs no fluid step, bodies, window around the player or worker;
//! one box per lava body is drawn and marched (lava_fog.slang). The lava lights it from
//! below through a small blurred map of its melt.
use super::{
    bind, color_pass, depth, linear_sampler, pipeline, sampler, texture, uniform, uniform_buffer,
    CloudView, PassDesc, Slot, TargetKey, OVER,
};
use super::ground_fog::{noise_texture, pan_layers, DRIFT, LAYERS, UNITS};
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::ninja_lava::{exposure::LavaExposure, LavaFace};
use crate::renderer::{Mat4, Vec2, Vec3};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use wgpu::util::DeviceExt as _;

const SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/lava_fog.slang"));
const BINDINGS: &[u32] = &[0, 1, 2, 3, 4, 5, 6];
const GLOW_BINDINGS: &[u32] = &[5, 7];
const GLOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Side of the glow map: one repeat of the lava tile, 25 m, in texels.
const GLOW_SIDE: u32 = 64;
const MAX_BODIES: usize = crate::renderer::ninja_lava_steam::MAX_BOXES;
/// Height of the layer in metres; its hills reach 1.2 times that.
const HEIGHT: f32 = 1.0;
/// Share of the lava under thick banks.
const COVERAGE: f32 = 0.38;
/// Per metre.
const DENSITY: f32 = 0.75;
/// Way from the shore to full fog, map units; shorter in pools that are not that wide.
const SHORE_FADE: f32 = 256.0;
/// Light on the steam besides the melt's, linear, and the share of the map's light.
const COLOR: Vec3 = Vec3::new(0.15, 0.12, 0.11);
const MAP_LIGHT: f32 = 0.15;
/// It drifts at least this fast, m/s, so that it stays alive in still air.
const BREEZE: f32 = 0.35;
/// Climbing strands: repeats per metre and lean, as in the shader, and speed, m/s.
const CLIMB_SCALE: f32 = 0.35;
const CLIMB_LEAN: Vec2 = Vec2::new(0.6, 0.8);
const CLIMB_SPEED: f32 = 0.3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Body {
    lo: [f32; 4],
    hi: [f32; 4],
    grid: [f32; 4],
    dims: [u32; 4],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    hill_pan: [f32; 4],
    cover_pan: [f32; 4],
    wisp_pan: [f32; 4],
    shape: [f32; 4],
    glow: [f32; 4],
    bodies: [Body; MAX_BODIES],
}

struct Pipelines {
    glow: wgpu::RenderPipeline,
    draw: wgpu::RenderPipeline,
}

struct Gpu {
    key: TargetKey,
    /// The lava the mask was made for.
    exposure: Arc<LavaExposure>,
    layout: wgpu::BindGroupLayout,
    glow_layout: wgpu::BindGroupLayout,
    pipelines: Slot<Pipelines>,
    glow: wgpu::TextureView,
    view: wgpu::Buffer,
    params: wgpu::Buffer,
    mask: wgpu::Buffer,
    noise: wgpu::TextureView,
    repeat: wgpu::Sampler,
}

/// Allocated while the mode is on and lava has been in view.
#[derive(Default)]
pub(in crate::renderer) struct LavaFog {
    /// Drawn this frame.
    pub(in crate::renderer) active: bool,
    gpu: Option<Box<Gpu>>,
    count: u32,
    clock: Option<f32>,
    pans: [Vec2; LAYERS.len()],
    /// Repeats the strands have climbed.
    climb: f32,
}

impl LavaFog {
    /// Top of the fog over the lava plane, map units.
    pub(in crate::renderer) const TOP: f32 = 1.2 * HEIGHT * UNITS;

    /// Nothing is drawn farther away, map units.
    pub(in crate::renderer) const RANGE: f32 = 3072.0;

    /// `bodies`: exposure body and map light (0..1) of each visible one. `wind` along
    /// render x and z, map units per second. `melt`: its red light. `tile`: `ninja_lava::lights::tile_mapping`.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn prepare(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, jobs: &mut PipelineJobManager, key: TargetKey,
        exposure: &Arc<LavaExposure>, faces: &[LavaFace], bodies: impl Iterator<Item = (usize, Vec3)>, melt: Vec3,
        eye: Vec3, wind: [f32; 2], seconds: f32, tile: [f32; 3],
    ) {
        const RANGE: f32 = LavaFog::RANGE;
        self.active = false;
        if self.gpu.as_ref().is_none_or(|gpu| gpu.key != key || !Arc::ptr_eq(&gpu.exposure, exposure)) {
            self.gpu = Some(Box::new(Gpu::new(device, queue, key, exposure, faces)));
        }
        self.drift(wind, seconds);
        let Some(gpu) = &mut self.gpu else { return };
        if !gpu.ready(device, jobs) { return; }

        let mut params = Params::zeroed();
        params.hill_pan = [self.pans[0].x, self.pans[0].y, self.pans[1].x, self.pans[1].y];
        let climb = CLIMB_LEAN * self.climb;
        params.cover_pan = [self.pans[2].x, self.pans[2].y, climb.x, climb.y];
        params.wisp_pan = [self.pans[3].x, self.pans[3].y, 0.0, 0.0];
        params.shape = [DENSITY, COVERAGE, HEIGHT, RANGE];
        params.glow = [tile[0], tile[1], tile[2], 0.0];
        self.count = 0;
        for (index, light) in bodies.take(MAX_BODIES) {
            let body = &exposure.bodies[index];
            let lo = Vec3::new(body.open_min[0].max(eye.x - RANGE), body.plane, body.open_min[1].max(eye.z - RANGE));
            let hi = Vec3::new(body.open_max[0].min(eye.x + RANGE), body.plane + Self::TOP, body.open_max[1].min(eye.z + RANGE));
            if lo.cmpge(hi).any() { continue; }
            let grid = body.grid;
            params.bodies[self.count as usize] = Body {
                lo: lo.extend(0.0).to_array(),
                hi: hi.extend(0.0).to_array(),
                grid: [grid.origin[0], grid.origin[1], grid.cell, body.plane],
                dims: [grid.dims[0], grid.dims[1], grid.offset, 0],
                color: (COLOR + light * MAP_LIGHT + melt).extend(0.0).to_array(),
            };
            self.count += 1;
        }
        if self.count == 0 { return; }
        queue.write_buffer(&gpu.params, 0, bytemuck::bytes_of(&params));
        self.active = true;
    }

    fn drift(&mut self, wind: [f32; 2], seconds: f32) {
        let dt = self.clock.replace(seconds).map_or(0.0, |last| (seconds - last).clamp(0.0, 0.25));
        let wind = Vec2::from_array(wind) * DRIFT;
        let least = BREEZE * UNITS;
        let wind = if wind.length() < least { wind.try_normalize().unwrap_or(CLIMB_LEAN) * least } else { wind };
        pan_layers(&mut self.pans, dt, wind);
        // Five repeats are whole ones along both axes of the lean.
        self.climb = (self.climb + CLIMB_SPEED * CLIMB_SCALE * dt).rem_euclid(5.0);
    }

    /// Before the colour passes, after the lava's own step: the view and the glow map.
    /// `tile` is the lava's live tile map.
    pub(in crate::renderer) fn encode(
        &self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, tile: &wgpu::TextureView,
        view_proj: Mat4, camera: Vec3,
    ) {
        let Some(gpu) = &self.gpu else { return };
        let Slot::Ready(pipelines) = &gpu.pipelines else { return };
        queue.write_buffer(&gpu.view, 0, bytemuck::bytes_of(&CloudView::new(view_proj, camera)));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lava fog glow"), layout: &gpu.glow_layout, entries: &[
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&gpu.repeat) },
                bind(7, tile),
            ],
        });
        let mut pass = color_pass(encoder, "Lava fog glow", &gpu.glow, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&pipelines.glow);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub(in crate::renderer) fn draw(
        &self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, scene: &wgpu::TextureView, depth: &wgpu::TextureView,
    ) {
        let Some(gpu) = &self.gpu else { return };
        let Slot::Ready(pipelines) = &gpu.pipelines else { return };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Lava ground fog"), layout: &gpu.layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: gpu.view.as_entire_binding() },
                bind(1, depth),
                wgpu::BindGroupEntry { binding: 2, resource: gpu.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: gpu.mask.as_entire_binding() },
                bind(4, &gpu.noise),
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&gpu.repeat) },
                bind(6, &gpu.glow),
            ],
        });
        let mut pass = color_pass(encoder, "Lava ground fog", scene, wgpu::LoadOp::Load);
        pass.set_pipeline(&pipelines.draw);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..36, 0..self.count);
    }
}

/// Turns cells (open where > 0) into their distance to the nearest one that is not, off
/// the grid included: 0..1 over `fade` cells, or over the widest part if that is less.
fn shore_fade(cells: &mut [f32], width: usize, fade: f32) {
    let height = cells.len() / width;
    let reach = fade.ceil() as i32;
    // Along x, then the nearest over the rows around.
    let mut along = vec![0; cells.len()];
    for (row, out) in cells.chunks_exact(width).zip(along.chunks_exact_mut(width)) {
        let mut run = 0;
        for (cell, out) in row.iter().zip(out.iter_mut()) {
            run = if *cell > 0.0 { (run + 1).min(reach) } else { 0 };
            *out = run;
        }
        run = 0;
        for out in out.iter_mut().rev() {
            run = (*out).min(run + 1);
            *out = run;
        }
    }
    let mut widest = 1.0_f32;
    for (i, cell) in cells.iter_mut().enumerate() {
        let (x, z) = (i % width, (i / width) as i32);
        let nearest = (-reach..=reach).map(|dz| {
            let row = z + dz;
            let dx = if (0..height as i32).contains(&row) { along[row as usize * width + x] } else { 0 };
            dx * dx + dz * dz
        }).min().unwrap_or(0);
        *cell = (nearest as f32).sqrt();
        widest = widest.max(*cell);
    }
    let fade = fade.min(widest);
    for cell in cells { *cell = (*cell / fade).min(1.0); }
}

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, key: TargetKey, exposure: &Arc<LavaExposure>, faces: &[LavaFace]) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lava ground fog"), entries: &[
                uniform(0), depth(1, key.1 > 1), uniform(2),
                super::entry(3, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None,
                }),
                texture(4), sampler(5), texture(6),
            ],
        });
        let glow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Lava fog glow"), entries: &[sampler(5), texture(7)],
        });
        let glow = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Lava fog glow"),
            size: wgpu::Extent3d { width: GLOW_SIDE, height: GLOW_SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: GLOW_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        }).create_view(&Default::default());
        // From the heat haze's mask: the steam's open cells that have lava in them.
        let mut cells = exposure.haze_cells(faces);
        for body in &exposure.bodies {
            let [width, height] = body.grid.dims.map(|d| d as usize);
            shore_fade(&mut cells[body.grid.offset as usize..][..width * height], width, SHORE_FADE / body.grid.cell);
        }
        if cells.is_empty() { cells.push(0.0); }
        let mask = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Lava ground fog exposure"), contents: bytemuck::cast_slice(&cells), usage: wgpu::BufferUsages::STORAGE,
        });
        Self {
            key, exposure: Arc::clone(exposure), layout, glow_layout, glow, pipelines: Slot::Pending,
            view: uniform_buffer(device, "Lava ground fog view", size_of::<CloudView>()),
            params: uniform_buffer(device, "Lava ground fog", size_of::<Params>()),
            mask, noise: noise_texture(device, queue), repeat: linear_sampler(device, wgpu::AddressMode::Repeat),
        }
    }

    fn ready(&mut self, device: &wgpu::Device, jobs: &mut PipelineJobManager) -> bool {
        if matches!(self.pipelines, Slot::Pending) {
            let job = PipelineJobKey::new("lava ground fog", 0, hash_config(&self.key));
            match jobs.take_ready::<Result<Pipelines, String>>(job) {
                Some(Ok(ready)) => self.pipelines = Slot::Ready(ready),
                Some(Err(error)) => {
                    log::warn!("[NINJA LAVA] ground fog steam unavailable ({error})");
                    self.pipelines = Slot::Failed;
                }
                None => {
                    let [layout, glow_layout] = [&self.layout, &self.glow_layout].map(|layout| {
                        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                            label: Some("Lava ground fog"), bind_group_layouts: &[Some(layout)], immediate_size: 0,
                        })
                    });
                    let (device, (format, samples)) = (device.clone(), self.key);
                    jobs.request(job, "lava ground fog", move || Ok::<_, String>(Pipelines {
                        glow: pipeline(&device, PassDesc {
                            source: SOURCE, entries: ["lava_glow_vs", "lava_glow_fs"], bindings: GLOW_BINDINGS, layout: &glow_layout, vertices: &[],
                            format: GLOW_FORMAT, blend: None, cull: None, samples: 1,
                        })?,
                        draw: pipeline(&device, PassDesc {
                            source: SOURCE, entries: ["lava_fog_vs", "lava_fog_fs"], bindings: BINDINGS, layout: &layout, vertices: &[],
                            format, blend: Some(OVER), cull: None, samples,
                        })?,
                    }));
                }
            }
        }
        matches!(self.pipelines, Slot::Ready(_))
    }
}

#[cfg(test)]
mod tests {
    use super::shore_fade;

    #[test]
    fn the_fog_fades_from_every_shore_and_fills_narrow_pools() {
        // 9 x 9 of lava with a pillar beside the middle.
        let mut cells = vec![1.0; 81];
        cells[4 * 9 + 6] = -1.0;
        shore_fade(&mut cells, 9, 4.0);
        let at = |x: usize, z: usize| cells[z * 9 + x];
        assert_eq!(at(6, 4), 0.0);
        assert!(at(0, 4) < at(1, 4) && at(1, 4) < at(2, 4));
        assert_eq!(at(5, 4), at(0, 4));
        assert!((at(3, 1) - at(1, 3)).abs() < 1.0e-6);
        let mut narrow = vec![1.0; 27];
        shore_fade(&mut narrow, 9, 8.0);
        assert_eq!(narrow[9 + 4], 1.0);
    }
}
