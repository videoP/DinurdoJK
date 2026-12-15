//! Upstream incident exposure and local tone/SDR grade offscreen passes.
//! Output is BT.709 code values shown as sRGB (NOT linear scene RGB). The caller must
//! present without a second gamma or tone mapping. The input is the real upstream-equivalent
//! sharp image: haze, Purkinje, bloom and resolve already applied by the host.
use super::{cloud_runtime::ShaderLanguage,display_state::State,exposure_keys::Keys,raster::{RasterPass,Snapshot}};
use wgpu::BindingResource as B;
const ID3:[f64;9]=[1.,0.,0.,0.,1.,0.,0.,0.,1.];
struct Image{texture:wgpu::Texture,view:wgpu::TextureView}
impl Image{
    fn new(device:&wgpu::Device,name:&str,size:[u32;3],format:wgpu::TextureFormat,dimension:wgpu::TextureDimension,usage:wgpu::TextureUsages)->Self{let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(name),size:wgpu::Extent3d{width:size[0],height:size[1],depth_or_array_layers:size[2]},mip_level_count:1,sample_count:1,dimension,format,usage,view_formats:&[]});let view=texture.create_view(&Default::default());Self{texture,view}}
    fn write(&self,queue:&wgpu::Queue,bytes:&[u8],bpp:u32){let size=self.texture.size();queue.write_texture(wgpu::TexelCopyTextureInfo{texture:&self.texture,mip_level:0,origin:wgpu::Origin3d::ZERO,aspect:wgpu::TextureAspect::All},bytes,wgpu::TexelCopyBufferLayout{offset:0,bytes_per_row:Some(size.width*bpp),rows_per_image:Some(size.height)},size);}
}
/// The original colour grade LUT alone, for the engine's whole-frame Ponlai grade (post tone
/// mapping 6). Constant upstream asset; the view keeps its texture alive.
pub(in crate::renderer) fn frame_grade_lut(device:&wgpu::Device,queue:&wgpu::Queue)->wgpu::TextureView{
    let lut=Image::new(device,"Ponlai frame grade LUT",[32,32,32],wgpu::TextureFormat::Rgba16Float,wgpu::TextureDimension::D3,wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_DST);
    lut.write(queue,include_bytes!("../../../../../../vendor/ponlai/grade.rgba16f"),8);
    lut.view
}
fn quad(name:&str)->Result<Snapshot,String>{let mut s=Snapshot::new(name)?;s.quad_camera()?;Ok(s)}
/// Caller supplies the real measured irradiance RGBA texel from SkyBake, including log2 meter
/// luminance in alpha, and the lifted key cosine as in Metering.ts (not raw solar elevation).
pub struct MeterInput<'a>{pub irradiance:&'a wgpu::TextureView,pub keys:Keys,pub key_color:[f64;3],pub lifted_key_y:f64,pub sky_fill:f64,pub offset:f64,pub dt:f64,pub reset:bool}
pub struct DisplayGpu{meter:RasterPass,luma:Option<RasterPass>,grid:Option<RasterPass>,grid_x:Option<RasterPass>,grid_y:Option<RasterPass>,grade:RasterPass,ev:[Image;2],previous:usize,valid:bool,luma_tex:Image,grid_tex:Image,grid_x_tex:Image,grid_y_tex:Image,lut:Image,identity:Image,sampler:wgpu::Sampler}
impl DisplayGpu{
    /// Prepare on the compilation worker. Keep all targets local: no scene format change.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue,language:ShaderLanguage)->Result<Self,String>{Self::prepare(device,queue,language,true)}
    pub fn new_cached(device:&wgpu::Device,queue:&wgpu::Queue,language:ShaderLanguage)->Result<Self,String>{Self::prepare(device,queue,language,false)}
    fn prepare(device:&wgpu::Device,queue:&wgpu::Queue,language:ShaderLanguage,local:bool)->Result<Self,String>{
        use wgpu::{TextureFormat as F,TextureDimension as D,TextureUsages as U};let pass=|name,fmt|RasterPass::new(device,name,language,&[fmt]);
        let img=|name,w,h,f|Image::new(device,name,[w,h,1],f,D::D2,U::TEXTURE_BINDING|U::RENDER_ATTACHMENT|U::COPY_DST);
        // COPY_SRC: the host reads the frozen EV back for pre-exposure and HDR exposure.
        let ev_img=|name|Image::new(device,name,[1,1,1],F::Rgba32Float,D::D2,U::TEXTURE_BINDING|U::RENDER_ATTACHMENT|U::COPY_DST|U::COPY_SRC);
        let ev=[ev_img("Ponlai exposure A"),ev_img("Ponlai exposure B")];for e in &ev{e.write(queue,&[0;16],16);}
        let lut_img=|name|Image::new(device,name,[32,32,32],F::Rgba16Float,D::D3,U::TEXTURE_BINDING|U::COPY_DST);
        let lut=lut_img("Ponlai original colour grade");let identity=lut_img("Ponlai identity grade");lut.write(queue,include_bytes!("../../../../../../vendor/ponlai/grade.rgba16f"),8);identity.write(queue,include_bytes!("../../../../../../vendor/ponlai/identity.rgba16f"),8);
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai display clamp"),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
        Ok(Self{meter:pass("display-incident-meter",F::Rgba32Float)?,luma:if local{Some(pass("display-LocalTone.Luma",F::Rgba16Float)?)}else{None},grid:if local{Some(pass("display-LocalTone.Grid",F::Rg16Float)?)}else{None},grid_x:if local{Some(pass("display-LocalTone.GridX",F::Rg16Float)?)}else{None},grid_y:if local{Some(pass("display-LocalTone.GridY",F::Rg16Float)?)}else{None},grade:pass("display-grade",F::Rgba16Float)?,ev,previous:0,valid:false,luma_tex:img("Ponlai packed luma",256,128,F::Rgba16Float),grid_tex:img("Ponlai tone grid",64,2081,F::Rg16Float),grid_x_tex:img("Ponlai tone grid X",64,2081,F::Rg16Float),grid_y_tex:img("Ponlai tone grid XY",64,2081,F::Rg16Float),lut,identity,sampler})
    }
    /// Must submit encoder before next call. Meter history advances on successful encoding;
    /// invalidate if caller abandons encoder or cuts scene. No CPU readback or stalls.
    pub fn reset(&mut self){self.valid=false;}
    pub fn encode_meter(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,input:MeterInput<'_>)->Result<(),String>{
        if !input.dt.is_finite()||input.dt<0.||!input.sky_fill.is_finite()||input.sky_fill<0.{return Err("invalid Ponlai meter input".into());}
        let mut s=quad("display-incident-meter")?;let k=input.keys;let snap=if input.reset||!self.valid||input.dt==0.{1.}else{0.};
        for(name,v)in [("meter.key",k.key),("meter.highlight",k.highlight),("meter.skyShare",k.sky),("meter.offset",input.offset),("meter.skyFill",input.sky_fill),("meter.liftedKeyY",input.lifted_key_y),("meter.dt",input.dt),("meter.up",k.adapt_up),("meter.down",k.adapt_down),("meter.snap",snap)]{s.set(1,2,name,&[v])?;}s.set(1,2,"meter.keyColor",&input.key_color)?;
        let next=1-self.previous;self.meter.encode(device,encoder,&s,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(input.irradiance)),(1,3,B::Sampler(&self.sampler)),(1,4,B::TextureView(&self.ev[self.previous].view))],&[&self.ev[next].view])?;self.previous=next;self.valid=true;Ok(())
    }
    pub(super) fn grade_lut(&self)->&wgpu::TextureView{&self.lut.view}
    pub fn exposure(&self)->Option<&wgpu::TextureView>{self.valid.then_some(&self.ev[self.previous].view)}
    /// Same texel as `exposure()`: .x is the EV (Exposure.ts), read back by the host.
    pub fn exposure_texture(&self)->Option<&wgpu::Texture>{self.valid.then_some(&self.ev[self.previous].texture)}
    /// Cached global grade: original PipelineDisplay with LOCAL_TONE_ON=false and vignette=0.
    /// No face-local adaptation or vignette, so identical input radiance gets identical codes across faces.
    pub fn encode_cached_grade(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,state:&State,sharp:&wgpu::TextureView,pre_exposure:f64,output:&wgpu::TextureView)->Result<(),String>{
        let ev=self.exposure().ok_or("Ponlai exposure missing")?;
        if !pre_exposure.is_finite()||pre_exposure<=0.{return Err("invalid Ponlai pre-exposure".into());}
        let mut s=quad("display-grade")?;s.set(1,2,"nodeUniform1",&ID3)?;s.set(1,2,"meter.preExposure",&[pre_exposure])?;state.apply(&mut s)?;
        s.set(1,2,"localTone.low",&[0.])?;s.set(1,2,"localTone.high",&[0.])?;s.set(1,2,"display.vignette",&[0.])?;
        self.grade.encode(device,encoder,&s,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(sharp)),(1,3,B::Sampler(&self.sampler)),(1,4,B::TextureView(ev)),(1,5,B::Sampler(&self.sampler)),(1,6,B::TextureView(&self.grid_y_tex.view)),(1,7,B::Sampler(&self.sampler)),(1,8,B::TextureView(&self.lut.view)),(1,9,B::Sampler(&self.sampler)),(1,10,B::TextureView(&self.identity.view))],&[output])
    }
    /// Four production local-tone passes, then the full grade closure. `output` is an FP16
    /// code-value scratch texture; keep it separate from the sharp input. The caller's final
    /// presentation uses display_finish::Finish for upstream dither/brightness and target encoding. Do not grade the sky twice.
    pub fn encode_grade(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,state:&State,sharp:&wgpu::TextureView,size:[u32;2],pre_exposure:f64,output:&wgpu::TextureView)->Result<(),String>{
        if size.contains(&0)||!pre_exposure.is_finite()||pre_exposure<=0.{return Err("invalid Ponlai grade input".into());}let ev=self.exposure().ok_or("Ponlai exposure missing")?;
        let mut s=quad("display-LocalTone.Luma")?;s.set(1,2,"nodeUniform1",&ID3)?;s.set(1,2,"meter.preExposure",&[pre_exposure])?;
        self.luma.as_ref().ok_or("local tone pipelines not prepared")?.encode(device,encoder,&s,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(sharp)),(1,3,B::Sampler(&self.sampler)),(1,4,B::TextureView(ev))],&[&self.luma_tex.view])?;
        self.grid.as_ref().ok_or("local tone pipelines not prepared")?.encode(device,encoder,&quad("display-LocalTone.Grid")?,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(&self.luma_tex.view))],&[&self.grid_tex.view])?;
        self.grid_x.as_ref().ok_or("local tone pipelines not prepared")?.encode(device,encoder,&quad("display-LocalTone.GridX")?,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(&self.grid_tex.view))],&[&self.grid_x_tex.view])?;
        let mut s=quad("display-LocalTone.GridY")?;s.set(1,0,"render.size",&size.map(f64::from))?;self.grid_y.as_ref().ok_or("local tone pipelines not prepared")?.encode(device,encoder,&s,&[(1,1,B::Sampler(&self.sampler)),(1,2,B::TextureView(&self.grid_x_tex.view))],&[&self.grid_y_tex.view])?;
        let mut s=quad("display-grade")?;s.set(1,2,"nodeUniform1",&ID3)?;s.set(1,2,"meter.preExposure",&[pre_exposure])?;state.apply(&mut s)?;
        self.grade.encode(device,encoder,&s,&[(1,0,B::Sampler(&self.sampler)),(1,1,B::TextureView(sharp)),(1,3,B::Sampler(&self.sampler)),(1,4,B::TextureView(ev)),(1,5,B::Sampler(&self.sampler)),(1,6,B::TextureView(&self.grid_y_tex.view)),(1,7,B::Sampler(&self.sampler)),(1,8,B::TextureView(&self.lut.view)),(1,9,B::Sampler(&self.sampler)),(1,10,B::TextureView(&self.identity.view))],&[output])
    }
}
