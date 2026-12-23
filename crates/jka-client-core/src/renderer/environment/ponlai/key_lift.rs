//! Ponlai island Ambient.ts keyLift rows and AmbientLook.ts monotone interpolation.
//! Used by both the incident exposure meter and SunShadow, not the sky's sun disk.
const ROWS:[(f64,f64);3]=[(0.,18.),(5.,18.),(6.,14.)];
pub fn shading(e:f64)->f64 {
    let last=ROWS[2];
    if e<=ROWS[0].0{return ROWS[0].1;}
    if e>=last.0 {let x=e-last.1;return if x<= -1.{last.1}else if x>=1.{e}else{last.1+(x+1.).powi(2)/4.};}
    let i=if e<ROWS[1].0{1}else{2};let a=ROWS[i-1];let b=ROWS[i];let h=b.0-a.0;let t=(e-a.0)/h;let t2=t*t;let t3=t2*t;
    // Both endpoints and the interior slope are zero: the first secant is zero.
    (2.*t3-3.*t2+1.)*a.1+(-2.*t3+3.*t2)*b.1
}
pub fn direction(key:[f64;3],moon:[f64;3],is_moon:bool,enabled:bool)->[f64;3]{
    if !enabled{return key;}if is_moon{return moon;}
    let across=key[0].hypot(key[2]);if across==0.{return key;}
    let e=key[1].atan2(across).to_degrees();let l=shading(e);if l==e{return key;}
    let l=l.to_radians();let k=l.cos()/across;[key[0]*k,l.sin(),key[2]*k]
}
/// Upstream liftedKeyHeight excludes a key below the horizon.
pub fn height(key:[f64;3],moon:[f64;3],is_moon:bool,enabled:bool)->f64{
    if key[1]>0.{direction(key,moon,is_moon,enabled)[1]}else{0.}
}
#[cfg(test)]mod tests{use super::*;#[test]fn island_rows_and_join(){for (e,s) in [(-5.,18.),(0.,18.),(5.,18.),(5.5,16.),(6.,14.),(13.,14.),(14.,14.25),(15.,15.),(52.,52.)]{assert!((shading(e)-s).abs()<1e-12);}}#[test]fn direction_retains_azimuth(){let d=direction([1.,0.,0.],[0.,1.,0.],false,true);assert!((d[1]-18f64.to_radians().sin()).abs()<1e-12);assert_eq!(d[2],0.);assert_eq!(height([1.,0.,0.],[0.,1.,0.],false,true),0.);}}
