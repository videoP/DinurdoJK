//! Quake angle basis helpers: degrees (pitch, yaw, roll).

/// Forward, right, up basis (right is not model-left).
#[inline]
pub fn angle_vectors(angles: [f32; 3]) -> [[f32; 3]; 3] {
    let (sp, cp) = angles[0].to_radians().sin_cos();
    let (sy, cy) = angles[1].to_radians().sin_cos();
    let (sr, cr) = angles[2].to_radians().sin_cos();
    let forward = [cp * cy, cp * sy, -sp];
    let right = [
        -sr * sp * cy + cr * sy,
        -sr * sp * sy - cr * cy,
        -sr * cp,
    ];
    let up = [
        cr * sp * cy + sr * sy,
        cr * sp * sy - sr * cy,
        cr * cp,
    ];
    [forward, right, up]
}

/// Forward, left, up model axis.
#[inline]
pub fn angles_to_axis(angles: [f32; 3]) -> [[f32; 3]; 3] {
    let [forward, right, up] = angle_vectors(angles);
    [forward, [-right[0], -right[1], -right[2]], up]
}
