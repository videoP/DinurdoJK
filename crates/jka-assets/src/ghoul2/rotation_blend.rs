//! Animation-transition blend for arms whose poses are far apart.
//!
//! OpenJK `G2_TransformBone` lerps the outgoing and incoming bone matrices
//! component by component. Near 180 degrees that sum passes through zero, so
//! the bone flips to the other side within a frame or two. Strong stance's
//! left wind-up (`BOTH_S3_S1__L`) starts about 170 degrees from the running
//! upper arm and about 160 from the forearm, which throws the saber across
//! the player for a frame.

type Matrix3x4 = [[f32; 4]; 3];
type Rotation = [[f32; 3]; 3];

/// How an arm that starts more than 90 degrees from its target is blended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArmBlend {
    /// OpenJK's matrix lerp, including the flip.
    OpenJk,
    /// Turn the arm smoothly, measured from the chest.
    #[default]
    Smooth,
    /// Skip the blend: the arm starts on the incoming animation.
    Snap,
}

/// Rotations of one arm bone relative to the bone its chain hangs from.
///
/// The upper-arm and forearm twists mostly cancel, so blending each bone
/// against its own parent would swing the hand through a long loop.
#[derive(Debug, Clone, Copy)]
pub(super) struct ArmChain {
    old: Rotation,
    incoming: Rotation,
    current: Rotation,
    blended: Rotation,
}

/// Blend one arm bone from the outgoing pose `old` to `current`; `weight` runs
/// 0 (old) to 1. `parent` is the parent's chain, if it has one.
///
/// `incoming` is the incoming animation at the start of the blend. The offset
/// between it and `old` is constant, so its shortest arc cannot change side
/// while the incoming animation plays. `pivot` is the joint in bind space:
/// Ghoul2 bone matrices rotate about the model origin, so the translation has
/// to follow the rotation or the limb leaves its joint.
///
/// Returns `None` when no chain is active and this bone is within 90 degrees;
/// the caller then keeps OpenJK's matrix lerp.
pub(super) fn blend_arm(
    mode: ArmBlend,
    parent: Option<&ArmChain>,
    old: &Matrix3x4,
    incoming: &Matrix3x4,
    current: &Matrix3x4,
    pivot: [f32; 3],
    weight: f32,
) -> Option<(Matrix3x4, ArmChain)> {
    if mode == ArmBlend::OpenJk {
        return None;
    }
    let (a, b, c) = (orthonormal(old)?, orthonormal(incoming)?, orthonormal(current)?);
    // trace = 1 + 2 cos(angle)
    if parent.is_none() && trace(&multiply(&a, &transpose(&b))) >= 1.0 {
        return None;
    }
    let join = |up: fn(&ArmChain) -> &Rotation, local: Rotation| {
        parent.map_or(local, |parent| multiply(up(parent), &local))
    };
    let old_chain = join(|chain| &chain.old, a);
    let incoming_chain = join(|chain| &chain.incoming, b);
    let current_chain = join(|chain| &chain.current, c);
    let snap = mode == ArmBlend::Snap;
    let blended = if snap {
        current_chain
    } else {
        let offset = multiply(&old_chain, &transpose(&incoming_chain));
        multiply(&partial_turn(&offset, 1.0 - weight), &current_chain)
    };
    let chain = ArmChain {
        old: old_chain,
        incoming: incoming_chain,
        current: current_chain,
        blended,
    };
    if snap {
        return Some((*current, chain));
    }

    let local = parent.map_or(blended, |parent| multiply(&transpose(&parent.blended), &blended));
    let joint = |m: &Matrix3x4, row: usize| {
        m[row][0] * pivot[0] + m[row][1] * pivot[1] + m[row][2] * pivot[2] + m[row][3]
    };
    let out = std::array::from_fn(|row| {
        let [x, y, z] = local[row];
        let target = weight * joint(current, row) + (1.0 - weight) * joint(old, row);
        [x, y, z, target - (x * pivot[0] + y * pivot[1] + z * pivot[2])]
    });
    Some((out, chain))
}

fn multiply(a: &Rotation, b: &Rotation) -> Rotation {
    std::array::from_fn(|row| {
        std::array::from_fn(|col| (0..3).map(|k| a[row][k] * b[k][col]).sum())
    })
}

fn transpose(m: &Rotation) -> Rotation {
    std::array::from_fn(|row| std::array::from_fn(|col| m[col][row]))
}

fn trace(m: &Rotation) -> f32 {
    m[0][0] + m[1][1] + m[2][2]
}

/// `fraction` of the rotation `m`, along its shortest arc.
fn partial_turn(m: &Rotation, fraction: f32) -> Rotation {
    let [w, x, y, z] = quaternion(m);
    let sin_half = (x * x + y * y + z * z).sqrt();
    let half = sin_half.atan2(w) * fraction;
    // For a tiny turn sin(half) / sin_half tends to `fraction`.
    let scale = if sin_half < 1.0e-5 { fraction } else { half.sin() / sin_half };
    rotation(half.cos(), x * scale, y * scale, z * scale)
}

/// Rotation part with orthonormal columns (removes the frame-lerp shrink).
fn orthonormal(m: &Matrix3x4) -> Option<Rotation> {
    let column = |c: usize| [m[0][c], m[1][c], m[2][c]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |v: [f32; 3]| {
        let length = dot(v, v).sqrt();
        (length > 1.0e-4).then(|| v.map(|n| n / length))
    };
    let x = unit(column(0))?;
    let y = column(1);
    let along = dot(x, y);
    let y = unit(std::array::from_fn(|i| y[i] - along * x[i]))?;
    let z = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ];
    Some(std::array::from_fn(|row| [x[row], y[row], z[row]]))
}

/// `[w, x, y, z]` with `w >= 0`, built from the largest component so it stays
/// accurate at 180 degrees.
fn quaternion(m: &Rotation) -> [f32; 4] {
    let (xx, yy, zz) = (m[0][0], m[1][1], m[2][2]);
    let squares = [1.0 + xx + yy + zz, 1.0 + xx - yy - zz, 1.0 - xx + yy - zz, 1.0 - xx - yy + zz];
    let largest = (1..4).fold(0, |best, i| if squares[i] > squares[best] { i } else { best });
    let (wx, wy, wz) = (m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]);
    let (xy, xz, yz) = (m[0][1] + m[1][0], m[0][2] + m[2][0], m[1][2] + m[2][1]);
    let four = squares[largest];
    let q = match largest {
        0 => [four, wx, wy, wz],
        1 => [wx, four, xy, xz],
        2 => [wy, xy, four, yz],
        _ => [wz, xz, yz, four],
    };
    let length = q.iter().map(|n| n * n).sum::<f32>().sqrt();
    let sign = if q[0] < 0.0 { -1.0 } else { 1.0 };
    q.map(|n| sign * n / length)
}

fn rotation(w: f32, x: f32, y: f32, z: f32) -> Rotation {
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIVOT: [f32; 3] = [10.0, -4.0, 50.0];

    /// Turn about z through PIVOT, like a Ghoul2 bone matrix.
    fn yaw(degrees: f32) -> Matrix3x4 {
        let (s, c) = degrees.to_radians().sin_cos();
        let [x, y, _] = PIVOT;
        [
            [c, -s, 0.0, x - (c * x - s * y)],
            [s, c, 0.0, y - (s * x + c * y)],
            [0.0, 0.0, 1.0, 0.0],
        ]
    }
    fn heading(m: &Matrix3x4) -> f32 {
        m[1][0].atan2(m[0][0]).to_degrees()
    }
    fn turn(from: f32, to: f32) -> f32 {
        (to - from + 540.0).rem_euclid(360.0) - 180.0
    }
    fn blend(old: f32, incoming: f32, current: f32, weight: f32) -> Option<Matrix3x4> {
        blend_arm(ArmBlend::Smooth, None, &yaw(old), &yaw(incoming), &yaw(current), PIVOT, weight)
            .map(|(bone, _)| bone)
    }

    #[test]
    fn near_poses_and_stock_mode_keep_the_openjk_lerp() {
        assert!(blend(0.0, 89.0, 89.0, 0.5).is_none());
        assert!(blend(0.0, 91.0, 91.0, 0.5).is_some());
        assert!(blend_arm(ArmBlend::OpenJk, None, &yaw(0.0), &yaw(170.0), &yaw(170.0), PIVOT, 0.5)
            .is_none());
    }

    #[test]
    fn starts_on_the_old_pose_and_ends_on_the_new_one() {
        assert!(turn(heading(&blend(10.0, 180.0, 180.0, 0.0).unwrap()), 10.0).abs() < 0.05);
        assert!(turn(heading(&blend(10.0, 180.0, 200.0, 1.0).unwrap()), 200.0).abs() < 0.05);
    }

    #[test]
    fn target_crossing_180_degrees_neither_flips_nor_leaves_the_joint() {
        for incoming in [165.0, 179.99, 180.0, 180.01, 195.0] {
            let mut previous: Option<f32> = None;
            for step in 0..=100 {
                let weight = step as f32 / 100.0;
                let bone = blend(0.0, incoming, incoming + 30.0 * weight, weight).unwrap();
                for row in 0..3 {
                    let joint = (0..3).map(|i| bone[row][i] * PIVOT[i]).sum::<f32>() + bone[row][3];
                    assert!((joint - PIVOT[row]).abs() < 0.01, "joint moved: {joint}");
                }
                let now = heading(&bone);
                if let Some(previous) = previous {
                    assert!(turn(previous, now).abs() < 3.0, "{incoming} step {step}");
                }
                previous = Some(now);
            }
        }
    }

    #[test]
    fn opposite_twists_in_one_arm_leave_the_hand_still() {
        for step in 0..=20 {
            let weight = step as f32 / 20.0;
            let (upper, chain) = blend_arm(ArmBlend::Smooth, None, &yaw(0.0), &yaw(170.0),
                &yaw(170.0), PIVOT, weight).unwrap();
            let (fore, _) = blend_arm(ArmBlend::Smooth, Some(&chain), &yaw(0.0), &yaw(-170.0),
                &yaw(-170.0), PIVOT, weight).unwrap();
            assert!(turn(0.0, heading(&upper) + heading(&fore)).abs() < 0.05);
        }
    }

    #[test]
    fn snap_uses_the_incoming_animation_for_the_whole_chain() {
        let (bone, chain) = blend_arm(ArmBlend::Snap, None, &yaw(0.0), &yaw(170.0), &yaw(175.0),
            PIVOT, 0.1).unwrap();
        assert_eq!(bone, yaw(175.0));
        let (child, _) = blend_arm(ArmBlend::Snap, Some(&chain), &yaw(0.0), &yaw(5.0), &yaw(6.0),
            PIVOT, 0.1).unwrap();
        assert_eq!(child, yaw(6.0));
    }
}
