//! Structural reconstruction ported from the relief lab's `feature-mesher.js`.
//! Work in 0–255 height units until the mesh enters the renderer.

#[path = "structural_contours.rs"]
pub mod contours;

use super::super::algorithm::HmmAlgorithm;
use super::{Heightfield, Point, SourceMesh, SourceVertex, StopReason, valid_topology, wrap};
use std::collections::BTreeMap;

// A binary grid keeps both sides of a repeat bit-identical, including after
// save/load and when adding a repeat to UVs during clipping.
const PERIOD: i32 = 1 << 22;

#[derive(Clone, Copy)]
pub(super) struct Tile {
    extent: Point,
    offset: Point,
}

impl Tile {
    pub(super) fn new(width: i32, height: i32) -> Self {
        let extent = [width, height];
        let offset = extent.map(|size| (0.5 * f64::from(PERIOD) / f64::from(size)).round() as i32);
        Self { extent, offset }
    }

    fn point(self, xy: [f64; 2]) -> Point {
        std::array::from_fn(|i| {
            (xy[i] * f64::from(PERIOD) / f64::from(self.extent[i])).round() as i32
        })
    }

    fn texel(self, p: Point) -> [f64; 2] {
        std::array::from_fn(|i| f64::from(p[i]) * f64::from(self.extent[i]) / f64::from(PERIOD))
    }

    fn vertex(self, p: Point, z: f64) -> SourceVertex {
        let uv = std::array::from_fn(|i| (p[i] + self.offset[i]) as f32 / PERIOD as f32);
        SourceVertex {
            uv,
            height: (z / 255.0) as f32,
            ..Default::default()
        }
    }

    fn from_uv(self, uv: [f32; 2]) -> Option<Point> {
        let mut point = [0; 2];
        for i in 0..2 {
            let scaled = uv[i] * PERIOD as f32;
            if !scaled.is_finite() || scaled.fract() != 0.0 {
                return None;
            }
            let p = (scaled as i32).checked_sub(self.offset[i])?;
            if !(0..=PERIOD).contains(&p) {
                return None;
            }
            point[i] = p;
        }
        Some(point)
    }

    pub(super) fn validate(self, mesh: &mut SourceMesh) -> bool {
        let mut points = Vec::with_capacity(mesh.vertices.len());
        let mut heights = BTreeMap::new();
        mesh.min_height = 1.0;
        mesh.max_height = 0.0;
        for vertex in &mut mesh.vertices {
            let Some(p) = self.from_uv(vertex.uv) else {
                return false;
            };
            if !(0.0..=1.0).contains(&vertex.height) {
                return false;
            }
            let key = p.map(|axis| axis % PERIOD);
            if *heights.entry(key).or_insert(vertex.height) != vertex.height {
                return false;
            }
            vertex.repeat = vertex.uv.map(f32::floor);
            vertex.phase = std::array::from_fn(|i| vertex.uv[i] - vertex.repeat[i]);
            mesh.min_height = mesh.min_height.min(vertex.height);
            mesh.max_height = mesh.max_height.max(vertex.height);
            points.push(p);
        }
        valid_topology(&mesh.indices, &points, PERIOD, PERIOD, true, heights.len())
    }
}

struct Extrusion {
    axis: usize,
    profile: Vec<f64>,
    range: f64,
    score: f64,
}

struct Structure {
    data: Vec<f64>,
    width: usize,
    height: usize,
    extrusion: Option<Extrusion>,
    noise: f64,
    mean: f64,
    flat_noise: bool,
}

fn quantile(data: &[f64], q: f64) -> f64 {
    let mut histogram = [0; 256];
    for z in data {
        histogram[z.round().clamp(0.0, 255.0) as usize] += 1;
    }
    let mut rank = q * (data.len() - 1) as f64;
    for (i, count) in histogram.into_iter().enumerate() {
        rank -= f64::from(count);
        if rank < 0.0 {
            return i as f64;
        }
    }
    255.0
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    (values[(values.len() - 1) / 2] + values[values.len() / 2]) * 0.5
}

fn block_deviation(
    across: usize,
    along: usize,
    block: usize,
    delta: impl Fn(usize, usize) -> f64,
) -> f64 {
    let mut maximum = 0.0_f64;
    for j in (0..along).step_by(block) {
        for i in (0..across).step_by(block) {
            let end_i = (i + block).min(across);
            let end_j = (j + block).min(along);
            let mut sum = 0.0;
            for v in j..end_j {
                for u in i..end_i {
                    sum += delta(u, v);
                }
            }
            maximum = maximum.max((sum / ((end_i - i) * (end_j - j)) as f64).abs());
        }
    }
    maximum
}

impl Structure {
    fn from_field(field: &Heightfield) -> Self {
        let (w, h) = (field.width as usize, field.height as usize);
        let raw = |x, y| f64::from((field.at([x, y]) * 255.0).round());
        let mut med = vec![0.0; w * h];
        let mut window = [0.0; 9];
        for y in 0..h {
            for x in 0..w {
                for (n, z) in window.iter_mut().enumerate() {
                    *z = raw(x as i32 + (n % 3) as i32 - 1, y as i32 + (n / 3) as i32 - 1);
                }
                med[y * w + x] = median(&mut window);
            }
        }
        let mut data = vec![0.0; w * h];
        let weights = [1.0, 2.0, 1.0];
        for y in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for (j, wy) in weights.into_iter().enumerate() {
                    for (i, wx) in weights.into_iter().enumerate() {
                        let v = wrap(y as i32 + j as i32 - 1, field.height) as usize;
                        let u = wrap(x as i32 + i as i32 - 1, field.width) as usize;
                        sum += med[v * w + u] * wx * wy;
                    }
                }
                data[y * w + x] = sum / 16.0;
            }
        }
        let block = ((w.min(h) as f64 / 32.0).round() as usize).max(4);
        let extrusion = [0, 1]
            .into_iter()
            .filter_map(|axis| {
                let (across, along) = if axis == 0 { (w, h) } else { (h, w) };
                if across < 8 || along < 16 {
                    return None;
                }
                let sample = |i, j| data[if axis == 0 { j * w + i } else { i * w + j }];
                let mut column = vec![0.0; along];
                let profile = (0..across)
                    .map(|i| {
                        for (j, value) in column.iter_mut().enumerate() {
                            *value = sample(i, j);
                        }
                        median(&mut column)
                    })
                    .collect::<Vec<_>>();
                let range = quantile(&profile, 0.97) - quantile(&profile, 0.03);
                if range < 8.0 {
                    return None;
                }
                let mut errors = [0.0; 4];
                let mut count = [0; 4];
                let mut outliers = [0; 4];
                for j in 0..along {
                    let band = j * 4 / along;
                    for (i, &fit) in profile.iter().enumerate() {
                        let delta = (sample(i, j) - fit).abs();
                        errors[band] += delta.min(range).powi(2);
                        count[band] += 1;
                        outliers[band] += usize::from(delta > range * 0.35);
                    }
                }
                let score = (0..4)
                    .map(|i| (errors[i] / f64::from(count[i])).sqrt() / range)
                    .fold(0.0, f64::max);
                if score >= 0.23 || (0..4).any(|i| outliers[i] * 10 >= count[i] as usize) {
                    return None;
                }
                let local = block_deviation(across, along, block, |i, j| sample(i, j) - profile[i]);
                (local < range * 0.35).then_some(Extrusion {
                    axis,
                    profile,
                    range,
                    score,
                })
            })
            .min_by(|a, b| a.score.total_cmp(&b.score));
        let length = data.len() as f64;
        let mean = data.iter().sum::<f64>() / length;
        let noise = (data
            .iter()
            .enumerate()
            .map(|(i, &z)| (z - raw((i % w) as i32, (i / w) as i32)).powi(2))
            .sum::<f64>()
            / length)
            .sqrt();
        let signal = (data.iter().map(|z| (z - mean).powi(2)).sum::<f64>() / length).sqrt();
        let flat_noise = noise > 2.0
            && signal < noise * 0.65
            && block_deviation(w, h, block, |x, y| data[y * w + x] - mean) < noise * 1.25;
        Self {
            data,
            width: w,
            height: h,
            extrusion,
            noise,
            mean,
            flat_noise,
        }
    }

    fn limits(&self) -> (f64, f64, bool) {
        let low = quantile(&self.data, 0.001);
        let high = quantile(&self.data, 0.999);
        let margin = (high - low) * 0.04;
        let flat = self
            .data
            .iter()
            .filter(|&&z| (z - low).abs() < margin || (z - high).abs() < margin)
            .count();
        (low, high, flat as f64 / self.data.len() as f64 > 0.55)
    }
}

#[derive(Clone, Copy)]
struct Error {
    raw_max: f64,
    rms: f64,
    maximum: f64,
    p95: f64,
}

fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn measure(
    field: &Heightfield,
    structure: &Structure,
    mesh: &SourceMesh,
    tile: Option<Tile>,
) -> Option<Error> {
    let (w, h) = (structure.width, structure.height);
    let mut raster = vec![f32::NAN; w * h];
    let mut points = Vec::with_capacity(mesh.vertices.len());
    for vertex in &mesh.vertices {
        points.push(if let Some(tile) = tile {
            tile.texel(tile.from_uv(vertex.uv)?)
        } else {
            [
                (vertex.uv[0] * field.width as f32).floor() as f64,
                (vertex.uv[1] * field.height as f32).floor() as f64,
            ]
        });
    }
    // Filtered upstream triangles can cross the tile boundary. Translate the
    // neighboring repeats before measuring samples in the base period.
    let repeats = if tile.is_some() { 0..=0 } else { -1..=1 };
    for tri in mesh.indices.chunks_exact(3) {
        let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        let z = ids.map(|i| f64::from(mesh.vertices[i].height) * 255.0);
        for dy in repeats.clone() {
            for dx in repeats.clone() {
                let [a, b, c] = ids.map(|i| {
                    [
                        points[i][0] + dx as f64 * w as f64,
                        points[i][1] + dy as f64 * h as f64,
                    ]
                });
                let area = cross(a, b, c);
                if area.abs() < 1e-12 {
                    continue;
                }
                let epsilon = 1e-7;
                let ymin = (a[1].min(b[1]).min(c[1]) - epsilon).ceil().max(0.0) as i32;
                let ymax = (a[1].max(b[1]).max(c[1]) + epsilon)
                    .floor()
                    .min((h - 1) as f64) as i32;
                let left = a[0].min(b[0]).min(c[0]);
                let right = a[0].max(b[0]).max(c[0]);
                for y in ymin..=ymax {
                    let (mut lo, mut hi) = (left, right);
                    for (p, q) in [(a, b), (b, c), (c, a)] {
                        if p[1] == q[1] {
                            continue;
                        }
                        let x = p[0] + (f64::from(y) - p[1]) * (q[0] - p[0]) / (q[1] - p[1]);
                        if (q[1] > p[1]) == (area > 0.0) {
                            hi = hi.min(x);
                        } else {
                            lo = lo.max(x);
                        }
                    }
                    let xmin = (lo - epsilon).ceil().max(0.0) as i32;
                    let xmax = (hi + epsilon).floor().min((w - 1) as f64) as i32;
                    for x in xmin..=xmax {
                        let p = [f64::from(x), f64::from(y)];
                        let u = cross(b, c, p) / area;
                        let v = cross(c, a, p) / area;
                        raster[y as usize * w + x as usize] =
                            (u * (z[0] - z[2]) + v * (z[1] - z[2]) + z[2]) as f32;
                    }
                }
            }
        }
    }
    let (mut raw_max, mut maximum, mut squared) = (0.0_f64, 0.0_f64, 0.0);
    let mut histogram = [0; 256];
    for (i, value) in raster.into_iter().enumerate() {
        if !value.is_finite() {
            return None;
        }
        let raw = f64::from((field.values[i] * 255.0).round());
        raw_max = raw_max.max((f64::from(value) - raw).abs());
        let delta = (f64::from(value) - structure.data[i]).abs();
        maximum = maximum.max(delta);
        squared += delta * delta;
        histogram[(delta.ceil() as usize).min(255)] += 1;
    }
    let mut rank = (w * h) as f64 * 0.95;
    let mut p95 = 0.0;
    for (i, count) in histogram.into_iter().enumerate() {
        rank -= f64::from(count);
        if rank <= 0.0 {
            p95 = i as f64;
            break;
        }
    }
    Some(Error {
        raw_max,
        rms: (squared / (w * h) as f64).sqrt(),
        maximum,
        p95,
    })
}

fn fit_profile(profile: &[f64], target: f64, max_segments: usize) -> Vec<usize> {
    let mut knots = vec![0, profile.len() - 1];
    while knots.len() <= max_segments {
        let mut worst = target;
        let mut next = None;
        for (j, span) in knots.windows(2).enumerate() {
            let (a, b) = (span[0], span[1]);
            for i in a + 1..b {
                let delta = (profile[i]
                    - profile[a]
                    - (profile[b] - profile[a]) * (i - a) as f64 / (b - a) as f64)
                    .abs();
                if delta > worst {
                    worst = delta;
                    next = Some((j + 1, i));
                }
            }
        }
        let Some((slot, knot)) = next else {
            break;
        };
        knots.insert(slot, knot);
    }
    knots
}

fn strips(
    tile: Tile,
    axis: usize,
    cross_section: impl Iterator<Item = (f64, f64)>,
) -> Option<SourceMesh> {
    let mut mesh = SourceMesh::default();
    let cross_section = cross_section.collect::<Vec<_>>();
    for j in [0.0, f64::from(tile.extent[1 - axis])] {
        for &(i, z) in &cross_section {
            let xy = if axis == 0 { [i, j] } else { [j, i] };
            mesh.vertices.push(tile.vertex(tile.point(xy), z));
        }
    }
    let n = cross_section.len() as u32;
    for a in 0..n - 1 {
        let (b, c, d) = (a + 1, n + a + 1, n + a);
        // Source triangles wind clockwise in UV.
        if axis == 0 {
            mesh.indices.extend([a, c, b, a, d, c]);
        } else {
            mesh.indices.extend([a, b, c, a, c, d]);
        }
    }
    tile.validate(&mut mesh).then_some(mesh)
}

fn extrusion_mesh(
    tile: Tile,
    model: &Extrusion,
    tolerance: f64,
    budget: usize,
) -> Option<SourceMesh> {
    let mut profile = model.profile.clone();
    profile.push(profile[0]);
    let target = (model.range * 0.12).min(tolerance * 0.13).max(1.0);
    let knots = fit_profile(&profile, target, budget / 2);
    strips(
        tile,
        model.axis,
        knots.into_iter().map(|i| (i as f64, profile[i])),
    )
}

fn repeated_mesh(
    tile: Tile,
    model: &Extrusion,
    tolerance: f64,
    budget: usize,
    aggressive: bool,
) -> Option<SourceMesh> {
    let profile = &model.profile;
    let n = profile.len();
    let sample = |x: f64| {
        let i = x.floor() as usize;
        let t = x.fract();
        profile[i % n] * (1.0 - t) + profile[(i + 1) % n] * t
    };
    let mut candidates = Vec::new();
    for count in 2..=(n / 8).min(64) {
        let period = n as f64 / count as f64;
        let m = period.ceil() as usize;
        let mut values = vec![0.0; count];
        let mut template = (0..m)
            .map(|i| {
                for (k, z) in values.iter_mut().enumerate() {
                    *z = sample((k as f64 + i as f64 / m as f64) * period);
                }
                median(&mut values)
            })
            .collect::<Vec<_>>();
        template.push(template[0]);
        let (mut sum, mut maximum) = (0.0, 0.0_f64);
        for (x, &height) in profile.iter().enumerate() {
            let t = (x as f64 / period * m as f64) % m as f64;
            let i = t.floor() as usize;
            let delta = height - template[i] * (1.0 - t.fract()) - template[i + 1] * t.fract();
            sum += delta * delta;
            maximum = maximum.max(delta.abs());
        }
        let rms = (sum / n as f64).sqrt();
        if rms <= model.range * if aggressive { 0.16 } else { 0.12 }
            && maximum <= model.range * if aggressive { 0.68 } else { 0.60 }
        {
            candidates.push((count, period, template, rms));
        }
    }
    let best = candidates
        .iter()
        .map(|&(_, _, _, rms)| rms)
        .min_by(f64::total_cmp)?;
    let threshold = best + model.range * if aggressive { 0.10 } else { 0.065 };
    let (count, period, template, _) = candidates.into_iter().rfind(|c| c.3 <= threshold)?;
    if 2 * count > budget {
        return None;
    }
    let ratio = if aggressive { 0.19 } else { 0.13 };
    let target = (model.range * ratio).min(tolerance * ratio).max(1.0);
    let knots = fit_profile(&template, target, budget / (2 * count));
    let segments = knots.len() - 1;
    let cross_section = (0..count)
        .flat_map(|k| knots[..segments].iter().map(move |&i| (k, i)))
        .map(|(k, i)| {
            (
                period * (k as f64 + i as f64 / (template.len() - 1) as f64),
                template[i],
            )
        })
        .chain(std::iter::once((n as f64, template[0])));
    strips(tile, model.axis, cross_section)
}

struct Candidate {
    mesh: SourceMesh,
    error: Error,
    score: f64,
}

impl Candidate {
    fn new(
        mut mesh: SourceMesh,
        field: &Heightfield,
        structure: &Structure,
        tile: Tile,
        desired: f64,
        cost: f64,
    ) -> Option<Self> {
        let error = measure(field, structure, &mesh, Some(tile))?;
        mesh.remaining_error = (error.raw_max / 255.0).min(1.0) as f32;
        let score = error.rms / desired + (mesh.indices.len() / 3) as f64 / cost;
        Some(Self { mesh, error, score })
    }

    fn keep_best(self, best: &mut Option<Self>) {
        if best.as_ref().is_none_or(|other| self.score < other.score) {
            *best = Some(self);
        }
    }
}

fn feature_aligned(
    field: &Heightfield,
    structure: &Structure,
    tile: Tile,
    tolerance: f64,
    budget: usize,
) -> Option<(StopReason, SourceMesh)> {
    if structure.flat_noise || structure.extrusion.is_some() {
        let mesh = if structure.flat_noise {
            strips(
                tile,
                0,
                [
                    (0.0, structure.mean),
                    (f64::from(field.width), structure.mean),
                ]
                .into_iter(),
            )
        } else {
            extrusion_mesh(tile, structure.extrusion.as_ref()?, tolerance, budget)
        };
        if let Some(candidate) =
            mesh.and_then(|mesh| Candidate::new(mesh, field, structure, tile, 1.0, 1.0))
        {
            return Some((StopReason::FeatureAligned, candidate.mesh));
        }
    }
    let (low, high, plateau) = structure.limits();
    let range = high - low;
    if range >= 2.0 {
        let limit = ((range / (tolerance * 0.35).max(1.0)).ceil() as usize).clamp(3, 25);
        let desired = (range * 0.045).min(tolerance * 0.11).max(1.2);
        let mut levels = vec![2, 3, 4, 6, 9, 13, 19, limit];
        levels.sort_unstable();
        levels.dedup();
        let mut best = None;
        for levels in levels
            .into_iter()
            .filter(|&n| n <= limit && (plateau || n >= 3))
        {
            let Some(paths) = contours::extract(
                structure,
                low,
                high,
                levels,
                plateau,
                if plateau { 0.10 } else { 0.025 },
            ) else {
                continue;
            };
            let mesh = [1.5, 1.0, 0.7, 0.4, 0.2, 0.08, 0.0]
                .into_iter()
                .find_map(|epsilon| {
                    contours::triangulate(tile, structure, &paths, epsilon, budget)
                });
            let Some(candidate) = mesh.and_then(|mesh| {
                Candidate::new(
                    mesh,
                    field,
                    structure,
                    tile,
                    desired,
                    (budget as f64 * 0.25).max(200.0),
                )
            }) else {
                continue;
            };
            let error = candidate.error;
            if error.rms <= desired
                && error.p95 <= (range * 0.10).max(tolerance * 0.22).max(3.0)
                && error.maximum <= (range * 0.48).max(tolerance * 0.65).max(9.0)
            {
                return Some((StopReason::FeatureAligned, candidate.mesh));
            }
            candidate.keep_best(&mut best);
        }
        if let Some(candidate) =
            best.filter(|c| c.error.rms <= (range * 0.10).max(tolerance * 0.18).max(2.0))
        {
            return Some((StopReason::FeatureAligned, candidate.mesh));
        }
    }
    let values = structure
        .data
        .iter()
        .map(|z| z.round() as f32 / 255.0)
        .collect();
    let filtered = Heightfield {
        width: field.width,
        height: field.height,
        values,
    };
    let error = (tolerance * 0.4)
        .min((range * 0.10).max(2.0))
        .max(structure.noise * 0.55)
        .max(1.0);
    let (_, mut mesh) =
        super::generate_source(&filtered, (error / 255.0) as f32, budget as i32, None);
    let quality = measure(field, structure, &mesh, None)?;
    mesh.remaining_error = (quality.raw_max / 255.0).min(1.0) as f32;
    Some((StopReason::StructuralAdaptive, mesh))
}

pub(super) fn generate(
    field: &Heightfield,
    algorithm: HmmAlgorithm,
    error: f32,
    budget: i32,
) -> Option<(StopReason, SourceMesh)> {
    if field.width < 2 || field.height < 2 || field.values.len() > 1024 * 1024 || budget < 2 {
        return None;
    }
    let tolerance = f64::from(error) * 255.0;
    let budget = budget as usize;
    let tile = Tile::new(field.width, field.height);
    let structure = Structure::from_field(field);
    let baseline = || feature_aligned(field, &structure, tile, tolerance, budget);
    if algorithm == HmmAlgorithm::FeatureAligned || structure.flat_noise {
        return baseline();
    }
    let aggressive = algorithm == HmmAlgorithm::PrimitivePrior;
    let stopped = if aggressive {
        StopReason::PrimitivePrior
    } else {
        StopReason::RegularizedShapes
    };
    if let Some(model) = &structure.extrusion {
        let base = baseline()?;
        let repeated = repeated_mesh(tile, model, tolerance, budget, aggressive)
            .filter(|mesh| mesh.indices.len() <= base.1.indices.len())
            .and_then(|mesh| Candidate::new(mesh, field, &structure, tile, 1.0, 1.0))
            .and_then(|candidate| {
                let reference = measure(field, &structure, &base.1, Some(tile))?;
                (candidate.error.rms <= reference.rms * if aggressive { 1.4 } else { 1.15 })
                    .then_some(candidate)
            });
        if let Some(candidate) = repeated {
            return Some((stopped, candidate.mesh));
        }
        return Some(base);
    }
    let (low, high, plateau) = structure.limits();
    let range = high - low;
    if range < 2.0 {
        return baseline();
    }
    let desired = (range * 0.05).min(tolerance * 0.13).max(1.2);
    let (levels, widths): (_, &[_]) = if aggressive && plateau {
        ([2, 3, 4], &[3.5, 2.5, 1.5, 0.8])
    } else if aggressive {
        ([3, 4, 6], &[3.5, 2.5, 1.5, 0.8])
    } else {
        ([3, 4, 6], &[2.0, 1.25, 0.7])
    };
    let margin = if !plateau {
        0.025
    } else if aggressive {
        0.14
    } else {
        0.10
    };
    let mut best = None;
    for levels in levels {
        let Some(paths) = contours::extract(&structure, low, high, levels, plateau, margin) else {
            continue;
        };
        for &epsilon in widths {
            let regularized = contours::regularize(&paths, &structure, epsilon);
            let Some(mesh) = contours::triangulate(tile, &structure, &regularized, 0.0, budget)
            else {
                continue;
            };
            let Some(candidate) = Candidate::new(
                mesh,
                field,
                &structure,
                tile,
                desired,
                if aggressive { 180.0 } else { 450.0 },
            ) else {
                continue;
            };
            let error = candidate.error;
            candidate.keep_best(&mut best);
            if error.rms <= desired * if aggressive { 1.65 } else { 1.1 }
                && error.p95 <= (range * 0.13).max(4.0)
                && error.maximum <= (range * 0.55).max(tolerance * 0.65).max(12.0)
            {
                break;
            }
        }
    }
    if let Some(candidate) = best.filter(|c| {
        c.error.rms
            <= (range * if aggressive { 0.13 } else { 0.085 })
                .max(tolerance * 0.19)
                .max(2.0)
    }) {
        if candidate.error.maximum <= range * 0.32 {
            return Some((stopped, candidate.mesh));
        }
        let reference = baseline()?;
        let layout = reference.0.fractional().then_some(tile);
        if measure(field, &structure, &reference.1, layout).is_some_and(|error| {
            candidate.error.maximum
                <= (error.maximum * 1.35)
                    .max(error.maximum + range * if aggressive { 0.20 } else { 0.13 })
        }) {
            return Some((stopped, candidate.mesh));
        }
        return Some(reference);
    }
    baseline()
}
