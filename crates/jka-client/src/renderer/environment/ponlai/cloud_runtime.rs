//! Native execution of the exported Ponlai compute programs. No replacement math.
//! The caller must supply the actual SkyTrack/Clouds state for dynamic kernels.
//! This module is intentionally not yet a selectable scene renderer.
use std::{collections::BTreeMap, num::NonZeroU64};
use wgpu::util::DeviceExt;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum ShaderLanguage { Wgsl, SlangExperimental }
#[derive(Clone,Copy)]
enum Kind { Uniform(u64), Storage(bool), Sampler, ComparisonSampler, Depth(wgpu::TextureViewDimension), Sampled(wgpu::TextureViewDimension), Write(wgpu::TextureFormat,wgpu::TextureViewDimension) }
struct BindingSpec { binding:u32, name:&'static str, source:&'static str, resource:&'static str, kind:Kind }
struct Field { name:&'static str, source:&'static str, offset:usize, columns:usize, rows:usize, stride:usize, scalar:&'static str, defaults:&'static [f64] }
struct KernelSpec { name:&'static str, wgsl:&'static str, slang:&'static str, workgroup:(u32,u32,u32), count:u32, uniform_binding:u32, uniform_size:usize, bindings:&'static [BindingSpec], fields:&'static [Field] }
#[path="kernel_specs.rs"] mod specs;
#[path="haze_specs.rs"] mod haze_specs;
fn spec(name:&str)->Result<&'static KernelSpec,String> { specs::KERNELS.iter().chain(haze_specs::HAZE_KERNELS).find(|s|s.name==name).ok_or_else(||format!("Unknown Ponlai kernel {name}")) }

/// Immutable uniform snapshot for a single dispatch. Every field has to be supplied;
/// only static-map initialization may use the export's constructor values directly.
/// Matrices are passed in upstream column-major order, including the WGSL padding.
pub struct Uniforms { spec:&'static KernelSpec, bytes:Vec<u8>, filled:Vec<bool> }
impl Uniforms {
    pub fn new(name:&str)->Result<Self,String> {let s=spec(name)?;Ok(Self{spec:s,bytes:vec![0;s.uniform_size],filled:vec![false;s.fields.len()]})}
    pub fn set(&mut self,name:&str,values:&[f64])->Result<(),String> {
        let i=self.spec.fields.iter().position(|f|f.name==name || (!f.source.is_empty()&&f.source==name)).ok_or_else(||format!("{}: unknown uniform {name}",self.spec.name))?;
        let f=&self.spec.fields[i];if values.len()!=f.columns*f.rows {return Err(format!("{}: bad arity for {name}",self.spec.name));}
        for c in 0..f.columns {for r in 0..f.rows {let v=values[c*f.rows+r];if !v.is_finite(){return Err(format!("nonfinite {name}"));}let data=match f.scalar{
            "u32" if v>=0. && v<=u32::MAX as f64 && v.fract()==0. => (v as u32).to_le_bytes(),
            "i32" if v>=i32::MIN as f64 && v<=i32::MAX as f64 && v.fract()==0. => (v as i32).to_le_bytes(),
            "f32" if (v as f32).is_finite()=> (v as f32).to_le_bytes(),
            _=>return Err(format!("{}: invalid {} value for {name}",self.spec.name,f.scalar))};
            let off=f.offset+c*f.stride+r*4;self.bytes[off..off+4].copy_from_slice(&data);
        }} self.filled[i]=true;Ok(())
    }
    fn static_defaults(name:&str)->Result<Self,String>{
        if !name.starts_with("cloud-init-"){return Err("constructor defaults are not a weather snapshot".into());}
        let mut u=Self::new(name)?;let s=u.spec;for f in s.fields{u.set(f.name,f.defaults)?;}Ok(u)
    }
    pub fn missing(&self)->Vec<&'static str>{ self.spec.fields.iter().zip(&self.filled).filter(|(_,v)|!**v).map(|(f,_)|f.name).collect() }
    pub fn fields(&self)->impl Iterator<Item=(&'static str,&'static str)>+'_ { self.spec.fields.iter().map(|f|(f.name,f.source)) }
}
fn layout_entry(b:&BindingSpec)->wgpu::BindGroupLayoutEntry {
    let ty=match b.kind {
        Kind::Uniform(n)=>wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:NonZeroU64::new(n)},
        Kind::Storage(read_only)=>wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only},has_dynamic_offset:false,min_binding_size:None},
        Kind::Sampler=>wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        Kind::ComparisonSampler=>wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        Kind::Depth(view_dimension)=>wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension,multisampled:false},
        Kind::Sampled(view_dimension)=>wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension,multisampled:false},
        Kind::Write(format,view_dimension)=>wgpu::BindingType::StorageTexture{access:wgpu::StorageTextureAccess::WriteOnly,format,view_dimension},
    };wgpu::BindGroupLayoutEntry{binding:b.binding,visibility:wgpu::ShaderStages::COMPUTE,ty,count:None}
}
/// Mirrors Three r187 WebGPUBackend.compute, including the two-dimensional split.
fn dispatch_shape(count:u32,wg:(u32,u32,u32),max:u32)->Result<[u32;3],String>{
    if count==0||max==0{return Err("empty dispatch".into());}let groups=count.div_ceil(wg.0*wg.1*wg.2);let x=groups.min(max);let y=groups.div_ceil(max);if y>max{return Err("dispatch exceeds GPU dimensions".into());}Ok([x,y,1])
}
pub struct Kernel { spec:&'static KernelSpec, layout:wgpu::BindGroupLayout,pipeline:wgpu::ComputePipeline }
impl Kernel {
    /// Compile on the existing pipeline worker. Slang is opt-in, with explicit errors
    /// instead of claiming a successful native compile when WGSL ran instead.
    pub fn new(device:&wgpu::Device,name:&str,language:ShaderLanguage)->Result<Self,String>{
        let s=spec(name)?;
        let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
        let result=(||{
            let entries:Vec<_>=s.bindings.iter().map(layout_entry).collect();
            let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some(name),entries:&entries});
            let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some(name),bind_group_layouts:&[Some(&layout)],immediate_size:0});
            let module=match language{
                ShaderLanguage::Wgsl=>device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some(name),source:wgpu::ShaderSource::Wgsl(s.wgsl.into())}),
                ShaderLanguage::SlangExperimental=>{
                    let mut bindings:Vec<_>=s.bindings.iter().map(|b|b.binding).collect();bindings.sort_unstable();
                    crate::renderer::world::shader_input::prepare_capsule_stage(device,&super::slang_source(s.slang),"main",crate::slang_runtime::Stage::Compute,&BTreeMap::new(),&[&bindings],s.workgroup)?
                }
            };
            let pipeline=device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some(name),layout:Some(&pl),module:&module,entry_point:Some("main"),compilation_options:Default::default(),cache:None});
            Ok(Self{spec:s,layout,pipeline})
        })();
        let i=futures_lite::future::block_on(internal.pop());let v=futures_lite::future::block_on(validation.pop());
        if let Some(e)=i.or(v){return Err(format!("Ponlai {name}: {e}"));}result
    }
    pub fn resource_manifest(&self)->impl Iterator<Item=(u32,&'static str,&'static str,&'static str)>+'_ {
        self.spec.bindings.iter().filter(|b|b.binding!=self.spec.uniform_binding).map(|b|(b.binding,b.name,b.source,b.resource))
    }
    pub fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,uniforms:&Uniforms,resources:&[(u32,wgpu::BindingResource<'_>)],count:u32)->Result<(),String>{
        if uniforms.spec.name!=self.spec.name{return Err("uniforms belong to another kernel".into());}
        let missing=uniforms.missing();if !missing.is_empty(){return Err(format!("{} missing uniform fields: {:?}",self.spec.name,missing));}
        let expected:Vec<_>=self.spec.bindings.iter().filter(|b|b.binding!=self.spec.uniform_binding).map(|b|b.binding).collect();
        let mut supplied:Vec<_>=resources.iter().map(|(n,_)|*n).collect();supplied.sort_unstable();if supplied!=expected{return Err(format!("{} binding mismatch: expected {:?}, got {:?}",self.spec.name,expected,supplied));}
        let groups=dispatch_shape(count,self.spec.workgroup,device.limits().max_compute_workgroups_per_dimension)?;
        let buffer=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(self.spec.name),contents:&uniforms.bytes,usage:wgpu::BufferUsages::UNIFORM});
        let mut entries:Vec<_>=resources.iter().map(|(binding,resource)|wgpu::BindGroupEntry{binding:*binding,resource:resource.clone()}).collect();entries.push(wgpu::BindGroupEntry{binding:self.spec.uniform_binding,resource:buffer.as_entire_binding()});
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some(self.spec.name),layout:&self.layout,entries:&entries});
        let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some(self.spec.name),timestamp_writes:None});pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&group,&[]);pass.dispatch_workgroups(groups[0],groups[1],groups[2]);Ok(())
    }
    pub fn default_count(&self)->u32{self.spec.count}
}

pub struct Texture { pub texture:wgpu::Texture,pub view:wgpu::TextureView }
impl Texture {
    fn new(device:&wgpu::Device,label:&str,size:[u32;3],format:wgpu::TextureFormat,mips:u32,dimension:wgpu::TextureDimension,usage:wgpu::TextureUsages)->Self{
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:size[2]},mip_level_count:mips,sample_count:1,dimension,format,usage,view_formats:&[]});let view=texture.create_view(&Default::default());Self{texture,view}
    }
    fn mip(&self,mip:u32)->wgpu::TextureView{self.texture.create_view(&wgpu::TextureViewDescriptor{base_mip_level:mip,mip_level_count:Some(1),..Default::default()})}
}
fn texture2(device:&wgpu::Device,label:&str,width:u32,height:u32,format:wgpu::TextureFormat,render:bool,mips:u32)->Texture{
    let usage=wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC|if render{wgpu::TextureUsages::RENDER_ATTACHMENT}else{wgpu::TextureUsages::STORAGE_BINDING};
    Texture::new(device,label,[width,height,1],format,mips,wgpu::TextureDimension::D2,usage)
}
fn sampler(device:&wgpu::Device,label:&str,u:wgpu::AddressMode,v:wgpu::AddressMode,filter:wgpu::FilterMode,mip:wgpu::MipmapFilterMode)->wgpu::Sampler{
    device.create_sampler(&wgpu::SamplerDescriptor{label:Some(label),address_mode_u:u,address_mode_v:v,address_mode_w:u,mag_filter:filter,min_filter:filter,mipmap_filter:mip,..Default::default()})
}
/// Upstream NZZ1 shape data, never substitute generated noise or regenerate mips.
fn shape_data()->Result<(Vec<u8>,f32),String>{
    use std::io::Read;
    let raw=include_bytes!("../../../../../../vendor/ponlai/assets/clouds/baseShape64.bin");let mut bytes=Vec::new();flate2::read::GzDecoder::new(&raw[..]).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()<16||&bytes[..4]!=b"NZZ1"||[6,8,10].into_iter().any(|i|u16::from_le_bytes([bytes[i],bytes[i+1]])!=64)||bytes[12]!=7{return Err("Ponlai shape asset header mismatch".into());}
    let expected=16+(0..7).map(|i|(64usize>>i).pow(3)*4).sum::<usize>();if bytes.len()!=expected{return Err("Ponlai shape asset size mismatch".into());}
    let sum: f64=bytes[16..16+64*64*64*4].chunks_exact(4).map(|t|0.113*t[0] as f64+0.04*t[1] as f64+0.02*t[2] as f64).sum();Ok((bytes,(sum/(64.*64.*64.)/255.) as f32))
}
/// Immutable cloud fields, shared by every weather and view. `encode_maps` is one-time work.
pub struct StaticMaps { pub shape:Texture,pub synoptic:Texture,pub fibres:Texture,pub weather:Texture,pub bounds:Texture,pub erosion_mean:f32,
    pub repeat_linear:wgpu::Sampler,pub repeat_trilinear:wgpu::Sampler,pub repeat_nearest:wgpu::Sampler,
    flow:Texture,init:Vec<Kernel>,lic:Raster,mip:Raster }
pub(super) struct Raster { layout:wgpu::BindGroupLayout,pipeline:wgpu::RenderPipeline }
impl Raster {
    /// The mip reduction (MIP, or MIP_SLANG on the Slang route).
    pub(super) fn mip(device:&wgpu::Device,label:&str,format:wgpu::TextureFormat,language:ShaderLanguage)->Result<Self,String>{
        Self::build(device,label,MIP,format,match language{ShaderLanguage::Wgsl=>None,ShaderLanguage::SlangExperimental=>Some(MIP_SLANG)})
    }
    pub(super) fn build(device:&wgpu::Device,label:&str,source:&str,format:wgpu::TextureFormat,slang:Option<&str>)->Result<Self,String>{
        let entries=[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None}];
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some(label),entries:&entries});let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some(label),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let (vs,fs)=if let Some(src)=slang{
            let src=super::slang_source(src).replace(", 1)]]",", 0)]]").replace("space1)","space0)");
            (crate::renderer::world::shader_input::prepare_capsule_stage(device,include_str!("fullscreen.slang"),"vertex",crate::slang_runtime::Stage::Vertex,&Default::default(),&[&[]],(1,1,1))?,crate::renderer::world::shader_input::prepare_capsule_stage(device,&src,"main",crate::slang_runtime::Stage::Fragment,&Default::default(),&[&[0,1]],(1,1,1))?)
        }else{(device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some(label),source:wgpu::ShaderSource::Wgsl(super::VERTEX.into())}),device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some(label),source:wgpu::ShaderSource::Wgsl(source.into())}))};
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some(label),layout:Some(&pl),vertex:wgpu::VertexState{module:&vs,entry_point:Some("vertex"),compilation_options:Default::default(),buffers:&[]},fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some("main"),compilation_options:Default::default(),targets:&[Some(format.into())]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None});Ok(Self{layout,pipeline})
    }
    pub(super) fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,sampler:&wgpu::Sampler,input:&wgpu::TextureView,output:&wgpu::TextureView){
        let bg=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai fibres"),layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::Sampler(sampler)},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(input)}]});
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Ponlai fibre raster"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:output,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),store:wgpu::StoreOp::Store}})],..Default::default()});pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&bg,&[]);pass.draw(0..3,0..1);
    }
}
// Three r187 mip pass: linear minification of the preceding mip, no colour-space conversion.
// VERTEX has the same QuadGeometry UV interpolation as the original LIC draw.
/// Slang counterpart of MIP for the strict Slang route (same bindings, same filtered sample).
pub(super) const MIP_SLANG:&str=r#"[[vk::binding(0,0)]] SamplerState s; [[vk::binding(1,0)]] Texture2D<float4> t; [shader("fragment")] float4 main([[vk::location(0)]] float2 uv:TEXCOORD0):SV_Target0{return t.Sample(s,uv);}"#;
pub(super) const MIP:&str=r#"@group(0) @binding(0) var s:sampler; @group(0) @binding(1) var t:texture_2d<f32>; @fragment fn main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return textureSample(t,s,uv);}"#;
impl StaticMaps {
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,language:ShaderLanguage)->Result<Self,String>{
        use wgpu::{TextureFormat as F,AddressMode as A,FilterMode as L,MipmapFilterMode as M};
        let (bytes,erosion_mean)=shape_data()?;
        let shape=Texture::new(device,"Ponlai base shape",[64,64,64],F::Rgba8Unorm,7,wgpu::TextureDimension::D3,wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING);
        let mut offset=16;for level in 0..7{let n=64u32>>level;let len=(n*n*n*4)as usize;queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&shape.texture,mip_level:level,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},&bytes[offset..offset+len],wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(n*4),rows_per_image:Some(n)},wgpu::Extent3d{width:n,height:n,depth_or_array_layers:n});offset+=len;}
        let init=["cloud-init-0-Clouds.SynopticMap","cloud-init-1-Clouds.FibreFlow","cloud-init-2-Clouds.Weather","cloud-init-3-Clouds.WeatherBounds"].iter().map(|name|Kernel::new(device,name,language)).collect::<Result<_,_>>()?;
        let lic_source=include_str!("../../../../../../vendor/ponlai/shaders/cloud-fibre-lic.frag.wgsl").replace("@group( 1 )","@group( 0 )");
        let lic_slang=match language{ShaderLanguage::Wgsl=>None,ShaderLanguage::SlangExperimental=>Some(include_str!("../../../../../../vendor/ponlai/slang/cloud-fibre-lic.frag.wgsl.slang"))};
        let lic=Raster::build(device,"Ponlai fibre LIC",&lic_source,F::Rg8Unorm,lic_slang)?;let mip=Raster::mip(device,"Ponlai fibre mip",F::Rg8Unorm,language)?;
        Ok(Self{shape,erosion_mean,init,lic,mip,synoptic:texture2(device,"Ponlai synoptic",512,512,F::Rgba8Unorm,false,1),flow:texture2(device,"Ponlai fibre flow",1024,1024,F::Rgba16Float,false,1),fibres:texture2(device,"Ponlai streak fibres",1024,1024,F::Rg8Unorm,true,11),weather:texture2(device,"Ponlai weather",1024,1024,F::Rgba8Unorm,false,1),bounds:texture2(device,"Ponlai bounds",64,64,F::Rgba8Unorm,false,1),repeat_linear:sampler(device,"Ponlai repeat linear",A::Repeat,A::Repeat,L::Linear,M::Nearest),repeat_trilinear:sampler(device,"Ponlai repeat trilinear",A::Repeat,A::Repeat,L::Linear,M::Linear),repeat_nearest:sampler(device,"Ponlai repeat nearest",A::Repeat,A::Repeat,L::Nearest,M::Nearest)})
    }
    pub fn encode_maps(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder)->Result<(),String>{
        let run=|encoder:&mut wgpu::CommandEncoder,i:usize,resources:&[(u32,wgpu::BindingResource<'_>)]|{let k=&self.init[i];k.encode(device,encoder,&Uniforms::static_defaults(k.spec.name)?,resources,k.default_count())};
        run(encoder,0,&[(0,wgpu::BindingResource::TextureView(&self.synoptic.view))])?;
        run(encoder,1,&[(0,wgpu::BindingResource::TextureView(&self.flow.view))])?;
        self.lic.encode(device,encoder,&self.repeat_linear,&self.flow.view,&self.fibres.mip(0));
        // At power-of-two dimensions the sample locations are exactly between the four source texels.
        let mip_sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai upstream mip minification"),min_filter:wgpu::FilterMode::Linear,..Default::default()});
        for level in 1..11{self.mip.encode(device,encoder,&mip_sampler,&self.fibres.mip(level-1),&self.fibres.mip(level));}
        run(encoder,2,&[(0,wgpu::BindingResource::TextureView(&self.weather.view))])?;
        run(encoder,3,&[(0,wgpu::BindingResource::Sampler(&self.repeat_linear)),(1,wgpu::BindingResource::TextureView(&self.weather.view)),(3,wgpu::BindingResource::TextureView(&self.bounds.view))])?;Ok(())
    }
}
/// Upstream view dimensions/format; resize allocates only textures, never pipelines.
pub struct ViewTargets { pub width:u32,pub height:u32,pub trace_width:u32,pub trace_height:u32,pub textures:BTreeMap<&'static str,Texture> }
impl ViewTargets {
    pub fn new(device:&wgpu::Device,width:u32,height:u32)->Result<Self,String>{
        if width==0||height==0||width.max(height)>device.limits().max_texture_dimension_2d{return Err("invalid Ponlai view size".into());}
        let (tw,th)=(width.div_ceil(4),height.div_ceil(4));let mut textures=BTreeMap::new();
        for name in ["cloudTrace","cloudTraceDepth","cloudHighTrace","cloudFlashTrace","cloudMotion","cloudBoxMin","cloudBoxMax"] {textures.insert(name,texture2(device,name,tw,th,wgpu::TextureFormat::Rgba16Float,false,1));}
        for name in ["cloudViewA","cloudViewB","cloudViewDepthA","cloudViewDepthB"] {textures.insert(name,texture2(device,name,width,height,wgpu::TextureFormat::Rgba16Float,false,1));}
        Ok(Self{width,height,trace_width:tw,trace_height:th,textures})
    }
}
/// Exact upstream phase order and jitter, independent of the chosen shader language.
pub const VIEW_ORDER:[u32;16]=[0,10,2,8,5,15,7,13,1,11,3,9,4,14,6,12];
pub const SHADOW_ORDER:[u32;8]=[0,4,2,6,1,5,3,7];
pub fn dome_order()->[[u32;2];32]{let mut out=[[0,0];32];for (n,p) in out.iter_mut().enumerate(){let mut r=n as u32;let mut x=0;let mut y=(r&1)<<2;r>>=1;for level in (0..2).rev(){let v=(r&3)as usize;r>>=2;x+=[0,1,1,0][v]<<level;y+=[0,1,0,1][v]<<level;}*p=[x,y];}out}
pub fn view_jitter(traces:u64)->([f32;2],f32){let n=(traces/16+1)as f64;([(((0.5+n*0.7548776662)%1.-0.5)*0.25)as f32,(((0.5+n*0.5698402910)%1.-0.5)*0.25)as f32],((n*0.6180339887)%1.)as f32)}
#[cfg(test)] mod tests {use super::*;
 #[test] fn static_uniform_abi(){let u=Uniforms::static_defaults("cloud-init-3-Clouds.WeatherBounds").unwrap();assert_eq!(u.bytes.len(),64);assert_eq!(&u.bytes[0..4],&1f32.to_le_bytes());assert_eq!(&u.bytes[20..24],&1f32.to_le_bytes());assert_eq!(&u.bytes[40..44],&1f32.to_le_bytes());assert_eq!(&u.bytes[48..52],&4096u32.to_le_bytes());}
 #[test] fn exact_noise_header_and_erosion(){let (_,mean)=shape_data().unwrap();assert!(mean>0.&&mean<0.173);}
 #[test] fn phase_and_dispatch(){let mut order=dome_order().to_vec();order.sort();order.dedup();assert_eq!(order.len(),32);assert_eq!(dome_order()[..4],[[0,0],[0,4],[2,0],[2,4]]);assert_eq!(dispatch_shape(3840*2160,(64,1,1),65535).unwrap(),[65535,2,1]);}
}

/// Owns the actual dynamic kernel resources. Host scheduling/state remains explicit:
/// no synthetic sun, weather, or temporal state is supplied by this layer.
pub struct CloudGpu {
    pub maps: StaticMaps, pub view: ViewTargets,
    pub dome: Texture, pub dome_scratch: Texture, pub shadow: Texture,
    rainbow: Texture, column: wgpu::Buffer, deck: wgpu::Buffer,
    clamp: wgpu::Sampler, dome_sampler: wgpu::Sampler,
    kernels: BTreeMap<&'static str, Kernel>,
}
impl CloudGpu {
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,width:u32,height:u32,language:ShaderLanguage)->Result<Self,String>{
        use wgpu::{TextureFormat as F,AddressMode as A,FilterMode as L,MipmapFilterMode as M};
        let maps=StaticMaps::new(device,queue,language)?;
        let view=ViewTargets::new(device,width,height)?;
        let rainbow=Texture::new(device,"Ponlai rainbow",[512,1,1],F::Rgba16Float,1,wgpu::TextureDimension::D2,wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING);
        let data=include_bytes!("../../../../../../vendor/ponlai/assets/derived/rainbow.rgba16f");
        queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&rainbow.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},data,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(4096),rows_per_image:Some(1)},wgpu::Extent3d{width:512,height:1,depth_or_array_layers:1});
        let buffer=|label,size|device.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_SRC,mapped_at_creation:false});
        let mut kernels=BTreeMap::new();for s in specs::KERNELS.iter().filter(|s|!s.name.starts_with("cloud-init-")){kernels.insert(s.name,Kernel::new(device,s.name,language)?);}
        Ok(Self{maps,view,rainbow,column:buffer("Ponlai column",64),deck:buffer("Ponlai deck",520),dome:texture2(device,"cloudDome",1024,256,F::Rgba16Float,false,1),dome_scratch:texture2(device,"cloudDomeRescale",1024,256,F::Rgba16Float,false,1),shadow:texture2(device,"cloudShadow",256,256,F::Rgba8Unorm,false,1),clamp:sampler(device,"Ponlai clamp linear",A::ClampToEdge,A::ClampToEdge,L::Linear,M::Nearest),dome_sampler:sampler(device,"Ponlai dome sampler",A::Repeat,A::ClampToEdge,L::Linear,M::Nearest),kernels})
    }
    pub fn resize(&mut self,device:&wgpu::Device,width:u32,height:u32)->Result<(),String>{if (width,height)!=(self.view.width,self.view.height){self.view=ViewTargets::new(device,width,height)?;}Ok(())}
    pub fn texture<'a>(&'a self,atmo:&'a super::Atmosphere,name:&str)->Option<&'a wgpu::TextureView>{
        let lut=match name{"atmoTransmittance"=>Some(0),"atmoInScatter"=>Some(2),"atmoInScatterMie"=>Some(3),"atmoSkyRow"=>Some(4),"atmoSkyRowMie"=>Some(5),"atmoShadowMean"=>Some(8),_=>None};
        if let Some(i)=lut{return atmo.lut_view(i);}
        let t=match name{"ponlai-bounds"=>&self.maps.bounds,"ponlai-weather"=>&self.maps.weather,"ponlaiBaseShape64"=>&self.maps.shape,"streakFibres"=>&self.maps.fibres,"ponlai-synoptic"=>&self.maps.synoptic,"rainbowTable"=>&self.rainbow,"cloudDome"=>&self.dome,"cloudDomeRescale"=>&self.dome_scratch,"cloudShadow"=>&self.shadow,_=>self.view.textures.get(name)?};Some(&t.view)
    }
    pub fn column_buffer(&self)->&wgpu::Buffer{&self.column}
    pub fn deck_buffer(&self)->&wgpu::Buffer{&self.deck}
    pub fn clamp_sampler(&self)->&wgpu::Sampler{&self.clamp}
    pub fn dome_sampler(&self)->&wgpu::Sampler{&self.dome_sampler}
    pub fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&super::Atmosphere,uniforms:&mut Uniforms)->Result<(),String>{
        self.encode_band(device,encoder,atmo,uniforms,None)
    }
    /// Invocations of one whole dispatch of `name` at the current view size.
    pub fn dispatch_count(&self,name:&str)->Result<u32,String>{
        let k=self.kernels.get(name).ok_or_else(||format!("No dynamic kernel {name}"))?;
        Ok(match name{"cloud-view-trace"|"cloud-view-high"|"cloud-view-box"=>self.view.trace_width*self.view.trace_height,"cloud-view-resolve-a"|"cloud-view-resolve-b"=>self.view.width*self.view.height,_=>k.default_count()})
    }
    /// `band` = instances [start, end) of the dispatch; only kernels with the
    /// engine `engineIndexBase` field (cloud-view-trace) can be banded. The bands of
    /// one dispatch together run exactly the same instances as the whole dispatch.
    pub fn encode_band(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&super::Atmosphere,uniforms:&mut Uniforms,band:Option<(u32,u32)>)->Result<(),String>{
        let name=uniforms.spec.name;let k=self.kernels.get(name).ok_or_else(||format!("No dynamic kernel {name}"))?;
        let banded=k.spec.fields.iter().any(|f|f.name=="engineIndexBase");
        if band.is_some()&&!banded{return Err(format!("{name}: dispatch cannot be banded"));}
        let whole=match name{"cloud-view-trace"|"cloud-view-high"|"cloud-view-box"=>self.view.trace_width*self.view.trace_height,"cloud-view-resolve-a"|"cloud-view-resolve-b"=>self.view.width*self.view.height,_=>k.default_count()};
        // Three's trailing dispatch-count uniform is part of the generated ABI.
        // Engine-added fields (`engine*`, e.g. engineHorizonCloud) are appended after upstream's
        // trailing count, so the count is the last non-engine field.
        let count_field=k.spec.fields.iter().rev().find(|f|!f.name.starts_with("engine")).ok_or("missing count field")?;
        if count_field.scalar!="u32"||!count_field.source.is_empty(){return Err(format!("{name}: unexpected dispatch-count field"));}
        let (start,end)=band.unwrap_or((0,whole));
        if start>=end||end>whole{return Err(format!("{name}: invalid band {start}..{end} of {whole}"));}
        // The upstream bounds check compares the absolute instance index to the count.
        uniforms.set(count_field.name,&[end as f64])?;
        if banded{uniforms.set("engineIndexBase",&[start as f64])?;}
        let count=end-start;
        if name.starts_with("cloud-view-"){let width=if name.starts_with("cloud-view-resolve"){self.view.width}else{self.view.trace_width};let field=k.spec.fields.first().ok_or("missing width")?;uniforms.set(field.name,&[width as f64])?;}
        let mut resources=Vec::new();for b in k.spec.bindings.iter().filter(|b|b.binding!=k.spec.uniform_binding){
            let resource=match b.kind{
                Kind::Storage(_)=>match b.resource{"4 x 4"=>self.column.as_entire_binding(),"65 x 2"=>self.deck.as_entire_binding(),_=>return Err(format!("{name}: unknown storage {}",b.resource))},
                Kind::Sampler=>wgpu::BindingResource::Sampler(match b.resource{"ponlaiBaseShape64"|"streakFibres"=>&self.maps.repeat_trilinear,"ponlai-weather"|"ponlai-synoptic"=>&self.maps.repeat_linear,"ponlai-bounds"=>&self.maps.repeat_nearest,"cloudDome"|"cloudDomeRescale"=>&self.dome_sampler,_=>&self.clamp}),
                Kind::Sampled(_)|Kind::Write(_,_)=>wgpu::BindingResource::TextureView(self.texture(atmo,b.resource).ok_or_else(||format!("{name}: unknown texture {}",b.resource))?),
                Kind::Uniform(_)|Kind::ComparisonSampler|Kind::Depth(_)=>return Err("unexpected cloud resource kind".into()),
            };resources.push((b.binding,resource));
        }
        k.encode(device,encoder,uniforms,&resources,count)
    }
}

