//! Paced software-mixer capture of the actual Steam production source and room.
//! Not a deterministic SDK barrier or physical device callback benchmark.
use super::*;
use crate::audio::steam_room;
use jka_assets::bsp::AcousticMesh;
use std::collections::BTreeSet;

pub struct SteamAdapter {
    inner:VanillaAdapter, mesh:Arc<AcousticMesh>, map:String,
    hrtf:bool, started:BTreeSet<String>, observed:BTreeSet<String>,
    direct_updates:u64, room_passes:u64, room_errors:u32, tuning:Value,
}
impl SteamAdapter {
    pub fn new(map:String,mesh:Arc<AcousticMesh>)->Self {Self{inner:VanillaAdapter::default(),mesh,map,hrtf:true,started:BTreeSet::new(),observed:BTreeSet::new(),direct_updates:0,room_passes:0,room_errors:0,tuning:json!({})}}
}
impl Adapter for SteamAdapter {
    fn engine(&self)->&str{"steam"}
    fn capabilities(&self)->&[&str]{&["direct_pcm","realtime_paced","synthetic_presence"]}
    fn effective_settings(&self)->Value {json!({"data_effective":"bsp","hrtf":self.hrtf,"attenuation":if self.inner.physical{"physical"}else{"legacy"},"physical":self.inner.physical,"distance_model":"production JKA distance model","capture_point":"final shared mixer float, pre Raven signed-16 transfer and device","capture_offset_frames":"unknown","geometry_units_per_meter":crate::steam_audio::JKA_UNITS_PER_METER,"reflections":steam_room::reflections(),"pathing":steam_room::paths(),"ray_budget":steam_room::rays(),"bake":"none_live_room","tuning":self.tuning,"reverb_seconds":steam_room::reverb_seconds(),"procedural_audio":false,"doppler":false,"seed_support":"generated signal only"})}
    fn prepare(&mut self,scene:&Scene,config:&RunConfig)->Result<()> {
        if !config.realtime || config.data!="bsp" {return Err(BenchError::unsupported("Steam requires paced realtime BSP-only capture; offline barrier unavailable"));}
        if scene.raw["map"].as_str()!=Some(self.map.as_str()) {return Err(BenchError::failed("Steam scene/map mismatch"));}
        if config.warmup_frames!=0 || !scene.raw["extensions"]["lab"]["requested_config"].is_null() || scene.raw["cases"].as_array().is_some_and(|cases|cases.iter().any(|c|c["extensions"]["lab"]["requested_config"].as_object().is_some_and(|m|!m.is_empty()))) {return Err(BenchError::unsupported("Steam fixed comparative scene only; lab overrides/bake not wired"));}
        validate_options(&config.requested_cvars,&["hrtf","attenuation","tuning"])?;
        self.tuning=config.requested_cvars.get("tuning").cloned().unwrap_or(json!({}));
        self.hrtf=match config.requested_cvars.get("hrtf"){None=>true,Some(v)=>v.as_bool().ok_or_else(||BenchError::failed("hrtf must be boolean"))?};
        self.inner.physical=match config.requested_cvars.get("attenuation").and_then(Value::as_str){None|Some("legacy")=>false,Some("physical")=>true,_=>return Err(BenchError::unsupported("unknown attenuation"))};
        self.inner.prepare_sources(scene)
    }
    fn reset(&mut self,generation:u64,seed:u64)->Result<()> {
        self.inner.reset(generation,seed)?;self.started.clear();self.observed.clear();self.direct_updates=0;self.room_passes=0;self.room_errors=0;
        let b=self.inner.backend()?;
        b.set_steam_audio_enabled(true);b.set_steam_audio_binaural_enabled(self.hrtf);b.set_steam_audio_environmental_enabled(true);
        steam_room::set_echo(false);steam_room::set_reflections(true);steam_room::set_paths(true);
        apply_tuning(&json!({"tuning":self.tuning}),None,true)?;
        b.set_steam_audio_map(Some(Arc::clone(&self.mesh)),None);
        if b.steam_audio_signal_runtime.is_none() || b.steam_audio_room.is_none() || b.steam_audio_environmental_runtime.is_none() || b.steam_audio_binaural_active()!=self.hrtf {return Err(BenchError::blocked("Steam SDK, HRTF or room initialization unavailable"));}
        let deadline=Instant::now()+Duration::from_secs(10);
        loop {
            b.refresh_steam_audio_environmental_runtime();
            if b.steam_audio_environmental_active(){break;}
            if let Some(error)=b.steam_audio_environmental_runtime.as_ref().and_then(|r|r.error()){return Err(BenchError::blocked(error));}
            if Instant::now()>=deadline{return Err(BenchError::blocked("Steam direct worker readiness timeout"));}
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
    fn submit(&mut self,state:&FrameState)->Result<()> {self.inner.submit(state)}
    fn event(&mut self,event:&Event,state:&FrameState)->Result<()> {
        self.inner.event(event,state)?;
        if event.payload["type"]=="start_sound" {
            let id=required_str(&event.payload,"source_id")?;
            let entity=*self.inner.entities.get(id).ok_or_else(||BenchError::failed("unknown Steam source"))?;
            let b=self.inner.backend()?;
            if !b.voices.iter().any(|v|v.request.entity==entity && v.steam_audio_capable && !v.player.empty()) {return Err(BenchError::failed("Steam source fell back to dry mixer"));}
            self.started.insert(id.to_owned());
        }
        Ok(())
    }
    fn sync(&mut self,state:&FrameState,timeout:Duration)->Result<()> {self.inner.sync(state,timeout)}
    fn render(&mut self,frames:usize,pcm:&mut Vec<f32>)->Result<()> {
        self.inner.render(frames,pcm)?;
        let b=self.inner.backend.as_ref().ok_or_else(||BenchError::failed("Steam backend missing"))?;
        let runtime=b.steam_audio_environmental_runtime.as_ref().ok_or_else(||BenchError::failed("Steam runtime missing"))?;
        if let Some(e)=runtime.error(){return Err(BenchError::failed(e));}
        if !runtime.ready(){return Err(BenchError::failed("Steam direct worker stopped"));}
        self.direct_updates=runtime.update_count();
        for (id,entity) in &self.inner.entities {if b.voices.iter().any(|v|v.request.entity==*entity && v.steam_audio_capable && v.gains.environment_debug().is_some()){self.observed.insert(id.clone());}}
        Ok(())
    }
    fn telemetry(&self,state:&FrameState)->Vec<Telemetry> {
        let mut rows=self.inner.telemetry(state);
        if let Some(b)=&self.inner.backend {
            for (id,entity) in &self.inner.entities {if let Some((open,bands))=b.voices.iter().find(|v|v.request.entity==*entity && v.steam_audio_capable && !v.player.empty()).and_then(|v|v.gains.environment_debug()) {rows.push(Telemetry::new("acoustics",Some(id),json!({"occlusion":open,"transmission_bands":bands,"extensions":{"steam":{"stage":"latest_direct_publication_not_epoch_aligned"}}})));}}
            if let Some(r)=&b.steam_audio_environmental_runtime {rows.push(Telemetry::new("performance",None,json!({"extensions":{"wp12_timing":{"direct":r.probe_timing.snapshot(),"room":b.steam_audio_room.as_ref().map(|room|room.probe_timing())},"steam":{"direct_updates":r.update_count(),"direct_source_count":r.source_count(),"latest_direct_wall_us":r.last_micros.load(std::sync::atomic::Ordering::Relaxed)}}})));}
        }
        rows
    }
    fn finish(&mut self)->Result<Value> {
        let b=self.inner.backend.as_ref().ok_or_else(||BenchError::failed("Steam backend missing"))?;
        let room=b.steam_audio_room.as_ref().ok_or_else(||BenchError::failed("Steam room missing"))?.debug();
        self.room_passes=room.passes;self.room_errors=room.dsp_errors;
        if !room.active || room.error.is_some() || self.room_passes==0 || self.room_errors!=0 || self.direct_updates==0 || self.started.is_empty() || !self.started.is_subset(&self.observed) {return Err(BenchError::failed("Steam direct/room evidence incomplete or DSP failed"));}
        Ok(json!({"steam_direct_updates":self.direct_updates,"steam_room_passes":self.room_passes,"steam_room_direct_db":room.direct_db,"steam_room_reverb_db":room.reverb_db,"steam_dsp_errors":self.room_errors,"steam_observed_sources":self.observed,"cache_state":"live_uncached","acoustic_validation":"production route evidence only; asynchronous results not epoch-aligned"}))
    }
}
