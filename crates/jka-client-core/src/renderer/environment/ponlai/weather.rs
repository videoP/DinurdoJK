//! Production/default Weather.ts state, presets and front interpolation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Sky {Clear,Fair,Cloudy,Overcast,Rain,Storm,Fog}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Wind {Light,Gentle,Fresh,Strong}
#[derive(Clone,Copy,Debug)]
pub struct State {
    pub coverage:f64,
    pub density:f64,
    pub direct_visibility:f64,
    pub cast_shadow:f64,
    pub shadow_density:f64,
    pub glint_spread:f64,
    pub ambient_gain:f64,
    pub day_sky:f64,
    pub day_sky_exponent:f64,
    pub moon_sky:f64,
    pub moon_sky_exponent:f64,
    pub seen_night:f64,
    pub haze:f64,
    pub rain:f64,
    pub fog:f64,
    pub storm:f64,
    pub streaks:f64,
    pub wind_speed:f64,
    pub wind_direction:f64,
    pub gustiness:f64,
    pub wetness:f64,
    pub showers:f64,
}
impl State {
    fn endpoint(sky:Sky,wind:Wind,heading:f64)->Self {
        let v=match sky {
            Sky::Clear=>[0.0,0.8,1.0,1.0,1.0,0.0,1.0,1.0,0.0,1.0,0.0,2.9,0.003,0.0,0.0,0.0,0.3],
            Sky::Fair=>[0.32,0.9,0.97,1.0,1.0,0.0,0.99,1.0,0.0,1.0,0.0,1.9,0.003,0.0,0.0,0.0,0.3],
            Sky::Cloudy=>[0.67,1.05,1.0,1.0,1.0,0.0,0.91,1.0,0.0,1.0,0.0,2.9,0.0021,0.0,0.0,0.0,0.0],
            Sky::Overcast=>[0.94,1.6,1.0,1.0,1.0,0.0,0.76,0.092,1.15,0.173,1.24,0.0,0.00974,0.0,0.08,0.0,0.0],
            Sky::Rain=>[1.0,2.6,0.14,1.0,1.0,0.0,0.62,1.0,0.0,1.0,0.0,0.0,0.0095,0.75,0.22,0.0,0.0],
            Sky::Storm=>[1.0,3.4,0.06,1.0,1.0,0.0,0.45,1.0,0.0,1.0,0.0,0.0,0.0135,1.0,0.3,1.0,0.0],
            Sky::Fog=>[0.75,0.85,0.6,1.0,1.0,0.0,0.92,1.0,0.0,1.0,0.0,0.0,0.0046,0.0,1.0,0.0,0.4],
        };let (speed,gustiness)=match wind {
            Wind::Light=>(1.5,1.5),
            Wind::Gentle=>(3.8,1.4),
            Wind::Fresh=>(7.0,1.35),
            Wind::Strong=>(11.0,1.3),
        };Self{coverage:v[0],density:v[1],direct_visibility:v[2],cast_shadow:v[3],shadow_density:v[4],glint_spread:v[5],ambient_gain:v[6],day_sky:v[7],day_sky_exponent:v[8],moon_sky:v[9],moon_sky_exponent:v[10],seen_night:v[11],haze:v[12],rain:v[13],fog:v[14],storm:v[15],streaks:v[16],wind_speed:speed,wind_direction:wrap(heading),gustiness,wetness:v[13]*0.8,showers:v[13]}
    }
    fn interpolate(self,to:Self,t:f64,finished:bool)->Self{ if finished {return Self{wetness:self.wetness,showers:self.showers,..to};} Self{coverage:self.coverage+(to.coverage-self.coverage)*t,density:self.density+(to.density-self.density)*t,direct_visibility:self.direct_visibility+(to.direct_visibility-self.direct_visibility)*t,cast_shadow:self.cast_shadow+(to.cast_shadow-self.cast_shadow)*t,shadow_density:self.shadow_density+(to.shadow_density-self.shadow_density)*t,glint_spread:self.glint_spread+(to.glint_spread-self.glint_spread)*t,ambient_gain:self.ambient_gain+(to.ambient_gain-self.ambient_gain)*t,day_sky:self.day_sky+(to.day_sky-self.day_sky)*t,day_sky_exponent:self.day_sky_exponent+(to.day_sky_exponent-self.day_sky_exponent)*t,moon_sky:self.moon_sky+(to.moon_sky-self.moon_sky)*t,moon_sky_exponent:self.moon_sky_exponent+(to.moon_sky_exponent-self.moon_sky_exponent)*t,seen_night:self.seen_night+(to.seen_night-self.seen_night)*t,haze:self.haze+(to.haze-self.haze)*t,rain:self.rain+(to.rain-self.rain)*t,fog:self.fog+(to.fog-self.fog)*t,storm:self.storm+(to.storm-self.storm)*t,streaks:self.streaks+(to.streaks-self.streaks)*t,wind_speed:self.wind_speed+(to.wind_speed-self.wind_speed)*t,gustiness:self.gustiness+(to.gustiness-self.gustiness)*t,wind_direction:self.wind_direction+heading_delta(self.wind_direction,to.wind_direction)*t,wetness:self.wetness,showers:self.showers}}
}
fn wrap(h:f64)->f64 {(h%360.+360.)%360.}
fn heading_delta(a:f64,b:f64)->f64 {(((b-a)%360.)+540.)%360.-180.}
fn smooth(t:f64)->f64 {t*t*(3.-2.*t)}
fn integral(t:f64)->f64 {t*t*t*(1.-0.5*t)}
fn duration(dt:f64)->Result<(), &'static str>{if dt.is_finite()&&dt>=0.{Ok(())}else{Err("invalid weather duration")}}
fn sky_mix(sky:Sky)->[f64;4]{let mut m=[0.;4];m[match sky{Sky::Clear=>0,Sky::Fair=>1,Sky::Cloudy=>2,_=>3}]=1.;m}
fn preset_wind(sky:Sky)->Option<Wind>{match sky{Sky::Rain=>Some(Wind::Fresh),Sky::Storm=>Some(Wind::Strong),Sky::Fog=>Some(Wind::Light),_=>None}}
fn draw(seed:&mut u32)->f64{*seed=seed.wrapping_add(0x6D2B79F5);let s=*seed;let mut t=(s^(s>>15)).wrapping_mul(s|1);t^=t.wrapping_add((t^(t>>7)).wrapping_mul(t|61));(t^(t>>14)) as f64/4294967296.}
fn next_sky(sky:Sky,pick:f64)->Sky{match sky{Sky::Clear=>Sky::Fair,Sky::Fair=>Sky::Clear,Sky::Fog if pick<0.4=>Sky::Clear,_=>Sky::Fair}}
#[derive(Clone,Copy,Debug)]
pub struct Weather {current:State,from:State,to:State,pub target:Sky,origin:Sky,wind:Wind,heading:f64,mix:[f64;4],mix_from:[f64;4],mix_to:[f64;4],elapsed:f64,duration:f64,pub auto:bool,dwell:f64,seed:u32,wind_seed:u32}
impl Default for Weather{fn default()->Self{Self::new(Sky::Fair,None,None).unwrap()}}
impl Weather {
    pub fn new(sky:Sky,wind:Option<Wind>,heading:Option<f64>)->Result<Self,&'static str>{let wind=wind.or(preset_wind(sky)).unwrap_or(Wind::Gentle);let heading=heading.unwrap_or(40.);if !heading.is_finite(){return Err("invalid wind heading");}let heading=wrap(heading);let s=State::endpoint(sky,wind,heading);let m=sky_mix(sky);Ok(Self{current:s,from:s,to:s,target:sky,origin:sky,wind,heading,mix:m,mix_from:m,mix_to:m,elapsed:0.,duration:0.,auto:false,dwell:0.,seed:0x5eed,wind_seed:0x3b1d})}
    pub fn establish(&mut self,sky:Sky,wind:Option<Wind>,heading:Option<f64>)->Result<(),&'static str>{let auto=self.auto;*self=Self::new(sky,wind,heading)?;self.auto=auto;Ok(())}
    pub fn state(&self)->State{self.current}
    /// The host builds a fresh, stationary endpoint for each capture.
    pub fn set_cloud_appearance(&mut self, density: f64, cirrus: f64) {
        for state in [&mut self.current, &mut self.from, &mut self.to] {
            state.density = density;
            state.streaks = cirrus;
        }
    }
    /// Host Off switch: use original Clear tuning, but disable the cirrus still present in Clear.
    /// Zero density is not used (the original cloud shader divides by density-related quantities).
    pub fn cloudless()->Self{let mut w=Self::new(Sky::Clear,None,None).unwrap();w.current.streaks=0.;w.from.streaks=0.;w.to.streaks=0.;w}
    pub fn sky_mix(&self)->[f64;4]{self.mix}
    pub fn origin(&self)->Sky{if self.duration>self.elapsed{self.origin}else{self.target}}
    pub fn progress(&self)->f64{if self.duration>0.{self.elapsed/self.duration}else{1.}}
    pub fn front(&self)->(State,State,f64){(self.from,self.to,self.progress())}
    pub fn wind_target(&self)->(Wind,f64){(self.wind,self.heading)}
    pub fn set_weather(&mut self,sky:Sky,seconds:f64,wind:Option<Wind>,heading:Option<f64>)->Result<(),&'static str>{self.move_to(sky,wind.or(preset_wind(sky)).unwrap_or(self.wind),heading.unwrap_or(self.heading),seconds)}
    pub fn set_wind(&mut self,wind:Option<Wind>,heading:Option<f64>,seconds:f64)->Result<(),&'static str>{self.move_to(self.target,wind.unwrap_or(self.wind),heading.unwrap_or(self.heading),seconds)}
    fn move_to(&mut self,sky:Sky,wind:Wind,heading:f64,seconds:f64)->Result<(),&'static str>{duration(seconds)?;if !heading.is_finite(){return Err("invalid wind heading");}let to=State::endpoint(sky,wind,heading);self.from=self.current;self.to=to;self.origin=self.target;self.target=sky;self.mix_from=self.mix;self.mix_to=sky_mix(sky);self.wind=wind;self.heading=to.wind_direction;self.elapsed=0.;self.duration=seconds;self.dwell=0.;if seconds==0.{self.current=self.current.interpolate(to,1.,true);self.mix=self.mix_to;}Ok(())}
    fn next_wind_level(&mut self,sky:Sky)->Wind{use Wind::*;let options:&[(Wind,f64)]=match self.wind{Light=>&[(Light,0.2),(Gentle,0.8)],Gentle=>&[(Light,0.15),(Gentle,0.71),(Fresh,0.14)],Fresh=>&[(Gentle,0.6),(Fresh,0.2),(Strong,0.2)],Strong=>&[(Fresh,0.7),(Strong,0.3)]};let windier=match sky{Sky::Clear=>1.,Sky::Fair=>0.7,Sky::Cloudy=>1.3,Sky::Overcast|Sky::Rain=>1.6,Sky::Storm=>2.,Sky::Fog=>0.3};let rank=self.wind as u8;let weight=|w:Wind,v:f64|if w as u8>rank{v*windier}else{v};let sum:f64=options.iter().map(|&(w,v)|weight(w,v)).sum();let mut pick=draw(&mut self.wind_seed)*sum;for &(w,v) in options{let v=weight(w,v);if pick<v{return w;}pick-=v;}options.last().unwrap().0}
    fn next_heading(&mut self)->f64{let offset=if draw(&mut self.wind_seed)<0.1{180.+(draw(&mut self.wind_seed)*2.-1.)*45.}else{(draw(&mut self.wind_seed)+draw(&mut self.wind_seed)-1.)*40.};wrap(40.+offset)}
    fn advance_auto(&mut self,dt:f64)->Result<(),&'static str>{if self.duration>self.elapsed{return Ok(());}if self.dwell<=0.{self.dwell=90.+draw(&mut self.seed)*150.;}self.dwell-=dt;if self.dwell>0.{return Ok(());}let sky=next_sky(self.target,draw(&mut self.seed));let seconds=30.+draw(&mut self.seed)*30.;let wind=self.next_wind_level(sky);let heading=self.next_heading();self.move_to(sky,wind,heading,seconds)}
    pub fn update(&mut self,dt:f64)->Result<(),&'static str>{duration(dt)?;if dt==0.{return Ok(());}if self.auto{self.advance_auto(dt)?;}let previous=self.elapsed;let mut rain_integral=self.current.rain*dt;if self.duration>previous{self.elapsed=(previous+dt).min(self.duration);let a=previous/self.duration;let b=self.elapsed/self.duration;let moving=self.elapsed-previous;rain_integral=self.from.rain*moving+(self.to.rain-self.from.rain)*self.duration*(integral(b)-integral(a))+self.to.rain*(dt-moving);let blend=smooth(b);let wetness=self.current.wetness;let showers=self.current.showers;self.current=self.from.interpolate(self.to,blend,b==1.);self.current.wetness=wetness;self.current.showers=showers;self.mix=std::array::from_fn(|i|if b==1.{self.mix_to[i]}else{self.mix_from[i]+(self.mix_to[i]-self.mix_from[i])*blend});}let rain=(rain_integral/dt).clamp(0.,1.);let soak=rain/25.;let dry=(1.-rain)/240.;let rate=soak+dry;let eq=soak/rate;self.current.wetness=(eq+(self.current.wetness-eq)*(-rate*dt).exp()).clamp(0.,1.);self.current.showers=self.current.rain.max(self.current.showers*(-dt/90.).exp());Ok(())}
}
pub fn clouded_share(mix:[f64;4])->f64{mix[2]+mix[3]}
pub fn with_moon(sun:f64,moon:f64,share:f64)->f64{sun*(1.-share)+moon*share}
fn smooth01(t:f64)->f64{smooth(t.clamp(0.,1.))}
pub fn overcast_floor_sun(e:f64)->f64{smooth01(e/2.5)}
pub fn deck_ramp(e:f64)->f64{smooth01((e-3.)/3.)}
pub fn overcast_deck_light(e:f64)->f64{smooth01((e+6.)/6.)}
pub fn deck_light(e:f64,clouded:f64,overcast:f64)->f64{(clouded-overcast)*deck_ramp(e)+overcast*overcast_deck_light(e)}
pub fn deck_sky_gain(e:f64,clouded:f64,overcast:f64)->f64{1.+2.*deck_light(e,clouded,overcast)}
pub fn deck_sky_gap(e:f64,clouded:f64,overcast:f64)->f64{2.*(clouded-overcast)*deck_ramp(e)}
/// AmbientRelight.ts `lowSunSkyLift` (LOW_SUN_SKY at its defaults): a low sun's lift of the sky's
/// light, a gain (1 for none) at the sun's `elevation` (degrees) under the clouded share.
pub fn low_sun_sky_lift(elevation:f64,clouded:f64)->f64{let(size,floor,floor_full,from,to)=(0.3,8.,17.,20.,35.);let shape=smooth01((elevation-floor)/(floor_full-floor))*(1.-smooth01((elevation-from)/(to-from)));let stops=size*shape*(1.-clouded);if stops>0.{2_f64.powf(stops)}else{1.}}
pub fn clouded_high_sun(e:f64,mix:[f64;4],low:f64)->f64{clouded_share(mix)*smooth01((e-low)/(40.-low))}
pub fn day_sky_at(level:f64,exponent:f64,e:f64)->f64{level*(e.to_radians().sin().max(12_f64.to_radians().sin())/18_f64.to_radians().sin()).powf(-exponent)}

#[cfg(test)] mod cloudless_tests { use super::*; #[test] fn cloudless_host_switch_disables_both_layers(){let w=Weather::cloudless();let s=w.state();assert_eq!(s.coverage,0.);assert_eq!(s.streaks,0.);assert_eq!(w.sky_mix(),[1.,0.,0.,0.]);assert_eq!(s.density,0.8);assert!(Weather::default().state().coverage>0.);}}
