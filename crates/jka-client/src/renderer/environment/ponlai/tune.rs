//! Upstream debug tunables, per mix sky (clear, fair, cloudy, overcast):
//! SkyLook.ts `sky.clouds.{base,top,type,spread,farFade}@<sky>` (all four skies),
//! `sky.weather.shadowDensity@<cloudy|overcast>`, and HazeLook.ts
//! `sky.weather.{haze,sigmaRed,sigmaBlue,aerosolScale,aerosolHeight,topScale,widthScale}@<cloudy|overcast>`.
//! Untuned values are the exported look tables; ranges are upstream's tune ranges.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Tune {
    pub base:[f64;4],pub top:[f64;4],pub kind:[f64;4],pub spread:[f64;4],pub far_fade:[f64;4],pub horizon_cloud:[f64;4],pub shadow_density:[f64;4],
    pub haze:[f64;4],pub sigma_red:[f64;4],pub sigma_blue:[f64;4],pub aerosol_scale:[f64;4],pub aerosol_height:[f64;4],pub top_scale:[f64;4],pub width_scale:[f64;4],
}
/// Skies whose shadow density and haze are tunable upstream.
pub const DECKED:[usize;2]=[2,3];
impl Tune {
    pub fn upstream()->Self{
        let sky=super::sky_track::tables();let haze=super::haze_state::table();
        let c=|k:&str|->[f64;4]{std::array::from_fn(|i|sky["cloudSkies"][i][k].as_f64().expect("cloud sky"))};
        let h=|k:&str|->[f64;4]{std::array::from_fn(|i|haze["skyScale"][i][k].as_f64().expect("sky scale"))};
        Self{base:c("base"),top:c("top"),kind:c("type"),spread:c("spread"),far_fade:c("farFade"),horizon_cloud:[0.;4],
            shadow_density:std::array::from_fn(|i|sky["shadowDensity"][i]["shadowDensity"].as_f64().expect("shadow density")),
            haze:h("haze"),sigma_red:h("sigmaRed"),sigma_blue:h("sigmaBlue"),aerosol_scale:h("aerosolScale"),aerosol_height:h("aerosolHeight"),top_scale:h("topScale"),width_scale:h("widthScale")}
    }
    /// Clamp to upstream's tune ranges; untunable skies keep the table value.
    pub fn sanitized(mut self)->Self{
        let u=Self::upstream();
        fn lim(v:&mut [f64;4],d:&[f64;4],lo:f64,hi:f64,only:Option<&[usize]>){for i in 0..4{let ok=only.is_none_or(|s|s.contains(&i));v[i]=if ok&&v[i].is_finite(){v[i].clamp(lo,hi)}else{d[i]};}}
        lim(&mut self.base,&u.base,300.,6000.,None);lim(&mut self.top,&u.top,1500.,10000.,None);
        lim(&mut self.kind,&u.kind,0.,1.,None);lim(&mut self.spread,&u.spread,0.,1.,None);lim(&mut self.far_fade,&u.far_fade,0.,1.,None);lim(&mut self.horizon_cloud,&u.horizon_cloud,0.,1.,None);
        let d=Some(&DECKED[..]);
        lim(&mut self.shadow_density,&u.shadow_density,0.02,1.,d);lim(&mut self.haze,&u.haze,2e-4,0.02,d);
        lim(&mut self.sigma_red,&u.sigma_red,0.2,5.,d);lim(&mut self.sigma_blue,&u.sigma_blue,0.2,5.,d);
        lim(&mut self.aerosol_scale,&u.aerosol_scale,0.1,30.,d);lim(&mut self.aerosol_height,&u.aerosol_height,0.2,10.,d);
        lim(&mut self.top_scale,&u.top_scale,0.1,5.,d);lim(&mut self.width_scale,&u.width_scale,0.2,5.,d);
        self
    }
    pub fn cloud(&self,i:usize,k:&str)->f64{match k{"base"=>self.base[i],"top"=>self.top[i],"type"=>self.kind[i],"spread"=>self.spread[i],"farFade"=>self.far_fade[i],_=>unreachable!("cloud sky field {k}")}}
    /// A tuned sky-scale field, or None for one upstream does not tune (sigmaGreen).
    pub fn sky_scale(&self,i:usize,k:&str)->Option<f64>{Some(match k{"haze"=>self.haze[i],"sigmaRed"=>self.sigma_red[i],"sigmaBlue"=>self.sigma_blue[i],"aerosolScale"=>self.aerosol_scale[i],"aerosolHeight"=>self.aerosol_height[i],"topScale"=>self.top_scale[i],"widthScale"=>self.width_scale[i],_=>return None})}
    /// Stable identity bits for the host's selection key.
    pub fn digest(&self)->u64{use std::hash::{Hash,Hasher};let mut h=std::collections::hash_map::DefaultHasher::new();
        for a in [self.base,self.top,self.kind,self.spread,self.far_fade,self.horizon_cloud,self.shadow_density,self.haze,self.sigma_red,self.sigma_blue,self.aerosol_scale,self.aerosol_height,self.top_scale,self.width_scale]{for v in a{v.to_bits().hash(&mut h);}}h.finish()}
}
