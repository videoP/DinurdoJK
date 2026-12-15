//! Hash the actual frozen capture inputs, not the current frame or wall clock.
//! The asset/code revision is generated from the complete cumulative port.
use sha2::{Digest,Sha256};
use super::{cloud_runtime::ShaderLanguage,generation::Request,host::FrozenSun};
struct Identity(Sha256);
impl Identity{
    fn bytes(&mut self,v:&[u8]){self.0.update((v.len() as u64).to_le_bytes());self.0.update(v);}
    fn u32(&mut self,v:u32){self.0.update(v.to_le_bytes());}
    fn f32(&mut self,v:f32)->Result<(),String>{if !v.is_finite(){return Err("nonfinite Ponlai capture identity".into());}self.u32(v.to_bits());Ok(())}
    fn f64(&mut self,v:f64)->Result<(),String>{if !v.is_finite(){return Err("nonfinite Ponlai capture identity".into());}self.0.update(v.to_bits().to_le_bytes());Ok(())}
    fn values(&mut self,values:&[f64])->Result<(),String>{self.u32(values.len() as u32);for &v in values{self.f64(v)?;}Ok(())}
    fn fields<'a>(&mut self,fields:impl Iterator<Item=(&'a str,&'a [f64])>)->Result<(),String>{for (name,values) in fields{self.bytes(name.as_bytes());self.values(values)?;}self.bytes(b"");Ok(())}
}
pub(super) fn seal(r:&mut Request,sun:&FrozenSun,language:ShaderLanguage)->Result<(),String>{
    // All production admissions, including motion, must have the full settled view.
    // `cached` controls persistence only; it does not select a preview quality.
    r.settle_cycles=super::cloud_schedule::SETTLE_CYCLES;
    let mut h=Identity(Sha256::new());h.bytes(b"Ponlai cached native radiance v6: stationary sky and premultiplied cloud layers; approved solar fixes and optional low-sun radiance balance");h.bytes(include_bytes!("capture_revision.txt"));
    // Existing key fields are redundant in the on-disk header but included in
    // this digest as well. Never include the previous digest (idempotence).
    if !(1..=4096).contains(&r.key.size)||r.view_size.contains(&0)||!(1..=8).contains(&r.haze_subsamples)||!r.view.pre_exposure.is_finite()||r.view.pre_exposure<=0.||f64::from(f32::from_bits(r.key.pre_exposure_bits))!=r.view.pre_exposure{return Err("invalid frozen Ponlai request dimensions/exposure".into());}
    h.u32(r.key.size);h.u32(r.key.pre_exposure_bits);for v in r.key.eye_bits{h.f32(f32::from_bits(v))?;}for v in r.view_size{h.u32(v);}h.u32(r.haze_subsamples);h.u32(r.settle_cycles);
    h.u32(match language{ShaderLanguage::Wgsl=>0,ShaderLanguage::SlangExperimental=>1});
    let m=r.medium;for v in [m.rayleigh_scale,m.mie_scale,m.aerosol,m.ozone_scale].into_iter().chain(m.ozone).chain(m.ground_albedo){h.f32(v)?;}
    let v=r.state.view;for x in v.sun.into_iter().chain(v.moon).chain(v.sun_illuminance).chain(v.moon_illuminance).chain([v.radius_km,v.fog_reach_km,v.rayleigh_forward,v.polarisation,v.mie_g,v.shadow_depth,v.shadow_softness_degrees,v.moon_rayleigh,v.moon_mie]){h.f32(x)?;}
    if let Some(engine)=r.look.engine {h.u32(1);h.values(&engine.sun)?;h.values(&engine.sun_color)?;h.f64(engine.sun_intensity)?;h.f64(engine.moon_intensity)?;h.f64(engine.night_sky)?;h.f64(engine.sun_size)?;h.f64(engine.moon_size)?;h.u32(u32::from(engine.sun_experiments));} else {h.u32(0);}
    h.fields(r.state.identity_fields())?;h.fields(r.haze.identity_fields())?;
    for medium in [r.view.haze,r.haze.cloud_medium]{h.values(&medium.layer)?;h.values(&medium.ground)?;h.f64(medium.sigma)?;}
    for flash in r.view.flashes{h.values(&flash.source)?;h.values(&flash.color)?;}h.f64(r.view.flash_on)?;h.f64(r.view.pre_exposure)?;h.f64(r.band_push)?;
    let c=r.cloud_shadow;h.values(&c.origin)?;h.values(&c.centre)?;h.values(&c.fade)?;h.values(&c.fade_direction)?;h.values(&c.wind_displacement)?;h.f64(c.gust_time)?;
    h.bytes(&sun.content_digest);for v in sun.coordinate.to_cols_array().into_iter().chain(sun.to_previous.to_cols_array()){h.f32(v)?;}h.f64(sun.weight)?;for v in sun.size{h.u32(v);}h.u32(u32::from(sun.ready));
    r.key.scene_digest=h.0.finalize().into();Ok(())
}
#[cfg(test)]mod tests{use super::*;#[test]fn fields_are_framed(){let make=|fields:&[(&str,&[f64])]|{let mut h=Identity(Sha256::new());h.fields(fields.iter().copied()).unwrap();h.0.finalize()};assert_ne!(make(&[("a",&[1.,2.])]),make(&[("a",&[1.]),("b",&[2.])]));}#[test]fn invalid_values_do_not_enter_digest(){assert!(Identity(Sha256::new()).f64(f64::NAN).is_err());}}
