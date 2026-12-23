//! Production/default island look from Ponlai DayCycle.ts, DayLook.ts and island/look/Day.ts.
//! No Blue Water celestial arc or debug tunable overrides. All calculations use JS-equivalent f64.
use std::f64::consts::{PI, TAU};
pub type Vec3 = [f64; 3];
const DEG: f64 = 180.0 / PI;
const NOON_AZIMUTH: f64 = 1.166480189932717;
const INCLINATION: f64 = 52.0 / DEG;
fn dot(a: Vec3,b: Vec3)->f64 {a[0]*b[0]+a[1]*b[1]+a[2]*b[2]}
fn scale(a: Vec3,s:f64)->Vec3 {a.map(|v|v*s)}
fn add(a:Vec3,b:Vec3)->Vec3 {std::array::from_fn(|i|a[i]+b[i])}
fn norm(a:Vec3)->Vec3 {scale(a,1.0/dot(a,a).sqrt())}
fn cross(a:Vec3,b:Vec3)->Vec3 {[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]]}
fn west()->Vec3 {[NOON_AZIMUTH.sin(),0.0,-NOON_AZIMUTH.cos()]}
fn wrap(v:f64,period:f64)->f64 {(v%period+period)%period}
fn smoothstep(low:f64,high:f64,value:f64)->f64 {let t=((value-low)/(high-low)).clamp(0.,1.);t*t*(3.-2.*t)}
fn ramp(e:f64,window:[f64;2])->f64 {1.-smoothstep(window[0],window[1],e)}
fn mix(a:f64,b:f64,t:f64)->f64 {a+(b-a)*t}
fn dusk(e:f64,depth:f64)->f64 {let t=((e+11.)/4.).clamp(0.,1.);let ease=3./4.;let x=if t<ease {t/ease}else{1.};let u=if t<ease{ease*x*x*(2.-x)}else{t};let least=2_f64.powf(-depth);(least.powf(u)-least)/(1.-least)}
fn share(e:f64,rising:bool,cloud:f64,morning:[f64;2],clouded:[f64;2],depth:f64)->f64 {let clear=if rising{ramp(e,morning)}else{dusk(e,depth)};mix(clear,ramp(e,clouded),cloud)}
pub fn sun_elevation_at(hour:f64)->f64 {(INCLINATION.sin()*((hour-12.)/24.*TAU).cos()).asin()*DEG}
pub fn preset_hour(elevation:f64,rising:bool)->f64 {let h=(elevation.to_radians().sin()/INCLINATION.sin()).clamp(-1.,1.).acos()/TAU*24.;if rising{12.-h}else{12.+h}}
pub fn sun_rising(dir:Vec3)->bool {dot(dir,west())<0.}
/// MOON's (elevation, turn) in degrees for a world direction toward the moon (inverse of `moonDirection`).
pub fn moon_placement(toward:Vec3)->(f64,f64) {let t=norm(toward);(t[1].clamp(-1.,1.).asin()*DEG,wrap((NOON_AZIMUTH-t[2].atan2(t[0]))*DEG+180.,360.)-180.)}
/// Column-major Three Matrix3, not the JKA coordinate frame.
fn star_frame()->[f64;9]{let e=(90.-38.)/DEG;let meridian=[e.cos()*NOON_AZIMUTH.cos(),e.sin(),e.cos()*NOON_AZIMUTH.sin()];let pole=norm(cross(west(),meridian));let angle=14./24.*TAU;let x=add(scale(meridian,angle.cos()),scale(west(),angle.sin()));let y=add(scale(meridian,angle.sin()),scale(west(),-angle.cos()));[x[0],y[0],pole[0],x[1],y[1],pole[1],x[2],y[2],pole[2]]}
fn base_exposure(e:f64)->f64 {
    let rows=[(-12.,25.*2_f64.powf(12.44)),(-11.,25.*2_f64.powf(12.37)),(-10.,25.*2_f64.powf(10.38)),(-9.,25.*2_f64.powf(6.27)),(-8.,25.*2_f64.powf(2.26)),(-7.,25.),(-6.,25.),(-2.65,19.),(0.,11.),(2.,10.),(6.6,5.5),(13.2,3.4),(16.5,2.85),(19.75,2.4),(26.2,1.82),(32.5,1.48),(50.,1.19)];
    if e<=rows[0].0{return rows[0].1;} for row in rows.windows(2){let (e0,x0)=row[0];let (e1,x1)=row[1];if e<=e1{return x0*(x1/x0).powf((e-e0)/(e1-e0));}}1.19
}
/// Shortest-arc quaternion rotation as Three's setFromUnitVectors + slerpQuaternions.
fn turn_key(sun:Vec3,moon:Vec3,t:f64)->Vec3 {
    if t==0.{return sun;}if t==1.{return moon;}
    let axis=cross(sun,moon);let r=1.+dot(sun,moon);let len=(dot(axis,axis)+r*r).sqrt();if len<1e-10{let axis=norm(cross(sun,if sun[1].abs()>0.9{[1.,0.,0.]}else{[0.,1.,0.]}));return add(scale(sun,(PI*t).cos()),scale(cross(axis,sun),(PI*t).sin()));}let q=scale(axis,1./len);let w=r/len;
    let (q,w)=if w>=1.-f64::EPSILON {let v=scale(q,t);let a=1.+t*(w-1.);let l=(dot(v,v)+a*a).sqrt();(scale(v,1./l),a/l)}else{let half=w.acos();let sine=(1.-w*w).sqrt();(scale(q,(t*half).sin()/sine),((1.-t)*half).sin()/sine+w*(t*half).sin()/sine)};
    let uv=scale(cross(q,sun),2.);add(add(sun,scale(uv,w)),cross(q,uv))
}
/// Host bridge only: the upstream standalone clock retains its authored defaults.
#[derive(Clone,Copy,Debug)]
pub struct EngineLighting {pub sun:Vec3,pub sun_color:Vec3,pub sun_intensity:f64,pub moon_intensity:f64,pub night_sky:f64,pub sun_size:f64,pub moon_size:f64,pub sun_experiments:u8,
    /// The display's metered EV as the capture's pre-exposure gives it (round(EV) = P + 3); None before a reading.
    pub display_ev:Option<f64>}
#[derive(Clone,Copy,Debug)]
pub struct DaySnapshot {pub engine:Option<EngineLighting>,pub hour:f64,pub day:u64,pub sun_dir:Vec3,pub moon_dir:Vec3,pub moon_sun_dir:Vec3,pub key_dir:Vec3,pub handoff:f64,pub elevation:f64,pub azimuth:f64,pub moon_elevation:f64,pub moon_azimuth:f64,pub moon_phase:f64,pub moon_illumination:f64,pub moon_visibility:f64,pub moon_key_gain:f64,pub star_frame:[f64;9],pub daylight:f64,pub night_visibility:f64,pub exposure:f64,pub overcast_adaptation:f64,pub night_sky_level:f64}
#[derive(Clone,Copy,Debug)]
pub struct NightWeights {pub display:f64,pub exposure:f64,pub stars:f64,pub sky:f64,pub ambient:f64,pub glow:f64,pub cloud_moon:f64}
impl DaySnapshot {
    pub fn rising(&self)->bool {if self.engine.is_some(){self.hour<12.}else{sun_rising(self.sun_dir)}}
    pub fn weights(&self,cloud:f64)->NightWeights {let e=self.elevation;let rising=self.rising();let night=1.-smoothstep(0.2,0.45,self.daylight);let clear=ramp(e,if rising{[-12.,-7.]}else{[-11.,-7.]});let display=mix(clear,night,cloud);let ambient=share(e,rising,cloud,[-12.,-7.],[-5.,1.],8.);NightWeights{display,exposure:mix(clear,ramp(e,[-5.,0.]),cloud),stars:if rising{display}else{mix(dusk(e,7.25),night,cloud)},sky:share(e,rising,cloud,[-13.,-3.],[-6.,2.],6.25),ambient,glow:ambient,cloud_moon:if rising{ramp(e,[-7.,-3.])}else{mix(dusk(e,9.),ramp(e,[-7.,-3.]),cloud)}}}
}
#[derive(Clone,Copy,Debug)]
pub struct DayCycle {hour:f64,day:u64,phase:f64,moon:[f64;2],seconds_per_day:f64,lunar_days:f64,pub paused:bool,pub advance_moon_phase:bool}
impl Default for DayCycle {fn default()->Self {Self{hour:preset_hour(26.2,false),day:0,phase:0.5,moon:[20.,0.],seconds_per_day:2880.,lunar_days:29.53,paused:false,advance_moon_phase:false}}}
impl DayCycle {
    pub fn set_hour(&mut self,hour:f64)->Result<(), &'static str>{if !hour.is_finite(){return Err("nonfinite hour");}self.hour=wrap(hour,24.);Ok(())}
    /// Existing JKA effective manual/system hour; 24..27 wraps without modifying phase/day count.
    /// Caller owns system-clock sampling and cached/realtime scheduling. Never advances a second clock.
    pub fn set_engine_hour(&mut self,hour:f32)->Result<(), &'static str>{self.set_hour(hour as f64)}
    pub fn set_phase(&mut self,phase:f64)->Result<(), &'static str>{if !phase.is_finite(){return Err("nonfinite phase");}self.phase=wrap(phase,1.);Ok(())}
    /// Upstream MOON tunable (DayCycle.ts): elevation 15..40 degrees, turn -180..180 degrees from the noon meridian.
    pub fn set_moon(&mut self,elevation:f64,turn:f64)->Result<(), &'static str>{if !elevation.is_finite()||!turn.is_finite(){return Err("nonfinite moon");}self.moon=[elevation.clamp(15.,40.),turn.clamp(-180.,180.)];Ok(())}
    pub fn set_engine_moon(&mut self,elevation:f64,turn:f64)->Result<(), &'static str>{if !elevation.is_finite()||!turn.is_finite(){return Err("nonfinite moon");}self.moon=[elevation.clamp(-90.,90.),turn.clamp(-180.,180.)];Ok(())}
    pub fn set_day_length(&mut self,seconds:f64)->Result<(), &'static str>{if !seconds.is_finite()||seconds<=0.{return Err("invalid day length");}self.seconds_per_day=seconds;Ok(())}
    pub fn set_lunar_period(&mut self,days:f64)->Result<(), &'static str>{if !days.is_finite()||days<=0.{return Err("invalid lunar period");}self.lunar_days=days;Ok(())}
    pub fn advance(&mut self,dt:f64)->Result<(), &'static str>{if !dt.is_finite()||dt<0.{return Err("invalid day dt");}if self.paused||dt==0.{return Ok(());}let days=dt/self.seconds_per_day;let hours=self.hour+days*24.;let step=if self.advance_moon_phase{days/self.lunar_days}else{0.};if !hours.is_finite()||!step.is_finite(){return Err("clock overflow");}self.day=self.day.checked_add((hours/24.).floor() as u64).ok_or("day overflow")?;self.hour=wrap(hours,24.);self.phase=wrap(self.phase+step,1.);Ok(())}
    pub fn snapshot(&self)->DaySnapshot {self.snapshot_engine(None)}
    pub fn snapshot_engine(&self,engine:Option<EngineLighting>)->DaySnapshot {
        let angle=(self.hour-12.)/24.*TAU;let c=angle.cos();let s=angle.sin();let sun=norm([INCLINATION.cos()*c*NOON_AZIMUTH.cos()+s*NOON_AZIMUTH.sin(),INCLINATION.sin()*c,INCLINATION.cos()*c*NOON_AZIMUTH.sin()-s*NOON_AZIMUTH.cos()]);
        let sun=engine.map_or(sun,|v|norm(v.sun));
        let e=self.moon[0]/DEG;let azimuth=NOON_AZIMUTH-self.moon[1]/DEG;let moon=[e.cos()*azimuth.cos(),e.sin(),e.cos()*azimuth.sin()];let tangent=add(west(),scale(moon,-dot(west(),moon)));let mw=if dot(tangent,tangent)<1e-12{norm(cross(moon,[0.,1.,0.]))}else{norm(tangent)};let phase=self.phase*TAU;let moon_sun=add(scale(moon,phase.cos()),scale(mw,phase.sin()));
        let elevation=sun[1].clamp(-1.,1.).asin()*DEG;let daylight=smoothstep(-7.,8.,elevation);let adaptation=1.+0.6*smoothstep(-14.,-5.,elevation)*(1.-smoothstep(4.,18.,elevation));let exposure=base_exposure(elevation);let visibility=smoothstep(0.,5.,-elevation)*if engine.is_some(){smoothstep(0.,0.5,self.moon[0])}else{1.};let handoff=ramp(elevation,[-2.5,-0.7]);
        DaySnapshot{engine,hour:self.hour,day:self.day,sun_dir:sun,moon_dir:moon,moon_sun_dir:moon_sun,key_dir:turn_key(sun,moon,handoff),handoff,elevation,azimuth:sun[2].atan2(sun[0])*DEG,moon_elevation:self.moon[0],moon_azimuth:moon[2].atan2(moon[0])*DEG,moon_phase:self.phase,moon_illumination:(1.-phase.cos())*0.5,moon_visibility:visibility,moon_key_gain:ramp(elevation,[-4.5,-2.5])*visibility,star_frame:star_frame(),daylight,night_visibility:1.-smoothstep(-15.,-3.,elevation),exposure,overcast_adaptation:5.*smoothstep(-6.,-1.,elevation)*(1.-daylight),night_sky_level:(4.4*1.25*adaptation/exposure).min(1.)}
    }
}
