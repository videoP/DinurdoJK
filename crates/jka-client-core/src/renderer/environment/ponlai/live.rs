//! The live Ponlai sky, drawn while the time of day changes (r_skyTimeScale plays or the Time slider
//! is held): upstream's per-frame path for the player's camera in place of the frozen cube capture.
//! Each frame follows FrameStages.ts `advanceWeatherAndSea` and the frame graph:
//! - Atmosphere.updateSync (the sky rows follow the sun);
//! - the clouds' column tops (the light on the layer's tops the dome and haze read) and
//!   `cloudShadowRows` of the cloud shadow map, which is cast along the key light;
//! - the periodic sky bake every `skyUpdateInterval`, cross-faded (Sky.ts `samplePanorama`);
//! - VolumetricHaze's running branch: one visibility sample, reprojected, and the light pass;
//! - the dome for the camera (SkyDome.ts), into screen-sized targets the BSP sky reads.
//! The dome draws the sky, sun, moon and stars: no cloud view is traced (clouds.viewValid 0). The clouds in
//! front are captured ones: the host keeps capturing them for the clock's light in the background
//! (Host::refresh_live) and the BSP sky composes the last ones over the dome, so they trail the clock.
//! The cloud maps follow it as upstream's do (one panorama phase and the shadow rows per frame): the
//! bake's clouds light the map and the meter. Quality is upstream's top tier (Quality.ts skyUpdateInterval 0.5 s). The periodic bake runs
//! whole in its frame (upstream's skyWholeBake), not spread over frames in slices.
use glam::{Mat4,Quat,Vec3};
use super::{capture::clear_background,cloud_schedule::{self,Slot},dome_inputs::DomeInputs,
    generation::{Prepared,Request},haze_gpu::{self,HazeCamera,HazeFrame,SunMaps,REST},sky_bake::SEEN_PANORAMA};

/// Quality.ts top tier `skyUpdateInterval`: seconds between periodic sky bakes.
pub const SKY_INTERVAL:f64=0.5;
/// Quality.ts top tier `cloudShadowRows` (1/4) of the shadow map's 8 phases per frame.
const SHADOW_ROWS:u32=2;
/// VolumetricHaze.ts HAZE_DEFAULTS.blend, CUT (1 degree of key light) and JUMP (8 m, 30 degrees).
const HAZE_BLEND:f64=0.05;
const HAZE_CUT:f32=0.017453292;
const HAZE_JUMP:(f32,f32)=(8.,0.5235988);

/// The player's camera in Ponlai's Y-up metres. Like the cube capture, the dome is drawn through a
/// projection mirrored in clip X (the capture pipeline's winding), so the targets hold the view
/// mirrored horizontally; the BSP sky reads them at (1 - u, v).
#[derive(Clone,Copy)]
pub struct LiveCamera{pub view:Mat4,pub projection:Mat4,pub eye:Vec3,pub tan:[f64;2],pub size:[u32;2]}
impl LiveCamera{
    /// `forward` and `up` in the renderer's axes (Y-up, as Ponlai's), `fov_y` in radians.
    pub fn new(eye:Vec3,forward:Vec3,up:Vec3,fov_y:f32,size:[u32;2])->Result<Self,String>{
        if size.contains(&0)||!eye.is_finite()||!forward.is_finite()||!up.is_finite()||!(fov_y>0.&&fov_y<3.1){return Err("invalid Ponlai live camera".into());}
        let aspect=size[0] as f32/size[1] as f32;
        let mut projection=Mat4::perspective_rh(fov_y,aspect,0.1,5000.);projection.x_axis=-projection.x_axis;
        let t=(f64::from(fov_y)*0.5).tan();
        Ok(Self{view:Mat4::look_to_rh(eye,forward.normalize(),up.normalize()),projection,eye,tan:[t*f64::from(aspect),t],size})
    }
    /// Clouds.update's camera basis, its right axis mirrored with the dome (cloud_schedule Settle).
    fn basis(&self)->[[f64;3];3]{
        let inverse=self.view.inverse();
        let right=-inverse.x_axis.truncate().normalize();let up=inverse.y_axis.truncate().normalize();let fwd=-inverse.z_axis.truncate().normalize();
        [right,up,fwd].map(|v|v.to_array().map(f64::from))
    }
    fn haze(&self)->HazeCamera{HazeCamera{projection:self.projection,view:self.view,eye:self.eye}}
}

struct Targets{size:[u32;2],sky:wgpu::TextureView,cloud:wgpu::TextureView,meter:wgpu::TextureView,down:wgpu::TextureView}
impl Targets{
    fn new(device:&wgpu::Device,size:[u32;2])->Self{
        let make=|label,w,h,format|device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]}).create_view(&Default::default());
        use wgpu::TextureFormat as F;
        Self{size,sky:make("Ponlai live dome",size[0],size[1],F::Rgba16Float),cloud:make("Ponlai live cloud layer",size[0],size[1],F::Rgba16Float),meter:make("Ponlai live dome meter",size[0],size[1],F::R16Float),down:make("Ponlai live lower background",2,2,F::Rgba16Float)}
    }
}
/// What the BSP sky reads this frame.
pub struct Output<'a>{pub sky:&'a wgpu::TextureView,pub cloud:&'a wgpu::TextureView,pub down:&'a wgpu::TextureView,pub irradiance:&'a wgpu::TextureView,
    /// A periodic bake ran this frame (its irradiance is new: the meter reads it).
    pub baked:bool,
    /// That bake's environment source and seen panorama, and the read that undoes their store.
    pub environment:&'a wgpu::TextureView,pub seen:&'a wgpu::TextureView,pub panorama_read:f64}

pub struct Live{
    p:Prepared,started:std::time::Instant,frame:u64,
    /// The cloud maps' store once refreshed (None: refresh them this frame).
    dome:Option<f64>,dome_stops:Option<f64>,
    haze_frame:u32,haze_idx:usize,haze_last:Option<(Mat4,Vec3,Vec3,Quat)>,haze_valid:bool,
    baked_at:Option<f64>,previous:(wgpu::Texture,wgpu::TextureView),
    targets:Option<Targets>,
}
impl Live{
    pub fn new(device:&wgpu::Device,p:Prepared)->Self{
        let [w,h]=SEEN_PANORAMA;
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some("Ponlai live previous seen panorama"),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format:wgpu::TextureFormat::Rgba16Float,usage:wgpu::TextureUsages::COPY_DST|wgpu::TextureUsages::TEXTURE_BINDING,view_formats:&[]});
        let view=texture.create_view(&Default::default());
        Self{p,started:std::time::Instant::now(),frame:0,dome:None,dome_stops:None,
            haze_frame:0,haze_idx:0,haze_last:None,haze_valid:false,baked_at:None,previous:(texture,view),targets:None}
    }
    /// Start over as on a scene cut: the cloud maps again, a new haze history, a bake now.
    pub fn restart(&mut self){self.dome=None;self.dome_stops=None;self.haze_last=None;self.haze_valid=false;self.baked_at=None;}
    /// The next frame bakes the sky (its light is due).
    pub fn bake_due(&self)->bool{self.baked_at.is_none_or(|t|self.started.elapsed().as_secs_f64()-t>=SKY_INTERVAL)}
    /// Record and submit one live frame for `camera` from the state at this frame's clock.
    pub fn frame(&mut self,device:&wgpu::Device,queue:&wgpu::Queue,request:&Request,camera:&LiveCamera,sun:&SunMaps<'_>)->Result<Output<'_>,String>{
        let state=&request.state;let pre=request.view.pre_exposure;
        if !pre.is_finite()||pre<=0.{return Err("invalid Ponlai live pre-exposure".into());}
        if self.targets.as_ref().is_none_or(|t|t.size!=camera.size){self.targets=Some(Targets::new(device,camera.size));}
        let mut encoder=device.create_command_encoder(&wgpu::CommandEncoderDescriptor{label:Some("Ponlai live sky")});
        self.p.atmo.update(device,&mut encoder,request.medium,state.view);
        // The cloud maps whole at the start, then their share per frame (a clear sky keeps its panorama).
        let store=match self.dome{
            Some(store) if !request.look.has_clouds=>{cloud_schedule::encode_columns(device,&mut encoder,&self.p.atmo,&self.p.cloud,state)?;cloud_schedule::encode_shadow_rows(device,&mut encoder,&self.p.atmo,&self.p.cloud,state,self.frame,SHADOW_ROWS)?;store},
            dome=>{let store=cloud_schedule::encode_live_maps(device,&mut encoder,&self.p.atmo,&self.p.cloud,state,self.frame,dome.is_none(),SHADOW_ROWS,&mut self.dome_stops)?;self.dome=Some(store);store},
        };
        let dome_read=1./store;
        let basis=camera.basis();
        let key=Vec3::from_array(request.look.key_dir.map(|v|v as f32));
        // ---- periodic sky bake, cross-faded from the previous one over the interval.
        let clock=self.started.elapsed().as_secs_f64();
        let baked=self.baked_at.is_none_or(|t|clock-t>=SKY_INTERVAL);
        let first=self.baked_at.is_none();
        let targets=self.targets.as_ref().ok_or("missing Ponlai live targets")?;
        if baked{
            let seen=self.p.bake.seen_texture();
            if !first{encoder.copy_texture_to_texture(seen.as_image_copy(),self.previous.0.as_image_copy(),seen.size());}
            self.p.bake.encode(device,&mut encoder,state,&self.p.atmo,&self.p.cloud,dome_read,&request.haze,&request.cloud_shadow,request.band_push)?;
            if first{encoder.copy_texture_to_texture(seen.as_image_copy(),self.previous.0.as_image_copy(),seen.size());}
            clear_background(&mut encoder,&targets.down,state,pre)?;
            self.baked_at=Some(clock);
        }
        let blend=if first{1.}else{((clock-self.baked_at.unwrap_or(clock))/SKY_INTERVAL).clamp(0.,1.)};
        // ---- haze, the running branch (restIndex -1).
        let haze_camera=camera.haze();
        let vp=camera.projection*camera.view;
        let rotation=Quat::from_mat4(&camera.view.inverse());
        let cut=self.haze_last.is_none_or(|(_,k,p,q)|k.angle_between(key)>HAZE_CUT||p.distance(camera.eye)>HAZE_JUMP.0||q.angle_between(rotation)>HAZE_JUMP.1);
        if cut{self.haze_valid=false;}
        self.haze_frame=(self.haze_frame+1)%REST;
        let previous_vp=self.haze_last.map_or(vp,|(m,_,_,_)|m);
        let idx=1-self.haze_idx;
        let products=self.p.bake.products(state)?;
        {
            let frame=HazeFrame{gpu:&self.p.haze,state,haze:&request.haze,atmo:&self.p.atmo,cloud:&self.p.cloud,products:&products,sun,wind:&request.cloud_shadow,pre_exposure:pre,band_push:request.band_push,subsamples:request.haze_subsamples};
            frame.visibility(device,&mut encoder,&haze_camera,idx,self.haze_frame+1,-1.,previous_vp,if self.haze_valid{HAZE_BLEND}else{1.})?;
            frame.light(device,&mut encoder,&haze_camera,idx)?;
        }
        self.haze_idx=idx;self.haze_last=Some((vp,key,camera.eye,rotation));self.haze_valid=true;
        // ---- the dome for the camera.
        // No cloud view: the dome's view inputs are untraced (clouds.viewValid 0).
        let view_size=[self.p.cloud.view.width,self.p.cloud.view.height];let view_scale=cloud_schedule::view_scale(pre);
        let values=Slot{cam:basis,tan:camera.tan,prev:basis,prev_tan:camera.tan,cam_delta:[0.;3],order:0,traces:0,size:view_size,display_height:camera.size[1],
            history_valid:false,history_gain:1.,write_scale:view_scale,rebuild_k:-1.,clamp_history:true,min_alpha:0.12}.values(&request.view);
        let (view,depth,flash)=cloud_schedule::live_view_output(&self.p.cloud,0)?;
        let (light,sampler)=self.p.haze.output();
        let inputs=DomeInputs{bake:products,atmo:&self.p.atmo,cloud:&self.p.cloud,night:&self.p.night,view,depth,flash,haze:light,haze_sampler:sampler};
        let mut snapshot=inputs.snapshot(state)?;
        cloud_schedule::apply_live_dome(&mut snapshot,&values,(basis,camera.tan),false,view_scale,dome_read,pre)?;
        let fields=haze_gpu::dome_fields(&haze_camera,&request.haze)?;
        for (name,value) in fields.fields(){snapshot.set(1,0,name,value)?;}
        snapshot.set(1,0,"band.bandPush",&[request.band_push])?;
        snapshot.set(1,0,"sky.blend",&[blend])?;
        snapshot.dome_camera(camera.projection,camera.view,camera.eye,vp,camera.eye,camera.size,[0.,0.])?;
        snapshot.set(1,0,"preExposure.scale",&[pre])?;
        let mut bindings=inputs.bindings()?;
        // Sky.ts `samplePanorama`: A the previous bake, B this one, mixed by `sky.blend`.
        for b in bindings.iter_mut(){if (b.0,b.1)==(1,2){b.2=wgpu::BindingResource::TextureView(&self.previous.1);}}
        self.p.capture.dome().encode(device,&mut encoder,&snapshot,&bindings,&[&targets.sky,&targets.cloud,&targets.meter])?;
        queue.submit([encoder.finish()]);
        self.frame+=1;
        let products=self.p.bake.products(state)?;
        Ok(Output{sky:&targets.sky,cloud:&targets.cloud,down:&targets.down,irradiance:products.irradiance,baked,
            environment:self.p.bake.environment_view(),seen:products.panorama,panorama_read:products.panorama_read})
    }
}
