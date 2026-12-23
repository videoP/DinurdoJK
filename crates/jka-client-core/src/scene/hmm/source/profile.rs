//! Fits a periodic cross section to relief that runs straight along a texture axis.

use super::{Heightfield, Point, SourceMesh, SourceVertex, valid_cache};

pub(super) fn generate(
    field: &Heightfield,
    max_error: f32,
    max_triangles: i32,
) -> Option<SourceMesh> {
    if field.values.len() > 1024 * 1024 || max_triangles < 8 || max_error <= 0.0 {
        return None;
    }
    [0, 1]
        .into_iter()
        .find_map(|axis| fit_axis(field, axis, max_error, max_triangles as usize))
}

fn fit_axis(field: &Heightfield, axis: usize, max_error: f32, budget: usize) -> Option<SourceMesh> {
    let extent = [field.width as usize, field.height as usize];
    let (across, along) = (extent[axis], extent[1 - axis]);
    if across < 8 || along < 32 {
        return None;
    }
    let point = |i: usize, j: usize| -> Point {
        if axis == 0 {
            [i as i32, j as i32]
        } else {
            [j as i32, i as i32]
        }
    };
    let mut line = Vec::with_capacity(along);
    let mut profile = Vec::with_capacity(across + 1);
    for i in 0..across {
        line.clear();
        line.extend((0..along).map(|j| field.at(point(i, j))));
        let middle = line.len() / 2;
        let (lower, median, _) = line.select_nth_unstable_by(middle, f32::total_cmp);
        let height = if along % 2 == 0 {
            (*median + lower.iter().copied().max_by(f32::total_cmp)?) * 0.5
        } else {
            *median
        };
        profile.push(height);
    }
    let mut sorted = profile.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let contrast = sorted[(across - 1) * 95 / 100] - sorted[(across - 1) * 5 / 100];
    if contrast < 12.0 / 255.0 {
        return None;
    }
    profile.push(profile[0]);

    // Fit linear spans across the ribs. Sampling along their length is only
    // used to establish that this really is the same profile along the tile.
    let tolerance = (max_error * 0.2).min(8.0 / 255.0);
    let mut knots = vec![0, across];
    let mut intervals = vec![(0, across)];
    while let Some((lo, hi)) = intervals.pop() {
        let fit =
            |i| profile[lo] + (profile[hi] - profile[lo]) * ((i - lo) as f32 / (hi - lo) as f32);
        if let Some((i, _)) = (lo + 1..hi)
            .map(|i| (i, (profile[i] - fit(i)).abs()))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, error)| *error > tolerance)
        {
            knots.push(i);
            if (knots.len() - 1) * 2 > budget {
                return None;
            }
            intervals.extend([(lo, i), (i, hi)]);
        }
    }
    if knots.len() < 4 {
        return None;
    }
    knots.sort_unstable();

    // Every quarter of the tile must agree with the fitted cross section.
    // Count texture wear as an outlier, but keep surfaces with real relief
    // along the run on the two-dimensional meshing path.
    let limit = (contrast * 0.4).min(0.12);
    let mut outliers = [0; 4];
    let mut max_residual = 0.0_f32;
    for k in knots.windows(2) {
        let (lo, hi) = (k[0], k[1]);
        for i in lo..hi {
            let height =
                profile[lo] + (profile[hi] - profile[lo]) * ((i - lo) as f32 / (hi - lo) as f32);
            for j in 0..along {
                let error = (field.at(point(i, j)) - height).abs();
                max_residual = max_residual.max(error);
                outliers[j * 4 / along] += usize::from(error > limit);
            }
        }
    }
    if outliers.into_iter().enumerate().any(|(band, count)| {
        let lines = ((band + 1) * along).div_ceil(4) - (band * along).div_ceil(4);
        count * 10 > across * lines
    }) {
        return None;
    }

    let mut mesh = SourceMesh {
        remaining_error: max_residual,
        ..Default::default()
    };
    for &i in &knots {
        for j in [0, along] {
            let mut vertex = SourceVertex {
                height: profile[i],
                ..Default::default()
            };
            vertex.set_sample(point(i, j), field.width, field.height);
            mesh.vertices.push(vertex);
        }
    }
    for i in 0..(knots.len() - 1) as u32 {
        let a = i * 2;
        let corners = if axis == 0 {
            [a, a + 1, a + 3, a + 2]
        } else {
            [a, a + 2, a + 3, a + 1]
        };
        let [a, b, c, d] = corners;
        mesh.indices.extend([a, b, c, a, c, d]);
    }
    valid_cache(&mut mesh, field.width, field.height, true).then_some(mesh)
}
