//! Production island SkyTrack.ts + SkyLook.ts state evaluation. No debug overrides.
//! Tables exported from createSkyTables(SKY), not fitted to screenshots or sampled curves.
//! The original CPU extinction twin is in radiometry.rs. No GPU readback or frame work here.
use std::{collections::BTreeMap, sync::OnceLock};
use serde_json::Value;
use super::{day_cycle::DaySnapshot, weather::{self, State}, radiometry::{Extinction, SUN_SETTING_RADIUS, SUN_ANGULAR_RADIUS}, Medium, View};
type Rgb = [f64;3];
pub(super) fn tables()->&'static Value {
    static DATA:OnceLock<Value>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../../../../../../vendor/ponlai/sky-look.json")).expect("Ponlai look export"))
}
fn num(v:&Value)->f64{v.as_f64().expect("Ponlai look number")}
fn rgb(v:&Value)->Rgb{std::array::from_fn(|i|num(&v[i]))}
fn mix(a:f64,b:f64,t:f64)->f64{a+(b-a)*t}
fn mix3(a:Rgb,b:Rgb,t:f64)->Rgb{std::array::from_fn(|i|mix(a[i],b[i],t))}
fn scale(a:Rgb,b:f64)->Rgb{a.map(|v|v*b)}
fn mul(a:Rgb,b:Rgb)->Rgb{std::array::from_fn(|i|a[i]*b[i])}
fn add(a:Rgb,b:Rgb)->Rgb{std::array::from_fn(|i|a[i]+b[i])}
fn luma(a:Rgb)->f64{a[0]*0.2126+a[1]*0.7152+a[2]*0.0722}
fn smooth(lo:f64,hi:f64,x:f64)->f64{let t=((x-lo)/(hi-lo)).clamp(0.,1.);t*t*(3.-2.*t)}
fn along(rows:&Value,e:f64,k:&str)->f64{
    let r=rows.as_array().expect("day keys");let mut i=0;
    while i+1<r.len()&&e>num(&r[i+1]["at"]){i+=1;}
    let a=&r[i];let b=&r[(i+1).min(r.len()-1)];let x=num(&a["at"]);let y=num(&b["at"]);
    mix(num(&a["values"][k]),num(&b["values"][k]),if y>x{smooth(x,y,e)}else{0.})
}
fn keyed(t:&Value,e:f64,night:f64,cloud:f64,rising:bool,k:&str)->f64{
    let mut v=along(if rising&&!t["rising"].is_null(){&t["rising"]}else{&t["day"]},e,k);
    let c=&t["cloudy"];if !c.is_null(){v=mix(v,if c.is_array(){along(c,e,k)}else{num(&c[k])},cloud);}
    if !t["night"].is_null(){v=mix(v,num(&t["night"][k]),night);}v
}
fn keyed_rgb(t:&Value,e:f64,n:f64,c:f64,r:bool)->Rgb{["r","g","b"].map(|k|keyed(t,e,n,c,r,k))}
fn by_elevation(rows:&Value,e:f64,key:&str)->f64{
    let r=rows.as_array().unwrap();if e>=num(&r[0]["at"]){return num(&r[0][key]);}
    for pair in r.windows(2){let a=&pair[1];let b=&pair[0];if e>=num(&a["at"]){return mix(num(&a[key]),num(&b[key]),(e-num(&a["at"]))/(num(&b["at"])-num(&a["at"])));}}num(&r.last().unwrap()[key])
}
fn clear_sky(t:&Value,e:f64,rising:bool,c:f64)->f64{1.+(keyed(&t["clearSky"],e,0.,0.,rising,"gain")-1.)*(1.-c)}
// Same skyNight windows as DayCycle.ts, including the evening stop-weighted descent.
fn sky_night(e:f64,rising:bool,c:f64)->f64{
    let clear=if rising{1.-smooth(-13.,-3.,e)}else{let t=((e+11.)/4.).clamp(0.,1.);let ease=0.75;let x=t/ease;let u=if t<ease{ease*x*x*(2.-x)}else{t};let least=2_f64.powf(-6.25);(least.powf(u)-least)/(1.-least)};
    mix(clear,1.-smooth(-6.,2.,e),c)
}
fn sky_gain(t:&Value,e:f64,rising:bool,c:f64,day_sky:f64)->Rgb{
    let n=sky_night(e,rising,c);let mut v=keyed_rgb(&t["skyLight"],e,n,c,rising);
    if day_sky!=1.&&n<1.{v=add(v,scale(keyed_rgb(&t["skyLight"],e,0.,c,rising),(day_sky-1.)*(1.-n)));}
    scale(v,clear_sky(t,e,rising,c))
}
fn key_hue(t:&Value,trans:Rgb,tint:Rgb,rising:bool)->Rgb{
    if trans[1]<=0.{return [0.;3];}let depth=-trans[1].ln();let h=&t["keyHue"];
    let cap=num(&h[if rising{"dawnDepth"}else{"depth"}]);let s=1./(1.+(depth/cap).powi(6)).powf(1./6.);
    let share=|onset:f64|s*(1.-(-(depth/onset).powf(2.5)).exp());
    let v=[num(&h["white"][0])*(trans[0]/trans[1]).powf(share(num(&h["reddens"]))),1.,num(&h["white"][1])*(trans[2]/trans[1]).powf(share(num(&h["yellows"])))];
    scale(v,luma(mul(trans,tint))/luma(v))
}
fn land_sky(t:&Value,e:f64,rising:bool,cloud:f64)->[f64;5]{
    fn row(v:&Value)->[f64;5]{let tint=if v["tint"].is_null(){[1.;3]}else{rgb(&v["tint"])};let c=scale(tint,1./luma(tint));[c[0],c[1],c[2],v["amount"].as_f64().unwrap_or(0.),v["gain"].as_f64().unwrap_or(1.)]}
    let along=|name:&str|{let rows=t["landSky"][name].as_array().unwrap();if e>=num(&rows[0]["at"]){return row(&rows[0]);}for p in rows.windows(2){let a=&p[1];let b=&p[0];if e>=num(&a["at"]){let q=(e-num(&a["at"]))/(num(&b["at"])-num(&a["at"]));let a=row(a);let b=row(b);return std::array::from_fn(|i|mix(a[i],b[i],q));}}row(rows.last().unwrap())};
    let mut v=along("setting");if cloud>0.{let c=along("clouded");v=std::array::from_fn(|i|mix(v[i],c[i],cloud));}if rising{let mut r=along("rising");if cloud>0.{r[4]=mix(r[4],v[4],cloud);}v=r;}v
}
fn forward_level(mu:f64,g:f64)->f64{
    let x=mu.clamp(-1.,1.);let mut sum=0.25+0.5*g*x;let(mut previous,mut current,mut power,mut central)=(1.,x,g,1.);
    for l in 1..160{let n=l+1;let f=l as f64;let next=((2.*f+1.)*x*current-f*previous)/(f+1.);previous=current;current=next;power*=g;if n%2==0{let nf=n as f64;central*=(nf-1.)/nf;let a=(2.*nf+1.)/2.*(if (n/2)%2==1{1.}else{-1.})/((nf+2.)*(nf-1.))*central;sum+=a*power*current;}}4.*sum.max(0.)
}
fn store_stops(light:f64,moon:f64,night:f64)->f64{if light<=0.{18.}else{(mix(10.,night,moon)-light.log2()+0.5).floor().min(20.)}}
fn store_night(t:&Value,group:&str,mix:[f64;4])->f64{let r=&t["storeRange"][group];let(mut top,mut floor)=(0.,0.);for i in 0..4{top+=mix[i]*num(&r[i][0]);floor+=mix[i]*num(&r[i][1]);}(12.-top-floor)/2.}
/// Names are the upstream source paths used by the exported shader ABI. Values are immutable
/// during a panorama transaction. Only actual calculated values are installed; other fields
/// (camera, haze, temporal taps, etc.) must still be supplied by their original host passes.
#[derive(Clone)]
pub struct FrameState { pub view:View, values:BTreeMap<&'static str,Vec<f64>> }
impl FrameState {
    pub(super) fn identity_fields(&self)->impl Iterator<Item=(&str,&[f64])>+'_ { self.values.iter().map(|(k,v)|(*k,v.as_slice())) }
    pub fn get(&self,name:&str)->Option<&[f64]>{self.values.get(name).map(Vec::as_slice)}
    /// The exact published upstream key (moon handoff included), shared by
    /// the frozen SunShadow producer and incident exposure meter.
    pub fn lifted_key(&self,enabled:bool)->Result<([f64;3],f64),String>{
        let vector=|name|->Result<[f64;3],String>{self.get(name).ok_or_else(||format!("missing {name}"))?.try_into().map_err(|_|format!("invalid {name}"))};
        let key=vector("sky.keyDir")?;let moon=vector("sky.night.moonDir")?;
        let is_moon=self.get("sky.keyIsMoon").and_then(|v|v.first()).copied().ok_or("missing moon-key flag")?>0.;
        Ok((super::key_lift::direction(key,moon,is_moon,enabled),super::key_lift::height(key,moon,is_moon,enabled)))
    }
    pub fn apply_compute(&self,u:&mut super::cloud_runtime::Uniforms)->Result<(),String>{let f:Vec<_>=u.fields().collect();for(name,source)in f{if let Some(v)=self.get(source){u.set(name,v)?;}}Ok(())}
    pub fn apply_raster(&self,u:&mut super::raster::Snapshot)->Result<(),String>{let f:Vec<_>=u.fields().collect();for(g,b,name,source,_)in f{if let Some(v)=self.get(source){u.set(g,b,name,v)?;}}Ok(())}

    /// Explicit bridge from the game's effective relighting hour. No second clock.
    pub fn from_engine_hour(hour:f32,phase:f64,weather:&super::weather::Weather,medium:Medium,view:View,height_km:f64)->Result<Self,String>{
        let mut clock=super::day_cycle::DayCycle::default();clock.set_engine_hour(hour).map_err(str::to_owned)?;clock.set_phase(phase).map_err(str::to_owned)?;
        Self::evaluate(&clock.snapshot(),weather.state(),weather.sky_mix(),medium,view,height_km,&super::tune::Tune::upstream())
    }
    /// Native low-cloud weather coordinates move opposite to the physical wind,
    /// veered 12 degrees and scaled 2.25, before wrapping the weather texture.
    pub(super) fn cloud_wind_offset(displacement:[f64;2])->[f64;2]{
        let a=12_f64.to_radians();
        [-2.25*(displacement[0]*a.cos()-displacement[1]*a.sin()),-2.25*(displacement[0]*a.sin()+displacement[1]*a.cos())]
    }
    /// Upstream Sky.followClock and Clouds.setDrift/updateLightTaps. Input displacement is
    /// the integrated surface wind, in metres, not a per-frame velocity or JKA units.
    /// Pass the same frozen time and displacement to all six faces of a cached capture.
    pub fn follow_clock(&mut self,time:f64,wind:[f64;2],displacement:[f64;2],camera:Rgb,light_taps:usize)->Result<(),String>{
        let length=wind[0].hypot(wind[1]);if !time.is_finite()||time<0.||!length.is_finite()||length<=0.||!(1..=6).contains(&light_taps)||displacement.iter().chain(camera.iter()).any(|v|!v.is_finite()){return Err("invalid Ponlai cloud clock state".into());}
        let axis=wind.map(|x|x/length);let rotate=|p:[f64;2],a:f64|[p[0]*a.cos()-p[1]*a.sin(),p[0]*a.sin()+p[1]*a.cos()];let veer=12_f64.to_radians();let low=Self::cloud_wind_offset(displacement);let w=rotate(axis,veer);let q=[low[0]*w[0]+low[1]*w[1],low[1]*w[0]-low[0]*w[1]];
        let wrap=|v:f64,p:f64|v-p*(v/p+0.5).floor();let fibre=|tile:f64,turn:f64|rotate(rotate(q,-turn).map(|v|wrap(v,tile)),turn);
        let shell=self.get("clouds.shellBottom").ok_or("missing shell")?[0];let thickness=self.get("clouds.shellThickness").ok_or("missing shell")?[0];let l:Rgb=self.get("clouds.lightDir").ok_or("missing light direction")?.try_into().map_err(|_|"bad light direction")?;
        let t=if l[1].abs()>0.99{[0.,-l[2],l[1]]}else{[l[2],0.,-l[0]]};let len=(t.iter().map(|x|x*x).sum::<f64>()).sqrt();let t=scale(t,1./len);let b=[l[1]*t[2]-l[2]*t[1],l[2]*t[0]-l[0]*t[2],l[0]*t[1]-l[1]*t[0]];
        let first=thickness*(2.25-1.)/(2.25_f64.powi(light_taps as i32)-1.);
        const TAPS:[&str;6]=["clouds.lightTaps.0","clouds.lightTaps.1","clouds.lightTaps.2","clouds.lightTaps.3","clouds.lightTaps.4","clouds.lightTaps.5"];
        const LODS:[&str;6]=["clouds.lightLods.0","clouds.lightLods.1","clouds.lightLods.2","clouds.lightLods.3","clouds.lightLods.4","clouds.lightLods.5"];
        for k in 0..6{self.values.remove(TAPS[k]);self.values.remove(LODS[k]);} // do not reuse taps of another quality tier
        for k in 0..light_taps{let p=2.25_f64.powi(k as i32);let len=first*p;let mid=first*(p-1.)/(2.25-1.)+len*0.5;let angle=(k as f64+1.)*2.399963;let r=((k as f64+1.5)/(light_taps as f64+1.)).sqrt()*0.05*mid;let v=add(add(scale(l,mid),scale(t,angle.cos()*r)),scale(b,angle.sin()*r));self.values.insert(TAPS[k],vec![v[0],v[1],v[2],len]);let lod=|s:f64|(mid*0.1*64./s).log2().max(0.);self.values.insert(LODS[k],vec![lod(7168.),lod(896.)]);}
        self.values.insert("clouds.camY",vec![camera[1].clamp(1.,shell-50.)]);self.values.insert("clouds.camXZ",vec![camera[0],camera[2]]);self.values.insert("clouds.windAxis",axis.to_vec());self.values.insert("clouds.windN",axis.to_vec());self.values.insert("clouds.windOffset",low.map(|v|wrap(v,28672.)).to_vec());self.values.insert("clouds.streakShift.synoptic",q.map(|v|wrap(v,409600.)).to_vec());self.values.insert("clouds.streakShift.fine",fibre(40000.,0.).to_vec());self.values.insert("clouds.streakShift.broad",fibre(92000.,0.5).to_vec());self.values.insert("clouds.evolve",vec![(time*2.5)%7168.]);self.values.insert("sky.night.time",vec![time]);Ok(())
    }
    /// Advance only cloud motion; the celestial/night-sky snapshot stays fixed.
    pub fn follow_cached_clouds(&mut self,time:f64,wind:[f64;2],displacement:[f64;2],camera:Rgb,light_taps:usize)->Result<(),String>{
        let night=self.values.get("sky.night.time").cloned();
        self.follow_clock(time,wind,displacement,camera,light_taps)?;
        if let Some(night)=night{self.values.insert("sky.night.time",night);}else{self.values.remove("sky.night.time");}
        Ok(())
    }
    pub fn evaluate(day:&DaySnapshot,w:State,shares:[f64;4],medium:Medium,mut view:View,view_height_km:f64,tune:&super::tune::Tune)->Result<Self,String>{
        if !view_height_km.is_finite()||view_height_km<0.||view_height_km>=100.||shares.iter().any(|v|!v.is_finite()||*v<0.||*v>1.)||(shares.iter().sum::<f64>()-1.).abs()>1e-8{return Err("invalid Ponlai sky inputs".into());}
        let t=tables();let mut values=BTreeMap::new();
        macro_rules! s {($k:literal,$v:expr)=>{values.insert($k,vec![$v]);};}
        macro_rules! a {($k:literal,$v:expr)=>{values.insert($k,($v).to_vec());};}
        let e=day.elevation;let rising=day.rising();let cloud=weather::clouded_share(shares);let overcast_share=shares[3];let n=day.weights(cloud);let illum=11./16.;let night_lift=day.engine.map_or(1.,|_|super::day_curve::night_lift(e));let tint=day.engine.map_or([1.,0.97,0.9],|v|scale(v.sun_color,1./v.sun_color.iter().copied().fold(0.,f64::max).max(1e-6)));let extinction=Extinction::from(medium);
        // The sun over the air is one light at every hour, as Blue Water's: the engine's sky takes upstream's noon
        // colour and gain, and the air alone colours the hours. Upstream repaints it (dusk without its blue).
        let (light_e,light_rising)=if day.engine.is_some(){(super::day_curve::REFERENCE_ELEVATION,false)}else{(e,rising)};
        let solar=scale(tint,illum);let moon_above=night_lift*illum*10_f64.powf(-0.4*14.)*day.engine.map_or(1.,|v|v.moon_intensity/f64::from(crate::blue_water_environment::Settings::FULL_MOON_WORLD_INTENSITY));let moon_gain=day.moon_key_gain;let moon_e=day.moon_elevation;let moon_key_level=moon_above*luma(extinction.sun_transmittance(day.moon_dir[1],view_height_km));
        let moon_key=rgb(&t["moonKey"]["colour"]);let key_luma=num(&t["moonKeyLuminance"]);let moon_key_color=scale(moon_key,moon_key_level*moon_gain/key_luma);
        let r=num(&t["moonHue"]["red"])/num(&t["moonKey"]["red"]);let b=num(&t["moonHue"]["blue"])/num(&t["moonKey"]["blue"]);let moon_hue=scale([r,1.,b],key_luma/luma(mul(moon_key,[r,1.,b])));
        let day_sky_moon=weather::day_sky_at(w.moon_sky,w.moon_sky_exponent,moon_e);let day_sky=weather::day_sky_at(w.day_sky,w.day_sky_exponent,light_e);
        let moon_sky=scale(rgb(&t["moonSkyHue"]),moon_gain*moon_above*luma(sky_gain(t,moon_e,false,cloud,day_sky_moon)));let moon_beam=scale(rgb(&t["moonSkyHue"]),moon_gain*moon_above*luma(sky_gain(t,moon_e,false,cloud,1.)));
        let sun_illuminance=mul(solar,sky_gain(t,light_e,light_rising,cloud,day_sky));let sun_visible=Extinction::sun_visible_share(day.sun_dir[1],view_height_km,SUN_SETTING_RADIUS);
        let sun_beam=scale(mul(solar,sky_gain(t,light_e,light_rising,cloud,1.)),mix(1.,sun_visible,overcast_share));let sun_color=if sun_visible>0.{scale(key_hue(t,extinction.sun_transmittance(day.sun_dir[1],view_height_km),tint,light_rising),sun_visible*illum)}else{[0.;3]};
        let gap_sun=clear_sky(t,light_e,light_rising,0.)/clear_sky(t,light_e,light_rising,cloud);let gap_moon=clear_sky(t,moon_e,false,0.)/clear_sky(t,moon_e,false,cloud);
        let moon_key_above=mul(moon_key_color,moon_hue);let key_above=add(scale(sun_color,by_elevation(&t["lowKey"],e,"gain")),moon_key_above);
        let floor=moon_key_level*moon_e.to_radians().sin().max(0.)*num(&t["nightAmbientShare"])/std::f64::consts::PI*n.ambient;let night_ambient=scale(rgb(&t["nightAmbientHue"]),floor);
        // Host airglow is a visible radiance floor.
        let controls=day.engine.map_or([0.,1.,1.,0.],|v|[v.night_sky*day.night_visibility*night_lift/super::day_cycle::NIGHT_EXPOSURE,v.sun_size.clamp(0.1,30.),v.moon_size.clamp(0.1,30.),1.]);
        a!("engine.skyControls",controls);
        // Fog droplets take the sun's beam past the air table, and the engine's beam is noon's at every hour: this is
        // what the air and the horizon leave of it, against noon. Upstream's beam carries its own hours.
        let fog_sun=if day.engine.is_some(){let noon=extinction.sun_transmittance(super::day_curve::REFERENCE_ELEVATION.to_radians().sin(),view_height_km);let now=extinction.sunlight_at(day.sun_dir[1],view_height_km,SUN_SETTING_RADIUS);std::array::from_fn(|i|(now[i]/noon[i].max(1e-6)).min(1.))}else{[1.;3]};
        a!("engine.fogSun",fog_sun);
        let mut land=land_sky(t,light_e,light_rising,cloud);let clouded=weather::clouded_high_sun(e,shares,12.);if clouded>0.{let row=&t["cloudLightTint"];for i in 0..3{land[i]=num(&row[i]);}land[3]=num(&row[3])*clouded;}
        let overcast=smooth(0.65,0.98,w.coverage);// The engine only gives back what a weather takes off its own sky light (`day_sky`, the overcast deck's), the
        // same at every hour, and shows a closed sky darker than an open one (`day_curve::CLOSED_SKY`, `RAIN_STOPS`). Upstream opens up
        // under every closed deck, to 28x at a low sun, and meters the rest.
        let base_exposure=day.exposure*if day.engine.is_some(){(1.+3.7*overcast*(1.-w.day_sky.clamp(0.,1.)))*mix(1.,super::day_curve::CLOSED_SKY,overcast.max(w.fog))*2_f64.powf(-super::day_curve::RAIN_STOPS*w.rain)}
            else{(1.+3.7*overcast*day.daylight*(1.-0.7*w.rain))*(1.+overcast*day.overcast_adaptation)};// Upstream's level follows its base exposure; the engine's sky holds the night's own at every hour.
        let night_level=(if day.engine.is_some(){super::day_cycle::NIGHT_SKY_LEVEL*night_lift}else{day.night_sky_level}).min(1.);
        let moon_color=scale([0.04,0.041,0.043],0.32*day.moon_visibility*night_level*w.direct_visibility);let star_visibility=day.night_visibility*n.stars*(1.-0.22*day.moon_visibility)*night_level*w.ambient_gain;
        let key=scale(key_above,w.direct_visibility);let key= mix3(key,[luma(key);3],overcast*mix(num(&t["keyDeckWhite"]),1.,w.rain));let solar_display=scale(solar,w.direct_visibility);
        let sun_share=if luma(key_above)>0.{(luma(key_above)-luma(moon_key_above)).max(0.)/luma(key_above)}else{0.};let deck_day=weather::overcast_deck_light(e);let seen_night=2_f64.powf(-w.seen_night*n.display);let floor_sun=1.-overcast_share*sun_share*(1.-weather::overcast_floor_sun(e));
        let row=|k:&str|->f64{(0..4).map(|i|shares[i]*tune.cloud(i,k)).sum()};let base=row("base");let thickness=(row("top")-base).max(100.);let middle=(base+thickness/2.)/1000.;let k=0.75*(1.-0.8)*thickness*0.6*w.density*(0.019/0.9);let transmission=if k>1e-6{((1.+k)/(1.+k*(1.-0.92))).ln()/(k*0.92)}else{1.};
        let cloud_rising=rising&&cloud<1.;let to_evening=cloud.max(smooth(0.,3.,e));let sun_height=if cloud_rising{2.+(middle-2.)*(1.-to_evening)}else{2.};
        let sun_above=scale(mul(extinction.sunlight_at(day.sun_dir[1],sun_height,SUN_SETTING_RADIUS),tint),illum);let sun_y=luma(sun_above);let mut lobe_tint=[1.;3];if overcast_share>0.&&sun_y>0.{let above=mul(extinction.transmittance_at(1.,sun_height),tint);let y=luma(above);if y>0.{lobe_tint=above.map(|v|{let c=v/y;mix(1.,c/(c+(1.-c)*overcast),overcast_share)});}}
        let sun_above=scale(mix3(sun_above,[sun_y;3],overcast),day_sky);let moon_share=n.cloud_moon;let moon_cloud_gain=moon_share*day.moon_visibility;let sun_up=e> -2.5||cloud_rising;
        let setting=smooth(-3.,-2.5,e);let round=smooth(-2.5,-2.,e);let shadow_share=if e< -2.5{1.-setting}else{smooth(-0.02,0.02,day.sun_dir[1])};let mut light_dir=if setting==0.{day.key_dir}else{day.sun_dir};
        if setting>0.&&round<1.{let from=day.moon_dir;let y=mix(from[1],day.sun_dir[1],setting);let start=from[2].atan2(from[0]);let turn=day.sun_dir[2].atan2(day.sun_dir[0])-start;let az=start+turn.sin().atan2(turn.cos())*round;let across=(1.-y*y).sqrt();light_dir=[across*az.cos(),y,across*az.sin()];}
        let lobe=0.8;let narrow=forward_level(light_dir[1],lobe);let forward=mix(narrow,forward_level(light_dir[1],0.5),overcast_share);let disc=1.-smooth(0.139,0.191,light_dir[1]);let shadow_disc=disc*SUN_ANGULAR_RADIUS;let rays=if disc>0.&&light_dir[1]+shadow_disc>0.08{12.}else{1.};
        let moon_cloud=mul(scale(mul(moon_key,moon_hue),moon_above*moon_cloud_gain*day_sky_moon/key_luma),extinction.sunlight_at(day.moon_dir[1],sun_height,SUN_SETTING_RADIUS));let moon_y=luma(moon_cloud);
        let store_light=(if sun_up{sun_y}else{0.})+moon_y;let moon_part=if store_light>0.{moon_y/store_light}else{0.};let low_sun=|el:f64|smooth(-4.,1.,el)*(1.-smooth(6.,20.,el))*(1.-smooth(0.35,0.65,w.coverage));let low=low_sun(e);
        let light_color=add(if sun_up{sun_above}else{[0.;3]},moon_cloud);let mut column=scale(mix3(moon_key_above,[luma(moon_key_above);3],overcast),day_sky_moon);let moon_column=luma(column);let sun_column=if sun_up{luma(sun_above)}else{0.};let column_sun_share=if moon_column+sun_column>0.{sun_column/(moon_column+sun_column)}else{1.};if sun_up{column=add(column,sun_above);}else{lobe_tint=[1.;3];}
        let deck_flat=(1.-0.3)*overcast_share*deck_day;let key_floor=(num(&t["keyThroughCloud"])*transmission).min(1.)*floor_sun;
        view.sun=day.sun_dir.map(|x|x as f32);view.moon=day.moon_dir.map(|x|x as f32);view.radius_km=(6360.+view_height_km) as f32;view.sun_illuminance=sun_illuminance.map(|x|x as f32);view.moon_illuminance=moon_sky.map(|x|x as f32);
        a!("atmosphere.sunDir",day.sun_dir);a!("atmosphere.moonDir",day.moon_dir);s!("atmosphere.viewHeight",6360.+view_height_km);a!("atmosphere.sunIlluminance",sun_illuminance);a!("atmosphere.moonIlluminance",moon_sky);
        s!("atmosphere.rayleighForward",view.rayleigh_forward as f64);s!("atmosphere.polarisation",view.polarisation as f64);s!("atmosphere.mieG",view.mie_g as f64);s!("atmosphere.shadowDepth",view.shadow_depth as f64);s!("atmosphere.shadowSoftness",view.shadow_softness_degrees as f64);s!("atmosphere.moonRayleigh",view.moon_rayleigh as f64);s!("atmosphere.moonMie",view.moon_mie as f64);
        s!("clouds.coverage",w.coverage);s!("clouds.density",w.density);s!("clouds.shadowDensity",(0..4).map(|i|shares[i]*tune.shadow_density[i]).sum::<f64>());s!("clouds.shellBottom",base);s!("clouds.shellThickness",thickness);s!("clouds.lowShare",cloud);s!("clouds.cloudHeightKm",middle);s!("clouds.cloudType",row("type"));s!("clouds.typeSpread",row("spread"));s!("clouds.farFade",row("farFade"));s!("clouds.rain",w.rain);s!("clouds.overcastShare",overcast_share);s!("clouds.columnLevel",mix(1.,1./transmission,overcast_share));a!("clouds.lobeTint",lobe_tint);s!("clouds.shadowShare",shadow_share);s!("clouds.deckShadowShare",overcast_share);a!("clouds.lightDir",light_dir);s!("clouds.lobe",lobe);s!("clouds.broadShare",overcast_share);s!("clouds.deckFlat",deck_flat);s!("clouds.weight",mix(0.6,2.4,overcast_share));s!("clouds.narrowLevel",narrow);s!("clouds.forwardLevel",forward);s!("clouds.shadowDisc",shadow_disc);s!("clouds.shadowRays",rays);s!("clouds.shadowAirNarrow",smooth(4.9,5.6,light_dir[1].asin().to_degrees()));a!("clouds.lightColor",light_color);s!("clouds.storeLight",store_light);s!("clouds.storeStops",store_stops(store_light,moon_part,store_night(t,"dome",shares)));s!("sky.layerStops",store_stops(store_light,moon_part,store_night(t,"layer",shares)));s!("sky.panoramaStops",store_stops(store_light,moon_part,store_night(t,"panorama",shares)));
        s!("clouds.horizonCloud",(0..4).map(|i|shares[i]*tune.horizon_cloud[i]).sum::<f64>());
        a!("clouds.streakSunColour",scale(tint,illum*(1.+0.7*low)*day_sky));a!("clouds.keyDirect",keyed_rgb(&t["streakDirect"],e,moon_share,cloud,cloud_rising));a!("clouds.keyAmbient",keyed_rgb(&t["streakAmbient"],e,moon_share,cloud,cloud_rising));s!("clouds.moonLight",moon_y*(1.+0.7*low_sun(moon_e)));a!("clouds.nightAmbient",night_ambient);a!("clouds.columnKey",column);s!("clouds.columnSunShare",column_sun_share);s!("clouds.directGain",1.+0.7*low);s!("clouds.ambientGain",1.+0.35*low);s!("clouds.openSkyGain.sun",gap_sun);s!("clouds.openSkyGain.moon",gap_moon);s!("clouds.streaks",w.streaks);s!("clouds.showers",w.showers);s!("clouds.rainSlant",(w.wind_speed/11.).min(1.));s!("clouds.heapShowers",1.-smooth(0.3,0.8,w.fog));s!("clouds.rainbow",smooth(0.04,0.3,w.showers)*smooth(0.3,0.7,w.direct_visibility)*smooth(0.,0.08,day.sun_dir[1])*(1.-smooth(0.6,0.72,day.sun_dir[1])));
        a!("sky.sunDir",day.sun_dir);a!("sky.keyDir",day.key_dir);a!("sky.sunTint",tint);s!("sky.sunIlluminance",11.);a!("sky.solarIlluminance",solar_display);a!("sky.moonKeyColor",moon_key_color);a!("sky.moonBeamIlluminance",moon_beam);a!("sky.sunBeamIlluminance",sun_beam);a!("sky.sunColor",scale(sun_color,w.direct_visibility));a!("sky.keyColor",key);a!("sky.moonKeyAbove",moon_key_above);a!("sky.keyColorAboveClouds",key_above);a!("sky.night.moonColor",moon_color);a!("sky.night.moonDir",day.moon_dir);a!("sky.night.frame",day.star_frame);s!("sky.night.moonWash",day.moon_visibility);s!("sky.night.starVisibility",star_visibility);a!("sky.night.sunDir",day.moon_sun_dir);s!("sky.grade.night",n.display);s!("sky.grade.exposureNight",n.exposure);s!("sky.grade.exposure",base_exposure);s!("sky.grade.daylight",day.daylight);a!("sky.landTint",land[..4]);s!("sky.landGain",land[4]);s!("sky.gapGain.sun",gap_sun);s!("sky.gapGain.moon",gap_moon);s!("sky.domeGapGain.sun",gap_sun);s!("sky.domeGapGain.moon",gap_moon*seen_night);a!("sky.displayNightAmbient",night_ambient);a!("sky.displaySunDir",day.sun_dir);a!("sky.displaySolarIlluminance",solar_display);s!("sky.displayAmbientGain",w.ambient_gain);s!("sky.deckDay",deck_day);s!("sky.seenDeck",seen_night);s!("shared.seenNight",seen_night);s!("sky.castShadow",w.cast_shadow);s!("sky.keyCloudFloor",key_floor);s!("sky.keyFloorUnderDeck",key_floor*overcast_share);s!("sky.daySky",day_sky);s!("sky.daySkyMoon",day_sky_moon);s!("sky.moonAbove",moon_above);s!("sky.moonKeyLevel",moon_key_level);s!("sky.moonKeyShare",moon_gain);s!("sky.moonSkyShare",moon_gain);
        s!("sky.elevation",e);s!("sky.azimuth",day.azimuth);s!("sky.rising",if rising{1.}else{0.});s!("sky.moonElevation",moon_e);s!("sky.keyIsMoon",if moon_gain>0.{1.}else{0.});s!("sky.weather.haze",w.haze);s!("sky.weather.rain",w.rain);s!("sky.weather.fog",w.fog);s!("sky.weather.windSpeed",w.wind_speed);s!("sky.weather.windDirection",w.wind_direction);
        s!("atmosphere.fogReach",view.fog_reach_km as f64);s!("atmosphere.aerosol",medium.aerosol as f64);s!("atmosphere.mieScale",medium.mie_scale as f64);s!("atmosphere.rayleighScale",medium.rayleigh_scale as f64);a!("atmosphere.ozone",medium.ozone.map(f64::from));s!("atmosphere.ozoneScale",medium.ozone_scale as f64);
        // Production tunable values from Clouds.ts / CloudModel.ts / NightSky.ts, not fixture state.
        s!("clouds.forwardLobe",0.8);s!("clouds.overcastBroad",0.5);s!("clouds.forwardWeight",0.6);s!("clouds.overcastWeight",2.4);s!("clouds.deckGradation",0.3);s!("clouds.lightDesaturation",0.26);s!("clouds.ambientDesaturation",0.26);
        s!("clouds.streakAmbient",0.7*(0.7*(1.+0.99)));s!("clouds.streakLitRadius",6360000./2.);s!("clouds.streakHeight",8500.);s!("clouds.streakPeak",0.9);s!("clouds.streakMuFloor",0.8);s!("clouds.streakPatchLow",0.2);s!("clouds.streakPatchHigh",0.8);s!("clouds.streakFloor",0.4);s!("clouds.streakThin",0.5);s!("clouds.streakErode",0.5);s!("clouds.streakFade",1500.);s!("clouds.streakForwardCap",0.99);s!("clouds.streakLitWidth",2.);s!("clouds.bakeGlowLobe",0.85);s!("clouds.bakeGlowGain",2.);s!("clouds.deckGlow",0.22);s!("clouds.deckGlowLobe",0.8);s!("clouds.deckGlowBroad",0.1);s!("clouds.deckGlowBroadLobe",0.4);s!("clouds.deckGlowTexture",0.2);s!("clouds.deckGlowFar",1.2);s!("clouds.deckGlowFrom",30.);s!("clouds.deckGlowTo",45.);
        s!("sky.night.glow",0.00068);s!("sky.night.relief",1.4);s!("sky.night.earthshine",1.);

        if values.values().flatten().any(|v|!v.is_finite()){return Err("nonfinite Ponlai tracked state".into());}Ok(Self{view,values})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{day_cycle::DayCycle,weather::{Sky,Weather}};
    #[test]
    fn track_matches_upstream(){
        let reference:Value=serde_json::from_str(include_str!("../../../../../../vendor/ponlai/sky-track-oracle.json")).unwrap();
        let mut checked=0;
        for case in reference["cases"].as_array().unwrap(){
            let sky=match case["name"].as_str().unwrap(){"clear"=>Sky::Clear,"fair"=>Sky::Fair,"cloudy"=>Sky::Cloudy,"overcast"=>Sky::Overcast,"rain"=>Sky::Rain,"storm"=>Sky::Storm,"fog"=>Sky::Fog,_=>panic!("unknown weather")};
            let w=Weather::new(sky,None,None).unwrap();let mut clock=DayCycle::default();clock.set_hour(num(&case["hour"])).unwrap();
            let state=FrameState::evaluate(&clock.snapshot(),w.state(),w.sky_mix(),Medium::default(),View::default(),0.002,&super::super::tune::Tune::upstream()).unwrap();
            for (key,v) in case["values"].as_object().unwrap(){
                let path=if key.starts_with("sky.clouds.")||key.starts_with("sky.atmosphere."){&key[4..]}else{key.as_str()};
                let got=state.get(path).unwrap_or_else(||panic!("unported oracle field {key}"));let want:Vec<f64>=if let Some(a)=v.as_array(){a.iter().map(num).collect()}else{vec![num(v)]};assert_eq!(got.len(),want.len(),"{key}");
                for (a,b) in got.iter().zip(&want){assert!((a-b).abs()<=2e-6*b.abs().max(1e-5)+2e-10,"hour={} sky={} {key}: {a} != {b}",case["hour"],case["name"]);checked+=1;}
            }
        }
        assert!(checked>10000);
    }
    #[test]
    fn frozen_motion_reproducible(){let w=Weather::new(Sky::Fair,None,None).unwrap();let mut s=FrameState::from_engine_hour(18.,0.5,&w,Medium::default(),View::default(),0.002).unwrap();s.follow_clock(123.,[1.,2.],[150.,-250.],[100.,20.,200.],6).unwrap();let before=s.values.clone();s.follow_clock(123.,[1.,2.],[150.,-250.],[100.,20.,200.],6).unwrap();assert_eq!(before,s.values);assert!(((0..6).map(|k|s.get(&format!("clouds.lightTaps.{k}")).unwrap()[3]).sum::<f64>()-5200.).abs()<1e-6);}
}
