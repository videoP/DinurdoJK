//! Lightmap luxels whose sample point the player can never see: a floor polygon runs on
//! under the wall or step that stands on it, and so do its luxels. Traced from in there
//! they are black, or lit through the back of a one-sided wall, and bilinear filtering
//! draws that as a jagged strip along the visible edge. Such a luxel takes the sample
//! point of the nearest exposed luxel beside it instead.
use crate::renderer::{static_ao::bvh::StaticAoBvh, StaticAoTexelSample, Vec3};
use rayon::prelude::*;

/// An exposed luxel this close replaces the sample. Bilinear filtering reads no further.
const NEAR: i32 = 2;
/// Luxels deeper inside lose their sample: a shadow edge found in there would be softened
/// out into the visible floor.
const DEEP: f32 = 8.0;

/// New sample points: page, luxel and position, None for no sample.
pub(in crate::renderer) type Moves = Vec<(u32, u32, Option<[f32; 3]>)>;

pub(in crate::renderer) fn apply(pages: &mut [Vec<Option<StaticAoTexelSample>>], moves: &Moves) {
    for &(page, i, position) in moves {
        let sample = &mut pages[page as usize][i as usize];
        match position {
            Some(position) => if let Some(sample) = sample { sample.position = position; },
            None => *sample = None,
        }
    }
}

/// `outward` holds each triangle's visible side, zero where it has none (two-sided or
/// not solid). `solid_at` is false where a ray passes through a cutout.
pub(in crate::renderer) fn find(
    page: u32, samples: &[Option<StaticAoTexelSample>], width: usize, solid: &StaticAoBvh,
    outward: &[[f32; 3]], solid_at: impl Fn(usize, [f32; 3]) -> bool + Sync,
) -> Moves {
    if width == 0 || outward.len() != solid.triangles.len() { return Vec::new(); }
    let height = samples.len() / width;
    let beside = |i: usize, dx: i32, dy: i32| {
        let (x, y) = ((i % width) as i32 + dx, (i / width) as i32 + dy);
        (x >= 0 && y >= 0 && x < width as i32 && y < height as i32)
            .then(|| y as usize * width + x as usize)
    };
    // For each buried luxel the way out, a luxel's size, and whether it is walled in.
    let exits: Vec<Option<(Vec3, f32, bool)>> = samples.par_iter().enumerate().map(|(i, sample)| {
        let sample = sample.as_ref()?;
        let position = Vec3::from_array(sample.position);
        let normal = Vec3::from_array(sample.normal);
        let pitch = [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter()
            .filter_map(|(dx, dy)| samples[beside(i, dx, dy)?].as_ref())
            .filter(|other| Vec3::from_array(other.normal).dot(normal) > 0.9)
            .map(|other| Vec3::from_array(other.position).distance(position))
            .filter(|&distance| distance > 0.01)
            .fold(32.0f32, f32::min);
        let tangent = normal.cross(if normal.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize_or_zero();
        let bitangent = normal.cross(tangent);
        let origin = position + normal * 0.5;
        let (mut behind, mut before) = (0, 0);
        let mut exit: Option<(Vec3, f32)> = None;
        for k in 0..8 {
            let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let direction = tangent * cos + bitangent * sin;
            let Some((distance, triangle, _)) = solid.trace_hit_filtered(
                origin, direction, pitch * DEEP, |triangle, at| solid_at(triangle, at)) else { continue; };
            if Vec3::from_array(outward[triangle]).dot(direction) > 0.01 {
                behind += 1;
                if exit.is_none_or(|(_, nearest)| distance < nearest) {
                    exit = Some((position + direction * distance, distance));
                }
            } else {
                before += 1;
            }
        }
        let (exit, distance) = exit?;
        let walled = behind >= 3 && before == 0;
        (walled || distance < pitch * (NEAR as f32 + 0.5)).then_some((exit, pitch, walled))
    }).collect();
    exits.par_iter().enumerate().filter_map(|(i, exit)| {
        let (exit, pitch, walled) = (*exit)?;
        let normal = Vec3::from_array(samples[i].as_ref()?.normal);
        let exposed = (-NEAR..=NEAR).flat_map(|dy| (-NEAR..=NEAR).map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| {
                let n = beside(i, dx, dy)?;
                let other = samples[n].as_ref().filter(|_| exits[n].is_none())?;
                let distance = Vec3::from_array(other.position).distance(exit);
                // Another surface may be the neighbour in the atlas.
                (distance < 3.0 * pitch && Vec3::from_array(other.normal).dot(normal) > 0.5)
                    .then_some((other.position, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(position, _)| position);
        (exposed.is_some() || walled).then_some((page, i as u32, exposed))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::StaticAoRenderTriangle;

    #[test]
    fn luxels_under_a_step_use_the_floor_in_front_of_it() {
        // The step's side stands at x = 44 and faces the floor in front of it.
        let side = |outward: f32| {
            let triangle = StaticAoRenderTriangle { positions: [[44., -9., -900.], [44., -9., 900.], [44., 900., 0.]] };
            (StaticAoBvh::build(vec![triangle].into()).unwrap(), [[outward, 0., 0.]])
        };
        let mut pages = vec![(0..64).map(|i| Some(StaticAoTexelSample {
            patch_group: 0, position: [(i % 8) as f32 * 16. + 8., 0., (i / 8) as f32 * 16. + 8.], normal: [0., 1., 0.],
        })).collect::<Vec<_>>()];
        // Two-sided surfaces have no inside.
        let (solid, outward) = side(0.);
        assert!(find(0, &pages[0], 8, &solid, &outward, |_, _| true).is_empty());
        let (solid, outward) = side(-1.);
        let moves = find(0, &pages[0], 8, &solid, &outward, |_, _| true);
        apply(&mut pages, &moves);
        // 40 is in front of the side, 56 and 72 are just behind it, 104 is deep inside.
        assert_eq!([2, 3, 4, 6].map(|i| pages[0][24 + i].as_ref().map(|s| s.position[0])),
            [Some(40.), Some(40.), Some(40.), None]);
    }
}
