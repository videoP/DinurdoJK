//! Cached World GI ray-query tracer: shared hit shading (trace.wgsl) plus the
//! RNM bake, direct-cache and transport kernels, using the RT shadow TLAS and
//! alpha tables. Connected through preview.rs and cached_bake.rs.
use super::{emitters::{Emitter, MAX_EMITTERS}, static_scene::StaticScene, rigid_scene::{RigidScene, RIGID_ID_BASE}};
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
/// Previous-frame irradiance at hits (shader flag; never set by the bake).
pub(in crate::renderer) const FEEDBACK: u32 = 128;
/// Lightmap hit attributes for the cached direct lookup (hit_triangle/uv).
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

pub(in crate::renderer) struct Tracer { empty_rigid: wgpu::Buffer, empty_history: wgpu::TextureView,
    // Source-keyed GPU lamp BVH. The immutable buffer is safe across submitted frames.
    map_lamps: std::cell::RefCell<Option<(u64,wgpu::Buffer,u32)>>,
    empty_direct:wgpu::TextureView,
}

/// The bake module: shared hit shading, the RNM bake kernels, cached direct
/// irradiance lookups and the transport graph (generate_rc.py `trace_bake_cached`).
fn source() -> Result<String, String> {
    let mut out = String::from("enable wgpu_ray_query;\n");
    out.push_str(crate::material_flags::shader_constants());
    out.push_str(include_str!("core_lib.wgsl"));
    out.push_str(&include_str!("trace.wgsl").replace("outgoing += reflected(position,n,albedo);", "outgoing += bake_direct_reflected(position,n,albedo);"));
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
    out.push_str(include_str!("rnm_bake.wgsl"));
    out.push_str(include_str!("rnm_direct_cache.wgsl"));
    out.push_str(include_str!("transport.wgsl"));
    out.push_str(include_str!("transport_direct_cache.wgsl"));
    Ok(out)
}
pub(super) fn bake_module(device: &wgpu::Device) -> Result<ComputeProgram, String> {
    Ok(rc_program(device,"RC lightmap bake tracer",RcShader::TraceBakeCached,source()?))
}

impl Tracer {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Result<Self, String> {
        if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            return Err("RC interval tracer requires hardware ray queries".into());
        }
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 13 || limits.max_bindings_per_bind_group < 20 {
            return Err("RC bake tracer exceeds storage binding limits".into());
        }
        let empty_rigid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC empty rigid scene"), contents:bytemuck::cast_slice(&[0u32,4,0,0]), usage:wgpu::BufferUsages::STORAGE,
        });
        let empty_history = device.create_texture(&wgpu::TextureDescriptor {
            label:Some("RC empty history"), size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,
            format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[],
        }).create_view(&Default::default());
        Ok(Self { empty_rigid, empty_history, map_lamps:Default::default(),empty_direct:super::direct_input::dummy(device) })
    }

    fn validate(&self, device: &wgpu::Device, rt: &RayTracedShadowResources, rigid: Option<&RigidScene>,
        sources: &Sources, emitters: &[Emitter], static_only: bool) -> Result<(), String> {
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
            || sources.flags & FEEDBACK != 0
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
    fn map_emitter_buffer(&self,device:&wgpu::Device,sources:&Sources,lamps:&[Emitter],key:u64)->(wgpu::Buffer,u32,u32){
        if lamps.is_empty() || sources.flags & MAP_LAMPS==0 {
            let (b,n)=Self::emitter_buffer(device,sources,lamps);return (b,n,0);
        }
        if let Some((k,b,n))=&*self.map_lamps.borrow(){if *k==key{return (b.clone(),lamps.len() as u32,*n);}}
        let mut packed=lamps.to_vec();let mut ids:Vec<u32>=(0..lamps.len() as u32).collect();
        fn build(lamps:&[Emitter],ids:&mut [u32],out:&mut Vec<Emitter>){
            let mut lo=glam::Vec3::splat(f32::INFINITY);let mut hi=-lo;
            let mut clo=lo;let mut chi=hi;
            for &i in ids.iter(){let l=&lamps[i as usize];let p=glam::Vec3::from_array(l.start_radius[..3].try_into().unwrap());let r=glam::Vec3::splat(l.start_radius[3].max(0.0));lo=lo.min(p-r);hi=hi.max(p+r);clo=clo.min(p);chi=chi.max(p);}
            let at=out.len();out.push(Emitter::zeroed());
            let leaf=if ids.len()==1{ids[0]}else{
                let extent=chi-clo;let axis=if extent.x>=extent.y&&extent.x>=extent.z{0}else if extent.y>=extent.z{1}else{2};
                ids.sort_unstable_by(|a,b|lamps[*a as usize].start_radius[axis].total_cmp(&lamps[*b as usize].start_radius[axis]).then(a.cmp(b)));
                let (a,b)=ids.split_at_mut(ids.len()/2);build(lamps,a,out);build(lamps,b,out);u32::MAX
            };
            let skip=out.len() as u32;
            out[at]=Emitter{start_radius:[lo.x,lo.y,lo.z,f32::from_bits(leaf)],end_pad:[hi.x,hi.y,hi.z,f32::from_bits(skip)],radiance:[0.0;4],quad:[0.0;4]};
        }
        build(lamps,&mut ids,&mut packed);
        let size=packed.len() as u64*std::mem::size_of::<Emitter>() as u64;
        if size>u64::from(device.limits().max_storage_buffer_binding_size) {let (b,n)=Self::emitter_buffer(device,sources,lamps);return (b,n,0);}
        let end=packed.len() as u32;
        let buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("GI spatial fixture BVH"),contents:bytemuck::cast_slice(&packed),usage:wgpu::BufferUsages::STORAGE});
        *self.map_lamps.borrow_mut()=Some((key,buffer.clone(),end));
        (buffer,lamps.len() as u32,end)
    }
    fn params(sources: &Sources, active: u32, counts: [u32;3]) -> TraceParams {
        TraceParams { counts:[counts[0],counts[1],counts[2],sources.flags], camera_pos_time:sources.camera_pos_time,
            sun_direction:sources.sun_direction,sun_irradiance:sources.sun_irradiance,
            moon_direction:sources.moon_direction,moon_irradiance:sources.moon_irradiance,
            settings:[sources.surface_bias,sources.sky_gain,sources.sky_trace_distance,0.0],
            emitter_counts:[active,sources.local_bounce_samples,sources.sky_bounce_samples,0],
            history_vp:[[0.0;4];4], history_camera:[0.0;4] }
    }
    /// Group 0 scene bindings shared by every trace.wgsl entry point that
    /// shades hits (camera, TLAS, scene, alpha tables, sky, emitters, rigid;
    /// the history textures are always the empty placeholders).
    fn scene_entries<'b>(&'b self, uniform: &'b wgpu::Buffer, emitters: &'b wgpu::Buffer, scene: &'b StaticScene,
        rt: &'b RayTracedShadowResources, rigid: Option<&'b RigidScene>, sky: &'b wgpu::TextureView) -> Vec<wgpu::BindGroupEntry<'b>> {
        let buffers = [(0,uniform),(4,&scene.vertices),(5,&scene.words),
            (6,&rt.alpha_vertex_buffer),(7,&rt.alpha_index_buffer),(8,&rt.alpha_geometry_buffer),
            (9,&rt.alpha_material_buffer),(10,&rt.alpha_texture_buffer),(11,&rt.alpha_texel_buffer),(13,emitters),
            (14,rigid.map_or(&self.empty_rigid, |scene| &scene.words))];
        let mut entries: Vec<_> = buffers.into_iter().map(|(binding,b)| wgpu::BindGroupEntry {
            binding,resource:b.as_entire_binding(),
        }).collect();
        entries.push(wgpu::BindGroupEntry {binding:3,resource:rt._tlas.as_binding()});
        entries.push(wgpu::BindGroupEntry {binding:12,resource:wgpu::BindingResource::TextureView(sky)});
        entries.push(wgpu::BindGroupEntry {binding:15,resource:wgpu::BindingResource::TextureView(&self.empty_history)});
        entries.push(wgpu::BindGroupEntry {binding:16,resource:wgpu::BindingResource::TextureView(&self.empty_history)});
        entries
    }

    /// Group 0 for the live transport passes (live_transport.rs): the same
    /// scene, sky and lamp tree as the bake, limited to `wanted` bindings.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn live_scene(&self, device: &wgpu::Device, scene: &StaticScene, rt: &RayTracedShadowResources, sky: &wgpu::TextureView,
        sources: Sources, lamps: &[Emitter], lamp_key: u64, layout: &wgpu::BindGroupLayout, wanted: &[u32]) -> Result<wgpu::BindGroup, String> {
        self.validate(device, rt, None, &sources, lamps, true)?;
        let (emitter_buffer,active,tree_end)=self.map_emitter_buffer(device,&sources,lamps,lamp_key);
        let mut params = Self::params(&sources, active, [0,0,1]);
        params.emitter_counts[3]=tree_end;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("Live transport trace params"), contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM,
        });
        let mut entries = self.scene_entries(&uniform, &emitter_buffer, scene, rt, None, sky);
        entries.retain(|entry| wanted.contains(&entry.binding));
        Ok(device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("Live transport scene"), layout, entries:&entries }))
    }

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

    /// Lightmap bake step (rnm_bake.rs). Transient emitters are excluded: a
    /// bake accumulates over many frames, so only static sources belong in it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_bake(&self, device: &wgpu::Device, queue:&wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        bake: &mut super::rnm_bake::RnmBake, mut transport:Option<&mut super::transport::Transport>, scene: &StaticScene,
        rt: &RayTracedShadowResources, rigid: Option<&RigidScene>, sky: &wgpu::TextureView, mut sources: Sources,
        lamps:&[Emitter], sky_hash:u64, ray_budget:u32, direct:Option<&wgpu::TextureView>,
        timer: &mut dyn FnMut(&mut wgpu::CommandEncoder, u8, bool),
    ) -> Result<(), String> {
        sources.flags &= !(LOCAL_DIRECT | LOCAL_BOUNCE | FEEDBACK);
        if !lamps.is_empty() {sources.flags |= MAP_LAMPS;}
        sources.camera_pos_time=[0.0;4];
        let inputs = Self::bake_inputs(&sources,lamps,sky_hash);
        if bake.converged(&inputs) { return Ok(()); }
        self.validate(device, rt, rigid, &sources, lamps, true)?;
        let lamp_key=u64::from(inputs[17])|(u64::from(inputs[18])<<32);
        let (emitter_buffer,active,tree_end)=self.map_emitter_buffer(device,&sources,lamps,lamp_key);
        let mut params = Self::params(&sources, active, [0,0,1]);
        params.emitter_counts[3]=tree_end;
        params.settings[3] = bake.bounces() as f32;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC bake trace params"), contents:bytemuck::bytes_of(&params),usage:wgpu::BufferUsages::UNIFORM,
        });
        // A batch can contain many tile windows, all using the same immutable
        // scene uniform and resources. Reuse each pipeline's scene group for
        // this recording only (the per-window bake parameters remain unique).
        let scene_groups = std::cell::RefCell::new(Vec::<(*const wgpu::ComputePipeline, wgpu::BindGroup)>::new());
        let scene_group = |pipeline: &wgpu::ComputePipeline| {
            let key = std::ptr::from_ref(pipeline);
            let mut groups = scene_groups.borrow_mut();
            if let Some((_, group)) = groups.iter().find(|(p, _)| *p == key) { return group.clone(); }
            let entries = self.scene_entries(&uniform, &emitter_buffer, scene, rt, rigid, sky);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label:Some("RC bake scene"),
                layout:&pipeline.get_bind_group_layout(0),entries:&entries });
            groups.push((key,group.clone()));
            group
        };
        // Reservoir sampling limits the number of fixture visibility rays to
        // four per reflected hit, regardless of the map's total fixture count.
        let segment_cost = 1u32.saturating_add(active.min(4))
            .saturating_add(u32::from(sources.flags & SUN_BOUNCE != 0))
            .saturating_add(u32::from(sources.flags & MOON_BOUNCE != 0));
        if let Some(t)=transport.as_deref_mut(){
            let graph_scene=|pipeline:&wgpu::ComputePipeline,wanted:&[u32]|{
                let mut entries=self.scene_entries(&uniform,&emitter_buffer,scene,rt,rigid,sky);
                entries.retain(|e|wanted.contains(&e.binding));
                device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Cached GI transport scene"),layout:&pipeline.get_bind_group_layout(0),entries:&entries})
            };
            if !t.record(device,queue,encoder,inputs,bake.bounces(),ray_budget,segment_cost,sources.surface_bias,sources.sky_trace_distance,&graph_scene,&scene.pages,direct.unwrap_or(&self.empty_direct))?{return Ok(());}
        }
        bake.record(device, encoder, inputs, sources.surface_bias, sources.sky_trace_distance,
            &scene_group, &scene.pages, ray_budget, segment_cost, transport.as_deref(),direct.unwrap_or(&self.empty_direct),timer);
        Ok(())
    }
}
