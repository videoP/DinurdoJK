//! AUDIOBENCH v1 host. Register as `pub mod audiobench;` in audio.rs.
//! All adapter methods run on the owner thread; only an adapter may wait on
//! its own acoustic worker. The clock is the number of stereo frames pulled.
use super::{AudioBackend, Listener, OfflineOutput, RegisteredSound, SoundOrigin, SoundRequest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::{self, File, OpenOptions}, io::{BufWriter, Write}, path::Path, sync::Arc, time::{Duration, Instant}};

mod native;
mod steam;
pub use steam::SteamAdapter;
pub use native::NativeAdapter;

/// Scheduled thread cycles, not CPU microseconds. Windows explicitly warns
/// against converting these to elapsed time using a nominal CPU frequency.
#[cfg(windows)]
pub(crate) fn thread_cycles() -> Option<u64> {
    use windows_sys::Win32::System::Threading::GetCurrentThread;
    // windows-sys puts this under Win32_System_WindowsProgramming; declare it
    // directly rather than enabling another feature (re-hashes the build cache).
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryThreadCycleTime(thread: windows_sys::Win32::Foundation::HANDLE, cycles: *mut u64) -> i32;
    }
    let mut cycles = 0u64;
    let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
    (ok != 0).then_some(cycles)
}
#[cfg(not(windows))]
pub(crate) fn thread_cycles() -> Option<u64> { None }
pub(crate) fn cycle_delta(start: Option<u64>) -> Option<u64> {
    thread_cycles()?.checked_sub(start?)
}
/// Strict native one-shot benchmark uses production budget; looping PCM is
/// still a one-shot voice in this host, not the per-emitter loop pool.
pub const NATIVE_ONESHOT_LIMIT: usize = super::EAL_ONESHOT_SOURCES;

/// Benchmark-only completed simulation intervals. No SDK child-thread CPU is
/// inferred; snapshots are coherent and asynchronous to the host sample clock.
#[derive(Default)]
pub(crate) struct StageTiming(std::sync::Mutex<(u64,u64,u64,u64)>);
impl StageTiming {
    pub(crate) fn record(&self, wall_us:u64,cycles:Option<u64>) {
        let mut x=self.0.lock().unwrap_or_else(|e|e.into_inner());
        x.0+=1;x.1+=wall_us;if let Some(cycles)=cycles{x.2+=cycles;x.3+=1;}
    }
    pub(crate) fn snapshot(&self)->Value {
        let x=self.0.lock().unwrap_or_else(|e|e.into_inner());
        json!({"calls":x.0,"wall_us":x.1,"cpu_us":null,"thread_cycles":(x.0>0 && x.0==x.3).then_some(x.2)})
    }
}

pub const RATE: u32 = 48_000;
pub const BLOCK: u64 = 480;
pub type Result<T> = std::result::Result<T, BenchError>;
#[derive(Debug, Clone)]
pub struct BenchError { pub status: &'static str, pub reason: String }
impl BenchError {
    pub fn failed(reason: impl Into<String>) -> Self { Self { status: "failed", reason: reason.into() } }
    pub fn unsupported(reason: impl Into<String>) -> Self { Self { status: "unsupported", reason: reason.into() } }
    pub fn blocked(reason: impl Into<String>) -> Self { Self { status: "blocked", reason: reason.into() } }
}
impl From<std::io::Error> for BenchError { fn from(e: std::io::Error) -> Self { Self::failed(e.to_string()) } }
impl From<serde_json::Error> for BenchError { fn from(e: serde_json::Error) -> Self { Self::failed(e.to_string()) } }
impl std::fmt::Display for BenchError { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}: {}", self.status, self.reason) } }
impl std::error::Error for BenchError {}

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub run_id: String, pub baseline: String, pub engine: String, pub data: String,
    pub seed: Option<u64>, pub realtime: bool, pub warmup_frames: u64, pub sync_timeout: Duration,
    pub requested_cvars: Value,
    /// Hashes/version identifiers supplied by the integration/asset loader.
    pub hashes: Value,
}
impl Default for RunConfig {
    fn default() -> Self { Self { run_id: "unknown".into(), baseline: "unknown".into(), engine: "vanilla".into(), data: "bsp".into(), seed: None, realtime: false, warmup_frames: 0, sync_timeout: Duration::from_secs(5), requested_cvars: json!({}), hashes: json!({}) } }
}
#[derive(Clone, Debug)]
pub struct Pose { pub pos: [f32; 3], pub vel: [f32; 3], pub forward: [f32; 3], pub up: [f32; 3], pub discontinuity: bool }
#[derive(Clone, Debug)]
struct Key { sample: u64, pose: Pose, explicit_vel: bool }
#[derive(Clone, Debug)]
struct Track { id: String, kind: String, keys: Vec<Key> }
#[derive(Clone, Debug)]
pub struct Event { pub sample: u64, pub payload: Value }
#[derive(Clone)]
pub struct Scene {
    pub raw: Value, pub id: String, pub duration: u64, pub units_per_meter: f32, pub seed: u64,
    tracks: Vec<Track>, pub events: Vec<Event>, pub signals: BTreeMap<String, Arc<[f32]>>,
}
#[derive(Clone, Debug)]
pub struct FrameState { pub sample: u64, pub poses: BTreeMap<String, Pose>, pub generation: u64, pub epoch: u64 }
#[derive(Clone, Debug)]
pub struct Telemetry { pub kind: String, pub source_id: Option<String>, pub data: Value }
impl Telemetry { pub fn new(kind: &str, source_id: Option<&str>, data: Value) -> Self { Self { kind: kind.into(), source_id: source_id.map(str::to_owned), data } } }

/// Engine adapters must report actual capabilities and effective settings, not
/// requested ones. `sync` must enforce the supplied generation/epoch and bound
/// its wait by timeout; returning Ok means the requested state is ready.
/// `render` appends exactly frames*2 actual final samples in L/R order.
/// `reset` discards all previous mixer/worker/DSP state; no silent fallback.
pub trait Adapter {
    fn engine(&self) -> &str;
    fn capabilities(&self) -> &[&str];
    fn effective_settings(&self) -> Value;
    fn prepare(&mut self, scene: &Scene, config: &RunConfig) -> Result<()>;
    fn reset(&mut self, generation: u64, seed: u64) -> Result<()>;
    fn submit(&mut self, state: &FrameState) -> Result<()>;
    fn event(&mut self, event: &Event, state: &FrameState) -> Result<()>;
    fn sync(&mut self, state: &FrameState, timeout: Duration) -> Result<()>;
    fn render(&mut self, frames: usize, pcm: &mut Vec<f32>) -> Result<()>;
    fn telemetry(&self, _state: &FrameState) -> Vec<Telemetry> { Vec::new() }
    /// Fixed event quantum in frames. 1 means exact split; a larger value
    /// rounds events UP, never backdates. Duration-end cleanup remains exact.
    fn event_quantum(&self) -> u64 { 1 }
    fn pull_quantum(&self) -> u64 { BLOCK }
    /// Native transport may be coarser than host event scheduling.
    fn measured_event_quantization(&self) -> u64 { self.event_quantum()-1 }
    /// Raw worker envelopes retain worker sample and epoch rather than the drain time.
    fn drain_worker_rows(&mut self) -> Result<Vec<Value>> { Ok(Vec::new()) }
    /// Complete worker teardown before publishing a successful final capture.
    fn finish(&mut self) -> Result<Value> { Ok(json!({})) }
}
fn validate_options(value:&Value, allowed:&[&str])->Result<()> {
    let settings=value.as_object().ok_or_else(||BenchError::failed("settings must be an object"))?;
    for name in settings.keys() {if !allowed.contains(&name.as_str()){return Err(BenchError::unsupported(format!("setting {name} not implemented for adapter")));}}
    Ok(())
}
/// AUDIOBENCH realism tuning: `{"tuning":{cvar:value}}` in the run settings
/// sets the same audio knobs the console cvars set, by cvar name. Steam and
/// Vercidium knobs are process statics (one run per process); EchoField knobs
/// go into the run's EchoSettings. Unknown names are refused, never ignored.
pub(crate) fn apply_tuning(settings:&Value, mut echo:Option<&mut crate::EchoSettings>, steam_allowed:bool)->Result<Value> {
    let Some(tuning)=settings.get("tuning") else { return Ok(json!({})); };
    let tuning=tuning.as_object().ok_or_else(||BenchError::failed("tuning must be an object"))?;
    let num=|name:&str,v:&Value|v.as_f64().filter(|n|n.is_finite()).map(|n|n as f32).ok_or_else(||BenchError::failed(format!("tuning {name} must be a number")));
    let flag=|name:&str,v:&Value|v.as_bool().or_else(||v.as_f64().map(|n|n!=0.0)).ok_or_else(||BenchError::failed(format!("tuning {name} must be boolean")));
    for (name,v) in tuning {
        let key=name.to_ascii_lowercase();
        match (key.as_str(), echo.as_deref_mut()) {
            ("s_echofieldwallloss",Some(e))=>e.wall_loss_db=num(name,v)?.clamp(0.0,60.0),
            ("s_echofieldwallmodel",Some(e))=>e.wall_per_crossing=flag(name,v)?,
            ("s_echofielddirectreverb",Some(e))=>e.per_source_dr=flag(name,v)?,
            ("s_echofieldearlyreflections",Some(e))=>e.reflection_intensity=num(name,v)?.clamp(0.0,1.0),
            ("s_echofieldearlyreflectionpaths",Some(e))=>e.early_reflection_paths=(num(name,v)? as u32).min(crate::EchoSettings::MAX_EARLY_REFLECTION_PATHS),
            ("s_echofieldrays",Some(e))=>e.rays=(num(name,v)? as u32).clamp(8,512),
            ("s_echofieldsourcebounces",Some(e))=>e.source_bounces=(num(name,v)? as u32).clamp(1,crate::EchoSettings::MAX_SOURCE_BOUNCES),
            ("s_echofieldairabsorption",Some(e))=>e.air_absorption=flag(name,v)?,
            ("s_echofieldsealedsends",Some(e))=>e.sealed_sends=flag(name,v)?,
            ("s_acousticreverblevel",_)=>crate::eal_worker::set_acoustic_reverb_level(num(name,v)?),
            ("s_vercidiumreferenceabsorption",_)=>crate::eal_worker::set_vercidium_reference_absorption(flag(name,v)?),
            ("s_acousticsharedmaterials",_)=>crate::eal_worker::set_shared_acoustic_materials(flag(name,v)?),
            ("s_vercidiumwallloss",_)=>crate::eal_worker::set_vercidium_wall_loss(num(name,v)?),
            ("s_vercidiumpermeationcap",_)=>crate::eal_worker::set_vercidium_permeation_cap(num(name,v)?),
            ("s_vercidiumstrongerobstruction",_)=>crate::eal_worker::set_vercidium_stronger_obstruction(flag(name,v)?),
            ("s_vercidiumsourcereverbrays",_)=>crate::eal_worker::set_vercidium_source_rays(num(name,v)? as i32),
            ("s_vercidiumsourcereverbbounces",_)=>crate::eal_worker::set_vercidium_source_bounces(num(name,v)? as i32),
            ("s_vercidiumlistenerreverbrays",_)=>crate::eal_worker::set_vercidium_listener_rays(num(name,v)? as i32),
            ("s_vercidiumlistenerreverbbounces",_)=>crate::eal_worker::set_vercidium_listener_bounces(num(name,v)? as i32),
            ("s_steamaudioreverbseconds",_) if steam_allowed=>super::steam_room::set_reverb_seconds(num(name,v)?),
            ("s_steamaudioreverb",_) if steam_allowed=>super::steam_room::set_reverb_gain(num(name,v)?),
            ("s_steamaudiorays",_) if steam_allowed=>super::steam_room::set_rays(num(name,v)? as u32),
            ("s_steamaudiobounces",_) if steam_allowed=>super::steam_room::set_bounces(num(name,v)? as u32),
            ("s_steamaudiopaths",_) if steam_allowed=>super::steam_room::set_paths(flag(name,v)?),
            ("s_steamaudiopathloss",_) if steam_allowed=>super::steam_room::set_path_loss(flag(name,v)?),
            ("s_steamaudioreflections",_) if steam_allowed=>super::steam_room::set_reflections(flag(name,v)?),
            _=>return Err(BenchError::unsupported(format!("tuning {name} not available for this engine"))),
        }
    }
    Ok(Value::Object(tuning.clone()))
}
fn required_str<'a>(v: &'a Value, key: &str) -> Result<&'a str> { v[key].as_str().filter(|s| !s.is_empty()).ok_or_else(|| BenchError::failed(format!("missing/invalid {key}"))) }
fn integer(v: &Value, key: &str) -> Result<u64> { v[key].as_u64().ok_or_else(|| BenchError::failed(format!("missing/invalid {key}"))) }
fn number(v: &Value, key: &str) -> Result<f32> { v[key].as_f64().map(|n| n as f32).filter(|n| n.is_finite()).ok_or_else(|| BenchError::failed(format!("missing/invalid {key}"))) }
fn array<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>> { v[key].as_array().ok_or_else(|| BenchError::failed(format!("missing/invalid {key}"))) }
fn vector(v: &Value, key: &str, default: Option<[f32;3]>) -> Result<[f32;3]> {
    if v.get(key).is_none() { return default.ok_or_else(|| BenchError::failed(format!("missing {key}"))); }
    let a = array(v,key)?; if a.len()!=3 { return Err(BenchError::failed(format!("invalid {key}"))); }
    let mut out=[0.;3]; for (i,x) in a.iter().enumerate() { out[i]=x.as_f64().map(|x| x as f32).filter(|x| x.is_finite()).ok_or_else(|| BenchError::failed(format!("invalid {key}")))?; } Ok(out)
}
fn dot(a:[f32;3], b:[f32;3])->f32 { (0..3).map(|i|a[i]*b[i]).sum() }
fn norm(a:[f32;3])->Result<[f32;3]> { let n=dot(a,a).sqrt(); if !n.is_finite() || n<1e-6 { return Err(BenchError::failed("degenerate orientation")); } Ok(a.map(|x|x/n)) }
fn axes(f:[f32;3], u:[f32;3])->Result<([f32;3],[f32;3])> { let f=norm(f)?; let d=dot(f,u); Ok((f,norm(std::array::from_fn(|i|u[i]-d*f[i]))?)) }
fn lerp(a:[f32;3],b:[f32;3],t:f32)->[f32;3] { std::array::from_fn(|i| a[i]+(b[i]-a[i])*t) }
fn cross(a:[f32;3],b:[f32;3])->[f32;3] { [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]] }
impl Track {
    fn at(&self, sample:u64)->Result<Pose> {
        let i=self.keys.partition_point(|k|k.sample<=sample).saturating_sub(1);
        let a=&self.keys[i]; let mut p=a.pose.clone(); p.discontinuity &= a.sample==sample;
        if let Some(b)=self.keys.get(i+1).filter(|b|!b.pose.discontinuity) {
            let span=b.sample-a.sample; let t=(sample-a.sample) as f32/span as f32;
            p.pos=lerp(a.pose.pos,b.pose.pos,t);
            (p.forward,p.up)=axes(lerp(a.pose.forward,b.pose.forward,t),lerp(a.pose.up,b.pose.up,t))?;
            p.vel=if a.explicit_vel { if b.explicit_vel {lerp(a.pose.vel,b.pose.vel,t)} else {a.pose.vel} } else { std::array::from_fn(|i|(b.pose.pos[i]-a.pose.pos[i])*RATE as f32/span as f32) };
        } else if !a.explicit_vel { p.vel=[0.;3]; }
        Ok(p)
    }
}
impl Scene {
    /// Load the signal bytes used by the adapters, including pinned lab WAVs.
    pub fn read_replay(path: &Path) -> Result<Self> {
        let mut scene = Self::read(path)?;
        load_pinned_signals(&mut scene, path)?;
        Ok(scene)
    }
    pub fn read(path:&Path)->Result<Self> { Self::parse(serde_json::from_slice(&fs::read(path)?)?) }
    pub fn parse(raw:Value)->Result<Self> {
        if integer(&raw,"schema_version")?!=1 || integer(&raw,"sample_rate")?!=RATE as u64 || integer(&raw,"block_frames")?!=BLOCK { return Err(BenchError::unsupported("requires schema 1, 48000 Hz, 480-frame blocks")); }
        let id=required_str(&raw,"scene_id")?.to_owned(); let duration=integer(&raw,"duration_samples")?;
        if duration==0 || duration>(u32::MAX as u64-48)/8 { return Err(BenchError::failed("duration outside float RIFF range")); }
        let units_per_meter=number(&raw,"units_per_meter")?; if units_per_meter<=0. { return Err(BenchError::failed("units_per_meter must be positive")); }
        let seed=integer(&raw,"seed")?;
        let mut tracks=Vec::new();
        for t in array(&raw,"tracks")? {
            let id=required_str(t,"id")?.to_owned(); let kind=required_str(t,"kind")?.to_owned();
            if tracks.iter().any(|t:&Track|t.id==id) {return Err(BenchError::failed("duplicate track id"));}
            let mut keys=Vec::new();
            for k in array(t,"keys")? {
                let sample=integer(k,"sample")?;
                if sample>duration || keys.last().is_some_and(|p:&Key|p.sample>=sample) || (keys.is_empty() && sample!=0) { return Err(BenchError::failed("track keys must start at zero and increase through duration")); }
                let (forward,up)=axes(vector(k,"forward",Some([1.,0.,0.]))?,vector(k,"up",Some([0.,0.,1.]))?)?;
                let vel_key=if k.get("vel_gu_s").is_some(){"vel_gu_s"}else{"velocity"};
                let pose=Pose{pos:vector(k,"pos",None)?,vel:vector(k,vel_key,Some([0.;3]))?,forward,up,discontinuity:k["discontinuity"].as_bool().unwrap_or(false)};
                keys.push(Key{sample,pose,explicit_vel:k.get(vel_key).is_some()});
            }
            if keys.is_empty(){return Err(BenchError::failed("empty track"));} tracks.push(Track{id,kind,keys});
        }
        let mut signals=BTreeMap::new();
        let mut signal_ids=std::collections::BTreeSet::new();
        if let Some(defs)=raw.get("signals") {
            for s in defs.as_array().ok_or_else(||BenchError::failed("signals must be array"))? {
                let id=required_str(s,"id")?.to_owned();
                if !signal_ids.insert(id.clone()){return Err(BenchError::failed("duplicate signal id"));}
                if required_str(s,"kind")?=="asset" { continue; }
                signals.insert(id,generate_signal(s,seed)?);
            }
        }
        let mut events=Vec::new();
        for e in array(&raw,"events")? {
            let sample=integer(e,"sample")?; let ty=required_str(e,"type")?;
            if sample>duration || (sample==duration && !matches!(ty,"stop_sound"|"marker")) {return Err(BenchError::failed("event outside measurement (only stop/marker at end)"));}
            events.push(Event{sample,payload:e.clone()});
        }
        events.sort_by_key(|e|e.sample); // stable, equal-time array order
        Ok(Self{raw,id,duration,units_per_meter,seed,tracks,events,signals})
    }
    pub fn track_id(&self,kind:&str)->Option<&str>{self.tracks.iter().find(|t|t.kind==kind).map(|t|t.id.as_str())}
    pub fn track_ids<'a>(&'a self,kind:&'a str)->impl Iterator<Item=&'a str> + 'a{self.tracks.iter().filter(move |t|t.kind==kind).map(|t|t.id.as_str())}
    pub fn state(&self,sample:u64,generation:u64,epoch:u64)->Result<FrameState>{
        let mut poses=BTreeMap::new(); for t in &self.tracks{poses.insert(t.id.clone(),t.at(sample)?);} Ok(FrameState{sample,poses,generation,epoch})
    }
}
/// Load exact fixture PCM rather than independently generating rounded samples.
fn load_pinned_signals(scene: &mut Scene, path: &Path) -> Result<Value> {
    let mut hashes = serde_json::Map::new();
    if let Some(rel) = scene.raw.pointer("/extensions/lab/signal_manifest").and_then(Value::as_str) {
        let manifest_path = path.parent().unwrap_or(Path::new(".")).join(rel);
        let bytes = fs::read(&manifest_path)?;
        let manifest: Value = serde_json::from_slice(&bytes)?;
        if manifest["schema_version"] != 1 || manifest["sample_rate"] != RATE || manifest["format"] != "mono PCM16 little-endian" {
            return Err(BenchError::failed("invalid pinned signal manifest"));
        }
        hashes.insert("manifest_sha256".into(), json!(format!("{:x}", Sha256::digest(&bytes))));
        for (id, pcm) in &mut scene.signals {
            let mut rows = array(&manifest, "signals")?.iter().filter(|r| r["id"].as_str() == Some(id.as_str()));
            let row = rows.next().ok_or_else(|| BenchError::failed(format!("signal {id} missing from manifest")))?;
            if rows.next().is_some() { return Err(BenchError::failed("duplicate pinned signal")); }
            let name = required_str(row,"file")?;
            if Path::new(name).file_name().and_then(|s|s.to_str()) != Some(name) { return Err(BenchError::failed("signal filename must be a basename")); }
            let wav = fs::read(manifest_path.parent().unwrap_or(Path::new(".")).join(name))?;
            let wav_hash = format!("{:x}", Sha256::digest(&wav));
            if row["sha256"].as_str() != Some(wav_hash.as_str()) || wav.len() != 44 + pcm.len()*2 ||
                &wav[..4] != b"RIFF" || &wav[8..16] != b"WAVEfmt " || &wav[36..40] != b"data" ||
                u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize != wav.len()-8 ||
                u32::from_le_bytes(wav[16..20].try_into().unwrap()) != 16 ||
                &wav[20..24] != [1,0,1,0] || u32::from_le_bytes(wav[24..28].try_into().unwrap()) != RATE ||
                &wav[32..36] != [2,0,16,0] || u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize != pcm.len()*2 {
                return Err(BenchError::failed(format!("invalid pinned WAV {id}")));
            }
            let pcm_hash = format!("{:x}", Sha256::digest(&wav[44..]));
            if row["pcm_sha256"].as_str() != Some(pcm_hash.as_str()) { return Err(BenchError::failed("pinned PCM hash mismatch")); }
            *pcm = wav[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0],b[1]]) as f32 / 32768.).collect::<Vec<_>>().into();
            hashes.insert(id.clone(),json!({"wav_sha256":wav_hash,"pcm16_sha256":pcm_hash}));
        }
    }
    for (id,pcm) in &scene.signals {
        let mut h=Sha256::new(); for x in pcm.iter() {h.update(x.to_le_bytes());}
        let entry=hashes.entry(id.clone()).or_insert_with(||json!({}));
        entry["injected_f32le_sha256"]=json!(format!("{:x}",h.finalize()));
    }
    Ok(Value::Object(hashes))
}
/// Canonical generated PCM; share these bytes with all adapters. Noise uses
/// xorshift64 (zero seed mapped to 1), high 24 bits mapped to [-1,1).
fn generate_signal(s:&Value,seed:u64)->Result<Arc<[f32]>> {
    let kind=required_str(s,"kind")?;
    if kind=="asset" {return Err(BenchError::unsupported("asset signal resolver not wired"));}
    let n=integer(s,"duration_samples")?; if n==0 || n>8_388_608 {return Err(BenchError::failed("signal length outside 1..8388608"));}
    let amp=number(s,"peak_amplitude")?; if !(0.0..=1.0).contains(&amp){return Err(BenchError::failed("peak_amplitude outside [0,1]"));}
    let freq=|key:&str|->Result<f64>{let f=number(s,key)?;if f<=0.||f>=RATE as f32/2.{return Err(BenchError::failed("frequency outside (0, Nyquist)"));}Ok(f as f64)};
    let mut rng=s["seed"].as_u64().unwrap_or(seed).max(1);
    let impulse_sample=s["impulse_sample"].as_u64().unwrap_or(0);
    if kind=="impulse" && impulse_sample>=n{return Err(BenchError::failed("impulse_sample outside signal"));}
    let mut pcm=Vec::with_capacity(n as usize);
    let (f0,f1)=match kind {"sine"=>{let f=freq("frequency_hz")?;(f,f)},"sweep"=>(freq("start_frequency_hz")?,freq("end_frequency_hz")?),"impulse"|"noise"=>(0.,0.),_=>return Err(BenchError::unsupported(format!("signal kind {kind}")))};
    for i in 0..n {let t=i as f64/RATE as f64; let x=match kind {"impulse"=>if i==impulse_sample{1.}else{0.},"noise"=>{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17; ((rng>>40) as f32/8_388_608.)-1.},_=> (std::f64::consts::TAU*(f0*t+0.5*(f1-f0)*t*t/(n as f64/RATE as f64))).sin() as f32}; pcm.push(x*amp);}
    Ok(pcm.into())
}

/// Streaming IEEE float WAV writer. No normalization, clipping or resampling.
/// A partially written file is never published as output.wav by the host.
pub struct FloatWav { out: BufWriter<File>, expected: u64, written: u64 }
impl FloatWav {
    pub fn create(path:&Path, frames:u64)->Result<Self> {
        if frames>(u32::MAX as u64-48)/8 {return Err(BenchError::failed("WAV too large for RIFF"));}
        let mut out=BufWriter::new(OpenOptions::new().write(true).create_new(true).open(path)?);
        super::write_float_wav_header(&mut out,RATE,frames as u32)?;
        Ok(Self{out,expected:frames,written:0})
    }
    pub fn append(&mut self, pcm:&[f32])->Result<()> {
        if pcm.len()%2!=0 || self.written+pcm.len() as u64/2>self.expected || pcm.iter().any(|s|!s.is_finite()) {return Err(BenchError::failed("invalid stereo PCM/count"));}
        for x in pcm{self.out.write_all(&x.to_le_bytes())?;}self.written+=pcm.len() as u64/2;Ok(())
    }
    pub fn finish(mut self)->Result<()> {if self.written!=self.expected{return Err(BenchError::failed("short WAV"));}self.out.flush()?;Ok(())}
}
fn write_json(path:&Path,value:&Value)->Result<()> {let mut f=BufWriter::new(File::create(path)?);serde_json::to_writer_pretty(&mut f,value)?;f.write_all(b"\n")?;f.flush()?;Ok(())}
fn log(out:&mut impl Write, engine:&str, state:&FrameState, t:Telemetry)->Result<()> {
    let mut v=json!({"schema_version":1,"engine":engine,"sample":state.sample,"kind":t.kind,"generation":state.generation,"epoch":state.epoch,"data":t.data});
    if let Some(id)=t.source_id{v["source_id"]=json!(id);}serde_json::to_writer(&mut *out,&v)?;out.write_all(b"\n")?;Ok(())
}
fn check_caps(adapter:&impl Adapter,scene:&Scene,realtime:bool)->Result<()> {
    if !adapter.capabilities().contains(&"direct_pcm") || !adapter.capabilities().iter().any(|c| matches!(*c,"offline_deterministic"|"offline_pull") || (realtime && *c=="realtime_paced")) { return Err(BenchError::unsupported("adapter has no final PCM offline pull")); }
    // Expectations are analyzer-level requirements, not a reason to skip an
    // otherwise valid direct run. Event-specific missing capabilities fail in adapter.event.
    let _=scene;Ok(())
}
fn schedule(scene:&Scene,quantum:u64)->Result<Vec<(u64,&Event)>> {
    if quantum==0 || quantum>BLOCK || BLOCK%quantum!=0{return Err(BenchError::unsupported("event quantum must divide 480"));}
    let mut scheduled=Vec::with_capacity(scene.events.len());
    for e in &scene.events {
        let actual=(e.sample.div_ceil(quantum)*quantum).min(scene.duration);
        if e.sample<scene.duration && actual==scene.duration {return Err(BenchError::unsupported("event quantum moves measurement event to duration-end cleanup"));}
        scheduled.push((actual,e));
    }
    Ok(scheduled)
}
/// Creates a unique run directory (existing paths are errors). A failed or
/// unsupported run gets status.json; incomplete PCM remains output.wav.partial.
/// The seed override is applied before generated PCM is constructed.
pub fn run_offline(path:&Path,out:&Path,config:&RunConfig,adapter:&mut impl Adapter)->Result<()> {
    fs::create_dir(out)?;
    let result:Result<()>=(|| {
        // Preserve requested configuration even if parsing/preparation fails.
        write_json(&out.join("manifest.json"),&json!({"schema_version":1,"run_id":config.run_id,"baseline":config.baseline,"scene_id":"unknown","engine":config.engine,"mode":if config.realtime {"realtime"} else {"offline"},"data_requested":config.data,"data_effective":"unknown","requested_cvars":config.requested_cvars,"effective_cvars":"unknown","capabilities":[],"capture_point":"not_applicable","output_channel_order":["L","R"],"sample_rate":RATE,"block_frames":BLOCK,"hashes":config.hashes,"status":"running"}))?;
        let mut raw:Value=serde_json::from_slice(&fs::read(path)?)?;
        if let Some(seed)=config.seed{raw["seed"]=json!(seed);}
        let mut scene=Scene::parse(raw)?;
        let manifest=out.join("manifest.json");let mut v:Value=serde_json::from_slice(&fs::read(&manifest)?)?;v["scene_id"]=json!(scene.id);v["seed"]=json!(scene.seed);v["duration_samples"]=json!(scene.duration);v["units_per_meter"]=scene.raw["units_per_meter"].clone();v["requested_semantic_config"]=scene.raw["extensions"]["lab"]["requested_config"].clone();write_json(&manifest,&v)?;
        let signal_hashes=load_pinned_signals(&mut scene,path)?;
        let mut actual=config.clone(); actual.hashes["signals"]=signal_hashes;
        run_scene(&scene,out,&actual,adapter)
    })();
    let status=match &result{Ok(())=>json!({"schema_version":1,"status":"ok","reason":null}),Err(e)=>json!({"schema_version":1,"status":e.status,"reason":e.reason})};
    if let Err(error)=&result {
        let manifest=out.join("manifest.json");
        if let Ok(bytes)=fs::read(&manifest) { if let Ok(mut v)=serde_json::from_slice::<Value>(&bytes) { v["status"]=json!(error.status); v["reason"]=json!(error.reason); let _=write_json(&manifest,&v); } }
    }
    write_json(&out.join("status.json"),&status)?;
    result
}
fn drain_worker(adapter:&mut impl Adapter,log_file:&mut impl Write,perf:&mut impl Write)->Result<()> {
    for row in adapter.drain_worker_rows()? {
            // Native worker timing is sampled once per worker block on its own clock.
            if row["kind"]=="performance" {
                let d=&row["data"];
                if let (Some(t),Some(w))=(row["sample"].as_u64(),d["worker_wall_us"].as_u64()) {
                    writeln!(perf,"{t},measurement,,{},{},,,{},{},,,,,,{}",d["worker_cpu_us"].as_u64().map(|n|n.to_string()).unwrap_or_default(),w,d["underruns"].as_u64().map(|n|n.to_string()).unwrap_or_default(),d["voice_count"].as_u64().map(|n|n.to_string()).unwrap_or_default(),d["worker_thread_cycles"].as_u64().map(|n|n.to_string()).unwrap_or_default())?;
                }
            }
            serde_json::to_writer(&mut *log_file,&row)?;log_file.write_all(b"\n")?;
        }
    Ok(())
}
fn run_scene(scene:&Scene,out:&Path,config:&RunConfig,adapter:&mut impl Adapter)->Result<()> {
    if adapter.engine()!=config.engine{return Err(BenchError::unsupported("requested engine does not match adapter"));}
    let mut log_file=BufWriter::new(File::create(out.join("telemetry.jsonl"))?);
    let mut perf=BufWriter::new(File::create(out.join("performance.csv"))?);
    writeln!(perf,"sample,phase,source_count,worker_cpu_us,worker_wall_us,mixer_cpu_us,result_age_ms,underruns,voice_count,ray_count,mixer_wall_us,sync_wall_us,deadline_late_us,mixer_thread_cycles,worker_thread_cycles")?;
    let prep=Instant::now();adapter.prepare(scene,config)?;
    check_caps(adapter,scene,config.realtime)?;
    let quantum=adapter.event_quantum();let events=schedule(scene,quantum)?;
    static GENERATION: std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
    let mut generation=GENERATION.fetch_add(2,std::sync::atomic::Ordering::Relaxed);adapter.reset(generation,scene.seed)?;
    let mut scratch=Vec::with_capacity(BLOCK as usize*2);
    if config.warmup_frames>0 {
        let mut remaining=config.warmup_frames;let mut epoch=0;
        while remaining>0 {let frames=remaining.min(BLOCK) as usize;let mut state=scene.state(0,generation,epoch)?;state.sample=config.warmup_frames-remaining;adapter.submit(&state)?;adapter.sync(&state,config.sync_timeout)?;scratch.clear();adapter.render(frames,&mut scratch)?;if scratch.len()!=frames*2{return Err(BenchError::failed("short warmup pull"));}remaining-=frames as u64;epoch+=1;}
        generation+=1;adapter.reset(generation,scene.seed)?;
    }
    // Preparation wall time is not mislabeled as worker/mixer CPU time.
    writeln!(perf,"0,preparation,,,,,,,,,,,,,")?;
    let settings=adapter.effective_settings();
    let mut hashes=json!({"scene":"unknown","signals":"unknown","bsp":"not_applicable","eal":"not_applicable","binary":"unknown"});
    if let Some(provided)=config.hashes.as_object(){for (key,value) in provided{hashes[key.as_str()]=value.clone();}}
    write_json(&out.join("manifest.json"),&json!({
        "schema_version":1,"run_id":config.run_id,"scene_id":scene.id,"baseline":config.baseline,"engine":config.engine,
        "requested_cvars":config.requested_cvars,"requested_semantic_config":scene.raw["extensions"]["lab"]["requested_config"],"effective_cvars":settings,"effective_settings":settings,"data_requested":config.data,"data_effective":settings.get("data_effective").cloned().unwrap_or(json!("unknown")),
        "enabled_optional_effects":settings.get("enabled_optional_effects").cloned().unwrap_or(json!("unknown")),
        "capabilities":adapter.capabilities(),"mode":if config.realtime {"realtime"} else {"offline"},"seed":scene.seed,"sample_rate":RATE,"block_frames":BLOCK,"units_per_meter":scene.raw["units_per_meter"],
        "hashes":hashes,"host":{"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"cpu":"unknown"},
        "hrtf":settings.get("hrtf").cloned().unwrap_or(json!("unknown")),"distance_model":settings.get("distance_model").cloned().unwrap_or(json!("unknown")),"speed_of_sound":settings.get("speed_of_sound").cloned().unwrap_or(json!("unknown")),
        "warm_cold_cache_state":if config.warmup_frames>0{"silent_warmup_then_reset"}else{"cold_reset"},"warmup_frames":config.warmup_frames,"prepare_wall_us":prep.elapsed().as_micros() as u64,
        "channel_order":["L","R"],"capture_dropped_frames":0,"telemetry_dropped_records":0,"capture":{"timeline_start_frame":0,"tail_samples":0},"calibration":{"event_quantization_samples":adapter.measured_event_quantization()},"cache_state":"not_applicable","output_channel_order":["L","R"],"capture_point":settings.get("capture_point").cloned().unwrap_or(json!("unknown")),"start_settle_policy":"sample zero after reset; scene case settle windows preserved", "event_quantum_frames":quantum,"capture_offset_frames":settings.get("capture_offset_frames").cloned().unwrap_or(json!("unknown")),"duration_samples":scene.duration,"status":"running"
    }))?;
    let tmp=out.join("output.wav.partial");let mut wav=FloatWav::create(&tmp,scene.duration)?;
    let mut sample=0;let mut epoch=0;let mut event_index=0;
    let start_clock=Instant::now();
    let mut deadline_misses=0u64;
    let pull_quantum=adapter.pull_quantum();
    if pull_quantum==0 || pull_quantum>BLOCK {return Err(BenchError::failed("invalid pull quantum"));}
    loop {
        if config.realtime {
            let deadline=start_clock+Duration::from_secs_f64(sample as f64/RATE as f64);
            if let Some(wait)=deadline.checked_duration_since(Instant::now()) {std::thread::sleep(wait);}
        }
        let state=scene.state(sample,generation,epoch)?;
        adapter.submit(&state)?;
        for (id,pose) in &state.poses {
            let track_kind=scene.tracks.iter().find(|t|t.id==*id).map(|t|t.kind.as_str()).unwrap_or("unknown");
            let kind=if track_kind=="source"{"source"}else{"listener"};
            log(&mut log_file,&config.engine,&state,Telemetry::new(kind,Some(id),json!({"pos_gu":pose.pos,"vel_gu_s":pose.vel,"forward":pose.forward,"up":pose.up,"discontinuity":pose.discontinuity,"stage":"commanded_pose","track_kind":track_kind})))?;
        }
        while let Some((actual,event))=events.get(event_index).filter(|(actual,_)|*actual==sample) {
            let ty=required_str(&event.payload,"type")?;
            if ty!="marker" {adapter.event(event,&state)?;}
            log(&mut log_file,&config.engine,&state,Telemetry::new(if ty=="marker"{"marker"}else{"event"},event.payload["source_id"].as_str(),json!({"requested_sample":event.sample,"applied_sample":actual,"quantization_frames":*actual-event.sample,"event":event.payload})))?;
            event_index+=1;
        }
        if sample==scene.duration {break;}
        let sync_start=Instant::now();adapter.sync(&state,config.sync_timeout)?;let sync_us=sync_start.elapsed().as_micros() as u64;
        let next_block=(sample/pull_quantum+1)*pull_quantum;
        let next_event=events.get(event_index).map_or(scene.duration,|(s,_)|*s);
        // Split at pose discontinuities too; an adapter with coarser blocks
        // must reject unsupported nonaligned discontinuities rather than lie.
        let next_jump=scene.tracks.iter().flat_map(|t|t.keys.iter()).filter(|k|k.pose.discontinuity && k.sample>sample).map(|k|k.sample).min().unwrap_or(scene.duration);
        let next=scene.duration.min(next_block).min(next_event).min(next_jump);
        if next<scene.duration && next%quantum!=0{return Err(BenchError::unsupported("nonaligned pose discontinuity for adapter"));}
        let frames=(next-sample) as usize;
        if frames==0{return Err(BenchError::failed("clock did not advance"));}
        scratch.clear();let cycle_start=thread_cycles();let start=Instant::now();adapter.render(frames,&mut scratch)?;let wall_us=start.elapsed().as_micros() as u64;let mixer_cycles=cycle_delta(cycle_start);
        if scratch.len()!=frames*2{return Err(BenchError::failed("adapter returned wrong stereo frame count"));}
        wav.append(&scratch)?;
        let telemetry=adapter.telemetry(&state);
        let observed=telemetry.iter().filter_map(|t|t.data["voice_active"].as_bool()).collect::<Vec<_>>();
        let source_count=if observed.is_empty(){String::new()}else{observed.iter().filter(|&&v|v).count().to_string()};
        for t in telemetry{log(&mut log_file,&config.engine,&state,t)?;}
        drain_worker(adapter,&mut log_file,&mut perf)?;
        let peak=scratch.iter().fold(0f32,|p,x|p.max(x.abs()));let rms=(scratch.iter().map(|&x|(x as f64).powi(2)).sum::<f64>()/scratch.len() as f64).sqrt();
        log(&mut log_file,&config.engine,&state,Telemetry::new("playback",None,json!({"frames":frames,"peak_linear":peak,"rms_linear":rms,"stage":"final_pcm"})))?;
        let late=if config.realtime {
            let end=start_clock+Duration::from_secs_f64(next as f64/RATE as f64);
            let us=Instant::now().saturating_duration_since(end).as_micros() as u64;
            if us>0 {deadline_misses+=1;} Some(us)
        } else {None};
        log(&mut log_file,&config.engine,&state,Telemetry::new("performance",None,json!({"sync_wall_us":sync_us,"mixer_wall_us":wall_us,"mixer_cpu_us":null,"mixer_thread_cycles":mixer_cycles,"frames":frames,"deadline_late_us":late})))?;
        // Wall-clock durations are not CPU times. Native worker counters have their own rows.
        writeln!(perf,"{sample},measurement,{source_count},,,,,,{source_count},,{wall_us},{sync_us},{},{},",late.map(|v|v.to_string()).unwrap_or_default(),mixer_cycles.map(|v|v.to_string()).unwrap_or_default())?;
        sample=next;epoch+=1;
    }
    let completion=adapter.finish()?;
    drain_worker(adapter,&mut log_file,&mut perf)?;
    wav.finish()?;log_file.flush()?;perf.flush()?;
    // Finish metadata before publishing the WAV. status.json is authoritative.
    let manifest_path=out.join("manifest.json");let mut manifest:Value=serde_json::from_slice(&fs::read(&manifest_path)?)?;manifest["status"]=json!("ok");
    manifest["thread_timing"] = json!({"method":"QueryThreadCycleTime","unit":"cycles","scope":"instrumented owner thread only; no CPU-time conversion","platform_supported":cfg!(windows)});
    manifest["host_deadline_misses"]=json!(deadline_misses);
    manifest["host_elapsed_wall_us"]=json!(start_clock.elapsed().as_micros() as u64);
    manifest["realtime_transport"]=json!(if config.realtime {"paced headless software mixer, not device callback"} else {"not_applicable"});
    if let Some(fields)=completion.as_object(){for (key,value) in fields {manifest[key.as_str()]=value.clone();}}
    write_json(&manifest_path,&manifest)?;
    fs::rename(tmp,out.join("output.wav"))?;Ok(())
}

/// Public gameplay source seam for other adapters. Call only on the owner
/// thread with reserved, unique entity IDs (not the listener or test sentinel).
/// This uses the actual one-shot/loop source construction and retirement path.
impl AudioBackend {
    pub fn bench_register_mono(pcm: &[f32]) -> Result<Arc<RegisteredSound>> {
        if pcm.is_empty() || pcm.iter().any(|x|!x.is_finite()) {return Err(BenchError::failed("invalid mono PCM"));}
        Ok(Arc::new(RegisteredSound::from_mono(pcm.to_vec(),RATE).ok_or_else(||BenchError::failed("invalid mono PCM"))?))
    }
    pub fn bench_start_voice(&mut self, request:SoundRequest, sound:Arc<RegisteredSound>, gain:f32, looping:bool) -> Result<()> {
        if !(0.0..=1.0).contains(&gain) {return Err(BenchError::failed("gain outside [0,1]"));}
        let entity=request.entity;
        self.mute(entity,-1);
        self.play_with_loop(request,sound,gain,looping.then_some(0));
        if !self.voices.iter().any(|v|v.request.entity==entity && !v.player.empty()) {return Err(BenchError::failed("source rejected by mixer"));}
        Ok(())
    }
    pub fn bench_set_voice_gain(&mut self, entity:u16, gain:f32) -> Result<()> {
        if !(0.0..=1.0).contains(&gain){return Err(BenchError::failed("gain outside [0,1]"));}
        for voice in &mut self.voices {if voice.request.entity==entity{voice.volume=gain;}}
        self.refresh_voice_gains();Ok(())
    }
    pub fn bench_reset_doppler_history(&mut self) {self.steam_doppler.clear();self.steam_doppler_listener=None;}
    pub fn bench_mixer_frames(&self)->u64 {self.mixer.frames()}
}

/// Asset-free adapter exercising the exact normal generated-SFX mixer path.
/// Deliberately refuses non-Vanilla routes, map/EAL data and physical
/// global settings that would invalidate this deterministic direct calibration.
#[derive(Default)]
pub struct VanillaAdapter {
    backend:Option<AudioBackend>, output:Option<OfflineOutput>, signals:BTreeMap<String,Arc<RegisteredSound>>,
    entities:BTreeMap<String,u16>, listener_id:String, player_id:Option<String>, present:BTreeMap<String,bool>, gains:BTreeMap<String,f32>,
    generation:u64, epoch:Option<u64>, clock:u64, units_per_meter:f32,
    physical:bool, mapped_reference:bool, previous_physical:Option<bool>,
}
impl VanillaAdapter {
    pub fn mapped_reference() -> Self {let mut adapter=Self::default();adapter.mapped_reference=true;adapter}
    fn prepare_sources(&mut self, scene:&Scene)->Result<()> {
        self.listener_id=scene.track_id("listener").ok_or_else(||BenchError::failed("missing listener track"))?.to_owned();
        self.player_id=scene.track_id("player").map(str::to_owned);self.units_per_meter=scene.units_per_meter;
        self.entities.clear();for (i,id) in scene.track_ids("source").enumerate(){if i>=super::MAX_VOICES{return Err(BenchError::unsupported("Vanilla fixture exceeds one-shot pool"));}self.entities.insert(id.to_owned(),(i+1) as u16);}
        self.signals.clear();for (id,pcm) in &scene.signals{self.signals.insert(id.clone(),AudioBackend::bench_register_mono(pcm)?);}Ok(())
    }
    fn backend(&mut self)->Result<&mut AudioBackend>{self.backend.as_mut().ok_or_else(||BenchError::failed("adapter not reset"))}
    fn start(&mut self,id:&str,signal:&str,looping:bool,state:&FrameState)->Result<()> {
        let entity=*self.entities.get(id).ok_or_else(||BenchError::failed(format!("unknown source {id}")))?;
        let sound=self.signals.get(signal).cloned().ok_or_else(||BenchError::unsupported(format!("signal {signal} unavailable (asset resolver not wired)")))?;
        let pose=state.poses.get(id).ok_or_else(||BenchError::failed("source pose missing"))?;
        let gain=*self.gains.get(id).unwrap_or(&1.);
        let effective=if self.present.get(id).copied().unwrap_or(true){gain}else{0.};
        self.backend()?.bench_start_voice(SoundRequest{qpath:format!("audiobench/{entity}/{signal}"),entity,channel:0,origin:SoundOrigin::Entity(pose.pos)},sound,effective,looping)
    }
    fn refresh_gain(&mut self,id:&str)->Result<()> {
        let entity=*self.entities.get(id).ok_or_else(||BenchError::failed("unknown source"))?;
        let gain=if self.present.get(id).copied().unwrap_or(true){*self.gains.get(id).unwrap_or(&1.)}else{0.};
        self.backend()?.bench_set_voice_gain(entity,gain)
    }
}
impl Drop for VanillaAdapter {fn drop(&mut self){self.output.take();self.backend.take();if let Some(previous)=self.previous_physical {super::steam_room::set_physical(previous);}}}
impl Adapter for VanillaAdapter {
    fn engine(&self)->&str{"vanilla"}
    fn capabilities(&self)->&[&str]{&["direct_pcm","offline_deterministic","synthetic_presence"]}
    fn effective_settings(&self)->Value{json!({"data_effective":"not_applicable","enabled_optional_effects":[],"hrtf":false,"procedural_audio":false,"effects":false,"attenuation":if self.physical{"physical"}else{"legacy"},"distance_model":if self.physical{"production physical fade and one-shot travel delay"}else{"JKA legacy channel spatialization, generated float SFX"},"geometry_policy":if self.mapped_reference{"direct_reference_no_geometry"}else{"no_geometry"},"speed_of_sound":if self.physical{json!(super::steam_room::SPEED_OF_SOUND)}else{json!("not_applicable")},"s_volume":1.0,"s_voiceVolume":1.0,"s_separation":0.5,"capture_point":"final shared mixer float, pre Raven signed-16 transfer and device/OS resampling; no additional normalization","capture_offset_frames":"unknown","expected_capture_offset_frames":0,"doppler":false,"physical":self.physical,"seed_support":"generated signal only","loop_policy":"existing looping one-shot seam","presence_policy":"gain zero; cursor continues; 10ms gain glide"})}
    fn prepare(&mut self,scene:&Scene,config:&RunConfig)->Result<()> {
        if (!scene.raw["map"].is_null() && !self.mapped_reference) || config.data!="bsp"{return Err(BenchError::unsupported("Vanilla fixture requires map:null and data:bsp"));}
        self.physical=match config.requested_cvars.get("attenuation").and_then(Value::as_str) {None|Some("legacy")=>false,Some("physical")=>true,_=>return Err(BenchError::unsupported("unknown attenuation"))};
        validate_options(&config.requested_cvars,&["attenuation","hrtf","procedural_audio","effects"])?;
        for key in ["hrtf","procedural_audio","effects"] {if let Some(v)=config.requested_cvars.get(key) {if v.as_bool()!=Some(false){return Err(BenchError::unsupported(format!("Vanilla cannot enable {key}")));}}}
        if self.physical && !scene.raw["extensions"]["lab"]["requested_config"].is_null(){return Err(BenchError::unsupported("physical variant requires comparative scene without fixed lab config"));}
        let check_config = |value: &Value| -> Result<()> {
            if value.is_null() { return Ok(()); }
            for (name, requested) in value.as_object().ok_or_else(||BenchError::failed("invalid lab config"))? {
                let supported = match name.as_str() {
                    "hrtf"|"doppler"|"reverb"|"occlusion"|"reflections"|"travel_delay"|"pathing"|"transmission" => requested.as_bool()==Some(false),
                    "master_gain" => requested.as_f64()==Some(1.0),
                    _ => false,
                };
                if !supported { return Err(BenchError::unsupported(format!("fixed Vanilla settings cannot satisfy lab request {name}={requested}"))); }
            }
            Ok(())
        };
        check_config(&scene.raw["extensions"]["lab"]["requested_config"])?;
        if let Some(cases)=scene.raw["cases"].as_array() { for case in cases { check_config(&case["extensions"]["lab"]["requested_config"])?; } }
        if super::acoustic_stem()!=0 || super::MIX_CAPTURING.load(std::sync::atomic::Ordering::Relaxed){return Err(BenchError::unsupported("isolated Vanilla requires acoustic stem 0 and no concurrent mix capture"));}
        self.prepare_sources(scene)
    }
    fn reset(&mut self,generation:u64,_seed:u64)->Result<()> {
        self.output=None;self.backend=None;if self.previous_physical.is_none(){self.previous_physical=Some(super::steam_room::physical());}super::steam_room::set_physical(self.physical);let (mut backend,output)=AudioBackend::offline_bench_float_at_rate(RATE);backend.set_mix(1.,1.,0.5);backend.bench_disable_doppler=true;
        self.backend=Some(backend);self.output=Some(output);self.generation=generation;self.epoch=None;self.clock=0;self.gains.clear();self.present.clear();Ok(())
    }
    fn submit(&mut self,state:&FrameState)->Result<()> {
        if state.generation!=self.generation || self.epoch.is_some_and(|epoch|state.epoch<=epoch){return Err(BenchError::failed("stale generation/epoch"));}
        let pose=state.poses.get(&self.listener_id).ok_or_else(||BenchError::failed("listener pose missing"))?;
        let listener=Listener{entity:0,origin:pose.pos,ahead:pose.forward,up:pose.up,left:cross(pose.up,pose.forward)};
        let mut origins:Vec<_>=self.entities.iter().filter_map(|(id,entity)|state.poses.get(id).map(|p|(*entity,p.pos))).collect();
        if let Some(p)=self.player_id.as_ref().and_then(|id|state.poses.get(id)){origins.push((0,p.pos));}
        let b=self.backend()?;if state.poses.values().any(|p|p.discontinuity){b.bench_reset_doppler_history();}
        b.frame(listener,origins.into_iter());self.epoch=Some(state.epoch);Ok(())
    }
    fn event(&mut self,event:&Event,state:&FrameState)->Result<()> {
        let v=&event.payload;let ty=required_str(v,"type")?;
        if !matches!(ty,"start_sound"|"stop_sound"|"set_source_gain"|"set_source_present"){return Err(BenchError::unsupported(format!("Vanilla event {ty}")));}
        let id=required_str(v,"source_id")?;let entity=*self.entities.get(id).ok_or_else(||BenchError::failed(format!("unknown source {id}")))?;
        match ty{
            "start_sound"=>{if v["bus"].as_str().unwrap_or("world")!="world"{return Err(BenchError::unsupported("Vanilla fixture supports world bus only"));}let gain=number(v,"gain_linear")?;if !(0.0..=1.0).contains(&gain){return Err(BenchError::failed("gain outside [0,1]"));}self.gains.insert(id.into(),gain);self.start(id,required_str(v,"signal_id")?,v["loop"].as_bool().unwrap_or(false),state)?;},
            "stop_sound"=>{self.backend()?.mute(entity,-1);},
            "set_source_gain"=>{let gain=number(v,"gain_linear")?;if !(0.0..=1.0).contains(&gain){return Err(BenchError::failed("gain outside [0,1]"));}self.gains.insert(id.into(),gain);self.refresh_gain(id)?;},
            "set_source_present"=>{let present=v["present"].as_bool().ok_or_else(||BenchError::failed("missing present boolean"))?;self.present.insert(id.into(),present);self.refresh_gain(id)?;},_=>unreachable!()
        }Ok(())
    }
    fn sync(&mut self,state:&FrameState,_timeout:Duration)->Result<()> {if state.generation!=self.generation || self.epoch!=Some(state.epoch){return Err(BenchError::failed("unsynchronized state"));}Ok(())}
    fn render(&mut self,frames:usize,pcm:&mut Vec<f32>)->Result<()> {
        let out=self.output.as_mut().ok_or_else(||BenchError::failed("missing output"))?;let before=pcm.len();pcm.extend(out.take(frames*2));if pcm.len()-before!=frames*2{return Err(BenchError::failed("short mixer pull"));}self.clock+=frames as u64;Ok(())
    }
    fn telemetry(&self,state:&FrameState)->Vec<Telemetry> {
        let mut result=Vec::new();if let Some(b)=&self.backend {
            for (id,entity) in &self.entities {
                let voice=b.voices.iter().find(|v|v.request.entity==*entity&&!v.player.empty());
                let distance=state.poses.get(id).zip(state.poses.get(&self.listener_id)).map(|(s,l)| (0..3).map(|i|(s.pos[i]-l.pos[i]).powi(2)).sum::<f32>().sqrt()/self.units_per_meter);
                result.push(Telemetry::new("source",Some(id),json!({"distance_m":distance,"requested_gain_linear":self.gains.get(id),"gain_linear":voice.map(|v|v.gains.hrtf().0),"source_present":self.present.get(id).copied().unwrap_or(true),"voice_active":voice.is_some(),"dry_target_gain_lr":voice.map(|v|v.gains.get()),"pitch_ratio":voice.map(|v|v.player.speed()),"stage":"mixer_target_after_pull","mixer_clock":b.mixer.frames(),"pull_clock":self.clock})));
            }
        }result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    fn fixture()->Value {serde_json::from_str(include_str!("../../tests/audiobench/wp01_calibration.json")).unwrap()}
    fn temp()->std::path::PathBuf {
        static ID:AtomicU64=AtomicU64::new(0);
        let path=std::env::temp_dir().join(format!("dinurdojk-wp01-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),ID.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&path).unwrap();path
    }
    #[derive(Default)]
    struct Fake {clock:u64, active:bool, gain:f32, trace:Vec<(u64,String)>, resets:usize, quantum:u64, missing:bool}
    impl Adapter for Fake {
        fn engine(&self)->&str{"fake"}
        fn capabilities(&self)->&[&str]{if self.missing{&["direct_pcm"]}else{&["direct_pcm","offline_deterministic"]}}
        fn effective_settings(&self)->Value{json!({"capture_point":"fake test only"})}
        fn prepare(&mut self,_:&Scene,_:&RunConfig)->Result<()>{Ok(())}
        fn reset(&mut self,_:u64,_:u64)->Result<()>{self.clock=0;self.active=false;self.gain=0.;self.trace.clear();self.resets+=1;Ok(())}
        fn submit(&mut self,s:&FrameState)->Result<()>{assert_eq!(self.clock,s.sample);Ok(())}
        fn event(&mut self,e:&Event,s:&FrameState)->Result<()>{let ty=e.payload["type"].as_str().unwrap();self.trace.push((s.sample,ty.into()));match ty{"start_sound"=>{self.active=true;self.gain=0.5},"set_source_gain"=>self.gain=0.25,"stop_sound"=>self.active=false,_=>{}}Ok(())}
        fn sync(&mut self,_:&FrameState,_:Duration)->Result<()>{Ok(())}
        fn render(&mut self,frames:usize,pcm:&mut Vec<f32>)->Result<()>{for _ in 0..frames{let s=if self.active{self.gain}else{0.};pcm.extend([s,-s]);}self.clock+=frames as u64;Ok(())}
        fn event_quantum(&self)->u64{self.quantum.max(1)}
    }
    fn fake_scene()->Value {
        let mut v=fixture();v["duration_samples"]=json!(1000);v["cases"]=json!([]);
        v["events"]=json!([
            {"sample":13,"type":"start_sound","source_id":"speaker"},
            {"sample":13,"type":"set_source_gain","source_id":"speaker"},
            {"sample":503,"type":"stop_sound","source_id":"speaker"},
            {"sample":1000,"type":"stop_sound","source_id":"speaker"}
        ]);v
    }
    fn sample(wav:&[u8],frame:usize,channel:usize)->f32 {let n=56+frame*8+channel*4;f32::from_le_bytes(wav[n..n+4].try_into().unwrap())}
    fn header(wav:&[u8],frames:usize) {
        assert_eq!(&wav[..4],b"RIFF");assert_eq!(&wav[8..16],b"WAVEfmt ");assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()),3);assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()),2);assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()),RATE);assert_eq!(u32::from_le_bytes(wav[44..48].try_into().unwrap()),frames as u32);assert_eq!(&wav[48..52],b"data");assert_eq!(wav.len(),56+frames*8);assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,wav.len()-8);
    }
    #[test]
    fn fake_exact_clock_equal_events_reset_and_quantization() {
        let dir=temp();let input=dir.join("scene.json");write_json(&input,&fake_scene()).unwrap();
        let mut fake=Fake::default();let cfg=RunConfig{engine:"fake".into(),warmup_frames:731,..Default::default()};
        for name in ["a","b"] {run_offline(&input,&dir.join(name),&cfg,&mut fake).unwrap();assert_eq!(fake.clock,1000);assert_eq!(fake.trace,[(13,String::from("start_sound")),(13,String::from("set_source_gain")),(503,String::from("stop_sound")),(1000,String::from("stop_sound"))]);}
        assert_eq!(fake.resets,4);
        let a=fs::read(dir.join("a/output.wav")).unwrap();let b=fs::read(dir.join("b/output.wav")).unwrap();header(&a,1000);assert_eq!(a,b);
        assert_eq!(sample(&a,12,0),0.);assert_eq!(sample(&a,13,0),0.25);assert_eq!(sample(&a,13,1),-0.25);assert_eq!(sample(&a,502,0),0.25);assert_eq!(sample(&a,503,0),0.);
        fake.quantum=480;run_offline(&input,&dir.join("q"),&cfg,&mut fake).unwrap();assert_eq!(fake.trace[0].0,480);assert_eq!(fake.trace[2].0,960);
        let log=fs::read_to_string(dir.join("q/telemetry.jsonl")).unwrap();let mut last=0;for line in log.lines(){let v:Value=serde_json::from_str(line).unwrap();let s=v["sample"].as_u64().unwrap();assert!(s>=last);last=s;}
        assert_eq!(last,1000);fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn missing_capability_and_writer_failures() {
        let dir=temp();let input=dir.join("scene.json");write_json(&input,&fake_scene()).unwrap();let cfg=RunConfig{engine:"fake".into(),..Default::default()};
        let mut fake=Fake{missing:true,..Default::default()};let out=dir.join("missing");assert_eq!(run_offline(&input,&out,&cfg,&mut fake).unwrap_err().status,"unsupported");assert!(!out.join("output.wav").exists());
        assert!(FloatWav::create(&dir.join("no_parent/wav"),10).is_err());assert!(FloatWav::create(&input,10).is_err());
        let mut writer=FloatWav::create(&dir.join("short.wav"),2).unwrap();assert!(writer.append(&[0.]).is_err());writer.append(&[1.25,-1.5]).unwrap();assert!(writer.finish().is_err());
        let full=dir.join("full.wav");let mut writer=FloatWav::create(&full,1).unwrap();writer.append(&[1.25,-1.5]).unwrap();writer.finish().unwrap();let wav=fs::read(full).unwrap();header(&wav,1);assert_eq!(sample(&wav,0,0),1.25);assert_eq!(sample(&wav,0,1),-1.5);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn generated_vanilla_tone_impulse_and_repeat() {
        let dir=temp();let input=dir.join("scene.json");write_json(&input,&fixture()).unwrap();let mut adapter=VanillaAdapter::default();let cfg=RunConfig::default();
        for name in ["a","b"]{run_offline(&input,&dir.join(name),&cfg,&mut adapter).unwrap();}
        let a=fs::read(dir.join("a/output.wav")).unwrap();let b=fs::read(dir.join("b/output.wav")).unwrap();header(&a,96000);assert_eq!(a,b);
        assert!((0..137).all(|i|sample(&a,i,0)==0.));
        let power=(4800..9600).map(|i|sample(&a,i,0).powi(2)).sum::<f32>()/4800.;assert!((power.sqrt()-0.125/2f32.sqrt()).abs()<0.002);
        let cycles=(4801..9600).filter(|&i|sample(&a,i-1,0)<=0.&&sample(&a,i,0)>0.).count();assert!((99..=101).contains(&cycles));
        assert!((25000..48123).all(|i|sample(&a,i,0)==0.));assert!((sample(&a,48123,0)-0.125).abs()<0.001);assert_eq!(sample(&a,48123,0),sample(&a,48123,1));assert!((48124..96000).all(|i|sample(&a,i,0)==0.));
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn teleport_and_seeded_signal() {
        let mut v=fixture();v["tracks"][1]["keys"]=json!([{"sample":0,"pos":[0,0,0]},{"sample":100,"pos":[10,0,0]},{"sample":200,"pos":[100,0,0],"discontinuity":true}]);
        let scene=Scene::parse(v).unwrap();assert_eq!(scene.state(50,1,0).unwrap().poses["speaker"].pos,[5.,0.,0.]);assert_eq!(scene.state(199,1,0).unwrap().poses["speaker"].pos,[10.,0.,0.]);assert!(scene.state(200,1,0).unwrap().poses["speaker"].discontinuity);
        let def=json!({"kind":"noise","duration_samples":64,"peak_amplitude":0.5});assert_eq!(generate_signal(&def,42).unwrap(),generate_signal(&def,42).unwrap());assert_ne!(generate_signal(&def,42).unwrap(),generate_signal(&def,43).unwrap());
    }
}
