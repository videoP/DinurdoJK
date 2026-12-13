//! Exact default-island SDR finish after the upstream grade. The input holds
//! BT.709 display codes; this pass never tone-maps or grades a second time.
//! Run once at final output resolution, after any upscaling, before ungraded UI.
//! This does not require or change the gameplay scene's attachment format.
use super::cloud_runtime::ShaderLanguage;
use wgpu::util::DeviceExt;
const WGSL:&str=include_str!("display_finish.wgsl");
const SLANG:&str=include_str!("display_finish.slang");
const NOISE:&[u8;64*64*4]=include_bytes!("../../../../../../vendor/ponlai/blue-noise.r32f");

pub struct Finish { pipeline:wgpu::RenderPipeline,layout:wgpu::BindGroupLayout,noise:wgpu::TextureView,format:wgpu::TextureFormat }
#[derive(Clone,Copy)] pub struct Options { pub gamma:f32,pub calibration:bool }
impl Default for Options { fn default()->Self{Self{gamma:1.,calibration:false}} }
impl Finish {
    /// Prepare on the existing pipeline worker. No screen-size specialization.
    /// Only normalized SDR targets are accepted; HDR output has different upstream math.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,format:wgpu::TextureFormat,language:ShaderLanguage)->Result<Self,String>{
        use wgpu::TextureFormat as F;
        let entry=match format {F::Rgba8Unorm|F::Bgra8Unorm=>"finish_unorm",F::Rgba8UnormSrgb|F::Bgra8UnormSrgb=>"finish_srgb",_=>return Err("Ponlai SDR finish requires an 8-bit normalized colour target".into())};
        let binding=|binding,ty|wgpu::BindGroupLayoutEntry{binding,visibility:wgpu::ShaderStages::FRAGMENT,ty,count:None};
        let image=||wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:false},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false};
        let layout=device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Ponlai SDR finish bindings"),entries:&[
            binding(0,wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:None}),binding(1,image()),binding(2,image()),
        ]});
        let pl=device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Ponlai SDR finish"),bind_group_layouts:&[Some(&layout)],immediate_size:0});
        let (vs,fs)=match language{
            ShaderLanguage::Wgsl=>{let m=device.create_shader_module(wgpu::ShaderModuleDescriptor{label:Some("Ponlai SDR finish"),source:wgpu::ShaderSource::Wgsl(WGSL.into())});(m.clone(),m)},
            ShaderLanguage::SlangExperimental=>{
                use crate::slang_runtime::Stage;
                use crate::renderer::world::shader_input::prepare_capsule_stage as compile;
                (compile(device,SLANG,"vertex",Stage::Vertex,&Default::default(),&[&[]],(1,1,1))?,compile(device,SLANG,entry,Stage::Fragment,&Default::default(),&[&[0,1,2]],(1,1,1))?)
            }
        };
        let scope=device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline=device.create_render_pipeline(&wgpu::RenderPipelineDescriptor{label:Some("Ponlai SDR finish"),layout:Some(&pl),vertex:wgpu::VertexState{module:&vs,entry_point:Some("vertex"),compilation_options:Default::default(),buffers:&[]},fragment:Some(wgpu::FragmentState{module:&fs,entry_point:Some(entry),compilation_options:Default::default(),targets:&[Some(format.into())]}),primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:crate::pipeline_cache::get().as_ref()});
        if let Some(e)=futures_lite::future::block_on(scope.pop()){return Err(format!("Ponlai SDR finish pipeline: {e}"));}
        let size=wgpu::Extent3d{width:64,height:64,depth_or_array_layers:1};
        let tile=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai original static blue noise"),size,mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:F::R32Float,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        queue.write_texture(tile.as_image_copy(),NOISE,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(64*4),rows_per_image:Some(64)},size);
        Ok(Self{pipeline,layout,noise:tile.create_view(&Default::default()),format})
    }
    /// Both textures must be full output size, single-sample, and distinct. The
    /// input is RGBA16F from DisplayGpu::encode_grade, or its display-code upscale.
    /// Do not run the engine gamma/tone mapper over the output afterward.
    /// `gamma` is Ponlai's output-code exponent, not JKA's inverse gamma cvar.
    pub fn encode(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,codes:&wgpu::Texture,output:&wgpu::Texture,options:Options)->Result<(),String>{
        let size=output.size();
        if codes==output || codes.size()!=size || size.width==0 || size.height==0 || size.depth_or_array_layers!=1 || codes.dimension()!=wgpu::TextureDimension::D2 || output.dimension()!=wgpu::TextureDimension::D2 || codes.sample_count()!=1 || output.sample_count()!=1 || codes.format()!=wgpu::TextureFormat::Rgba16Float || output.format()!=self.format || !codes.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING) || !output.usage().contains(wgpu::TextureUsages::RENDER_ATTACHMENT) || !options.gamma.is_finite() || options.gamma<=0. {return Err("invalid Ponlai SDR finish resources/options".into());}
        let words=[options.gamma.to_bits(),u32::from(options.calibration),size.width,size.height];
        let uniform=device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Ponlai SDR finish uniforms"),contents:bytemuck::cast_slice(&words),usage:wgpu::BufferUsages::UNIFORM});
        let view=wgpu::TextureViewDescriptor{mip_level_count:Some(1),array_layer_count:Some(1),dimension:Some(wgpu::TextureViewDimension::D2),..Default::default()};
        let input=codes.create_view(&view);let target=output.create_view(&view);
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Ponlai SDR finish"),layout:&self.layout,entries:&[
            wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:wgpu::BindingResource::TextureView(&input)},wgpu::BindGroupEntry{binding:2,resource:wgpu::BindingResource::TextureView(&self.noise)},
        ]});
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Ponlai final SDR output"),color_attachments:&[Some(wgpu::RenderPassColorAttachment{view:&target,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store}})],..Default::default()});
        pass.set_pipeline(&self.pipeline);pass.set_bind_group(0,&group,&[]);pass.draw(0..3,0..1);Ok(())
    }
}
