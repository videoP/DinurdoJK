//! CPU extinction twin from Atmosphere.ts, and the sun's projected solid angle
//! from Radiometry.ts. Use f64 like upstream JS; no GPU readback for the key.
use std::f64::consts::PI;
pub const RG:f64=6360.;pub const RT:f64=6460.;
pub const SUN_ANGULAR_RADIUS:f64=0.004675;
pub const SUN_SETTING_RADIUS:f64=2.*SUN_ANGULAR_RADIUS;
pub const SUN_DISPLAY_RADIUS:f64=1.1*PI/180.;
pub const SCENE_RADIANCE_SCALE:f64=1./16.;
#[derive(Clone,Copy,Debug)]
pub struct Extinction{pub rayleigh_scale:f64,pub mie_scale:f64,pub aerosol:f64,pub ozone:[f64;3],pub ozone_scale:f64}
impl From<super::Medium> for Extinction{fn from(m:super::Medium)->Self{Self{rayleigh_scale:m.rayleigh_scale as f64,mie_scale:m.mie_scale as f64,aerosol:m.aerosol as f64,ozone:m.ozone.map(f64::from),ozone_scale:m.ozone_scale as f64}}}
impl Extinction{
    /// Direction is normalized; only the Y component is used. Heights are km.
    pub fn transmittance_at(&self,y:f64,height_km:f64)->[f64;3]{
        const RAYLEIGH:[f64;3]=[5.802e-3,13.558e-3,33.1e-3];
        let r=RG+height_km;let b=r*y;let disc=b*b-(r*r-RG*RG);
        if disc>=0.&&-b-disc.sqrt()>0.{return [0.;3];}
        let distance=-b+(b*b-(r*r-RT*RT)).sqrt();let dt=distance/256.;let mut depth=[0.;3];
        for i in 0..256{let t=(i as f64+0.5)*dt;let h=(t*t+2.*r*y*t+r*r).sqrt()-RG;let ray=(-h/8.).exp()*self.rayleigh_scale;let mie=(-h/1.2).exp()*self.mie_scale*self.aerosol*4.440e-3;let ozone=(1.-(h-25.).abs()/15.).max(0.)*self.ozone_scale;for c in 0..3{depth[c]+=(RAYLEIGH[c]*ray+mie+self.ozone[c]*ozone)*dt;}}
        depth.map(|x|(-x).exp())
    }
    pub fn sun_visible_share(y:f64,height_km:f64,radius:f64)->f64{let horizon=-(RG/(RG+height_km)).acos();let e=y.clamp(-1.,1.).asin();let t=((e-(horizon-radius))/(2.*radius)).clamp(0.,1.);t*t*(3.-2.*t)}
    pub fn sun_transmittance(&self,y:f64,height_km:f64)->[f64;3]{let horizon=-(RG/(RG+height_km)).acos();let elevation=y.clamp(-1.,1.).asin();let traced=elevation.max(horizon+1e-4);self.transmittance_at(traced.sin(),height_km)}
    pub fn sunlight_at(&self,y:f64,height_km:f64,radius:f64)->[f64;3]{let visible=Self::sun_visible_share(y,height_km,radius);if visible==0.{[0.;3]}else{self.sun_transmittance(y,height_km).map(|v|v*visible)}}
}
pub fn projected_solid_angle(radius:f64)->f64{let mut sum=0.;for i in 0..4096{let theta=(i as f64+0.5)*radius/4096.;let rr=theta/radius;let profile=if rr>=1.{0.}else{let m=1.-(1.-rr*rr).sqrt();1.-0.47*m-0.23*m*m};sum+=profile*theta.sin()*theta.cos()*2.*PI*radius/4096.;}sum}
#[cfg(test)]mod tests{use super::*;#[test]fn sun_disk_and_ground(){let e=Extinction{rayleigh_scale:1.,mie_scale:2.5,aerosol:1.,ozone:[0.00259,0.00166,0.],ozone_scale:0.6};assert_eq!(e.transmittance_at(-1.,0.002),[0.;3]);assert_eq!(e.sunlight_at(-1.,0.002,SUN_SETTING_RADIUS),[0.;3]);let t=e.transmittance_at(1.,0.002);assert!(t[0]>t[1]&&t[1]>t[2]);assert!(projected_solid_angle(SUN_DISPLAY_RADIUS)>projected_solid_angle(SUN_ANGULAR_RADIUS));}}
