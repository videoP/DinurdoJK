//! Render-loop ownership of the cached Ponlai transaction. Only a host with
//! real frozen map shadow inputs may submit work. SDR uses the original cached global grade.
use std::{path::PathBuf,sync::Arc};
use super::motion::{MotionClock,Refresh,CAPTURE_SECONDS};
use super::display_state::FrozenLook;
use crate::pipeline_jobs::{hash_config,PipelineJobKey,PipelineJobManager};
use super::{bsp_display::{Display,Target},cache_owner::{Action,Owner},capture::{CaptureKey,Cube},generation::{self,Advance,Generation,Prepared,Progress,Request},haze_gpu::SunMaps};

/// The texture must be an immutable depth-array snapshot, not a view into a
/// mutable live CSM atlas. The digest identifies its actual content and map.
#[derive(Clone)]
pub struct FrozenSun {
    pub depth:wgpu::TextureView,pub coordinate:glam::Mat4,pub to_previous:glam::Mat4,
    pub weight:f64,pub size:[u32;2],pub ready:bool,pub content_digest:[u8;32],
}
impl FrozenSun {
    fn borrow(&self)->SunMaps<'_>{SunMaps{depth:&self.depth,coordinate:self.coordinate,to_previous:self.to_previous,weight:self.weight,size:self.size,ready:self.ready}}
}

/// Seconds a motion capture is spread over at this wind (m/s); its fade takes as long, and the next
/// one starts after that. A captured sky ages by how far the clouds drift from it, so stronger wind
/// refreshes sooner, but only by the square root: the GPU cost per second grows with it.
fn motion_seconds(velocity:[f64;2])->f64{(8.*(3.5/velocity[0].hypot(velocity[1]).max(0.01)).sqrt()).clamp(4.,24.)}
/// The motion cadence for a sky installed at `now`: its first refresh is due one interval later.
fn refresh_from(now:f64)->Refresh{let mut r=Refresh::default();r.start(now);r.publish(now);r}

#[derive(Clone)]
struct Wanted {request:Request,sun:FrozenSun,animated:bool}
struct Build {generation:Generation,sun:FrozenSun}

/// Drift aloft (m) up to which a settled capture, whose disk cache entry holds the clouds' starting
/// place, is slid to where the clouds are now. Farther, they start over from that place.
const CACHED_DRIFT:f64=500.;
/// Degrees the sun turns before a live sky's clouds are captured again, and before that is hurried.
const LIVE_TURN:f64=0.25;
const LIVE_FAST:f64=1.;
/// The display shell's height in the cloud layer, as a share of its thickness.
const CLOUD_SHELL:f64=0.06;

/// One controller per device. Cache/display ownership deliberately differs:
/// a new request may invalidate work but never discards the last good sky.
pub struct Host {
    owner:Owner,wanted:Option<Wanted>,pending:Option<CaptureKey>,
    prepared:Option<Prepared>,build:Option<Build>,
    native_job:Option<PipelineJobKey>,
    display_job:Option<(Target,PipelineJobKey)>,
    display_failure:Option<Target>,
    cube:Option<(Cube,Arc<FrozenLook>)>,displayed:Option<(CaptureKey,Target)>,displayed_look:Option<(CaptureKey,Arc<FrozenLook>)>,
    motion:MotionClock,refresh:Refresh,motion_budget:u32,motion_seconds:f64,
    /// The drift and seconds of `motion` at which the clouds stood at their starting place.
    start:([f64;2],f64),
    /// The captures' and fades' own clock: it runs on under a live sky while the clouds stand still.
    cadence:MotionClock,
    /// The clock moves (live.rs draws the sky), and the seconds the wind alone spreads a capture over.
    live:bool,wind_seconds:f64,
    /// No sky pixel is on screen: the clouds stand still and a motion capture waits, so they go on
    /// from where they were. Captures for changed settings light the map too and never wait.
    unseen:bool,
    /// The wanted capture could not be generated.
    failed:bool,
}
impl Host {
    pub fn new(root:PathBuf)->Self{Self{owner:Owner::new(root),wanted:None,pending:None,prepared:None,build:None,native_job:None,display_job:None,display_failure:None,cube:None,displayed:None,displayed_look:None,motion:MotionClock::default(),start:([0.;2],0.),refresh:Refresh::default(),motion_budget:32768,motion_seconds:8.,cadence:MotionClock::default(),live:false,wind_seconds:8.,unseen:false,failed:false}}
    /// No sky was ever shown, and none will be for these settings.
    pub fn failed(&self)->bool{self.displayed.is_none()&&(self.failed||self.display_failure.is_some())}
    pub fn set_unseen(&mut self,unseen:bool){
        if self.unseen!=unseen{rverbose!(2,"[PONLAI] cloud motion {}",if unseen{"held: no sky on screen"}else{"resumed"});}
        self.unseen=unseen;
    }
    pub fn desire(&mut self,mut request:Request,sun:FrozenSun)->Result<(),String>{
        if !sun.ready || sun.size.contains(&0) || !sun.coordinate.is_finite() || !sun.to_previous.is_finite() || !(0. ..=1.).contains(&sun.weight){return Err("Ponlai requires valid frozen map shadow inputs".into());}
        let [x,z]=super::sky_track::FrameState::cloud_wind_offset(self.drift().0);
        let far=request.look.has_clouds&&x.hypot(z)>CACHED_DRIFT;
        // After a live sky the clouds go on from where it drew them.
        if far&&self.live{self.place_clouds(&mut request)?;}
        request.settle_cycles=super::cloud_schedule::SETTLE_CYCLES;
        super::request_identity::seal(&mut request,&sun)?;
        // The display-only look can change without changing the raw capture key.
        // This also covers returning to a resident sky while another bake is pending.
        if let Some((cube,look))=self.cube.as_mut(){if cube.key==request.key{*look=request.look.clone();}}
        if self.owner.desired()==Some(&request.key){
            if let Some(w)=self.wanted.as_mut(){w.request.look=request.look;}
            return Ok(());
        }
        // Placed by the drift, a capture could never be found on disk again: going back to an earlier
        // weather would generate it anew each time. A cube still resident keeps its own start.
        if request.cached{
            if let Some((cube,_))=self.cube.as_ref().filter(|(cube,_)|cube.key==request.key){self.start.0=cube.wind_origin;}
            else if far{self.start=(self.motion.displacement,self.motion.seconds);}
        }
        if request.cached{self.owner.desire(Some(request.key.clone()));}else{self.owner.desire_uncached(request.key.clone());}
        self.failed=false;
        self.wanted=Some(Wanted{request,sun,animated:false});Ok(())
    }
    /// How far, and for how long, the wind has carried the clouds from their starting place.
    fn drift(&self)->([f64;2],f64){let (now,from)=(self.motion.displacement,self.start.0);([now[0]-from[0],now[1]-from[1]],self.motion.seconds-self.start.1)}
    /// Put a request's clouds where the wind has carried them by now. Such a capture is not saved:
    /// its place in the drift does not come back.
    pub fn place_clouds(&self,request:&mut Request)->Result<(),String>{
        let axis:[f64;2]=request.state.get("clouds.windAxis").ok_or("missing cached cloud wind axis")?.try_into().map_err(|_|"invalid cached cloud wind axis")?;
        let (displacement,seconds)=self.drift();
        request.state.follow_cached_clouds(seconds,axis,displacement,request.cloud_shadow.origin,6)?;
        request.cloud_shadow.wind_displacement=displacement;
        request.cloud_shadow.gust_time=seconds.rem_euclid(100.);
        request.cached=false;Ok(())
    }
    /// Every frame a sky is shown: the wind carries its clouds on, also while a changed setting's
    /// capture is pending. `refresh` admits motion captures; the selection owner sets it only for
    /// settled settings. They reuse the existing immutable map-shadow snapshot and native atmosphere
    /// LUTs. The previous display survives any failed/cancelled generation. `cycles`: settle cycles
    /// of a motion capture, which is only shown while it fades into the next one. `live`: the clock moves
    /// and `refresh_live` admits the captures instead.
    pub fn animate(&mut self,device:&wgpu::Device,display:&mut Option<Display>,source_time:f64,frozen:bool,velocity:[f64;2],rays:u32,cycles:u32,refresh:bool,live:bool)->Result<(),String>{
        self.live=live;
        let Some(d)=display.as_mut()else{return Ok(());};
        let paused=frozen||self.unseen||rays==0||!d.has_clouds();
        self.motion.tick(source_time,paused,velocity);
        self.cadence.tick(source_time,if live{self.unseen||rays==0}else{paused},[0.;2]);
        // One Ponlai trace ray costs about a quarter of a Blue Water panorama ray budget slot:
        // the 8192 default allows 32768 trace rays per submission (~0.55 ms on an RTX-class GPU).
        self.motion_budget=rays.saturating_mul(4);
        self.wind_seconds=motion_seconds(velocity);
        d.set_wind(self.motion.displacement);
        d.set_blend(device,self.refresh.blend(self.cadence.seconds));
        let Some(w)=self.wanted.as_ref()else{return Ok(());};
        if paused||!refresh||!w.request.look.has_clouds||!d.can_animate()||self.busy()||d.key()!=Some(&w.request.key)||!self.refresh.due(self.cadence.seconds){return Ok(());}
        let mut request=w.request.clone();
        self.place_clouds(&mut request)?;
        request.settle_cycles=cycles.clamp(1,super::cloud_schedule::SETTLE_CYCLES);
        super::request_identity::seal(&mut request,&w.sun)?;
        if request.key==w.request.key{return Ok(());}
        self.motion_seconds=self.wind_seconds;
        self.refresh.start(self.cadence.seconds);
        self.owner.desire_uncached(request.key.clone());
        self.wanted=Some(Wanted{request,sun:w.sun.clone(),animated:true});
        Ok(())
    }
    /// Under a live sky: the seconds to spread the next capture over, once the shown one is behind the
    /// clock's sun (`sun_dir`) or the wind. One at a time; it takes the light it starts with.
    pub fn live_due(&self,display:&Display,sun_dir:[f64;3])->Option<f64>{
        let w=self.wanted.as_ref()?;
        if self.unseen||self.motion_budget==0||self.busy()||display.key()!=Some(&w.request.key){return None;}
        let cos:f64=w.request.look.sun_dir.iter().zip(sun_dir).map(|(a,b)|a*b).sum();
        let turned=cos.clamp(-1.,1.).acos().to_degrees();
        let drifted=self.drift().0!=w.request.cloud_shadow.wind_displacement&&self.refresh.due(self.cadence.seconds);
        if turned>LIVE_FAST{Some(CAPTURE_SECONDS)}else if turned>LIVE_TURN||drifted{Some(self.wind_seconds.min(8.))}else{None}
    }
    /// Capture `request` (the clock's present light) in the background, to fade in over the shown clouds.
    pub fn refresh_live(&mut self,mut request:Request,cycles:u32,seconds:f64)->Result<(),String>{
        let sun=self.sun().ok_or("missing Ponlai map shadow")?.clone();
        self.place_clouds(&mut request)?;
        request.settle_cycles=cycles.clamp(1,super::cloud_schedule::SETTLE_CYCLES);
        super::request_identity::seal(&mut request,&sun)?;
        self.motion_seconds=seconds;
        self.refresh.start(self.cadence.seconds);
        self.owner.desire_uncached(request.key.clone());
        self.wanted=Some(Wanted{request,sun,animated:true});Ok(())
    }
    /// A newer shadow cut is pending; keep the displayed cube but reject obsolete work.
    pub fn suspend(&mut self){self.owner.desire(None);self.wanted=None;}
    pub fn clear(&mut self){self.owner.desire(None);self.wanted=None;self.displayed=None;self.displayed_look=None;}
    pub fn retry(&mut self,jobs:&mut PipelineJobManager){if self.build.is_none()&&self.pending.is_none(){self.owner.retry();}self.display_failure=None;if let Some(key)=self.native_job.take(){jobs.cancel_slot(key.family,key.slot);} }
    /// The sky and its grade are admitted together. During regeneration the old
    /// state remains valid; the new slider value must not recolour the old cube.
    pub fn displayed_look<'a>(&'a self,display:&Display)->Option<&'a FrozenLook>{
        let (key,look)=self.displayed_look.as_ref()?;(display.key()==Some(key)).then_some(look.as_ref())
    }
    fn receive_cube(&mut self,mut cube:Cube){
        if let Some(w)=self.wanted.as_ref(){if w.request.key==cube.key{
            // These are frozen request fields, also available on disk-cache hits.
            // The display slides the whole layer on one shell, as Blue Water's does, so the shell must
            // stand where the seen clouds do or each crossfade pulls them back into place. From below that
            // is the layer's underside: in Fair captures (4000..9200 m) 80% of the opacity stood within
            // 50..860 m of the base, half of it under 290 m.
            let scalar=|name:&str|w.request.state.get(name).and_then(|v|v.first()).copied().unwrap_or(0.);
            let placed=w.request.cloud_shadow.wind_displacement;cube.wind_origin=[self.start.0[0]+placed[0],self.start.0[1]+placed[1]];
            cube.cloud_height=(scalar("clouds.shellBottom")+CLOUD_SHELL*scalar("clouds.shellThickness")-scalar("clouds.camY")).max(1.) as f32;
            self.cube=Some((cube,w.request.look.clone()));
        }}
    }
    /// The immutable map-shadow snapshot of the wanted capture (the live sky's haze reads it).
    pub fn sun(&self)->Option<&FrozenSun>{self.wanted.as_ref().map(|w|&w.sun)}
    pub fn sun_maps(sun:&FrozenSun)->SunMaps<'_>{sun.borrow()}
    /// The wanted capture is generated and shown: nothing pending, the display's cube is its.
    pub fn settled(&self,display:&Display)->bool{!self.busy()&&self.wanted.as_ref().is_some_and(|w|display.key()==Some(&w.request.key))}
    /// A capture is being prepared or generated (disk lookup included).
    pub fn busy(&self)->bool{self.build.is_some()||self.pending.is_some()||self.owner.lookup_pending()}
    pub fn progress(&self)->Option<Progress>{self.build.as_ref().map(|b|b.generation.progress())}
    /// Stage-local submitted work, not an invented percentage of elapsed time.
    pub fn hud_progress(&self)->Option<(&'static str,u32,u32)>{
        if self.wanted.as_ref().is_none_or(|w|w.animated){return None;}
        if let Some(p)=self.progress(){return match p{
            Progress::Atmosphere=>Some(("Atmosphere LUTs",0,0)),
            Progress::Maps(n,t)=>Some(("Cloud maps / submitted",n,t)),
            Progress::SkyBake=>Some(("Sky irradiance",0,0)),
            Progress::Settle(face,n,t)=>Some(("Cloud faces / submitted",face*(t+18)+n,5*(t+18))),
            Progress::HazeAndDome(face,n,t,cloud)=>{let slots=cloud+t+1;Some(("Haze + dome / submitted",face*slots+cloud+n,5*slots))},
            Progress::GpuCompletion=>Some(("Waiting for GPU completion",0,0)),
            Progress::Complete=>None,
        };}
        if self.owner.lookup_pending(){return Some(("Checking disk cache",0,0));}
        if self.pending.is_some(){return Some(("Preparing native pipelines",0,0));}
        if self.display_job.is_some(){return Some(("Preparing display pipeline",0,0));}
        None
    }
    fn fail(&mut self,key:&CaptureKey,e:String){if self.owner.desired()==Some(key){self.failed=true;}self.owner.generation_failed(key,e);}
    fn reconcile(&mut self,jobs:&mut PipelineJobManager){
        let desired=self.owner.desired();
        if self.build.as_ref().is_some_and(|b|Some(b.generation.key())!=desired){let b=self.build.take().unwrap();self.prepared=Some(b.generation.abandon());}
        // A Generate action is consumed only once. pending holds its marker
        // while the worker prepares native pipelines. It is not a second job.
        if self.pending.as_ref().is_some_and(|key|Some(key)!=desired){self.pending=None;}
        if let Some(key)=self.native_job {if self.wanted.is_none(){jobs.cancel_slot(key.family,key.slot);self.native_job=None;}}
    }
    /// Called from the render loop before the sky draw. No waits. The engine's
    /// normal device polling drives completion callbacks. Existing targets are
    /// untouched: SDR grade is prepared into a separate display cube.
    pub fn tick(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,jobs:&mut PipelineJobManager,target:Target,display:&mut Option<Display>,night_tint:[f32;4]){
        if let Some(d)=display.as_mut(){
            if let Some(look)=self.displayed_look(d){
                if let Err(e)=d.regrade(device,queue,look,night_tint){eprintln!("[PONLAI] night grade: {e}");}
            }
        }
        self.reconcile(jobs);
        // Drive completion even when the engine has no diagnostic poll enabled.
        // No poll is added to steady-state cached sky rendering.
        if self.build.is_some()||self.pending.is_some()||self.owner.io_pending(){let _=device.poll(wgpu::PollType::Poll);}
        match self.owner.poll(device,queue){
            Ok(Action::Install(cube))=>{eprintln!("[PONLAI] disk cache hit");self.receive_cube(cube);self.pending=None;if let Some(key)=self.native_job.take(){jobs.cancel_slot(key.family,key.slot);}},
            Ok(Action::Generate(key))=>{if !self.wanted.as_ref().is_some_and(|w|w.animated){eprintln!("[PONLAI] preparing native capture");}if self.wanted.as_ref().is_some_and(|w|w.request.key==key){self.pending=Some(key);}},
            Ok(Action::Idle)=>{},Err(e)=>eprintln!("[PONLAI] cache poll: {e}"),
        }
        if self.pending.is_some() && self.build.is_none(){
            if let Some(w)=self.wanted.as_ref(){
                let wanted_key=w.request.key.clone();
                if self.prepared.is_none(){
                    let key=match self.native_job{Some(k)=>k,None=>{let k=generation::request_prepared(jobs,device,queue);self.native_job=Some(k);k}};
                    if let Some(result)=generation::take_prepared(jobs,key){self.native_job=None;match result{Ok(p)=>self.prepared=Some(p),Err(e)=>{jobs.cancel_slot(key.family,key.slot);self.pending=None;self.fail(&wanted_key,e);}}}
                }
                if let Some(p)=self.prepared.take(){
                    self.pending=None;let w=self.wanted.as_ref().expect("pending request").clone();let key=w.request.key.clone();match Generation::new(device,p,w.request){Ok(mut generation)=>match if w.animated{generation.set_pace(self.motion_budget,self.motion_seconds)}else{Ok(())}{Ok(())=>self.build=Some(Build{generation,sun:w.sun}),Err(e)=>{self.prepared=Some(generation.abandon());self.fail(&key,e);}},Err(e)=>self.fail(&key,e)}
                }
            }
        }
        let held=self.unseen&&self.wanted.as_ref().is_some_and(|w|w.animated);
        if let Some(b)=self.build.as_mut().filter(|_|!held){
            let result=b.generation.advance(device,queue,&b.sun.borrow());
            match result{
                Ok(Advance::Complete)=>{let b=self.build.take().unwrap();let key=b.generation.key().clone();match b.generation.finish(){Ok((p,cube))=>{self.prepared=Some(p);if let Some(cube)=self.owner.generated(device,queue,cube){self.receive_cube(cube);}},Err(e)=>self.fail(&key,e)}},
                Ok(_)=>{},Err(e)=>{let b=self.build.take().unwrap();let key=b.generation.key().clone();self.prepared=Some(b.generation.abandon());self.fail(&key,e);}
            }
        }
        if let Some(e)=self.owner.diagnostic(){eprintln!("[PONLAI] {e}");}
        self.present(device,queue,jobs,target,display,night_tint);
    }
    fn present(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,jobs:&mut PipelineJobManager,target:Target,display:&mut Option<Display>,night_tint:[f32;4]){
        let Some(w)=self.wanted.as_ref() else{if let Some((_,key))=self.display_job.take(){jobs.cancel_slot(key.family,key.slot);}return;};
        if !target.supported(){self.display_failure=Some(target);if let Some((_,key))=self.display_job.take(){jobs.cancel_slot(key.family,key.slot);}return;}
        let Some((cube,look))=self.cube.as_ref() else{return;};
        if self.display_failure==Some(target){return;}
        if self.displayed.as_ref().is_some_and(|(key,t)|key==&cube.key&&*t==target) && display.is_some() && self.displayed_look.as_ref().is_some_and(|(_,old)|Arc::ptr_eq(old,look)){
            if let Some((_,key))=self.display_job.take(){jobs.cancel_slot(key.family,key.slot);}return;
        }
        if self.displayed.as_ref().is_some_and(|(_,t)|*t==target){if let Some(d)=display.as_mut(){
            // A live sky's captures wait for the last fade, and one the clock has since replaced is not shown.
            if self.live&&(w.request.key!=cube.key||(w.animated&&d.fading())){return;}
            let animated=w.animated&&w.request.key==cube.key&&(d.live()||d.can_animate());d.set_wind(self.motion.displacement);match d.install(device,queue,cube.clone(),look,night_tint,animated){Ok(())=>{if animated{self.refresh.publish(self.cadence.seconds);}else{self.refresh=refresh_from(self.cadence.seconds);eprintln!("[PONLAI] cached sky installed");}self.displayed=Some((cube.key.clone(),target));self.displayed_look=Some((cube.key.clone(),look.clone()));},Err(e)=>{self.display_failure=Some(target);eprintln!("[PONLAI] SDR grade: {e}");}}return;}}
        let key=PipelineJobKey::new("ponlai-bsp-display",0,hash_config(&(target.format,target.samples,target.sdr,target.clouds_only)));
        if self.display_job!=Some((target,key)){
            let device=device.clone();let queue=queue.clone();jobs.request(key,"Ponlai cached sky display",move||Display::new(&device,&queue,target));self.display_job=Some((target,key));
        }
        let result=if jobs.is_failed(key){Some(Err("Ponlai BSP display worker failed".to_owned()))}else{jobs.take_ready::<Result<Display,String>>(key)};
        if let Some(result)=result{self.display_job=None;match result{Ok(mut d)=>{d.set_wind(self.motion.displacement);match d.install(device,queue,cube.clone(),look,night_tint,false){Ok(())=>{self.refresh=refresh_from(self.cadence.seconds);eprintln!("[PONLAI] cached sky installed");*display=Some(d);self.displayed=Some((cube.key.clone(),target));self.displayed_look=Some((cube.key.clone(),look.clone()));self.display_failure=None;},Err(e)=>{self.display_failure=Some(target);eprintln!("[PONLAI] SDR grade: {e}");}}},Err(e)=>{jobs.cancel_slot(key.family,key.slot);self.display_failure=Some(target);eprintln!("[PONLAI] {e}");}}}
    }
}
