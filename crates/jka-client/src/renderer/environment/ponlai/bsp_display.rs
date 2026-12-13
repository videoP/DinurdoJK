//! JKA BSP sky admission for a completed Ponlai capture. Only a cube sample in
//! gameplay; no cloud or atmosphere dispatches. SDR prepares the original global
//! display grade once per installed cube. Whole-screen post remains the engine's.
use super::{capture::Cube, cloud_runtime::ShaderLanguage};
use wgpu::util::DeviceExt;
const WGSL:&str=include_str!("bsp_display.wgsl");
const SLANG:&str=include_str!("bsp_display.slang");
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Target { pub format:wgpu::TextureFormat,pub samples:u32,pub sdr:bool }
impl Target {
    pub fn supported(self)->bool{use wgpu::TextureFormat as F; if self.sdr {matches!(self.format,F::Rgba8Unorm|F::Bgra8Unorm|F::Rgba8UnormSrgb|F::Bgra8UnormSrgb|F::Rgba16Float)}else{self.format==F::Rgba16Float}}
    fn output_mode(self)->f32{if !self.sdr{0.}else if self.format.is_srgb()||self.format==wgpu::TextureFormat::Rgba16Float{2.}else{1.}}
}
pub struct Display {target:Target,pipeline:wgpu::RenderPipeline,layout:wgpu::BindGroupLayout,sampler:wgpu::Sampler,screen:wgpu::Buffer,portal:wgpu::Buffer,groups:Option<[wgpu::BindGroup;2]>,cube:Option<Cube>,grade:Option<super::display_gpu::DisplayGpu>,noise:wgpu::TextureView,has_clouds:bool,
    /// One readback of the installed cube's frozen meter: buffer, map state, the cube's P.
    readback:Option<(wgpu::Buffer,Arc<AtomicU8>,i32)>,
    /// A completed reading not yet taken by the host: (EV, P the cube was stored at).
    measured:Option<(f64,i32)>,
    /// 2^EV of the displayed cube's meter, for the HDR read (raw x 2^EV / 2^P).
    hdr_exposure:Option<f32>,
    /// HDR only: display-grade's desaturation and white balance for the installed cube.
    hdr_grade:[f32;16]}
use std::sync::{Arc,atomic::{AtomicU8,Ordering}};
impl Display {
    /// Create on pipeline worker; reuse across cube, time and viewport changes.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,target:Target,language:ShaderLanguage)->Result<Self,String>{
        if !target.supported(){return Err("unsupported Ponlai cached display target".into());}
        // The incident meter runs for HDR too: its EV sets the pre-exposure and the HDR read.
        let grade=Some(super::display_gpu::DisplayGpu::new_cached(device,queue,language)?);
        let visibility=wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Ponlai cached sky layout"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
            wgpu::BindGroupLayoutEntry{binding:3,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:4,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
        ]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai cached sky"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let module=|stage,entry|match language{
            ShaderLanguage::Wgsl=>Ok(device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Ponlai BSP display"),source:wgpu::ShaderSource::Wgsl(WGSL.into())})),
            ShaderLanguage::SlangExperimental=>crate::renderer::world::shader_input::prepare_capsule_stage(device,SLANG,entry,stage,&Default::default(),&[&[0,1,2,3,4]],(1,1,1)),
        };
        let vs=module(crate::slang_runtime::Stage::Vertex,"sky_mask")?;
        let fs=module(crate::slang_runtime::Stage::Fragment,"sky_color")?;
        let scope=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("Ponlai cached BSP sky"),layout:Some(&pl),vertex:wgpu::VertexState{module:&vs,entry_point:Some("sky_mask"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<crate::scene::GpuVertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3]})]},fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some("sky_color"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:target.format,blend:None,write_mask:wgpu::ColorWrites::ALL})]}),primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::GreaterEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:target.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()});
        if let Some(e)=futures_lite::future::block_on(scope.pop()){return Err(format!("Ponlai cached BSP pipeline: {e}"));}
        let camera=|label|device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(label),contents:&[0;208],usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST});
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai cube sampler"),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
        let size=wgpu::Extent3d{width:64,height:64,depth_or_array_layers:1};
        let noise=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai cached sky original blue noise"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::R32Float,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        queue.write_texture(noise.as_image_copy(),include_bytes!("../../../../../../vendor/ponlai/blue-noise.r32f"),wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(64)},size);
        Ok(Self{target,pipeline,layout,sampler,screen:camera("Ponlai screen camera"),portal:camera("Ponlai portal camera"),groups:None,cube:None,grade,noise:noise.create_view(&Default::default()),has_clouds:false,readback:None,measured:None,hdr_exposure:None,hdr_grade:[0.;16]})
    }
    /// Called only for a GPU-completed capture or a validated cache upload.
    pub fn install(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,cube:Cube,look:&super::display_state::FrozenLook)->Result<(),String>{
        // Keep the raw cache independent of target format. Use its own frozen
        // incident irradiance and pre-exposure to grade once, never every frame.
        let grade=self.grade.as_mut().ok_or("Ponlai display meter missing")?;
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai cached incident meter and global grade")});
        grade.encode_meter(device,&mut encoder,look.frozen_meter(&cube.irradiance))?;
        // Read the frozen EV back once (PreExposure.ts takes P from the EV read back).
        let readback=device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai EV readback"),size:256,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        encoder.copy_texture_to_buffer(grade.exposure_texture().ok_or("Ponlai exposure missing")?.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:&readback,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(1)}},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});
        let (view,down)=if self.target.sdr{
            let size=wgpu::Extent3d{width:cube.key.size,height:cube.key.size,depth_or_array_layers:5};
            let codes=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai globally graded SDR cube"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
            for face in 0..5{
                let target=codes.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),base_array_layer:face as u32,array_layer_count:Some(1),..Default::default()});
                grade.encode_cached_grade(device,&mut encoder,&look.grade,&cube.faces[face],f64::from(f32::from_bits(cube.key.pre_exposure_bits)),&target)?;
            }
            let down_codes=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai graded SDR background"),size:cube.down_texture.size(),mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
            let down=down_codes.create_view(&Default::default());
            grade.encode_cached_grade(device,&mut encoder,&look.grade,&cube.down,f64::from(f32::from_bits(cube.key.pre_exposure_bits)),&down)?;
            (codes.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()}),down)
        }else{(cube.view.clone(),cube.down.clone())};
        // Queue ordering makes the five graded faces and background visible atomically to the next submitted draw.
        queue.submit([encoder.finish()]);
        let state=Arc::new(AtomicU8::new(0));let flag=state.clone();
        readback.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
        self.readback=Some((readback,state,cube.pre_exposure_stops()));self.measured=None;
        let make=|camera:&wgpu::Buffer|device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai cached cube camera"),layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:camera.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&view)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(&self.sampler)},wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&self.noise)},wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::TextureView(&down)}]});
        self.groups=Some([make(&self.screen),make(&self.portal)]);self.cube=Some(cube);self.has_clouds=look.has_clouds;self.hdr_grade=look.grade.hdr_grade();Ok(())
    }
    pub fn key(&self)->Option<&super::capture::CaptureKey>{self.cube.as_ref().map(|c|&c.key)}
    /// Meter and sky always come from the same displayed cube, even during replacement.
    pub fn irradiance(&self)->Option<&wgpu::TextureView>{self.cube.as_ref().map(|c|&c.irradiance)}
    /// The installed cube (its environment source feeds map relighting).
    pub fn cube(&self)->Option<&Cube>{self.cube.as_ref()}
    pub fn ready(&self,target:Target,blue_water_clouds:bool)->bool{self.groups.is_some()&&self.target==target&&!(blue_water_clouds&&self.has_clouds)&&(self.target.sdr||self.hdr_exposure.is_some())}
    /// Drive the EV readback. Returns a new reading once: (EV, P the cube was stored at).
    pub fn poll_exposure(&mut self,device:&wgpu::Device)->Option<(f64,i32)>{
        if let Some((buffer,state,stops))=self.readback.as_ref(){
            if state.load(Ordering::Acquire)==0{let _=device.poll(wgpu::PollType::Poll);}
            match state.load(Ordering::Acquire){
                0=>{},
                1=>{
                    let ev=buffer.slice(..16).get_mapped_range().ok().map(|data|f64::from(f32::from_le_bytes([data[0],data[1],data[2],data[3]])));
                    buffer.unmap();let stops=*stops;self.readback=None;
                    match ev.filter(|v|v.is_finite()){Some(ev)=>{self.hdr_exposure=Some(2f32.powf(ev as f32));self.measured=Some((ev,stops));},None=>eprintln!("[PONLAI] meter EV readback was not finite")}
                },
                _=>{self.readback=None;eprintln!("[PONLAI] meter EV readback failed");},
            }
        }
        self.measured.take()
    }
    pub fn update_camera(&self,queue:&wgpu::Queue,vp:glam::Mat4,size:[u32;2],portal:bool){
        let Some(cube)=self.cube.as_ref()else{return;};let mut a=[0f32;52];a[..16].copy_from_slice(&vp.to_cols_array());a[16..32].copy_from_slice(&vp.inverse().to_cols_array());a[32]=size[0].max(1) as f32;a[33]=size[1].max(1) as f32;// HDR: the exposed image the upstream display chain starts from, raw x 2^EV / 2^P (display-grade).
        a[34]=if self.target.sdr{1.}else{self.hdr_exposure.unwrap_or(0.)*cube.inverse_pre_exposure()};a[35]=self.target.output_mode();a[36..].copy_from_slice(&self.hdr_grade);queue.write_buffer(if portal{&self.portal}else{&self.screen},0,bytemuck::cast_slice(&a));
    }
    pub fn bind<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,portal:bool)->bool{
        let Some(groups)=self.groups.as_ref()else{return false;};pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&groups[usize::from(portal)],&[]);true
    }
}

#[cfg(test)] mod target_tests {use super::*;#[test]fn sdr_and_hdr_target_admission(){use wgpu::TextureFormat as F; for f in [F::Bgra8Unorm,F::Bgra8UnormSrgb,F::Rgba16Float]{let t=Target{format:f,samples:4,sdr:true};assert!(t.supported());assert_eq!(t.output_mode(),if f==F::Bgra8Unorm{1.}else{2.});}assert!(!Target{format:F::Bgra8Unorm,samples:1,sdr:false}.supported());assert_eq!(Target{format:F::Rgba16Float,samples:1,sdr:false}.output_mode(),0.);}}
