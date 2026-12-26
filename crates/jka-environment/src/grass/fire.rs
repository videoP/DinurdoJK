//! Scorched ground under burning grass (`r_grassBurning`), and the light of the flames
//! over it (flames.rs). HOST ADDITION: the demo's grass does not burn. DinurdoJK-ninja
//! docs/GRASS.md.
use super::burn::{self, Flame, Scorch, FLAME_MS};
use super::flames::FlameFront;
use super::ninja_clumps::{entry, fog_defines, opaque_depth, poll, sampler_ty, scoped, storage_ty, uniform_ty, Slot, CAMERA, RECEIVER};
use super::texture_entry;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::renderer::TransientLight;
use crate::slang_runtime::Stage;
use glam::{Mat4, Vec3};

const UNIFORM_BYTES: u64 = 32;
/// Burnt cells of the ground that are drawn.
const MAX_SCORCHED: usize = 40_960;
const MAX_LIGHTS: usize = 4;
const GROUPS: &[&[u32]] = &[CAMERA, &[0, 1, 2, 3, 4], &[0], RECEIVER];

/// The flames' images, decoded and uploaded by the host.
pub struct FireMedia {
    pub simulation: [Option<wgpu::TextureView>; jka_ninja::FLAME_SIM_IMAGES],
    pub detail: wgpu::TextureView,
}

pub(super) struct GrassFire {
    source: &'static str,
    pub(super) front: FlameFront,
    pipeline: Slot<wgpu::RenderPipeline>,
    target: Option<(wgpu::TextureFormat, u32, bool)>,
    layout: wgpu::PipelineLayout,
    material_layout: wgpu::BindGroupLayout,
    material: Option<wgpu::BindGroup>,
    ground_group: wgpu::BindGroup,
    ground_buffer: wgpu::Buffer,
    ground_cells: u32,
    burn_field: wgpu::TextureView,
    uniform: wgpu::Buffer,
    globals: wgpu::Buffer,
    wrap: wgpu::Sampler,
    last_time: Option<i32>,
}

impl GrassFire {
    pub(super) fn new(
        device: &wgpu::Device, [source, flames]: [&'static str; 2], globals: &wgpu::Buffer, burn_field: &wgpu::TextureView,
        camera_layout: &wgpu::BindGroupLayout, receiver_layout: &wgpu::BindGroupLayout,
    ) -> Self {
        let vf = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let bind_layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let material_layout = bind_layout("Burnt ground material", &[
            entry(0, vf, uniform_ty()), entry(1, vf, uniform_ty()), entry(2, vf, sampler_ty()), texture_entry(3), burn::layout_entry(4),
        ]);
        let ground_layout = bind_layout("Burnt ground", &[entry(0, wgpu::ShaderStages::VERTEX, storage_ty(true))]);
        let buffer = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });
        let ground_buffer = buffer("Burnt ground", (MAX_SCORCHED * std::mem::size_of::<Scorch>()) as u64, wgpu::BufferUsages::STORAGE);
        Self {
            source, front: FlameFront::new(device, flames),
            pipeline: Slot::Pending, target: None,
            layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Burnt ground"),
                bind_group_layouts: &[Some(camera_layout), Some(&material_layout), Some(&ground_layout), Some(receiver_layout)],
                immediate_size: 0,
            }),
            ground_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Burnt ground"), layout: &ground_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: ground_buffer.as_entire_binding() }],
            }),
            ground_buffer, ground_cells: 0, burn_field: burn_field.clone(),
            material_layout, material: None,
            uniform: buffer("Burnt ground uniform", UNIFORM_BYTES, wgpu::BufferUsages::UNIFORM),
            globals: globals.clone(),
            wrap: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Burnt ground wrap"),
                address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            last_time: None,
        }
    }

    /// Made ready on job threads when the map starts, not at the first explosion.
    pub(super) fn ensure(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, target: (wgpu::TextureFormat, u32, bool), burning: bool,
        load: impl FnOnce() -> Result<FireMedia, String> + Send + 'static,
    ) {
        self.front.ensure(jobs, device, burning, load);
        if self.target != Some(target) {
            self.target = Some(target);
            self.pipeline = Slot::Pending;
        }
        let (job_device, source, layout) = (device.clone(), self.source, self.layout.clone());
        poll(&mut self.pipeline, jobs, PipelineJobKey::new("grass-fire-draw", 0, hash_config(&target)), "burnt ground", move ||
            build_pipeline(&job_device, source, &layout, target));
        if let (None, Some(media)) = (&self.material, self.front.media()) {
            let view = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
            self.material = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Burnt ground material"), layout: &self.material_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.wrap) },
                    view(3, media.simulation[0].as_ref().unwrap_or(&media.detail)), view(4, &self.burn_field),
                ],
            }));
        }
    }

    /// `wind`: render xz, units/s; `window`: burn_params.
    pub(super) fn prepare(&mut self, queue: &wgpu::Queue, flames: &[Flame], now: i32, eye: Vec3, view_proj: Mat4, wind: [f32; 2], window: [f32; 4]) {
        let delta = self.last_time.replace(now).map_or(0, |last| now.saturating_sub(last)).clamp(0, 100) as f32 * 0.001;
        // The noises repeat; keep the clock small enough for f32.
        let seconds = now.rem_euclid(1_000_000) as f32 * 0.001;
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&[[seconds, 0.0, 0.0, 0.0], window]));
        let forward = view_proj.row(3);
        self.front.prepare(flames, now, delta, eye, Vec3::new(forward.x, forward.y, forward.z), wind);
    }

    /// The burnt ground, and how much of it was uploaded already.
    pub(super) fn prepare_ground(&mut self, queue: &wgpu::Queue, (cells, kept): (&[Scorch], usize)) {
        let cells = &cells[..cells.len().min(MAX_SCORCHED)];
        self.ground_cells = cells.len() as u32;
        let Some(new) = cells.get(kept..).filter(|new| !new.is_empty()) else { return };
        queue.write_buffer(&self.ground_buffer, (kept * std::mem::size_of::<Scorch>()) as u64, bytemuck::cast_slice(new));
    }

    /// Over the finished ground with its decals; the stubble stands out by depth. True if
    /// anything was drawn (the caller's bindings are gone).
    pub(super) fn draw_ground(&self, pass: &mut wgpu::RenderPass<'_>, camera: &wgpu::BindGroup, receiver: &wgpu::BindGroup) -> bool {
        let (Slot::Ready(pipeline), Some(material)) = (&self.pipeline, &self.material) else { return false };
        if self.ground_cells == 0 { return false; }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, material, &[]);
        pass.set_bind_group(2, &self.ground_group, &[]);
        pass.set_bind_group(3, receiver, &[]);
        pass.draw(0..6, 0..self.ground_cells);
        true
    }

    /// Nothing is drawn from before a seek or a map change.
    pub(super) fn clear(&mut self) {
        self.front.clear();
        self.ground_cells = 0;
        self.last_time = None;
    }
}

/// The largest groups of flames as point lights.
pub(super) fn lights(flames: &[Flame], now: i32, out: &mut Vec<TransientLight>) {
    const GROUP: f32 = 224.0;
    let mut groups = std::collections::BTreeMap::<[i32; 3], (f32, Vec3)>::new();
    for flame in flames {
        let age = now - flame.ignition;
        if !(0..FLAME_MS).contains(&age) { continue; }
        let t = age as f32 / FLAME_MS as f32;
        let weight = (t * 6.0).min(1.0) * (1.0 - super::smoothstep(0.55, 1.0, t)) * flame.size;
        let group = groups.entry(flame.position.to_array().map(|v| (v / GROUP).floor() as i32)).or_default();
        group.0 += weight;
        group.1 += flame.position * weight;
    }
    let mut groups: Vec<_> = groups.into_values().filter(|(weight, _)| *weight > 0.2).collect();
    groups.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for (index, (weight, sum)) in groups.into_iter().take(MAX_LIGHTS).enumerate() {
        let time = now.rem_euclid(1_000_000) as f32 * 0.001 + index as f32 * 17.0;
        let flicker = 0.88 + 0.08 * (time * 11.3).sin() + 0.06 * (time * 23.7).sin();
        out.push(TransientLight {
            kind: jka_render_core::effects::FxLightKind::AuthoredEffect,
            position: (sum / weight + Vec3::Y * 60.0).to_array(),
            color: [1.0, 0.42, 0.11],
            radius: 420.0,
            source_radius: 0.0,
            intensity: (weight / 18.0).min(1.6) * flicker,
            radial_exponent: None,
            spot: None,
            segment: None,
            blade_segments: None,
        });
    }
}

fn build_pipeline(
    device: &wgpu::Device, source: &str, layout: &wgpu::PipelineLayout, (format, samples, legacy_fog): (wgpu::TextureFormat, u32, bool),
) -> Result<wgpu::RenderPipeline, String> {
    let stage = |entry, stage| crate::renderer::prepare_slang_stage(device, source, entry, stage, &fog_defines(legacy_fog), GROUPS, (1, 1, 1));
    let (vs, fs) = (stage("gf_ground_vs", Stage::Vertex)?, stage("gf_ground_fs", Stage::Fragment)?);
    let cache = crate::pipeline_cache::get();
    let mut depth = opaque_depth();
    depth.depth_write_enabled = Some(false);
    scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Burnt ground"),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some("gf_ground_vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: Some(depth),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &fs, entry_point: Some("gf_ground_fs"), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR,
            })],
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    }))
}
