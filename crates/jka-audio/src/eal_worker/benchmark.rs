//! AUDIOBENCH v1 seam for the existing native effects worker. No second mixer.
use super::{EalWorker, WorkerStatus, BLOCK_FRAMES, LATENCY_BLOCKS};
use crate::{eal::EalMap, eal_native::{EalDebug, EchoFrame, SceneFrame, SceneStats}, EchoGeometryInput, EchoSettings};
use serde_json::{json, Value};
use std::{collections::VecDeque, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering}}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine { Eax, EchoField, Vercidium }
impl Engine {
    pub fn name(self) -> &'static str {
        match self { Self::Eax => "eax", Self::EchoField => "echofield", Self::Vercidium => "vercidium" }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Offline, Realtime }

/// Per-run configuration, immutable after prepare. Generation must change on
/// reset. The seed is recorded, NOT claimed to seed native/vendor randomness.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub engine: Engine,
    pub mode: Mode,
    pub generation: u64,
    pub seed: u64,
    pub echo_settings: EchoSettings,
    pub use_eal: bool,
}
impl Config {
    pub fn offline(self) -> bool { self.mode == Mode::Offline }
    /// Platform eligibility, not proof that the DLL/extension is installed.
    pub fn platform_supported(self) -> bool {
        cfg!(all(windows, target_arch = "x86_64"))
    }
    pub fn metadata(self) -> Value {
        json!({"engine":self.engine.name(), "generation":self.generation,
            "seed_requested":self.seed, "seed_effective":null,
            "seed_policy":match self.engine {
                Engine::Eax => "no seed API in EalMan/OpenAL bridge",
                Engine::EchoField => "fixed golden-direction EAP and propagation sampling; no configurable seed",
                Engine::Vercidium => "SDK simulation seed API not exposed; preview seed is not simulation seed",
            },
            "platform_supported":self.platform_supported(), "native_rate":48000, "telemetry_in_worker_timing":true,
            "native_block_frames":BLOCK_FRAMES, "worker_latency_frames":LATENCY_BLOCKS * BLOCK_FRAMES as u64,
            "native_preroll_frames":crate::eal_native::PREROLL_BLOCKS * BLOCK_FRAMES as u64,
            "capture_point":"OpenAL Soft ALC_SOFT_loopback stereo float before shared mixer",
            "final_mix_capture":"host must capture normal mixer after native bus is summed",
            "effects_available_on_success":match self.engine { Engine::Eax=>"EAX4.0 + EalMan dataset", _=>"OpenAL EFX scene; acoustic geometry readiness separate"},
            "device_clock":"software loopback; realtime uses normal host playback",
            "eal_requested":self.use_eal,
            "offline_barrier":self.offline(), "offline_deterministic_verified":false,
            "geometry_units_per_meter":match self.engine { Engine::EchoField=>Some(jka_echofield::geometry::JKA_UNITS_PER_METER), Engine::Vercidium=>Some(f64::from(crate::steam_audio::JKA_UNITS_PER_METER)), Engine::Eax=>None },
            "hrtf":"effective state and status reported per native block",
            "direct_pcm_verified":false, "realtime_capture_verified":false})
    }
}

/// Bounded per-worker telemetry. Allocation and JSON construction occur on
/// native/geometry workers only, never in the playback callback. One record per
/// block/tick; drain from a non-audio thread. Loss is observable, not blocking.
pub(crate) struct Telemetry {
    pub config: Config,
    queue: Mutex<VecDeque<Value>>,
    dropped: AtomicU64,
}
const CAPACITY: usize = 128;
impl Telemetry {
    pub fn new(config: Config) -> Self {
        Self { config, queue: Mutex::new(VecDeque::with_capacity(CAPACITY)), dropped: AtomicU64::new(0) }
    }
    pub fn record(&self, sequence: u64, epoch: u64, kind: &str, data: Value) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.len() == CAPACITY {
            self.dropped.fetch_add(1, Ordering::Relaxed); return;
        }
        queue.push_back(json!({"schema_version":1,"sample":sequence.saturating_mul(BLOCK_FRAMES as u64),
            "kind":kind,"engine":self.config.engine.name(),"generation":self.config.generation,
            "epoch":epoch,"data":data}));
    }
    pub fn drain(&self) -> Vec<Value> {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
    }
    pub fn dropped(&self) -> u64 { self.dropped.load(Ordering::Relaxed) }
}

impl WorkerStatus {
    pub fn benchmark_metadata(&self) -> Option<Value> {
        self.benchmark.as_ref().map(|b| {
            let mut data = b.config.metadata();
            data["worker_running"] = json!(self.running.load(Ordering::Acquire));
            data["hrtf_effective"] = json!(self.hrtf.load(Ordering::Relaxed));
            data["hrtf_status"] = json!(self.hrtf_status.load(Ordering::Relaxed));
            data["telemetry_dropped"] = json!(b.dropped());
            data["simulation_ready"] = json!(match b.config.engine {
                Engine::Eax => self.running.load(Ordering::Acquire),
                Engine::EchoField => self.benchmark_echo_epoch.load(Ordering::Relaxed) != 0,
                Engine::Vercidium => self.vercidium_ready.load(Ordering::Acquire),
            });
            data
        })
    }
    pub fn drain_benchmark_telemetry(&self) -> Vec<Value> {
        self.benchmark.as_ref().map_or_else(Vec::new, Telemetry::drain)
    }
    /// Call after removing/dropping the mixer-owned EalSceneSource. The host
    /// can retain WorkerStatus without taking ownership of that private source.
    pub fn wait_benchmark_teardown(&self) -> Result<(), String> {
        let completion = self.benchmark_completion.lock().unwrap_or_else(|e| e.into_inner())
            .take().ok_or("benchmark teardown already consumed or not enabled")?;
        completion.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| format!("native benchmark teardown not confirmed: {e}"))?;
        if let Some(error) = self.error() { return Err(error); }
        Ok(())
    }
    pub fn benchmark_telemetry_dropped(&self) -> u64 {
        self.benchmark.as_ref().map_or(0, Telemetry::dropped)
    }
}

impl EalWorker {
    /// Prepare/reset by constructing fresh native scene, geometry runtime,
    /// transport and queues. Do not retain the old status/PCM bus on reset.
    /// A successful prepare verifies native OpenAL creation, not geometry readiness.
    pub fn prepare_benchmark(config: Config, bsp: Option<EchoGeometryInput>, eal: Option<Arc<EalMap>>) -> Result<Self, String> {
        if !config.platform_supported() { return Err("native benchmark engine unsupported on this platform".into()); }
        if config.use_eal && eal.is_none() { return Err("requested EAL dataset missing".into()); }
        let eal = eal.filter(|_| config.use_eal);
        let (map, hints, vercidium) = match config.engine {
            Engine::Eax => (Some(eal.ok_or("EAX requires authored EAL; BSP-only EAX is unsupported")?), None, false),
            Engine::EchoField | Engine::Vercidium => {
                if bsp.is_none() { return Err("requested engine requires BSP acoustic geometry".into()); }
                (None, eal, config.engine == Engine::Vercidium)
            }
        };
        Self::new_inner_config(48000, map, bsp, config.offline(), vercidium, hints, Some(config))
    }
    /// Stop and wait for native/geometry owners to release their resources.
    /// Only call off the playback callback, after host capture/drain is done.
    /// A timeout is a failed run: do not start a replacement SDK world until
    /// the old process has exited; vendor world_wait is not cancellable here.
    pub fn finish_benchmark(self) -> Result<(), String> {
        if self.status.benchmark.is_none() { return Err("not a benchmark worker".into()); }
        self.stop.store(true, Ordering::Release);
        self.thread.unpark();
        self.status.wait_benchmark_teardown()
    }
    /// Submit and synchronize one existing 256-frame worker job. Only for
    /// host offline pulls; realtime must use normal EalBus::process_scene.
    /// Returns the actual native bus block with existing transport latency.
    pub fn render_benchmark_block(&mut self, frame: SceneFrame, enabled: bool, output: &mut [f32; BLOCK_FRAMES * 2]) -> Result<(), String> {
        let config = self.status.benchmark.as_ref().ok_or("not a benchmark worker")?.config;
        if !config.offline() { return Err("offline pull requested on realtime worker".into()); }
        if frame.debug_mode != 0 || frame.acoustic_stem != 0 { return Err("benchmark requires normal native mix, not debug/stem mode".into()); }
        let ok = self.process_scene(frame, enabled, output, true);
        if !ok || !self.status.running.load(Ordering::Acquire) {
            return Err(self.status.error().unwrap_or_else(|| "native worker did not return requested block".into()));
        }
        Ok(())
    }
}

/// Results are local to one freshly prepared generation. Accept only forward
/// progress that cannot refer to a request in the future.
pub(crate) fn accepts_epoch(latest: Option<u64>, received: u64, submitted: u64) -> bool {
    received <= submitted && latest.is_none_or(|previous| received > previous)
}

pub(crate) fn native_snapshot(frame: &SceneFrame, stats: &SceneStats, debug: &EalDebug) -> Value {
    if debug.reserved != 1 {
        return json!({"pos_gu":frame.listener,"voice_count":stats.sources,
            "extensions":{"native":{"snapshot_valid":false,"hrtf_effective":stats.hrtf != 0,
                "hrtf_status":stats.hrtf_status,"reason":"native debug snapshot unavailable"}}});
    }
    let sources: Vec<_> = debug.voices.iter().filter(|v| v.id != 0).map(|v| {
        let input = frame.voices.iter().find(|input| input.id == v.id && input.active != 0);
        json!({"native_stream_id":v.id, "pos_gu":input.map(|v| v.position),
            "source_name":input.map(|v| String::from_utf8_lossy(v.name.split(|&b| b==0).next().unwrap_or_default())),
            "eal_zone":(debug.echo_mode == 0).then_some(v.environment),
            "room_slot":v.room, "direct_mb":v.direct_mb,"direct_hf_mb":v.direct_hf_mb,
            "obstruction_mb":(debug.echo_mode == 0).then_some(v.obstruction_mb),"occlusion_mb":(debug.echo_mode == 0).then_some(v.occlusion_mb),"exclusion_mb":(debug.echo_mode == 0).then_some(v.exclusion_mb),
            "obstruction_lf":(debug.echo_mode == 0).then_some(v.obstruction_lf),"occlusion_lf":(debug.echo_mode == 0).then_some(v.occlusion_lf),"occlusion_room_ratio":(debug.echo_mode == 0).then_some(v.occlusion_room),
            "ealman_dynamic_raw":(v.raw_valid != 0).then(|| json!({"obstruction_mb":v.raw_obstruction_mb,
                "occlusion_mb":v.raw_occlusion_mb,"obstruction_lf":v.raw_obstruction_lf,"occlusion_lf":v.raw_occlusion_lf,
                "occlusion_room_ratio":v.raw_occlusion_room,"virtual_position_gu":v.raw_virtual_position,
                "diffraction_flags":v.raw_diffraction_flags})),
            "apparent_pos_gu":(v.diffracted != 0).then_some(v.virtual_position),
            "diffracted":v.diffracted != 0,"reverb_send_linear":(debug.echo_mode != 0).then_some(v.send_gain),
            "native_delayed_voices":(debug.echo_mode != 0).then_some(v.echo_paths),"source_rays":(debug.echo_mode != 0).then_some(v.echo_source_rays)})
    }).collect();
    let rooms: Vec<_> = debug.rooms.iter().filter(|r| r.active != 0).map(|r| json!({
        "environment":r.environment,"primary":r.primary != 0,"reverb_rt60_s":r.decay_time,
        "decay_hf_ratio":r.decay_hf_ratio,"room_mb":r.room_mb,"room_hf_mb":r.room_hf_mb,
        "reflections_mb":r.reflections_mb,"reverb_mb":r.reverb_mb,
        "reflections_delay_s":r.reflections_delay,"reverb_delay_s":r.reverb_delay,"pan":r.pan
    })).collect();
    json!({"pos_gu":frame.listener,"forward":frame.ahead,"up":frame.up,"voice_count":stats.sources,
        "eal_zone":(debug.echo_mode == 0).then_some(debug.listener_environment),"eal_used":(debug.echo_mode == 0).then_some(true),
        "extensions":{"native":{"snapshot_valid":true,"stage":"bridge parameters plus separate raw dynamic EalMan query; not original Creative DLL",
            "hrtf_requested":frame.hrtf != 0,"hrtf_effective":stats.hrtf != 0,"hrtf_status":stats.hrtf_status,
            "transport":stats.transport,"queue_starves":stats.queue_starves,"restarts":stats.restarts,
            "callback_underfeed_samples":stats.callback_underfeed_samples,"callback_dropped_samples":stats.callback_dropped_samples,
            "sources":sources,"rooms":rooms}}})
}

pub(crate) fn echo_frame_snapshot(snapshot: &EchoFrame) -> Value {
    let voices: Vec<_> = snapshot.voices.iter().filter(|v| v.id != 0).map(|v| {
        let start = (v.path_start as usize).min(snapshot.paths.len());
        let end = start.saturating_add(v.paths as usize).min(snapshot.paths.len());
        let paths: Vec<_> = snapshot.paths[start..end].iter().map(|p| json!({"direction_jka":p.direction,
            "gain_linear":p.gain,"cutoff_ratio":p.cutoff,"delay_ms":p.delay * 1000.0})).collect();
        json!({"native_stream_id":v.id,"direct_gain_linear":v.direct_gain,"direct_cutoff_ratio":v.direct_cutoff,
            "send_gain_linear":v.send_gain,"send_cutoff_ratio":v.send_cutoff,
            "weighted_direction_jka":(v.redirected != 0).then_some(v.position),"requested_delayed_voices":v.paths,
            "ray_count":v.source_rays,"paths":paths})
    }).collect();
    let slots: Vec<_> = snapshot.slots.iter().zip(snapshot.slot_gain).map(|(s,g)| json!({"gain":s.gain,"slot_gain":g,
        "reverb_rt60_s":s.decay_time,"reflections_gain":s.reflections_gain,"late_gain":s.late_gain})).collect();
    json!({"voices":voices,"slots":slots,"early_reflection_window_ms":snapshot.early_reflection_window_ms,
        "disable_authored_diffraction":snapshot.disable_authored_diffraction != 0})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn config() -> Config { Config { engine: Engine::EchoField, mode: Mode::Offline, generation: 9, seed: 42,
        echo_settings: EchoSettings::default(), use_eal: false } }
    #[test]
    fn bounded_telemetry_keeps_generation_and_sample() {
        let telemetry = Telemetry::new(config());
        for i in 0..CAPACITY+1 { telemetry.record(i as u64, i as u64, "acoustics", json!({})); }
        assert_eq!(telemetry.dropped(), 1);
        let records = telemetry.drain();
        assert_eq!(records.len(), CAPACITY);
        assert_eq!(records[1]["generation"], 9);
        assert_eq!(records[1]["sample"], 256);
        assert!(telemetry.drain().is_empty());
        let fresh = Telemetry::new(Config {generation:10,..config()});
        fresh.record(0,0,"acoustics",json!({}));
        assert_eq!(fresh.drain()[0]["generation"],10);
        assert_eq!(fresh.dropped(),0);
    }
    #[test]
    fn epochs_reject_duplicates_old_and_future_results() {
        assert!(accepts_epoch(None, 0, 0));
        assert!(accepts_epoch(Some(2), 3, 5));
        assert!(!accepts_epoch(Some(3), 3, 5));
        assert!(!accepts_epoch(Some(3), 2, 5));
        assert!(!accepts_epoch(Some(3), 6, 5));
    }
    #[test]
    fn strict_worker_reports_renderer_failure_instead_of_startup_silence() {
        let mut worker = EalWorker::spawn_config(Some(config()), |_| {
            Ok(|_: super::super::InputBlock| -> Result<[f32; BLOCK_FRAMES*2], String> {
                Err("test renderer failure".into())
            })
        }).unwrap();
        let mut output = [0.;BLOCK_FRAMES*2];
        assert!(worker.render_benchmark_block(SceneFrame::silent(),true,&mut output).is_err());
        assert!(worker.finish_benchmark().is_err());
    }
    #[cfg(all(windows,target_arch="x86_64"))]
    #[test]
    #[ignore = "requires EAL_TEST_MAP and a working EAX4 OpenAL Soft DLL"]
    fn actual_eax_pcm_and_raw_solver_snapshot() {
        let path=std::env::var_os("EAL_TEST_MAP").expect("EAL_TEST_MAP");
        let map=Arc::new(EalMap::decode(&std::fs::read(path).unwrap()).unwrap());
        let mut settings=EchoSettings::default(); settings.enhancements=false;
        let config=Config { engine:Engine::Eax,use_eal:true,echo_settings:settings,..config() };
        let mut worker=EalWorker::prepare_benchmark(config,None,Some(map)).unwrap();
        let mut energy=0.0f64; let mut raw=false;
        let mut output=[0.;BLOCK_FRAMES*2];
        for sequence in 0..32 {
            let mut frame=SceneFrame::silent();
            frame.voices[0].id=1; frame.voices[0].active=1; frame.voices[0].position=[100.,0.,0.];
            frame.voices[0].pcm=std::array::from_fn(|i| ((sequence*BLOCK_FRAMES+i) as f32 * 440. * std::f32::consts::TAU / 48000.).sin()*0.05);
            worker.render_benchmark_block(frame,true,&mut output).unwrap();
            assert!(output.iter().all(|v|v.is_finite()));
            energy+=output.iter().map(|v|(*v as f64).powi(2)).sum::<f64>();
            for record in worker.status.drain_benchmark_telemetry() {
                raw |= record["data"]["extensions"]["native"]["sources"][0]["ealman_dynamic_raw"].is_object();
            }
        }
        assert!(energy>0.000001); assert!(raw);
        assert_eq!(worker.status.underruns.load(Ordering::Relaxed),0);
        assert_eq!(worker.status.benchmark_telemetry_dropped(),0);
        worker.finish_benchmark().unwrap();
    }
    #[test]
    fn capability_metadata_does_not_claim_final_pcm_or_seed() {
        let metadata = config().metadata();
        assert_eq!(metadata["direct_pcm_verified"],false);
        assert_eq!(metadata["offline_deterministic_verified"],false);
        assert!(metadata["seed_effective"].is_null());
        assert_eq!(metadata["platform_supported"],cfg!(all(windows,target_arch="x86_64")));
    }
    #[test]
    fn snapshots_include_only_active_ids_and_bounded_paths() {
        let mut frame = SceneFrame::silent();
        frame.voices[0].id=17; frame.voices[0].active=1; frame.voices[0].position=[1.,2.,3.];
        let mut debug=EalDebug::zeroed(); debug.reserved=1; debug.voices[0].id=17;
        let data=native_snapshot(&frame,&SceneStats::default(),&debug);
        assert_eq!(data["extensions"]["native"]["sources"].as_array().unwrap().len(),1);
        assert_eq!(data["extensions"]["native"]["sources"][0]["native_stream_id"],17);
        let mut echo=EchoFrame::new(jka_echofield::reverb::base_slots(0.,1.,0.));
        echo.voices[0].id=17; echo.voices[0].paths=3; echo.voices[0].path_start=(echo.paths.len()-1) as u32;
        assert_eq!(echo_frame_snapshot(&echo)["voices"][0]["paths"].as_array().unwrap().len(),1);
    }
}
