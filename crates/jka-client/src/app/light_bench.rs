//! Automated benchmark sequencing; advance only after the requested generation is resident and captured.
use super::{App, OverlayMode, RenderCommand};
use crate::renderer::{self as r, light_bench as b, ScreenshotFormat};
use std::{path::PathBuf, time::{Duration,Instant}};

/// Target samples per texel for a cached GI benchmark preset.
pub(super) fn gi_preset_samples(preset:&str)->u32 {
    match preset {
        "quick"=>64, "standard"=>256, "reference"=>4096,
        _=>preset.strip_prefix("samples").and_then(|n|n.parse().ok()).unwrap_or(1024),
    }
}

pub(super) struct Batch {
    gi:bool, presets:Vec<&'static str>, index:usize, run:u64,
    map:String, eye:glam::Vec3, forward:glam::Vec3, fov:f32, extent:[u32;2],
    directory:PathBuf, started:Instant, ready_at:Option<Instant>, quiet_since:Option<Instant>, capture_pending:bool,
    local:u8, sky_method:u8, sources:u8, samples:u32, quality:[u32;3], ray_window:u32, gi_texel:u32, surfel_stride:u32, view:bool, last_report:Instant,
}
impl App {
    /// Direct/sky bake methods: fixed defaults, except while a direct-light
    /// benchmark case compares another method.
    pub(in crate::app) fn bench_bake_methods(&self)->(u8,u8) {
        self.light_bench.as_ref().map_or((r::BAKED_LOCAL_METHOD,r::BAKED_SKY_METHOD),|batch|(batch.local,batch.sky_method))
    }
    pub(super) fn start_lighting_bench(&mut self,gi:bool,preset:&str,view:bool) {
        if self.light_bench.is_some(){self.push_console_line("Benchmark already running; use light_benchmark stop or gi_benchmark stop.");return;}
        if self.front_end || self.loading.is_some() || self.render.is_none() {self.push_console_line("Load a gameplay map before benchmarking.");return;}
        if !self.video.sun_override || self.video.active_relighting_mode()!=1 {self.push_console_line("Enable cached relighting before benchmarking.");return;}
        if gi && r::rc_debug_mode()!=0 {self.push_console_line("Disable RC debug before benchmarking.");return;}
        // The GI ray scene/hit table is prepared with the map only while World
        // GI is on; enabling it here would wait forever on "apply video settings".
        if gi && !r::gi_source_enabled(r::GI_WORLD) {self.push_console_line("Enable World GI (r_worldGI 1), then apply video settings or reload the map before benchmarking.");return;}
        let all:&[&str]=if gi {&["quick","standard","baseline","reference"]}else{&["receiver","photons","gpu","path","photons_gpu"]};
        let photon_presets=["photons","photons_original","photons_balanced","photons_dense","photons_gpu"];
        let presets=if preset=="all" {all.to_vec()}
            else if gi && preset=="samples" {vec!["samples64","samples128","samples256","samples512","samples1024","samples4096"]}
            else if gi && preset=="windows" {vec!["window16","window32","window64","window128"]}
            else if gi && preset=="density" {vec!["density0","density24","density32","density48"]}
            else if gi && preset=="surfels" {vec!["surfel1","surfel2","surfel3"]}
            else if !gi && preset=="photons_all" {photon_presets.to_vec()}
            else if !gi && preset=="sky_compare" {vec!["sky_compare"]}
            else if let Some(&p)=all.iter().find(|&&p|p==preset){vec![p]}
            else if !gi && photon_presets.contains(&preset) {vec![*photon_presets.iter().find(|&&p|p==preset).unwrap()]}
            else if !gi && preset=="current"{vec!["path"]}
            else{self.push_console_line("Unknown benchmark preset.");return;};
        let Some(size)=self.window.as_ref().map(|w|w.inner_size()) else{return;};
        let scope=view.then(||b::Scope(self.camera.view_projection(size.width.max(1),size.height.max(1))));
        let directory=self.game_write_path("benchmarks").join(format!("{}-{}-{}",if gi{"gi"}else if preset=="photons_all"{"photons"}else if preset=="sky_compare"{"sky"}else{"direct"},if view{"view"}else{"map"},chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")));
        if let Err(e)=std::fs::create_dir_all(&directory){self.push_console_line(format!("Benchmark directory: {e}"));return;}
        let report=format!("# map={:?}, view={}, camera={:?}, forward={:?}, fov={}\npreset,ready_seconds,status,screenshot\n",self.map_name,view,self.camera.position,self.camera.forward(),self.camera.cg_fov());
        if let Err(e)=std::fs::write(directory.join("results.csv"),report){self.push_console_line(format!("Benchmark report: {e}"));return;}
        r::normal_direct_bake();b::clear_gi();b::set_scope(scope);
        self.light_bench=Some(Batch{gi,presets,index:0,run:0,map:self.map_name.clone(),eye:self.camera.position,forward:self.camera.forward(),fov:self.camera.cg_fov(),extent:[size.width,size.height],directory,started:Instant::now(),ready_at:None,quiet_since:None,capture_pending:false,local:r::BAKED_LOCAL_METHOD,sky_method:r::BAKED_SKY_METHOD,sources:r::gi_sources(),samples:r::world_gi_samples(),quality:r::world_gi_sampling_quality(),ray_window:r::world_gi_ray_window(),gi_texel:r::world_gi_texel_setting(),surfel_stride:r::world_gi_surfel_stride(),view,last_report:Instant::now()});
        self.set_overlay(OverlayMode::None);
        self.next_lighting_bench();
    }
    fn next_lighting_bench(&mut self){
        let Some(batch)=self.light_bench.as_mut() else{return;};
        let preset=batch.presets[batch.index]; b::reset_ready();
        if batch.gi {
            let samples=gi_preset_samples(preset);
            // Each case changes one setting from the user's ray window and GI
            // texel; transport quality is fixed across cases.
            r::set_world_gi_surfel_stride(1);r::set_world_gi_ray_window(batch.ray_window);r::set_world_gi_texel(batch.gi_texel);
            if let Some(n)=preset.strip_prefix("surfel") {
                r::set_world_gi_ray_window(32);r::set_world_gi_texel(24);
                r::set_world_gi_surfel_stride(n.parse().unwrap_or(1));
            } else if let Some(n)=preset.strip_prefix("window") {
                r::set_world_gi_ray_window(n.parse().unwrap_or(32));
            } else if let Some(n)=preset.strip_prefix("density") {
                r::set_world_gi_ray_window(32);
                r::set_world_gi_texel(n.parse().unwrap_or(0));
            }
            r::set_gi_source_enabled(r::GI_WORLD,true);r::set_gi_source_enabled(r::GI_DYNAMIC,false);
            r::set_world_gi_samples(samples);r::set_world_gi_transport_rays(32);r::set_world_gi_transport_spacing(64);r::set_world_gi_lamp_samples(8);
            batch.run=b::next_gi();
            b::begin_gi_report(batch.run);
            b::gi_stage(batch.run,"WORLD GI: PREPARING");
            b::gi_note(batch.run,||format!("preset={preset} view={} target_samples={samples} bounces={} transport_rays=32 spacing=64 lamp_samples=8 target_fps={} (0=monitor, -1=unpaced) gi_texel_setting={} gi_texel={} direct_texel={} ray_window_requested={} surfel_stride={}; transport geometry cache allowed",batch.view,r::world_gi_bounces(),r::world_gi_bake_fps(),r::world_gi_texel_setting(),r::world_gi_texel(),r::cached_world_texel(),r::world_gi_ray_window(),r::world_gi_surfel_stride()));
        }else{
            if preset=="sky_compare" {batch.sky_method=2;} else {batch.local=match preset{"photons"=>1,"gpu"=>2,"path"=>3,"photons_original"=>4,"photons_balanced"=>5,"photons_dense"=>6,"photons_gpu"=>7,_=>0};}
            r::set_gi_source_enabled(r::GI_WORLD|r::GI_DYNAMIC,false);
            r::request_direct_bake(true);batch.run=r::direct_bake_request();
            b::set_direct_report(batch.run,batch.directory.join(format!("{preset}-timings.txt")));
            if preset=="sky_compare" {b::set_sky_report(batch.run,batch.directory.join("sky-results.txt"));}
        }
        batch.started=Instant::now();batch.last_report=batch.started;batch.ready_at=None;batch.quiet_since=None;batch.capture_pending=false;
        let message=format!("Benchmark {}/{}: {} ({}) — remain stationary",batch.index+1,batch.presets.len(),preset,if batch.view{"view"}else{"map"});
        self.sync_post_effects();self.push_console_line(message);self.publish_ui();
    }
    pub(super) fn stop_lighting_bench(&mut self,reason:&str){
        let Some(batch)=self.light_bench.take() else{return;};
        if batch.gi {let _=b::finish_gi_report(batch.run,&batch.directory.join(format!("{}-timings.txt",batch.presets[batch.index.min(batch.presets.len()-1)])));}
        b::clear_gi();b::set_scope(None);b::reset_ready();b::clear_sky_report();b::clear_direct_report();r::normal_direct_bake();
        r::set_gi_source_enabled(r::GI_WORLD,batch.sources&r::GI_WORLD!=0);r::set_gi_source_enabled(r::GI_DYNAMIC,batch.sources&r::GI_DYNAMIC!=0);
        r::set_world_gi_ray_window(batch.ray_window);r::set_world_gi_texel(batch.gi_texel);r::set_world_gi_surfel_stride(batch.surfel_stride);r::set_world_gi_samples(batch.samples);r::set_world_gi_transport_rays(batch.quality[0]);r::set_world_gi_transport_spacing(batch.quality[1]);r::set_world_gi_lamp_samples(batch.quality[2]);
        self.sync_post_effects();self.publish_ui();
        self.push_console_line(format!("Benchmark {reason}: {}",batch.directory.display()));
    }
    pub(super) fn tick_lighting_bench(&mut self){
        let Some(batch)=self.light_bench.as_mut() else{return;};
        if self.front_end || self.loading.is_some() || self.map_name!=batch.map || self.window.as_ref().is_none_or(|w|{let s=w.inner_size();[s.width,s.height]!=batch.extent}) || self.camera.position.distance(batch.eye)>2.0 || self.camera.forward().dot(batch.forward)<0.9999 || (self.camera.cg_fov()-batch.fov).abs()>0.01 {self.stop_lighting_bench("cancelled (map or camera changed)");return;}
        if batch.gi && batch.last_report.elapsed()>=Duration::from_secs(2){
            batch.last_report=Instant::now();
            let _=b::snapshot_gi_report(batch.run,&batch.directory.join(format!("{}-timings.txt",batch.presets[batch.index])));
        }
        if b::is_failed(batch.run) {self.finish_lighting_bench_case(None,"failed");return;}
        if batch.capture_pending || !b::is_ready(batch.run){return;}
        batch.ready_at.get_or_insert_with(Instant::now);
        // Readiness timing excludes shader preparation. Capture only after
        // the compiler queue has stayed idle long enough to clear the HUD.
        if crate::pipeline_jobs::pending_jobs()!=0 || self.overlay!=OverlayMode::None {batch.quiet_since=None;return;}
        let quiet=*batch.quiet_since.get_or_insert_with(Instant::now);
        if quiet.elapsed()<Duration::from_millis(750){return;}
        batch.capture_pending=true;
        let directory=batch.directory.join(batch.presets[batch.index]);
        self.render_command(RenderCommand::Screenshot{directory,metadata:self.build_screenshot_metadata(),format:ScreenshotFormat::Png});
    }
    pub(super) fn lighting_bench_screenshot(&mut self,path:&std::path::Path){
        if self.light_bench.as_ref().is_some_and(|batch|batch.capture_pending && path.starts_with(batch.directory.join(batch.presets[batch.index]))) {self.finish_lighting_bench_case(Some(path),"ok");}
    }
    pub(super) fn lighting_bench_capture_error(&mut self){if self.light_bench.as_ref().is_some_and(|b|b.capture_pending){self.finish_lighting_bench_case(None,"capture_failed");}}
    fn finish_lighting_bench_case(&mut self,path:Option<&std::path::Path>,status:&str){
        use std::io::Write;
        let Some(batch)=self.light_bench.as_mut() else{return;};
        let seconds=batch.ready_at.unwrap_or_else(Instant::now).duration_since(batch.started).as_secs_f64();
        let result=std::fs::OpenOptions::new().append(true).open(batch.directory.join("results.csv")).and_then(|mut file|writeln!(file,"{},{:.3},{},\"{}\"",batch.presets[batch.index],seconds,status,path.map_or_else(String::new,|p|p.display().to_string().replace('"',"\"\""))));
        if let Err(e)=result{self.stop_lighting_bench(&format!("report failed: {e}"));return;}
        if batch.gi {if let Err(e)=b::finish_gi_report(batch.run,&batch.directory.join(format!("{}-timings.txt",batch.presets[batch.index]))){self.stop_lighting_bench(&format!("GI timing report failed: {e}"));return;}}
        batch.index+=1;
        if batch.index==batch.presets.len(){self.stop_lighting_bench("finished");}else{self.next_lighting_bench();}
    }
}
