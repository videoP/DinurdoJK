use glam::Vec3;
use jka_assets::bsp::{MarkSurfaces, LIQUID_CONTENTS};
use jka_movement::{TraceQuery, TraceResult, TraceWorld, ENTITY_NONE};

const LAVA: u32 = 0x2;
const WATER: u32 = 0x4;
const SLIME: u32 = 0x0002_0000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LiquidPlacement {
    Sheet,
    BrushSurface,
    Submerged,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LiquidBlood {
    pub contents: u32,
    pub placement: LiquidPlacement,
    /// From a speared fish: the cloud hangs in the water for longer.
    pub lingers: bool,
}

impl LiquidBlood {
    pub fn new(contents: u32, placement: LiquidPlacement) -> Option<Self> {
        // Hot liquid consumes the pigment on contact.
        if contents & LAVA != 0 { return None; }
        let contents = if contents & SLIME != 0 { SLIME } else { contents & WATER };
        (contents != 0).then_some(Self { contents, placement, lingers: false })
    }

    pub fn is_cloud(self) -> bool { self.placement == LiquidPlacement::Submerged }

    pub fn lifetime_ms(self) -> f32 {
        let life = if self.contents == SLIME { 1600.0 } else { 2600.0 };
        if self.lingers { life * 2.5 } else { life }
    }

    pub fn spread(self) -> f32 {
        if self.contents == SLIME { 0.85 } else { 2.2 }
    }
}

pub struct LiquidContact {
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub contents: u32,
    pub placement: LiquidPlacement,
}

/// Find the local liquid ceiling within the maximum reach of a blood cloud.
/// A deep cloud can use its full bounds without searching for the waterline.
pub fn cloud_top(world: &mut impl TraceWorld, point: Vec3, contents: u32) -> Option<f32> {
    for height in [2.0, 8.0, 32.0] {
        let above = point + Vec3::Z * height;
        if world.point_contents(above.to_array(), ENTITY_NONE) as u32 & contents != 0 { continue; }
        let hit = world.trace(TraceQuery {
            start: above.to_array(), end: point.to_array(), mins: [0.0; 3], maxs: [0.0; 3],
            pass_entity: ENTITY_NONE, mask: contents as i32,
        });
        if hit.fraction < 1.0 && hit.normal[2] > 0.7 {
            return Some(above.lerp(point, plane_fraction(above, point, hit)).z);
        }
    }
    None
}

fn plane_fraction(start: Vec3, end: Vec3, hit: TraceResult) -> f32 {
    let normal = Vec3::from_array(hit.normal);
    let span = normal.dot(start - end);
    if span > 1.0e-6 {
        ((normal.dot(start) - hit.distance) / span).max(0.0)
    } else {
        hit.fraction
    }
}

pub fn first_contact(
    world: &mut impl TraceWorld,
    surfaces: &MarkSurfaces,
    start: Vec3,
    end: Vec3,
    solid: TraceResult,
) -> Option<LiquidContact> {
    if solid.start_solid != 0 || solid.all_solid != 0 { return None; }
    let brush = world.trace(TraceQuery {
        start: start.to_array(),
        end: end.to_array(),
        mins: [0.0; 3],
        maxs: [0.0; 3],
        pass_entity: ENTITY_NONE,
        mask: LIQUID_CONTENTS as i32,
    });
    if brush.start_solid != 0 {
        let contents = world.point_contents(start.to_array(), ENTITY_NONE) as u32 & LIQUID_CONTENTS;
        if contents != 0 {
            return Some(LiquidContact { point: start.to_array(), normal: Vec3::Z.to_array(), contents, placement: LiquidPlacement::Submerged });
        }
    }
    // CM biases collision fractions away from the actual plane. Compare actual
    // crossings so a sheet on top of a solid brush still receives the drop.
    let solid_fraction = if solid.fraction < 1.0 { plane_fraction(start, end, solid) } else { 1.0 };
    let brush_fraction = if brush.fraction < 1.0 && brush.start_solid == 0 {
        plane_fraction(start, end, brush)
    } else {
        f32::INFINITY
    };
    let segment = end - start;
    let sheet = surfaces.liquid_sheet_hit(start.to_array(), end.to_array());
    if let Some(sheet) = sheet.filter(|sheet| sheet.fraction <= solid_fraction + 1.0e-4
        && (sheet.fraction <= brush_fraction || (sheet.fraction - brush_fraction) * segment.length() <= 0.75))
    {
        return Some(LiquidContact { point: sheet.point, normal: sheet.normal, contents: sheet.contents, placement: LiquidPlacement::Sheet });
    }
    if brush_fraction > solid_fraction.min(1.0) + 1.0e-4 { return None; }
    let contents = brush.contents as u32 & LIQUID_CONTENTS;
    if contents == 0 { return None; }
    let submerged = brush.normal[2] <= 0.7;
    Some(LiquidContact {
        point: (start + segment * brush_fraction.min(1.0)).to_array(),
        normal: if submerged { Vec3::Z.to_array() } else { brush.normal },
        contents,
        placement: if submerged { LiquidPlacement::Submerged } else { LiquidPlacement::BrushSurface },
    })
}
