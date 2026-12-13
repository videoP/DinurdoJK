//! Offscreen capture of the *visible* Ponlai dome, not its lighting-only environment
//! panorama (which intentionally omits stars/discs). Host supplies per-face cloud/haze
//! state. Scene selection and the original display transform still require integration.
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
use super::{cloud_runtime::ShaderLanguage,raster::{RasterPass,Snapshot}};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureKey {
    /// Canonical hash of all actual generation inputs: algorithm versions, hour,
    /// weather, medium, assets, drift, exposure and selected sky/cloud backends.
    /// The owner must produce this from a frozen scene snapshot, not wall clock.
    pub scene_digest:[u8;32],
    pub size:u32,
    /// The actual pre-exposure scalar supplied to the original dome's MRT.
    pub pre_exposure_bits:u32,
    pub eye_bits:[u32;3],
}
#[derive(Clone,Copy)]
pub struct FaceCamera{pub projection:glam::Mat4,pub view:glam::Mat4,pub eye:glam::Vec3,pub size:u32}
impl FaceCamera {
    /// WGPU cube face order and orientation, in Ponlai Y-up metres.
    pub fn new(face:u32,size:u32,eye:glam::Vec3)->Result<Self,String>{
        if size==0||!eye.is_finite(){return Err("invalid Ponlai face camera".into());}
        use glam::Vec3 as V;
        let (forward,up)=match face{0=>(V::X,V::Y),1=>(V::NEG_X,V::Y),2=>(V::Y,V::NEG_Z),3=>(V::NEG_Y,V::Z),4=>(V::Z,V::Y),5=>(V::NEG_Z,V::Y),_=>return Err("invalid cube face".into())};
        // Three's RH camera has the opposite horizontal axis to WGPU cube UVs.
        // Mirror clip X; the capture raster pipeline also reverses its winding.
        let mut projection=glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_2,1.,0.1,5000.);
        projection.x_axis=-projection.x_axis;
        Ok(Self{projection,view:glam::Mat4::look_to_rh(eye,forward,up),eye,size})
    }
}
#[derive(Clone)]
pub struct Cube {
    pub key:CaptureKey,
    pub(super) texture:wgpu::Texture,
    pub view:wgpu::TextureView,
    pub(super) irradiance_texture:wgpu::Texture,
    /// Original sky-probe RGBA32F (RGB irradiance, alpha log2 meter luminance).
    pub irradiance:wgpu::TextureView,
    pub(super) faces:[wgpu::TextureView;6],
}
impl Cube {
    pub(super) fn new(device:&wgpu::Device,key:CaptureKey)->Self{
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai visible dome cube"),size:wgpu::Extent3d{width:key.size,height:key.size,depth_or_array_layers:6},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        let view=texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::Cube),..Default::default()});
        let faces=std::array::from_fn(|i|texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),base_array_layer:i as u32,array_layer_count:Some(1),..Default::default()}));
        let irradiance_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen incident irradiance"),size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba32Float,usage:wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let irradiance=irradiance_texture.create_view(&Default::default());
        Self{key,texture,view,faces,irradiance_texture,irradiance}
    }
    /// Undo the original dome's pre-exposure when consuming this linear capture.
    /// This is NOT the final display exposure or tone curve.
    pub fn inverse_pre_exposure(&self)->f32{1./f32::from_bits(self.key.pre_exposure_bits)}
    /// P: the whole stops (a power of two, PreExposure.ts) this cube was stored at.
    pub fn pre_exposure_stops(&self)->i32{f32::from_bits(self.key.pre_exposure_bits).log2().round() as i32}
}
struct Pending {cube:Cube,irradiance_encoded:bool,next:u32,eye:glam::Vec3,velocity:wgpu::TextureView,meter:wgpu::TextureView,done:Option<Arc<AtomicBool>>}
/// Blue Water's rule for the downward face (blue_water_sky.rs BAKED_SKY_DOWN_SIZE): the
/// unimportant -Y face is a real 2x2 render of the sky, bilinearly expanded to the face.
const DOWN_SIZE:u32=2;
struct Down {color:wgpu::TextureView,velocity:wgpu::TextureView,meter:wgpu::TextureView,expand:super::cloud_runtime::Raster,sampler:wgpu::Sampler}
pub struct Capture {dome:RasterPass,active:Option<Cube>,pending:Option<Pending>,down:Down}
impl Capture {
    /// Compile once on the pipeline worker. Capture size and time changes do not
    /// rebuild the pipeline. Use the upstream scene MRT formats, including R16 meter.
    pub fn new(device:&wgpu::Device,language:ShaderLanguage)->Result<Self,String>{
        let dome=RasterPass::new_mirrored_dome(device,language,&[wgpu::TextureFormat::Rgba16Float,wgpu::TextureFormat::Rgba16Float,wgpu::TextureFormat::R16Float])?;
        let small=|label,format|device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:DOWN_SIZE,height:DOWN_SIZE,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]}).create_view(&Default::default());
        use super::cloud_runtime::{Raster,MIP,MIP_SLANG};
        let expand=Raster::build(device,"Ponlai down face expand",MIP,wgpu::TextureFormat::Rgba16Float,match language{ShaderLanguage::Wgsl=>None,ShaderLanguage::SlangExperimental=>Some(MIP_SLANG)})?;
        let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai down face bilinear"),mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,..Default::default()});
        let down=Down{color:small("Ponlai down face 2x2",wgpu::TextureFormat::Rgba16Float),velocity:small("Ponlai down face velocity",wgpu::TextureFormat::Rgba16Float),meter:small("Ponlai down face meter",wgpu::TextureFormat::R16Float),expand,sampler};
        Ok(Self{dome,active:None,pending:None,down})
    }
    pub fn resources(&self)->impl Iterator<Item=(u32,u32,&'static str,&'static str,&'static str)>+'_ {self.dome.resources()}
    pub fn active(&self)->Option<&Cube>{self.active.as_ref()}
    /// Transfer the published result to the gameplay display owner.
    pub fn take_active(&mut self)->Option<Cube>{self.active.take()}
    pub fn cancel_pending(&mut self){self.pending=None;}
    /// Retain the old active cube until all six new draws have finished on the GPU.
    /// Coalescing slider changes is the host's responsibility; replacing pending
    /// drops its handles, not the previous published sky or already submitted work.
    pub fn request(&mut self,device:&wgpu::Device,key:CaptureKey,eye:glam::Vec3)->Result<bool,String>{
        let pre=f32::from_bits(key.pre_exposure_bits);
        if key.size==0||key.size>device.limits().max_texture_dimension_2d||!pre.is_finite()||pre<=0.||!pre.recip().is_finite()||!eye.is_finite()||eye.to_array().map(f32::to_bits)!=key.eye_bits{return Err("invalid Ponlai capture inputs".into());}
        if self.active.as_ref().is_some_and(|a|a.key==key){self.pending=None;return Ok(false);}
        if self.pending.as_ref().is_some_and(|p|p.cube.key==key){return Ok(false);}
        let scratch=|label,format|device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:key.size,height:key.size,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]}).create_view(&Default::default());
        let velocity=scratch("Ponlai capture velocity",wgpu::TextureFormat::Rgba16Float);let meter=scratch("Ponlai capture meter",wgpu::TextureFormat::R16Float);
        self.pending=Some(Pending{cube:Cube::new(device,key),irradiance_encoded:false,next:0,eye,velocity,meter,done:None});Ok(true)
    }
    /// Freeze the measured texel in the same submission that generates it.
    pub(super) fn freeze_irradiance(&mut self,encoder:&mut wgpu::CommandEncoder,source:&wgpu::Texture)->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        if p.irradiance_encoded||p.next!=0||source.format()!=wgpu::TextureFormat::Rgba32Float||source.size()!= (wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1}){return Err("invalid frozen Ponlai irradiance source".into());}
        encoder.copy_texture_to_texture(source.as_image_copy(),p.cube.irradiance_texture.as_image_copy(),source.size());p.irradiance_encoded=true;Ok(())
    }
    pub fn next_camera(&self)->Option<(u32,FaceCamera)>{let p=self.pending.as_ref()?;if p.next>=6{return None;}Some((p.next,FaceCamera::new(p.next,p.cube.key.size,p.eye).ok()?))}
    /// Install only a validated completed disk capture for the current desired key.
    pub fn install_cached(&mut self, cube:Cube, desired:&CaptureKey)->bool {
        if &cube.key!=desired{return false;}
        self.pending=None;self.active=Some(cube);true
    }
    pub fn progress(&self)->Option<(u32,u32)>{self.pending.as_ref().map(|p|(p.next,6))}
    /// One face per call: caller has already encoded its cloud/view/haze work and
    /// frozen the matching lighting state. We submit the encoder together with the
    /// dome draw, so the completion callback never races an unsubmitted command.
    /// Missing uniforms/bindings cause an error, never a substitute sky.
    pub fn submit_face(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,mut encoder:wgpu::CommandEncoder,key:&CaptureKey,face:u32,mut snapshot:Snapshot,resources:&[(u32,u32,wgpu::BindingResource<'_>)])->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        if !p.irradiance_encoded||&p.cube.key!=key||face!=p.next||face>=6{return Err("stale or out-of-order Ponlai face".into());}
        let down=face==3;
        let cam=FaceCamera::new(face,if down{DOWN_SIZE}else{key.size},p.eye)?;
        snapshot.dome_camera(cam.projection,cam.view,cam.eye,cam.projection*cam.view,cam.eye,[cam.size;2],[0.,0.])?;
        snapshot.set(1,0,"preExposure.scale",&[f32::from_bits(key.pre_exposure_bits) as f64])?;
        if down{
            self.dome.encode(device,&mut encoder,&snapshot,resources,&[&self.down.color,&self.down.velocity,&self.down.meter])?;
            self.down.expand.encode(device,&mut encoder,&self.down.sampler,&self.down.color,&p.cube.faces[3]);
        }else{
            self.dome.encode(device,&mut encoder,&snapshot,resources,&[&p.cube.faces[face as usize],&p.velocity,&p.meter])?;
        }
        queue.submit([encoder.finish()]);p.next+=1;
        if p.next==6{let done=Arc::new(AtomicBool::new(false));let flag=done.clone();queue.on_submitted_work_done(move||flag.store(true,Ordering::Release));p.done=Some(done);}
        Ok(())
    }
    /// Poll from the normal frame loop after device polling, without a CPU wait.
    /// The capture contains the original pre-exposed linear dome, not a graded SDR image.
    pub fn publish_ready(&mut self)->bool{
        if !self.pending.as_ref().and_then(|p|p.done.as_ref()).is_some_and(|flag|flag.load(Ordering::Acquire)){return false;}
        self.active=Some(self.pending.take().unwrap().cube);true
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn cube_uvs_match_wgpu(){
        use glam::{Vec3 as V,Vec4};
        let frames=[(V::X,V::NEG_Z,V::NEG_Y),(V::NEG_X,V::Z,V::NEG_Y),(V::Y,V::X,V::Z),(V::NEG_Y,V::X,V::NEG_Z),(V::Z,V::X,V::NEG_Y),(V::NEG_Z,V::NEG_X,V::NEG_Y)];
        for (i,(forward,right,down)) in frames.into_iter().enumerate(){
            let c=FaceCamera::new(i as u32,512,V::ZERO).unwrap();
            let dir=forward+right*0.3+down*0.4;
            let clip=c.projection*c.view*Vec4::new(dir.x,dir.y,dir.z,1.);
            assert!((clip.x/clip.w-0.3).abs()<1e-5);assert!((clip.y/clip.w+0.4).abs()<1e-5);
        }
    }
    #[test]fn faces_match_cube_axes(){let dirs=[glam::Vec3::X,glam::Vec3::NEG_X,glam::Vec3::Y,glam::Vec3::NEG_Y,glam::Vec3::Z,glam::Vec3::NEG_Z];for (face,dir) in dirs.into_iter().enumerate(){let cam=FaceCamera::new(face as u32,512,glam::Vec3::ZERO).unwrap();assert!((cam.view.transform_vector3(dir)-glam::Vec3::NEG_Z).length()<1e-5);}}
}
