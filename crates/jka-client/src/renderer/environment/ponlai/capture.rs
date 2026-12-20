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
    /// Layers 0..5 are the stationary dome; layers 5..10 store C.rgb and T.a.
    pub(super) faces:[wgpu::TextureView;5],
    pub(super) cloud_faces:[wgpu::TextureView;5],
    /// Reconstructed from the frozen request on both generation and disk hit.
    pub(super) wind_origin:[f64;2],
    pub(super) cloud_height:f32,
    pub(super) down_texture:wgpu::Texture,
    pub(super) down:wgpu::TextureView,
    /// The environment's source baked with this cube (sky_bake ENVIRONMENT_SOURCE equirect,
    /// radiance x 2^panoramaStops); `environment_read` undoes that store.
    pub(super) environment_texture:wgpu::Texture,
    pub environment:wgpu::TextureView,
    pub environment_read:f32,
    /// The seen panorama baked with this cube (sky_bake SEEN_PANORAMA, the same store and read as
    /// the environment's source): the sky the sea reflects (Water.ts `sky.sample`).
    pub(super) seen_texture:wgpu::Texture,
    pub seen:wgpu::TextureView,
    /// The haze's light volume over the sea (r_tidewaterPonlaiSea): for each of SEA_HAZE_FACES, the
    /// grid's rows SEA_HAZE_ROWS (the horizon and below) of the face's frozen volume, stacked in y.
    pub(super) haze_texture:wgpu::Texture,
    pub haze:wgpu::TextureView,
}
/// The side faces whose haze volumes the sea reads, in block order (+X, -X, +Z, -Z).
pub const SEA_HAZE_FACES:[u32;4]=[0,1,4,5];
/// The first grid row kept and the rows per face: the horizon's row (45) with the tricubic
/// filter's margin above it, down to the grid's last row.
pub const SEA_HAZE_ROWS:[u32;2]=[42,48];
pub fn sea_haze_size()->[u32;3]{let g=super::haze_gpu::SIZE;[g[0],SEA_HAZE_ROWS[1]*SEA_HAZE_FACES.len() as u32,g[2]]}
impl Cube {
    pub(super) fn new(device:&wgpu::Device,key:CaptureKey)->Self{
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai stationary sky + cloud layers"),size:wgpu::Extent3d{width:key.size,height:key.size,depth_or_array_layers:10},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        let view=texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2Array),..Default::default()});
        let faces=std::array::from_fn(|i|texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),base_array_layer:i as u32,array_layer_count:Some(1),..Default::default()}));
        let cloud_faces=std::array::from_fn(|i|texture.create_view(&wgpu::TextureViewDescriptor{dimension:Some(wgpu::TextureViewDimension::D2),base_array_layer:i as u32+5,array_layer_count:Some(1),..Default::default()}));
        let down_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai visible background 2x2"),size:wgpu::Extent3d{width:2,height:2,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST,view_formats:&[]});
        let down=down_texture.create_view(&Default::default());
        let irradiance_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen incident irradiance"),size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba32Float,usage:wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let irradiance=irradiance_texture.create_view(&Default::default());
        let [w,h]=super::sky_bake::ENVIRONMENT_SOURCE;
        let environment_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen environment source"),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let environment=environment_texture.create_view(&Default::default());
        let [sw,sh]=super::sky_bake::SEEN_PANORAMA;
        let seen_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen seen panorama"),size:wgpu::Extent3d{width:sw,height:sh,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let seen=seen_texture.create_view(&Default::default());
        let [hw,hh,hd]=sea_haze_size();
        let haze_texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai frozen sea haze"),size:wgpu::Extent3d{width:hw,height:hh,depth_or_array_layers:hd},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::COPY_SRC|wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let haze=haze_texture.create_view(&Default::default());
        Self{key,texture,view,faces,cloud_faces,wind_origin:[0.;2],cloud_height:1.,down_texture,down,irradiance_texture,irradiance,environment_texture,environment,environment_read:0.,seen_texture,seen,haze_texture,haze}
    }
    /// Undo the original dome's pre-exposure when consuming this linear capture.
    /// This is NOT the final display exposure or tone curve.
    pub fn inverse_pre_exposure(&self)->f32{1./f32::from_bits(self.key.pre_exposure_bits)}
    /// P: the whole stops (a power of two, PreExposure.ts) this cube was stored at.
    pub fn pre_exposure_stops(&self)->i32{f32::from_bits(self.key.pre_exposure_bits).log2().round() as i32}
}
struct Pending {cube:Cube,irradiance_encoded:bool,next:u32,eye:glam::Vec3,meter:wgpu::TextureView,done:Option<Arc<AtomicBool>>}
/// Five high-resolution faces, in cube order with -Y omitted.
const VISIBLE_FACES:[u32;5]=[0,1,2,4,5];
pub struct Capture {dome:RasterPass,active:Option<Cube>,pending:Option<Pending>}
impl Capture {
    /// Compile once on the pipeline worker. Capture size and time changes do not
    /// rebuild the pipeline. Use the upstream scene MRT formats, including R16 meter.
    pub fn new(device:&wgpu::Device,language:ShaderLanguage)->Result<Self,String>{
        let dome=RasterPass::new_mirrored_dome(device,language,&[wgpu::TextureFormat::Rgba16Float,wgpu::TextureFormat::Rgba16Float,wgpu::TextureFormat::R16Float])?;
        Ok(Self{dome,active:None,pending:None})
    }
    pub fn resources(&self)->impl Iterator<Item=(u32,u32,&'static str,&'static str,&'static str)>+'_ {self.dome.resources()}
    /// The dome's raster pass (mirrored, three MRTs), for the live sky's per-frame draw.
    pub(super) fn dome(&self)->&RasterPass{&self.dome}
    pub fn active(&self)->Option<&Cube>{self.active.as_ref()}
    /// Transfer the published result to the gameplay display owner.
    pub fn take_active(&mut self)->Option<Cube>{self.active.take()}
    pub fn cancel_pending(&mut self){self.pending=None;}
    /// Retain the old active cube until all five new draws have finished on the GPU.
    /// Coalescing slider changes is the host's responsibility; replacing pending
    /// drops its handles, not the previous published sky or already submitted work.
    pub fn request(&mut self,device:&wgpu::Device,key:CaptureKey,eye:glam::Vec3)->Result<bool,String>{
        let pre=f32::from_bits(key.pre_exposure_bits);
        if key.size==0||key.size>device.limits().max_texture_dimension_2d||!pre.is_finite()||pre<=0.||!pre.recip().is_finite()||!eye.is_finite()||eye.to_array().map(f32::to_bits)!=key.eye_bits{return Err("invalid Ponlai capture inputs".into());}
        if self.active.as_ref().is_some_and(|a|a.key==key){self.pending=None;return Ok(false);}
        if self.pending.as_ref().is_some_and(|p|p.cube.key==key){return Ok(false);}
        let scratch=|label,format|device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:key.size,height:key.size,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]}).create_view(&Default::default());
        let meter=scratch("Ponlai capture meter",wgpu::TextureFormat::R16Float);
        self.pending=Some(Pending{cube:Cube::new(device,key),irradiance_encoded:false,next:0,eye,meter,done:None});Ok(true)
    }
    /// Freeze the measured texel in the same submission that generates it.
    pub(super) fn freeze_irradiance(&mut self,encoder:&mut wgpu::CommandEncoder,source:&wgpu::Texture)->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        if p.irradiance_encoded||p.next!=0||source.format()!=wgpu::TextureFormat::Rgba32Float||source.size()!= (wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1}){return Err("invalid frozen Ponlai irradiance source".into());}
        encoder.copy_texture_to_texture(source.as_image_copy(),p.cube.irradiance_texture.as_image_copy(),source.size());p.irradiance_encoded=true;Ok(())
    }
    /// Freeze the environment's source with the irradiance, in the same submission.
    pub(super) fn freeze_environment(&mut self,encoder:&mut wgpu::CommandEncoder,source:&wgpu::Texture,seen:&wgpu::Texture,read:f64)->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        if p.next!=0||source.format()!=wgpu::TextureFormat::Rgba16Float||source.size()!=p.cube.environment_texture.size()||!read.is_finite()||read<=0.{return Err("invalid frozen Ponlai environment source".into());}
        if seen.format()!=wgpu::TextureFormat::Rgba16Float||seen.size()!=p.cube.seen_texture.size(){return Err("invalid frozen Ponlai seen panorama".into());}
        encoder.copy_texture_to_texture(source.as_image_copy(),p.cube.environment_texture.as_image_copy(),source.size());
        encoder.copy_texture_to_texture(seen.as_image_copy(),p.cube.seen_texture.as_image_copy(),seen.size());p.cube.environment_read=read as f32;Ok(())
    }
    /// Keep a side face's haze light volume over the sea (SEA_HAZE_FACES), in the face's own submission.
    pub(super) fn freeze_haze(&mut self,encoder:&mut wgpu::CommandEncoder,face:u32,light:&wgpu::Texture)->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        let Some(block)=SEA_HAZE_FACES.iter().position(|&f|f==face) else {return Ok(());};
        let g=super::haze_gpu::SIZE;
        if light.size()!=(wgpu::Extent3d{width:g[0],height:g[1],depth_or_array_layers:g[2]})||light.format()!=wgpu::TextureFormat::Rgba16Float{return Err("invalid Ponlai haze light volume".into());}
        let [first,rows]=SEA_HAZE_ROWS;
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo{texture:light,mip_level:0,origin:wgpu::Origin3d{x:0,y:first,z:0},aspect:wgpu::TextureAspect::All},
            wgpu::TexelCopyTextureInfo{texture:&p.cube.haze_texture,mip_level:0,origin:wgpu::Origin3d{x:0,y:rows*block as u32,z:0},aspect:wgpu::TextureAspect::All},
            wgpu::Extent3d{width:g[0],height:rows,depth_or_array_layers:g[2]});
        Ok(())
    }
    /// Clear the independent lower background in pre-exposed linear radiance.
    /// Uses the same diffuse sea-body and night-ambient inputs as SkyBake, without
    /// directional sea-sun, celestial discs, clouds or haze. No new environment bake.
    pub(super) fn freeze_background(&self,encoder:&mut wgpu::CommandEncoder,state:&super::sky_track::FrameState)->Result<(),String>{
        let p=self.pending.as_ref().ok_or("no pending Ponlai capture")?;
        if !p.irradiance_encoded||p.next!=0{return Err("invalid Ponlai background freeze".into());}
        clear_background(encoder,&p.cube.down,state,f64::from(f32::from_bits(p.cube.key.pre_exposure_bits)))
    }
    pub fn next_camera(&self)->Option<(u32,FaceCamera)>{let p=self.pending.as_ref()?;let face=*VISIBLE_FACES.get(p.next as usize)?;Some((face,FaceCamera::new(face,p.cube.key.size,p.eye).ok()?))}
    /// Install only a validated completed disk capture for the current desired key.
    pub fn install_cached(&mut self, cube:Cube, desired:&CaptureKey)->bool {
        if &cube.key!=desired{return false;}
        self.pending=None;self.active=Some(cube);true
    }
    pub fn progress(&self)->Option<(u32,u32)>{self.pending.as_ref().map(|p|(p.next,5))}
    /// One face per call: caller has already encoded its cloud/view/haze work and
    /// frozen the matching lighting state. We submit the encoder together with the
    /// dome draw, so the completion callback never races an unsubmitted command.
    /// Missing uniforms/bindings cause an error, never a substitute sky.
    pub fn submit_face(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,mut encoder:wgpu::CommandEncoder,key:&CaptureKey,face:u32,mut snapshot:Snapshot,resources:&[(u32,u32,wgpu::BindingResource<'_>)])->Result<(),String>{
        let p=self.pending.as_mut().ok_or("no pending Ponlai capture")?;
        if !p.irradiance_encoded||&p.cube.key!=key||VISIBLE_FACES.get(p.next as usize)!=Some(&face){return Err("stale or out-of-order Ponlai face".into());}
        let cam=FaceCamera::new(face,key.size,p.eye)?;
        snapshot.dome_camera(cam.projection,cam.view,cam.eye,cam.projection*cam.view,cam.eye,[cam.size;2],[0.,0.])?;
        snapshot.set(1,0,"preExposure.scale",&[f32::from_bits(key.pre_exposure_bits) as f64])?;
        // Side faces only need the upper hemisphere. The display clamps horizon
        // samples to the last valid row and fades into the independent background.
        let scissor=if face==2{None}else{Some([0,0,key.size,key.size.div_ceil(2)])};
        self.dome.encode_scissored(device,&mut encoder,&snapshot,resources,&[&p.cube.faces[p.next as usize],&p.cube.cloud_faces[p.next as usize],&p.meter],scissor)?;
        queue.submit([encoder.finish()]);p.next+=1;
        if p.next==5{let done=Arc::new(AtomicBool::new(false));let flag=done.clone();queue.on_submitted_work_done(move||flag.store(true,Ordering::Release));p.done=Some(done);}
        Ok(())
    }
    /// Poll from the normal frame loop after device polling, without a CPU wait.
    /// The capture contains the original pre-exposed linear dome, not a graded SDR image.
    pub fn publish_ready(&mut self)->bool{
        if !self.pending.as_ref().and_then(|p|p.done.as_ref()).is_some_and(|flag|flag.load(Ordering::Acquire)){return false;}
        self.active=Some(self.pending.take().unwrap().cube);true
    }
}

/// Clear the independent lower background (Capture::freeze_background) into `target`, at pre-exposure `pre`.
pub(super) fn clear_background(encoder:&mut wgpu::CommandEncoder,target:&wgpu::TextureView,state:&super::sky_track::FrameState,pre:f64)->Result<(),String>{
        let scalar=|name|state.get(name).and_then(|v|v.first()).copied().filter(|v|v.is_finite()).ok_or_else(||format!("invalid Ponlai background {name}"));
        let night:[f64;3]=state.get("sky.displayNightAmbient").ok_or("missing Ponlai night ambient")?.try_into().map_err(|_|"invalid Ponlai night ambient")?;
        let ambient=scalar("sky.displayAmbientGain")?;
        let day=scalar("sky.daySky")?.max(0.)*scalar("sky.grade.daylight")?.clamp(0.,1.);
        let illum=scalar("sky.sunIlluminance")?/16.;
                if night.iter().any(|v|!v.is_finite()){return Err("nonfinite Ponlai night ambient".into());}
        let engine_floor=scalar("engine.skyControls")?;
        let rgb=background_rgb(night,ambient,day,illum,pre);
        let rgb:[f64;3]=std::array::from_fn(|i|(rgb[i]+[0.006,0.0105,0.02][i]*engine_floor*pre).clamp(0.,65504.));
        if rgb.iter().any(|v|!v.is_finite()){return Err("nonfinite Ponlai background".into());}
        let attachments=[Some(wgpu::RenderPassColorAttachment{view:target,depth_slice:None,resolve_target:None,ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color{r:rgb[0],g:rgb[1],b:rgb[2],a:1.}),store:wgpu::StoreOp::Store}})];
        let _pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor{label:Some("Ponlai diffuse lower background"),color_attachments:&attachments,..Default::default()});
        Ok(())
    }

fn background_rgb(night:[f64;3],ambient:f64,day:f64,illum:f64,pre:f64)->[f64;3]{
    let body=[0.0045,0.0125,0.0140];
    std::array::from_fn(|i|((body[i]*illum*day+night[i].max(0.))*ambient*pre).clamp(0.,65504.))
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn background_is_diffuse_and_preexposed(){
        assert_eq!(VISIBLE_FACES,[0,1,2,4,5]);
        assert_eq!(background_rgb([0.01,0.02,0.03],0.5,0.,1.,2.),[0.01,0.02,0.03]);
        assert_eq!(background_rgb([0.;3],1.,1.,1.,1.),[0.0045,0.0125,0.014]);
    }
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
