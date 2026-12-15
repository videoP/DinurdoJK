//! Tidewater GameMaterials.js tackle pattern evaluation in rest coordinates.
//! Baked once per mesh load. Mesh spacing conservatively filters sub-vertex
//! weave/lathe frequencies; the full derivative bump/IBL shader remains a
//! separate future port. MIT source notice is in this module's directory.
use super::visuals::Vertex;
use glam::Vec3;
fn fract(x:f32)->f32{x-x.floor()}
fn hash(p:Vec3)->f32{fract(p.dot(Vec3::new(127.1,311.7,74.7)).sin()*43758.5453)}
fn mix(a:f32,b:f32,t:f32)->f32{a+(b-a)*t}
fn smooth(a:f32,b:f32,x:f32)->f32{let t=((x-a)/(b-a)).clamp(0.0,1.0);t*t*(3.0-2.0*t)}
fn noise(p:Vec3)->f32{
    let i=p.floor();let f=p-i;let u=f*f*(Vec3::splat(3.0)-2.0*f);
    let a=mix(mix(hash(i),hash(i+Vec3::X),u.x),mix(hash(i+Vec3::Y),hash(i+Vec3::X+Vec3::Y),u.x),u.y);
    let j=i+Vec3::Z;
    let b=mix(mix(hash(j),hash(j+Vec3::X),u.x),mix(hash(j+Vec3::Y),hash(j+Vec3::X+Vec3::Y),u.x),u.y);
    mix(a,b,u.z)
}
fn fbm(p:Vec3)->f32{noise(p)*0.55+noise(p*2.13+Vec3::splat(7.1))*0.3+noise(p*4.7+Vec3::splat(3.3))*0.15}
// Source gpNoise is sampled at the mesh's representable frequency. Fade
// unresolvable noise toward its mean instead of aliasing in the vertex bake.
fn filtered_noise(p:Vec3,frequency:f32,spacing:f32)->f32{mix(0.5,noise(p*frequency),1.0-smooth(0.3,1.2,frequency*spacing))}
fn filtered_fbm(p:Vec3,frequency:f32,spacing:f32)->f32{mix(0.5,fbm(p*frequency),1.0-smooth(0.3,1.2,frequency*spacing))}
pub(super) fn bake_patterns(verts:&mut [Vertex],indices:&[u32]){
    let mut spacings=vec![Vec3::ZERO;verts.len()];
    for tri in indices.chunks_exact(3){
        for edge in 0..3{let a=tri[edge] as usize;let b=tri[(edge+1)%3] as usize;
            let delta=(verts[a].p-verts[b].p).abs();spacings[a]=spacings[a].max(delta);spacings[b]=spacings[b].max(delta);}
    }
    for (v,edge) in verts.iter_mut().zip(spacings){
        let lp=v.p;let spacing=edge.length();let ang=lp.x.atan2(lp.z);
        let aa=|freq:f32|1.0-smooth(0.3,1.2,freq*edge.y);
        let pat=v.pattern;let mut rough=v.rough;
        let scale=if pat<7.5 {1.0} else if pat<8.5 {
            let w=lp.y*700.0;let u=ang*18.0;let weave=(u+w).sin()*(u-w).sin();
            (1.0+weave*0.09*aa(700.0))*mix(0.94,1.04,noise(Vec3::new(0.0,lp.y*3.0,0.0)))
        }else if pat<9.5 {
            let turns=(lp.y*3200.0+ang*0.16).sin()*aa(3200.0);
            (1.0+turns*0.12)*mix(0.92,1.06,filtered_noise(lp,300.0,spacing))
        }else if pat<10.5 {
            let pore=smooth(0.72,0.9,filtered_noise(lp,2600.0,spacing));let grime=filtered_fbm(lp,60.0,spacing);
            rough=(rough-grime*0.12).clamp(0.55,1.0);(1.0-pore*0.35)*mix(0.85,1.08,grime)
        }else if pat<11.5 {
            let a=aa(1500.0);let b=(ang*60.0+lp.y*1500.0).sin()*0.5+0.5;
            mix(0.8,1.08,b*a+0.5*(1.0-a))
        }else if pat<12.5 {
            let w=lp.x.hypot(lp.z)*5000.0+lp.y*800.0;
            let a=1.0-smooth(0.3,1.2,edge.x.hypot(edge.z)*5000.0+edge.y*800.0);let m=w.sin()*a;
            rough=(rough+m*0.05+(filtered_noise(lp,150.0,spacing)-0.5)*0.06).clamp(0.12,0.9);1.0+m*0.03
        }else if pat<13.5 {
            let u=ang*24.0;let w=lp.y*900.0;let k=(u+w).sin().abs()*(u-w).sin().abs();0.85+k*0.25*aa(900.0)
        }else{
            let sc=filtered_fbm(lp,250.0,spacing);rough=(rough+(sc-0.5)*0.2).clamp(0.6,1.0);mix(0.9,1.15,sc)
        };
        v.color=v.color.map(|c|c*scale);v.rough=rough;
    }
}
