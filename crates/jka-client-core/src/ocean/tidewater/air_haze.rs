//! WP14: AirHaze.js, the marine air between the eye and what it sees, with its sun shafts. One for every water: the
//! renderer owns it, the Tidewater ocean hands it its own frame and sky, the other waters go through `over_water`.
//! (That package's lens droplets: `ocean::lens_drain`.)
use super::*;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};

const HAZE_JOB: &str = "tidewater-air-haze";
/// Its part of the Tidewater group 0: the frame block, a repeating and a clamping sampler.
const HAZE_GROUP0: [u32; 3] = [0, 1, 2];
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
        let groups: &[&[u32]] = &[&HAZE_GROUP0, &ids];
        let defines = [ ("TW_DEPTH_SAMPLES".into(), samples.to_string()),
            ("TW_HZ_MOON".into(), "0".into()), ("TW_HZ_CLOUDS".into(), "0".into()),
            ("TW_HZ_TERRAIN".into(), "0".into()), ("TW_NO_POOL_CLIP".into(), "1".into()) ].into();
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
    config: (wgpu::TextureFormat, u32),
    frame: wgpu::Buffer, camera: wgpu::Buffer, group0: wgpu::BindGroup,
    /// All zero: no cloud shade.
    no_cloud: (wgpu::TextureView, wgpu::Buffer),
    march: Fullscreen, temporal: Fullscreen, mask: Fullscreen, blur: [Fullscreen;3], composite: Fullscreen, copy: Fullscreen,
}
impl HazePipelines {
    fn build(device: &wgpu::Device, (format, samples): (wgpu::TextureFormat, u32)) -> Result<Self,String> {
        optional(device, || {
            let visibility = wgpu::ShaderStages::VERTEX_FRAGMENT;
            let sampler = |binding| wgpu::BindGroupLayoutEntry { binding, visibility,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
            let g0 = &device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Air haze frame"),
                entries: &[layout_entry(0, Uniform, visibility), sampler(1), sampler(2)] });
            let frame = uniform(device, "Air haze frame", std::mem::size_of::<Frame>() as u64);
            let samplers = samplers(device);
            let group0 = group(device, "Air haze frame", g0, &[frame.as_entire_binding(),
                wgpu::BindingResource::Sampler(&samplers[0]), wgpu::BindingResource::Sampler(&samplers[1])]);
            let depth = if samples > 1 { DepthMs } else { Unfilterable };
            let common = [(2,Uniform),(3,depth),(4,Uniform)];
            let hdr = wgpu::TextureFormat::Rgba16Float;
            let red = wgpu::TextureFormat::R16Float;
            let p = |label: &'static str, src: &str, table: &[(u32, Kind)], fmt: wgpu::TextureFormat| Fullscreen::build(device,g0,label,src,table,fmt,samples);
            Ok(Self {
                config: (format, samples), frame, camera: uniform(device, "Air haze camera", std::mem::size_of::<HazeCamera>() as u64), group0,
                no_cloud: no_cloud_shadow(device),
                march:p("Tidewater haze march",source!("AirHaze__march"),&[(2,Uniform),(3,depth),(4,Uniform),(5,Uniform),(6,DepthArray),(18,Texture),(19,Uniform)],hdr)?,
                temporal:p("Tidewater haze temporal",source!("AirHaze__temporal"),&[(2,Uniform),(3,depth),(4,Uniform),(7,Texture),(8,Texture)],hdr)?,
                mask:p("Tidewater haze sun mask",source!("AirHaze__mask"),&common,red)?,
                blur:[p("Tidewater haze blur 0",source!("AirHaze__blur0"),&[(2,Uniform),(7,Texture)],red)?,
                    p("Tidewater haze blur 1",source!("AirHaze__blur1"),&[(2,Uniform),(7,Texture)],red)?,
                    p("Tidewater haze blur 2",source!("AirHaze__blur2"),&[(2,Uniform),(7,Texture)],red)?],
                composite:p("Tidewater haze composite",source!("AirHaze__composite"),&[(0,Texture),(1,Uniform),(2,Uniform),(3,depth),(4,Uniform),(7,Texture),(8,Texture),(9,Texture),(10,Texture)],format)?,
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
        p:&HazePipelines,view:HazeView<'_>,scene:&wgpu::TextureView,depth:&wgpu::TextureView,scene_size:(u32,u32),
        medium_copy:Option<(&wgpu::TextureView,&wgpu::TextureView)>,input:HazeInput<'_>) {
        use wgpu::BindingResource::TextureView as V;
        let f=view.frame;
        let smooth = |x:f32,lo:f32,hi:f32| { let t=((x-lo)/(hi-lo)).clamp(0.0,1.0); t*t*(3.0-2.0*t) };
        // AirHaze.js:145-192; camera world columns are the camera basis.
        self.frame=(self.frame+1)%1024;
        let l=Vec3::from_array(f.sun_dir); let m=f.inv_view;
        let vx=l.dot(Vec3::new(m[0][0],m[0][1],m[0][2]));
        let vy=l.dot(Vec3::new(m[1][0],m[1][1],m[1][2]));
        let vz=l.dot(Vec3::new(m[2][0],m[2][1],m[2][2]));
        let proj=[f.proj[0][0],f.proj[1][1],f.near,f.far];
        let mut fade=0.0;
        if vz < -0.02 {
            let u=0.5+0.5*vx/-vz*proj[0]; let v=0.5-0.5*vy/-vz*proj[1];
            self.sun_uv=[u,v];
            fade=(1.0-smooth((u-0.5).abs().max((v-0.5).abs()),0.6,1.15))*smooth(-vz,0.02,0.25)*(1.0-smooth(l.y,0.3,0.75));
        }
        if input.history_reset || self.scene_size != Some(scene_size) || self.pool != Some(view.pool) { self.valid=false; }
        self.pool=Some(view.pool); self.scene_size=Some(scene_size);
        let params:[f32;12]=[1.6,1.0,1.0,self.frame as f32,self.sun_uv[0],self.sun_uv[1],fade,
            f32::from(medium_copy.is_some()),f32::from(self.valid),view.pool.1,f32::from(input.csm_enabled),OCEAN_UNITS_PER_METER];
        queue.write_buffer(&self.params,0,bytemuck::cast_slice(&params));
        queue.write_buffer(&p.frame,0,bytemuck::bytes_of(f));
        queue.write_buffer(&p.camera,0,bytemuck::bytes_of(&HazeCamera{cam_world:m,cam_pos:f.camera_pos,lens_distance:f.near,proj}));
        let (frame,cam)=(&p.group0,&p.camera);
        let (cloud_map,cloud)=view.cloud.unwrap_or((&p.no_cloud.0,&p.no_cloud.1));
        p.march.draw(device,encoder,"Tidewater haze march",&self.low,frame,&[self.params.as_entire_binding(),V(depth),cam.as_entire_binding(),input.shadow_uniform.as_entire_binding(),V(input.shadow_depth),V(cloud_map),cloud.as_entire_binding()]);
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
                self.scratch=Some((scene_size,target(device,"Tidewater haze scene scratch",scene_size,p.config.0)));
            }
            &self.scratch.as_ref().unwrap().1
        };
        p.composite.draw(device,encoder,"Tidewater haze composite",dst,frame,&[V(view.sky.0),view.sky.1.as_entire_binding(),self.params.as_entire_binding(),V(depth),cam.as_entire_binding(),V(&self.hist[self.hc]),V(&self.ss[3]),V(medium),V(scene)]);
        if medium_copy.is_none() { p.copy.draw(device,encoder,"Tidewater haze scene copy",scene,frame,&[V(dst)]); }
    }
}

/// `HazeCamera` in tw_haze_common.slang.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HazeCamera { cam_world: [[f32; 4]; 4], cam_pos: [f32; 3], lens_distance: f32, proj: [f32; 4] }

/// The water whose air this is: its frame (metres, the water's plane at 0), pool and plane, sky atlas and cloud shade.
#[derive(Clone, Copy)]
pub(super) struct HazeView<'a> {
    pub(super) frame: &'a Frame,
    pub(super) pool: (usize, f32),
    pub(super) sky: (&'a wgpu::TextureView, &'a wgpu::Buffer),
    pub(super) cloud: Option<(&'a wgpu::TextureView, &'a wgpu::Buffer)>,
}

/// A water without a Tidewater frame: a lake or stock water.
pub struct OpenWater<'a> {
    pub camera: &'a crate::camera::Camera,
    /// Render height of its surface.
    pub plane: f32,
    pub sun: ::blue_water_sky::CelestialLight,
    /// The live sky, else the map's skybox.
    pub sky: Option<&'a ::blue_water_sky::EnvironmentMap>,
    pub sky_faces: Option<[&'a wgpu::TextureView; 6]>,
    pub cloud: Option<&'a ::blue_water_clouds::CloudShadow>,
}

#[derive(Default)]
pub struct AirHaze {
    pipelines: Option<HazePipelines>,
    failed: Option<(wgpu::TextureFormat, u32)>,
    targets: Option<HazeTargets>,
    /// The map's skybox as an atlas, baked from these faces.
    map_sky: Option<(MapEnvironment, [wgpu::TextureView; 6])>,
    previous: Option<PreviousView>,
}
impl AirHaze {
    /// Early, before deciding whether a sampleable scene is needed this frame. True when the haze draws.
    pub fn prepare(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat,
        samples: u32, active: bool) -> bool {
        if !active {
            (self.targets, self.map_sky, self.previous) = (None, None, None);
            jobs.cancel_slot(HAZE_JOB, 0);
            return false;
        }
        let config = (format, samples);
        if self.pipelines.as_ref().is_some_and(|p| p.config == config) { return true; }
        (self.pipelines, self.targets) = (None, None);
        if self.failed == Some(config) { return false; }
        let key = PipelineJobKey::new(HAZE_JOB, 0, hash_config(&config));
        match jobs.take_ready::<Result<HazePipelines, String>>(key) {
            Some(Ok(p)) => self.pipelines = Some(p),
            Some(Err(error)) => { self.failed = Some(config); eprintln!("[WATER] sea haze disabled: {error}"); }
            None if jobs.is_compiling(key) => {}
            None if jobs.is_failed(key) => self.failed = Some(config),
            None => { let d = device.clone(); jobs.request(key, "Sea haze", move || HazePipelines::build(&d, config)); }
        }
        self.pipelines.is_some()
    }

    /// Lays the haze over `scene`, or with `medium_copy` (the lens medium and the scene copy) into that copy.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        view: HazeView<'_>, scene: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32),
        medium_copy: Option<(&wgpu::TextureView, &wgpu::TextureView)>, input: HazeInput<'_>) -> bool {
        let Some(p) = self.pipelines.as_ref() else { return false };
        // Upstream skips haze entirely for a submerged camera; don't dispatch an identity pass.
        if view.frame.camera_underwater > 0.5 { self.targets = None; return false; }
        if self.targets.as_ref().is_some_and(|t| t.size != input.output_size) { self.targets = None; }
        self.targets.get_or_insert_with(|| HazeTargets::new(device, input.output_size))
            .encode(device, queue, encoder, p, view, scene, depth, size, medium_copy, input);
        true
    }

    /// The haze over a lake or stock water, for an eye above it.
    #[allow(clippy::too_many_arguments)]
    pub fn over_water(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        water: OpenWater<'_>, scene: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), input: HazeInput<'_>) {
        if self.pipelines.is_none() { return; }
        if water.sky.is_none() {
            let Some(faces) = water.sky_faces else { return };
            let kept = faces.map(Clone::clone);
            if self.map_sky.as_ref().is_none_or(|(_, baked)| *baked != kept) {
                let mut environment = self.map_sky.take().map_or_else(|| MapEnvironment::new(device), |(environment, _)| environment);
                environment.bake(device, encoder, faces);
                self.map_sky = Some((environment, kept));
            }
            if let Some((sky, _)) = &self.map_sky { write_map_sky(queue, sky, &water.sun); }
        } else { self.map_sky = None; }
        let still = super::super::original_surface::surface_camera(water.camera, water.plane, size.0, size.1, [0.0; 2], 0.0, 0.0, 0);
        let mut frame = Frame::defaults();
        let now = frame.set_view(&still, &still, self.previous, [0.0; 2]);
        frame.sun_dir = water.sun.direction.to_array();
        frame.sun_color = (water.sun.color * water.sun.intensity).to_array();
        self.previous = Some(now);
        let map_sky = self.map_sky.take();
        let sky = water.sky.map(|sky| (&sky.view, &sky.uniforms))
            .or(map_sky.as_ref().map(|(sky, _)| (&sky.map.view, &sky.map.uniforms)));
        if let Some(sky) = sky {
            self.draw(device, queue, encoder, HazeView { frame: &frame, pool: (0, water.plane), sky,
                cloud: water.cloud.map(|cloud| (&cloud.view, &cloud.uniforms)) }, scene, depth, size, None, input);
        }
        self.map_sky = map_sky;
    }
}

impl TidewaterRenderer {
    pub(super) fn haze_view(&self) -> Option<HazeView<'_>> {
        let post = self.post.as_ref()?;
        self.slots[post.slot].as_ref().filter(|slot| slot.ready)?;
        Some(HazeView { frame: &post.frame, pool: (post.slot, post.plane),
            sky: (self.environment_view.as_ref()?, self.environment_uniforms.as_ref()?),
            cloud: Some((&self.cloud.0, &self.cloud.1)) })
    }
}
