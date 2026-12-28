//! WP14: AirHaze.js, plus ShoreBreak's wet-glass drain (main-CIxRMmyv.js `drainGlass`) as the lens.
//! No spray or guarded refraction.
//! (Delivered as `post_effects.rs`; renamed beside WP13's module of that name.)
use super::*;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use std::sync::atomic::{AtomicU64, Ordering};

const HAZE_JOB: &str = "tidewater-air-haze";
const LENS_JOB: &str = "tidewater-lens-droplets";
const HAZE_OFF: u16 = 128;
const LENS_OFF: u16 = AB_NO_LENS;
/// ShoreBreak wet-glass film constants (`KT`, `YT.update`, `$T.render` in main-CIxRMmyv.js), metres / seconds.
const LENS_DRAIN: f32 = 0.94;
const LENS_IMMERSED: f32 = 0.022;
const LENS_EXIT: f32 = -0.014;
const LENS_GAIN_EDGE: f32 = 0.013;
const LENS_GAIN_RANGE: f32 = 0.065;

/// Current main-scene CSM. Use the live receiver uniform and array, not a
/// guessed shadow matrix or a second shadow render.
pub struct HazeInput<'a> {
    pub output_size: (u32, u32),
    pub shadow_depth: &'a wgpu::TextureView,
    pub shadow_uniform: &'a wgpu::Buffer,
    pub csm_enabled: bool,
    pub history_reset: bool,
}

struct Fullscreen {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}
impl Fullscreen {
    fn build(device: &wgpu::Device, group0: &wgpu::BindGroupLayout, label: &'static str,
        src: &str, table: &[(u32, Kind)], format: wgpu::TextureFormat, samples: u32) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        let ids: Vec<_> = table.iter().map(|x| x.0).collect();
        let groups: &[&[u32]] = &[&GROUP0, &ids];
        let defines = [ ("TW_DEPTH_SAMPLES".into(), samples.to_string()),
            ("TW_HZ_MOON".into(), "0".into()), ("TW_HZ_CLOUDS".into(), "0".into()),
            ("TW_HZ_TERRAIN".into(), "0".into()) ].into();
        let vs = stage_with(device, src, "vs", Stage::Vertex, &defines, groups, (1,1,1))?;
        let fs = stage_with(device, src, "fs", Stage::Fragment, &defines, groups, (1,1,1))?;
        let layout = group1_layout(device, label, table, wgpu::ShaderStages::VERTEX_FRAGMENT);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label), bind_group_layouts: &[Some(group0), Some(&layout)], immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label), layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &vs, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &fs, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None,
            cache: crate::pipeline_cache::get().as_ref(),
        });
        Ok(Self { pipeline, layout })
    }
    fn draw(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, label: &'static str,
        dst: &wgpu::TextureView, frame: &wgpu::BindGroup, resources: &[wgpu::BindingResource<'_>]) {
        let g = group(device, label, &self.layout, resources);
        draw_fullscreen(encoder, label, dst, &self.pipeline, frame, &g);
    }
}

pub(super) fn draw_fullscreen(encoder: &mut wgpu::CommandEncoder, label: &'static str,
    dst: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, g0: &wgpu::BindGroup, g1: &wgpu::BindGroup) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label), color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: dst, depth_slice: None, resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })], ..Default::default()
    });
    pass.set_pipeline(pipeline); pass.set_bind_group(0,g0,&[]); pass.set_bind_group(1,g1,&[]); pass.draw(0..3,0..1);
}
fn optional<T>(device: &wgpu::Device, build: impl FnOnce() -> Result<T,String>) -> Result<T,String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = build();
    let error = futures_lite::future::block_on(scope.pop());
    match (result,error) { (Err(e),_) => Err(e), (Ok(_),Some(e)) => Err(e.to_string()), (Ok(v),None) => Ok(v) }
}
fn target(device: &wgpu::Device, label: &str, size: (u32,u32), format: wgpu::TextureFormat) -> wgpu::TextureView {
    device.create_texture(&wgpu::TextureDescriptor { label: Some(label),
        size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
    }).create_view(&Default::default())
}
fn uniform(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
}
fn reduced(size: (u32,u32), divisor: u32) -> (u32,u32) {
    // AirHaze.js:134-140 uses Math.round, not ceil for the quarter targets.
    (((size.0 + divisor/2)/divisor).max(1), ((size.1 + divisor/2)/divisor).max(1))
}

struct HazePipelines {
    march: Fullscreen, temporal: Fullscreen, mask: Fullscreen, blur: [Fullscreen;3], composite: Fullscreen, copy: Fullscreen,
}
impl HazePipelines {
    fn build(device: &wgpu::Device, g0: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32) -> Result<Self,String> {
        optional(device, || {
            let depth = if samples > 1 { DepthMs } else { Unfilterable };
            let common = [(2,Uniform),(3,depth),(4,Uniform)];
            let hdr = wgpu::TextureFormat::Rgba16Float;
            let red = wgpu::TextureFormat::R16Float;
            let p = |label: &'static str, src: &str, table: &[(u32, Kind)], fmt: wgpu::TextureFormat| Fullscreen::build(device,g0,label,src,table,fmt,samples);
            Ok(Self {
                march:p("Tidewater haze march",source!("AirHaze__march"),&[(2,Uniform),(3,depth),(4,Uniform),(5,Uniform),(6,DepthArray),(18,Texture),(19,Uniform)],hdr)?,
                temporal:p("Tidewater haze temporal",source!("AirHaze__temporal"),&[(2,Uniform),(3,depth),(4,Uniform),(7,Texture),(8,Texture)],hdr)?,
                mask:p("Tidewater haze sun mask",source!("AirHaze__mask"),&common,red)?,
                blur:[p("Tidewater haze blur 0",source!("AirHaze__blur0"),&[(2,Uniform),(7,Texture)],red)?,
                    p("Tidewater haze blur 1",source!("AirHaze__blur1"),&[(2,Uniform),(7,Texture)],red)?,
                    p("Tidewater haze blur 2",source!("AirHaze__blur2"),&[(2,Uniform),(7,Texture)],red)?],
                composite:p("Tidewater haze composite",source!("AirHaze__composite"),&[(0,Texture),(1,Uniform),(2,Uniform),(3,depth),(4,Uniform),(7,Texture),(8,Texture),(9,Texture),(10,Texture),(15,Uniform)],format)?,
                copy:p("Tidewater haze copy",source!("Post__tidewater_copy"),&[(10,Texture)],format)?,
            })
        })
    }
}
struct HazeTargets {
    size: (u32,u32), low: wgpu::TextureView, hist: [wgpu::TextureView;2], ss: [wgpu::TextureView;4],
    scratch: Option<((u32,u32),wgpu::TextureView)>, params: wgpu::Buffer, hc: usize, valid: bool,
    scene_size: Option<(u32,u32)>, frame: u32, sun_uv: [f32;2], pool: Option<(usize,f32)>,
}
impl HazeTargets {
    fn new(device: &wgpu::Device,size:(u32,u32)) -> Self {
        let half=reduced(size,2); let quarter=reduced(size,4);
        let hdr=|label|target(device,label,half,wgpu::TextureFormat::Rgba16Float);
        Self { size, low:hdr("Tidewater haze low"), hist:[hdr("Tidewater haze history 0"),hdr("Tidewater haze history 1")],
            ss:std::array::from_fn(|_|target(device,"Tidewater haze rays",quarter,wgpu::TextureFormat::R16Float)),
            scratch:None,params:uniform(device,"Tidewater haze params",48),hc:0,valid:false,scene_size:None,frame:0,sun_uv:[0.5,0.5],pool:None }
    }
    #[allow(clippy::too_many_arguments)]
    fn encode(&mut self, device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        p:&HazePipelines,post:&PostView,slot:&Slot,cam:&wgpu::Buffer,atlas:&wgpu::TextureView,env:&wgpu::Buffer,
        scene:&wgpu::TextureView,depth:&wgpu::TextureView,scene_size:(u32,u32),format:wgpu::TextureFormat,
        medium_copy:Option<(&wgpu::TextureView,&wgpu::TextureView)>,cloud:&(wgpu::TextureView,wgpu::Buffer),input:HazeInput<'_>) {
        use wgpu::BindingResource::TextureView as V;
        let smooth = |x:f32,lo:f32,hi:f32| { let t=((x-lo)/(hi-lo)).clamp(0.0,1.0); t*t*(3.0-2.0*t) };
        // AirHaze.js:145-192; camera world columns are the camera basis.
        self.frame=(self.frame+1)%1024;
        let l=Vec3::from_array(post.sun_dir); let m=post.params.cam_world;
        let vx=l.dot(Vec3::new(m[0][0],m[0][1],m[0][2]));
        let vy=l.dot(Vec3::new(m[1][0],m[1][1],m[1][2]));
        let vz=l.dot(Vec3::new(m[2][0],m[2][1],m[2][2]));
        let mut fade=0.0;
        if vz < -0.02 {
            let u=0.5+0.5*vx/-vz*post.params.proj[0]; let v=0.5-0.5*vy/-vz*post.params.proj[1];
            self.sun_uv=[u,v];
            fade=(1.0-smooth((u-0.5).abs().max((v-0.5).abs()),0.6,1.15))*smooth(-vz,0.02,0.25)*(1.0-smooth(l.y,0.3,0.75));
        }
        if post.camera_underwater { fade=0.0; }
        if input.history_reset || self.scene_size != Some(scene_size) || self.pool != Some((post.slot,post.plane)) { self.valid=false; }
        self.pool=Some((post.slot,post.plane)); self.scene_size=Some(scene_size);
        let params:[f32;12]=[1.6,1.0,1.0,self.frame as f32,self.sun_uv[0],self.sun_uv[1],fade,
            f32::from(medium_copy.is_some()),f32::from(self.valid),post.plane,f32::from(input.csm_enabled),OCEAN_UNITS_PER_METER];
        queue.write_buffer(&self.params,0,bytemuck::cast_slice(&params));
        queue.write_buffer(cam,0,bytemuck::bytes_of(&post.params));
        let frame=&slot.group0;
        p.march.draw(device,encoder,"Tidewater haze march",&self.low,frame,&[self.params.as_entire_binding(),V(depth),cam.as_entire_binding(),input.shadow_uniform.as_entire_binding(),V(input.shadow_depth),V(&cloud.0),cloud.1.as_entire_binding()]);
        p.temporal.draw(device,encoder,"Tidewater haze temporal",&self.hist[1-self.hc],frame,&[self.params.as_entire_binding(),V(depth),cam.as_entire_binding(),V(&self.low),V(&self.hist[self.hc])]);
        self.hc=1-self.hc; self.valid=true;
        if fade>0.001 {
            p.mask.draw(device,encoder,"Tidewater haze sun mask",&self.ss[0],frame,&[self.params.as_entire_binding(),V(depth),cam.as_entire_binding()]);
            for i in 0..3 { p.blur[i].draw(device,encoder,"Tidewater haze radial blur",&self.ss[i+1],frame,&[self.params.as_entire_binding(),V(&self.ss[i])]); }
        }
        // In the meniscus path reuse the existing scene copy target. Otherwise
        // a distinct scratch is required to avoid sampling the attachment.
        let medium=medium_copy.map_or(&self.low,|(m,_)|m);
        let dst=if let Some((_,copy))=medium_copy { self.scratch=None; copy } else {
            if self.scratch.as_ref().map(|(s,_)|*s)!=Some(scene_size) {
                self.scratch=Some((scene_size,target(device,"Tidewater haze scene scratch",scene_size,format)));
            }
            &self.scratch.as_ref().unwrap().1
        };
        p.composite.draw(device,encoder,"Tidewater haze composite",dst,frame,&[V(atlas),env.as_entire_binding(),self.params.as_entire_binding(),V(depth),cam.as_entire_binding(),V(&self.hist[self.hc]),V(&self.ss[3]),V(medium),V(scene),slot.clip.as_entire_binding()]);
        if medium_copy.is_none() { p.copy.draw(device,encoder,"Tidewater haze scene copy",scene,frame,&[V(dst)]); }
    }
}

struct LensPipelines { draw: Fullscreen, format: wgpu::TextureFormat }
impl LensPipelines {
    fn build(device:&wgpu::Device,g0:&wgpu::BindGroupLayout,format:wgpu::TextureFormat)->Result<Self,String> {
        optional(device,||Ok(Self { format,
            draw:Fullscreen::build(device,g0,"Tidewater lens drain",source!("LensDroplets"),&[(0,Uniform),(1,Texture)],format,1)?,
        }))
    }
}
struct LensTargets { key: ((u32,u32),wgpu::TextureFormat), sharp:wgpu::TextureView, params:wgpu::Buffer }
/// ShoreBreak's wet-glass film (`YT.update`, `$T.render`): leaving the water opens a sheet that drains off the
/// glass for `LENS_DRAIN` seconds. Spray-hit drops are not ported (no camera spray source in this renderer).
pub(super) struct Lens {
    enabled: bool, free_spectator: bool, immersed: bool,
    /// Seconds since the eye left the water; infinite when there is no drain to show.
    age:f32, depth:f32, seed:f32, pool:Option<(usize,f32)>,
    rng: Option<jka_render_core::effects::Rng>, targets:Option<LensTargets>,
}
impl Lens {
    fn new()->Self { Self{enabled:false,free_spectator:false,immersed:false,age:f32::INFINITY,depth:0.0,seed:0.0,pool:None,rng:None,targets:None} }
    fn reset(&mut self){self.immersed=false;self.age=f32::INFINITY;self.depth=0.0;self.pool=None;self.targets=None;}
    /// ShoreBreak gain: ramps in as the eye clears the surface.
    fn gain(&self)->f32 { let x=((LENS_GAIN_EDGE-self.depth)/LENS_GAIN_RANGE).clamp(0.0,1.0); x*x*(3.0-2.0*x) }
    fn draining(&self)->bool { self.age<LENS_DRAIN }
    /// `depth`: metres the eye is below the surface (negative above). Strict thresholds with hysteresis, as upstream.
    pub(super) fn update(&mut self,dt:f32,depth:Option<f32>,slot:usize,plane:f32){
        if !self.enabled { return; }
        if self.pool!=Some((slot,plane)) { self.reset(); self.pool=Some((slot,plane)); }
        let Some(depth)=depth else { self.reset(); return; };
        // A detached spectator has no body in the water: never wet the lens, and forget any pending drain.
        if self.free_spectator { self.reset(); self.pool=Some((slot,plane)); return; }
        // A long hitch restarts the film (upstream: gap > 0.6 s).
        let dt = if dt>0.6 { self.reset(); self.pool=Some((slot,plane)); 0.0 } else { dt };
        self.depth=depth;
        self.age+=dt;
        if depth>LENS_IMMERSED { self.immersed=true; self.age=f32::INFINITY; }
        else if self.immersed && depth<LENS_EXIT {
            self.immersed=false; self.age=0.0;
            let rng=self.rng.get_or_insert_with(||jka_render_core::effects::Rng::new(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64));
            self.seed=rng.flrand(0.0,1.0).min(1.0-f32::EPSILON)*73.0;
        }
        if !self.draining() { self.targets=None; }
    }
    fn source(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,size:(u32,u32),format:wgpu::TextureFormat,light:[f32;2])->Option<wgpu::TextureView>{
        if !self.enabled || !self.draining() || self.gain()<=0.001 {self.targets=None;return None;}
        let key=(size,format);
        if self.targets.as_ref().map(|t|t.key)!=Some(key){self.targets=Some(LensTargets{key,
            sharp:target(device,"Tidewater lens sharp",size,format),params:uniform(device,"Tidewater lens params",32)});}
        let t=self.targets.as_ref().unwrap();
        queue.write_buffer(&t.params,0,bytemuck::cast_slice(&[self.age,self.seed,size.0.max(1) as f32/size.1.max(1) as f32,self.gain(),light[0],light[1],0.0,0.0]));
        Some(t.sharp.clone())
    }
}

pub(super) struct Effects {
    identity:u64,haze_pipelines:Option<HazePipelines>, haze_failed:bool, haze:Option<HazeTargets>,
    lens_pipelines:Option<LensPipelines>, lens_failed:Option<wgpu::TextureFormat>,pub(super) lens:Lens,
}
impl Effects {
    pub(super) fn new()->Self { static ID:AtomicU64=AtomicU64::new(1); Self{identity:ID.fetch_add(1,Ordering::Relaxed),haze_pipelines:None,haze_failed:false,haze:None,lens_pipelines:None,lens_failed:None,lens:Lens::new()} }
    pub(super) fn no_view(&mut self){self.haze=None;self.lens.reset();}
    fn ensure(&mut self,jobs:&mut PipelineJobManager,device:&wgpu::Device,p:&Pipelines,haze:bool,lens:bool,output_format:wgpu::TextureFormat)->bool {
        if !haze {self.haze=None;jobs.cancel_slot(HAZE_JOB,0);} else if self.haze_pipelines.is_none() && !self.haze_failed {
            let key=PipelineJobKey::new(HAZE_JOB,0,hash_config(&(self.identity,p.format,p.samples)));
            if let Some(result)=jobs.take_ready::<Result<HazePipelines,String>>(key){match result{Ok(p)=>self.haze_pipelines=Some(p),Err(e)=>{self.haze_failed=true;eprintln!("[TIDEWATER] haze disabled: {e}");}}}
            else if !jobs.is_compiling(key){let d=device.clone();let g=p.group0.clone();let format=p.format;let samples=p.samples;jobs.request(key,"Tidewater haze",move||HazePipelines::build(&d,&g,format,samples));}
        }
        self.lens.enabled=lens;
        if !lens {self.lens.reset();jobs.cancel_slot(LENS_JOB,0);}
        else {
            if self.lens_pipelines.as_ref().is_some_and(|p|p.format!=output_format){self.lens_pipelines=None;self.lens.targets=None;}
            if self.lens_pipelines.is_none() && self.lens_failed!=Some(output_format){
                let key=PipelineJobKey::new(LENS_JOB,0,hash_config(&(self.identity,output_format)));
                if let Some(result)=jobs.take_ready::<Result<LensPipelines,String>>(key){match result{Ok(p)=>self.lens_pipelines=Some(p),Err(e)=>{self.lens_failed=Some(output_format);eprintln!("[TIDEWATER] lens disabled: {e}");}}}
                else if !jobs.is_compiling(key){let d=device.clone();let g=p.group0.clone();jobs.request(key,"Tidewater lens drain",move||LensPipelines::build(&d,&g,output_format));}
            }
        }
        (haze && self.haze_pipelines.is_some()) || (lens && self.lens_pipelines.is_some() && (self.lens.immersed || self.lens.draining()))
    }
}
impl TidewaterRenderer {
    pub(super) fn haze_before_waterline(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        scene:&wgpu::TextureView,depth:&wgpu::TextureView,size:(u32,u32),medium_copy:Option<(&wgpu::TextureView,&wgpu::TextureView)>,input:HazeInput<'_>)->bool {
        let (Some(post),Some(p),Some(atlas),Some(env))=(&self.post,&self.haze_lens.haze_pipelines,&self.environment_view,&self.environment_uniforms) else{return false;};
        let Some(slot)=self.slots[post.slot].as_ref().filter(|s|s.ready) else{return false;};
        // Upstream skips haze entirely for a submerged camera; don't dispatch an identity pass.
        if post.camera_underwater {self.haze_lens.haze=None;return false;}
        if self.haze_lens.haze.as_ref().map(|h|h.size)!=Some(input.output_size){self.haze_lens.haze=Some(HazeTargets::new(device,input.output_size));}
        self.haze_lens.haze.as_mut().unwrap().encode(device,queue,encoder,p,post,slot,&self.underwater_params,atlas,env,scene,depth,size,self.pipelines.format,medium_copy,&self.cloud,input);
        true
    }
}
impl OceanGpu {
    /// Early, before deciding whether a sampleable scene is needed this frame.
    pub fn prepare_tidewater_wp14(&mut self,jobs:&mut PipelineJobManager,device:&wgpu::Device,active:bool,haze_allowed:bool,format:wgpu::TextureFormat)->bool {
        let ab=self.settings.tidewater.ab;let active=active && self.backend()==4;
        let Some(r)=self.tidewater.as_mut() else{jobs.cancel_slot(HAZE_JOB,0);jobs.cancel_slot(LENS_JOB,0);return false;};
        r.haze_lens.ensure(jobs,device,&r.pipelines,active && haze_allowed && ab&HAZE_OFF==0,active && ab&LENS_OFF==0,format)
    }
    /// Late final-post source, only when there is water on the lens.
    pub fn tidewater_lens_source(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,size:(u32,u32),format:wgpu::TextureFormat)->Option<wgpu::TextureView>{
        if self.backend()!=4 || self.settings.tidewater.ab&LENS_OFF!=0{return None;}
        let r=self.tidewater.as_mut()?;let post=r.post.as_ref()?;
        if r.haze_lens.lens_pipelines.as_ref()?.format!=format{return None;}
        // Sun direction in camera space (glassSun.transformDirection(matrixWorldInverse)); the camera basis is cam_world.
        let (l,m)=(Vec3::from_array(post.sun_dir),post.params.cam_world);
        let light=[l.dot(Vec3::new(m[0][0],m[0][1],m[0][2])),l.dot(Vec3::new(m[1][0],m[1][1],m[1][2]))];
        r.haze_lens.lens.source(device,queue,size,format,light)
    }
    /// A free-fly spectator has no body in the water: no lens drain.
    pub fn set_free_spectator(&mut self,free:bool){
        if let Some(r)=self.tidewater.as_mut(){r.haze_lens.lens.free_spectator=free;}
    }
    pub fn draw_tidewater_lens(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,output:&wgpu::TextureView){
        let Some(r)=self.tidewater.as_ref() else{return;};
        let (Some(p),Some(t))=(&r.haze_lens.lens_pipelines,&r.haze_lens.lens.targets) else{return;};
        let g0=&r.res.sim_group0;use wgpu::BindingResource::TextureView as V;
        p.draw.draw(device,encoder,"Tidewater lens drain",output,g0,&[t.params.as_entire_binding(),V(&t.sharp)]);
    }
}
