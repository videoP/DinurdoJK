//! Closest-hit interval tracer using existing RT shadow TLAS and mask tables.
//! Connected through preview.rs; see STAGE6_HANDOFF.md for limitations.
use super::{emitters::{Emitter, MAX_EMITTERS}, Cascades, static_scene::StaticScene, rigid_scene::{RigidScene, RIGID_ID_BASE}};
use crate::renderer::{rt_models, lighting::ray_tracing::RayTracedShadowResources};
use crate::renderer::screen_slang::{ComputeProgram, RcShader, rc_program};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

pub(in crate::renderer) const EMISSION: u32 = 1;
pub(in crate::renderer) const SKY: u32 = 2;
pub(in crate::renderer) const SUN_BOUNCE: u32 = 4;
pub(in crate::renderer) const MOON_BOUNCE: u32 = 8;
pub(in crate::renderer) const LOCAL_DIRECT: u32 = 16;
pub(in crate::renderer) const LOCAL_BOUNCE: u32 = 32;
pub(in crate::renderer) const SKY_BOUNCE: u32 = 64;
/// Previous-frame resolved irradiance at hits (multi-bounce); needs `History`.
pub(in crate::renderer) const FEEDBACK: u32 = 128;
/// Split RC world-space cache multi-bounce (Chandra sample_secondary).
pub(in crate::renderer) const CACHE_SECONDARY: u32 = 256;
pub(super) const MAP_LAMPS:u32=512;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TraceParams {
    counts: [u32;4], camera_pos_time: [f32;4],
    sun_direction: [f32;4], sun_irradiance: [f32;4],
    moon_direction: [f32;4], moon_irradiance: [f32;4], settings: [f32;4],
    emitter_counts: [u32;4],
    history_vp: [[f32;4];4], history_camera: [f32;4],
}
/// Previous frame's packed receiver images and the camera that produced them.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct History<'a> {
    pub light: &'a wgpu::TextureView,
    pub receiver: &'a wgpu::TextureView,
    pub view_projection: [[f32;4];4],
    pub camera: [f32;3],
}
#[derive(Clone, Copy)]
pub(in crate::renderer) struct Sources {
    pub flags: u32,
    pub camera_pos_time: [f32;4],
    /// xyz toward directional source, w maximum shadow-ray distance (map units).
    pub sun_direction: [f32;4],
    pub sun_irradiance: [f32;4],
    pub moon_direction: [f32;4],
    pub moon_irradiance: [f32;4],
    pub surface_bias: f32,
    pub sky_gain: f32,
    /// Number of stratified area samples per emitter at a reflected hit.
    pub local_bounce_samples: u32,
    /// Cosine-weighted sky visibility samples per reflected hit.
    pub sky_bounce_samples: u32,
    /// Maximum sky visibility distance, in map units.
    pub sky_trace_distance: f32,
}

pub(in crate::renderer) struct Tracer { pipeline: wgpu::ComputePipeline, empty_rigid: wgpu::Buffer, empty_history: wgpu::TextureView }

#[derive(Clone, Copy, PartialEq)]
enum Kind { Spwi, Split, Bake }
/// Split appends the Split RC cache and ray kernels (split_trace.wgsl) and
/// Bake the lightmap bake kernels (rnm_bake.wgsl); each supplies the cache
/// multi-bounce hook, which SPWI stubs to zero.
fn source(kind: Kind) -> Result<String, String> {
    let mut out = String::from("enable wgpu_ray_query;\n");
    out.push_str(crate::material_flags::shader_constants());
    out.push_str(include_str!("core_lib.wgsl"));
    out.push_str(include_str!("trace.wgsl"));
    out.push_str(include_str!("emitters.wgsl"));
    let donor = include_str!("../../../rt_core.wgsl");
    // Extract the actual alpha-tested candidate implementation rather than
    // copy it or silently force opaque. camera.camera_pos_time is ABI compatible.
    for name in ["rt_tc_stretch_wave", "rt_alpha_repeat_coord", "rt_rgba_texel", "rt_sample_rgba",
        "rt_sample_alpha", "rt_alpha_generated_uv", "rt_alpha_candidate_blocks"] {
        out.push('\n');
        out.push_str(rt_models::declaration(donor, &format!("fn {name}("))?);
        out.push('\n');
    }
    match kind {
        Kind::Split => {
            out.push_str(include_str!("split_cache.wgsl"));
            out.push_str(&include_str!("split_bindings.wgsl").replace("SPLIT_GROUP", "1"));
            out.push_str(include_str!("split_trace.wgsl"));
        }
        Kind::Bake => out.push_str(include_str!("rnm_bake.wgsl")),
        Kind::Spwi => out.push_str("fn secondary_irradiance(position: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }\n"),
    }
    Ok(out)
}
pub(super) fn split_module(device: &wgpu::Device) -> Result<ComputeProgram, String> {
    Ok(rc_program(device, "RC split ray tracer", RcShader::TraceSplit, source(Kind::Split)?))
}
pub(super) fn bake_module(device: &wgpu::Device) -> Result<ComputeProgram, String> {
    Ok(rc_program(device, "RC lightmap bake tracer", RcShader::TraceBake, source(Kind::Bake)?))
}

impl Tracer {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Result<Self, String> {
        if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            return Err("RC interval tracer requires hardware ray queries".into());
        }
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 13 || limits.max_bindings_per_bind_group < 20 {
            return Err("RC interval tracer exceeds storage binding limits".into());
        }
        let shader = rc_program(device, "RC closest-hit interval tracer", RcShader::TraceSpwi, source(Kind::Spwi)?);
        let pipeline = super::pipeline(device,&shader,"trace_intervals");
        let empty_rigid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC empty rigid scene"), contents:bytemuck::cast_slice(&[0u32,4,0,0]), usage:wgpu::BufferUsages::STORAGE,
        });
        let empty_history = device.create_texture(&wgpu::TextureDescriptor {
            label:Some("RC empty history"), size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,
            format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[],
        }).create_view(&Default::default());
        Ok(Self { pipeline, empty_rigid, empty_history })
    }

    fn validate(&self, device: &wgpu::Device, rt: &RayTracedShadowResources, rigid: Option<&RigidScene>,
        sources: &Sources, emitters: &[Emitter], history: bool, static_only: bool) -> Result<(), String> {
        if rt.alpha_geometries.len() >= RIGID_ID_BASE as usize {
            return Err("RC reserved opaque instance IDs overlap alpha table".into());
        }
        // Bake entry points use TLAS mask 0x01 in both shader backends.
        // Tagged dynamic/inline instances (0x02) cannot be hit, and must not
        // require a fresh model capture while the window is minimized.
        if !static_only && rt.rc_rigid_tagged != rigid.is_some() {
            return Err("RC rigid material capture must match the TLAS update".into());
        }
        if !sources.surface_bias.is_finite() || sources.surface_bias < 0.0
            || !sources.sky_gain.is_finite() || sources.sky_gain < 0.0 || sources.flags & !1023 != 0
            || (sources.flags & FEEDBACK != 0) != history
            || !(1..=64).contains(&sources.sky_bounce_samples)
            || !sources.sky_trace_distance.is_finite() || sources.sky_trace_distance <= 0.0
            || !(1..=64).contains(&sources.local_bounce_samples) || (sources.flags & MAP_LAMPS == 0 && emitters.len() > MAX_EMITTERS) || (emitters.len() as u64 * std::mem::size_of::<Emitter>() as u64 > u64::from(device.limits().max_storage_buffer_binding_size))
            || [sources.camera_pos_time,sources.sun_direction,sources.sun_irradiance,sources.moon_direction,sources.moon_irradiance]
                .iter().flatten().any(|v| !v.is_finite()) {
            return Err("RC invalid source parameters".into());
        }
        let limit = u64::from(device.limits().max_storage_buffer_binding_size);
        if [&rt.alpha_vertex_buffer,&rt.alpha_index_buffer,&rt.alpha_geometry_buffer,&rt.alpha_material_buffer,
            &rt.alpha_texture_buffer,&rt.alpha_texel_buffer].iter().any(|b| b.size()>limit) {
            return Err("RC alpha table exceeds storage binding limit".into());
        }
        Ok(())
    }
    /// Immutable per-record upload; never overwrite data referenced by an
    /// already encoded frame. A single zeroed entry satisfies nonempty storage
    /// binding rules when local emission is disabled or no source is active.
    fn emitter_buffer(device: &wgpu::Device, sources: &Sources, emitters: &[Emitter]) -> (wgpu::Buffer, u32) {
        let active = if sources.flags & (LOCAL_DIRECT | LOCAL_BOUNCE | MAP_LAMPS) != 0 { emitters } else { &[] };
        let dummy = [Emitter::zeroed()];
        let upload = if active.is_empty() { &dummy[..] } else { active };
        (device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC finite luminous emitters"), contents:bytemuck::cast_slice(upload), usage:wgpu::BufferUsages::STORAGE,
        }), active.len() as u32)
    }
    fn params(sources: &Sources, active: u32, counts: [u32;3], history: Option<History>) -> TraceParams {
        TraceParams { counts:[counts[0],counts[1],counts[2],sources.flags], camera_pos_time:sources.camera_pos_time,
            sun_direction:sources.sun_direction,sun_irradiance:sources.sun_irradiance,
            moon_direction:sources.moon_direction,moon_irradiance:sources.moon_irradiance,
            settings:[sources.surface_bias,sources.sky_gain,sources.sky_trace_distance,0.0],
            emitter_counts:[active,sources.local_bounce_samples,sources.sky_bounce_samples,0],
            history_vp:history.map_or([[0.0;4];4],|h| h.view_projection),
            history_camera:history.map_or([0.0;4],|h| [h.camera[0],h.camera[1],h.camera[2],1.0]) }
    }
    /// Group 0 scene bindings shared by every trace.wgsl entry point that
    /// shades hits (camera, TLAS, scene, alpha tables, sky, emitters, rigid, history).
    #[allow(clippy::too_many_arguments)]
    fn scene_entries<'b>(&'b self, uniform: &'b wgpu::Buffer, emitters: &'b wgpu::Buffer, scene: &'b StaticScene,
        rt: &'b RayTracedShadowResources, rigid: Option<&'b RigidScene>, sky: &'b wgpu::TextureView,
        history: Option<History<'b>>) -> Vec<wgpu::BindGroupEntry<'b>> {
        let buffers = [(0,uniform),(4,&scene.vertices),(5,&scene.words),
            (6,&rt.alpha_vertex_buffer),(7,&rt.alpha_index_buffer),(8,&rt.alpha_geometry_buffer),
            (9,&rt.alpha_material_buffer),(10,&rt.alpha_texture_buffer),(11,&rt.alpha_texel_buffer),(13,emitters),
            (14,rigid.map_or(&self.empty_rigid, |scene| &scene.words))];
        let mut entries: Vec<_> = buffers.into_iter().map(|(binding,b)| wgpu::BindGroupEntry {
            binding,resource:b.as_entire_binding(),
        }).collect();
        entries.push(wgpu::BindGroupEntry {binding:3,resource:rt._tlas.as_binding()});
        entries.push(wgpu::BindGroupEntry {binding:12,resource:wgpu::BindingResource::TextureView(sky)});
        entries.push(wgpu::BindGroupEntry {binding:15,resource:wgpu::BindingResource::TextureView(history.map_or(&self.empty_history,|h| h.light))});
        entries.push(wgpu::BindGroupEntry {binding:16,resource:wgpu::BindingResource::TextureView(history.map_or(&self.empty_history,|h| h.receiver))});
        entries
    }

    /// Run stage 1 with actual interval traces. `sky` must be a linear-HDR
    /// single-sample equirectangular float texture (or a black 1x1 dummy when
    /// SKY is off). Caller owns current camera, scene/TLAS build order, receiver
    /// prepass, source selection, and final material BRDF composition.
    /// All alpha buffers are borrowed at record time so reallocation/refit is safe.
    pub(in crate::renderer) fn record<'a>(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        cascades: &'a Cascades, receivers: &wgpu::Buffer, scene: &StaticScene,
        rt: &RayTracedShadowResources, rigid: Option<&RigidScene>, sky: &wgpu::TextureView, sources: Sources, emitters: &[Emitter],
        history: Option<History>,
    ) -> Result<&'a wgpu::Buffer, String> {
        self.validate(device, rt, rigid, &sources, emitters, history.is_some(), false)?;
        if sources.flags & CACHE_SECONDARY != 0 { return Err("RC cache multi-bounce needs the split method".into()); }
        let (emitter_buffer, active) = Self::emitter_buffer(device, &sources, emitters);
        cascades.record(device,encoder,receivers, |encoder,interval| {
            let super::Interval { params:level, far, dest, count, width, last } = interval;
            let params = Self::params(&sources, active, [count,width,u32::from(last)], history);
            // Immutable per-dispatch parameters: queue writes would otherwise
            // make all cascade levels observe the last dispatch's flags.
            let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label:Some("RC interval trace params"), contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM,
            });
            let mut entries = self.scene_entries(&uniform, &emitter_buffer, scene, rt, rigid, sky, history);
            for (binding,b) in [(2,dest),(17,level),(18,receivers),(19,far)] {
                entries.push(wgpu::BindGroupEntry {binding,resource:b.as_entire_binding()});
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("RC interval scene"),
                layout:&self.pipeline.get_bind_group_layout(0),entries:&entries });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {label:Some("RC closest-hit trace"),timestamp_writes:None});
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0,&group,&[]);
            pass.dispatch_workgroups(count.min(width).div_ceil(64),count.div_ceil(width),1);
        }).map_err(str::to_owned)
    }

    /// Split RC frame (split.rs): the cache kernels plus the two ray kernels,
    /// which shade hits with the same sources as the SPWI tracer.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn record_split<'a>(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        split: &'a mut super::split::Split, receivers: &wgpu::Buffer, scene: &StaticScene,
        rt: &RayTracedShadowResources, rigid: Option<&RigidScene>, sky: &wgpu::TextureView, sources: Sources, emitters: &[Emitter],
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool),
    ) -> Result<&'a wgpu::Buffer, String> {
        self.validate(device, rt, rigid, &sources, emitters, false, false)?;
        let (emitter_buffer, active) = Self::emitter_buffer(device, &sources, emitters);
        let params = Self::params(&sources, active, [0,0,1], None);
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC split trace params"), contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM,
        });
        let view = [sources.camera_pos_time[0],sources.camera_pos_time[1],sources.camera_pos_time[2]];
        Ok(split.record(device, encoder, receivers, view, sources.flags & CACHE_SECONDARY != 0, |pass, t| {
            let mut entries = self.scene_entries(&uniform, &emitter_buffer, scene, rt, rigid, sky, None);
            if t.receivers { entries.push(wgpu::BindGroupEntry {binding:18,resource:receivers.as_entire_binding()}); }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("RC split scene"),
                layout:&t.pipeline.get_bind_group_layout(0),entries:&entries });
            pass.set_pipeline(t.pipeline);
            pass.set_bind_group(0,&group,&[]);
            pass.set_bind_group(1,t.split_group,&[]);
            pass.dispatch_workgroups(t.workgroups[0],t.workgroups[1],t.workgroups[2]);
        }, timer))
    }

    /// Lightmap bake step (rnm_bake.rs). Transient emitters are excluded: a
    /// bake accumulates over many frames, so only static sources belong in it.
    #[allow(clippy::too_many_arguments)]
    /// The light sources a bake traces (flags already reduced to the bake's
    /// set). Unused sources (a sun that drifts while sun bounce is off) are
    /// left out so they never restart the accumulation.
    pub(super) fn bake_inputs(sources: &Sources, lamps:&[Emitter], sky_hash:u64) -> [u32;21] {
        let mut inputs = [0u32;21];
        inputs[0] = sources.flags;
        let sun = sources.flags & SUN_BOUNCE != 0;
        let moon = sources.flags & MOON_BOUNCE != 0;
        for (i, v) in [sources.sun_direction,sources.sun_irradiance,sources.moon_direction,sources.moon_irradiance]
            .iter().zip([sun,sun,moon,moon]).filter(|(_, on)| *on).flat_map(|(v, _)| v).enumerate() { inputs[1+i] = v.to_bits(); }
        // Sun and moon bounce are exclusive, so the last slot is free.
        inputs[16] = sources.sky_gain.to_bits();
        let hash=super::cached_world::hash_bytes(0xcbf29ce484222325,bytemuck::cast_slice(lamps));
        inputs[17]=hash as u32; inputs[18]=(hash>>32) as u32;
        inputs[19]=sky_hash as u32; inputs[20]=(sky_hash>>32) as u32;
        inputs
    }

    pub(in crate::renderer) fn record_bake(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        bake: &mut super::rnm_bake::RnmBake, scene: &StaticScene,
        rt: &RayTracedShadowResources, rigid: Option<&RigidScene>, sky: &wgpu::TextureView, mut sources: Sources,
        lamps:&[Emitter], sky_hash:u64, ray_budget:u32,
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool),
    ) -> Result<(), String> {
        sources.flags &= !(LOCAL_DIRECT | LOCAL_BOUNCE | FEEDBACK);
        if !lamps.is_empty() {sources.flags |= MAP_LAMPS;}
        sources.camera_pos_time=[0.0;4];
        let inputs = Self::bake_inputs(&sources,lamps,sky_hash);
        if bake.converged(&inputs) { return Ok(()); }
        self.validate(device, rt, rigid, &sources, lamps, false, true)?;
        let (emitter_buffer, active) = Self::emitter_buffer(device, &sources, lamps);
        let mut params = Self::params(&sources, active, [0,0,1], None);
        params.settings[3] = bake.bounces() as f32;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC bake trace params"), contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM,
        });
        let scene_group = |pipeline: &wgpu::ComputePipeline| {
            let entries = self.scene_entries(&uniform, &emitter_buffer, scene, rt, rigid, sky, None);
            device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("RC bake scene"),
                layout:&pipeline.get_bind_group_layout(0),entries:&entries })
        };
        // Each path segment may perform a closest hit plus one shadow query
        // for every fixture and each enabled celestial source. This is an
        // upper bound on query calls, not a GPU timing or traversal bound.
        let segment_cost = 1u32.saturating_add(active)
            .saturating_add(u32::from(sources.flags & SUN_BOUNCE != 0))
            .saturating_add(u32::from(sources.flags & MOON_BOUNCE != 0));
        bake.record(device, encoder, inputs, sources.surface_bias, sources.sky_trace_distance,
            &scene_group, &scene.pages, ray_budget, segment_cost, timer);
        Ok(())
    }
}
