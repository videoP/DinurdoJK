//! Ground the wind can carry off (r_windVisuals): the map's sand, dirt, gravel and leaf
//! surfaces by q3map_material, and a small copy of each one's texture for the color of
//! what leaves it.
use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{Vec3, Vec4};

use super::vegetation::{grass_hash, grass_random, srgb_u8_to_linear};
use super::{render_position, StageTexture, SurfaceMaterial, TextureData, Textures};
use crate::ocean::WaterVolume;

/// Upward part of a normal that counts as ground.
const GROUND_UP: f32 = 0.5;
/// Side of a palette: the texture sampled down to this.
const PALETTE: usize = 16;
/// Samples per palette texel and axis.
const PALETTE_SAMPLES: usize = 4;
/// Wet ground reaches this far above a water surface (map units).
const WET_MARGIN: f32 = 4.0;

/// `DEBRIS_*` in djk_shared/ground_debris.slang.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind { Sand = 0, Dirt = 1, Gravel = 2, Leaf = 3 }

impl Kind {
    /// From the MATERIAL_* bits of the surface flags.
    pub fn of(surface_material: u8) -> Option<Self> {
        match surface_material {
            7 => Some(Self::Dirt),
            8 => Some(Self::Sand),
            9 => Some(Self::Gravel),
            19 | 20 => Some(Self::Leaf), // dry, green
            _ => None,
        }
    }
}

struct Triangle {
    positions: [Vec3; 3],
    uv: [[f32; 2]; 3],
    palette: u16,
    kind: Kind,
}

/// A point debris may leave from: `GroundDebrisRoot` in ground_debris_sim.slang.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Root {
    pub position: [f32; 3],
    /// Ground color rgb8 (sRGB), kind << 24.
    pub look: u32,
}

pub struct GroundDebris {
    triangles: Vec<Triangle>,
    /// Center and radius of each triangle.
    bounds: Vec<Vec4>,
    /// sRGB, `PALETTE` squared.
    palettes: Vec<Vec<[u8; 3]>>,
    water: Vec<WaterVolume>,
}

impl GroundDebris {
    /// None when the map has no such ground.
    pub(in crate::scene) fn collect(
        mesh: &jka_assets::bsp::Mesh, materials: &[SurfaceMaterial], textures: &Textures, water: &[WaterVolume],
    ) -> Option<Arc<Self>> {
        let mut palettes = Vec::new();
        let mut palette_of = BTreeMap::<usize, Option<u16>>::new();
        let mut triangles = Vec::new();
        let mut bounds = Vec::new();
        for batch in &mesh.batches {
            let Some(material) = materials.get(batch.shader) else { continue };
            let Some(kind) = Kind::of(material.surface_material) else { continue };
            if material.hidden || material.sky || material.water || material.thermal_lava || material.acid_slime { continue; }
            let palette = *palette_of.entry(batch.shader).or_insert_with(|| {
                let colors = palette(material, textures)?;
                let index = u16::try_from(palettes.len()).ok()?;
                palettes.push(colors);
                Some(index)
            });
            let Some(palette) = palette else { continue };
            for triangle in mesh.indices[batch.indices.clone()].as_chunks::<3>().0 {
                let source = triangle.map(|index| mesh.vertices[index as usize]);
                let positions = source.map(|vertex| Vec3::from_array(render_position(vertex.position)));
                let cross = (positions[1] - positions[0]).cross(positions[2] - positions[0]);
                let facing: Vec3 = source.iter().map(|vertex| Vec3::from_array(render_position(vertex.normal))).sum();
                // The authored normal tells floors from ceilings, the plane how steep they are.
                if facing.y <= 0.0 || cross.y.abs() < GROUND_UP * cross.length() || cross.length() <= 1.0e-3 { continue; }
                let center = (positions[0] + positions[1] + positions[2]) / 3.0;
                let radius = positions.iter().map(|p| p.distance(center)).fold(0.0, f32::max);
                if !radius.is_finite() { continue; }
                bounds.push(center.extend(radius));
                triangles.push(Triangle { positions, uv: source.map(|vertex| vertex.texcoord), palette, kind });
            }
        }
        (!triangles.is_empty()).then(|| Arc::new(Self { triangles, bounds, palettes, water: water.to_vec() }))
    }

    pub(in crate::scene) fn cpu_bytes(&self) -> usize {
        std::mem::size_of_val(self.triangles.as_slice()) + std::mem::size_of_val(self.bounds.as_slice())
            + self.palettes.iter().map(|palette| std::mem::size_of_val(palette.as_slice())).sum::<usize>()
    }

    /// Dry ground points within `radius` of `center`, one per `spacing` square of a grid
    /// fixed to the world; at most `limit` of them, spread evenly.
    pub fn roots(&self, center: Vec3, radius: f32, spacing: f32, limit: usize, out: &mut Vec<Root>) {
        out.clear();
        for (triangle, bounds) in self.triangles.iter().zip(&self.bounds) {
            if bounds.truncate().distance_squared(center) > (bounds.w + radius).powi(2) { continue; }
            let [p, q, r] = triangle.positions;
            let (a, b) = (q - p, r - p);
            let det = a.x * b.z - a.z * b.x;
            if det.abs() <= 1.0e-4 { continue; }
            let low = p.min(q).min(r).max(center - radius);
            let high = p.max(q).max(r).min(center + radius);
            // A point sits anywhere in its cell.
            let cells = |low: f32, high: f32| (low / spacing).floor() as i32..=(high / spacing).floor() as i32;
            for z in cells(low.z, high.z) {
                for x in cells(low.x, high.x) {
                    let seed = grass_hash((x as u32).wrapping_mul(0x9e37_79b9) ^ grass_hash(z as u32));
                    let at_x = (x as f32 + grass_random(seed, 0x1b87_3593)) * spacing - p.x;
                    let at_z = (z as f32 + grass_random(seed, 0xcc9e_2d51)) * spacing - p.z;
                    let v = (at_x * b.z - at_z * b.x) / det;
                    let w = (a.x * at_z - a.z * at_x) / det;
                    if v < 0.0 || w < 0.0 || v + w > 1.0 { continue; }
                    let position = p + a * v + b * w;
                    if position.distance_squared(center) > radius * radius || self.wet(position) { continue; }
                    let uv = [0, 1].map(|i| {
                        triangle.uv[0][i] * (1.0 - v - w) + triangle.uv[1][i] * v + triangle.uv[2][i] * w
                    });
                    let texel = uv.map(|c| ((c.rem_euclid(1.0) * PALETTE as f32) as usize).min(PALETTE - 1));
                    let [red, green, blue] = self.palettes[usize::from(triangle.palette)][texel[1] * PALETTE + texel[0]];
                    out.push(Root {
                        position: position.to_array(),
                        look: u32::from_le_bytes([red, green, blue, triangle.kind as u8]),
                    });
                }
            }
        }
        if out.len() > limit {
            let count = out.len();
            for index in 0..limit { out[index] = out[index * count / limit]; }
            out.truncate(limit);
        }
    }

    fn wet(&self, p: Vec3) -> bool {
        self.water.iter().any(|water| {
            p.x >= water.minimum[0] && p.x <= water.maximum[0] && p.z >= water.minimum[2] && p.z <= water.maximum[2]
                && p.y >= water.minimum[1] && p.y <= water.maximum[1] + WET_MARGIN
        })
    }
}

/// The material's ground image sampled down, averaged in linear light.
fn palette(material: &SurfaceMaterial, textures: &Textures) -> Option<Vec<[u8; 3]>> {
    let image = |opaque: bool| material.stages.iter().find_map(|stage| match stage.texture {
        StageTexture::Image(index) if !opaque || stage.blend.is_none() => Some((textures.images.get(index)?, stage.color)),
        _ => None,
    });
    let (image, tint) = image(true).or_else(|| image(false))?;
    sample_down(image, tint)
}

fn sample_down(image: &TextureData, tint: [f32; 3]) -> Option<Vec<[u8; 3]>> {
    let (width, height) = (image.width as usize, image.height as usize);
    if width == 0 || height == 0 || image.rgba.len() < width * height * 4 { return None; }
    let steps = PALETTE * PALETTE_SAMPLES;
    let mut colors = Vec::with_capacity(PALETTE * PALETTE);
    for index in 0..PALETTE * PALETTE {
        let (cell_x, cell_y) = (index % PALETTE, index / PALETTE);
        let mut sum = [0.0_f32; 3];
        for sample in 0..PALETTE_SAMPLES * PALETTE_SAMPLES {
            let x = (cell_x * PALETTE_SAMPLES + sample % PALETTE_SAMPLES) * width / steps;
            let y = (cell_y * PALETTE_SAMPLES + sample / PALETTE_SAMPLES) * height / steps;
            let offset = (y * width + x) * 4;
            for channel in 0..3 {
                let raw = image.rgba[offset + channel];
                sum[channel] += if image.srgb { srgb_u8_to_linear(raw) } else { f32::from(raw) / 255.0 };
            }
        }
        // The shader decodes with a plain 2.2 power.
        colors.push(std::array::from_fn(|channel| {
            let linear = sum[channel] / (PALETTE_SAMPLES * PALETTE_SAMPLES) as f32 * tint[channel];
            (linear.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8
        }));
    }
    Some(colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(water: Vec<WaterVolume>) -> GroundDebris {
        let positions = [Vec3::new(-500.0, 8.0, -500.0), Vec3::new(500.0, 8.0, -500.0), Vec3::new(-500.0, 8.0, 500.0)];
        GroundDebris {
            bounds: vec![Vec3::new(0.0, 8.0, 0.0).extend(800.0)],
            triangles: vec![Triangle { positions, uv: [[0.0; 2]; 3], palette: 0, kind: Kind::Gravel }],
            palettes: vec![vec![[10, 20, 30]; PALETTE * PALETTE]],
            water,
        }
    }

    #[test]
    fn roots_lie_on_the_ground_in_reach_and_carry_its_look() {
        let mut roots = Vec::new();
        ground(Vec::new()).roots(Vec3::new(-200.0, 20.0, -200.0), 150.0, 20.0, 4096, &mut roots);
        assert!((120..=230).contains(&roots.len()), "{}", roots.len());
        for root in &roots {
            assert!((root.position[1] - 8.0).abs() < 1.0e-3);
            assert_eq!(root.look, 10 | 20 << 8 | 30 << 16 | 2 << 24);
        }
        ground(Vec::new()).roots(Vec3::new(-200.0, 20.0, -200.0), 150.0, 20.0, 50, &mut roots);
        assert_eq!(roots.len(), 50);
    }

    #[test]
    fn ground_under_water_stays() {
        let sea = WaterVolume { minimum: [-1000.0, -50.0, -1000.0], maximum: [1000.0, 10.0, 1000.0], mask_slot: None };
        let mut roots = Vec::new();
        ground(vec![sea]).roots(Vec3::new(-200.0, 20.0, -200.0), 150.0, 20.0, 4096, &mut roots);
        assert!(roots.is_empty());
    }
}
