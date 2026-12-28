//! environment implementation modules.
pub mod blue_water_sky;
pub mod blue_water_slang;
pub mod blue_water_exposure;
pub mod clouds;
pub mod fog;
pub mod snow;
pub mod surface_sprites;
pub mod underwater;
pub mod water;
pub mod weather;

pub mod blue_water_air;

pub mod blue_water_scene;

// Native Ponlai port foundation; not selected by the runtime until integration is complete.
pub mod ponlai;
pub mod ponlai_host;
pub mod ponlai_relight;
pub mod relight_sky;
pub mod ponlai_map_grade;

/// Unnormalized world ray for a reverse-Z clip position (x, y, 0, w).
/// Subtracting two unprojected points and dropping the common denominator
/// gives p.xyz * z.w - z.xyz * p.w, where z is inverse VP's depth column.
/// Cancel the camera translation in double precision once per view. The
/// result is linear in clip coordinates, so it interpolates across triangles.
fn sky_ray_matrix(vp: glam::Mat4) -> glam::Mat4 {
    let inv = vp.as_dmat4().inverse();
    let z = inv.z_axis;
    let ray = |p: glam::DVec4| (p * z.w - z * p.w).as_vec4();
    glam::Mat4::from_cols(ray(inv.x_axis), ray(inv.y_axis), glam::Vec4::ZERO, ray(inv.w_axis))
}
