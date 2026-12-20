//! Original VolumetricHaze visibility and light graph on the upstream default grid.
//! The visibility graph here is the upstream *no HazeCover* branch. A map-specific
//! cover/ambient-probe implementation is still required for complete land parity.
//! Supply real depth maps and their transforms; never manufacture clear visibility.
use super::{Atmosphere,capture::FaceCamera,cloud_runtime::{CloudGpu,Kernel,ShaderLanguage,Uniforms},generation::FaceHaze,haze_state::HazeState,sky_bake::Products,sky_track::FrameState};
use wgpu::BindingResource as B;
pub const SIZE:[u32;3]=[160,90,64];
pub(super) const REST:u32=16; // HAZE_DEFAULTS.restFrames
const ID3:[f64;9]=[1.,0.,0.,0.,1.,0.,0.,0.,1.];
fn mat(m:glam::Mat4)->[f64;16]{m.to_cols_array().map(f64::from)}
fn halton(mut n:u32,b:u32)->f64{let(mut f,mut v)=(1.,0.);while n>0{f/=f64::from(b);v+=f*f64::from(n%b);n/=b;}v}
fn volume(device:&wgpu::Device,label:&str)->wgpu::TextureView{volume_texture(device,label).create_view(&Default::default())}
fn volume_texture(device:&wgpu::Device,label:&str)->wgpu::Texture{device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:SIZE[0],height:SIZE[1],depth_or_array_layers:SIZE[2]},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D3,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::STORAGE_BINDING|wgpu::TextureUsages::COPY_SRC,view_formats:&[]})}
/// The original two-step shadow map's resources, in Ponlai metres/Y-up coordinates.
/// Both layers must belong to the frozen state. `ready` is upstream's actual map state.
pub struct SunMaps<'a>{pub depth:&'a wgpu::TextureView,pub coordinate:glam::Mat4,pub to_previous:glam::Mat4,pub weight:f64,pub size:[u32;2],pub ready:bool}
/// Actual Clouds.shadowAlongBeam uniforms, plus wind integration for drifting fog.
/// The host owns these; camera-dependent values must match the already baked map.
#[derive(Clone,Copy)]pub struct CloudShadowState{pub origin:[f64;3],pub centre:[f64;2],pub fade:[f64;4],pub fade_direction:[f64;3],pub wind_displacement:[f64;2],pub gust_time:f64}
impl CloudShadowState{
 pub fn apply_compute(&self,u:&mut Uniforms)->Result<(),String>{for(n,v)in [("clouds.origin",self.origin.as_slice()),("clouds.shadowCentre",self.centre.as_slice()),("clouds.shadowFade",self.fade.as_slice()),("clouds.shadowFadeDirection",self.fade_direction.as_slice()),("shared.wind.displacement",self.wind_displacement.as_slice()),("shared.wind.gustTime",std::slice::from_ref(&self.gust_time))]{let present=u.fields().any(|(_,s)|s==n);if present{u.set(n,v)?;}}Ok(())}
 pub fn apply_raster(&self,u:&mut super::raster::Snapshot)->Result<(),String>{let fields:Vec<_>=u.fields().collect();for(g,b,n,s,_)in fields{let v=match s{"clouds.origin"=>self.origin.as_slice(),"clouds.shadowCentre"=>self.centre.as_slice(),"clouds.shadowFade"=>self.fade.as_slice(),"clouds.shadowFadeDirection"=>self.fade_direction.as_slice(),_=>continue};u.set(g,b,n,v)?;}Ok(())}
}
pub struct HazeGpu{visibility:[wgpu::TextureView;2],light:wgpu::TextureView,light_texture:wgpu::Texture,shadow:[Kernel;2],integrate:[Kernel;2],sampler:wgpu::Sampler,comparison:wgpu::Sampler}
impl HazeGpu{
 /// Pipeline preparation must execute on a worker. This never runs on a cache hit.
 pub fn new(device:&wgpu::Device,language:ShaderLanguage)->Result<Self,String>{
 let shadow=[Kernel::new(device,"haze-visibility-a",language)?,Kernel::new(device,"haze-visibility-b",language)?];let integrate=[Kernel::new(device,"haze-light-a",language)?,Kernel::new(device,"haze-light-b",language)?];
 let sampler=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai haze linear clamp"),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
 let comparison=device.create_sampler(&wgpu::SamplerDescriptor{label:Some("Ponlai SunShadow LessEqual"),compare:Some(wgpu::CompareFunction::LessEqual),min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
 let light_texture=volume_texture(device,"Ponlai haze light");
 Ok(Self{visibility:[volume(device,"Ponlai haze visibility0"),volume(device,"Ponlai haze visibility1")],light:light_texture.create_view(&Default::default()),light_texture,shadow,integrate,sampler,comparison})
 }
 pub fn output(&self)->(&wgpu::TextureView,&wgpu::Sampler){(&self.light,&self.sampler)}
 /// The light volume itself, for the cube's sea haze (capture.rs `freeze_haze`).
 pub fn light_texture(&self)->&wgpu::Texture{&self.light_texture}
 pub fn begin_face(&self,camera:FaceCamera)->FaceRest{FaceRest{camera,next:0,lit:false}}
}
pub struct FaceRest{camera:FaceCamera,next:u32,lit:bool}
impl FaceRest{
 pub fn progress(&self)->(u32,u32){(self.next+if self.lit{1}else{0},REST+1)}
 pub fn done(&self)->bool{self.lit}
 /// Record exactly one upstream shadow rest sample, or the final light pass.
 /// Submit in order; the outer generation controller must enforce one outstanding
 /// GPU ticket. No readback or CPU wait. Discard this FaceRest on stale input/error.
 pub fn encode_next(&mut self,gpu:&HazeGpu,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,state:&FrameState,haze:&HazeState,atmo:&Atmosphere,cloud:&CloudGpu,products:&Products<'_>,sun:&SunMaps<'_>,wind:&CloudShadowState,pre_exposure:f64,band_push:f64,subsamples:u32)->Result<(),String>{
 if self.lit{return Err("Ponlai haze face already complete".into());}
 let camera=HazeCamera{projection:self.camera.projection,view:self.camera.view,eye:self.camera.eye};
 let ctx=HazeFrame{gpu,state,haze,atmo,cloud,products,sun,wind,pre_exposure,band_push,subsamples};
 if self.next<REST{
 // Exact frozen camera; the running reprojection branch is inactive at rest.
 let idx=(self.next%2)as usize;
 ctx.visibility(device,encoder,&camera,idx,self.next+1,f64::from(self.next),camera.projection*camera.view,if self.next==0{1.}else{0.05})?;self.next+=1;
 }else{ctx.light(device,encoder,&camera,((REST-1)%2)as usize)?;self.lit=true;}
 Ok(())
 }
 /// Call only after final light dispatch, in command order, when drawing the dome.
 pub fn dome_fields(&self,state:&HazeState)->Result<DomeFields,String>{if !self.lit{return Err("haze light volume not encoded".into());}dome_fields(&HazeCamera{projection:self.camera.projection,view:self.camera.view,eye:self.camera.eye},state)}
}
/// The camera a haze grid is laid along: a cube face, or the live sky's view (live.rs).
#[derive(Clone,Copy)]pub struct HazeCamera{pub projection:glam::Mat4,pub view:glam::Mat4,pub eye:glam::Vec3}
/// The dome's haze uniforms for a light volume laid along `camera`.
pub fn dome_fields(camera:&HazeCamera,state:&HazeState)->Result<DomeFields,String>{let mut fields=Vec::new();for n in ["haze.far","haze.slices","haze.gridSize","haze.switches","haze.sigma","haze.layer","haze.ground"]{fields.push((n,state.get(n).ok_or("missing haze dome state")?.to_vec()));}fields.push(("haze.cameraInverse",mat(camera.view).to_vec()));fields.push(("haze.gridProjection",mat(camera.projection).to_vec()));fields.push(("haze.origin",camera.eye.to_array().map(f64::from).to_vec()));Ok(DomeFields(fields))}
/// One frame's haze inputs, shared by the frozen rest (FaceRest) and the live running path.
pub struct HazeFrame<'a>{pub gpu:&'a HazeGpu,pub state:&'a FrameState,pub haze:&'a HazeState,pub atmo:&'a Atmosphere,pub cloud:&'a CloudGpu,pub products:&'a Products<'a>,pub sun:&'a SunMaps<'a>,pub wind:&'a CloudShadowState,pub pre_exposure:f64,pub band_push:f64,pub subsamples:u32}
impl HazeFrame<'_>{
 fn check(&self)->Result<(),String>{if !(1..=8).contains(&self.subsamples)||!self.pre_exposure.is_finite()||self.pre_exposure<=0.||!self.band_push.is_finite()||self.sun.size.contains(&0)||!(0. ..=1.).contains(&self.sun.weight){return Err("invalid Ponlai haze frame state".into());}Ok(())}
 fn uniforms(&self,name:&str,camera:&HazeCamera)->Result<Uniforms,String>{
 let mut u=Uniforms::new(name)?;self.state.apply_compute(&mut u)?;self.haze.apply_compute(&mut u)?;self.wind.apply_compute(&mut u)?;
 u.set("haze.gridInverse",&mat(camera.projection.inverse()))?;u.set("haze.cameraWorld",&mat(camera.view.inverse()))?;u.set("haze.origin",&camera.eye.to_array().map(f64::from))?;Ok(u)
 }
 /// One shadow-visibility sample into visibility[`idx`] (reading the other): VolumetricHaze's
 /// `sequence` from halton(`sequence`), `restIndex` (-1 on the running path), the camera the
 /// history is reprojected from, and the history blend.
 pub fn visibility(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,camera:&HazeCamera,idx:usize,sequence:u32,rest_index:f64,previous_vp:glam::Mat4,blend:f64)->Result<(),String>{
 self.check()?;let gpu=self.gpu;let k=&gpu.shadow[idx];let name=if idx==0{"haze-visibility-a"}else{"haze-visibility-b"};
 let mut u=self.uniforms(name,camera)?;let sun=self.sun;
 u.set("haze.sequence",&[halton(sequence,2),halton(sequence,3),halton(sequence,5)])?;u.set("haze.restIndex",&[rest_index])?;u.set("haze.subSamples",&[f64::from(self.subsamples)])?;
 u.set("haze.previousViewProjection",&mat(previous_vp))?;u.set("haze.blend",&[blend])?;
 u.set("sunShadow.coordinate",&mat(sun.coordinate))?;u.set("sunShadow.toPrevious",&mat(sun.to_previous))?;u.set("sunShadow.weight",&[sun.weight])?;u.set("sunShadow.mapSize",&sun.size.map(f64::from))?;u.set("sunShadow.ready",&[if sun.ready{1.}else{0.}])?;
 // LIGHT_DEBUG.noShadow, production default (actual shadow maps are read).
 u.set("nodeUniform23",&[0.])?;u.set("nodeUniform30",&[f64::from(k.default_count())])?;
 k.encode(device,encoder,&u,&[(1,B::Sampler(&gpu.comparison)),(2,B::TextureView(sun.depth)),(3,B::Sampler(self.cloud.clamp_sampler())),(4,B::TextureView(&self.cloud.shadow.view)),(5,B::Sampler(&gpu.sampler)),(6,B::TextureView(&gpu.visibility[1-idx])),(7,B::TextureView(&gpu.visibility[idx]))],k.default_count())
 }
 /// The light pass from visibility[`idx`] into the light volume.
 pub fn light(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,camera:&HazeCamera,idx:usize)->Result<(),String>{
 self.check()?;let gpu=self.gpu;let k=&gpu.integrate[idx];let name=if idx==0{"haze-light-a"}else{"haze-light-b"};
 let mut u=self.uniforms(name,camera)?;
 // Original untransformed fog texture UV matrix; LIGHT_DEBUG.sun = 1.
 u.set("nodeUniform20",&ID3)?;u.set("nodeUniform27",&[1.])?;u.set("band.bandPush",&[self.band_push])?;u.set("storePress.store",&[1.])?;u.set("preExposure.scale",&[self.pre_exposure])?;u.set("nodeUniform53",&[f64::from(k.default_count())])?;
 let atmo=self.atmo;let cloud=self.cloud;
 k.encode(device,encoder,&u,&[(1,cloud.column_buffer().as_entire_binding()),(2,B::TextureView(self.products.deck)),(3,B::Sampler(&gpu.sampler)),(4,B::TextureView(&gpu.visibility[idx])),(5,B::Sampler(cloud.clamp_sampler())),(6,B::TextureView(atmo.lut_view(6).ok_or("missing fog table")?)),(7,B::Sampler(cloud.clamp_sampler())),(8,B::TextureView(atmo.lut_view(7).ok_or("missing fog Mie table")?)),(9,B::TextureView(&gpu.light))],k.default_count())
 }
}
pub struct DomeFields(Vec<(&'static str,Vec<f64>)>);
impl DomeFields{pub fn fields(&self)->Vec<(&'static str,&[f64])>{self.0.iter().map(|(n,v)|(*n,v.as_slice())).collect()}}
impl HazeGpu{pub fn face_haze<'a>(&'a self,fields:&'a [(&'a str,&'a [f64])])->FaceHaze<'a>{FaceHaze{light:&self.light,sampler:&self.sampler,fields}}}
#[cfg(test)]mod tests{use super::*;#[test]fn rest_order(){assert_eq!(halton(1,2),0.5);assert_eq!(halton(2,2),0.25);assert_eq!(halton(3,2),0.75);assert_eq!((REST-1)%2,1);}}
