//! Ponlai island/look/Exposure.ts, render/post/DayKeys.ts and look/ExposureLook.ts.
//! These are the incident meter keys consumed by display_gpu.rs.
#[derive(Clone,Copy,Debug)]
pub struct Keys {pub key:f64,pub highlight:f64,pub sky:f64,pub adapt_up:f64,pub adapt_down:f64}
fn k(key:f64,highlight:f64,sky:f64)->Keys{Keys{key,highlight,sky,adapt_up:0.05,adapt_down:0.05}}
fn blend(a:Keys,b:Keys,t:f64)->Keys{let f=|x,y|x+(y-x)*t;Keys{key:f(a.key,b.key),highlight:f(a.highlight,b.highlight),sky:f(a.sky,b.sky),adapt_up:f(a.adapt_up,b.adapt_up),adapt_down:f(a.adapt_down,b.adapt_down)}}
fn smooth(t:f64)->f64{let t=t.clamp(0.,1.);t*t*(3.-2.*t)}
fn along(rows:&[(f64,Keys)],e:f64)->Keys{let mut i=0;while i<rows.len()-1&&e>rows[i+1].0{i+=1;}let (a,x)=rows[i];let (b,y)=rows[(i+1).min(rows.len()-1)];blend(x,y,if b>a{smooth((e-a)/(b-a))}else{0.})}
fn keyed(e:f64,night:f64,cloud:f64,rising:bool)->Keys{
 let day=[(-0.4,k(-0.09,0.45,0.2)),(0.4,k(0.47,0.45,0.2)),(3.,k(0.47,0.45,0.2)),(12.,k(0.89,-0.97,0.4)),(40.,k(1.07,0.11,0.4))];
 let morning=[(-2.,k(-0.68,0.45,0.4)),(3.,k(0.05,0.45,0.2)),(12.,k(0.89,-0.97,0.4)),(40.,k(1.07,0.11,0.4))];
 let cloudy=[(-1.,k(-2.43,3.05,0.2)),(0.,k(-1.01,3.05,0.2)),(3.,k(-0.36,3.05,0.2)),(6.,k(-0.13,3.05,0.2)),(12.,k(1.21,3.05,0.2))];
 blend(blend(along(if rising{&morning[..]}else{&day[..]},e),along(&cloudy,e),cloud),k(-1.15,-1.32,0.4),night)
}
pub fn keys_at(e:f64,night:f64,sky_mix:[f64;4],rising:bool)->Keys{
 let clouded=sky_mix[2]+sky_mix[3];let overcast=sky_mix[3];let mut out=keyed(e,night,if overcast<1.{(clouded-overcast)/(1.-overcast)}else{0.},rising);
 if overcast>0.{out=blend(out,keyed(e.max(12.),night,1.,false),overcast);let high=smooth((e-6.)/12.);out.key+=(-0.25+(-0.47+0.25)*high)*overcast*(1.-night);out.key-=0.5*(1_f64/0.72).log2()*overcast*night;}out
}
