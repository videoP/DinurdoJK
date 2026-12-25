//! Weather snow accumulates only where a wall meets a receiving surface.
//! Keep the BSP immutable and reuse its material and lightmap on instance 0.
use super::{
    gpu_vertex_key, spawn_snow_shell_job, Arc, DrawClass, GpuVertex, HashMap, SnowChunkBuild,
    SnowShellDraw, StreamResult, Vec2, Vec3, WorldGpu, SNOW_SHELL_CHUNK_SIZE,
};
use crate::renderer::world::programs::snow_ground_receiver;
use crate::scene::hmm::project::CellClipper;
use crate::weather::{cpu_field::value_noise, CpuField};
use std::ops::Range;

type Cell = (i32, i32);
// Maximum width includes the elongated tail in the lee of a wall.
const REACH: f32 = 58.0;
// All divide the 96-unit projection grid. Use one spacing across a map
// so neighbouring cells always share vertices, including at budget fallback.
const SPACINGS: [f32; 4] = [4., 6., 8., 12.];
const MESH_BYTES: usize = 32 * 1024 * 1024;
const PAGE_VERTICES: usize = 8192;
const MAX_REFERENCES: usize = 1 << 20;
const MAX_CHUNK_VERTICES: usize = 12_288;

#[derive(Default)]
struct Bin {
    floors: Vec<(u32, u32)>, // (coarse batch, first vertex)
    walls: Vec<u32>,
}

pub(super) struct Source {
    vertices: Arc<Vec<GpuVertex>>,
    bins: HashMap<Cell, Bin>,
    field: Arc<CpuField>,
    wind: Vec2,
    /// Heat keeps drifts away (`r_snowMelt`).
    melt: bool,
}

impl WorldGpu {
    pub(in crate::renderer) fn prepare_wall_snow(
        &mut self,
        field: Option<&Arc<CpuField>>,
        wind: [f32; 2],
        melt: bool,
    ) {
        let shell = &mut self.snow_shell;
        let Some((field, geometry)) = field.zip(self.static_ao_source.as_ref()) else {
            if shell.drawing_walls() {
                shell.reset_stream();
            }
            return;
        };
        if shell
            .wall_field
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, field))
            && shell.wall_wind == wind
            && shell.wall_melt == melt
        {
            return;
        }

        shell.reset_stream();
        shell.wall_field = Some(Arc::clone(field));
        shell.wall_wind = wind;
        shell.wall_melt = melt;
        let results = shell.results_tx.clone();
        let mut source = Source {
            vertices: Arc::clone(&geometry.vertices),
            bins: HashMap::new(),
            field: Arc::clone(field),
            // Accumulate against the prevailing flow. Gusts do not rebuild
            // the map or slide an existing drift across the ground.
            wind: Vec2::from_angle(wind[0].to_radians()) * (wind[1] / (wind[1] + 90.0)),
            melt,
        };
        let mut batches = Vec::new();
        for (id, batch) in self.coarse_batches.iter().enumerate() {
            let s = &batch.source;
            let p = s.pipeline;
            if p.class != DrawClass::Opaque
                || !p.depth_write
                || p.depth_equal
                || p.offset
                || p.auto_sprite
                || p.auto_sprite2
                || p.deform_move
                || p.depth_test_disabled
                || s.force_sight_only
                || s.water_primary
                || batch.is_inline_entity
                || batch.lava_owned
                || batch.slime_owned
                || batch.river_owner.is_some()
                || batch.ocean_owners != 0
                || s.alpha_cutoff > 0.0
            {
                continue;
            }
            batches.push((
                id as u32,
                s.vertices.clone(),
                snow_ground_receiver(self.active_pipeline_variant, batch.fragment_key),
            ));
        }
        spawn_snow_shell_job(move || {
            source.index(batches);
            let mut cells: Vec<_> = source.bins.keys().copied().collect();
            cells.sort_unstable();
            if let Some(pages) = SPACINGS
                .into_iter()
                .find_map(|step| source.mesh(&cells, step))
            {
                for page in pages {
                    if results.send(StreamResult::Chunk(page)).is_err() {
                        return;
                    }
                }
            } else {
                eprintln!("Wall snow exceeds the mesh budget even at the coarsest spacing");
            }
            let _ = results.send(StreamResult::WallsReady);
        });
    }
}

fn xz(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

impl Source {
    fn triangle(&self, index: u32) -> [GpuVertex; 3] {
        std::array::from_fn(|i| self.vertices[index as usize + i])
    }

    fn index(&mut self, batches: Vec<(u32, Range<u32>, bool)>) {
        let mut remaining = MAX_REFERENCES;
        for (batch, range, receiver) in batches {
            if range.end as usize > self.vertices.len() {
                continue;
            }
            for index in (range.start..range.end.saturating_sub(2)).step_by(3) {
                let tri = self.triangle(index);
                let [a, b, c] = tri.map(|v| Vec3::from_array(v.position));
                let n = (b - a).cross(c - a).normalize_or_zero();
                let floor = receiver && n.y.abs() > 0.92 && tri.iter().all(|v| v.normal[1] > 0.85);
                let wall = n.y.abs() < 0.35
                    && n != Vec3::ZERO
                    && a.y.max(b.y).max(c.y) - a.y.min(b.y).min(c.y) >= 6.0;
                if !floor && !wall {
                    continue;
                }
                let pad = Vec2::splat(if wall { REACH + SPACINGS[3] } else { 0.0 });
                let lo = ((xz(a.min(b).min(c)) - pad) / SNOW_SHELL_CHUNK_SIZE)
                    .floor()
                    .as_ivec2();
                let hi = ((xz(a.max(b).max(c)) + pad) / SNOW_SHELL_CHUNK_SIZE)
                    .ceil()
                    .as_ivec2();
                let count =
                    (lo.x.abs_diff(hi.x) as usize).saturating_mul(lo.y.abs_diff(hi.y) as usize);
                if count > remaining {
                    continue;
                }
                remaining -= count;
                for z in lo.y..hi.y {
                    for x in lo.x..hi.x {
                        let bin = self.bins.entry((x, z)).or_default();
                        if floor {
                            bin.floors.push((batch, index));
                        } else {
                            bin.walls.push(index);
                        }
                    }
                }
            }
        }
        self.bins
            .retain(|_, b| !b.floors.is_empty() && !b.walls.is_empty());
    }

    // Use the first occupied cell as the page key. Weld only identical BSP
    // attributes, so lightmap seams and material boundaries stay intact.
    fn mesh(&self, cells: &[Cell], step: f32) -> Option<Vec<SnowChunkBuild>> {
        let mut pages = Vec::new();
        let mut page = Page::default();
        let mut bytes = 0;
        for &cell in cells {
            let (vertices, draws) = self.tessellate(cell, step)?;
            if vertices.is_empty() {
                continue;
            }
            if page.vertices.is_empty() {
                page.first = cell;
            }
            let before = page.vertices.len();
            for draw in draws {
                page.append(draw, &vertices);
            }
            bytes += (page.vertices.len() - before) * std::mem::size_of::<GpuVertex>()
                + vertices.len() * std::mem::size_of::<u16>();
            if bytes > MESH_BYTES {
                return None;
            }
            if page.vertices.len() >= PAGE_VERTICES {
                pages.push(std::mem::take(&mut page).finish());
            }
        }
        if !page.vertices.is_empty() {
            pages.push(page.finish());
        }
        Some(pages)
    }

    fn tessellate(&self, cell: Cell, step: f32) -> Option<(Vec<GpuVertex>, Vec<SnowShellDraw>)> {
        let bin = &self.bins[&cell];
        let origin = Vec2::new(cell.0 as f32, cell.1 as f32) * SNOW_SHELL_CHUNK_SIZE;
        let end = origin + Vec2::splat(SNOW_SHELL_CHUNK_SIZE);
        let mut clipper = CellClipper::default();
        let mut vertices = Vec::new();
        let mut draws: Vec<SnowShellDraw> = Vec::new();
        let mut contacts = Vec::new();
        let mut drops = Vec::new();
        let mut polygon = Vec::with_capacity(7);
        let mut front = Vec::with_capacity(9);
        let mut back = Vec::with_capacity(9);
        let mut points = Vec::with_capacity(9);
        // Adjacent clipped quads share most samples. Reuse interior lattice
        // points only within this receiver triangle and its wall contacts.
        let stride = (SNOW_SHELL_CHUNK_SIZE / step) as usize + 1;
        let mut samples = vec![None; stride * stride];
        for &(batch, first) in &bin.floors {
            let tri = self.triangle(first);
            let [a, b, c] = tri.map(|v| Vec3::from_array(v.position));
            let plane = (b - a).cross(c - a).normalize();
            let uv = [a, b, c].map(|v| xz(v).to_array());
            contacts.clear();
            drops.clear();
            for &i in &bin.walls {
                let wall = self.triangle(i);
                if let Some(contact) = Contact::intersect(wall, a, plane, 1.) {
                    contacts.push(contact);
                } else if let Some(drop) = Contact::intersect(wall, a, plane, -1.) {
                    drops.push(drop);
                }
            }
            if contacts.is_empty() {
                continue;
            }
            let lo = (xz(a.min(b).min(c)).max(origin) / step).floor().as_ivec2();
            let hi = (xz(a.max(b).max(c)).min(end) / step).ceil().as_ivec2();
            let start = vertices.len();
            samples.fill(None);
            for z in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let min = Vec2::new(x as f32, z as f32) * step;
                    let center = min + Vec2::splat(0.5 * step);
                    if !contacts
                        .iter()
                        .any(|wall| wall.distance(center) < REACH + step)
                    {
                        continue;
                    }
                    polygon.clear();
                    clipper.project(
                        uv,
                        min.to_array(),
                        (min + Vec2::splat(step)).to_array(),
                        |p, w| polygon.push((Vec2::from_array(p), w)),
                    );
                    if polygon.len() < 3 {
                        continue;
                    }
                    // A receiver can run underneath a pillar or a model. Give
                    // its intersection an actual row of vertices instead of
                    // interpolating through the concealed side of a grid cell.
                    let cut = contacts
                        .iter()
                        .filter(|wall| wall.distance(center) <= step * 0.72)
                        .filter(|wall| wall.crosses(&polygon))
                        .min_by(|a, b| a.distance(center).total_cmp(&b.distance(center)));
                    let mut emit = |poly: &[(Vec2, Vec3)]| -> Option<()> {
                        points.clear();
                        for &(p, w) in poly {
                            let y = a.y * w.x + b.y * w.y + c.y * w.z;
                            let evaluate =
                                || profile(p, y, &contacts, &drops, &self.field, self.wind, self.melt);
                            let local = (p - origin) / step;
                            let drift = if local == local.round() {
                                let k = local.y as usize * stride + local.x as usize;
                                *samples[k].get_or_insert_with(evaluate)
                            } else {
                                evaluate()
                            };
                            points.push((p, y, w, drift));
                        }
                        for i in 2..poly.len() {
                            let face = [points[0], points[i - 1], points[i]];
                            if face.iter().all(|v| v.3.height <= 0.01) {
                                continue;
                            }
                            if vertices.len() + 3 > MAX_CHUNK_VERTICES {
                                return None;
                            }
                            for (p, y, w, drift) in face {
                                vertices.push(project(tri, w, p, y, drift));
                            }
                        }
                        Some(())
                    };
                    if let Some(wall) = cut {
                        wall.split(&polygon, &mut front, &mut back);
                        emit(&front)?;
                        emit(&back)?;
                    } else {
                        emit(&polygon)?;
                    }
                }
            }
            if vertices.len() == start {
                continue;
            }
            let id = batch as usize;
            if draws.last().is_none_or(|d| d.coarse_batch_index != id) {
                draws.push(SnowShellDraw {
                    coarse_batch_index: id,
                    vertices: start as u32..start as u32,
                    bounds_min: [f32::INFINITY; 3],
                    bounds_max: [f32::NEG_INFINITY; 3],
                });
            }
            let draw = draws.last_mut().unwrap();
            draw.vertices.end = vertices.len() as u32;
            for v in &vertices[start..] {
                for k in 0..3 {
                    draw.bounds_min[k] = draw.bounds_min[k].min(v.position[k]);
                    draw.bounds_max[k] = draw.bounds_max[k].max(v.position[k]);
                }
            }
        }
        Some((vertices, draws))
    }
}

#[derive(Default)]
struct Page {
    first: Cell,
    vertices: Vec<GpuVertex>,
    lookup: HashMap<[u32; 15], u16>,
    batches: std::collections::BTreeMap<usize, (SnowShellDraw, Vec<u16>)>,
}

impl Page {
    fn append(&mut self, draw: SnowShellDraw, vertices: &[GpuVertex]) {
        // A whole cell is appended before checking the page target.
        const { assert!(PAGE_VERTICES + MAX_CHUNK_VERTICES <= u16::MAX as usize) };
        let range = draw.vertices.clone();
        let (_, indices) = self
            .batches
            .entry(draw.coarse_batch_index)
            .and_modify(|(batch, _)| {
                for k in 0..3 {
                    batch.bounds_min[k] = batch.bounds_min[k].min(draw.bounds_min[k]);
                    batch.bounds_max[k] = batch.bounds_max[k].max(draw.bounds_max[k]);
                }
            })
            .or_insert_with(|| (draw, Vec::new()));
        for v in &vertices[range.start as usize..range.end as usize] {
            let id = self.lookup.entry(gpu_vertex_key(v)).or_insert_with(|| {
                let id = self.vertices.len() as u16;
                self.vertices.push(*v);
                id
            });
            indices.push(*id);
        }
    }

    fn finish(self) -> SnowChunkBuild {
        let mut indices = Vec::new();
        let mut draws = Vec::with_capacity(self.batches.len());
        for (mut draw, mut batch) in self.batches.into_values() {
            let start = indices.len() as u32;
            indices.append(&mut batch);
            draw.vertices = start..indices.len() as u32;
            draws.push(draw);
        }
        SnowChunkBuild {
            cell: self.first,
            vertices: self.vertices,
            indices,
            draws,
            build_ms: 0.0,
        }
    }
}

struct Contact {
    a: Vec2,
    edge: Vec2,
    inv_len_sq: f32,
    outward: Vec2,
    limit: f32,
}

impl Contact {
    // Slice just above the receiver plane. A floating lintel or a wall on
    // another storey has no intersection, even at the same map coordinates.
    fn intersect(wall: [GpuVertex; 3], origin: Vec3, plane: Vec3, side: f32) -> Option<Self> {
        let points = wall.map(|v| Vec3::from_array(v.position));
        let d = points.map(|p| side * (p - origin).dot(plane) / plane.y);
        let top = d[0].max(d[1]).max(d[2]);
        // A drop must actually end at this ledge. The back of a
        // continuous wall crossing the plane is not an open edge.
        if side < 0. && d.iter().any(|&h| h < -0.25) {
            return None;
        }
        if top < 4.0 || d[0].min(d[1]).min(d[2]) > 0.125 {
            return None;
        }
        let mut hits = [Vec2::ZERO; 2];
        let mut count = 0;
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (d[i] > 0.125) == (d[j] > 0.125) {
                continue;
            }
            hits[count] = xz(points[i].lerp(points[j], (0.125 - d[i]) / (d[j] - d[i])));
            count += 1;
        }
        let edge = hits[1] - hits[0];
        if edge.length_squared() < 1e-6 {
            return None;
        }
        let mut outward = edge.perp().normalize();
        if outward.dot(xz(Vec3::from_array(wall[0].normal))) < 0.0 {
            outward = -outward;
        }
        Some(Self {
            a: hits[0],
            edge,
            inv_len_sq: edge.length_squared().recip(),
            outward,
            limit: top - 1.0,
        })
    }

    fn signed(&self, p: Vec2) -> f32 {
        (p - self.a).dot(self.outward)
    }

    fn crosses(&self, poly: &[(Vec2, Vec3)]) -> bool {
        if !poly.iter().any(|&(p, _)| self.signed(p) > 0.001)
            || !poly.iter().any(|&(p, _)| self.signed(p) < -0.001)
        {
            return false;
        }
        // Reject extensions beyond the finite wall triangle.
        let along = |p: Vec2| (p - self.a).dot(self.edge) * self.inv_len_sq;
        poly.iter().any(|&(p, _)| along(p) >= 0.) && poly.iter().any(|&(p, _)| along(p) <= 1.)
    }

    fn split(
        &self,
        poly: &[(Vec2, Vec3)],
        front: &mut Vec<(Vec2, Vec3)>,
        back: &mut Vec<(Vec2, Vec3)>,
    ) {
        front.clear();
        back.clear();
        let mut prev = poly[poly.len() - 1];
        let mut d0 = self.signed(prev.0);
        for &(p, w) in poly {
            let d1 = self.signed(p);
            if d0 * d1 < 0. {
                let t = d0 / (d0 - d1);
                let hit = (prev.0.lerp(p, t), prev.1.lerp(w, t));
                front.push(hit);
                back.push(hit);
            }
            if d1 >= 0. {
                front.push((p, w));
            }
            if d1 <= 0. {
                back.push((p, w));
            }
            prev = (p, w);
            d0 = d1;
        }
    }

    fn distance(&self, p: Vec2) -> f32 {
        let v = p - self.a;
        (v - self.edge * (v.dot(self.edge) * self.inv_len_sq).clamp(0., 1.)).length()
    }
}

#[derive(Clone, Copy, Default)]
struct Drift {
    height: f32,
    slope: Vec2,
    inset: Vec2,
    shadow: f32,
}

fn profile(
    p: Vec2,
    y: f32,
    contacts: &[Contact],
    drops: &[Contact],
    field: &CpuField,
    wind: Vec2,
    melt: bool,
) -> Drift {
    // Stretch small undulations along the wind without changing their
    // pattern as the camera moves. Calm weather keeps an isotropic drift.
    let uv = (p - 0.55 * wind * wind.dot(p)) / 58.;
    let rough = value_noise(uv.x, uv.y);
    let base_width = 30. + 12. * rough;
    let mut width = base_width;
    let mut height = 0.0;
    let mut direction = Vec2::ZERO;
    let mut contact_distance = f32::INFINITY;
    let mut limit = 0.;
    let mut slope = Vec2::ZERO;
    for wall in contacts {
        let v = p - wall.a;
        if v.dot(wall.outward) < -1.0 {
            continue;
        }
        let delta = v - wall.edge * (v.dot(wall.edge) * wall.inv_len_sq).clamp(0., 1.);
        let d = delta.length();
        // Wind blowing away from this face leaves a broad, deep lee
        // deposit. The exposed face has a shorter, scoured shoulder.
        let flow = wind.dot(wall.outward);
        let reach = base_width + 16. * flow.max(0.) + 7. * flow.min(0.);
        if d >= reach {
            continue;
        }
        // Round the singular tangent over the small hidden overlap.
        let t = ((d - 0.25) / (reach - 0.25)).max(0.);
        let peak = (12.0 + rough * 6.0 + 3.5 * flow).min(wall.limit);
        // Lower quadrant of an ellipse: tangent to the wall at contact,
        // horizontal at the toe. A little extra fullness through the middle
        // keeps the drift legible even on a coarse grid.
        let arc = (t * (2.0 - t)).sqrt();
        let h = peak * (0.75 * (1.0 - arc) + 0.25 * (1.0 - t).powi(2));
        if h > height {
            height = h;
            width = reach;
            contact_distance = d;
            direction = wall.outward;
            limit = wall.limit;
            let radial = if d > 0.001 { delta / d } else { wall.outward };
            slope = radial * (peak / (width - 0.25) * (1.0 - t) * (0.75 / arc.max(0.01) + 0.5));
        }
    }
    if height <= 0.0 {
        return Drift::default();
    }
    // Count an intersecting wall once, independent of its triangle count.
    let mut corner = 0.0f32;
    let mut probe = direction;
    for wall in contacts {
        if direction.dot(wall.outward).abs() < 0.5 && (p - wall.a).dot(wall.outward) >= -0.25 {
            let d = wall.distance(p);
            let influence = (1.0 - d / width).max(0.0);
            if influence > corner {
                corner = influence;
                probe = direction + wall.outward * (1.0 - d / 4.0).max(0.0);
            }
        }
    }
    // Evaluate shelter just outside the wall. Fade the probe offset to
    // zero away from the seam so the drift follows the ground film.
    let q = p + probe * (3.0 - contact_distance).max(0.);
    let exposure = field.snow_exposure([q.x, y, q.y], melt);
    let mut edge = 1.0_f32;
    for drop in drops {
        let t = ((drop.distance(p) - 0.25) / 9.0).clamp(0., 1.);
        edge = edge.min(t * t * (3. - 2. * t));
    }
    let gain = 1.0 + 0.20 * corner;
    let height = (height * gain).min(limit) * exposure * edge;
    // Bury the top seam slightly in the wall. Keep the foot in place
    // and retain the original barycentric UVs and lightmap coordinates.
    let inset = probe * (0.75 * (1. - contact_distance / 5.).max(0.) * (height / 3.).min(1.));
    // Soft contact occlusion, strongest in corners. Tie it to the height
    // so there is no dark outline at a dry edge or where the ledge ends.
    let fade = (1. - contact_distance / 15.).max(0.);
    let shadow = (0.13 + 0.05 * corner) * fade * fade * (height / 5.).min(1.);
    Drift {
        height,
        slope: slope * gain * exposure * edge,
        inset,
        shadow,
    }
}

fn project(tri: [GpuVertex; 3], w: Vec3, p: Vec2, y: f32, drift: Drift) -> GpuVertex {
    let p = p - drift.inset;
    let slope = drift.slope;
    let mix = |a: f32, b: f32, c: f32| a * w.x + b * w.y + c * w.z;
    let [a, b, c] = tri;
    let normal = Vec3::from_array(a.normal) * w.x
        + Vec3::from_array(b.normal) * w.y
        + Vec3::from_array(c.normal) * w.z
        + Vec3::new(slope.x, 0., slope.y);
    // The composite drops snow from near-vertical authored surfaces.
    // Keep the curl in the geometry, but cap the shading slope so the
    // exposed top stays covered right up to the wall. Sand is the stricter
    // one: full above a normal of 0.725, gone below 0.67 (snow: 0.68, 0.55).
    let horizontal = xz(normal).clamp_length_max(0.9 * normal.y.max(0.0));
    let normal = Vec3::new(horizontal.x, normal.y, horizontal.y).normalize_or_zero();
    GpuVertex {
        position: [p.x, y + drift.height, p.y],
        normal: normal.to_array(),
        uv: std::array::from_fn(|k| mix(a.uv[k], b.uv[k], c.uv[k])),
        lightmap_uv: std::array::from_fn(|k| {
            mix(a.lightmap_uv[k], b.lightmap_uv[k], c.lightmap_uv[k])
        }),
        color: std::array::from_fn(|k| mix(a.color[k], b.color[k], c.color[k])),
        // The separate berm buffer has no baked AO atlas entries. A negative
        // static_ao marks its contact shadow for the BSP snow layer only.
        alpha_cutoff: -1.0 - drift.shadow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::rain::WeatherOcclusionInfo;

    #[test]
    fn diagonal_contact_shares_the_same_seam_on_both_sides() {
        let edge = Vec2::new(4., 2.);
        let wall = Contact {
            a: Vec2::new(0., 1.),
            edge,
            inv_len_sq: edge.length_squared().recip(),
            outward: edge.perp().normalize(),
            limit: 48.,
        };
        let quad = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y]
            .map(|p| (4. * p, Vec3::new(1. - p.x - p.y, p.x, p.y)));
        let (mut front, mut back) = (Vec::new(), Vec::new());
        assert!(wall.crosses(&quad));
        wall.split(&quad, &mut front, &mut back);
        assert_eq!(front.len(), 4);
        assert_eq!(back.len(), 4);
        let seam: Vec<_> = front.iter().filter(|v| back.contains(v)).collect();
        assert_eq!(seam.len(), 2);
        for &(p, w) in seam {
            assert!(wall.signed(p).abs() < 0.001);
            assert!((w.element_sum() - 1.).abs() < 0.001);
        }
    }

    #[test]
    fn wind_builds_a_longer_lee_drift_and_shadows_only_the_contact() {
        let field = CpuField::new(
            WeatherOcclusionInfo {
                min_xz: [-64.; 2],
                inv_extent_xz: [1. / 128.; 2],
                width: 16,
                height: 16,
            },
            vec![[0.; 4]; 256],
        );
        let wall = Contact {
            a: Vec2::new(0., -32.),
            edge: Vec2::new(0., 64.),
            inv_len_sq: 1. / 4096.,
            outward: Vec2::X,
            limit: 63.,
        };
        let sample = |x, wind| {
            profile(
                Vec2::new(x, 0.),
                0.,
                std::slice::from_ref(&wall),
                &[],
                &field,
                wind,
                false,
            )
        };
        let lee = sample(0., Vec2::X);
        assert!(lee.height > sample(0., -Vec2::X).height);
        assert!(sample(36., Vec2::X).height > sample(36., -Vec2::X).height);
        assert!(lee.shadow > sample(8., Vec2::X).shadow);
        assert_eq!(sample(16., Vec2::X).shadow, 0.);
    }

    #[test]
    fn wall_berm_needs_exposed_ground_and_contact() {
        let vertex = |position, normal| GpuVertex {
            position,
            normal,
            uv: [0.; 2],
            lightmap_uv: [0.; 2],
            color: [1.; 4],
            alpha_cutoff: 1.,
        };
        let floor = [0., 1., 0.];
        let wall = [1., 0., 0.];
        let build = |bottom: f32, roof: f32| {
            let mut source = Source {
                vertices: Arc::new(vec![
                    vertex([0., 0., 0.], floor),
                    vertex([64., 0., 0.], floor),
                    vertex([0., 0., 64.], floor),
                    vertex([0., bottom, 0.], wall),
                    vertex([0., bottom, 64.], wall),
                    vertex([0., 64., 0.], wall),
                ]),
                bins: HashMap::new(),
                field: Arc::new(CpuField::new(
                    WeatherOcclusionInfo {
                        min_xz: [-16.; 2],
                        inv_extent_xz: [1. / 96.; 2],
                        width: 12,
                        height: 12,
                    },
                    vec![[roof, 0., 0., 0.]; 144],
                )),
                wind: Vec2::ZERO,
                melt: false,
            };
            source.index(vec![(0, 0..3, true), (1, 3..6, false)]);
            source.tessellate((0, 0), SPACINGS[0]).unwrap().0
        };
        let snow = build(0., 0.);
        assert!(snow
            .iter()
            .any(|v| v.position[0] < 0. && v.position[1] >= 12.));
        assert!(snow.iter().all(|v| v.normal[1] > 0.73));
        let height = |x| {
            snow.iter()
                .find(|v| (v.position[0] - x).abs() < 1. && v.position[2] == 0.)
                .unwrap()
                .position[1]
        };
        assert!(height(0.) - height(4.) > height(4.) - height(8.));
        assert!(snow.iter().all(
            |v| v.position[0] <= REACH + SPACINGS[0] && v.position[0] + v.position[2] <= 64.01
        ));
        assert!(build(12., 0.).is_empty());
        assert!(build(0., 80.).is_empty());
    }
}
