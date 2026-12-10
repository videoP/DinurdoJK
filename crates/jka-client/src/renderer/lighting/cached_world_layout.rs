//! Shared cached lighting receiver density. Keep the authored UV ABI: each
//! page is resampled to a common extent, never resize the original lightmap.
//! A true per-chart world-density repack would need new receiver UVs for all
//! lighting consumers; this instead targets the largest UV metric on the map.
use crate::renderer::StaticAoLightmapTriangle;
use glam::Vec3;

pub(in crate::renderer) fn extent(triangles: &[StaticAoLightmapTriangle], base: &[[u32; 2]], texel: u32, limits: &wgpu::Limits) -> [u32; 2] {
    let requested_pages = metrics(triangles,base,texel);
    let desired = requested_pages.iter().fold([1u32;2], |mut total,p| { for axis in 0..2 {total[axis]=total[axis].max(p[axis]);} total });
    // The legacy RNM experiment retains its original uniform-page ABI.
    legacy_extent(desired,base.len(),texel,limits)
}

fn metrics(triangles: &[StaticAoLightmapTriangle], base: &[[u32;2]], texel:u32) -> Vec<[u32;2]> {
    let mut desired = vec![[1.0f32;2];base.len()];
    let spacing = texel.max(1) as f32;
    for t in triangles.iter().filter(|t| t.texture < base.len()) {
        let p = t.positions.map(Vec3::from_array);
        let e = [p[1]-p[0], p[2]-p[0]];
        let du = [t.uvs[1][0]-t.uvs[0][0], t.uvs[2][0]-t.uvs[0][0]];
        let dv = [t.uvs[1][1]-t.uvs[0][1], t.uvs[2][1]-t.uvs[0][1]];
        let det = du[0]*dv[1]-du[1]*dv[0];
        if !det.is_finite() || det.abs() < 1e-10 { continue; }
        let u = (e[0]*dv[1]-e[1]*dv[0])/det;
        let v = (e[1]*du[0]-e[0]*du[1])/det;
        for (axis, d) in [u.length(),v.length()].into_iter().enumerate() {
            if d.is_finite() { desired[t.texture][axis] = desired[t.texture][axis].max(d/spacing); }
        }
    }
    desired.into_iter().map(|p|p.map(|x|x.ceil().clamp(1.0,u32::MAX as f32) as u32)).collect()
}

/// Direct lighting has no 64-byte-per-luxel RNM buffer or four-plane atlas.
/// Allocate its pages independently; preserve the UV ABI and existing direct
/// texture budgets. Sky and sun use these exact same page dimensions.
pub(in crate::renderer) fn direct_sizes(triangles:&[StaticAoLightmapTriangle], base:&[[u32;2]], texel:u32, limits:&wgpu::Limits) -> Vec<[u32;2]> {
    let requested=metrics(triangles,base,texel);
    let dim=(limits.max_texture_dimension_2d/2).clamp(1,8192);
    let mut sizes:Vec<_>=requested.iter().map(|p|p.map(|v|v.min(dim))).collect();
    // Same total budgets as before for direct sun and local RGB sum; not the
    // much smaller maximum storage binding for the independent GI solver.
    let budget=(128*1024*1024u64/16).min(64*1024*1024u64/12);
    let pixels=|s:&[[u32;2]]|s.iter().map(|p|u64::from(p[0])*u64::from(p[1])).sum::<u64>();
    while pixels(&sizes)>budget {
        let Some((_,p))=sizes.iter_mut().enumerate().filter(|(_,p)|**p!=[1,1]).max_by_key(|(_,p)|u64::from(p[0])*u64::from(p[1])) else {break};
        let axis=usize::from(p[1]>p[0]);
        p[axis]=p[axis].div_ceil(2);
    }
    eprintln!("[WorldLighting] direct requested {texel} units/texel: {:?}; effective {:?} ({} luxels)",requested,sizes,pixels(&sizes));
    sizes
}

fn legacy_extent(requested:[u32;2], page_count:usize, texel:u32, limits:&wgpu::Limits)->[u32;2] {
    // Worst case (every luxel occupied) for the existing dense RNM temporary
    // 64-byte accumulation buffer. Also bound sunlight's two stacked planes
    // and direct RGB lamp sum. Do not silently allocate beyond device limits.
    let pages = page_count.max(1) as u64;
    let buffer_limit = u64::from(limits.max_storage_buffer_binding_size).min(limits.max_buffer_size);
    let pixels = (buffer_limit/64).min((128*1024*1024)/16).min((64*1024*1024)/12).max(1)/pages;
    let dim = (limits.max_texture_dimension_2d/2).clamp(1,8192);
    let mut size = requested.map(|x| x.min(dim));
    while u64::from(size[0])*u64::from(size[1]) > pixels.max(1) {
        if size[0] >= size[1] { size[0] = size[0].div_ceil(2); } else { size[1] = size[1].div_ceil(2); }
    }
    // The sparse receiver packs all four layers of every page with a 128
    // texel-aligned stride into a single image. Fit that same layout here.
    let packed_limit=limits.max_texture_dimension_2d.min(16384);
    let slots=pages*4;
    while u64::from(packed_limit/(size[0].div_ceil(128)*128))*u64::from(packed_limit/(size[1].div_ceil(128)*128)) < slots && size != [1,1] {
        if size[0]>=size[1] {size[0]=size[0].div_ceil(2);} else {size[1]=size[1].div_ceil(2);}
    }
    if size != requested { eprintln!("[WorldLighting] requested {} units/texel: page {:?} limited to {:?} (device/temporary bake budget)",texel,requested,size); }
    size
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_density_is_independent_per_page() {
        let a=StaticAoLightmapTriangle{material:0,texture:0,owner:1,positions:[[0.,0.,0.],[64.,0.,0.],[0.,32.,0.]],normals:[[0.,0.,1.];3],uvs:[[0.,0.],[0.5,0.],[0.,0.5]]};
        let mut b=a.clone(); b.texture=1;
        b.positions=[[0.,0.,0.],[16.,0.,0.],[0.,16.,0.]];
        let sizes=direct_sizes(&[a,b],&[[128,128],[128,128]],4,&wgpu::Limits::default());
        assert_eq!(sizes,vec![[32,16],[8,8]]);
    }
    #[test]
    fn world_metric_not_original_page_size() {
        let t=StaticAoLightmapTriangle{material:0,texture:0,owner:0,positions:[[0.,0.,0.],[64.,0.,0.],[0.,32.,0.]],normals:[[0.,0.,1.];3],uvs:[[0.,0.],[0.5,0.],[0.,0.5]]};
        let lim=wgpu::Limits::default();
        assert_eq!(extent(&[t.clone()],&[[128,128]],4,&lim),[32,16]);
        assert_eq!(extent(&[t],&[[256,256]],8,&lim),[16,8]);
    }
}
