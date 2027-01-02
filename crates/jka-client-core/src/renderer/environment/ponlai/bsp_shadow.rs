//! Ponlai frozen depth producer using the engine's actual BSP material shadow shader.
//! This is a host adaptation, not a new atmospheric/lighting algorithm. The caller
//! supplies the closed-solid classification, unit transform and frozen shader clock.
use crate::{renderer::{GpuVertex,VERTEX_ATTRIBUTES,ShadowCasterUniform,WorldGpu},scene::{DrawClass,BlendMode}};
use super::frozen_shadow::{Fit,Ticket};
use glam::{Mat4,Vec3};
use wgpu::util::DeviceExt;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Sides { ClosedFront, OpenBack, TwoSided, AuthoredFront }
#[derive(Clone,Copy,Debug)]
pub struct Caster { pub coarse_index:usize,pub sides:Sides }
/// Deliberately explicit: an opaque draw is not proof of a closed solid.
/// The producer must classify actual geometry rather than assume every wall is closed.
fn eligible(batch:&crate::renderer::WorldBatch)->bool {
    !batch.is_inline_entity && !batch.source.force_sight_only && !batch.source.pipeline.depth_equal
        && batch.source.pipeline.blend==BlendMode::Opaque
        && match batch.source.pipeline.class {
            DrawClass::Opaque=>batch.source.alpha_cutoff==0.,
            DrawClass::Mask=>batch.source.alpha_cutoff!=0.,
            _=>false,
        }
}
/// Enumerate the existing static BSP shadow-admission candidates. This does not
/// infer closed-solid membership or whether an authored stage should be excluded.
pub fn candidates(world:&WorldGpu)->impl Iterator<Item=usize>+'_ {
    world.coarse_batches.iter().enumerate().filter(|(_,b)|eligible(b)).map(|(i,_)|i)
}

/// Same metres and render-space axes already used by native Blue Water.
/// `ground_reference` is the frozen sky ground plane in engine Y units.
pub fn engine_metres(ground_reference:f32)->Result<Mat4,String>{
    if !ground_reference.is_finite(){return Err("invalid Ponlai ground reference".into());}
    Ok(Mat4::from_scale(Vec3::splat(crate::ocean::OCEAN_UNITS_PER_METER.recip()))*Mat4::from_translation(-Vec3::Y*ground_reference))
}
/// Fit uses the actual selected BSP batch bounds, not a guessed island size.
/// The original SunShadow directional light position, target and floor are
/// supplied in the same metre coordinate system by the environment producer.
pub fn fit_casters(world:&WorldGpu,casters:&[Caster],transform:Mat4,light:Vec3,target:Vec3,key:Vec3,floor:f32)->Result<Fit,String>{
    if casters.is_empty()||!transform.is_finite(){return Err("missing Ponlai fit casters".into());}
    let mut min=Vec3::splat(f32::INFINITY);let mut max=Vec3::splat(f32::NEG_INFINITY);
    for caster in casters{let b=world.coarse_batches.get(caster.coarse_index).ok_or("Ponlai fit caster index out of range")?;if !eligible(b){return Err("invalid Ponlai fit caster".into());}
        let lo=Vec3::from_array(b.bounds_min);let hi=Vec3::from_array(b.bounds_max);if !lo.is_finite()||!hi.is_finite()||!lo.cmple(hi).all(){return Err("invalid BSP caster bounds".into());}
        for i in 0..8{let point=transform.transform_point3(Vec3::new(if i&1==0{lo.x}else{hi.x},if i&2==0{lo.y}else{hi.y},if i&4==0{lo.z}else{hi.z}));min=min.min(point);max=max.max(point);}
    }
    super::frozen_shadow::fit(min,max,light,target,key,floor)
}

pub struct Pipelines { layout:wgpu::BindGroupLayout, opaque:[wgpu::RenderPipeline;3], mask:[wgpu::RenderPipeline;3] }
impl Pipelines {
    pub fn new(device:&wgpu::Device,layout:wgpu::BindGroupLayout,surface:&wgpu::BindGroupLayout)->Result<Self,String>{
        // Preserve actual JKA alpha tests, tcGen/tcMod, alpha multiplier and shader clock.
        // Uses the engine's existing native shadow caster sources.
        let module=|entry,stage|{
                let source=include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/shadow.slang")).replace("#include \"abi.slang\"",include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/lighting/abi.slang")));
                let bindings:Vec<u32>=(0..37).collect();
                let groups:&[&[u32]]=if entry=="vs_main"{&[&[0]]}else{&[&[0],&bindings]};
                crate::renderer::world::shader_input::prepare_capsule_stage(device,&source,entry,stage,&Default::default(),groups,(1,1,1))
        };
        let opaque_vs=module("vs_main",crate::slang_runtime::Stage::Vertex)?;
        let mask_vs=module("vs_mask",crate::slang_runtime::Stage::Vertex)?;
        let mask_fs=module("fs_mask",crate::slang_runtime::Stage::Fragment)?;
        let opaque_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai opaque caster"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let mask_layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai cutout caster"),bind_group_layouts:&[Some(&layout),Some(surface)],immediate_size:0});
        let make=|mask:bool,cull_mode|->Result<wgpu::RenderPipeline,String>{
            let scope=device.push_error_scope(wgpu::ErrorFilter::Validation);
            let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{
                label:Some("Ponlai frozen BSP depth"),layout:Some(if mask{&mask_layout}else{&opaque_layout}),
                vertex:wgpu::VertexState{module:if mask{&mask_vs}else{&opaque_vs},entry_point:Some(if mask{"vs_mask"}else{"vs_main"}),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<GpuVertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&VERTEX_ATTRIBUTES})]},
                primitive:wgpu::PrimitiveState{topology:wgpu::PrimitiveTopology::TriangleList,front_face:wgpu::FrontFace::Ccw,cull_mode,..Default::default()},
                depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(true),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),
                fragment:mask.then_some(wgpu::FragmentState{module:&mask_fs,entry_point:Some("fs_mask"),compilation_options:Default::default(),targets:&[]}),
                multisample:Default::default(),multiview_mask:None,cache:crate::pipeline_cache::get().as_ref(),
            });
            if let Some(e)=futures_lite::future::block_on(scope.pop()){return Err(format!("Ponlai BSP caster pipeline: {e}"));}Ok(pipeline)
        };
        let variants=|mask|Ok::<_,String>([make(mask,Some(wgpu::Face::Back))?,make(mask,Some(wgpu::Face::Front))?,make(mask,None)?]);
        Ok(Self{layout,opaque:variants(false)?,mask:variants(true)?})
    }
    /// Encodes the real geometry into the immutable cut, independent of CSM,
    /// scene color format, MSAA, PVS and the current camera's patch LOD.
    /// `engine_to_metres` maps the engine's vertex positions to Ponlai Y-up metres.
    /// A closed-solid vertex is pushed in Ponlai space *before* projection, so
    /// material UV/alpha evaluation still sees the unchanged engine position.
    pub fn start(&self,device:&wgpu::Device,queue:&wgpu::Queue,world:&WorldGpu,fit:Fit,size:u32,engine_to_metres:Mat4,eye:Vec3,shader_time:f32,casters:&[Caster])->Result<Ticket,String>{
        if !engine_to_metres.is_finite()||!eye.is_finite()||!shader_time.is_finite()||casters.is_empty(){return Err("missing or invalid Ponlai BSP caster inputs".into());}
        let x=engine_to_metres.x_axis.truncate();let y=engine_to_metres.y_axis.truncate();let z=engine_to_metres.z_axis.truncate();let s=x.length();
        if s<=0.||!s.is_finite()||engine_to_metres.x_axis.w!=0.||engine_to_metres.y_axis.w!=0.||engine_to_metres.z_axis.w!=0.||engine_to_metres.w_axis.w!=1.||((y.length()/s)-1.).abs()>1e-4||((z.length()/s)-1.).abs()>1e-4||x.normalize().dot(y.normalize()).abs()>1e-4||x.normalize().dot(z.normalize()).abs()>1e-4||y.normalize().dot(z.normalize()).abs()>1e-4||x.normalize().cross(y.normalize()).dot(z.normalize())<0.9999{return Err("Ponlai BSP requires a right-handed rigid metre transform".into());}
        let mut seen=std::collections::BTreeSet::new();
        for c in casters{let b=world.coarse_batches.get(c.coarse_index).ok_or("Ponlai caster index out of range")?;if !eligible(b)||!seen.insert(c.coarse_index){return Err("invalid or duplicate Ponlai static caster".into());}}
        let camera=|matrix:Mat4|{
            let u=ShadowCasterUniform{view_proj:matrix.to_cols_array_2d(),camera_pos_time:[eye.x,eye.y,eye.z,shader_time]};
            let buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Ponlai frozen caster camera"),contents:bytemuck::bytes_of(&u),usage:wgpu::BufferUsages::UNIFORM});
            let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai frozen caster camera"),layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:buffer.as_entire_binding()}]});(buffer,group)
        };
        let (_ordinary,ordinary)=camera(fit.clip*engine_to_metres);
        let (_pushed,pushed)=camera(fit.clip*Mat4::from_translation(fit.front_push)*engine_to_metres);
        Ticket::start(device,queue,fit,size,|encoder,current,_|{
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Ponlai static material-aware BSP casters"),color_attachments:&[],depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view:current,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});
            pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
            for c in casters{
                let b=&world.coarse_batches[c.coarse_index];let side=match c.sides{Sides::ClosedFront|Sides::AuthoredFront=>0,Sides::OpenBack=>1,Sides::TwoSided=>2};let mask=b.source.pipeline.class==DrawClass::Mask;
                pass.set_pipeline(if mask{&self.mask[side]}else{&self.opaque[side]});pass.set_bind_group(0,if c.sides==Sides::ClosedFront{&pushed}else{&ordinary},&[]);
                if mask{pass.set_bind_group(1,&b.bind_group,&[]);}
                crate::renderer::world::draw::draw_world_batch_secondary(&mut pass,b,0..1);
            }
            Ok(())
        })
    }
    /// The same casters in one depth map for the engine's own use: `clip` takes its units to conventional depth.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,world:&WorldGpu,view:&wgpu::TextureView,clip:Mat4,eye:Vec3,shader_time:f32,casters:&[Caster]){
        let u=ShadowCasterUniform{view_proj:clip.to_cols_array_2d(),camera_pos_time:[eye.x,eye.y,eye.z,shader_time]};
        let buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("BSP depth camera"),contents:bytemuck::bytes_of(&u),usage:wgpu::BufferUsages::UNIFORM});
        let camera=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("BSP depth camera"),layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:buffer.as_entire_binding()}]});
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("BSP depth"),color_attachments:&[],depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment{view,depth_ops:Some(wgpu::Operations{load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),..Default::default()});
        pass.set_vertex_buffer(0,world.vertex_buffer.slice(..));pass.set_index_buffer(world.index_buffer.slice(..),wgpu::IndexFormat::Uint32);
        pass.set_bind_group(0,&camera,&[]);
        for c in casters{
            let b=&world.coarse_batches[c.coarse_index];let side=match c.sides{Sides::ClosedFront|Sides::AuthoredFront=>0,Sides::OpenBack=>1,Sides::TwoSided=>2};let mask=b.source.pipeline.class==DrawClass::Mask;
            pass.set_pipeline(if mask{&self.mask[side]}else{&self.opaque[side]});
            if mask{pass.set_bind_group(1,&b.bind_group,&[]);}
            crate::renderer::world::draw::draw_world_batch_secondary(&mut pass,b,0..1);
        }
    }
}
