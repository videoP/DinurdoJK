//! JKA BSP sky admission for a completed, layered Ponlai capture. Two texture
//! samples in steady state with clouds, no realtime cloud/atmosphere dispatches.
//! The global SDR grade follows the linear composite; HDR keeps engine post.
use super::capture::Cube;
use wgpu::util::DeviceExt;
const SLANG:&str=include_str!("bsp_display.slang");
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Target { pub format:wgpu::TextureFormat,pub samples:u32,pub sdr:bool,pub clouds_only:bool }
impl Target {
    pub fn supported(self)->bool{use wgpu::TextureFormat as F; if self.sdr {matches!(self.format,F::Rgba8Unorm|F::Bgra8Unorm|F::Rgba8UnormSrgb|F::Bgra8UnormSrgb|F::Rgba16Float)}else{self.format==F::Rgba16Float}}
    fn output_mode(self)->f32{if !self.sdr{0.}else if self.format.is_srgb()||self.format==wgpu::TextureFormat::Rgba16Float{2.}else{1.}}
}
pub struct Display {target:Target,pipeline:wgpu::RenderPipeline,cloud_atlas:Option<wgpu::ComputePipeline>,layout:wgpu::BindGroupLayout,sampler:wgpu::Sampler,screen:wgpu::Buffer,portal:wgpu::Buffer,groups:Option<[wgpu::BindGroup;2]>,cube:Option<Cube>,grade:Option<super::display_gpu::DisplayGpu>,noise:wgpu::TextureView,has_clouds:bool,
    /// One readback of the installed cube's frozen meter: buffer, map state, the cube's P.
    readback:Option<(wgpu::Buffer,Arc<AtomicU8>,i32)>,
    /// A completed reading not yet taken by the host: (EV, P the cube was stored at).
    measured:Option<(f64,i32)>,
    /// 2^EV of the displayed cube's meter, for the HDR read (raw x 2^EV / 2^P).
    hdr_exposure:Option<f32>,
    /// HDR only: display-grade's desaturation and white balance for the installed cube.
    hdr_grade:[f32;16],
    night_tint:[f32;4],
    sdr_grade:[f32;40],
    /// Current physical wind displacement and each full capture's frozen origin/height.
    wind:[f64;2],
    current_wind:([f64;2],f32),
    previous_wind:([f64;2],f32),
    /// Raw layered cube and background, plus the previous complete motion capture.
    display_views:Option<(wgpu::TextureView,wgpu::TextureView)>,
    previous_views:Option<(wgpu::TextureView,wgpu::TextureView)>,
    lighting_key:Option<super::capture::CaptureKey>,
    blend:f32,
    /// The SDR grade as one lookup, for a cube's grade (a live sky's changes each frame).
    table:Option<super::grade_table::GradeTable>,
    /// The sun in the installed cube and in the live sky, for the mirage.
    sun:([f64;3],f64),live_sun:([f64;3],f64),
    /// The live sky both cameras read while the clock moves, with its inverse pre-exposure.
    live:Option<(LiveViews,f32)>,
    /// The installed cube holds clouds (`has_clouds` follows the live look), and the inverse
    /// pre-exposure of the cube fading out.
    cube_clouds:bool,previous_read:f32}
fn cloud_atlas_pipeline(device:&wgpu::Device,display:&wgpu::BindGroupLayout)->Result<wgpu::ComputePipeline,String>{
    use blue_water_gpu::shader_host::entry::{loaded,output};
    let atlas=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Ponlai clouds over a sky atlas"),entries:&[
        loaded(0,wgpu::TextureViewDimension::D2),output(1,wgpu::TextureFormat::Rgba16Float,wgpu::TextureViewDimension::D2)]});
    let layout=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai clouds over a sky atlas"),bind_group_layouts:&[Some(display),Some(&atlas)],immediate_size:0});
    let source=format!("#define DJK_CLOUD_ATLAS\n{SLANG}");
    let module=crate::renderer::world::shader_input::prepare_capsule_stage(device,&source,"cloud_atlas",crate::slang_runtime::Stage::Compute,&Default::default(),&[&[0,1,2,3,4,5,6,7,8,9,10,11],&[0,1]],(8,8,1))?;
    Ok(device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor{label:Some("Ponlai clouds over a sky atlas"),layout:Some(&layout),module:&module,entry_point:Some("cloud_atlas"),compilation_options:Default::default(),cache:crate::pipeline_cache::get().as_ref()}))
}
/// The low sun's mirage (bsp_display.slang `mirage_direction`): r_ponlaiSunMirage, the frame's clock
/// and whether a sea continues under the sky (it then covers what is drawn below the horizon).
#[derive(Clone,Copy)]
pub struct Mirage{pub strength:f32,pub time:f32,pub open_sea:bool}
impl Mirage{
    /// The shader's `mirage_sun` and `mirage` for a sun toward `direction` drawn `size` times upstream's
    /// 1.1 degrees; zeros (no effect, no cost) for a high sun, one well under the horizon, or strength 0.
    fn uniform(self,(direction,size):([f64;3],f64))->[f32;8]{
        let smooth=|a:f32,b:f32,x:f32|{let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)};
        let disc=(1.1*size as f32).max(0.05);
        let elevation=(direction[1] as f32).clamp(-1.,1.).asin().to_degrees();
        let strength=self.strength.clamp(0.,2.)*smooth(-3.,-1.5,elevation/disc);
        // Begins at 10 degrees (a large sun: three radii) and is whole once the disc touches the horizon.
        let low=1.-smooth(disc.min(10.),(3.*disc).clamp(10.,30.),elevation);
        let ripple=strength*low;
        if !ripple.is_finite()||ripple<=0.{return [0.;8];}
        // The mirror line rises as the disc comes down to it. Past strength 1 mostly the edge grows:
        // a higher line or stronger bend would hide the sun long before it sets.
        let bounded=strength.min(1.3);
        [direction[0] as f32,direction[1] as f32,direction[2] as f32,disc.to_radians(),
            0.55*bounded*low,0.3*bounded*(1.-smooth(1.,3.5,elevation/disc)),ripple,self.time.rem_euclid(1024.)]
    }
}
/// The sun a displayed sky holds: its direction and disc size (r_blueSkySunSize).
fn drawn_sun(look:&super::display_state::FrozenLook)->([f64;3],f64){(look.sun_dir,look.engine.map_or(1.,|e|e.sun_size.clamp(0.1,30.)))}
/// The live sky's screen-sized dome, cloud layer and lower background (live.rs `Output`).
pub struct LiveViews{pub sky:wgpu::TextureView,pub cloud:wgpu::TextureView,pub down:wgpu::TextureView}
use std::sync::{Arc,atomic::{AtomicU8,Ordering}};
impl Display {
    /// Create on pipeline worker; reuse across cube, time and viewport changes.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,target:Target)->Result<Self,String>{
        if !target.supported(){return Err("unsupported Ponlai cached display target".into());}
        // The incident meter runs for HDR too: its EV sets the pre-exposure and the HDR read.
        let grade=Some(super::display_gpu::DisplayGpu::new_cached(device,queue)?);
        // Compute: the cloud layer over another sky's reflection atlas.
        let visibility=wgpu::ShaderStages::VERTEX_FRAGMENT|wgpu::ShaderStages::COMPUTE;
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Ponlai cached sky layout"),entries:&[
            wgpu::BindGroupLayoutEntry{binding:0,visibility,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:2,visibility,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},
            wgpu::BindGroupLayoutEntry{binding:3,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:4,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:5,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:6,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:7,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D3,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:8,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            // The live sky (live.rs): its dome and cloud layer, screen-sized and mirrored in x.
            wgpu::BindGroupLayoutEntry{binding:9,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:10,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},count:None},
            wgpu::BindGroupLayoutEntry{binding:11,visibility,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D3,multisampled:false},count:None},
        ]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai cached sky"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let module=|stage,entry|crate::renderer::world::shader_input::prepare_capsule_stage(device,SLANG,entry,stage,&Default::default(),&[&[0,1,2,3,4,5,6,7,8,9,10,11]],(1,1,1));
        let vs=module(crate::slang_runtime::Stage::Vertex,"sky_mask")?;
        // Choose the display pipeline independently of the expensive capture.
        let entry = if target.clouds_only { "cloud_overlay" } else { "sky_color" };
        let blend = target.clouds_only.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let fs=module(crate::slang_runtime::Stage::Fragment,entry)?;
        let scope=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("Ponlai cached BSP sky"),layout:Some(&pl),vertex:wgpu::VertexState{module:&vs,entry_point:Some("sky_mask"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:std::mem::size_of::<crate::scene::GpuVertex>() as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&wgpu::vertex_attr_array![0=>Float32x3]})]},fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some(entry),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:target.format,blend,write_mask:if target.clouds_only { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL }})]}),primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:crate::renderer::depth_format(),depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::GreaterEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:target.samples,..Default::default()},multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()});
        let cloud_atlas=if target.clouds_only{Some(cloud_atlas_pipeline(device,&layout)?)}else{None};
        if let Some(e)=futures_lite::future::block_on(scope.pop()){return Err(format!("Ponlai cached BSP pipeline: {e}"));}
        let camera=|label|device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some(label),contents:&[0;464],usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST});
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai cube sampler"),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
        let size=wgpu::Extent3d{width:64,height:64,depth_or_array_layers:1};
        let noise=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai cached sky original blue noise"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::R32Float,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        queue.write_texture(noise.as_image_copy(),include_bytes!("../../../../../../vendor/ponlai/blue-noise.r32f"),wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(64)},size);
        let table=target.sdr.then(||super::grade_table::GradeTable::new(device,grade.as_ref().unwrap().grade_lut()));
        Ok(Self{target,pipeline,cloud_atlas,layout,sampler,screen:camera("Ponlai screen camera"),portal:camera("Ponlai portal camera"),groups:None,cube:None,grade,noise:noise.create_view(&Default::default()),has_clouds:false,readback:None,measured:None,hdr_exposure:None,hdr_grade:[0.;16],night_tint:[0.;4],sdr_grade:[0.;40],wind:[0.;2],current_wind:([0.;2],1.),previous_wind:([0.;2],1.),sun:([0.,1.,0.],1.),live_sun:([0.,1.,0.],1.),display_views:None,previous_views:None,lighting_key:None,blend:1.,table,cube_clouds:false,previous_read:1.,live:None})
    }
    /// Called only for a GPU-completed capture or a validated cache upload.
    pub fn install(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,cube:Cube,look:&super::display_state::FrozenLook,tint:[f32;4],animated:bool)->Result<(),String>{
        // Keep the raw cache independent of target format. Use its own frozen
        // incident irradiance and pre-exposure to grade once, never every frame.
        let can_animate=self.can_animate()||self.live.is_some();
        let grade=self.grade.as_mut().ok_or("Ponlai display meter missing")?;
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai cached incident meter and global grade")});
        // Motion captures share the baseline pre-exposure and grade. Do not
        // restart the exposure meter or quantized pre-exposure feedback loop. Under a live sky the
        // captures follow the clock, so theirs may differ; the live sky meters and grades itself.
        let animated=animated && self.cube.as_ref().is_some_and(|old|self.live.is_some()||old.key.pre_exposure_bits==cube.key.pre_exposure_bits) && can_animate;
        if !animated { grade.encode_meter(device,&mut encoder,look.frozen_meter(&cube.irradiance))?; }
        // Read the frozen EV back once (PreExposure.ts takes P from the EV read back).
        let readback=if !animated { Some(device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai EV readback"),size:256,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false})) } else { None };
        if let Some(readback)=readback.as_ref(){encoder.copy_texture_to_buffer(grade.exposure_texture().ok_or("Ponlai exposure missing")?.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:readback,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(1)}},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});}
        let display_state=look.grade.with_night_tint(tint);
        let (view,down)=(cube.view.clone(),cube.down.clone());
        // Queue ordering publishes the full capture and its incident meter together.
        queue.submit([encoder.finish()]);
        if let Some(readback)=readback {
            let state=Arc::new(AtomicU8::new(0));let flag=state.clone();
            readback.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
            self.readback=Some((readback,state,cube.pre_exposure_stops()));self.measured=None;
        }
        self.previous_views=if animated{self.display_views.take()}else{None};
        self.previous_wind=self.current_wind;
        self.previous_read=self.cube.as_ref().unwrap_or(&cube).inverse_pre_exposure();
        self.current_wind=(cube.wind_origin,cube.cloud_height);
        self.display_views=Some((view,down));
        self.blend=if self.previous_views.is_some(){0.}else{1.};
        if !animated{self.lighting_key=Some(cube.key.clone());}
        self.rebind(device);
        self.cube=Some(cube);self.sun=drawn_sun(look);self.has_clouds=look.has_clouds;self.cube_clouds=look.has_clouds;self.hdr_grade=display_state.hdr_grade();self.sdr_grade=display_state.sdr_grade();self.night_tint=tint;
        if !animated||self.live.is_none(){self.bake_table(device,queue);}
        Ok(())
    }
    fn rebind(&mut self,device:&wgpu::Device){
        let Some((view,down))=self.display_views.as_ref()else{return;};
        let (old_view,old_down)=self.previous_views.as_ref().map_or((view,down),|(v,d)|(v,d));
        let Some(grade)=self.grade.as_ref()else{return;};let Some(exposure)=grade.exposure()else{return;};
        let live=self.live.as_ref().map(|(l,_)|l);
        // Without a live sky its layers are unread placeholders. A sky portal's camera only stands
        // elsewhere (same rotation and projection), so the live dome fits its pixels too.
        let make=|camera:&wgpu::Buffer|{
            let (down,sky,cloud)=live.map_or((down,down,down),|l|(&l.down,&l.sky,&l.cloud));
            device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai cached cube camera"),layout:&self.layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:camera.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(view)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::Sampler(&self.sampler)},wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&self.noise)},wgpu::BindGroupEntry{binding:4,resource:wgpu::BindingResource::TextureView(down)},wgpu::BindGroupEntry{binding:5,resource:wgpu::BindingResource::TextureView(old_view)},wgpu::BindGroupEntry{binding:6,resource:wgpu::BindingResource::TextureView(old_down)},wgpu::BindGroupEntry{binding:7,resource:wgpu::BindingResource::TextureView(grade.grade_lut())},wgpu::BindGroupEntry{binding:8,resource:wgpu::BindingResource::TextureView(exposure)},wgpu::BindGroupEntry{binding:9,resource:wgpu::BindingResource::TextureView(sky)},wgpu::BindGroupEntry{binding:10,resource:wgpu::BindingResource::TextureView(cloud)},wgpu::BindGroupEntry{binding:11,resource:wgpu::BindingResource::TextureView(self.table.as_ref().map_or(grade.grade_lut(),|t|t.view()))}]})
        };
        self.groups=Some([make(&self.screen),make(&self.portal)]);
    }
    /// The live sky is shown (live.rs).
    pub fn live(&self)->bool{self.live.is_some()}
    /// Show the live sky (also through a sky portal), or the cube again (None). The live frame's look grades
    /// it; a new bake's irradiance (`meter`: seconds since the last reading) advances the incident
    /// meter, whose EV is read back for the pre-exposure and the HDR read as for a cube.
    pub fn set_live(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,live:Option<(LiveViews,f32)>,look:Option<&super::display_state::FrozenLook>,irradiance:Option<&wgpu::TextureView>,meter:Option<f64>,tint:[f32;4],stops:i32)->Result<(),String>{
        let Some(live)=live else{if self.live.take().is_some(){self.rebind(device);}return Ok(());};
        if let Some(look)=look{
            let state=look.grade.with_night_tint(tint);self.hdr_grade=state.hdr_grade();self.sdr_grade=state.sdr_grade();self.night_tint=tint;self.has_clouds=look.has_clouds;self.live_sun=drawn_sun(look);
            if let (Some(dt),Some(irradiance))=(meter,irradiance){
                let grade=self.grade.as_mut().ok_or("Ponlai display meter missing")?;
                let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai live incident meter")});
                let mut input=look.frozen_meter(irradiance);input.dt=dt;input.reset=false;
                grade.encode_meter(device,&mut encoder,input)?;
                let readback=self.readback.is_none().then(||device.create_buffer(&wgpu::BufferDescriptor{label:Some("Ponlai live EV readback"),size:256,usage:wgpu::BufferUsages::MAP_READ|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}));
                if let Some(readback)=readback.as_ref(){encoder.copy_texture_to_buffer(grade.exposure_texture().ok_or("Ponlai exposure missing")?.as_image_copy(),wgpu::TexelCopyBufferInfo{buffer:readback,layout:wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(1)}},wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1});}
                queue.submit([encoder.finish()]);
                if let Some(readback)=readback{
                    let state=Arc::new(AtomicU8::new(0));let flag=state.clone();
                    readback.slice(..).map_async(wgpu::MapMode::Read,move|r|flag.store(if r.is_ok(){1}else{2},Ordering::Release));
                    self.readback=Some((readback,state,stops));
                }
            }
        }
        // Rebind on a new target or a new meter reading (the exposure's ping-pong view).
        let rebind=meter.is_some()||self.live.as_ref().is_none_or(|(old,_)|old.sky!=live.0.sky);
        self.live=Some(live);
        if rebind{self.rebind(device);}
        Ok(())
    }
    /// A baseline cube with a settled meter can be replaced by a cloud-motion capture that fades in.
    pub fn can_animate(&self)->bool{self.cube.is_some()&&self.hdr_exposure.is_some()&&self.readback.is_none()}
    /// A motion capture is still fading in.
    pub fn fading(&self)->bool{self.previous_views.is_some()}
    pub fn lighting_key(&self)->Option<&super::capture::CaptureKey>{self.lighting_key.as_ref()}
    pub fn set_blend(&mut self,device:&wgpu::Device,blend:f32){
        if self.previous_views.is_none(){return;}
        self.blend=blend.clamp(0.,1.);
        if self.blend>=1.{self.previous_views=None;self.rebind(device);}
    }
    pub fn has_clouds(&self)->bool{self.has_clouds}
    /// The cached cloud layers with their shell's offset and height; None without clouds.
    pub fn cloud_cover(&self)->Option<(&wgpu::TextureView,[f32;4])>{
        let (view,_)=self.display_views.as_ref().filter(|_|self.has_clouds&&self.cube_clouds)?;
        Some((view,self.wind_uniform(self.current_wind)))
    }
    /// Wind is updated each frame even while a new capture is in flight, and before an install.
    pub fn set_wind(&mut self,wind:[f64;2]){self.wind=wind;}
    fn wind_uniform(&self,anchor:([f64;2],f32))->[f32;4]{
        let delta=std::array::from_fn(|i|self.wind[i]-anchor.0[i]);
        let offset=super::sky_track::FrameState::cloud_wind_offset(delta);
        [offset[0] as f32,0.,offset[1] as f32,anchor.1]
    }
    /// Both targets grade the composed raw layers; picker edits only uniforms
    /// and never interrupt the motion crossfade or allocate another cube.
    pub fn regrade(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,look:&super::display_state::FrozenLook,tint:[f32;4])->Result<(),String>{
        if self.night_tint==tint{return Ok(());}
        let state=look.grade.with_night_tint(tint);
        self.hdr_grade=state.hdr_grade();self.sdr_grade=state.sdr_grade();self.night_tint=tint;if self.live.is_none(){self.bake_table(device,queue);}Ok(())
    }
    fn bake_table(&mut self,device:&wgpu::Device,queue:&wgpu::Queue){
        let columns=self.columns();if let Some(table)=self.table.as_mut(){table.update(device,queue,columns);}
    }
    /// The grade's columns while the dome grades itself, with its output mode (1 display values, 2
    /// linear ones): the water, map and models grade their own light with them (tw_water_grade.slang).
    /// Balance columns, desaturate/cool, tone in, tone out, curve, shade, highlight grey.
    pub fn water_grade(&self)->Option<([[f32;4];14],f32)>{
        if !self.target.sdr{return None;}Some((self.grade_columns()?,self.target.output_mode()))
    }
    fn grade_columns(&self)->Option<[[f32;4];14]>{
        if self.groups.is_none()||self.hdr_exposure.is_none(){return None;}
        Some(self.columns())
    }
    fn columns(&self)->[[f32;4];14]{
        let mut a=[[0f32;4];14];
        for i in 0..4{a[i].copy_from_slice(&self.hdr_grade[i*4..i*4+4]);}
        for i in 0..10{a[4+i].copy_from_slice(&self.sdr_grade[i*4..i*4+4]);}
        a
    }
    /// 2^EV of the displayed cube's meter: physical sky radiance to the dome's exposed linear.
    /// None while a new cube's own reading is pending: the last one is the old sky's, up to 2^16 off.
    pub fn sky_exposure(&self)->Option<f32>{self.hdr_exposure.filter(|_|self.live.is_some()||self.readback.is_none())}
    pub fn key(&self)->Option<&super::capture::CaptureKey>{self.cube.as_ref().map(|c|&c.key)}
    /// Meter and sky always come from the same displayed cube, even during replacement.
    pub fn irradiance(&self)->Option<&wgpu::TextureView>{self.cube.as_ref().map(|c|&c.irradiance)}
    /// The installed cube (its environment source feeds map relighting).
    pub fn cube(&self)->Option<&Cube>{self.cube.as_ref()}
    pub fn ready(&self,target:Target)->bool{self.groups.is_some()&&self.target==target&&(!target.clouds_only||self.has_clouds)&&(self.target.sdr||self.hdr_exposure.is_some())}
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
    pub fn update_camera(&self,queue:&wgpu::Queue,vp:glam::Mat4,size:[u32;2],portal:bool,mirage:Mirage){
        let Some(cube)=self.cube.as_ref()else{return;};let mut a=[0f32;116];a[..16].copy_from_slice(&vp.to_cols_array());a[16..32].copy_from_slice(&super::super::sky_ray_matrix(vp).to_cols_array());a[32]=size[0].max(1) as f32;a[33]=size[1].max(1) as f32;// HDR: the exposed image the upstream display chain starts from, raw x 2^EV / 2^P (display-grade).
        let live=self.live.as_ref();let inverse_pre=live.map_or(cube.inverse_pre_exposure(),|(_,i)|*i);a[34]=if self.target.sdr{inverse_pre}else{self.hdr_exposure.unwrap_or(0.)*inverse_pre};a[54]=if live.is_some(){1.}else{0.};a[35]=self.target.output_mode();if self.table.as_ref().is_some_and(|t|t.holds(&self.columns())){a[55]=super::grade_table::GradeTable::SIZE as f32;}a[36..52].copy_from_slice(&self.hdr_grade);a[52]=self.blend;a[53]=if self.has_clouds&&(live.is_none()||self.cube_clouds){1.}else{0.};a[113]=cube.inverse_pre_exposure()/inverse_pre;a[114]=self.previous_read/inverse_pre;a[56..60].copy_from_slice(&self.wind_uniform(self.current_wind));a[60..64].copy_from_slice(&self.wind_uniform(self.previous_wind));a[64..104].copy_from_slice(&self.sdr_grade);a[104..112].copy_from_slice(&mirage.uniform(if live.is_some(){self.live_sun}else{self.sun}));a[112]=if mirage.open_sea{-1f32.to_radians().sin()}else{0.};queue.write_buffer(if portal{&self.portal}else{&self.screen},0,bytemuck::cast_slice(&a));
    }
    /// Lay the shown clouds over another sky's reflection atlas: reads that sky from `source`, writes
    /// `MapEnvironment` level 0 to `target`. After `update_camera`, whose uniforms it reads.
    pub fn overlay_atlas(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,source:&wgpu::TextureView,target:&wgpu::TextureView){
        let (Some(pipeline),Some(groups))=(self.cloud_atlas.as_ref(),self.groups.as_ref())else{return;};
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai clouds over a sky atlas"),layout:&pipeline.get_bind_group_layout(1),entries:&[
            wgpu::BindGroupEntry{binding:0,resource:wgpu::BindingResource::TextureView(source)},
            wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(target)}]});
        let mut pass=encoder.begin_compute_pass(&wgpu::ComputePassDescriptor{label:Some("Ponlai clouds over a sky atlas"),timestamp_writes:None});
        pass.set_pipeline(pipeline);pass.set_bind_group(0,&groups[0],&[]);pass.set_bind_group(1,&group,&[]);
        let [w,h]=blue_water_gpu::map_environment::SKY_TEXELS;pass.dispatch_workgroups(w.div_ceil(8),h.div_ceil(8),1);
    }
    /// Changes whenever the shown clouds do: the cube, its fade, the wind and the exposure.
    pub fn cloud_stamp(&self)->u64{
        let cube=self.cube.as_ref().map(|c|(c.key.scene_digest,c.key.pre_exposure_bits));
        crate::pipeline_jobs::hash_config(&(cube,self.blend.to_bits(),self.wind.map(f64::to_bits),
            self.current_wind.0.map(f64::to_bits),self.hdr_exposure.map(f32::to_bits),self.night_tint.map(f32::to_bits)))
    }
    /// These clouds are a layer over another sky and can be laid over its atlas.
    pub fn overlays_atlas(&self)->bool{self.cloud_atlas.is_some()&&self.groups.is_some()&&self.has_clouds}
    pub fn bind<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,portal:bool)->bool{
        let Some(groups)=self.groups.as_ref()else{return false;};pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&groups[usize::from(portal)],&[]);true
    }
}

#[cfg(test)] mod target_tests {use super::*;#[test]fn sdr_and_hdr_target_admission(){use wgpu::TextureFormat as F; for f in [F::Bgra8Unorm,F::Bgra8UnormSrgb,F::Rgba16Float]{let t=Target{format:f,samples:4,sdr:true,clouds_only:false};assert!(t.supported());assert_eq!(t.output_mode(),if f==F::Bgra8Unorm{1.}else{2.});}assert!(!Target{format:F::Bgra8Unorm,samples:1,sdr:false,clouds_only:true}.supported());assert_eq!(Target{format:F::Rgba16Float,samples:1,sdr:false,clouds_only:true}.output_mode(),0.);}}
