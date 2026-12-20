//! Frozen Cloud.update/settle port. Split upstream's ordered dispatches across
//! frames; do not change the number of samples or substitute a different march.
//! Haze medium is explicit: its upstream producer must supply the three fields.
use super::{Atmosphere, cloud_runtime::{CloudGpu, Uniforms, VIEW_ORDER, SHADOW_ORDER, dome_order, view_jitter}, sky_track::FrameState, raster::Snapshot, capture::FaceCamera};

const ID3: [f64; 9] = [1.,0.,0.,0.,1.,0.,0.,0.,1.];
/// Full capture: the 16-slot rebuild then 11 accumulating cycles. A drag preview runs none:
/// with no valid view history (clouds.viewValid 0) upstream's dome draws the cloud-dome
/// panorama, as it does before the view has settled.
pub const SETTLE_CYCLES: u32 = 12;
const VIEW_HEADROOM: f64 = 128.;
pub const SETTLE_SLOTS: u32 = 16 * SETTLE_CYCLES;

/// Values set by VolumetricHaze.prepareMedium, not constructor defaults.
#[derive(Clone, Copy)]
pub struct HazeMedium { pub layer: [f64;3], pub ground: [f64;3], pub sigma: f64 }
#[derive(Clone, Copy)]
pub struct Flash { pub source: [f64;4], pub color: [f64;3] }
impl Flash {
    /// Exact Clouds.restart no-flash state, for static weather capture only.
    pub const INACTIVE: Self = Self { source: [0.,-1e6,0.,1.], color: [0.;3] };
}
#[derive(Clone, Copy)]
pub struct FrozenView {
    pub haze: HazeMedium, pub flashes: [Flash;4], pub flash_on: f64,
    pub pre_exposure: f64,
}
fn scalar(s: &FrameState, key: &str) -> Result<f64,String> {
    s.get(key).and_then(|v| v.first()).copied().filter(|v|v.is_finite()).ok_or_else(||format!("missing Ponlai state {key}"))
}
fn set_if(u: &mut Uniforms, name: &str, value: &[f64]) -> Result<(),String> {
    let present = u.fields().any(|(n,s)| n == name || s == name);
    if present { u.set(name,value)?; } Ok(())
}
fn base(name: &str, state: &FrameState) -> Result<Uniforms,String> {
    let mut u=Uniforms::new(name)?;state.apply_compute(&mut u)?;
    // Generated Three texture UV transforms. Explicit identity only for these
    // uploaded, untransformed textures (verified against upstream reflection).
    let ids: &[&str] = match name {
        "cloud-panorama"=>&["nodeUniform13"],
        "cloud-view-trace"=>&["nodeUniform25"],
        "cloud-view-high"=>&["nodeUniform54"],
        "cloud-view-box"=>&["nodeUniform24","nodeUniform27"],
        "cloud-view-resolve-a"|"cloud-view-resolve-b"=>&["nodeUniform7","nodeUniform40","nodeUniform42","nodeUniform46","nodeUniform47","nodeUniform49"],
        "cloud-rescale-a"=>&["nodeUniform1"],
        "cloud-rescale-b"=>&["nodeUniform2"],
        _=>&[],
    };
    for id in ids { u.set(id,&ID3)?; }
    // Atmosphere.ts SHADOW_FLOOR (production default; no debug retune).
    set_if(&mut u,"atmosphere.shadowFloor",&[0.15])?;
    Ok(u)
}
/// One full cloud map update, split into original column/deck, panorama and
/// shadow passes. It is owned by a frozen scene, not a moving time slider.
pub struct MapUpdate { next: u32, deck: bool, store: f64 }
impl MapUpdate {
    pub fn new(state:&FrameState)->Result<Self,String>{
        let store=2f64.powf(scalar(state,"clouds.storeStops")?);
        if !store.is_finite()||store<=0. {return Err("invalid dome store".into());}
        Ok(Self{next:0,deck:scalar(state,"clouds.deckShadowShare")?>0. && scalar(state,"clouds.shadowShare")?<1.,store})
    }
    pub fn total(&self)->u32 { 41+if self.deck{2}else{0} }
    pub fn progress(&self)->(u32,u32){(self.next,self.total())}
    pub fn done(&self)->bool{self.next==self.total()}
    pub fn dome_read(&self)->f64{1./self.store}
    /// Record one dispatch and advance only after it has been successfully encoded.
    /// Caller MUST submit the encoder in order; after an error discard the update.
    pub fn encode_next(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&Atmosphere,cloud:&CloudGpu,state:&FrameState)->Result<bool,String>{
        if self.done(){return Ok(false);}
        let prefix=if self.deck{3}else{1};
        let mut u=if self.next==0 {base("cloud-column-top",state)?}
        else if self.deck&&self.next==1 {base("cloud-deck-mean",state)?}
        else if self.deck&&self.next==2 {base("cloud-deck-mean-sum",state)?}
        else if self.next<prefix+32 {
            let mut u=base("cloud-panorama",state)?;
            let phase=dome_order()[(self.next-prefix)as usize].map(f64::from);
            u.set("clouds.phase",&phase)?;u.set("clouds.domeStore",&[self.store])?;
            // Upstream production storePress.store = 1 (debug stops = 0).
            u.set("nodeUniform91",&[1.])?;u
        }else{
            let mut u=base("cloud-shadow",state)?;
            u.set("clouds.shadowRow",&[SHADOW_ORDER[(self.next-prefix-32)as usize] as f64])?;u
        };
        cloud.encode(device,encoder,atmo,&mut u)?;self.next+=1;Ok(true)
    }
}
/// The settled-view path of Clouds.settle. Each step is one trace/high/box/resolve
/// slot, not one frame. History is invalid at slot zero, even if GPU textures
/// contain data from the preceding cube face. No motion or exposure change.
pub struct Settle { next:u32, total:u32, size:[u32;2], display_height:u32, basis:[[f64;3];3], tan:[f64;2], input:FrozenView,
    /// Trace instances of slot `next` already recorded (banded motion captures).
    traced:u32 }
/// Measured GPU cost of one settle slot's high + box + resolve dispatches, in
/// cloud-view-trace instances (0.28 ms vs 1.61 ms per 94,864 trace instances,
/// RTX-class GPU, 2026-12-14). Paces a banded submission; never changes the work.
pub const SETTLE_REST_COST: u32 = 16384;
impl Settle {
    pub fn new(camera:FaceCamera,view_size:[u32;2],input:FrozenView,cycles:u32)->Result<Self,String>{
        if cycles>SETTLE_CYCLES||view_size.iter().any(|&n|n<8)||!input.pre_exposure.is_finite()||input.pre_exposure<=0.||!(input.pre_exposure*VIEW_HEADROOM).is_finite(){return Err("invalid Ponlai settle inputs".into());}
        let inverse=camera.view.inverse();
        // Cube capture mirrors clip X relative to Three's ordinary camera.
        // Mirror the cloud trace camera's right axis as well, so its view UVs
        // sample the same physical rays as the mirrored dome raster pass.
        let right=-inverse.x_axis.truncate().normalize();
        let up=inverse.y_axis.truncate().normalize();let fwd=-inverse.z_axis.truncate().normalize();
        let basis=[right,up,fwd].map(|v|v.to_array().map(f64::from));
        Ok(Self{next:0,total:16*cycles,size:view_size,display_height:camera.size,basis,tan:[1.,1.],input,traced:0})
    }
    pub fn progress(&self)->(u32,u32){(self.next,self.total)}
    pub fn done(&self)->bool{self.next==self.total}
    pub fn scale(&self)->f64{self.input.pre_exposure*VIEW_HEADROOM}
    fn ping(&self)->usize{((self.next.saturating_sub(1))%2)as usize}
    pub fn output<'a>(&self,cloud:&'a CloudGpu)->Result<(&'a wgpu::TextureView,&'a wgpu::TextureView,&'a wgpu::TextureView),String>{
        if !self.done(){return Err("Ponlai view not settled".into());}
        let suffix=if self.ping()==0{"A"}else{"B"};
        let get=|name:&str|cloud.view.textures.get(name).map(|t|&t.view).ok_or_else(||format!("missing {name}"));
        Ok((get(&format!("cloudView{suffix}"))?,get(&format!("cloudViewDepth{suffix}"))?,get("cloudFlashTrace")?))
    }
    fn slot_values(&self,k:u32)->Vec<(&'static str,Vec<f64>)>{
        let scale=self.scale();
        Slot{cam:self.basis,tan:self.tan,prev:self.basis,prev_tan:self.tan,cam_delta:[0.;3],order:VIEW_ORDER[(k%16)as usize],traces:u64::from(k),
            size:self.size,display_height:self.display_height,history_valid:k!=0,history_gain:if k==0{scale}else{1.},write_scale:scale,
            rebuild_k:if k<16{k as f64}else{-1.},clamp_history:false,min_alpha:if k<16{0.12}else{1./((k/16+1)as f64)}}.values(&self.input)
    }
    /// Record the next part of the current slot and return its cost in trace
    /// instances. `band` caps the trace instances recorded per call (u32::MAX =
    /// the whole slot at once, as before). The trace is split into consecutive
    /// instance ranges; high, box and resolve run whole once the trace is complete,
    /// so every dispatch still sees exactly the inputs it had unbanded.
    pub fn encode_next(&mut self,device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&Atmosphere,cloud:&CloudGpu,state:&FrameState,band:u32)->Result<u32,String>{
        if self.done(){return Ok(0);}
        if self.size!=[cloud.view.width,cloud.view.height]{return Err("Ponlai settle target resized during transaction".into());}
        let values=self.slot_values(self.next);
        let trace=cloud.dispatch_count("cloud-view-trace")?;
        let uniforms=|name:&str|->Result<Uniforms,String>{let mut u=base(name,state)?;for (key,value) in &values {set_if(&mut u,key,value)?;}Ok(u)};
        let mut cost=0;
        if self.traced<trace{
            let end=self.traced.saturating_add(band.max(1)).min(trace);
            let range=(self.traced>0||end<trace).then_some((self.traced,end));
            cloud.encode_band(device,encoder,atmo,&mut uniforms("cloud-view-trace")?,range)?;
            cost+=end-self.traced;self.traced=end;
            if end<trace{return Ok(cost);}
            // A whole-slot budget keeps the original one-step slot.
            if band<u32::MAX{return Ok(cost);}
        }
        let resolve=if self.next%2==0{"cloud-view-resolve-a"}else{"cloud-view-resolve-b"};
        for name in ["cloud-view-high","cloud-view-box",resolve]{
            cloud.encode(device,encoder,atmo,&mut uniforms(name)?)?;
        }
        self.traced=0;self.next+=1;Ok(cost+SETTLE_REST_COST)
    }
    /// Finish only the cloud/scale fields of the dome. Haze grid, band and other
    /// raster state remain explicit; do not fill them with zero/identity guesses.
    pub fn apply_dome(&self,snapshot:&mut Snapshot,dome_read:f64)->Result<(),String>{
        if !self.done()||!dome_read.is_finite()||dome_read<=0.{return Err("Ponlai dome needs completed cloud view and map".into());}
        for (name,value) in [("clouds.viewCam.right",self.basis[0].to_vec()),("clouds.viewCam.up",self.basis[1].to_vec()),("clouds.viewCam.fwd",self.basis[2].to_vec()),("clouds.viewCam.tan",self.tan.to_vec()),("clouds.viewValid",vec![if self.total>0{1.}else{0.}]),("clouds.viewUnscale",vec![1./self.scale()]),("clouds.domeTexel",vec![0.5/1024.,0.5/256.]),("clouds.domeRead",vec![dome_read]),("storePress.read",vec![1.]),("preExposure.inverse",vec![1./self.input.pre_exposure]),("preExposure.scale",vec![self.input.pre_exposure])]{snapshot.set(1,0,name,&value)?;}
        let values=self.slot_values(self.total.max(1)-1);
        for (name,value) in values {if snapshot.fields().any(|(g,b,_,s,_)|g==1&&b==0&&s==name){snapshot.set(1,0,name,&value)?;}}
        Ok(())
    }
}
/// The uniforms of one Clouds.trace slot (CloudView.ts): the camera now and as last traced, the
/// camera's motion since, the slot and its R2 jitter, and the history's state.
pub struct Slot {
    pub cam:[[f64;3];3], pub tan:[f64;2], pub prev:[[f64;3];3], pub prev_tan:[f64;2], pub cam_delta:[f64;3],
    pub order:u32, pub traces:u64, pub size:[u32;2], pub display_height:u32,
    pub history_valid:bool, pub history_gain:f64, pub write_scale:f64, pub rebuild_k:f64, pub clamp_history:bool, pub min_alpha:f64,
}
impl Slot {
    pub fn values(&self,input:&FrozenView)->Vec<(&'static str,Vec<f64>)>{
        let(jitter,noise)=view_jitter(self.traces);let trace=self.size.map(|n|n.div_ceil(4)as f64);let order=self.order;
        let mut v=vec![
            ("clouds.cam.right",self.cam[0].to_vec()),("clouds.cam.up",self.cam[1].to_vec()),("clouds.cam.fwd",self.cam[2].to_vec()),("clouds.cam.tan",self.tan.to_vec()),
            ("clouds.prev.right",self.prev[0].to_vec()),("clouds.prev.up",self.prev[1].to_vec()),("clouds.prev.fwd",self.prev[2].to_vec()),("clouds.prev.tan",self.prev_tan.to_vec()),
            ("clouds.slot",vec![(order%4)as f64,(order/4)as f64]),("clouds.subPixel",jitter.map(f64::from).to_vec()),("clouds.frameNoise",vec![noise as f64]),
            ("clouds.viewSize",self.size.map(f64::from).to_vec()),("clouds.traceSize",trace.to_vec()),("clouds.displayHeight",vec![self.display_height.max(4)as f64]),
            ("clouds.camDelta",self.cam_delta.to_vec()),("clouds.historyValid",vec![if self.history_valid{1.}else{0.}]),("clouds.historyGain",vec![self.history_gain]),("clouds.writeScale",vec![self.write_scale]),
            ("clouds.rebuildK",vec![self.rebuild_k]),("clouds.clampHistory",vec![if self.clamp_history{1.}else{0.}]),("clouds.minAlpha",vec![self.min_alpha]),
            ("clouds.haze.layer",input.haze.layer.to_vec()),("clouds.haze.ground",input.haze.ground.to_vec()),("clouds.haze.sigma",vec![input.haze.sigma]),("clouds.flashOn",vec![input.flash_on]),
        ];
        const COLORS:[&str;4]=["clouds.flash.0.color","clouds.flash.1.color","clouds.flash.2.color","clouds.flash.3.color"];
        const SOURCES:[&str;4]=["clouds.flash.0.source","clouds.flash.1.source","clouds.flash.2.source","clouds.flash.3.source"];
        for i in 0..4{v.push((COLORS[i],input.flashes[i].color.to_vec()));v.push((SOURCES[i],input.flashes[i].source.to_vec()));}v
    }
}
/// Clouds.update's maps for one live frame (Clouds.ts `update` and `refreshMaps`): the column tops
/// (and the deck's mean), a rescale of the panorama when its power of two changes, then one phase of
/// the panorama's pattern and `shadow_rows` of the shadow map's rows, or every phase and row when
/// `full`. Returns the panorama's store (`domeStore`) the frame wrote at.
pub fn encode_live_maps(device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&Atmosphere,cloud:&CloudGpu,state:&FrameState,frame:u64,full:bool,shadow_rows:u32,dome_stops:&mut Option<f64>)->Result<f64,String>{
    cloud.encode(device,encoder,atmo,&mut base("cloud-column-top",state)?)?;
    if scalar(state,"clouds.deckShadowShare")?>0. && scalar(state,"clouds.shadowShare")?<1. {
        cloud.encode(device,encoder,atmo,&mut base("cloud-deck-mean",state)?)?;
        cloud.encode(device,encoder,atmo,&mut base("cloud-deck-mean-sum",state)?)?;
    }
    let stops=scalar(state,"clouds.storeStops")?;let store=2f64.powf(stops);
    if !store.is_finite()||store<=0.{return Err("invalid dome store".into());}
    let restore=*dome_stops!=Some(stops);let rescale=restore&&dome_stops.is_some();
    if rescale&&!full{
        let factor=[2f64.powf(stops-dome_stops.unwrap_or(stops))];
        for name in ["cloud-rescale-a","cloud-rescale-b"]{let mut u=base(name,state)?;set_if(&mut u,"clouds.domeRescale",&factor)?;cloud.encode(device,encoder,atmo,&mut u)?;}
    }
    *dome_stops=Some(stops);
    let order=dome_order();let whole_dome=full||(restore&&!rescale);
    let phases:Vec<[u32;2]>=if whole_dome{order.to_vec()}else{vec![order[(frame%order.len() as u64)as usize]]};
    for phase in phases{
        let mut u=base("cloud-panorama",state)?;u.set("clouds.phase",&phase.map(f64::from))?;u.set("clouds.domeStore",&[store])?;u.set("nodeUniform91",&[1.])?;
        cloud.encode(device,encoder,atmo,&mut u)?;
    }
    let phases=SHADOW_ORDER.len() as u64;let passes=if full{phases}else{u64::from(shadow_rows).clamp(1,phases)};
    let first=if full{0}else{(frame*passes)%phases};
    for k in 0..passes{
        let mut u=base("cloud-shadow",state)?;u.set("clouds.shadowRow",&[SHADOW_ORDER[((first+k)%phases)as usize] as f64])?;
        cloud.encode(device,encoder,atmo,&mut u)?;
    }
    Ok(store)
}
/// The column tops (and the deck's mean) alone: the light on the layer's tops that the dome and
/// the haze read, for a live frame that keeps its cloud maps.
pub fn encode_columns(device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&Atmosphere,cloud:&CloudGpu,state:&FrameState)->Result<(),String>{
    cloud.encode(device,encoder,atmo,&mut base("cloud-column-top",state)?)?;
    if scalar(state,"clouds.deckShadowShare")?>0. && scalar(state,"clouds.shadowShare")?<1. {
        cloud.encode(device,encoder,atmo,&mut base("cloud-deck-mean",state)?)?;
        cloud.encode(device,encoder,atmo,&mut base("cloud-deck-mean-sum",state)?)?;
    }
    Ok(())
}
/// `rows` of the cloud shadow map's phases for live frame `frame` (Clouds.ts `refreshMaps`'s shadow
/// share): the shadow along the key light follows the sun while the panorama is kept.
pub fn encode_shadow_rows(device:&wgpu::Device,encoder:&mut wgpu::CommandEncoder,atmo:&Atmosphere,cloud:&CloudGpu,state:&FrameState,frame:u64,rows:u32)->Result<(),String>{
    let phases=SHADOW_ORDER.len() as u64;let passes=u64::from(rows).clamp(1,phases);let first=(frame*passes)%phases;
    for k in 0..passes{
        let mut u=base("cloud-shadow",state)?;u.set("clouds.shadowRow",&[SHADOW_ORDER[((first+k)%phases)as usize] as f64])?;
        cloud.encode(device,encoder,atmo,&mut u)?;
    }
    Ok(())
}
/// The live view history `ping` wrote, its depth, and the flash trace.
pub fn live_view_output(cloud:&CloudGpu,ping:usize)->Result<(&wgpu::TextureView,&wgpu::TextureView,&wgpu::TextureView),String>{
    let suffix=if ping==0{"A"}else{"B"};
    let get=|name:&str|cloud.view.textures.get(name).map(|t|&t.view).ok_or_else(||format!("missing {name}"));
    Ok((get(&format!("cloudView{suffix}"))?,get(&format!("cloudViewDepth{suffix}"))?,get("cloudFlashTrace")?))
}
/// The dome's cloud fields for a live frame (Clouds.trace's `viewCam`, `viewValid`, `viewUnscale`),
/// with the last traced slot's values, as Settle::apply_dome for the frozen view.
pub fn apply_live_dome(snapshot:&mut Snapshot,values:&[(&'static str,Vec<f64>)],view_cam:([[f64;3];3],[f64;2]),valid:bool,view_scale:f64,dome_read:f64,pre_exposure:f64)->Result<(),String>{
    if !dome_read.is_finite()||dome_read<=0.||!view_scale.is_finite()||view_scale<=0.{return Err("Ponlai live dome needs a cloud map and view".into());}
    let (b,tan)=view_cam;
    for (name,value) in [("clouds.viewCam.right",b[0].to_vec()),("clouds.viewCam.up",b[1].to_vec()),("clouds.viewCam.fwd",b[2].to_vec()),("clouds.viewCam.tan",tan.to_vec()),("clouds.viewValid",vec![if valid{1.}else{0.}]),("clouds.viewUnscale",vec![1./view_scale]),("clouds.domeTexel",vec![0.5/1024.,0.5/256.]),("clouds.domeRead",vec![dome_read]),("storePress.read",vec![1.]),("preExposure.inverse",vec![1./pre_exposure]),("preExposure.scale",vec![pre_exposure])]{snapshot.set(1,0,name,&value)?;}
    for (name,value) in values {if snapshot.fields().any(|(g,b,_,s,_)|g==1&&b==0&&s==*name){snapshot.set(1,0,name,value)?;}}
    Ok(())
}
/// The view's write scale at pre-exposure `pre` (Clouds.ts `storeScale`, storePress.store = 1).
pub fn view_scale(pre:f64)->f64{pre*VIEW_HEADROOM}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn settle_cycle_count_and_order(){let mut counts=[0u32;16];for k in 0..SETTLE_SLOTS{counts[VIEW_ORDER[(k%16)as usize]as usize]+=1;}assert_eq!(counts,[12;16]);assert_eq!(SETTLE_SLOTS,192);}
}
