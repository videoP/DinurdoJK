//! Live RC frame dispatcher: raw diagnostic or experimental shaded BSP bounce.
//! Existing direct-light backend is retained.
use super::{Cascades, Config, emitters::{EmitterList, TransientCalibration},
    receivers::Receivers, rigid_scene::RigidScene, static_scene::StaticScene,
    trace::{self, Sources, Tracer}};
use crate::{renderer::{TransientLight, lighting::ray_tracing::RayTracedShadowResources}, scene::DirectionalSun};
use wgpu::util::DeviceExt;

/// (render size, target format, shaded receiver path, [probe spacing, base
/// directions per axis, cascades, base interval f32 bits, interval growth,
/// depth-aware interpolation, method (0 SPWI, 1 Split RC), split grid f32
/// bits, split log2 base probes]). Any change rebuilds the cascade storage.
/// Atlas extent (method 4) or UV density (method 5), then shaded GI source
/// selection. Source changes must not retain the previous bounce history.
pub(in crate::renderer) type PreviewKey = ([u32;2], wgpu::TextureFormat, bool, [u32;10], u32, u8);
pub(in crate::renderer) struct PreviewCache {
    pub key: PreviewKey,
    pub preview: Option<Preview>,
    pub atlas_map: Option<wgpu::Buffer>,
}
impl PreviewCache {
    pub(in crate::renderer) fn new(device: &wgpu::Device, queue: &wgpu::Queue, adapter: &wgpu::Adapter, key: PreviewKey, bake: Option<super::rnm_bake::BakeSource>, world: Option<&crate::renderer::WorldGpu>) -> Self {
        let [spacing,dim,levels,interval0,growth,depth_aware,method,..]=key.3;
        let validation = (method >= 3).then(|| device.push_error_scope(wgpu::ErrorFilter::Validation));
        let result = Preview::new(device, queue, adapter, key.0, key.1, key.2, key.3, key.4, bake, world);
        let result = match validation.and_then(|scope| crate::renderer::block_on(scope.pop())) {
            Some(error) => Err(format!("surfel GI pipeline setup failed: {error}")),
            None => result,
        };
        let preview = match result {
            Ok(preview) if method==1 => { eprintln!("[RC] split radiance cascades ready: {}x{}",key.0[0],key.0[1]); Some(preview) },
            Ok(preview) if method>=2 => Some(preview),
            Ok(preview) => { eprintln!("[RC] cascades ready: {}x{}, {levels} cascades, {spacing}px probe spacing, {dim}x{dim} base directions, interval {:.2} units x{growth}, depth-aware {depth_aware}",key.0[0],key.0[1],f32::from_bits(interval0)); Some(preview) },
            Err(error) => { eprintln!("[RC] preview unavailable: {error}"); None },
        };
        Self { key, preview, atlas_map: None }
    }
}

enum Method {
    Spwi(Cascades),
    Split(super::split::Split),
    Bake(super::rnm_bake::RnmBake),
    Cached(super::cached_bake::CachedBake),
    Surfel(crate::renderer::lighting::surfel_gi::live::Live),
}
pub(super) struct SinglePreview {
    method: Method,
    /// None in surfel atlas modes: placement reads the prepass directly.
    receivers: Option<Receivers>,
    tracer: Option<Tracer>,
    black_sky: wgpu::TextureView,
    sky: super::sky_bake::SkyBake,
    display_pipeline: wgpu::RenderPipeline,
    display_params: wgpu::Buffer,
    pub(super) forward: Option<super::forward::Forward>,
    last_error: Option<String>,
    last_skipped: Option<usize>,
    /// World-to-clip and camera of the frame whose receiver images `forward`
    /// holds; consumed by the next frame's FEEDBACK bounce.
    history: Option<([[f32;4];4],[f32;3])>,
}
impl SinglePreview {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, adapter: &wgpu::Adapter, size: [u32;2], format: wgpu::TextureFormat, shaded: bool, quality: [u32;10], atlas_setting: u32,
        bake: Option<super::rnm_bake::BakeSource>, world: Option<&crate::renderer::WorldGpu>, world_contributes: bool) -> Result<Self,String> {
        // Full resolution receiver + output, sparse screen-space cascade probes.
        // Cap allocations before creating pipelines; 4K can exceed binding limits.
        let atlas_mode = quality[6] >= 4;
        let tracer = if quality[6]>=3 {None} else {Some(Tracer::new(device)?)};
        let receivers = if atlas_mode { None }
            else { Some(Receivers::new(device,size,128*1024*1024).map_err(str::to_owned)?) };
        let method = if quality[6]>=3 {
            use crate::renderer::lighting::surfel_gi::live::{AtlasSource, Live};
            if atlas_mode && !shaded { return Err("surfel atlas requires shaded mode (r_rcDebug 0)".into()); }
            let atlas_source = match quality[6] {
                4 => Some(AtlasSource::Lightmap(bake.ok_or("surfel atlas: this map has no lightmap receivers")?, atlas_setting)),
                5 => Some(AtlasSource::Material(world.ok_or("material GI: no BSP world")?, atlas_setting)),
                _ => None,
            };
            let probe_source = bake.or_else(|| world.and_then(|world| {
                let grid = world.entity_light_grid.as_ref()?.layout();
                Some(super::rnm_bake::BakeSource { triangles: &[], sizes: &[], visibility: world.visibility.as_ref(), grid: Some(grid) })
            }));
            Method::Surfel(Live::new(device,queue,adapter,size,shaded,atlas_source,probe_source)?)
        } else if quality[6]==2 {
            if !shaded { return Err("the lightmap bake (r_rcMethod 2) has no raw preview; use r_rcWorldBounce".into()); }
            let source=bake.ok_or("lightmap bake: this map has no lightmap receivers")?;
            if atlas_setting==1 {
                Method::Cached(super::cached_bake::CachedBake::new(device,source,world.ok_or("cached World GI needs a BSP world")?)?)
            } else {Method::Bake(super::rnm_bake::RnmBake::new(device,source)?)}
        } else if quality[6]==1 {
            Method::Split(super::split::Split::new(device,super::split::SplitConfig {
                screen:size, log2_probes:quality[8], base_grid_size:f32::from_bits(quality[7]), cascades:4,
            })?)
        } else { Method::Spwi(Cascades::new(device,Config {
            screen:size, base_spacing:quality[0], base_ray_dim:quality[1], levels:quality[2],
            // Default: upstream DX12 RC3DSettings::rayLength0 = 5 MiniEngine
            // units (cm) in map units (inches), growing x4 per cascade
            // (rayScalingFactor). rc_3d instead doubles the interval per
            // cascade. r_rcInterval0 / r_rcIntervalScale select either.
            base_range:f32::from_bits(quality[3]), range_scale:quality[4] as f32, normal_bias:0.5, depth_aware:quality[5]!=0,
            max_bytes:1024*1024*1024,
        }).map_err(|e| format!("{e} (try a larger r_rcProbeSpacing, fewer r_rcRayDim or r_rcCascades)"))?) };
        // Used when the sky source is off or the map has no skybox; the
        // tracer's static bind-group layout still needs a typed texture.
        let sky = device.create_texture(&wgpu::TextureDescriptor {
            label:Some("RC unused sky"), size:wgpu::Extent3d{width:1,height:1,depth_or_array_layers:1},
            mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,
            format:super::sky_bake::FORMAT,usage:wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[],
        });
        let black_sky = sky.create_view(&Default::default());
        let sky = super::sky_bake::SkyBake::new(device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label:Some("RC raw irradiance preview"),source:wgpu::ShaderSource::Wgsl(include_str!("preview.wgsl").into()),
        });
        let buffer = crate::renderer::screen_slang::buffer;
        let display_layout = crate::renderer::screen_slang::single_group_layout(device, "RC preview display",
            wgpu::ShaderStages::FRAGMENT,
            &[buffer(wgpu::BufferBindingType::Uniform), buffer(wgpu::BufferBindingType::Storage { read_only: true })]);
        let display_pipeline = crate::renderer::screen_slang::render(device, crate::renderer::screen_slang::ScreenShader::RcPreview, &wgpu::RenderPipelineDescriptor {
            label:Some("RC raw irradiance preview"),layout:Some(&display_layout),
            vertex:wgpu::VertexState{module:&shader,entry_point:Some("vs"),buffers:&[],compilation_options:Default::default()},
            fragment:Some(wgpu::FragmentState{module:&shader,entry_point:Some("fs"),targets:&[Some(wgpu::ColorTargetState {
                format,blend:None,write_mask:wgpu::ColorWrites::ALL,
            })],compilation_options:Default::default()}),
            primitive:Default::default(),depth_stencil:None,multisample:Default::default(),multiview_mask:None,
            cache:crate::pipeline_cache::get().as_ref(),
        });
        let params=[size[0],size[1],u32::from(!format.is_srgb()),0];
        let display_params=device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label:Some("RC preview display params"),contents:bytemuck::cast_slice(&params),usage:wgpu::BufferUsages::UNIFORM,
        });
        let mode = if atlas_mode { quality[6] as f32 } else if matches!(method, Method::Bake(_) | Method::Cached(_)) { 3.0 } else { 2.0 };
        let forward_size = if atlas_mode { [1,1] } else { size };
        let (atlas_layout, material_images, probe_volume) = match &method {
            Method::Surfel(surfel) => (surfel.atlas_layout(), surfel.material_images(), surfel.probe_volume()),
            Method::Cached(bake) => (bake.atlas_layout(),None,None),
            _ => ([0;4], None, None),
        };
        let forward = if shaded && !matches!(&method,Method::Cached(_)) { Some(super::forward::Forward::new(device,forward_size,mode,atlas_layout,material_images,probe_volume,false,world_contributes)?) } else { None };
        Ok(Self { method, receivers, tracer, black_sky, sky, display_pipeline, display_params, forward, last_error:None,last_skipped:None,history:None })
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn record(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        screen:Option<(&wgpu::TextureView,&wgpu::TextureView)>,inverse_vp:[[f32;4];4],
        scene:&StaticScene,rt:&RayTracedShadowResources,rigid:Option<&RigidScene>,mode:u8,
        camera_pos_time:[f32;4],celestial:Option<DirectionalSun>,night:bool,
        lights:&[TransientLight],lamps:&[crate::renderer::lighting::surfel_gi::live::RcLamp],brightness:f32,
        sky_source:Option<super::sky_bake::SkySource>,sky_scale:f32, entity_probes_enabled:bool,
        surfel_ray_budget:u32,
        timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)) -> Option<wgpu::Buffer> {
        let mut flags=0;
        if mode&1!=0 { flags|=trace::LOCAL_DIRECT; }
        if mode&2!=0 { flags|=trace::LOCAL_BOUNCE; }
        if mode&4!=0 { flags|=if night { trace::MOON_BOUNCE } else { trace::SUN_BOUNCE }; }
        if mode&8!=0 { flags|=trace::EMISSION; }
        // Mode 32: multi-bounce. Split RC reads its own world-space cache at
        // hits (Chandra sample_secondary + secondary rays); SPWI reads the
        // previous frame's shaded receivers.
        let surfel = matches!(self.method, Method::Surfel(_));
        let split = matches!(self.method, Method::Split(_) | Method::Bake(_) | Method::Cached(_));
        if split && mode&32!=0 { flags|=trace::CACHE_SECONDARY; }
        let feedback = (!split && !surfel && mode&32!=0).then_some(()).and(self.forward.as_ref()).zip(self.history);
        if feedback.is_some() { flags|=trace::FEEDBACK; }
        let history = feedback.map(|(forward,(view_projection,camera))| {
            let (light,receiver) = forward.images();
            trace::History { light, receiver, view_projection, camera }
        });
        // Mode 16: sky radiance on outermost-cascade misses.
        let sky_source=sky_source.filter(|_| mode&16!=0);
        if sky_source.is_some() { flags|=trace::SKY; }
        let (direction,irradiance)=celestial.map_or(([0.0;4],[0.0;4]),|sun| {
            let dir= -glam::Vec3::from_array(sun.direction).normalize_or_zero();
            // The world shader displays a sunlit surface as albedo * (color *
            // intensity / 255) with no 1/pi, so that value is irradiance / pi.
            // RC's Lambertian hits divide by pi, so pass physical irradiance.
            let rgb=glam::Vec3::from_array(sun.color)*(sun.intensity.max(0.0)/255.0*std::f32::consts::PI);
            ([dir.x,dir.y,dir.z,131072.0],[rgb.x,rgb.y,rgb.z,0.0])
        });
        let emitters=if !surfel && mode&3!=0 && brightness.is_finite() && brightness>0.0 {
            // Deliberate provisional calibration in world units: these are
            // finite luminous proxies, not legacy attenuation radii. The raw
            // view is intended to expose undersampling and scale issues.
            EmitterList::from_transients(lights,TransientCalibration {
                saber_radius:2.0,point_radius:4.0,radiance_gain:brightness,
            }).unwrap_or_default()
        } else { EmitterList::default() };
        if self.last_skipped!=Some(emitters.skipped) {
            if emitters.skipped!=0 { eprintln!("[RC] omitted {} finite emitters (unsupported or cap)",emitters.skipped); }
            self.last_skipped=Some(emitters.skipped);
        }
        let sources=Sources {
            flags,camera_pos_time,
            sun_direction:if night {[0.0;4]} else {direction},
            sun_irradiance:if night {[0.0;4]} else {irradiance},
            moon_direction:if night {direction} else {[0.0;4]},
            moon_irradiance:if night {irradiance} else {[0.0;4]},
            surface_bias:0.5,sky_gain:if sky_source.is_some() {sky_scale} else {0.0},local_bounce_samples:2,sky_bounce_samples:1,sky_trace_distance:131072.0,
        };
        if matches!(self.method,Method::Bake(_) | Method::Cached(_)) {
            // Fixed map fixtures only, packed in the existing emitter binding
            // with the RNM-only MAP_LAMPS discriminator.
            let mut fixtures:Vec<_>=lamps.iter().map(|l|super::emitters::Emitter{
                start_radius:[l.position[0],l.position[1],l.position[2],l.radius],
                end_pad:l.emitter,radiance:[l.bake_rgb[0]*std::f32::consts::PI,l.bake_rgb[1]*std::f32::consts::PI,l.bake_rgb[2]*std::f32::consts::PI,l.bake_spread],
                quad:l.bake_quad.map_or([0.0;4],|q|[q.axis_x[0],q.axis_x[1],q.axis_x[2],q.half_y]),
            }).collect();
            // The source list is stable even if its extraction order changes.
            fixtures.sort_unstable_by(|a,b|bytemuck::bytes_of(a).cmp(bytemuck::bytes_of(b)));
            let sky_hash=match sky_source {
                Some(super::sky_bake::SkySource::Faces(id,_) | super::sky_bake::SkySource::Atmosphere(id,_))=>id,
                Some(super::sky_bake::SkySource::Uniform(id,rgb))=>super::cached_world::hash_bytes(id,bytemuck::cast_slice(&rgb)),
                None=>0,
            };
            let sky=match sky_source {Some(source)=>self.sky.view(device,encoder,source),None=>&self.black_sky};
            let tracer=self.tracer.as_ref().expect("RC bake tracer");
            let ready=match &mut self.method {
                Method::Cached(bake)=>bake.record(device,queue,encoder,tracer,scene,rt,rigid,sky,sources,&fixtures,sky_hash,surfel_ray_budget,timer),
                Method::Bake(bake)=>match tracer.record_bake(device,encoder,bake,scene,rt,rigid,sky,sources,&fixtures,sky_hash,131_072,timer) {
                    Ok(())=>{self.last_error=None;true},Err(error)=>{if self.last_error.as_ref()!=Some(&error){eprintln!("[RC] frame skipped: {error}");}self.last_error=Some(error);false}
                },_=>unreachable!(),
            };
            return if ready {self.receivers.as_ref().map(|r|r.buffer().clone())}else{None};
        }
        let Some((depth,normals)) = screen else { return None };
        let receivers=self.receivers.as_ref().map(|r| r.record(device,encoder,depth,normals,inverse_vp));
        let sky=match sky_source {
            Some(source)=>self.sky.view(device,encoder,source),
            None=>&self.black_sky,
        };
        use crate::renderer::lighting::surfel_gi::live::SurfelReceivers;
        let result = match (&mut self.method, receivers) {
            (Method::Spwi(cascades), Some(receivers)) => self.tracer.as_ref().expect("RC interval tracer").record(device,encoder,cascades,receivers,scene,rt,rigid,sky,sources,&emitters.emitters,history),
            (Method::Split(split), Some(receivers)) => self.tracer.as_ref().expect("RC split tracer").record_split(device,encoder,split,receivers,scene,rt,rigid,sky,sources,&emitters.emitters,timer),
            (Method::Surfel(surfel), receivers) => {
                let receivers = receivers.map_or(SurfelReceivers::Prepass(depth,normals), SurfelReceivers::Buffer);
                surfel.record(device,encoder,receivers,inverse_vp,scene,rt,sky,mode,self.forward.as_ref().map(super::forward::Forward::images),sources,lights,lamps,brightness,entity_probes_enabled,surfel_ray_budget,timer)
            },
            (Method::Spwi(_) | Method::Split(_), None) => Err("RC receivers were not allocated".into()),
            (Method::Bake(_) | Method::Cached(_), _) => unreachable!("handled above"),
        };
        match result {
            Ok(output)=>{
                self.last_error=None;
                if let (Some(forward), Some(receivers)) = (self.forward.as_ref().filter(|_| !surfel), self.receivers.as_ref()) {
                    forward.pack(device, encoder, receivers.buffer(), output, camera_pos_time);
                    let view_projection = glam::Mat4::from_cols_array_2d(&inverse_vp).inverse();
                    self.history = view_projection.is_finite().then(|| (view_projection.to_cols_array_2d(),
                        [camera_pos_time[0],camera_pos_time[1],camera_pos_time[2]]));
                }
                Some(output.clone())
            },
            Err(error)=>{
                self.history=None;
                if self.last_error.as_ref()!=Some(&error) { eprintln!("[RC] frame skipped: {error}"); }
                self.last_error=Some(error); None
            },
        }
    }

    pub(super) fn surfel(&self) -> Option<&crate::renderer::lighting::surfel_gi::live::Live> {
        match &self.method { Method::Surfel(live)=>Some(live), _=>None }
    }
    pub(super) fn invalidate_surfel(&mut self) {
        if let Method::Surfel(live)=&mut self.method { live.invalidate(); }
    }

    /// Page-set identity and views for the RNM or texture-space surfel receiver.
    pub(in crate::renderer) fn bake_pages(&self) -> Option<(u64, &[crate::renderer::GpuImage])> {
        match &self.method {
            Method::Bake(bake) => Some(bake.pages()),
            Method::Cached(bake) => bake.pages(),
            Method::Surfel(surfel) => surfel.atlas_pages(),
            _ => None,
        }
    }

    pub(in crate::renderer) fn entity_probe_volume(&self) -> Option<(&wgpu::TextureView,&wgpu::Buffer)> {
        match &self.method { Method::Surfel(surfel) => surfel.entity_probe_volume(), _ => None }
    }

    /// The bake's model probe volume once it may replace the lightgrid volume.
    pub(in crate::renderer) fn bake_probe_volume(&self) -> Option<(u64, &wgpu::TextureView, &wgpu::Buffer)> {
        match &self.method { Method::Bake(bake) => bake.probe_volume(), Method::Cached(bake)=>bake.probes(), _ => None }
    }

    pub(in crate::renderer) fn forward_group(&mut self, device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout, lean: &wgpu::BindGroupLayout,
        world: &crate::renderer::world::types::WorldGpu,
        lighting: &wgpu::Buffer, pbr: &wgpu::Buffer) -> Option<wgpu::BindGroup> {
        self.forward.as_mut().map(|forward| forward.bind_group(device,layout,lean,world,lighting,pbr))
    }

    pub(in crate::renderer) fn display(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,
        target:&wgpu::TextureView,output:&wgpu::Buffer) {
        let group=device.create_bind_group(&wgpu::BindGroupDescriptor {
            label:Some("RC preview bindings"),layout:&self.display_pipeline.get_bind_group_layout(0),
            entries:&[wgpu::BindGroupEntry{binding:0,resource:self.display_params.as_entire_binding()},
                wgpu::BindGroupEntry{binding:1,resource:output.as_entire_binding()}],
        });
        let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label:Some("RC raw irradiance display"),color_attachments:&[Some(wgpu::RenderPassColorAttachment {
                view:target,depth_slice:None,resolve_target:None,
                ops:wgpu::Operations{load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store:wgpu::StoreOp::Store},
            })],..Default::default()
        });
        pass.set_pipeline(&self.display_pipeline);pass.set_bind_group(0,&group,&[]);pass.draw(0..3,0..1);
    }
}

/// The source-split path is deliberately limited to lightmap surfels. Older
/// experimental methods retain their previous combined-cache behavior.
pub(in crate::renderer) enum Preview {
    Single(SinglePreview),
    Hybrid(super::hybrid::Hybrid),
}
impl Preview {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, adapter: &wgpu::Adapter, size: [u32;2], format: wgpu::TextureFormat, shaded: bool, quality: [u32;10], atlas_setting: u32,
        bake: Option<super::rnm_bake::BakeSource>, world: Option<&crate::renderer::WorldGpu>) -> Result<Self,String> {
        if !(3..=5).contains(&quality[6]) && !(quality[6] == 2 && shaded && atlas_setting == 1) {
            return Err("Realtime GI supports surfel methods 3–5 only; RNM is reserved for Cached World GI".into());
        }
        if shaded && quality[6]==4 { return Ok(Self::Hybrid(Default::default())); }
        SinglePreview::new(device,queue,adapter,size,format,shaded,quality,atlas_setting,bake,world,true).map(Self::Single)
    }
    pub(in crate::renderer) fn prepare_sources(&mut self, device:&wgpu::Device,queue:&wgpu::Queue,adapter:&wgpu::Adapter,key:PreviewKey,
        bake:Option<super::rnm_bake::BakeSource>,world:Option<&crate::renderer::WorldGpu>,wanted:u8,camera:[f32;3]) -> bool {
        match self { Self::Single(p)=>{if let Method::Cached(c)=&mut p.method{c.prepare(device,bake,camera);}true}, Self::Hybrid(h)=>h.prepare(device,queue,adapter,key,bake,world,wanted) }
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn record(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,encoder:&mut wgpu::CommandEncoder,
        screen:Option<(&wgpu::TextureView,&wgpu::TextureView)>,inverse_vp:[[f32;4];4],
        scene:&StaticScene,rt:&RayTracedShadowResources,rigid:Option<&RigidScene>,mode:u8,
        camera_pos_time:[f32;4],celestial:Option<DirectionalSun>,night:bool,
        lights:&[TransientLight],lamps:&[crate::renderer::lighting::surfel_gi::live::RcLamp],brightness:f32,
        sky_source:Option<super::sky_bake::SkySource>,sky_scale:f32, entity_probes_enabled:bool,
        cached_ray_budget:Option<u32>,
        timer:&mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool)) -> Option<wgpu::Buffer> {
        match self {
            Self::Single(p)=>p.record(device,queue,encoder,screen,inverse_vp,scene,rt,rigid,mode,camera_pos_time,celestial,night,lights,lamps,brightness,sky_source,sky_scale,entity_probes_enabled,cached_ray_budget.unwrap_or_else(crate::renderer::surfel_ray_budget),timer),
            Self::Hybrid(h)=> {
                use crate::renderer::{GI_WORLD,GI_DYNAMIC};
                // A disabled lane is not traced, gathered or used as feedback.
                let mut output=None;
                let [world_rays,dynamic_rays]=h.ray_budgets(crate::renderer::surfel_ray_budget());
                if h.selected & GI_WORLD != 0 {
                    output=h.world.as_mut()?.record(device,queue,encoder,screen,inverse_vp,scene,rt,rigid,32|4|16,camera_pos_time,celestial,night,&[],lamps,brightness,sky_source,sky_scale,entity_probes_enabled,world_rays,timer);
                    if output.is_none() { return None; }
                }
                if h.selected & GI_DYNAMIC != 0 {
                    // Avoid writing duplicate GPU timestamp queries when both
                    // lanes run. RcTrace brackets their combined work.
                    let mut no_timer=|_:&mut wgpu::CommandEncoder,_:u8,_:bool| {};
                    let lane_timer: &mut dyn FnMut(&mut wgpu::CommandEncoder,u8,bool) = if h.selected & GI_WORLD != 0 { &mut no_timer } else { timer };
                    output=h.dynamic.as_mut()?.record(device,queue,encoder,screen,inverse_vp,scene,rt,rigid,32|2,camera_pos_time,None,false,lights,&[],brightness,None,0.0,entity_probes_enabled,dynamic_rays,lane_timer);
                    if output.is_none() { return None; }
                }
                if h.selected == (GI_WORLD|GI_DYNAMIC) {
                    h.combined.as_mut()?.record(device,encoder,h.world.as_ref()?,h.dynamic.as_ref()?,entity_probes_enabled);
                }
                output
            }
        }
    }
    pub(in crate::renderer) fn bake_pages(&self) -> Option<(u64,&[crate::renderer::GpuImage])> {
        match self {
            Self::Single(p)=>p.bake_pages(),
            Self::Hybrid(h)=>h.combined().map(|c|(c.id,c.pages.as_slice())).or_else(||h.single()?.bake_pages()),
        }
    }
    pub(in crate::renderer) fn entity_probe_volume(&self) -> Option<(&wgpu::TextureView,&wgpu::Buffer)> {
        match self { Self::Single(p)=>p.entity_probe_volume(), Self::Hybrid(h)=>h.combined().and_then(|c|c.entity()).or_else(||h.single()?.entity_probe_volume()) }
    }
    pub(in crate::renderer) fn cached_resident(&self)->bool {
        matches!(self,Self::Single(p) if matches!(&p.method,Method::Cached(b) if b.resident()))
    }
    pub(in crate::renderer) fn cached_progress(&self)->Option<(u32,&'static str)> {
        let Self::Single(p)=self else{return None};
        let Method::Cached(b)=&p.method else{return None}; b.progress()
    }
    pub(in crate::renderer) fn cached_receiver(&self) -> Option<(u64,&wgpu::TextureView,&wgpu::Buffer)> {
        let Self::Single(p)=self else {return None};
        let Method::Cached(bake)=&p.method else {return None};
        let (id,view)=bake.receiver()?;
        Some((id,view,bake.chart_lookup()))
    }
    pub(in crate::renderer) fn bake_probe_volume(&self) -> Option<(u64,&wgpu::TextureView,&wgpu::Buffer)> {
        match self { Self::Single(p)=>p.bake_probe_volume(),Self::Hybrid(_)=>None }
    }
    pub(in crate::renderer) fn forward_group(&mut self,device:&wgpu::Device,layout:&wgpu::BindGroupLayout,lean:&wgpu::BindGroupLayout,world:&crate::renderer::WorldGpu,lighting:&wgpu::Buffer,pbr:&wgpu::Buffer) -> Option<wgpu::BindGroup> {
        match self {
            Self::Single(p)=>p.forward_group(device,layout,lean,world,lighting,pbr),
            Self::Hybrid(h)=> {
                if h.selected == (crate::renderer::GI_WORLD|crate::renderer::GI_DYNAMIC) {
                    Some(h.combined.as_mut()?.forward.bind_group(device,layout,lean,world,lighting,pbr))
                } else { h.single_mut()?.forward_group(device,layout,lean,world,lighting,pbr) }
            }
        }
    }
    pub(in crate::renderer) fn display(&self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,target:&wgpu::TextureView,output:&wgpu::Buffer) {
        if let Self::Single(p)=self { p.display(device,encoder,target,output); }
    }
}
