//! Visible panorama, environment source and irradiance dependencies, from upstream SkyBake.ts.
//! This is the explicit, frozen-state bake (no time blending). The environment's PMREM is
//! filtered from the source by its consumer (`ponlai_relight`).
//! The caller must have dispatched the atmosphere and all cloud panorama phases.
use super::{Atmosphere,cloud_runtime::CloudGpu,raster::{RasterPass,Snapshot},sky_track::FrameState,haze_state::HazeState,haze_gpu::CloudShadowState};
use wgpu::BindingResource as B;
const ID3:[f64;9]=[1.,0.,0.,0.,1.,0.,0.,0.,1.];
/// The environment's PMREM source (Sky.ts `reflectionSource`): an equirect at the top tier's
/// `environmentSource` width (Quality.ts: 1024), half as tall, half float.
pub const ENVIRONMENT_SOURCE:[u32;2]=[1024,512];
/// The seen panorama (Sky.ts `equirect`, 512 x 256): what the sea reflects (Water.ts `sky.sample`).
pub const SEEN_PANORAMA:[u32;2]=[512,256];
struct Target { _texture:wgpu::Texture, view:wgpu::TextureView }
impl Target {
    fn new(device:&wgpu::Device,label:&str,w:u32,h:u32,format:wgpu::TextureFormat)->Self{
        let texture=device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:w,height:h,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT|wgpu::TextureUsages::TEXTURE_BINDING|wgpu::TextureUsages::COPY_SRC,view_formats:&[]});let view=texture.create_view(&Default::default());Self{_texture:texture,view}
    }
}
pub struct SkyBake{
    upper:RasterPass,deck:RasterPass,panorama:RasterPass,land:RasterPass,probe:RasterPass,integral:RasterPass,clear:RasterPass,
    layer:Target,deck_light:Target,seen:Target,source:Target,small:Target,irradiance:Target,clear_light:Target,
    repeat:wgpu::Sampler,clamp:wgpu::Sampler,
}
/// Completed bake's GPU textures. `panorama` is upstream's lighting panorama
/// (not the final visible dome), and may only be consumed with its own read scale.
pub struct Products<'a>{pub panorama:&'a wgpu::TextureView,pub deck:&'a wgpu::TextureView,pub irradiance:&'a wgpu::TextureView,pub clear:&'a wgpu::TextureView,pub panorama_read:f64,pub sampler:&'a wgpu::Sampler}
fn scalar(state:&FrameState,name:&str)->Result<f64,String>{state.get(name).and_then(|v|v.first()).copied().filter(|v|v.is_finite()).ok_or_else(||format!("missing Ponlai bake state {name}"))}
fn rgb(state:&FrameState,name:&str)->Result<[f64;3],String>{let v:[f64;3]=state.get(name).ok_or_else(||format!("missing Ponlai bake state {name}"))?.try_into().map_err(|_|format!("invalid Ponlai bake RGB {name}"))?;if v.iter().all(|v|v.is_finite()){Ok(v)}else{Err(format!("nonfinite Ponlai bake RGB {name}"))}}
fn snapshot(state:&FrameState,name:&str)->Result<Snapshot,String>{let mut s=Snapshot::new(name)?;s.quad_camera()?;state.apply_raster(&mut s)?;Ok(s)}
impl SkyBake{
    pub fn new(device:&wgpu::Device)->Result<Self,String>{
        use wgpu::TextureFormat as F;let pass=|name,format|RasterPass::new(device,name,&[format]);
        let sampler=|label,u|device.create_sampler(&wgpu::SamplerDescriptor{label:Some(label),address_mode_u:u,min_filter:wgpu::FilterMode::Linear,mag_filter:wgpu::FilterMode::Linear,..Default::default()});
        Ok(Self{upper:pass("sky-upper-layer",F::Rgba16Float)?,deck:pass("sky-deck-irradiance",F::Rgba32Float)?,panorama:pass("sky-haze-panorama",F::Rgba16Float)?,land:pass("sky-haze-land-panorama",F::Rgba16Float)?,probe:pass("sky-haze-panorama",F::Rgba32Float)?,integral:pass("sky-probe-irradiance",F::Rgba32Float)?,clear:pass("sky-clear-irradiance",F::Rgba32Float)?,layer:Target::new(device,"Ponlai upper layer",512,128,F::Rgba16Float),deck_light:Target::new(device,"Ponlai deck irradiance",1,1,F::Rgba32Float),seen:Target::new(device,"Ponlai visible panorama dependency",SEEN_PANORAMA[0],SEEN_PANORAMA[1],F::Rgba16Float),source:Target::new(device,"Ponlai environment source",ENVIRONMENT_SOURCE[0],ENVIRONMENT_SOURCE[1],F::Rgba16Float),small:Target::new(device,"Ponlai meter probe",64,32,F::Rgba32Float),irradiance:Target::new(device,"Ponlai sky irradiance and meter",1,1,F::Rgba32Float),clear_light:Target::new(device,"Ponlai clear irradiance",1,1,F::Rgba32Float),repeat:sampler("Ponlai panorama repeat",wgpu::AddressMode::Repeat),clamp:sampler("Ponlai LUT clamp",wgpu::AddressMode::ClampToEdge)})
    }
    pub(super) fn irradiance_texture(&self)->&wgpu::Texture{&self.irradiance._texture}
    /// The environment's source as the last `encode` stored it (radiance x 2^panoramaStops).
    pub(super) fn environment_texture(&self)->&wgpu::Texture{&self.source._texture}
    pub(super) fn environment_view(&self)->&wgpu::TextureView{&self.source.view}
    /// The seen panorama as the last `encode` stored it (the same store as the source).
    pub(super) fn seen_texture(&self)->&wgpu::Texture{&self.seen._texture}
    /// Borrow completed outputs without dispatching the bake again.
    pub fn products(&self,state:&FrameState)->Result<Products<'_>,String>{
        let store=2f64.powf(scalar(state,"sky.panoramaStops")?);
        if !store.is_finite()||store<=0.{return Err("invalid panorama store".into());}
        Ok(Products{panorama:&self.seen.view,deck:&self.deck_light.view,irradiance:&self.irradiance.view,clear:&self.clear_light.view,panorama_read:1./store,sampler:&self.repeat})
    }
    /// Record the upstream explicit bake's visible dependencies in order. `dome_read`
    /// is the inverse of the *actual* stored cloud scale. Production store press = 0.
    /// The frozen state must match the cloud dome and atmosphere in this encoder.
    pub fn encode<'a>(&'a self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,state:&FrameState,atmo:&Atmosphere,cloud:&CloudGpu,dome_read:f64,haze:&HazeState,shadow:&CloudShadowState,band_push:f64)->Result<Products<'a>,String>{
        if !dome_read.is_finite()||dome_read<=0.{return Err("invalid Ponlai cloud dome scale".into());}
        let layer_store=2f64.powf(scalar(state,"sky.layerStops")?);let panorama_store=2f64.powf(scalar(state,"sky.panoramaStops")?);
        let ambient=scalar(state,"sky.displayAmbientGain")?;let illum=scalar(state,"sky.sunIlluminance")?/16.;
        let sun=rgb(state,"sky.sunColor")?;let sun_dir=rgb(state,"sky.sunDir")?;let day=scalar(state,"sky.daySky")?;
        let sea_body=[0.0045,0.0125,0.0140].map(|v|v*illum*ambient);let sea_night=rgb(state,"sky.displayNightAmbient")?.map(|v|v*ambient);
        let sea_sun=(sun[0]*0.2126+sun[1]*0.7152+sun[2]*0.0722)*sun_dir[1].max(0.)/std::f64::consts::PI*ambient*day;
        let row=atmo.lut_view(4).ok_or("missing sky row")?;let mie=atmo.lut_view(5).ok_or("missing Mie row")?;
        let mut upper=snapshot(state,"sky-upper-layer")?;let dome_size=cloud.dome.texture.size();
        upper.set(1,2,"clouds.domeTexel",&[0.5/f64::from(dome_size.width),0.5/f64::from(dome_size.height)])?;
        upper.set(1,2,"clouds.domeRead",&[dome_read])?;upper.set(1,2,"storePress.read",&[1.])?;upper.set(1,2,"sky.layerStore",&[layer_store])?;
        self.upper.encode(device,encoder,&upper,&[(1,0,B::Sampler(cloud.dome_sampler())),(1,1,B::TextureView(&cloud.dome.view))],&[&self.layer.view])?;
        let mut deck=snapshot(state,"sky-deck-irradiance")?;deck.set(1,2,"sky.layerRead",&[1./layer_store])?;deck.set(1,2,"sky.ambientGain",&[ambient])?;
        self.deck.encode(device,encoder,&deck,&[(1,0,B::Sampler(&self.repeat)),(1,1,B::TextureView(&self.layer.view)),(1,3,B::Sampler(&self.clamp)),(1,4,B::TextureView(row)),(1,5,B::Sampler(&self.clamp)),(1,6,B::TextureView(mie))],&[&self.deck_light.view])?;
        let mut panorama=snapshot(state,"sky-haze-panorama")?;haze.apply_raster(&mut panorama)?;shadow.apply_raster(&mut panorama)?;panorama.set(1,2,"band.bandPush",&[band_push])?;
        panorama.set(1,2,"sky.layerRead",&[1./layer_store])?;panorama.set(1,2,"nodeUniform19",&ID3)?;panorama.set(1,2,"sky.ambientGain",&[ambient])?;
        // Seen/probe do not take the island-specific ground tint (SkyBake.panoramaUniforms).
        panorama.set(1,2,"sky.bakeLandTint",&[1.,1.,1.,0.])?;panorama.set(1,2,"sky.bakeLandGain",&[1.])?;
        panorama.set(1,2,"sky.seaBody",&sea_body)?;panorama.set(1,2,"sky.seaNight",&sea_night)?;panorama.set(1,2,"sky.seaSun",&[sea_sun])?;panorama.set(1,2,"sky.seaKnee",&[0.24*illum*ambient])?;
        let resources=[(1,0,B::Sampler(&self.repeat)),(1,1,B::TextureView(&self.layer.view)),(1,3,B::Sampler(&self.clamp)),(1,4,B::TextureView(row)),(1,5,B::Sampler(&self.clamp)),(1,6,B::TextureView(mie)),(1,7,B::TextureView(&self.deck_light.view)),(1,8,cloud.column_buffer().as_entire_binding()),(1,9,B::Sampler(&self.clamp)),(1,10,B::TextureView(&cloud.shadow.view)),(1,11,B::Sampler(&self.clamp)),(1,12,B::TextureView(atmo.lut_view(6).ok_or("missing fog table")?)),(1,13,B::Sampler(&self.clamp)),(1,14,B::TextureView(atmo.lut_view(7).ok_or("missing fog Mie table")?))];
        panorama.set(1,2,"sky.bakeStore",&[panorama_store])?;panorama.set(1,2,"sky.irradiancePass",&[0.])?;panorama.set(1,2,"sky.bakeGlow",&[1.])?;panorama.set(1,2,"sky.bakeHaze",&[0.])?;panorama.set(1,2,"sky.bakeKeyFloor",&[1.])?;
        self.panorama.encode(device,encoder,&panorama,&resources,&[&self.seen.view])?;
        // The environment's source (SkyBake.ts panoramaUniforms, `lends`): the land quad, the island's
        // light after sunset (`sky.landTint`, `sky.landGain`), haze in, no glow, no key floor.
        let mut land=snapshot(state,"sky-haze-land-panorama")?;haze.apply_raster(&mut land)?;shadow.apply_raster(&mut land)?;land.set(1,2,"band.bandPush",&[band_push])?;
        land.set(1,2,"sky.layerRead",&[1./layer_store])?;land.set(1,2,"nodeUniform19",&ID3)?;land.set(1,2,"sky.ambientGain",&[ambient])?;
        // JKA has its own authored material colors; the island-specific land grade
        // must not be baked into the shared reflection/irradiance source.
        land.set(1,2,"sky.bakeLandTint",&[1.,1.,1.,0.])?;land.set(1,2,"sky.bakeLandGain",&[1.])?;
        land.set(1,2,"sky.seaBody",&sea_body)?;land.set(1,2,"sky.seaNight",&sea_night)?;land.set(1,2,"sky.seaSun",&[sea_sun])?;land.set(1,2,"sky.seaKnee",&[0.24*illum*ambient])?;
        land.set(1,2,"sky.bakeStore",&[panorama_store])?;land.set(1,2,"sky.irradiancePass",&[0.])?;land.set(1,2,"sky.bakeGlow",&[0.])?;land.set(1,2,"sky.bakeHaze",&[1.])?;land.set(1,2,"sky.bakeKeyFloor",&[0.])?;
        self.land.encode(device,encoder,&land,&resources,&[&self.source.view])?;
        // The probe uses the same source shader, but a FloatType target and different uniforms.
        panorama.set(1,2,"sky.bakeStore",&[1.])?;panorama.set(1,2,"sky.irradiancePass",&[1.])?;panorama.set(1,2,"sky.bakeGlow",&[0.])?;panorama.set(1,2,"sky.bakeHaze",&[1.])?;panorama.set(1,2,"sky.bakeKeyFloor",&[0.])?;
        self.probe.encode(device,encoder,&panorama,&resources,&[&self.small.view])?;
        let mut integral=snapshot(state,"sky-probe-irradiance")?;integral.set(1,2,"nodeUniform1",&ID3)?;
        self.integral.encode(device,encoder,&integral,&[(1,0,B::Sampler(&self.clamp)),(1,1,B::TextureView(&self.small.view))],&[&self.irradiance.view])?;
        let clear=snapshot(state,"sky-clear-irradiance")?;
        self.clear.encode(device,encoder,&clear,&[(1,1,B::Sampler(&self.clamp)),(1,2,B::TextureView(row)),(1,3,B::Sampler(&self.clamp)),(1,4,B::TextureView(mie))],&[&self.clear_light.view])?;
        Ok(Products{panorama:&self.seen.view,deck:&self.deck_light.view,irradiance:&self.irradiance.view,clear:&self.clear_light.view,panorama_read:1./panorama_store,sampler:&self.repeat})
    }
}
