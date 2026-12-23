//! Runs independently of the client unit-test harness.
use futures_lite::future::block_on;
use wgpu::util::DeviceExt;

#[path = "../src/renderer/reflections/cubemap_view.rs"]
mod cubemap_view;

#[test]
fn capture_cameras_match_rend2_cube_lookup_at_centers_and_corners() {
    use glam::{Vec3, Vec4};
    let origin = Vec3::new(-3000.0, 110.0, 1900.0);
    for face in 0..6 { for [u,v] in [[0.0,0.0],[-0.8,-0.5],[0.6,0.4]] {
        // Independent face equations from prefilterEnvMap.glsl, in JKA axes.
        let d = match face {
            0 => Vec3::new(1.0,-v,-u), 1 => Vec3::new(-1.0,-v,u),
            2 => Vec3::new(u,1.0,v), 3 => Vec3::new(u,-1.0,-v),
            4 => Vec3::new(u,-v,1.0), _ => Vec3::new(-u,-v,-1.0),
        };
        let renderer_ray = Vec3::new(d.x,d.z,-d.y);
        let (matrix, _) = cubemap_view::view_projection(origin, face);
        let clip: Vec4 = matrix * (origin+renderer_ray*40.0).extend(1.0);
        assert!((clip.x/clip.w-u).abs() < 1e-4, "face {face}: horizontal orientation");
        assert!((clip.y/clip.w+v).abs() < 1e-4, "face {face}: vertical orientation");
        assert!((clip.z/clip.w-0.1).abs() < 1e-4, "reversed-Z near plane");
    }}
}

