//! Which of the map's waters are sea and which are fresh. Decided once at map load from the map alone, never from the
//! player's settings, so every client has the same fish in the same water. The fish, the fishing and the water
//! renderer all ask here.
//!
//! The first that applies: the shader's `q3map_dinurdoWater salt|fresh`, a map-authored ocean (`misc_sailing_ocean`),
//! a river (fresh, wherever it ends), a long enough edge on the skybox (sea). Anything else is a lake or a pond.
use super::{sky_extend, surfaces, MaskTriangle, OceanSurface};
use crate::scene::{DrawBatch, GpuVertex};
pub use jka_assets::shader::WaterKind;

/// Sea water meets the sky along at least this many map units. Less is a pond or a swamp that the skybox happens to cut:
/// of the installed maps' waters the seas have 31600 and more, yavin2's swamp 1600.
pub const SEA_SKY_EDGE: f32 = 4096.0;
/// Heights closer than this are the same water.
const SAME_PLANE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason { Shader, AuthoredOcean, River, Sky, Enclosed }

pub struct WaterBody {
    pub surface: OceanSurface,
    pub kind: WaterKind,
    pub reason: Reason,
    /// Length of its edge on the sky, map units.
    pub sky_edge: f32,
    pub area: f32,
    /// Made by the map's own ocean entity.
    pub authored: bool,
    triangles: Vec<MaskTriangle>,
}

#[derive(Default)]
pub struct WaterBodies(Vec<WaterBody>);

impl WaterBodies {
    /// `oceans`: the map's authored oceans. `river`: whether a face is part of a river. `key`: the kind that the
    /// shader of a BSP shader index names. Call before river promotion takes faces away.
    pub fn classify(
        vertices: &[GpuVertex], coarse: &[DrawBatch], full: &[DrawBatch], oceans: &[super::authoring::AuthoredOcean],
        river: impl Fn(&DrawBatch) -> bool, key: impl Fn(u32) -> Option<WaterKind>,
    ) -> Self {
        let entries = surfaces::collect(vertices, coarse, full);
        if entries.is_empty() { return Self::default(); }
        let faces: Vec<_> = entries.iter().map(|entry| entry.face).collect();
        let (sources, triangles): (Vec<_>, Vec<_>) = entries.into_iter().map(|entry| (entry.source, entry.triangles)).unzip();
        let (sky, blockers) = sky_extend::walls(vertices, coarse);
        let bodies = super::build_water_footprints(&faces, &triangles, super::WATER_FOOTPRINT_TILE_SIZE).into_iter().map(|footprint| {
            let surface = OceanSurface { plane_height: footprint.plane, minimum: footprint.minimum, maximum: footprint.maximum };
            let first = sources[footprint.members[0]];
            let area_of = |member: usize| -> f32 { triangles[member].iter().map(triangle_area).sum() };
            let area: f32 = footprint.members.iter().map(|&member| area_of(member)).sum();
            let river_area: f32 = footprint.members.iter().filter(|&&member| river(sources[member])).map(|&member| area_of(member)).sum();
            let centre = [(surface.minimum[0] + surface.maximum[0]) * 0.5, surface.plane_height, (surface.minimum[1] + surface.maximum[1]) * 0.5];
            let sky_edge = sky_extend::detect(&footprint, &sky, &blockers)
                .map_or(0.0, |edge| edge.segments[..edge.count].iter().map(|segment| segment[2] - segment[1]).sum());
            // A face belongs to one shader, and a footprint to one material.
            let (kind, reason) = if let Some(kind) = key(first.bsp_shader_index) {
                (kind, Reason::Shader)
            } else if first.authored_ocean.is_some() || oceans.iter().any(|ocean| ocean.contains_render_point(centre)) {
                (WaterKind::Salt, Reason::AuthoredOcean)
            } else if river_area > area * 0.5 {
                (WaterKind::Fresh, Reason::River)
            } else if sky_edge >= SEA_SKY_EDGE {
                (WaterKind::Salt, Reason::Sky)
            } else {
                (WaterKind::Fresh, Reason::Enclosed)
            };
            WaterBody { surface, kind, reason, sky_edge, area, authored: first.authored_ocean.is_some(), triangles: footprint.triangles }
        }).collect();
        Self(bodies)
    }

    pub fn iter(&self) -> std::slice::Iter<'_, WaterBody> { self.0.iter() }

    /// The kind of the water at `xz` whose surface is nearest `height`. Water the map's surfaces do not show is fresh.
    pub fn at(&self, xz: [f32; 2], height: f32) -> WaterKind {
        self.0.iter().filter(|body| body.contains(xz))
            .min_by(|a, b| (a.surface.plane_height - height).abs().total_cmp(&(b.surface.plane_height - height).abs()))
            .map_or(WaterKind::Fresh, |body| body.kind)
    }

    /// The kind of a promoted or stock surface, which may be cut differently from the bodies.
    pub fn of(&self, surface: &OceanSurface) -> WaterKind {
        let overlap = |body: &WaterBody| -> f32 {
            (0..2).map(|axis| (surface.maximum[axis].min(body.surface.maximum[axis])
                - surface.minimum[axis].max(body.surface.minimum[axis])).max(0.0)).product()
        };
        // The closest in size of those that overlap most: a pond can lie inside the bounds of a sea at its height.
        let size = |s: &OceanSurface| (s.maximum[0] - s.minimum[0]) * (s.maximum[1] - s.minimum[1]);
        self.0.iter()
            .filter(|body| (body.surface.plane_height - surface.plane_height).abs() <= SAME_PLANE)
            .map(|body| (overlap(body) / size(&body.surface).max(size(surface)).max(1.0), body.kind))
            .filter(|(share, _)| *share > 0.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(WaterKind::Fresh, |(_, kind)| kind)
    }
}

impl WaterBody {
    /// Its outline in BSP coordinates.
    pub(super) fn bsp_triangles(&self) -> Vec<jka_assets::bsp::bathymetry::FootprintTriangle> {
        super::bathymetry::bsp_triangles(&self.triangles)
    }

    fn contains(&self, p: [f32; 2]) -> bool {
        let s = &self.surface;
        (0..2).all(|axis| p[axis] >= s.minimum[axis] && p[axis] <= s.maximum[axis])
            && self.triangles.iter().any(|t| super::mask_triangle_contains(*t, p))
    }
}

fn triangle_area(t: &MaskTriangle) -> f32 {
    ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0])).abs() * 0.5
}

/// One line per body, for the offline map audit.
pub fn describe(bodies: &WaterBodies) -> Vec<String> {
    bodies.iter().enumerate().map(|(index, body)| {
        let s = &body.surface;
        format!("  water body {index}: {} ({:?}) | sky edge {:.0} | area {:.0}k | plane {:.0} | {:.0}x{:.0}",
            match body.kind { WaterKind::Salt => "SALT", WaterKind::Fresh => "fresh" }, body.reason, body.sky_edge,
            body.area / 1000.0, s.plane_height, s.maximum[0] - s.minimum[0], s.maximum[1] - s.minimum[1])
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(kind: WaterKind, plane: f32, minimum: [f32; 2], maximum: [f32; 2]) -> WaterBody {
        let [a, b] = [minimum, maximum];
        WaterBody {
            surface: OceanSurface { plane_height: plane, minimum, maximum }, kind, reason: Reason::Enclosed, sky_edge: 0.0, area: 0.0, authored: false,
            triangles: vec![[a, [b[0], a[1]], b], [a, b, [a[0], b[1]]]],
        }
    }

    #[test]
    fn a_pond_within_the_bounds_of_a_sea_keeps_its_own_kind() {
        let bodies = WaterBodies(vec![
            body(WaterKind::Salt, 0.0, [0.0; 2], [1000.0; 2]),
            body(WaterKind::Fresh, 0.0, [1000.0, 0.0], [1100.0, 100.0]),
            body(WaterKind::Fresh, 300.0, [0.0; 2], [100.0; 2]),
        ]);
        assert_eq!(bodies.at([500.0, 500.0], 4.0), WaterKind::Salt);
        assert_eq!(bodies.at([1050.0, 50.0], 0.0), WaterKind::Fresh);
        assert_eq!(bodies.at([50.0, 50.0], 290.0), WaterKind::Fresh);
        assert_eq!(bodies.at([50.0, 50.0], 10.0), WaterKind::Salt);
        assert_eq!(bodies.at([5000.0, 50.0], 0.0), WaterKind::Fresh);
        let surface = |plane_height, minimum, maximum| OceanSurface { plane_height, minimum, maximum };
        assert_eq!(bodies.of(&surface(0.0, [0.0; 2], [1000.0; 2])), WaterKind::Salt);
        assert_eq!(bodies.of(&surface(0.0, [1000.0, 0.0], [1100.0, 100.0])), WaterKind::Fresh);
        assert_eq!(bodies.of(&surface(300.0, [0.0; 2], [100.0; 2])), WaterKind::Fresh);
    }
}
