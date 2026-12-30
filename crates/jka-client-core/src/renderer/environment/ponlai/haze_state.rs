//! Production HazeKeys.hazeKeyAt and VolumetricHaze.prepareMedium CPU port.
//! Tables are exported from createHazeTables(HAZE); no fitted or sampled curves.
use std::{collections::BTreeMap,sync::OnceLock};
use serde_json::Value;
use super::{cloud_schedule::HazeMedium,sky_track::FrameState,weather::{self,State},cloud_runtime::Uniforms,raster::Snapshot};
const FIELDS:[&str;11]=["amount","sigmaRed","sigmaGreen","sigmaBlue","desaturate","mist","sunRayleigh","rayleighWeight","mieWeight","skyDepth","groundLight"];
const SHAPE:[&str;4]=["top","width","aerosolShare","aerosolHeight"];
const FOG:[&str;6]=["fogLayer","neutral","scatter","fogTop","fogWidth","visibility"];
const OPEN:f64=1e9; // HazeDepth.AEROSOL_OPEN; Infinity is capped here for the GPU.
const GRID:[f64;3]=[160.,90.,64.];
pub(super) fn table()->&'static Value{static T:OnceLock<Value>=OnceLock::new();T.get_or_init(||serde_json::from_str(include_str!("../../../../../../vendor/ponlai/haze-look.json")).expect("upstream haze table"))}
fn n(v:&Value)->f64{v.as_f64().expect("upstream haze number")}
fn smooth(a:f64,b:f64,e:f64)->f64{let x=((e-a)/(b-a)).clamp(0.,1.);x*x*(3.-2.*x)}
fn mix(a:f64,b:f64,t:f64)->f64{a+(b-a)*t}
fn dusk(t:&Value,e:f64,a:f64,b:f64)->f64{let u=((e-a)/(b-a)).clamp(0.,1.);let ease=(n(&t["ease"])/(b-a)).min(1.);let x=u/ease;let v=if u<ease{ease*x*x*(2.-x)}else{u};let least=2f64.powf(-n(&t["depth"]));(least.powf(v)-least)/(1.-least)}
#[derive(Clone,Debug)]pub struct HazeKey(BTreeMap<&'static str,f64>);
impl HazeKey{
 pub fn get(&self,k:&str)->f64{self.0[k]}
 fn set(&mut self,k:&'static str,v:f64){self.0.insert(k,v);}
}
fn key_along(t:&Value,rows_name:&str,e:f64)->HazeKey{
 let rows=t[rows_name].as_array().unwrap();let mut i=0;while i<rows.len()-2&&e>n(&rows[i+1][0]){i+=1;}
 let (lo,hi)=(n(&rows[i][0]),n(&rows[i+1][0]));let a=rows[i][1].as_str().unwrap();let b=rows[i+1][1].as_str().unwrap();let keys=&t["keys"];
 let w=if rows_name=="setting"&&a=="night"{1.-dusk(t,e,lo,hi)}else{smooth(lo,hi,e)};
 let mut out=HazeKey(BTreeMap::new());
 for k in FIELDS{out.set(k,mix(n(&keys[a][k]),n(&keys[b][k]),w));}
 if rows_name=="rising"&&a=="night"{let r=t["setting"].as_array().unwrap();let i=r.iter().position(|v|v[1].as_str()==Some("night")).unwrap();out.set("groundLight",mix(n(&keys[b]["groundLight"]),n(&keys["night"]["groundLight"]),dusk(t,e,n(&r[i][0]),n(&r[i+1][0]))));}
 let shaped=|s:&str|t["shaped"].as_array().unwrap().iter().any(|v|v.as_str()==Some(s));
 let (sa,sb)=(if shaped(a){a}else{"day"},if shaped(b){b}else{"day"});for k in SHAPE{out.set(k,mix(n(&keys[sa][k]),n(&keys[sb][k]),w));}
 let (fa,fb)=(t["fogOf"][a].as_str().unwrap(),t["fogOf"][b].as_str().unwrap());for k in FOG{out.set(k,mix(n(&keys[fa][k]),n(&keys[fb][k]),w));}out
}
/// `day_fog` / `sea_fog` are the original look switches, off by default.
/// `fog_weather` is the parked fog weather's interpolated share, not the fog density.
/// The engine's haze: upstream's noon air at every hour, under the weather's own amount, colour and height. Sunlight
/// reaches it reddened by the air (`sunRayleigh`) and keeps that colour when scattered (`desaturate`); upstream's
/// noon greys it, which at a low sun lays a blue band on the horizon.
pub fn engine_key_at(e:f64,shares:[f64;4],wind:f64,rain:f64,day_fog:f64,sea_fog:f64,fog_weather:f64,tune:&super::tune::Tune)->Result<HazeKey,String>{
 let row=super::day_curve::REFERENCE_ELEVATION;
 key_from(e,|t,name|{let mut k=key_along(t,name,row);k.set("sunRayleigh",1.);k.set("desaturate",0.);k},false,shares,wind,rain,day_fog,sea_fog,fog_weather,tune)
}
pub fn key_at(e:f64,rising:bool,shares:[f64;4],wind:f64,rain:f64,day_fog:f64,sea_fog:f64,fog_weather:f64,tune:&super::tune::Tune)->Result<HazeKey,String>{
 key_from(e,|t,name|key_along(t,name,e),rising,shares,wind,rain,day_fog,sea_fog,fog_weather,tune)
}
fn key_from(e:f64,along:impl Fn(&Value,&'static str)->HazeKey,rising:bool,shares:[f64;4],wind:f64,rain:f64,day_fog:f64,sea_fog:f64,fog_weather:f64,tune:&super::tune::Tune)->Result<HazeKey,String>{
 if !e.is_finite()||!wind.is_finite()||wind<0.||shares.iter().chain([rain,day_fog,sea_fog,fog_weather].iter()).any(|v|!v.is_finite()||!(0. ..=1.).contains(v))||(shares.iter().sum::<f64>()-1.).abs()>1e-8{return Err("invalid Ponlai haze key inputs".into());}
 let t=table();let cloud=weather::clouded_share(shares);let mut o=along(t,if rising{"rising"}else{"setting"});
 if !rising&&cloud>0.{let c=along(t,"settingClouded");for k in FIELDS.into_iter().chain(SHAPE).chain(FOG){o.set(k,mix(o.get(k),c.get(k),cloud));}}
 if day_fog<1.{for k in FOG{o.set(k,mix(o.get(k),n(&t["noFog"][k]),1.-day_fog));}}
 let weighted=|name:&str|->f64{(0..4).map(|i|shares[i]*n(&t[name][i])).sum()};let scale=|name:&str|->f64{(0..4).map(|i|shares[i]*tune.sky_scale(i,name).unwrap_or_else(||n(&t["skyScale"][i][name]))).sum()};
 let haze:f64=(0..4).map(|i|shares[i]*tune.haze[i]/n(&t["presetHaze"][i])).sum();let inv_top:f64=(0..4).filter(|&i|t["decked"][i].as_bool()==Some(true)).map(|i|shares[i]/n(&t["cloudBase"][i])).sum();
 o.set("desaturate",1.-(1.-o.get("desaturate"))*weighted("keep"));o.set("gain",weighted("gain"));
 for (k,s) in [("sigmaRed","sigmaRed"),("sigmaGreen","sigmaGreen"),("sigmaBlue","sigmaBlue"),("aerosolShare","aerosolScale"),("aerosolHeight","aerosolHeight")]{o.set(k,o.get(k)*scale(s));}
 let open=o.get("fogLayer")*(1.-cloud)*(1.-sea_fog);let fog=open+sea_fog;o.set("neutral",o.get("neutral")*(1.-cloud));o.set("fogCoverHigh",0.5);
 if sea_fog>0.{for k in ["neutral","scatter","fogTop","fogWidth","visibility"]{o.set(k,(o.get(k)*open+n(&t["seaFog"][k])*sea_fog)/fog);}o.set("fogCoverHigh",(0.5*open+n(&t["seaFog"]["coverHigh"])*sea_fog)/fog);}
 let drop=o.get("fogLayer")*(1.-cloud*(1.-fog_weather));o.set("droplet",drop+(1.-drop)*sea_fog);o.set("fogLayer",fog);
 o.set("top",o.get("top")*scale("topScale")*(1.-fog)+o.get("fogTop")*fog);o.set("width",o.get("width")*scale("widthScale")*(1.-fog)+o.get("fogWidth")*fog);
 o.set("aerosolTop",if inv_top>0.{1./inv_top}else{OPEN});o.set("amount",o.get("amount")*haze);o.set("sunRayleigh",1.-(1.-o.get("sunRayleigh"))*(1.-weighted("sunRayleigh")));o.set("mist",o.get("mist")*(1.-smooth(3.5,5.,wind))*(1.-rain));
 let moon=1.-smooth(n(&t["moonKey"][0]),n(&t["moonKey"][1]),e);o.set("deck",weather::deck_light(e,cloud,shares[3]).max(cloud*moon));o.set("overcastDeck",shares[3]*weather::overcast_deck_light(e));o.set("sunRayleigh",o.get("sunRayleigh")*(1.-o.get("overcastDeck")*(1.-fog_weather)));Ok(o)
}
fn rgb(s:&FrameState,k:&str)->Result<[f64;3],String>{s.get(k).ok_or_else(||format!("missing haze input {k}"))?.try_into().map_err(|_|format!("invalid haze RGB {k}"))}
fn scalar(s:&FrameState,k:&str)->Result<f64,String>{s.get(k).and_then(|v|v.first()).copied().ok_or_else(||format!("missing haze input {k}"))}
/// Frozen camera-independent production settings. Uses the same medium for cloud
/// termination, haze lighting, and dome/bake optical depth.
#[derive(Clone)]
pub struct HazeState{values:BTreeMap<&'static str,Vec<f64>>,pub cloud_medium:HazeMedium}
impl HazeState{
 pub fn prepare(key:&HazeKey,w:State,sky:&FrameState)->Result<Self,String>{
 let k=|n|key.get(n);let green=k("sigmaGreen").max(1e-6);let sigma=[mix(k("sigmaRed"),green,k("neutral")),k("sigmaGreen"),mix(k("sigmaBlue"),green,k("neutral"))];
 let rho=w.haze*k("amount")/2.+w.fog.max(k("mist"))*(3.912/1000.)/(2.*green);
 let at_sea=1.+k("top")/k("top").hypot(k("width")).max(1e-6);let fog_rho=(3.912/(k("visibility")*1000.)/green-rho*k("aerosolShare")).max(0.)/at_sea;
 let ground=[mix(rho,fog_rho,k("fogLayer")),k("top"),k("width")];let layer=[rho*k("aerosolShare"),k("aerosolHeight"),k("aerosolTop").min(OPEN)];
 let mut v=BTreeMap::new();macro_rules! p{($n:literal,$x:expr)=>{v.insert($n,($x).to_vec());}}
 p!("haze.sigma",sigma);p!("haze.ground",ground);p!("haze.groundClear",[rho,k("top"),k("width")]);p!("haze.layer",layer);p!("haze.skyDepth",[k("skyDepth")/1000./green]);p!("haze.groundLight",[k("groundLight")]);p!("haze.dropletShare",[k("droplet")]);p!("haze.dropletLobes",[0.8,-0.3,0.3]);p!("haze.dropletOctaves",[k("scatter"),0.5,0.5]);p!("haze.fogNoise",[40.,k("fogLayer"),0.45,300.]);p!("haze.fogCover",[-1.,k("fogCoverHigh"),k("top")+k("width"),0.3]);p!("haze.fogShape",[0.6,0.3,0.,0.]);
 p!("haze.desaturate",[k("desaturate")]);p!("haze.lightSettings",[1.,0.76,k("gain")]);p!("haze.deckShare",[k("deck")]);p!("haze.overcastShare",[k("overcastDeck")]);p!("haze.deckShareSeen",[k("deck")*scalar(sky,"shared.seenNight")?]);p!("haze.deckAirGrey",[0.93]);p!("haze.moonAnisotropy",[0.797]);
 let seen_night=scalar(sky,"shared.seenNight")?;let sun=rgb(sky,"atmosphere.sunIlluminance")?.map(|x|x*w.ambient_gain);let moon=rgb(sky,"atmosphere.moonIlluminance")?.map(|x|x*w.ambient_gain);let mie_s=rgb(sky,"sky.sunBeamIlluminance")?.map(|x|x*w.direct_visibility);let mie_m=rgb(sky,"sky.moonBeamIlluminance")?.map(|x|x*w.direct_visibility);
 p!("haze.ambientColour.0",sun);p!("haze.ambientColour.1",moon);p!("haze.moonColourSeen",moon.map(|x|x*seen_night));p!("haze.mieColour.0",mie_s);p!("haze.sunRayleighColour.0",mie_s.map(|x|x*k("sunRayleigh")));p!("haze.sunRayleighColour.1",mie_m.map(|x|x*k("sunRayleigh")));
 let l=(0.2126*mie_m[0]+0.7152*mie_m[1]+0.0722*mie_m[2])*0.279/(0.2126*0.333+0.7152+0.0722*0.669);p!("haze.mieColour.1",[0.333*l,l,0.669*l]);p!("haze.weights",[k("rayleighWeight"),k("mieWeight")]);p!("haze.ambientSettings",[0.024,1.5]);p!("haze.switches",[1.,1.,1.,0.]);p!("haze.keyDir",rgb(sky,"sky.keyDir")?);p!("haze.keyColor",rgb(sky,"sky.keyColor")?);p!("haze.keyFloor",[scalar(sky,"sky.keyFloorUnderDeck")?]);p!("haze.cloudShafts",[10.,0.,0.]);
 let g=1.15_f64;let first=(30000.-10.)*(g-1.)/(g.powf(GRID[2])-1.);p!("haze.slices",[10.,first,g,g.log2()]);p!("haze.far",[30000.]);p!("haze.gridSize",GRID);
 if v.values().flatten().any(|v|!v.is_finite()){return Err("nonfinite Ponlai haze state".into());}Ok(Self{values:v,cloud_medium:HazeMedium{layer,ground,sigma:sigma.into_iter().fold(f64::INFINITY,f64::min)}})
 }
    pub(super) fn identity_fields(&self)->impl Iterator<Item=(&str,&[f64])>+'_ { self.values.iter().map(|(k,v)|(*k,v.as_slice())) }
 pub fn get(&self,name:&str)->Option<&[f64]>{self.values.get(name).map(Vec::as_slice)}
 pub fn apply_compute(&self,u:&mut Uniforms)->Result<(),String>{let fields:Vec<_>=u.fields().collect();for(n,s)in fields{if let Some(v)=self.get(s){u.set(n,v)?;}}Ok(())}
 pub fn apply_raster(&self,u:&mut Snapshot)->Result<(),String>{let fields:Vec<_>=u.fields().collect();for(g,b,n,s,_)in fields{if let Some(v)=self.get(s){u.set(g,b,n,v)?;}}Ok(())}
}
#[cfg(test)]mod tests{use super::*;#[test]fn matches_upstream_haze_keys(){let oracle:Value=serde_json::from_str(include_str!("../../../../../../vendor/ponlai/haze-oracle.json")).unwrap();for c in oracle.as_array().unwrap(){let shares=std::array::from_fn(|i|n(&c["mix"][i]));let key=key_at(n(&c["e"]),c["rising"].as_bool().unwrap(),shares,n(&c["wind"]),n(&c["rain"]),n(&c["dayFog"]),n(&c["seaFog"]),n(&c["fogWeather"]),&super::super::tune::Tune::upstream()).unwrap();for (k,v) in c["key"].as_object().unwrap(){let got=key.get(k);let want=n(v);assert!((got-want).abs()<=1e-10*want.abs().max(1.),"{k}: {got} != {want}: {c}");}}}}
