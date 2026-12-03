//! Developer lava/slime patches (`spawnlava` / `spawnslime`): the shared
//! hydraulic solver's surface drawn with the authored material (patch.wgsl):
//! `ninja_lava_surface_with_sim` / `acid_shade_with_sim` with the idle trail
//! texel and the solved velocity as the graph's SimVelocity (its flow-map
//! motion input). Bubbles/upwelling are procedural GPU events with the
//! authored profiles.
//!
//! The material state (tile field, clock, uniform, textures) is the kind's
//! `NinjaLavaState`, advanced by `encode_ninja_lava` whether or not authored
//! sheets exist; a patch never claims authored BSP faces (`ACTIVE` /
//! `SLIME_ACTIVE` stay with the authored mesh). Geometry is the river's own:
//! the camera-window block list and, for sparse rivers, the water-mesh
//! quadtree tiles. Resources and pipelines are created on the first frame a
//! patch of the kind exists and released with the material.
use super::{LavaGpu, NinjaLavaState};
use crate::renderer::Renderer;
use crate::river_runtime::{FluidKind, LiveRiver};

/// Patch-only inputs (group 3): the event strengths.
pub(super) struct PatchResources {
    params: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
}

pub(super) struct PatchPipelines {
    /// World pass colour format, authored-glow format, sample count.
    target: (wgpu::TextureFormat, wgpu::TextureFormat, u32),
    surface: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    far_surface: wgpu::RenderPipeline,
    far_glow: wgpu::RenderPipeline,
}

pub(super) fn kind_of(acid: bool) -> FluidKind {
    if acid { FluidKind::Slime } else { FluidKind::Lava }
}

impl Renderer {
    /// Per frame while patches of this kind exist, before `encode_ninja_lava`
    /// borrows the state: resources, pipelines for `target`, event strengths.
    pub(super) fn prepare_fluid_patch(&mut self, acid: bool, target: (wgpu::TextureFormat, wgpu::TextureFormat, u32)) {
        let result = self.ensure_fluid_patch(acid, target);
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        match result {
            Ok(()) => {
                let Some(resources) = state.gpu.as_ref().and_then(|gpu| gpu.patch_resources.as_ref()) else { return; };
                // Authored update_activity strengths: slime upwelling is .35 of its bubbles.
                let (bubble, upwell) = if acid {
                    let s = super::slime_bubbles();
                    (s, s * 0.35)
                } else {
                    (super::bubbles(), super::upwelling())
                };
                self.queue.write_buffer(&resources.params, 0, bytemuck::cast_slice(&[bubble, upwell, 0.0f32, 0.0]));
            }
            Err(error) => {
                let kind = kind_of(acid);
                eprintln!("[NINJA FLUID] {}: {} patch material failed ({error}); drawing the water hydraulic preview instead",
                    kind.command(), kind.label());
                if let Some(gpu) = state.gpu.as_mut() {
                    gpu.patch = None;
                    gpu.patch_resources = None;
                }
                state.patch_failed = true;
                state.dynamic = false;
            }
        }
    }

    fn ensure_fluid_patch(&mut self, acid: bool, target: (wgpu::TextureFormat, wgpu::TextureFormat, u32)) -> Result<(), String> {
        let state = if acid { &self.ninja_slime } else { &self.ninja_lava };
        let Some(gpu) = state.gpu.as_ref() else { return Ok(()); };
        if gpu.patch_resources.is_none() {
            let resources = self.create_patch_resources()?;
            let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
            if let Some(gpu) = state.gpu.as_mut() {
                gpu.patch_resources = Some(resources);
            }
        }
        let water = self.river_surface.as_ref().ok_or("river resources are not ready")?;
        let state = if acid { &mut self.ninja_slime } else { &mut self.ninja_lava };
        let Some(gpu) = state.gpu.as_mut() else { return Ok(()); };
        ensure_pipelines(gpu, &self.device, &self.camera_layout, water, target, acid)
    }

    fn create_patch_resources(&self) -> Result<PatchResources, String> {
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let params = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ninja fluid patch params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja fluid patch"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja fluid patch"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() }],
        });
        jka_river::river_ninja::checked_scope(scope)?;
        Ok(PatchResources { params, layout, group })
    }
}

/// Builds the patch pipelines for `target` once (per kind, per target).
fn ensure_pipelines(
    gpu: &mut LavaGpu,
    device: &wgpu::Device,
    camera_layout: &wgpu::BindGroupLayout,
    water: &crate::river_surface::RiverSurface,
    target: (wgpu::TextureFormat, wgpu::TextureFormat, u32),
    acid: bool,
) -> Result<(), String> {
    if gpu.patch.as_ref().is_some_and(|p| p.target == target) {
        return Ok(());
    }
    let resources = gpu.patch_resources.as_ref().ok_or("patch resources missing")?;
    let material = jka_ninja::lava_material_wgsl().ok_or("Fluid Ninja is not included in this build")?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(if acid { "Ninja slime hydraulic patch" } else { "Ninja lava hydraulic patch" }),
        source: wgpu::ShaderSource::Wgsl(format!(
            "{material}\nconst FLUID_ACID: bool = {acid};\nconst FLUID_RIVER_CM: f32 = {:?};\nconst FLUID_BLOCK: u32 = {}u;\n{}\n{}\n{}\n{}\n{}",
            jka_water::river::CENTIMETRES_PER_MAP_UNIT,
            jka_river::river_blocks::BLOCK,
            include_str!("../ninja_lava.wgsl"),
            include_str!("../ninja_slime.wgsl"),
            jka_water::river::NORMAL_CODEC,
            jka_water::river::EDGE,
            include_str!("patch.wgsl"),
        ).into()),
    });
    let layout = |label, geometry| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(camera_layout), Some(&gpu.group_layout), Some(geometry), Some(&resources.layout)],
        immediate_size: 0,
    });
    let near_layout = layout("Ninja fluid patch window", water.body_layout());
    let far_layout = layout("Ninja fluid patch far tiles", water.far_layout());
    let far_buffers = [Some(jka_river::river_far::vertex_layout())];
    let pipeline = |label: &str, layout: &wgpu::PipelineLayout, vertex: &str, buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
        fragment: &str, format: wgpu::TextureFormat, depth_write: bool| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(vertex),
                buffers,
                compilation_options: Default::default(),
            },
            // Two-sided; the river grid and water-mesh tiles wind clockwise
            // seen from above, so the top is the front face.
            primitive: wgpu::PrimitiveState { front_face: wgpu::FrontFace::Cw, cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::renderer::depth_format(),
                depth_write_enabled: Some(depth_write),
                depth_compare: Some(crate::renderer::camera_depth_compare()),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: target.2, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    // Same pass states as the authored sheet: opaque with depth write, and the
    // authored-glow source (emissive only, depth tested, no write).
    let surface = pipeline("Ninja fluid patch (BLEND_Opaque)", &near_layout, "fluid_patch_vertex", &[],
        "fluid_patch_fragment", target.0, true);
    let glow = pipeline("Ninja fluid patch authored-glow source", &near_layout, "fluid_patch_vertex", &[],
        "fluid_patch_glow_fragment", target.1, false);
    let far_surface = pipeline("Ninja fluid patch far tiles (BLEND_Opaque)", &far_layout, "fluid_patch_far_vertex", &far_buffers,
        "fluid_patch_far_fragment", target.0, true);
    let far_glow = pipeline("Ninja fluid patch far tiles authored-glow source", &far_layout, "fluid_patch_far_vertex", &far_buffers,
        "fluid_patch_far_glow_fragment", target.1, false);
    jka_river::river_ninja::checked_scope(scope)?;
    gpu.patch = Some(PatchPipelines { target, surface, glow, far_surface, far_glow });
    Ok(())
}

/// Draws every live patch of `state`'s kind inside a world colour pass (main
/// scene, or the authored-glow source with `glow`). Changes groups 0..3 and
/// the vertex/index buffers; leaves world geometry bound again. The caller
/// restores group 2 where the pass continues with world batches.
pub(in crate::renderer) fn draw_fluid_patches<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    state: &'a NinjaLavaState,
    rivers: &'a [LiveRiver],
    water: Option<&'a crate::river_surface::RiverSurface>,
    camera_bind_group: &'a wgpu::BindGroup,
    world: &'a crate::renderer::WorldGpu,
    glow: bool,
) -> bool {
    if !state.dynamic {
        return false;
    }
    let (Some(gpu), Some(water)) = (state.gpu.as_ref(), water) else { return false; };
    let (Some(pipelines), Some(resources)) = (gpu.patch.as_ref(), gpu.patch_resources.as_ref()) else { return false; };
    let kind = kind_of(state.acid);
    let material = state.trail.bind_group.as_ref().unwrap_or(&gpu.bind_group);
    let mut drawn = false;
    for river in rivers.iter().filter(|r| r.kind() == kind && r.draw_enabled()) {
        if let (Some(body), Some(cull)) = (river.body_group(), river.block_cull()) {
            pass.set_pipeline(if glow { &pipelines.glow } else { &pipelines.surface });
            pass.set_bind_group(0, camera_bind_group, &[]);
            pass.set_bind_group(1, material, &[]);
            pass.set_bind_group(2, body, &[]);
            pass.set_bind_group(3, &resources.group, &[]);
            pass.set_index_buffer(water.block_pipelines().indices.slice(..), wgpu::IndexFormat::Uint32);
            for record in 0..cull.records() {
                pass.draw_indexed_indirect(&cull.args, record * 5 * std::mem::size_of::<u32>() as u64);
            }
            drawn = true;
        }
        // Sparse rivers: water-mesh tiles beyond the camera window.
        let Some(far) = river.far_mesh() else { continue; };
        let Some(group) = far.group().filter(|_| far.draws.iter().any(|&(_, count)| count > 0)) else { continue; };
        pass.set_pipeline(if glow { &pipelines.far_glow } else { &pipelines.far_surface });
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, material, &[]);
        pass.set_bind_group(2, group, &[]);
        pass.set_bind_group(3, &resources.group, &[]);
        for (density, &(first, count)) in far.draws.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let Some(mesh) = far.densities().get(density) else { continue; };
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, first..first + count);
        }
        drawn = true;
    }
    if drawn {
        pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
        pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }
    drawn
}
