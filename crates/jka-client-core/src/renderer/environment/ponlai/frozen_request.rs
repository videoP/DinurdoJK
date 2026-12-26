//! One immutable production state assembly for all native cached-sky passes.
//! The gameplay owner supplies actual clock/weather/wind/camera values, not
//! Blue Water approximations. Upstream: Sky.followClock, Clouds.update,
//! RenderStages.prepareHaze, Clouds.shadowFade defaults and PreExposure.ts.
use super::{Medium,View,capture::CaptureKey,cloud_schedule::{Flash,FrozenView},
    day_cycle::DayCycle,generation::Request,haze_gpu::CloudShadowState,
    haze_state::{self,HazeState},sky_track::FrameState,weather::{Sky,Weather}};

/// Upstream PreExposure.ts: Math.round(ev)-3, clamped to [-8,22]. A
/// missing measurement is the original fresh/cut value (P=0), NOT a final
/// measured exposure. The display meter must still close the feedback loop.
pub fn pre_exposure_stops(ev:Option<f64>)->i32 {
    match ev.filter(|v|v.is_finite()) { Some(ev)=>((ev+0.5).floor()-3.).clamp(-8.,22.) as i32,None=>0 }
}
/// CloudShadow constructor defaults in Clouds.ts / CloudModel.ts. The
/// cloud shadow map spans 12 km and is centred at the original world origin.
/// Do not re-centre only the readers; that would disagree with the map writer.
pub fn frozen_cloud_shadow(eye:[f64;3],displacement:[f64;2],gust_time:f64)->CloudShadowState {
    CloudShadowState{origin:eye,centre:[0.,0.],fade:[10./6000_f64.powi(2),-10.,0.,0.],fade_direction:[0.,-1.,0.],wind_displacement:displacement,gust_time}
}
/// Exact RenderStages.ts fog-weather front share (not the fog density).
pub fn fog_weather_share(weather:&Weather)->f64 {
    let p=weather.progress();let blend=p*p*(3.-2.*p);
    (if weather.origin()==Sky::Fog {1.-blend}else{0.})+(if weather.target==Sky::Fog {blend}else{0.})
}
#[derive(Clone,Copy)]
pub struct Inputs {
    pub hour:f32,pub lunar_phase:f64,pub scene_time:f64,
    /// Actual integrated wind state from the owner, in Ponlai metres.
    pub wind_axis:[f64;2],pub displacement:[f64;2],pub gust_time:f64,
    /// Actual frozen view position in the same Y-up metre space as shadows.
    pub eye:glam::Vec3,pub medium:Medium,pub atmosphere:View,
    /// Last measured exposure, or None on a fresh cut. Not a guessed EV.
    pub measured_ev:Option<f64>,
    /// Actual incident fill and display offset from the environment owner.
    pub sky_fill:f64,pub exposure_offset:f64,pub cube_size:u32,pub cloud_view_size:[u32;2],
    pub haze_subsamples:u32,pub light_taps:usize,pub band_push:f64,
    pub day_fog:bool,pub sea_fog:bool,
    /// Upstream MOON (elevation, turn) degrees; [20, 0] is the upstream default.
    pub moon:[f64;2],
    /// Upstream render.cloudOverride: replaces the weather's coverage everywhere.
    pub cloud_cover:Option<f64>,
    pub engine:Option<super::day_cycle::EngineLighting>,
    pub clouds_enabled:bool,
    /// The engine's wind speed in m/s, replacing the Ponlai wind level (heading goes in the Weather).
    pub wind_speed:Option<f64>,
    pub settle_cycles:u32,pub cached:bool,
    /// Upstream debug tunables (clouds and decked-sky haze).
    pub tune:super::tune::Tune,
}
impl Inputs {
    pub fn assemble(self,weather:&Weather,key_lift:bool)->Result<Request,String>{
        if !self.eye.is_finite() || self.eye.y<0. || self.eye.y>=100000.
            || !self.scene_time.is_finite() || self.scene_time<0.
            || !self.gust_time.is_finite() || !(0. ..100.).contains(&self.gust_time)
            || !(1..=4096).contains(&self.cube_size) || self.cloud_view_size.iter().any(|v|*v<8||*v>4096)
            || !(1..=8).contains(&self.haze_subsamples) || !(1..=6).contains(&self.light_taps)
            || !self.band_push.is_finite() || !(0. ..=1.5).contains(&self.band_push) {
            return Err("invalid Ponlai frozen capture inputs".into());
        }
        let mut clock=DayCycle::default();clock.set_engine_hour(self.hour).map_err(str::to_owned)?;
        clock.set_phase(self.lunar_phase).map_err(str::to_owned)?;
        // The display EV the capture is pre-exposed for (P + 3): it keys the cube already (pre_exposure_bits).
        let display_ev=self.measured_ev.filter(|v|v.is_finite()).map(|ev|f64::from(pre_exposure_stops(Some(ev))+3));
        let day=if let Some(mut engine)=self.engine {
            engine.display_ev=display_ev;
            clock.set_engine_moon(self.moon[0],self.moon[1]).map_err(str::to_owned)?;
            clock.snapshot_engine(Some(engine))
        } else {
            clock.set_moon(self.moon[0],self.moon[1]).map_err(str::to_owned)?;
            clock.snapshot()
        };let mut w=weather.state();
        if !self.clouds_enabled {w.coverage=0.;w.streaks=0.;}
        // RenderStages.ts prepareSkyState: the override replaces state.coverage before track and haze.
        if let Some(c)=self.cloud_cover{if !(0. ..=1.).contains(&c){return Err("invalid Ponlai cloud cover".into());}w.coverage=c;}
        if let Some(s)=self.wind_speed{if !s.is_finite()||s<0.{return Err("invalid Ponlai wind speed".into());}w.wind_speed=s;}let shares=weather.sky_mix();
        let eye=self.eye.to_array().map(f64::from);
        // Upstream atmosphere sky rows use a fixed 2 m reference, not the
        // moving cloud-view camera height. Preserve that production default.
        let tune=self.tune.sanitized();
        let mut state=FrameState::evaluate(&day,w,shares,self.medium,self.atmosphere,0.002,&tune)?;
        state.follow_clock(self.scene_time,self.wind_axis,self.displacement,eye,self.light_taps)?;
        let key=haze_state::key_at(day.elevation,day.rising(),shares,w.wind_speed,w.rain,
            if self.day_fog{1.}else{0.},if self.sea_fog{1.}else{0.},fog_weather_share(weather),&tune)?;
        let haze=HazeState::prepare(&key,w,&state)?;
        let scale=2_f32.powi(pre_exposure_stops(self.measured_ev));
        let view=FrozenView{haze:haze.cloud_medium,flashes:[Flash::INACTIVE;4],flash_on:0.,pre_exposure:f64::from(scale)};
        let cloud_shadow=frozen_cloud_shadow(eye,self.displacement,self.gust_time);
        // JKA display calibration: Ponlai's native night exposure is brighter than
        // Blue Water even with zero added airglow. Fade in a night-only EV offset;
        // retain upstream standalone exposure and all physical lighting inputs.
        let night_offset=if day.engine.is_some(){-2.0*day.night_visibility}else{0.};
        let sunset_offset=if day.engine.is_some_and(|e|e.sun_experiments&8!=0){low_sun_exposure_hold(day.elevation)}else{0.};
        let mut look=super::display_state::FrozenLook::new(&day,shares,&state,key_lift,self.sky_fill,self.exposure_offset+night_offset+sunset_offset)?;

        look.sea_haze=super::display_state::SeaHaze::new(&haze,self.band_push,f64::from(scale)).map_err(|e|eprintln!("[PONLAI] sea haze: {e}")).ok();
        // LightShafts.ts `update`'s fogVisibility: the haze's transmittance toward the flare's body
        // from the eye (VolumetricHaze.ts `transmittance`)
        if let Some(h)=look.sea_haze.as_ref(){look.bloom.flare.transmittance=super::display_state::sky_transmittance(eye[1],look.bloom.flare.direction,h);}
        let look=std::sync::Arc::new(look);
        // Host::desire seals the identity against actual immutable depth bytes.
        // A zero digest here is not a valid disk-cache key.
        Ok(Request{key:CaptureKey{scene_digest:[0;32],size:self.cube_size,pre_exposure_bits:scale.to_bits(),eye_bits:self.eye.to_array().map(f32::to_bits)},
            state,look,medium:self.medium,view,view_size:self.cloud_view_size,band_push:self.band_push,haze,cloud_shadow,haze_subsamples:self.haze_subsamples,settle_cycles:self.settle_cycles,cached:self.cached})
    }
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn original_pre_exposure_rounding(){
        assert_eq!(pre_exposure_stops(None),0);assert_eq!(pre_exposure_stops(Some(-1.5)),-4);
        assert_eq!(pre_exposure_stops(Some(3.5)),1);assert_eq!(pre_exposure_stops(Some(-100.)),-8);assert_eq!(pre_exposure_stops(Some(100.)),22);
    }
    #[test] fn weather_fog_share_follows_front(){
        let mut w=Weather::new(Sky::Fair,None,None).unwrap();assert_eq!(fog_weather_share(&w),0.);
        w.set_weather(Sky::Fog,10.,None,None).unwrap();w.update(2.5).unwrap();assert_eq!(fog_weather_share(&w),0.15625);
        w.update(7.5).unwrap();assert_eq!(fog_weather_share(&w),1.);
    }
    #[test] fn request_uses_one_clock_eye_and_haze(){
        let input=Inputs{hour:18.,lunar_phase:0.5,scene_time:1.,wind_axis:[1.,0.],displacement:[2.,0.],gust_time:0.1,
            eye:glam::Vec3::new(2.,15.,4.),medium:Medium::default(),atmosphere:View::default(),measured_ev:Some(5.),
            sky_fill:1.,exposure_offset:0.,cube_size:512,cloud_view_size:[512;2],haze_subsamples:1,light_taps:6,band_push:0.,day_fog:false,sea_fog:false,moon:[20.,0.],cloud_cover:None,engine:None,clouds_enabled:true,wind_speed:None,settle_cycles:super::cloud_schedule::SETTLE_CYCLES,cached:true,tune:super::tune::Tune::upstream()};
        let r=input.assemble(&Weather::default(),true).unwrap();
        assert_eq!(r.key.eye_bits.map(f32::from_bits),[2.,15.,4.]);assert_eq!(r.cloud_shadow.origin,[2.,15.,4.]);
        assert_eq!(r.view.haze.layer,r.haze.cloud_medium.layer);assert_eq!(r.view.haze.ground,r.haze.cloud_medium.ground);
        assert_eq!(r.view.pre_exposure,4.);assert_eq!(r.state.get("clouds.camXZ"),Some(&[2.,4.][..]));
        assert_eq!(r.look.sky_fill,1.);assert_eq!(r.look.offset,0.);assert_eq!(r.state.get("clouds.evolve"),Some(&[2.5][..]));assert_eq!(r.key.scene_digest,[0;32]);
    }
}

/// r_ponlaiSunsetHazeAB bit 2 (sun_experiments 8). JKA display calibration, NOT upstream: the incident
/// meter exposes for a level white card, whose light falls with the sun's sine, so near the horizon it
/// opens the exposure while the sky about the sun stays bright and clips white. Hold the sky's EV down
/// by LOW_SUN_HOLD stops while the sun is low (measured at costadelsol, sun 3.5 degrees: -2 shows the
/// disc, -3 the disc and an orange horizon, about Blue Water's dusk level), easing out to the upstream
/// exposure by 8 degrees (from 2 at full hold; from 12 it dulled a still-blue sky at 7 degrees) and,
/// after sunset, into the night offset by -6 degrees. Exposing for the
/// sky's geometric mean instead (upstream's sky share at 1) was measured brighter, not darker: a
/// sunset sky's mean is dim and the band about the sun lies many stops over it.
/// -4.5 (2026-12-25, whole-frame grade; the user found -3 a bit too white): at -3 the sun and the sky about it were both
/// near white; -4 is still pale, -5 and -6 show more of the disc's colour but blacken the wide sky.
const LOW_SUN_HOLD:f64=-4.5;
fn low_sun_exposure_hold(elevation:f64)->f64{
    let s=|a:f64,b:f64,x:f64|{let t=((x-a)/(b-a)).clamp(0.,1.);t*t*(3.-2.*t)};
    LOW_SUN_HOLD*(1.-s(2.,8.,elevation))*s(-6.,-1.,elevation)
}
