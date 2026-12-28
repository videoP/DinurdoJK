//! Cached-sky transaction owner with native haze. Real frozen map shadow inputs are required.
//! No substitute haze, SDR tone curve or production settings are introduced.
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
use super::{Atmosphere,Medium,cloud_runtime::CloudGpu,cloud_schedule::{MapUpdate,Settle,FrozenView},capture::{Capture,CaptureKey,Cube,FaceCamera},night_assets::NightAssets,sky_bake::{SkyBake,Products},sky_track::FrameState,dome_inputs::DomeInputs,haze_state::HazeState,haze_gpu::{HazeGpu,FaceRest,SunMaps,CloudShadowState}};
fn completion(queue:&wgpu::Queue)->Arc<AtomicBool>{let flag=Arc::new(AtomicBool::new(false));let copy=flag.clone();queue.on_submitted_work_done(move||copy.store(true,Ordering::Release));flag}
pub struct Prepared {pub(super) atmo:Atmosphere,pub(super) cloud:CloudGpu,pub(super) night:NightAssets,pub(super) bake:SkyBake,pub(super) capture:Capture,pub(super) haze:HazeGpu,pub(super) flight:Option<Arc<AtomicBool>>}
impl Prepared {
    /// Call on pipeline worker, on cache miss only. Reuse after finish/abandon.
    pub fn new(device:&wgpu::Device,queue:&wgpu::Queue)->Result<Self,String>{
        let atmo=Atmosphere::new(device)?;
        let cloud=CloudGpu::new(device,queue,8,8)?;
        let bake=SkyBake::new(device)?;let capture=Capture::new(device)?;let haze=HazeGpu::new(device)?;
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai static maps and moon")});
        cloud.maps.encode_maps(device,&mut encoder)?;let night=NightAssets::new(device,queue,&mut encoder)?;
        queue.submit([encoder.finish()]);Ok(Self{atmo,cloud,night,bake,capture,haze,flight:Some(completion(queue))})
    }
}
/// Use DinurdoJK's existing compiler queue and progress HUD. This request's
/// identity is a shader route, not time/weather/cube resolution, so slider
/// changes do not compile a second set of Ponlai PSOs.
pub fn request_prepared(manager:&mut crate::pipeline_jobs::PipelineJobManager,device:&wgpu::Device,queue:&wgpu::Queue)->crate::pipeline_jobs::PipelineJobKey{
    let key=crate::pipeline_jobs::PipelineJobKey::new("ponlai-native",0,1);
    let device=device.clone();let queue=queue.clone();
    manager.request(key,"Ponlai sky and clouds",move||Prepared::new(&device,&queue));key
}
/// The live sky's own set (live.rs), on its own job slot: a live frame and a frozen capture
/// generating at the same time each keep their textures.
pub fn request_live_prepared(manager:&mut crate::pipeline_jobs::PipelineJobManager,device:&wgpu::Device,queue:&wgpu::Queue)->crate::pipeline_jobs::PipelineJobKey{
    let key=crate::pipeline_jobs::PipelineJobKey::new("ponlai-live",0,1);
    let device=device.clone();let queue=queue.clone();
    manager.request(key,"Ponlai live sky",move||Prepared::new(&device,&queue));key
}
pub fn take_prepared(manager:&mut crate::pipeline_jobs::PipelineJobManager,key:crate::pipeline_jobs::PipelineJobKey)->Option<Result<Prepared,String>>{
    if manager.is_failed(key){return Some(Err("Ponlai pipeline worker failed".into()));}
    manager.take_ready::<Result<Prepared,String>>(key)
}
/// Caller supplies a canonical digest of all frozen inputs (including haze,
/// grading, asset and shader identities). Do not hash just the hour.
#[derive(Clone)]
pub struct Request {pub key:CaptureKey,pub state:FrameState,pub look:std::sync::Arc<super::display_state::FrozenLook>,pub medium:Medium,pub view:FrozenView,pub view_size:[u32;2],pub band_push:f64,pub haze:HazeState,pub cloud_shadow:CloudShadowState,pub haze_subsamples:u32,
    /// 16-slot settle cycles: SETTLE_CYCLES, or fewer for a motion capture (never cached).
    pub settle_cycles:u32,
    /// False for transient motion: no disk lookup or save; same visual quality.
    pub cached:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Advance{Waiting,Submitted,Complete}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Progress{Atmosphere,Maps(u32,u32),SkyBake,Settle(u32,u32,u32),HazeAndDome(u32,u32,u32,u32),GpuCompletion,Complete}
pub struct Generation {p:Prepared,request:Request,maps:MapUpdate,settle:Option<Settle>,haze_rest:Option<FaceRest>,atmo_ready:bool,bake_ready:bool,complete:bool,started:std::time::Instant,submissions:u32,
    /// Motion captures only; None = full speed.
    pace:Option<Pace>}
/// A motion capture's share of the GPU, in trace instances (cloud rays). It is spent by time, not
/// by frame: a fixed slice per frame took a larger share the faster the game ran.
struct Pace{
    /// Most of one submission.
    cap:u32,
    /// Trace instances per second that finish the capture in its time.
    rate:f64,credit:f64,last:std::time::Instant}
/// Smallest submission worth its fixed CPU cost, about 0.28 ms on an RTX-class GPU.
const MIN_SLICE:u32=super::cloud_schedule::SETTLE_REST_COST;
/// Ordered steps recorded into one submission. Queue order is unchanged; this only
/// removes a completion round trip (2-3 frames) between consecutive dispatches.
const STEPS_PER_SUBMIT:u32=16;
/// These are real per-face haze resources from the native upstream producer.
/// The spectral haze sigma differs from the scalar used by the cloud march.
pub struct FaceHaze<'a>{pub light:&'a wgpu::TextureView,pub sampler:&'a wgpu::Sampler,pub fields:&'a [(&'a str,&'a [f64])]}
impl Generation {
    pub fn new(device:&wgpu::Device,mut p:Prepared,request:Request)->Result<Self,String>{
        if request.settle_cycles==0||request.settle_cycles>super::cloud_schedule::SETTLE_CYCLES||(request.cached&&request.settle_cycles!=super::cloud_schedule::SETTLE_CYCLES){return Err("Ponlai refuses incomplete-quality panorama generation".into());}
        if f64::from(f32::from_bits(request.key.pre_exposure_bits))!=request.view.pre_exposure||!request.band_push.is_finite(){return Err("frozen exposure/key mismatch".into());}
        let h=request.haze.cloud_medium;let v=request.view.haze;if h.layer!=v.layer||h.ground!=v.ground||h.sigma!=v.sigma{return Err("cloud/haze medium mismatch".into());}
        let eye=glam::Vec3::from_array(request.key.eye_bits.map(f32::from_bits));
        p.cloud.resize(device,request.view_size[0],request.view_size[1])?;p.capture.request(device,request.key.clone(),eye)?;
        let maps=MapUpdate::new(&request.state)?;Ok(Self{p,request,maps,settle:None,haze_rest:None,atmo_ready:false,bake_ready:false,complete:false,started:std::time::Instant::now(),submissions:0,pace:None})
    }
    /// Pace a motion capture over `seconds`, with at most about `cap` cloud-view-trace instances
    /// (one view ray each) per submission, splitting a slot's trace into bands when needed. Other
    /// steps count as `SETTLE_REST_COST`. A low cap or frame rate takes longer, never less work.
    pub fn set_pace(&mut self,cap:u32,seconds:f64)->Result<(),String>{
        let rest=f64::from(super::cloud_schedule::SETTLE_REST_COST);
        let slot=f64::from(self.p.cloud.dispatch_count("cloud-view-trace")?)+rest;
        // Five faces of settle slots, 17 haze steps and a dome; the maps, the LUTs and the bake.
        let work=5.*(f64::from(16*self.request.settle_cycles)*slot+18.*rest)+f64::from(self.maps.total()+2)*rest;
        self.pace=Some(Pace{cap:cap.max(64),rate:work/seconds.max(1.),credit:0.,last:std::time::Instant::now()});Ok(())
    }
    pub fn key(&self)->&CaptureKey{&self.request.key}
    pub fn progress(&self)->Progress{
        if self.complete{return Progress::Complete;}
        if !self.atmo_ready{return Progress::Atmosphere;}
        if !self.maps.done(){let(n,total)=self.maps.progress();return Progress::Maps(n,total);}
        if !self.bake_ready{return Progress::SkyBake;}
        if let Some((face,_))=self.p.capture.next_camera(){let n=self.settle.as_ref().map(|s|s.progress().0).unwrap_or(0);if self.settle.as_ref().is_some_and(Settle::done){let (i,total)=self.haze_rest.as_ref().map(FaceRest::progress).unwrap_or((0,17));Progress::HazeAndDome(if face>3{face-1}else{face},i,total,16*self.request.settle_cycles)}else{Progress::Settle(if face>3{face-1}else{face},n,16*self.request.settle_cycles)}}else{Progress::GpuCompletion}
    }
    /// At most one outstanding submission; normal renderer polling drives
    /// completion. No CPU wait. A single dispatch or LUT batch still costs GPU time.
    pub fn advance(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,sun:&SunMaps<'_>)->Result<Advance,String>{
        if self.complete{return Ok(Advance::Complete);}
        if let Some(p)=self.pace.as_mut(){
            // A held or stalled capture does not catch up.
            let now=std::time::Instant::now();let dt=now.duration_since(p.last).as_secs_f64().min(0.1);p.last=now;
            p.credit=(p.credit+p.rate*dt).min(f64::from(p.cap));
        }
        if self.p.flight.as_ref().is_some_and(|f|!f.load(Ordering::Acquire)){return Ok(Advance::Waiting);}self.p.flight=None;
        if self.p.capture.publish_ready(){self.complete=true;if self.pace.is_some(){rverbose!(1,"[PONLAI] cloud motion capture generated in {:.2} s, {} submissions",self.started.elapsed().as_secs_f64(),self.submissions);}else{eprintln!("[PONLAI] {} capture generated in {:.2} s, {} submissions",if self.request.cached{"full"}else{"uncached full"},self.started.elapsed().as_secs_f64(),self.submissions);}return Ok(Advance::Complete);}
        let budget=match self.pace.as_ref(){
            Some(p) if p.credit<f64::from(MIN_SLICE.min(p.cap))=>return Ok(Advance::Waiting),
            Some(p)=>Some(p.credit as u32),None=>None};
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai generation step")});
        let mut steps=0u32;let mut spent=0u32;
        loop{
        if !self.atmo_ready{self.p.atmo.update(device,&mut encoder,self.request.medium,self.request.state.view);self.atmo_ready=true;spent=spent.saturating_add(super::cloud_schedule::SETTLE_REST_COST);}
        else if !self.maps.done(){self.maps.encode_next(device,&mut encoder,&self.p.atmo,&self.p.cloud,&self.request.state)?;spent=spent.saturating_add(super::cloud_schedule::SETTLE_REST_COST);}
        else if !self.bake_ready{self.p.bake.encode(device,&mut encoder,&self.request.state,&self.p.atmo,&self.p.cloud,self.maps.dome_read(),&self.request.haze,&self.request.cloud_shadow,self.request.band_push)?;self.p.capture.freeze_irradiance(&mut encoder,self.p.bake.irradiance_texture())?;let read=self.p.bake.products(&self.request.state)?.panorama_read;self.p.capture.freeze_environment(&mut encoder,self.p.bake.environment_texture(),self.p.bake.seen_texture(),read)?;self.p.capture.freeze_background(&mut encoder,&self.request.state)?;self.bake_ready=true;spent=spent.saturating_add(super::cloud_schedule::SETTLE_REST_COST);}
        else if let Some((face,camera))=self.p.capture.next_camera(){
            if self.settle.is_none(){self.settle=Some(Settle::new(camera,self.request.view_size,self.request.view,self.request.settle_cycles)?);}
            let s=self.settle.as_mut().ok_or("missing settle")?;
            if s.done(){
                if self.haze_rest.is_none(){self.haze_rest=Some(self.p.haze.begin_face(camera));}
                let rest=self.haze_rest.as_mut().ok_or("missing haze rest")?;
                if rest.done(){
                    let values=rest.dome_fields(&self.request.haze)?;let fields=values.fields();
                    self.p.capture.freeze_haze(&mut encoder,face,self.p.haze.light_texture())?;
                    let (light,sampler)=self.p.haze.output();let light:wgpu::TextureView=light.clone();let sampler:wgpu::Sampler=sampler.clone();
                    // The dome submits this encoder, including the steps recorded before it.
                    self.submit_haze_and_dome(device,queue,encoder,face,FaceHaze{light:&light,sampler:&sampler,fields:&fields})?;
                    self.haze_rest=None;self.submissions+=1;self.charge(spent.saturating_add(super::cloud_schedule::SETTLE_REST_COST));return Ok(Advance::Submitted);
                }
                let products=self.p.bake.products(&self.request.state)?;
                rest.encode_next(&self.p.haze,device,&mut encoder,&self.request.state,&self.request.haze,&self.p.atmo,&self.p.cloud,&products,sun,&self.request.cloud_shadow,self.request.view.pre_exposure,self.request.band_push,self.request.haze_subsamples)?;
                spent=spent.saturating_add(super::cloud_schedule::SETTLE_REST_COST);
            }else{let band=budget.map_or(u32::MAX,|b|b.saturating_sub(spent).max(1));spent=spent.saturating_add(s.encode_next(device,&mut encoder,&self.p.atmo,&self.p.cloud,&self.request.state,band)?);}
        }else if steps==0{return Ok(Advance::Waiting);}else{break;}
        steps+=1;if steps>=STEPS_PER_SUBMIT||budget.is_some_and(|b|spent>=b){break;}
        }
        queue.submit([encoder.finish()]);self.p.flight=Some(completion(queue));self.submissions+=1;self.charge(spent);Ok(Advance::Submitted)
    }
    fn charge(&mut self,spent:u32){if let Some(p)=self.pace.as_mut(){p.credit-=f64::from(spent);}}
    pub fn haze_context(&self)->Result<(u32,FaceCamera,&FrameState,&Atmosphere,&CloudGpu,Products<'_>),String>{
        if self.p.flight.is_some()||!self.bake_ready||!self.settle.as_ref().is_some_and(Settle::done){return Err("face not ready for haze".into());}
        let(face,camera)=self.p.capture.next_camera().ok_or("missing capture face")?;
        Ok((face,camera,&self.request.state,&self.p.atmo,&self.p.cloud,self.p.bake.products(&self.request.state)?))
    }
    /// Draw dome after the matching native haze light pass has completed.
    fn submit_haze_and_dome(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:wgpu::CommandEncoder,face:u32,haze:FaceHaze<'_>)->Result<(),String>{
        if self.p.flight.is_some()||!self.bake_ready||self.p.capture.next_camera().map(|x|x.0)!=Some(face){return Err("stale Ponlai haze face".into());}
        let s=self.settle.as_ref().ok_or("missing settled view")?;let(view,depth,flash)=s.output(&self.p.cloud)?;
        let inputs=DomeInputs{bake:self.p.bake.products(&self.request.state)?,atmo:&self.p.atmo,cloud:&self.p.cloud,night:&self.p.night,view,depth,flash,haze:haze.light,haze_sampler:haze.sampler};
        let mut snapshot=inputs.snapshot(&self.request.state)?;s.apply_dome(&mut snapshot,self.maps.dome_read())?;
        const HAZE:[&str;10]=["haze.cameraInverse","haze.gridProjection","haze.origin","haze.far","haze.slices","haze.gridSize","haze.switches","haze.sigma","haze.layer","haze.ground"];
        let mut seen=[false;10];for &(name,values) in haze.fields{let i=HAZE.iter().position(|n|*n==name).ok_or_else(||format!("unexpected haze uniform {name}"))?;if seen[i]{return Err(format!("duplicate haze uniform {name}"));}snapshot.set(1,0,name,values)?;seen[i]=true;}
        if !seen.iter().all(|v|*v){return Err("missing native haze uniforms".into());}snapshot.set(1,0,"band.bandPush",&[self.request.band_push])?;
        let bindings=inputs.bindings()?;self.p.capture.submit_face(device,queue,encoder,&self.request.key,face,snapshot,&bindings)?;
        self.settle=None;self.p.flight=Some(completion(queue));Ok(())
    }
    pub fn finish(mut self)->Result<(Prepared,Cube),String>{if !self.complete{return Err("capture incomplete".into());}let cube=self.p.capture.take_active().ok_or("missing cube")?;Ok((self.p,cube))}
    /// Preserve the outstanding GPU ticket, discard only the incomplete cube.
    pub fn abandon(mut self)->Prepared{self.p.capture.cancel_pending();self.p}
}
