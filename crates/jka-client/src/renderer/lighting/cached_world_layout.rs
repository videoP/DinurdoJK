//! Cached direct lighting receiver density. Keep the authored UV ABI: each
//! BSP page is resampled from its own largest UV-to-world metric; the original
//! lightmap is never resized. Cached GI uses its own chart packer instead.
use crate::renderer::StaticAoLightmapTriangle;
use glam::Vec3;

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
    rverbose!(1, "[WorldLighting] direct requested {texel} units/texel: {:?}; effective {:?} ({} luxels)",requested,sizes,pixels(&sizes));
    sizes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_density_is_independent_per_page() {
        let a=StaticAoLightmapTriangle{material:0,texture:0,owner:1,patch_group:0,positions:[[0.,0.,0.],[64.,0.,0.],[0.,32.,0.]],normals:[[0.,0.,1.];3],uvs:[[0.,0.],[0.5,0.],[0.,0.5]]};
        let mut b=a.clone(); b.texture=1;
        b.positions=[[0.,0.,0.],[16.,0.,0.],[0.,16.,0.]];
        let sizes=direct_sizes(&[a,b],&[[128,128],[128,128]],4,&wgpu::Limits::default());
        assert_eq!(sizes,vec![[32,16],[8,8]]);
    }
}
