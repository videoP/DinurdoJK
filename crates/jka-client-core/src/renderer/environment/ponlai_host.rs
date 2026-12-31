//! Native cached sky host and explicit experimental HDR settings activation.
//! SDR and independent sky/cloud selection remain separate work.
use super::ponlai::{generation::Request,host::{FrozenSun,Host}};
use super::ponlai::{bsp_shadow::{Caster,Pipelines},frozen_shadow::{Fit,Ticket}};
use crate::pipeline_jobs::PipelineJobKey;

pub(in crate::renderer) struct ShadowPending {
    pub ticket:Ticket, pub request:Request, pub cache_root:std::path::PathBuf,
}
impl crate::renderer::Renderer {
    /// Ask the existing pipeline worker for the BSP shadow PSOs. No new PSOs
    /// are compiled on an ordinary frame or on a time-of-day change.
    pub(in crate::renderer) fn prepare_ponlai_bsp_shadow(&mut self)->Result<bool,String>{
        if self.ponlai_shadow_pipelines.is_some(){return Ok(true);}
        let key=PipelineJobKey::new("ponlai-bsp-shadow",0,1);
        if self.pipeline_jobs.is_failed(key){return Err("Ponlai BSP shadow pipeline worker failed".into());}
        if let Some(result)=self.pipeline_jobs.take_ready::<Result<Pipelines,String>>(key){
            self.ponlai_shadow_pipelines=Some(result?);return Ok(true);
        }
        let device=self.device.clone();let layout=self.shadow_caster_layout.clone();let surface=self.surface_layout.clone();
        self.pipeline_jobs.request(key,"Ponlai BSP shadow casters",move||Pipelines::new(&device,layout,&surface));Ok(false)
    }
    /// Call only once pipelines are ready, using the actual classified static
    /// caster set, frozen material clock and map coordinate transform. No
    /// guessed closed-solid classification or fabricated shadow texture.
    pub(in crate::renderer) fn begin_ponlai_bsp_capture(&mut self,cache_root:std::path::PathBuf,request:Request,fit:Fit,size:u32,engine_to_metres:glam::Mat4,eye:glam::Vec3,shader_time:f32,casters:&[Caster])->Result<(),String>{
        let pipelines=self.ponlai_shadow_pipelines.as_ref().ok_or("Ponlai BSP shadow pipelines not prepared")?;
        let world=self.world.as_ref().ok_or("Ponlai BSP shadow requires a loaded world")?;
        let ticket=pipelines.start(&self.device,&self.queue,world,fit,size,engine_to_metres,eye,shader_time,casters)?;
        // Supersede any older generation without removing its displayed cube.
        if let Some(host)=self.ponlai_host.as_mut(){host.suspend();}
        self.ponlai_shadow_pending=Some(ShadowPending{ticket,request,cache_root});Ok(())
    }
    /// Single frozen capture entry for the future settings owner. Call on a
    /// settled settings change, not per frame; false means only PSO preparation
    /// was queued. The caller must supply a classified, current static caster
    /// set, a frozen material clock and explicit scene light placement.
    pub(in crate::renderer) fn begin_ponlai_environment_capture(
        &mut self,cache_root:std::path::PathBuf,
        mut input:super::ponlai::frozen_request::Inputs,weather:&super::ponlai::weather::Weather,
        engine_eye:glam::Vec3,ground_reference:f32,target_metres:glam::Vec3,
        light_distance_metres:f32,receiver_floor_metres:f32,key_lift:bool,
        shadow_size:u32,shader_time:f32,casters:&[Caster],
    )->Result<bool,String>{
        if !engine_eye.is_finite()||!light_distance_metres.is_finite()||light_distance_metres<=0.
            ||!shader_time.is_finite(){return Err("invalid Ponlai environment shadow placement".into());}
        // Don't repeatedly assemble large state or render depth while a PSO is pending.
        if !self.prepare_ponlai_bsp_shadow()?{return Ok(false);}
        let transform=super::ponlai::bsp_shadow::engine_metres(ground_reference)?;
        input.eye=transform.transform_point3(engine_eye);
        let request=input.assemble(weather)?;
        let (direction,_meter_height)=request.state.lifted_key(key_lift)?;
        let key=glam::Vec3::from_array(direction.map(|v|v as f32)).normalize();
        let light=target_metres+key*light_distance_metres;
        let world=self.world.as_ref().ok_or("Ponlai capture requires a loaded world")?;
        let fit=super::ponlai::bsp_shadow::fit_casters(world,casters,transform,light,target_metres,key,receiver_floor_metres)?;
        self.begin_ponlai_bsp_capture(cache_root,request,fit,shadow_size,transform,engine_eye,shader_time,casters)?;
        Ok(true)
    }
    pub(in crate::renderer) fn poll_ponlai_bsp_capture(&mut self){
        let Some(pending)=self.ponlai_shadow_pending.as_mut() else{return;};
        let _=self.device.poll(wgpu::PollType::Poll);
        match pending.ticket.try_take(){
            Ok(None)=>{},
            Ok(Some(sun))=>{let p=self.ponlai_shadow_pending.take().unwrap();if let Err(e)=self.request_ponlai_cached_sky(p.cache_root,p.request,sun){self.ponlai_selection.failed=true;eprintln!("[PONLAI] shadow request: {e}");}},
            Err(e)=>{self.ponlai_shadow_pending=None;self.ponlai_selection.failed=true;eprintln!("[PONLAI] shadow snapshot: {e}");}
        }
    }
    /// Called by a future environment producer with a complete immutable scene
    /// snapshot. All normal sky settings still follow the existing renderer.
    pub(in crate::renderer) fn request_ponlai_cached_sky(&mut self,cache_root:std::path::PathBuf,request:Request,sun:FrozenSun)->Result<(),String>{
        if self.ponlai_host.is_none(){self.ponlai_host=Some(Host::new(cache_root));}
        self.ponlai_host.as_mut().unwrap().desire(request,sun)
    }
    pub(in crate::renderer) fn clear_ponlai_cached_request(&mut self){self.ponlai_shadow_pending=None;if let Some(host)=self.ponlai_host.as_mut(){host.clear();}self.ponlai_cached_sky=None;self.ponlai_relight.clear_installed();}
    /// Do not carry a prior map's frozen depth texture or old panorama into a new map.
    pub(in crate::renderer) fn reset_ponlai_cached_world(&mut self){
        self.ponlai_selection=Selection::default();
        self.ponlai_shadow_pending=None;
        self.pipeline_jobs.cancel_slot("ponlai-bsp-shadow",0);
        self.pipeline_jobs.cancel_slot("ponlai-live",0);
        if self.ponlai_host.take().is_some(){
            self.pipeline_jobs.cancel_slot("ponlai-native",0);
            self.pipeline_jobs.cancel_slot("ponlai-bsp-display",0);
        }
        self.ponlai_cached_sky=None;self.ponlai_relight.clear_installed();
    }
}

/// Settings-owned full cached sky. A settled settings change requests one final
/// capture; walking never requests new captures. Keep the last complete cube
/// while the native frozen renderer generates the replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SelectionKey { hour: u32, moon: u32, clouds: bool,
    /// Weather preset, engine wind (speed, direction bits), cover override, fog switches,
    /// MOON elevation/turn (centidegrees), full face size.
    weather: u8, wind: [u32;2], cover: u32, density: u32, cirrus: u32, fog: u8, moon_at: [i32;2], size: u32,
    /// Upstream debug tunables (clouds, decked-sky haze).
    tune: u64,
    sun: [u32;3], sun_color: [u32;3], sun_intensity: u32, moon_intensity: u32, night_sky: u32, sun_size: u32, moon_size: u32,
    /// r_ponlaiExposure (stops).
    exposure: u32 }
#[derive(Default)]
pub(in crate::renderer) struct Selection {
    observed: Option<(SelectionKey, std::time::Instant)>,
    submitted: Option<SelectionKey>,
    anchor: Option<glam::Vec3>,
    /// This frame's key (the live sky's state) and the frozen capture's ground reference.
    last_key: Option<SelectionKey>,
    ground: Option<f32>,
    /// The live sky (live.rs) while the clock moves: its resources, their job, whether it is
    /// shown and a failed preparation (not retried on this map).
    live: Option<super::ponlai::live::Live>,
    live_job: Option<PipelineJobKey>,
    live_active: bool,
    live_failed: bool,
    /// No capture was started: a map without sky, no shadow pipelines, no casters...
    failed: bool,
}
impl Selection {
    pub(in crate::renderer) fn active(&self)->bool { self.observed.is_some() }
    pub(in crate::renderer) fn live_active(&self)->bool { self.live_active }
}
/// Face size of a capture that only lights the map: its light comes from the bake's own panoramas,
/// so faces nobody sees stay small.
const LIGHT_FACE_SIZE:u32=256;
/// The live sky's screen while it only lights the map.
const LIGHT_VIEW:[u32;2]=[64,64];
const QUIET: std::time::Duration = std::time::Duration::from_millis(350);
impl crate::renderer::Renderer {
    /// The skybox shown is Ponlai's.
    pub(in crate::renderer) fn ponlai_sky_selected(&self) -> bool {
        self.sky_backend == 2 && !self.sky_fractal_override && self.fast_sky == 0
    }
    /// Ponlai's sky, or its clouds over another one, are on screen.
    pub(in crate::renderer) fn ponlai_display_requested(&self) -> bool {
        (self.ponlai_clouds_enabled || (self.sky_backend == 2 && !self.sky_fractal_override))
            && self.fast_sky == 0 && !crate::renderer::collision_world_only()
    }
    /// The map is relit: Ponlai's atmosphere lights it, whichever skybox is drawn.
    fn atmosphere_wanted(&self) -> bool {
        self.sun_override && matches!(self.relighting_mode, 1 | 2) && !crate::renderer::collision_world_only()
    }
    /// The one test for where the relit sun, moon and sky light come from: Ponlai's atmosphere, whichever
    /// skybox is drawn. False without relighting (the map keeps its own light), on a map without sky, and
    /// where the atmosphere cannot be captured: then the map's own sky colour lights it. Settings and capture
    /// state only: the lightmap composer asks while it holds `world`.
    pub(in crate::renderer) fn atmosphere_lights_world(&self) -> bool {
        self.atmosphere_wanted() && !(self.ponlai_relight.environment().is_none()
            && (self.ponlai_relight.failed() || self.ponlai_selection.failed
                || self.ponlai_host.as_ref().is_some_and(Host::failed)))
    }
    pub(in crate::renderer) fn ponlai_capture_requested(&self) -> bool {
        self.ponlai_display_requested() || self.atmosphere_wanted()
    }
    /// The captured cube was made to be seen, not only for its light.
    pub(in crate::renderer) fn ponlai_cube_shows_sky(&self) -> bool {
        self.ponlai_cached_sky.as_ref().is_some_and(|sky| sky.live() || sky.cube()
            .is_some_and(|cube| cube.key.size > LIGHT_FACE_SIZE || cube.key.size >= sky_face_size(self.picmip)))
    }

    pub(in crate::renderer) fn tick_ponlai_selection(&mut self, eye:glam::Vec3, shader_time:f32) {
        if !self.ponlai_capture_requested() {
            if self.ponlai_selection.active() { self.reset_ponlai_cached_world(); }
            return;
        }
        // A live dome belongs only to the full Ponlai sky. Release it when
        // switching to a cached cloud layer so motion refreshes can resume.
        if self.ponlai_selection.live_active && !self.ponlai_sky_selected() {
            if !self.atmosphere_wanted() { self.end_ponlai_live(); } else { self.release_ponlai_live_dome(); }
        }
        if !eye.is_finite() { return; }
        let Some(world)=self.world.as_ref() else { return; };
        // Nothing for the atmosphere to light, and no sky of its own to show.
        if !world.has_sky && !self.ponlai_display_requested() { self.ponlai_selection.failed=true; return; }
        let env=self.blue_water_environment;
        // The Moon editor's position (Blue Water's model), as upstream MOON elevation/turn.
        let (moon_elevation,moon_azimuth)=self.blue_water_moon_angles();
        let (moon_up,moon_turn)=super::ponlai::day_cycle::moon_placement(crate::renderer::lighting::sun::moon_vector(moon_elevation,moon_azimuth).to_array().map(f64::from));
        let wind=self.weather_wind.sanitize();
        let sun=self.active_sun();
        let clouds=self.ponlai_clouds_enabled&&self.ponlai_display_requested();
        let condition=crate::blue_water_environment::effective_ponlai_weather(env.ponlai_weather,!clouds);
        let w=usize::from(condition);
        let key=SelectionKey {hour:self.ponlai_hour.to_bits(),moon:env.moon_phase.to_bits(),clouds,
            weather:condition,wind:[wind.speed.to_bits(),wind.direction.to_bits()],cover:env.ponlai_cloud_cover[w].to_bits(),
            density:env.ponlai_tune.density[w].to_bits(),cirrus:env.ponlai_tune.cirrus[w].to_bits(),
            fog:u8::from(env.ponlai_day_fog),
            moon_at:[(moon_up*100.).round() as i32,(moon_turn*100.).round() as i32],
            size:if clouds||self.ponlai_sky_selected(){sky_face_size(self.picmip)}else{sky_face_size(self.picmip).min(LIGHT_FACE_SIZE)},
            tune:ponlai_tune(&env.ponlai_tune,w).digest(),
            sun:sun.direction.map(|v|(-v).to_bits()), sun_color:sun.color.map(f32::to_bits),
            sun_intensity:sun.intensity.to_bits(),moon_intensity:env.effective_moon_intensity().to_bits(),night_sky:env.night_sky.to_bits(),sun_size:env.sun_size.to_bits(),moon_size:env.moon_size.to_bits(),
            exposure:env.ponlai_exposure.to_bits()};
        let now=std::time::Instant::now();
        self.ponlai_selection.last_key=Some(key);
        if self.ponlai_selection.observed.map(|(k,_)|k)!=Some(key) {
            self.ponlai_selection.observed=Some((key,now));
        }
        // The wind carries the shown clouds every frame, also while a changed setting's capture is
        // pending and under the live sky, whose cloud maps follow them.
        let drawn=self.ponlai_sky_selected();
        if let Some(host)=self.ponlai_host.as_mut(){
            // The mean wind, as Blue Water's clouds take it: gusts blow at the ground, and applied
            // to the clouds they made the whole sky speed up and slow down every few seconds.
            let [x,y]=crate::ocean::AtmosphericWind{gust:0.,shift:0.,..wind}.at(0.);
            let scale=f64::from(env.cloud_panorama_wind)/f64::from(crate::ocean::OCEAN_UNITS_PER_METER);
            let velocity=[f64::from(x)*scale,-f64::from(y)*scale];
            // Calm air: no drift, so hold the cloud clock instead of regenerating a full
            // settled capture every few seconds (only clouds.evolve would differ).
            let calm=!(wind.speed>0.0);
            let live=drawn && (self.sun_bake_deferred || self.ponlai_selection.live_active);
            host.set_unseen(self.sky_visibility.hidden());
            let refresh=!live && !self.sun_bake_deferred && self.ponlai_selection.submitted==Some(key) && self.ponlai_shadow_pending.is_none();
            if let Err(e)=host.animate(&self.device,&mut self.ponlai_cached_sky,f64::from(shader_time),env.cloud_freeze||calm,velocity,env.cloud_panorama_rays,u32::from(env.ponlai_motion_cycles),refresh,live){eprintln!("[PONLAI] cloud motion: {e}");}
        }
        if self.ponlai_shadow_pending.is_some(){ self.poll_ponlai_bsp_capture(); }
        // While the clock moves the live sky draws it (tick_ponlai_live) and captures its own clouds:
        // no settled capture, except a first capture on a map with no cube shown yet (the live sky starts from it).
        let first=self.ponlai_cached_sky.is_none() && self.ponlai_selection.submitted.is_none();
        if self.sun_bake_deferred && !first { return; }
        if self.ponlai_selection.submitted==Some(key) { return; }
        if !first && now.duration_since(self.ponlai_selection.observed.unwrap().1)<QUIET { return; }
        match self.prepare_ponlai_bsp_shadow() {
            Ok(false)=>return,
            Err(e)=>{self.ponlai_selection.submitted=Some(key);self.ponlai_selection.failed=true;eprintln!("[PONLAI] shadow preparation failed: {e}");return;},
            Ok(true)=>{},
        }
        self.ponlai_selection.submitted=Some(key);
        self.submit_ponlai_capture(key,eye,shader_time);
    }

    /// The static BSP casters with their authored face culling, their bounds, and the ground
    /// reference: the lowest caster or `eye`, whichever is lower.
    fn ponlai_casters(&self,eye:glam::Vec3)->Option<(Vec<Caster>,f32,glam::Vec3,glam::Vec3)>{
        use super::ponlai::bsp_shadow::{self,Sides};
        use crate::materials::CullMode;
        // Static BSP has no island-style object topology classification. Use
        // its authored face culling; never claim it is closed or apply the
        // upstream closed-solid push to an unclassified surface.
        let world=self.world.as_ref()?;
        let casters:Vec<_>=bsp_shadow::candidates(world).map(|coarse_index| {
            let sides=match world.coarse_batches[coarse_index].source.pipeline.cull {
                CullMode::Back=>Sides::AuthoredFront,
                CullMode::Front=>Sides::OpenBack,
                CullMode::None=>Sides::TwoSided,
            };
            Caster {coarse_index,sides}
        }).collect();
        let mut lo=glam::Vec3::splat(f32::INFINITY);
        let mut hi=glam::Vec3::splat(f32::NEG_INFINITY);
        for c in &casters {
            let b=&world.coarse_batches[c.coarse_index];
            lo=lo.min(glam::Vec3::from_array(b.bounds_min));hi=hi.max(glam::Vec3::from_array(b.bounds_max));
        }
        if !lo.is_finite() || !hi.is_finite() || !lo.cmple(hi).all(){return None;}
        // Host policy: use the lowest static caster as the ground reference;
        // retain actual camera location. This is JKA map placement, not a
        // replacement for any upstream atmospheric or cloud equation.
        Some((casters,lo.y.min(eye.y),lo,hi))
    }
    /// The capture inputs `key` stands for, and its weather. The caller places the eye.
    fn ponlai_inputs(&self,key:&SelectionKey)->Result<(super::ponlai::frozen_request::Inputs,super::ponlai::weather::Weather,super::ponlai::weather::Sky),String>{
        use super::ponlai::{Medium,View,weather::{Weather,Sky},frozen_request::Inputs};
        // The engine's wind (Weather page): its velocity in map XY is renderer (x,-y) in Ponlai's
        // x,z; Ponlai's heading is where the wind comes from (axis = -[cos h, sin h]): h = 180 - d.
        let [wind_speed,wind_direction]=key.wind.map(f32::from_bits);
        let heading=f64::from((180.0-wind_direction).rem_euclid(360.0));
        let w=usize::from(key.weather.min(6));
        let sky=[Sky::Clear,Sky::Fair,Sky::Cloudy,Sky::Overcast,Sky::Rain,Sky::Storm,Sky::Fog][w];
        let mut weather=Weather::new(sky,None,Some(heading)).map_err(|e|format!("weather: {e}"))?;
        weather.set_cloud_appearance(f64::from(f32::from_bits(key.density)), f64::from(f32::from_bits(key.cirrus)));
        let h=weather.state().wind_direction.to_radians();
        let cover=f32::from_bits(key.cover);
        let size=key.size;
        // Upstream's top cloud quality tier traces the cloud view at 0.6 of the display.
        let view=((size as f32*0.6).round() as u32).max(8);
        let input=Inputs {hour:f32::from_bits(key.hour),lunar_phase:f64::from(f32::from_bits(key.moon)),scene_time:0.,
            wind_axis:[-h.cos(),-h.sin()],displacement:[0.;2],gust_time:0.,
            eye:glam::Vec3::ZERO,medium:Medium::default(),atmosphere:View::default(),
            exposure_offset:f64::from(f32::from_bits(key.exposure)),cube_size:size,cloud_view_size:[view;2],haze_subsamples:4,
            light_taps:6,band_push:0.,day_fog:key.fog&1!=0,sea_fog:false,
            moon:[f64::from(key.moon_at[0])/100.,f64::from(key.moon_at[1])/100.],
            cloud_cover:if !key.clouds {Some(0.)} else {(cover>=0.).then_some(f64::from(cover))},
            engine:Some(super::ponlai::day_cycle::EngineLighting{
                sun:key.sun.map(|v|f64::from(f32::from_bits(v))),
                sun_color:key.sun_color.map(|v|f64::from(f32::from_bits(v))),
                sun_intensity:f64::from(f32::from_bits(key.sun_intensity)),
                moon_intensity:f64::from(f32::from_bits(key.moon_intensity)),
                night_sky:f64::from(f32::from_bits(key.night_sky)),
                sun_size:f64::from(f32::from_bits(key.sun_size)),moon_size:f64::from(f32::from_bits(key.moon_size)),
            }), clouds_enabled:key.clouds,
            wind_speed:Some(f64::from(wind_speed/crate::ocean::OCEAN_UNITS_PER_METER)),
            settle_cycles:super::ponlai::cloud_schedule::SETTLE_CYCLES,cached:true,
            tune:ponlai_tune(&self.blue_water_environment.ponlai_tune,w)};
        Ok((input,weather,sky))
    }

    fn submit_ponlai_capture(&mut self,key:SelectionKey,eye:glam::Vec3,shader_time:f32) {
        use super::ponlai::bsp_shadow;
        let eye=*self.ponlai_selection.anchor.get_or_insert(eye);
        // Until the capture is on its way.
        self.ponlai_selection.failed=true;
        let Some((casters,ground,lo,hi))=self.ponlai_casters(eye) else {eprintln!("[PONLAI] map has no eligible static BSP casters");return;};
        let transform=match bsp_shadow::engine_metres(ground){Ok(t)=>t,Err(e)=>{eprintln!("[PONLAI] {e}");return;}};
        self.ponlai_selection.ground=Some(ground);
        let centre=transform.transform_point3((lo+hi)*0.5);
        let extent=transform.transform_vector3(hi-lo).length().max(1.0);
        let (input,weather,sky)=match self.ponlai_inputs(&key){Ok(v)=>v,Err(e)=>{eprintln!("[PONLAI] {e}");return;}};
        let size=key.size;let wind_speed=f32::from_bits(key.wind[0]);
        match self.begin_ponlai_environment_capture(self.ponlai_cache_root.clone(),input,&weather,eye,ground,centre,
            extent*2.,0.,true,2048,shader_time,&casters){
            Ok(true)=>{self.ponlai_selection.failed=false;eprintln!("[PONLAI] queued frozen sky at {:.2} h, {}x{} faces, clouds={} {:?}, moon {:.1}/{:.1} deg, wind {:.1} m/s, {} caster batches",
                self.ponlai_hour,size,size,key.clouds,sky,f64::from(key.moon_at[0])/100.,f64::from(key.moon_at[1])/100.,wind_speed/crate::ocean::OCEAN_UNITS_PER_METER,casters.len())},
            Ok(false)=>{self.ponlai_selection.failed=false;self.ponlai_selection.submitted=None;},
            Err(e)=>eprintln!("[PONLAI] capture request failed: {e}"),
        }
    }

    fn end_ponlai_live(&mut self){
        self.ponlai_selection.live_active=false;
        self.release_ponlai_live_dome();
    }
    /// The display goes back to its cube.
    fn release_ponlai_live_dome(&mut self){
        if let Some(sky)=self.ponlai_cached_sky.as_mut().filter(|sky|sky.live()){if let Err(e)=sky.set_live(&self.device,None,None,[0.;4]){eprintln!("[PONLAI] live sky: {e}");}}
    }
    /// The live sky (live.rs) while the time of day changes (a held relight slider or
    /// r_skyTimeScale): it starts once a cube is shown, draws this frame's camera and clock, and
    /// hands back to the cube once the capture for the held clock is shown. Call before the BSP
    /// sky's camera update, with the frame's camera and render size. Under another skybox only its
    /// periodic bake runs, which lights the map; nothing of it is drawn.
    pub(in crate::renderer) fn tick_ponlai_live(&mut self,camera:&crate::renderer::Camera,width:u32,height:u32){
        use super::ponlai::{bsp_display::LiveViews,generation,live::{Live,LiveCamera},bsp_shadow};
        let shown=self.ponlai_cached_sky.as_ref().is_some_and(|d|d.cube().is_some());
        let drawn=self.ponlai_sky_selected();
        let enabled=(drawn||self.atmosphere_wanted())&&shown&&!self.ponlai_selection.live_failed;
        let [width,height]=if drawn{[width,height]}else{LIGHT_VIEW};
        if !self.ponlai_selection.live_active{
            if !(enabled&&self.sun_bake_deferred){return;}
            self.ponlai_selection.live_active=true;
            if let Some(live)=self.ponlai_selection.live.as_mut(){live.restart();}
        }else if !enabled{self.end_ponlai_live();return;}
        else if !self.sun_bake_deferred{
            let s=&self.ponlai_selection;
            let settled=s.submitted.is_some()&&s.submitted==s.last_key&&self.ponlai_shadow_pending.is_none()
                &&match (self.ponlai_host.as_ref(),self.ponlai_cached_sky.as_ref()){(Some(h),Some(d))=>h.settled(d),_=>true};
            if settled{self.end_ponlai_live();return;}
        }
        if self.ponlai_selection.live.is_none(){
            let key=*self.ponlai_selection.live_job.get_or_insert_with(||generation::request_live_prepared(&mut self.pipeline_jobs,&self.device,&self.queue));
            match generation::take_prepared(&mut self.pipeline_jobs,key){
                Some(Ok(p))=>{self.ponlai_selection.live=Some(Live::new(&self.device,p));self.ponlai_selection.live_job=None;eprintln!("[PONLAI] live sky ready");},
                Some(Err(e))=>{self.pipeline_jobs.cancel_slot(key.family,key.slot);self.ponlai_selection.live_job=None;self.ponlai_selection.live_failed=true;eprintln!("[PONLAI] live sky: {e}");self.end_ponlai_live();return;},
                None=>return,
            }
        }
        let Some(key)=self.ponlai_selection.last_key else{return;};
        // A clear sky's bake needs no cloud maps kept up between bakes.
        if !drawn&&!key.clouds&&self.ponlai_selection.live.as_ref().is_some_and(|live|!live.bake_due()){return;}
        let ground=match self.ponlai_selection.ground{Some(g)=>g,None=>match self.ponlai_casters(camera.position){Some((_,g,_,_))=>{self.ponlai_selection.ground=Some(g);g},None=>return}};
        let request=(||->Result<_,String>{
            let transform=bsp_shadow::engine_metres(ground)?;
            let mut eye=transform.transform_point3(camera.position);eye.y=eye.y.max(0.);
            let (mut input,weather,_)=self.ponlai_inputs(&key)?;
            input.eye=eye;input.cached=false;
            input.cloud_view_size=[width,height].map(|n|((f64::from(n)*0.6).round() as u32).clamp(8,4096));
            let mut request=input.assemble(&weather)?;
            // The clouds go on from where the cube's have drifted to.
            if let Some(host)=self.ponlai_host.as_ref(){host.place_clouds(&mut request)?;}
            let view=camera.view_at(glam::Vec3::ZERO).inverse();
            let live=LiveCamera::new(eye,-view.z_axis.truncate(),view.y_axis.truncate(),camera.fov_y_for_viewport(width,height),[width,height])?;
            Ok((request,live))
        })();
        let (request,live_camera)=match request{Ok(v)=>v,Err(e)=>{eprintln!("[PONLAI] live sky: {e}");return;}};
        let Some(sun)=self.ponlai_host.as_ref().and_then(|h|h.sun()).cloned() else{return;};
        let tint=self.blue_water_environment.ponlai_night_grade();
        let pre=request.view.pre_exposure;
        let Some(live)=self.ponlai_selection.live.as_mut() else{return;};
        let out=match live.frame(&self.device,&self.queue,&request,&live_camera,&Host::sun_maps(&sun)){Ok(o)=>o,Err(e)=>{eprintln!("[PONLAI] live frame: {e}");return;}};
        let views=LiveViews{sky:out.sky.clone(),cloud:out.cloud.clone(),down:out.down.clone(),irradiance:out.irradiance.clone()};
        if out.baked{
            self.ponlai_relight.install_live(&self.device,&self.queue,super::ponlai_relight::Source{environment:out.environment,seen:out.seen,read:out.panorama_read as f32},&request.look);
        }
        if !drawn{return;}
        if let Some(sky)=self.ponlai_cached_sky.as_mut(){
            if let Err(e)=sky.set_live(&self.device,Some((views,(1./pre) as f32)),Some(&request.look),tint){eprintln!("[PONLAI] live sky: {e}");}
        }
        // The clouds (and the sea's haze) are captured, not live: capture them again for this light.
        let sea_haze=self.ocean.is_some()&&self.ocean_settings.sea_haze;
        if !self.sun_bake_deferred||!(request.look.has_clouds||sea_haze){return;}
        let (Some(host),Some(sky))=(self.ponlai_host.as_ref(),self.ponlai_cached_sky.as_ref()) else{return;};
        let Some(seconds)=host.live_due(sky,request.look.sun_dir) else{return;};
        let capture=(||->Result<_,String>{
            let (mut input,weather,_)=self.ponlai_inputs(&key)?;
            input.eye=bsp_shadow::engine_metres(ground)?.transform_point3(self.ponlai_selection.anchor.unwrap_or(camera.position));
            input.assemble(&weather)
        })();
        let cycles=u32::from(self.blue_water_environment.ponlai_motion_cycles);
        let result=capture.and_then(|request|self.ponlai_host.as_mut().ok_or("missing Ponlai host")?.refresh_live(request,cycles,seconds));
        // The cube shown is no longer the submitted settings': capture those once the clock holds.
        match result{Ok(())=>self.ponlai_selection.submitted=None,Err(e)=>eprintln!("[PONLAI] live clouds: {e}")}
    }
}

/// The menu's per-weather tunables as the port's upstream Tune (clamped to upstream's ranges).
/// Side of a captured sky face, halved by r_picmip as the map's textures are.
fn sky_face_size(picmip:u32)->u32{(2048>>picmip.min(16)).max(2)}

fn ponlai_tune(t:&crate::blue_water_environment::PonlaiTune, w:usize)->super::ponlai::tune::Tune{
    let f=|v:[f32;4]|v.map(f64::from);
    // Wet skies use Overcast's blend slot but keep their own saved cloud controls.
    let cloud=|v:[f32;7]|f([v[0],v[1],v[2],v[w.max(3)]]);
    super::ponlai::tune::Tune{base:cloud(t.base),top:cloud(t.top),kind:cloud(t.kind),spread:cloud(t.spread),far_fade:cloud(t.far_fade),horizon_cloud:cloud(t.horizon_cloud),shadow_density:cloud(t.shadow_density),
        haze:f(t.haze),sigma_red:f(t.sigma_red),sigma_blue:f(t.sigma_blue),aerosol_scale:f(t.aerosol_scale),aerosol_height:f(t.aerosol_height),
        top_scale:f(t.top_scale),width_scale:f(t.width_scale)}.sanitized()
}
