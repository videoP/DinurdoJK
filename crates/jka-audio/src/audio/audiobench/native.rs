//! Explicit native-engine final-mixer probe. No ordinary gameplay fallback.
//! Until Windows runtime validation this is an opt-in candidate, not an
//! advertised deterministic/physical capability.
use super::*;
use crate::{EchoGeometryInput, eal::EalMap, eal_worker::{EalWorker, WorkerStatus, benchmark::{Config, Engine, Mode}}};
use crate::audio::{EalBus, native_mixer::MixPart};
use std::{collections::BTreeSet, sync::atomic::Ordering};

pub struct NativeAdapter {
    inner: VanillaAdapter,
    engine: Engine,
    geometry: EchoGeometryInput,
    eal: Option<Arc<EalMap>>,
    map: String,
    use_eal: bool,
    status: Option<Arc<WorkerStatus>>,
    settings: crate::EchoSettings,
    streams: BTreeMap<u64,String>,
    started: BTreeSet<u64>,
    observed: BTreeSet<u64>,
    mixed: BTreeSet<u64>,
    eal_observed: bool,
    rows: Vec<Value>,
    duration: u64,
    realtime:bool, hrtf:bool,
    tuning: Value,
}
impl NativeAdapter {
    pub fn new(engine:Engine,map:String,geometry:EchoGeometryInput,eal:Option<Arc<EalMap>>)->Self {
        Self {inner:VanillaAdapter::default(),engine,map,geometry,eal,use_eal:false,status:None,
            settings:crate::EchoSettings{enhancements:false,doppler:false,..Default::default()},
            streams:BTreeMap::new(),started:BTreeSet::new(),observed:BTreeSet::new(),mixed:BTreeSet::new(),eal_observed:false,rows:Vec::new(),duration:0,realtime:false,hrtf:false,tuning:json!({})}
    }
    fn status(&self)->Result<&WorkerStatus> {self.status.as_deref().ok_or_else(||BenchError::failed("native worker not attached"))}
    fn check_worker(&self)->Result<()> {
        let st=self.status()?;
        if !st.running.load(Ordering::Acquire) {return Err(BenchError::failed(st.error().unwrap_or_else(||"native worker stopped".into())));}
        if st.benchmark_telemetry_dropped()!=0 || st.overflows.load(Ordering::Acquire)!=0 {
            return Err(BenchError::failed("native transport or telemetry lost records"));
        }
        Ok(())
    }
    fn collect(&mut self)->Result<()> {
        let records=self.status()?.drain_benchmark_telemetry();
        for mut row in records {
            // Preserve raw native clock and generation, even for initial transport.
            if row["sample"].as_u64().is_none_or(|v|v>self.duration) {return Err(BenchError::failed("native telemetry outside declared capture timeline"));}
            if row["data"]["eal_used"].as_bool()==Some(true){self.eal_observed=true;}
            if let Some(sources)=row.pointer_mut("/data/extensions/native/sources").and_then(Value::as_array_mut) {
                for item in sources {if let Some(id)=item["native_stream_id"].as_u64() {
                    self.observed.insert(id);
                    if let Some(name)=self.streams.get(&id){item["source_id"]=json!(name);}
                }}
            }
            self.rows.push(row);
        }
        Ok(())
    }
    fn release(&mut self)->Result<()> {
        self.inner.output.take();self.inner.backend.take();
        if let Some(status)=&self.status {status.wait_benchmark_teardown().map_err(BenchError::failed)?;}
        Ok(())
    }
}
impl Adapter for NativeAdapter {
    fn engine(&self)->&str{self.engine.name()}
    fn capabilities(&self)->&[&str]{if self.realtime{&["direct_pcm","realtime_paced","native_worker_timing","synthetic_presence"]}else{&["direct_pcm","offline_pull","native_worker_timing","synthetic_presence"]}}
    fn pull_quantum(&self)->u64{256}
    fn effective_settings(&self)->Value{
        json!({"data_effective":"unknown","enabled_optional_effects":"production native acoustic configuration; not individually validated","hrtf":"pending_worker_evidence","attenuation":if self.inner.physical{"physical"}else{"legacy"},"ray_budget":self.settings.rays,"tuning":self.tuning,
            "distance_model":"normal JKA source gain plus native scene mix; no physical claim",
            "speed_of_sound":"unknown","capture_point":"final shared mixer float, pre Raven signed-16 transfer; includes normal native crossfade and dry bus",
            "capture_offset_frames":"unknown","native_block_frames":256,"native_transport_nominal_frames":768,
            "s_volume":1.0,"s_voiceVolume":1.0,"s_separation":0.5,"doppler":false,"physical":self.inner.physical,
            "s_positionalAudio":match self.engine{Engine::Eax=>1,Engine::EchoField=>3,Engine::Vercidium=>4},
            "s_ealFallback":"disabled by strict constructor","procedural_audio":false,"geometry_policy":"BSP acoustic mesh (patch subdivision 4), clip solids when provided","seed_support":"worker-specific, not deterministic verified"})
    }
    fn measured_event_quantization(&self)->u64 {255}
    fn prepare(&mut self,scene:&Scene,config:&RunConfig)->Result<()> {
        if !cfg!(all(windows,target_arch="x86_64")){return Err(BenchError::unsupported("native probe requires Windows x64"));}
        if scene.raw["map"].as_str()!=Some(self.map.as_str()){return Err(BenchError::failed("native geometry map does not match scene"));}
        if (scene.units_per_meter-32.0).abs()>0.0001 {return Err(BenchError::unsupported("native map scale is 32 GU/m; scene scale mismatch"));}
        if config.warmup_frames!=0{return Err(BenchError::unsupported("native probe uses declared scene settle windows, not host reset warmup"));}
        if scene.raw["extensions"]["wp12"]["source_count"].is_u64() {
            let mut simultaneous = BTreeMap::<u64,BTreeSet<&str>>::new();
            for event in &scene.events {
                if event.payload["type"] == "start_sound" {
                    simultaneous.entry(event.sample).or_default().insert(required_str(&event.payload,"source_id")?);
                }
            }
            if simultaneous.values().any(|ids| ids.len() > NATIVE_ONESHOT_LIMIT) {
                return Err(BenchError::unsupported(format!("strict wet one-shot probe exceeds production budget of {NATIVE_ONESHOT_LIMIT}")));
            }
        }
        self.realtime=config.realtime;
        validate_options(&config.requested_cvars,&["hrtf","attenuation","ray_budget","tuning"])?;
        self.hrtf=match config.requested_cvars.get("hrtf"){None=>false,Some(v)=>v.as_bool().ok_or_else(||BenchError::failed("hrtf must be boolean"))?};
        self.inner.physical=match config.requested_cvars.get("attenuation").and_then(Value::as_str){None|Some("legacy")=>false,Some("physical")=>true,_=>return Err(BenchError::unsupported("unknown attenuation"))};
        if let Some(v)=config.requested_cvars.get("ray_budget") {
            if self.engine!=Engine::EchoField || !matches!(v.as_u64(),Some(32|64)){return Err(BenchError::unsupported("ray budget only supported for EchoField 32/64"));}
            self.settings.rays=v.as_u64().unwrap() as u32;
        }
        self.tuning=apply_tuning(&config.requested_cvars,Some(&mut self.settings),false)?;
        if !scene.raw["extensions"]["lab"]["requested_config"].is_null() {
            return Err(BenchError::unsupported("native probe only supports fixed production acoustic settings, not lab overrides"));
        }
        if let Some(cases)=scene.raw["cases"].as_array(){if cases.iter().any(|c|c["extensions"]["lab"]["requested_config"].as_object().is_some_and(|m|!m.is_empty())){return Err(BenchError::unsupported("native case overrides not wired"));}}
        if super::super::acoustic_stem()!=0 {return Err(BenchError::unsupported("native probe requires neutral diagnostic state"));}
        self.use_eal=config.data=="bsp_eal";
        if self.use_eal && self.eal.is_none(){return Err(BenchError::blocked("requested EAL missing"));}
        if self.engine==Engine::Eax && !self.use_eal{return Err(BenchError::unsupported("EAX requires authored EAL"));}
        if scene.duration%256!=0{return Err(BenchError::unsupported("native probe duration must be a whole 256-frame transport block"));}
        self.duration=scene.duration;self.inner.prepare_sources(scene)
    }
    fn reset(&mut self,generation:u64,seed:u64)->Result<()> {
        if self.status.is_some(){self.release()?;self.status=None;}
        self.streams.clear();self.started.clear();self.observed.clear();self.mixed.clear();self.rows.clear();self.eal_observed=false;
        self.inner.reset(generation,seed)?;
        let config=Config{engine:self.engine,mode:if self.realtime{Mode::Realtime}else{Mode::Offline},generation,seed,echo_settings:self.settings,use_eal:self.use_eal};
        let worker=EalWorker::prepare_benchmark(config,Some(self.geometry.clone()),self.eal.clone()).map_err(BenchError::blocked)?;
        let status=Arc::clone(&worker.status);
        let backend=self.inner.backend()?;
        backend.echo_settings=self.settings;
        backend.eal_reverb=self.engine!=Engine::Vercidium;
        backend.vercidium=self.engine==Engine::Vercidium;
        backend.echo_active=self.engine==Engine::EchoField;
        backend.eal_bsp_only=self.engine!=Engine::Eax;
        backend.echo_eal=self.use_eal && self.engine==Engine::EchoField;
        backend.vercidium_eal=self.use_eal && self.engine==Engine::Vercidium;
        backend.eal_map=self.eal.clone().filter(|_|self.use_eal);
        backend.echo_bsp=Some(self.geometry.clone());
        backend.eal_enabled.store(true,Ordering::Release);
        backend.eal_hrtf_enabled=self.hrtf;
        // Exact existing production EalBus and Native mixer part, selected
        // directly from strict worker constructor (no fallback route).
        let (bus,wet)=EalBus::new(worker,backend.listener,Arc::clone(&backend.eal_enabled),Arc::clone(&backend.eal_debug_mode),RATE,!self.realtime);
        bus.update_listener(backend.listener,self.hrtf);
        backend.eal_wet_player=Some(backend.mixer.connect_part(wet,false,MixPart::Native));
        backend.eal_worker_status=Some(Arc::clone(&status));backend.eal_bus=Some(bus);
        self.status=Some(status);self.check_worker()
    }
    fn submit(&mut self,state:&FrameState)->Result<()> {self.check_worker()?;self.inner.submit(state)}
    fn event(&mut self,event:&Event,state:&FrameState)->Result<()> {
        self.inner.event(event,state)?;
        if event.payload["type"]=="start_sound" {
            let name=required_str(&event.payload,"source_id")?;
            let entity=*self.inner.entities.get(name).ok_or_else(||BenchError::failed("unknown source"))?;
            let b=self.inner.backend()?;
            let voice=b.voices.iter().find(|v|v.request.entity==entity && !v.player.empty()).ok_or_else(||BenchError::failed("native voice missing"))?;
            let id=voice.gains.eal_owner.load(Ordering::Acquire);
            if voice.wet_player.is_none() || id==0 {return Err(BenchError::failed("native source route absent; refusing dry-only success"));}
            self.streams.insert(id,name.to_owned());self.started.insert(id);
        }
        Ok(())
    }
    fn sync(&mut self,state:&FrameState,timeout:Duration)->Result<()> {self.check_worker()?;self.inner.sync(state,timeout)}
    fn render(&mut self,frames:usize,pcm:&mut Vec<f32>)->Result<()> {
        self.inner.render(frames,pcm)?;self.check_worker()?;
        if let Some(b)=&self.inner.backend {
            for voice in &b.voices {
                let id=voice.gains.eal_owner.load(Ordering::Acquire);
                if self.started.contains(&id) && f32::from_bits(voice.gains.eal_native_mix.load(Ordering::Acquire))>0.0 {self.mixed.insert(id);}
            }
        }
        self.collect()
    }
    fn telemetry(&self,state:&FrameState)->Vec<Telemetry>{
        let mut rows=self.inner.telemetry(state);
        if self.engine==Engine::EchoField {if let Some(status)=&self.status {rows.push(Telemetry::new("performance",None,json!({"extensions":{"wp12_timing":{"geometry":status.benchmark_echo_timing.snapshot()}}})));}}
        rows
    }
    fn drain_worker_rows(&mut self)->Result<Vec<Value>>{Ok(std::mem::take(&mut self.rows))}
    fn finish(&mut self)->Result<Value> {
        self.check_worker()?;self.collect()?;
        let meta=self.status()?.benchmark_metadata().ok_or_else(||BenchError::failed("native worker metadata missing"))?;
        if meta["simulation_ready"].as_bool()!=Some(true) || self.started.is_empty() || !self.started.is_subset(&self.observed) || !self.started.is_subset(&self.mixed) {
            return Err(BenchError::failed("native simulation or source-route evidence incomplete"));
        }
        if meta["hrtf_effective"].as_bool()!=Some(self.hrtf){return Err(BenchError::failed("native HRTF effective state differs from requested"));}
        if self.use_eal && !self.eal_observed{return Err(BenchError::failed("requested EAL use not observed"));}
        let st=self.status()?;
        let underruns=st.underruns.load(Ordering::Acquire);
        let underfeed=st.callback_underfeed_samples.load(Ordering::Acquire);
        let dropped=st.callback_dropped_samples.load(Ordering::Acquire);
        // A realtime underrun is measurable, but the dry fallback invalidates acoustic scoring.
        if underruns!=0 || dropped!=0{return Err(BenchError::failed(format!("native transport lost audio: {underruns} underruns, {dropped} dropped samples")));}
        self.release()?;self.collect()?;
        if self.status()?.benchmark_telemetry_dropped()!=0{return Err(BenchError::failed("native telemetry lost during teardown"));}
        let mut caps=self.capabilities().to_vec();if self.eal_observed && self.use_eal{caps.push("eal");}
        let mut effective=self.effective_settings();effective["hrtf"]=meta["hrtf_effective"].clone();effective["data_effective"]=json!(if self.use_eal{"bsp_eal"}else{"bsp"});
        Ok(json!({"effective_settings":effective,"effective_cvars":effective,"native_underruns":underruns,"native_callback_underfeed_samples":underfeed,"native_callback_dropped_samples":dropped,"data_effective":if self.use_eal{"bsp_eal"}else{"bsp"},"capabilities":caps,"native_worker":meta,
            "native_stream_ids":self.streams,"native_mixer_route_observed":self.mixed,"hrtf":meta["hrtf_effective"],"cache_state":"cold_reset",
            "telemetry_dropped_records":0,"native_clock":"raw worker submitted-block clock; capture latency uncalibrated",
            "calibration":{"event_quantization_samples":255},"native_probe":true,"acoustic_validation":"route evidence only; worker geometry epochs not synchronized"}))
    }
}
impl Drop for NativeAdapter {
    fn drop(&mut self){if self.inner.backend.is_some(){let _=self.release();}}
}
