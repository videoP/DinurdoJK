//! Static, chart-local surfel sampling for the persistent RNM bake.
//! Reuse the existing ray estimator and full-scene transport; only the number
//! of independent surface gathers changes. The full output atlas is retained.
use glam::Vec3;
const NONE:u32=u32::MAX;

fn xy(t:&[f32;8])->(i32,i32) {let v=t[7].to_bits();((v&65535) as i32,(v>>16) as i32)}
fn point(t:&[f32;8])->Vec3 {Vec3::new(t[0],t[1],t[2])}
fn normal(t:&[f32;8])->Vec3 {Vec3::new(t[4],t[5],t[6])}

/// Return compact anchor data and interpolation indices. Neighbours must be
/// real receivers (not dilated pixels), mutually chart-connected, coplanar,
/// and share the RNM frame convention. Small charts and unsupported normals
/// automatically keep their own samples. No cross-chart spatial search.
pub(super) fn compact(texels:&mut Vec<[f32;8]>, index:&mut [u32], dilate:&mut Vec<[u32;4]>, size:[u32;2], stride:u32)->Vec<[u32;4]> {
    if stride<=1 {return Vec::new();}
    let (w,h)=(size[0] as i32,size[1] as i32);
    let len=texels.len();
    let mut selected=vec![false;len];
    let mut candidates=vec![[NONE;4];len];
    let neighbours=|i:usize| {
        let t=&texels[i]; let (x,y)=xy(t); let page=t[3].to_bits()&255;
        let mask=t[3].to_bits()>>8; let p=point(t); let n=normal(t);
        let mut result=[NONE;9]; let mut k=0;
        for dy in -1i32..=1 {for dx in -1i32..=1 {
            if dx==0&&dy==0 {continue;}
            if mask&(1<<((dy+1)*3+dx+1))==0 {continue;}
            let (xx,yy)=(x+dx,y+dy);
            if xx<0||yy<0||xx>=w||yy>=h {continue;}
            let j=index[(page as usize*h as usize+yy as usize)*w as usize+xx as usize];
            if j==NONE||j as usize==i {continue;}
            let other=&texels[j as usize];
            if xy(other)!=(xx,yy)||(other[3].to_bits()&255)!=page {continue;}
            let reverse=(1-dy)*3+1-dx;
            if (other[3].to_bits()>>8)&(1<<reverse)==0 {continue;}
            let nj=normal(other); let delta=point(other)-p;
            if n.dot(nj)<0.9999 || (n.z.abs()>0.9)!=(nj.z.abs()>0.9)
                || delta.dot(n).abs()>0.5 || delta.dot(nj).abs()>0.5 {continue;}
            result[k]=j;k+=1;
        }}
        result
    };
    // Deterministic seed grid. Missing coverage at a chart boundary adds an
    // anchor rather than borrowing radiance from another surface.
    for (i,t) in texels.iter().enumerate() {let (x,y)=xy(t);let s=stride as i32;selected[i]=x%s==s/2&&y%s==s/2;}
    for i in 0..len {
        if selected[i] {continue;}
        if !neighbours(i).into_iter().any(|j|j!=NONE&&selected[j as usize]) {selected[i]=true;}
    }
    for i in 0..len {
        if selected[i] {candidates[i][0]=i as u32;continue;}
        let (x,y)=xy(&texels[i]);
        let mut near=neighbours(i);
        near.sort_unstable_by_key(|&j|{if j==NONE||!selected[j as usize] {(i32::MAX,NONE)}else{let (xx,yy)=xy(&texels[j as usize]);((xx-x).pow(2)+(yy-y).pow(2),j)}});
        for (out,j) in candidates[i].iter_mut().zip(near) {if j==NONE||!selected[j as usize] {break;}*out=j;}
        debug_assert_ne!(candidates[i][0],NONE);
    }
    let mut remap=vec![NONE;len];let mut compact=Vec::new();
    for (i,t) in texels.iter().enumerate() {if selected[i] {remap[i]=compact.len() as u32;compact.push(*t);}}
    let mut blends=Vec::new();let mut map=vec![[0u32;2];len];
    for i in 0..len {
        let mut anchors=candidates[i];
        for j in &mut anchors {if *j!=NONE {*j=remap[*j as usize];}}
        let primary=anchors[0];
        let blend=if anchors[1]!=NONE {blends.push(anchors);blends.len() as u32}else{0};
        map[i]=[primary,blend];
    }
    // Original repaired/gutter pixels follow their own source's interpolation.
    for d in dilate.iter_mut() {let [a,b]=map[d[2] as usize];d[2]=a;d[3]=b;}
    // Add every omitted real receiver exactly once to the reconstruction list.
    for (i,t) in texels.iter().enumerate() {if !selected[i] {let [a,b]=map[i];dilate.push([t[3].to_bits()&255,t[7].to_bits(),a,b]);}}
    for j in index.iter_mut() {if *j!=NONE {*j=map[*j as usize][0];}}
    *texels=compact;
    // Keep a legal nonempty GPU binding even when all sharing is nearest-only.
    if blends.is_empty(){blends.push([NONE;4]);}
    blends
}
