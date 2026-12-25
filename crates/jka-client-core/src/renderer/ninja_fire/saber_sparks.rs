//! Sparks of the enhanced saber marks: the Ninja fire ember simulation
//! (`embers.rs`) with its saber recipes, one pool per blade that is cutting.
//! Drawn with `effects/saber_sparks.slang`, which colours them as cooling
//! metal. Unavailable (stock sparks only) in builds without the curl field.
use crate::renderer::slang_source::{slang_file, SlangSource};
use crate::saber_melt::MeltContact;
use glam::{Mat4, Vec3};

use super::embers::{EmberCompute, EmberFrame, ParticlePool, PoolKind};
use super::{flame_pipeline, resolve_scopes, FlameTarget, ADDITIVE_SPRITES};

/// Blades that throw sparks at the same time.
const POOLS: usize = 4;
/// World length per authored length; see the recipes in ninja_embers.slang.
const SCALE: f32 = 0.2;
const SPRITE_MULTIPLIER: f32 = 1.0;
/// Longest spark lifetime: a pool runs this long after its blade left.
const COAST_SECONDS: f32 = 1.4;

struct Pool {
    stroke: Option<u32>,
    pool: ParticlePool,
    anchor: Vec3,
    idle: f32,
}

pub(in crate::renderer) struct SaberSparks {
    compute: EmberCompute,
    curl: wgpu::TextureView,
    view: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipelines: Vec<(FlameTarget, wgpu::RenderPipeline)>,
    pools: Vec<Pool>,
    time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SparkView {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
}

impl SaberSparks {
    /// Pipelines for the scene and the glow source. Runs on the preparation worker.
    pub(in crate::renderer) fn new(device: &wgpu::Device, queue: &wgpu::Queue, targets: &[FlameTarget]) -> Result<Self, String> {
        let compute = EmberCompute::new(device, queue)?;
        let curl = compute.curl32.clone().ok_or("TilingCurl32 is not in this build")?;
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Saber spark view"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
                },
                count: None,
            }],
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Saber spark view"),
            size: std::mem::size_of::<SparkView>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Saber spark view"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Saber sparks"),
            bind_group_layouts: &[Some(&layout), Some(&compute.draw_layout)],
            immediate_size: 0,
        });
        let shader = SlangSource::new(slang_file!("effects/saber_sparks"));
        let pipelines = targets.iter().map(|&target| (target, flame_pipeline(
            device, &pipeline_layout, &shader, target, "saber_spark_vertex", &[], "saber_spark_fragment", ADDITIVE_SPRITES,
        ))).collect();
        resolve_scopes(memory, validation)?;
        Ok(Self { compute, curl, view, group, pipelines, pools: Vec::new(), time: 0.0 })
    }

    /// Simulation for this frame. `contacts` are the blades touching a wall now.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn encode(
        &mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        contacts: &[MeltContact], view_proj: Mat4, camera: Vec3, dt: f32,
    ) {
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        for contact in contacts {
            let anchor = Vec3::from_array(crate::scene::render_position(contact.origin));
            let index = self.pools.iter().position(|p| p.stroke == Some(contact.stroke))
                .or_else(|| self.pools.iter().position(|p| p.stroke.is_none()));
            let index = match index {
                Some(index) => index,
                None if self.pools.len() < POOLS => {
                    let seed = 0x9e37_79b9_u32.wrapping_mul(self.pools.len() as u32 + 1);
                    match ParticlePool::new(device, queue, &self.compute, &self.curl, PoolKind::SaberSparks, anchor, SCALE, seed) {
                        Ok(pool) => {
                            pool.set_sprite_multiplier(queue, SPRITE_MULTIPLIER);
                            self.pools.push(Pool { stroke: None, pool, anchor, idle: 0.0 });
                            self.pools.len() - 1
                        }
                        Err(error) => {
                            log::warn!("[SABER MARKS] spark pool failed: {error}");
                            continue;
                        }
                    }
                }
                None => continue,
            };
            let pool = &mut self.pools[index];
            if pool.stroke != Some(contact.stroke) {
                pool.stroke = Some(contact.stroke);
                pool.pool.teleport();
            }
            pool.anchor = anchor;
            pool.pool.set_launch_normal(Vec3::from_array(contact.normal));
        }
        for pool in &mut self.pools {
            let cutting = pool.stroke.is_some_and(|stroke| contacts.iter().any(|c| c.stroke == stroke));
            if cutting {
                pool.idle = 0.0;
            } else {
                pool.stroke = None;
                pool.idle += dt;
            }
            if pool.idle > COAST_SECONDS {
                continue;
            }
            pool.pool.encode(device, queue, encoder, &self.compute, &EmberFrame {
                anchor: pool.anchor, camera, fuel: if cutting { 1.0 } else { 0.0 }, time: self.time, dt,
                wind_cm_s: [0.0; 3], brushes: None,
            });
        }
        if self.active() {
            queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&SparkView {
                view_proj: view_proj.to_cols_array_2d(),
                eye: camera.extend(1.0).to_array(),
            }));
        }
    }

    /// Sparks are in the air.
    pub(in crate::renderer) fn active(&self) -> bool {
        self.pools.iter().any(|p| p.idle <= COAST_SECONDS)
    }

    pub(in crate::renderer) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, target: FlameTarget) {
        if !self.active() { return; }
        let Some((_, pipeline)) = self.pipelines.iter().find(|(t, _)| *t == target) else { return };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        for pool in self.pools.iter().filter(|p| p.idle <= COAST_SECONDS) {
            pool.pool.draw(pass);
        }
    }
}
