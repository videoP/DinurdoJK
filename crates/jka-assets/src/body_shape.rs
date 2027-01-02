//! Body shaping: the Profile body sliders.
//!
//! Shapes are applied during asset registration. UVs, skin weights, animation
//! definitions and gameplay bounds are retained; only a round belly adds triangles.
use crate::ghoul2::{GlaAnimation, Matrix3x4};

pub mod procedural;
pub mod shapes;

/// Every slider is 0..1. The authored body is 0.5, except for belly at 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyShapeParams {
    pub muscle: f32,
    /// Body fat.
    pub weight: f32,
    pub height: f32,
    /// Flat to full-term pregnant.
    pub belly: f32,
    pub waist: f32,
    pub hips: f32,
    pub thighs: f32,
    pub shoulders: f32,
    pub torso: f32,
    pub arms: f32,
    pub hands: f32,
    pub calves: f32,
    pub feet: f32,
    /// Head size around the skull joint. Always the model's own on a young body.
    pub head: f32,
    /// Nose size and width, mouth size, lip fullness, eye size and spacing,
    /// chin width and cheekbones. Same order as the Antonia face grid.
    pub face: [f32; 8],
    /// Limited youth at 0, authored at 0.5, elderly at 1.
    pub age: f32,
}

impl Default for BodyShapeParams {
    fn default() -> Self {
        Self {
            muscle: 0.5, weight: 0.5, height: 0.5, belly: 0.0, waist: 0.5, hips: 0.5, thighs: 0.5,
            shoulders: 0.5, torso: 0.5, arms: 0.5, hands: 0.5, calves: 0.5, feet: 0.5, head: 0.5, face: [0.5; 8], age: 0.5,
        }
    }
}

impl BodyShapeParams {
    pub fn is_young(self) -> bool {
        self.age < 0.5
    }

    /// Remap the lower half to the original 0.35..0.5 range. The old 0.35
    /// used 30% of the full donor morph, for both skeleton and surface.
    fn young_share(self) -> f32 {
        0.30 * (1.0 - 2.0 * self.age).clamp(0.0, 1.0)
    }

    fn elder(self) -> f32 {
        (2.0 * self.age - 1.0).max(0.0)
    }

    pub fn clamped(self) -> Self {
        let own = Self::default();
        let clamp = |value: f32, own: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { own };
        let age = clamp(self.age, own.age);
        Self {
            muscle: clamp(self.muscle, own.muscle),
            weight: clamp(self.weight, own.weight),
            height: clamp(self.height, own.height),
            belly: if age < 0.5 { 0.0 } else { clamp(self.belly, own.belly) },
            waist: clamp(self.waist, own.waist),
            hips: clamp(self.hips, own.hips),
            thighs: clamp(self.thighs, own.thighs),
            shoulders: clamp(self.shoulders, own.shoulders),
            torso: clamp(self.torso, own.torso),
            arms: clamp(self.arms, own.arms),
            hands: clamp(self.hands, own.hands),
            calves: clamp(self.calves, own.calves),
            feet: clamp(self.feet, own.feet),
            head: if age < 0.5 { own.head } else { clamp(self.head, own.head) },
            face: self.face.map(|v| clamp(v, 0.5)),
            age,
        }
    }

    /// Size of the head against the model's own, 0.85..1.15. A body below its
    /// authored height takes less of the enlargement: its head already looks
    /// larger, and the proportions stay adult.
    pub fn head_scale(self) -> f32 {
        let p = self.clamped();
        let size = 2.0 * p.head - 1.0;
        let size = if size > 0.0 { size * (2.0 * p.height).min(1.0) } else { size };
        1.0 + 0.15 * size
    }

    /// How soft the stomach is, on the body fat scale. A round belly moves too,
    /// but stays firmer than a fat one.
    pub fn stomach_softness(self) -> f32 {
        let p = self.clamped();
        p.weight.max(0.5 * p.belly.min(0.2) / 0.2 + 0.15 * p.belly)
    }

    pub fn is_neutral(self) -> bool {
        self.clamped() == Self::default()
    }
}

/// FNV-1a, for cache keys.
pub fn model_fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

/// Retarget animated joint links to the shaped rest proportions. Source's
/// baseline rebind is separate: carrying its unscaled translation residuals
/// into a child rig produces elongated necks and limbs.
pub struct BodyShapeBinding {
    original: Vec<[f32; 3]>,
    shaped: Vec<[f32; 3]>,
    parents: Vec<Option<usize>>,
    source_baseline: bool,
    /// What a hat on this head is scaled by.
    pub head_scale: f32,
}

impl BodyShapeBinding {
    pub fn new(
        gla: &GlaAnimation,
        original: Option<&[[f32; 3]]>,
        shaped: &[[f32; 3]],
        head_scale: f32,
    ) -> Result<Self, String> {
        let n = gla.skeleton.len();
        if shaped.len() != n || original.is_some_and(|p| p.len() != n) {
            return Err("body-shape binding / skeleton count mismatch".into());
        }
        let rest = original.map_or_else(
            || {
                gla.skeleton
                    .iter()
                    .map(|b| std::array::from_fn(|k| b.base_pose[k][3]))
                    .collect()
            },
            |p| p.to_vec(),
        );
        Ok(Self {
            original: rest,
            shaped: shaped.to_vec(),
            source_baseline: original.is_some(),
            head_scale,
            parents: (0..n)
                .map(|i| crate::skeleton::anatomical_parent(&gla.skeleton, i))
                .collect(),
        })
    }

    /// Rest joints of the shaped body.
    pub fn joints(&self) -> &[[f32; 3]] {
        &self.shaped
    }

    pub fn retarget(
        &self,
        gla: &GlaAnimation,
        stock: &[Matrix3x4],
    ) -> Result<Vec<Matrix3x4>, String> {
        let baseline;
        let stock = if self.source_baseline {
            baseline = crate::source1_rig::rebase_source_ghoul2_pose(gla, stock, &self.original)?;
            baseline.as_slice()
        } else {
            stock
        };
        let n = self.original.len();
        if stock.len() != n {
            return Err("body-shape pose count mismatch".into());
        }
        // Tissue controls do not alter joints. Keep the original matrices exact.
        if self.original == self.shaped {
            return Ok(stock.to_vec());
        }
        let old_joints: Vec<_> = stock
            .iter()
            .zip(&self.original)
            .map(|(m, p)| transform(m, *p))
            .collect();
        let mut joints = vec![[0.; 3]; n];
        let mut output = stock.to_vec();
        let mut state = vec![0u8; n];
        fn visit(
            j: usize,
            binding: &BodyShapeBinding,
            stock: &[Matrix3x4],
            old: &[[f32; 3]],
            joints: &mut [[f32; 3]],
            output: &mut [Matrix3x4],
            state: &mut [u8],
        ) -> Result<(), String> {
            if state[j] == 2 {
                return Ok(());
            }
            if state[j] == 1 {
                return Err("cyclic body-shape ancestry".into());
            }
            state[j] = 1;
            if let Some(p) = binding.parents[j] {
                if p >= stock.len() {
                    return Err("invalid body-shape parent".into());
                }
                visit(p, binding, stock, old, joints, output, state)?;
                let link = sub(old[j], old[p]);
                // Bring the complete animated link (including animation
                // translation) into its parent's neutral model coordinates.
                let local = inverse_rotate(&stock[p], link)?;
                let before = sub(binding.original[j], binding.original[p]);
                let after = sub(binding.shaped[j], binding.shaped[p]);
                let mapped = if dot(before, before) < 1e-12 {
                    // Face/helper bones can share a pivot while still carrying
                    // animated translation. Inherit the nearest physical
                    // segment's proportions instead of keeping adult offsets.
                    let mut ancestor = p;
                    let mut scaled = local;
                    for _ in 0..binding.parents.len() {
                        let Some(parent) = binding.parents[ancestor] else {
                            break;
                        };
                        let a = sub(binding.original[ancestor], binding.original[parent]);
                        let b = sub(binding.shaped[ancestor], binding.shaped[parent]);
                        if dot(a, a) >= 1e-12 {
                            scaled = map_link(local, a, b);
                            break;
                        }
                        ancestor = parent;
                    }
                    std::array::from_fn(|k| scaled[k] + after[k])
                } else if binding.parents[p].is_none()
                    && binding.original[p] == binding.shaped[p]
                    && before[2].abs() > 1.0
                {
                    map_root_link(local, before, after)
                } else {
                    map_link(local, before, after)
                };
                let rotated = rotate(&stock[p], mapped);
                joints[j] = std::array::from_fn(|k| joints[p][k] + rotated[k]);
            } else {
                joints[j] = transform(&stock[j], binding.shaped[j]);
            }
            let rotated = rotate(&stock[j], binding.shaped[j]);
            for k in 0..3 {
                output[j][k][3] = joints[j][k] - rotated[k];
            }
            state[j] = 2;
            Ok(())
        }
        for j in 0..n {
            visit(
                j,
                self,
                stock,
                &old_joints,
                &mut joints,
                &mut output,
                &mut state,
            )?;
        }
        Ok(output)
    }
}

fn rotate(m: &Matrix3x4, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| (0..3).map(|i| m[k][i] * p[i]).sum())
}
fn transform(m: &Matrix3x4, p: [f32; 3]) -> [f32; 3] {
    let r = rotate(m, p);
    std::array::from_fn(|k| r[k] + m[k][3])
}
fn inverse_rotate(m: &Matrix3x4, p: [f32; 3]) -> Result<[f32; 3], String> {
    // Quantized GLA rotations are not perfectly orthonormal. Transposition
    // introduces measurable link-length drift even on an unchanged skeleton.
    let columns: [[f32; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|k| m[k][i]));
    let rows = [
        cross(columns[1], columns[2]),
        cross(columns[2], columns[0]),
        cross(columns[0], columns[1]),
    ];
    let det = dot(columns[0], rows[0]);
    if det.abs() < 1e-8 {
        return Err("singular body-shape parent pose".into());
    }
    Ok(rows.map(|row| dot(row, p) / det))
}
/// The link from the fixed ground root to the pelvis. Some clips (BOTH_WALK2)
/// slide the root forward and cancel it in this link, so only its height
/// follows the leg length; scaling the slide would make the body travel.
fn map_root_link(link: [f32; 3], before: [f32; 3], after: [f32; 3]) -> [f32; 3] {
    [
        link[0] + after[0] - before[0],
        link[1] + after[1] - before[1],
        link[2] * after[2] / before[2],
    ]
}
fn map_link(link: [f32; 3], before: [f32; 3], after: [f32; 3]) -> [f32; 3] {
    if before == after {
        return link;
    }
    let old_length = dot(before, before).sqrt();
    let new_length = dot(after, after).sqrt();
    if old_length < 1e-6 {
        return std::array::from_fn(|k| link[k] + after[k] - before[k]);
    }
    if new_length < 1e-6 {
        return [0.; 3];
    }
    let a = before.map(|x| x / old_length);
    let b = after.map(|x| x / new_length);
    let c = dot(a, b).clamp(-1., 1.);
    let axis = cross(a, b);
    let turned = if c < -0.99999 {
        let reference = if a[0].abs() < 0.8 {
            [1., 0., 0.]
        } else {
            [0., 1., 0.]
        };
        let perpendicular = normalize(cross(a, reference));
        std::array::from_fn(|k| 2. * perpendicular[k] * dot(perpendicular, link) - link[k])
    } else {
        let first = cross(axis, link);
        let second = cross(axis, first);
        std::array::from_fn(|k| link[k] + first[k] + second[k] / (1. + c))
    };
    turned.map(|x| x * new_length / old_length)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| a[k] * b[k]).sum()
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 1e-12 {
        v.map(|x| x / length)
    } else {
        [0.0; 3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn root_link_scales_height_but_not_forward_travel() {
        let mapped = map_root_link([-2.0, -42.5, 32.0], [0.0, 0.4, 36.0], [0.0, 0.4, 45.0]);
        assert_eq!(mapped, [-2.0, -42.5, 40.0]);
    }

    #[test]
    fn nonfinite_controls_reset_and_fingerprint_is_stable() {
        let p = BodyShapeParams { muscle: f32::NAN, weight: f32::INFINITY, height: -2.0, age: f32::NAN, ..Default::default() }.clamped();
        assert_eq!(p, BodyShapeParams { height: 0.0, ..Default::default() });
        assert_eq!(model_fingerprint(b"hello"), 0xa430d84680aabd0b);
    }

    #[test]
    fn head_scale_stays_adult() {
        let scale = |head, height, age| BodyShapeParams { head, height, age, ..Default::default() }.head_scale();
        assert_eq!(scale(0.5, 0.5, 0.5), 1.0);
        assert!((scale(1.0, 0.5, 0.5) - 1.15).abs() < 1e-6);
        assert!((scale(0.0, 0.0, 0.5) - 0.85).abs() < 1e-6);
        assert_eq!(scale(1.0, 0.0, 0.5), 1.0);
        assert_eq!(scale(1.0, 1.0, 0.4), 1.0);
    }

    #[test]
    fn proportion_binding_scales_animation_translation_and_quantized_rotations() {
        let gla = crate::skeleton::humanoid_reference(crate::skeleton::HumanoidRig::Jka53);
        let original: Vec<[f32; 3]> = gla
            .skeleton
            .iter()
            .map(|b| std::array::from_fn(|k| b.base_pose[k][3]))
            .collect();
        let shaped: Vec<_> = original.iter().map(|p| p.map(|x| x * 0.7)).collect();
        let mut pose =
            vec![[[1.0004, 0., 0., 0.], [0., 0.9997, 0., 0.], [0., 0., 1., 0.]]; original.len()];
        // Animated link translations differ from the rest links. Keeping
        // adult translation residuals used to elongate children's necks.
        for (i, m) in pose.iter_mut().enumerate() {
            for k in 0..3 {
                m[k][3] = original[i][k] * 0.13 + (i % 3) as f32 * 0.1;
            }
        }
        let binding = BodyShapeBinding::new(&gla, None, &shaped, 1.0).unwrap();
        let output = binding.retarget(&gla, &pose).unwrap();
        for j in 0..original.len() {
            if let Some(p) = crate::skeleton::anatomical_parent(&gla.skeleton, j) {
                let old = sub(
                    transform(&pose[j], original[j]),
                    transform(&pose[p], original[p]),
                );
                let new = sub(
                    transform(&output[j], shaped[j]),
                    transform(&output[p], shaped[p]),
                );
                assert!(
                    (dot(new, new).sqrt() - 0.7 * dot(old, old).sqrt()).abs() < 2e-5,
                    "bone {j}"
                );
            }
        }
        let unchanged = BodyShapeBinding::new(&gla, None, &original, 1.0).unwrap();
        assert_eq!(unchanged.retarget(&gla, &pose).unwrap(), pose);
    }
}
