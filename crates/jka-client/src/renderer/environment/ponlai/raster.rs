//! Native offscreen raster execution of the actual Ponlai sky node graphs.
//! No approximation of dome lighting, no fixture uniforms, and no silent Slang fallback.
//! The caller supplies the full SkyTrack/bake/haze/exposure state and actual textures.
use std::{collections::BTreeMap, num::NonZeroU64};
use wgpu::util::DeviceExt;
use super::cloud_runtime::ShaderLanguage;

#[derive(Clone, Copy)]
enum Kind { Uniform(u64), Sampler, Texture(wgpu::TextureViewDimension), Storage }
struct Binding { group:u32, binding:u32, name:&'static str, source:&'static str, resource:&'static str, visibility:u8, kind:Kind }
struct Field { group:u32, binding:u32, name:&'static str, source:&'static str, offset:usize, columns:usize, rows:usize, stride:usize, scalar:&'static str }
struct RasterSpec { name:&'static str, vertex:&'static str, fragment:&'static str, vertex_slang:&'static str, fragment_slang:&'static str, outputs:usize, bindings:&'static [Binding], fields:&'static [Field] }
#[path="raster_specs.rs"] mod specs;
#[path="haze_raster_specs.rs"] mod haze_specs;
#[path="display_raster_specs.rs"] mod display_specs;
fn spec(name:&str)->Result<&'static RasterSpec,String>{specs::SPECS.iter().chain(haze_specs::SPECS).chain(display_specs::SPECS).find(|s|s.name==name).ok_or_else(||format!("Unknown Ponlai raster pass {name}"))}

/// Group/binding/field names come from the exact upstream exported ABI. All values
/// must be supplied explicitly; constructor defaults are not a cinematic state.
pub struct Snapshot { spec:&'static RasterSpec, buffers:BTreeMap<(u32,u32),Vec<u8>>, filled:Vec<bool> }
impl Snapshot {
    pub fn new(name:&str)->Result<Self,String>{
        let spec=spec(name)?;
        let buffers=spec.bindings.iter().filter_map(|b|match b.kind{Kind::Uniform(n)=>Some(((b.group,b.binding),vec![0;n as usize])),_=>None}).collect();
        Ok(Self{spec,buffers,filled:vec![false;spec.fields.len()]})
    }
    pub fn fields(&self)->impl Iterator<Item=(u32,u32,&'static str,&'static str,usize)>+'_ {
        self.spec.fields.iter().map(|f|(f.group,f.binding,f.name,f.source,f.columns*f.rows))
    }
    pub fn missing(&self)->Vec<(u32,u32,&'static str)>{self.spec.fields.iter().zip(&self.filled).filter(|(_,done)|!**done).map(|(f,_)|(f.group,f.binding,f.name)).collect()}
    pub fn set(&mut self,group:u32,binding:u32,name:&str,values:&[f64])->Result<(),String>{
        let mut candidates=self.spec.fields.iter().enumerate().filter(|(_,f)|f.group==group&&f.binding==binding&&(f.name==name||(!f.source.is_empty()&&f.source==name)));
        let (i,f)=candidates.next().ok_or_else(||format!("{}: unknown field {group}/{binding}/{name}",self.spec.name))?;
        if candidates.next().is_some(){return Err(format!("ambiguous field {name}; use exported field name"));}
        if values.len()!=f.columns*f.rows{return Err(format!("{name}: wrong value count"));}
        let mut packed=Vec::with_capacity(values.len());
        for &v in values{
            if !v.is_finite(){return Err(format!("{name}: nonfinite value"));}
            packed.push(match f.scalar{
                "f32" if (v as f32).is_finite()=>(v as f32).to_le_bytes(),
                "u32" if v>=0.&&v<=u32::MAX as f64&&v.fract()==0.=>(v as u32).to_le_bytes(),
                "i32" if v>=i32::MIN as f64&&v<=i32::MAX as f64&&v.fract()==0.=>(v as i32).to_le_bytes(),
                _=>return Err(format!("{name}: invalid {} value",f.scalar)),
            });
        }
        let bytes=self.buffers.get_mut(&(group,binding)).ok_or("missing uniform buffer")?;
        for c in 0..f.columns{for r in 0..f.rows{let p=f.offset+c*f.stride+r*4;bytes[p..p+4].copy_from_slice(&packed[c*f.rows+r]);}}
        self.filled[i]=true;Ok(())
    }
    fn matrix(&mut self,group:u32,binding:u32,name:&str,m:glam::Mat4)->Result<(),String>{self.set(group,binding,name,&m.to_cols_array().map(f64::from))}
    /// Camera values for the upstream Three QuadMesh. The original quad is retained.
    /// Remaining illumination uniforms must still come from the sky state.
    pub fn quad_camera(&mut self)->Result<(),String>{
        let (binding,model)=match self.spec.name{"sky-panorama-bake"=>(2,"nodeUniform48"),"sky-haze-panorama"=>(2,"nodeUniform89"),"sky-haze-land-panorama"=>(2,"nodeUniform86"),"sky-clear-irradiance"=>(0,"nodeUniform16"),"sky-upper-layer"=>(2,"nodeUniform7"),"sky-deck-irradiance"=>(2,"nodeUniform21"),"sky-probe-irradiance"=>(2,"nodeUniform4"),"display-incident-meter"=>(2,"nodeUniform15"),"display-LocalTone.Luma"=>(2,"nodeUniform6"),"display-LocalTone.Grid"|"display-LocalTone.GridX"=>(2,"nodeUniform3"),"display-LocalTone.GridY"=>(0,"nodeUniform4"),"display-grade"=>(2,"nodeUniform32"),_=>return Err("not a Ponlai quad".into())};
        self.matrix(0,0,"cameraProjectionMatrix",glam::Mat4::orthographic_rh(-1.,1.,-1.,1.,0.,1.))?;
        self.matrix(0,0,"cameraViewMatrix",glam::Mat4::IDENTITY)?;
        self.matrix(1,binding,model,glam::Mat4::IDENTITY)
    }
    /// Set the current and previous camera transforms of the original sky sphere.
    /// Matrices are Three/WebGPU clip-space and coordinates are Y-up metres.
    pub fn dome_camera(&mut self,projection:glam::Mat4,view:glam::Mat4,eye:glam::Vec3,previous_vp:glam::Mat4,previous_eye:glam::Vec3,size:[u32;2],jitter:[f32;2])->Result<(),String>{
        if self.spec.name!="sky-dome"||size.contains(&0){return Err("invalid dome camera".into());}
        self.matrix(0,0,"cameraProjectionMatrix",projection)?;self.matrix(0,0,"cameraViewMatrix",view)?;
        self.set(0,0,"cameraPosition",&eye.to_array().map(f64::from))?;
        self.matrix(0,0,"nodeUniform107",previous_vp)?;
        self.set(0,0,"nodeUniform109",&size.map(f64::from))?;
        self.set(0,0,"nodeUniform110",&jitter.map(f64::from))?;
        self.matrix(1,0,"nodeUniform0",glam::Mat4::from_translation(eye))?;
        self.matrix(1,0,"nodeUniform108",glam::Mat4::from_translation(previous_eye))
    }
}

const POS:[wgpu::VertexAttribute;1]=wgpu::vertex_attr_array![0=>Float32x3];
const QUAD:[wgpu::VertexAttribute;2]=[wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x2,offset:12,shader_location:0},wgpu::VertexAttribute{format:wgpu::VertexFormat::Float32x3,offset:0,shader_location:1}];
/// Passes whose vertex stage takes three's QuadMesh `uv` (location 0) and `position` (location 1).
/// The haze panoramas are among them: bound with positions only, their passthrough SPIR-V read
/// an unbound location 1, the triangle collapsed and the environment source and meter probe
/// stayed black (no validation catches it on the Slang route).
fn quad_uv(name:&str)->bool{matches!(name,"sky-panorama-bake"|"sky-upper-layer"|"display-grade"|"sky-haze-panorama"|"sky-haze-land-panorama")}
fn geometry(device:&wgpu::Device,name:&str)->Result<(wgpu::Buffer,Option<wgpu::Buffer>,u32),String>{
    let make=|label,contents,usage|device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(label),contents,usage});
    if name=="sky-dome"{
        let bytes=include_bytes!("../../../../../../vendor/ponlai/assets/derived/sky-dome.mesh");
        let nv=u32::from_le_bytes(bytes[0..4].try_into().unwrap());let ni=u32::from_le_bytes(bytes[4..8].try_into().unwrap());let end=8+nv as usize*12;
        if bytes.len()!=end+ni as usize*4{return Err("invalid exported dome geometry".into());}
        Ok((make("Ponlai original sphere vertices",&bytes[8..end],wgpu::BufferUsages::VERTEX),Some(make("Ponlai original sphere indices",&bytes[end..],wgpu::BufferUsages::INDEX)),ni))
    }else if quad_uv(name){
        let data:[f32;15]=[-1.,3.,0.,0.,-1.,-1.,-1.,0.,0.,1.,3.,-1.,0.,2.,1.];
        Ok((make("Three QuadGeometry",bytemuck::cast_slice(&data),wgpu::BufferUsages::VERTEX),None,3))
    }else{
        let data:[f32;9]=[-1.,3.,0.,-1.,-1.,0.,3.,-1.,0.];
        Ok((make("Three QuadGeometry position",bytemuck::cast_slice(&data),wgpu::BufferUsages::VERTEX),None,3))
    }
}

pub struct RasterPass { spec:&'static RasterSpec, layouts:Vec<wgpu::BindGroupLayout>,pipeline:wgpu::RenderPipeline,vertices:wgpu::Buffer,indices:Option<wgpu::Buffer>,count:u32 }
impl RasterPass {
    /// Construct on a pipeline worker. The renderer may use any compatible offscreen
    /// formats; the original upstream export produces three MRT outputs for the dome.
    pub fn new(device:&wgpu::Device,name:&str,language:ShaderLanguage,formats:&[wgpu::TextureFormat])->Result<Self,String>{
        Self::new_with_winding(device,name,language,formats,false)
    }
    pub(super) fn new_mirrored_dome(device:&wgpu::Device,language:ShaderLanguage,formats:&[wgpu::TextureFormat])->Result<Self,String>{
        Self::new_with_winding(device,"sky-dome",language,formats,true)
    }
    fn new_with_winding(device:&wgpu::Device,name:&str,language:ShaderLanguage,formats:&[wgpu::TextureFormat],mirrored:bool)->Result<Self,String>{
        let spec=spec(name)?;if formats.len()!=spec.outputs{return Err(format!("{name}: expected {} color attachments",spec.outputs));}
        let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
        let result=(||{
            let layouts:Vec<_>=(0..2).map(|group|{
                let entries:Vec<_>=spec.bindings.iter().filter(|b|b.group==group).map(|b|wgpu::BindGroupLayoutEntry{binding:b.binding,visibility:match b.visibility{1=>wgpu::ShaderStages::VERTEX,2=>wgpu::ShaderStages::FRAGMENT,_=>wgpu::ShaderStages::VERTEX_FRAGMENT},ty:match b.kind{
                    Kind::Uniform(n)=>wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:NonZeroU64::new(n)},
                    Kind::Storage=>wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only:true},has_dynamic_offset:false,min_binding_size:None},
                    Kind::Sampler=>wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    Kind::Texture(view_dimension)=>wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension,multisampled:false},
                },count:None}).collect();device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some(name),entries:&entries})
            }).collect();
            let refs:Vec<_>=layouts.iter().map(Some).collect();let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some(name),bind_group_layouts:&refs,immediate_size:0});
            let ids:Vec<Vec<u32>>=(0..2).map(|g|{let mut ids:Vec<_>=spec.bindings.iter().filter(|b|b.group==g).map(|b|b.binding).collect();ids.sort_unstable();ids}).collect();
            let ids:Vec<&[u32]>=ids.iter().map(Vec::as_slice).collect();
            let module=|wgsl:&str,slang:&str,stage|->Result<wgpu::ShaderModule,String>{match language{
                ShaderLanguage::Wgsl=>Ok(device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some(name),source:wgpu::ShaderSource::Wgsl(wgsl.into())})),
                ShaderLanguage::SlangExperimental=>crate::renderer::world::shader_input::prepare_capsule_stage(device,&super::slang_source(slang),"main",stage,&BTreeMap::new(),&ids,(1,1,1)),
            }};
            let vs=module(spec.vertex,spec.vertex_slang,crate::slang_runtime::Stage::Vertex)?;let fs=module(spec.fragment,spec.fragment_slang,crate::slang_runtime::Stage::Fragment)?;
            let buffers=[Some(wgpu::VertexBufferLayout{array_stride:if quad_uv(name){20}else{12},step_mode:wgpu::VertexStepMode::Vertex,attributes:if quad_uv(name){&QUAD}else{&POS}})];
            let targets:Vec<_>=formats.iter().map(|&format|Some(wgpu::ColorTargetState{format,blend:None,write_mask:wgpu::ColorWrites::ALL})).collect();
            let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some(name),layout:Some(&pl),vertex:wgpu::VertexState{module:&vs,entry_point:Some("main"),compilation_options:Default::default(),buffers:&buffers},fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some("main"),compilation_options:Default::default(),targets:&targets}),primitive:wgpu::PrimitiveState{front_face:if mirrored{wgpu::FrontFace::Cw}else{wgpu::FrontFace::Ccw},cull_mode:if name=="sky-dome"{Some(wgpu::Face::Front)}else{None},..Default::default()},depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None});
            let (vertices,indices,count)=geometry(device,name)?;Ok(Self{spec,layouts,pipeline,vertices,indices,count})
        })();
        let i=futures_lite::future::block_on(internal.pop());let v=futures_lite::future::block_on(validation.pop());if let Some(e)=i.or(v){return Err(format!("Ponlai {name}: {e}"));}result
    }
    pub fn resources(&self)->impl Iterator<Item=(u32,u32,&'static str,&'static str,&'static str)>+'_ {self.spec.bindings.iter().filter(|b|!matches!(b.kind,Kind::Uniform(_))).map(|b|(b.group,b.binding,b.name,b.source,b.resource))}
    /// Original shader draw, with immutable uniform data and explicit binding identities.
    /// No queue.write_buffer aliasing between two recorded panorama faces.
    pub fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,snapshot:&Snapshot,resources:&[(u32,u32,wgpu::BindingResource<'_>)],targets:&[&wgpu::TextureView])->Result<(),String>{
        self.encode_scissored(device,encoder,snapshot,resources,targets,None)
    }
    pub(super) fn encode_scissored(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,snapshot:&Snapshot,resources:&[(u32,u32,wgpu::BindingResource<'_>)],targets:&[&wgpu::TextureView],scissor:Option<[u32;4]>)->Result<(),String>{
        if snapshot.spec.name!=self.spec.name||targets.len()!=self.spec.outputs{return Err("Ponlai raster pass mismatch".into());}
        let missing=snapshot.missing();if !missing.is_empty(){return Err(format!("{} incomplete snapshot: {missing:?}",self.spec.name));}
        let expected:Vec<_>=self.resources().map(|(g,b,_,_,_)|(g,b)).collect();let mut actual:Vec<_>=resources.iter().map(|(g,b,_)|(*g,*b)).collect();actual.sort_unstable();if actual!=expected{return Err(format!("{} raster bindings mismatch",self.spec.name));}
        let ub:BTreeMap<_,_>=snapshot.buffers.iter().map(|(key,bytes)|(*key,device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(self.spec.name),contents:bytes,usage:wgpu::BufferUsages::UNIFORM}))).collect();
        let groups:Vec<_>=(0..2).map(|g|{
            let mut entries:Vec<_>=resources.iter().filter(|(group,_,_)|*group==g).map(|(_,binding,resource)|wgpu::BindGroupEntry{binding:*binding,resource:resource.clone()}).collect();
            entries.extend(ub.iter().filter(|((group,_),_)|*group==g).map(|((_,binding),buffer)|wgpu::BindGroupEntry{binding:*binding,resource:buffer.as_entire_binding()}));
            device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some(self.spec.name),layout:&self.layouts[g as usize],entries:&entries})
        }).collect();
        let attachments:Vec<_>=targets.iter().map(|view|Some(wgpu::RenderPassColorAttachment{view,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),store:wgpu::StoreOp::Store}})).collect();
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some(self.spec.name),color_attachments:&attachments,..Default::default()});pass.set_pipeline(&self.pipeline);if let Some([x,y,w,h])=scissor{pass.set_scissor_rect(x,y,w,h);}for (g,bg) in groups.iter().enumerate(){pass.set_bind_group(g as u32,bg,&[]);}pass.set_vertex_buffer(0,self.vertices.slice(..));if let Some(indices)=&self.indices{pass.set_index_buffer(indices.slice(..),wgpu::IndexFormat::Uint32);pass.draw_indexed(0..self.count,0,0..1);}else{pass.draw(0..self.count,0..1);}Ok(())
    }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn camera_does_not_fill_lighting(){let mut s=Snapshot::new("sky-dome").unwrap();let eye=glam::Vec3::ZERO;s.dome_camera(glam::Mat4::IDENTITY,glam::Mat4::IDENTITY,eye,glam::Mat4::IDENTITY,eye,[512,512],[0.,0.]).unwrap();assert!(s.missing().iter().any(|&(_,_,n)|n=="nodeUniform2"));assert!(!s.missing().iter().any(|&(_,_,n)|n=="cameraPosition"));}
    #[test] fn quad_camera_and_uniform_packing(){let mut s=Snapshot::new("sky-panorama-bake").unwrap();s.quad_camera().unwrap();s.set(1,2,"atmosphere.sunDir",&[1.,2.,3.]).unwrap();let f=s.spec.fields.iter().find(|f|f.source=="atmosphere.sunDir").unwrap();let b=&s.buffers[&(1,2)];assert_eq!(&b[f.offset..f.offset+12],bytemuck::cast_slice::<f32,u8>(&[1f32,2.,3.]));assert!(s.set(1,2,"atmosphere.sunDir",&[0.,f64::NAN,0.]).is_err());}
}
