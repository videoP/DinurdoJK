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

/// Fully resolved AA modes: raise the final lightmap density rather than
/// retaining a second virtual texture. The per-edge grid is independent of
/// that density; its integral is stored in the final coarse/FP16 lightmap.
pub(super) fn resolved_aa_grid(aa: u8) -> Option<usize> {
    match aa { 4 => Some(4), 5 => Some(8), _ => None }
}

fn density_target(aa: u8) -> u32 {
    match aa { 4 => 2, 5 => 8, _ => 1 }
}

/// Expand the already budgeted layout by a common factor. Unlike re-running
/// the largest-page shrink loop on a larger request, no page becomes smaller
/// than its original layout. Fixed-point search preserves deterministic cache
/// keys and permits partial density gains when a full factor does not fit.
fn expand_resolved_sizes(base: &[[u32;2]], target: u32, dim: u32, budget: u64) -> (Vec<[u32;2]>, u32) {
    const ONE: u32 = 256;
    let scaled = |p: [u32;2], scale: u32| {
        // A page with no usable UV metric needs no supersampling.
        if p == [1, 1] { return p; }
        p.map(|v| ((u64::from(v) * u64::from(scale) / u64::from(ONE)) as u32).min(dim).max(v))
    };
    let fits = |scale| base.iter().map(|&p| {
        let [w,h] = scaled(p, scale);
        u64::from(w) * u64::from(h)
    }).sum::<u64>() <= budget;
    let mut lo = ONE;
    let mut hi = target.max(1) * ONE;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if fits(mid) { lo = mid; } else { hi = mid - 1; }
    }
    (base.iter().map(|&p| scaled(p, lo)).collect(), lo)
}

/// Direct lighting has no 64-byte-per-luxel RNM buffer or four-plane atlas.
/// Allocate its pages independently; preserve the UV ABI and existing direct
/// texture budgets. Sky and sun use these exact same page dimensions.
pub(in crate::renderer) fn direct_sizes(triangles:&[StaticAoLightmapTriangle], base:&[[u32;2]], texel:u32, aa:u8, limits:&wgpu::Limits) -> Vec<[u32;2]> {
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
    let target = density_target(aa);
    if target > 1 {
        let before = pixels(&sizes);
        let (expanded, scale) = expand_resolved_sizes(&sizes, target, dim, budget);
        sizes = expanded;
        rverbose!(1, "[WorldLighting] resolved AA {aa}: target {target}x density, budgeted {:.2}x linear ({} -> {} luxels); no runtime detail tiles", scale as f32 / 256.0, before, pixels(&sizes));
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
        let triangles=[a,b];
        let base=[[128,128],[128,128]];
        let limits=wgpu::Limits::default();
        assert_eq!(direct_sizes(&triangles,&base,4,3,&limits),vec![[32,16],[8,8]]);
        assert_eq!(direct_sizes(&triangles,&base,4,4,&limits),vec![[64,32],[16,16]]);
        assert_eq!(direct_sizes(&triangles,&base,4,5,&limits),vec![[256,128],[64,64]]);
    }

    #[test]
    fn resolved_density_grows_only_within_existing_budget() {
        let base = [[32,16], [8,8], [1,1]];
        let (full, scale) = expand_resolved_sizes(&base, 2, 1024, 4096);
        assert_eq!(scale, 512);
        assert_eq!(full, vec![[64,32], [16,16], [1,1]]);
        let (limited, scale) = expand_resolved_sizes(&base, 8, 1024, 1800);
        assert!(scale > 256 && scale < 2048);
        assert!(limited.iter().zip(base).all(|(p,b)| p[0]>=b[0] && p[1]>=b[1]));
        assert!(limited.iter().map(|p| u64::from(p[0])*u64::from(p[1])).sum::<u64>() <= 1800);
        let (capped, _) = expand_resolved_sizes(&base, 8, 32, 10000);
        assert!(capped.iter().all(|p| p[0]<=32 && p[1]<=32));
        assert_eq!(resolved_aa_grid(3), None);
        assert_eq!(resolved_aa_grid(4), Some(4));
        assert_eq!(resolved_aa_grid(5), Some(8));
        assert!(super::super::adaptive_sun::enabled(8,3,0));
        assert!(!super::super::adaptive_sun::enabled(8,4,0));
        assert!(!super::super::adaptive_sun::enabled(8,5,0));
    }
}
