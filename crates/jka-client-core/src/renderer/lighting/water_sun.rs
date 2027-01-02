//! The sun's or moon's shadow on lakes and Source rivers: the map's own static surfaces, drawn from the light over
//! the water alone. Drawn again only when the light, the water or the map changes.
use crate::renderer::{environment::ponlai::bsp_shadow::{self, Caster, Sides}, Mat4, Renderer, Vec3, Vec4};
use blue_water_gpu::lakes::SunShadow;

const SIZE: u32 = 2048;
/// Cosine of how far the light may turn before the map is drawn again (0.2 degrees).
const TURN: f32 = 0.999_994;
/// Room around the water for the shadow's soft edge, in units.
const MARGIN: f32 = 64.0;
/// Water under a lower light keeps to its share of the sky.
const LOWEST: f32 = 0.02;

#[derive(Default)]
pub(in crate::renderer) struct WaterSun {
    texture: Option<(wgpu::Texture, wgpu::TextureView)>,
    drawn: Option<Drawn>,
}

struct Drawn {
    map: u64,
    water: [Vec3; 2],
    toward: Vec3,
    shadow: SunShadow,
}

/// Light clip space (x, y -1..1, z 0 at the light) of the water's box, with every caster before it. `toward`: unit,
/// to the light.
fn fit(toward: Vec3, water: [Vec3; 2], casters: [Vec3; 2]) -> Option<Mat4> {
    let side = toward.cross(if toward.y.abs() > 0.99 { Vec3::X } else { Vec3::Y }).normalize_or_zero();
    let up = side.cross(toward);
    let span = |axis: Vec3, [low, high]: [Vec3; 2]| {
        let middle = axis.dot((low + high) * 0.5);
        let half = axis.abs().dot((high - low) * 0.5);
        (middle - half, middle + half)
    };
    let (left, right) = span(side, water);
    let (bottom, top) = span(up, water);
    let near = span(toward, casters).1.max(span(toward, water).1) + 1.0;
    let depth = near - span(toward, water).0 + MARGIN;
    let half = [(right - left) * 0.5 + MARGIN, (top - bottom) * 0.5 + MARGIN];
    let row = |axis: Vec3, scale: f32, offset: f32| (axis * scale).extend(offset);
    let clip = Mat4::from_cols(
        row(side, 1.0 / half[0], -(left + right) * 0.5 / half[0]),
        row(up, 1.0 / half[1], -(bottom + top) * 0.5 / half[1]),
        row(toward, -1.0 / depth, near / depth),
        Vec4::W,
    ).transpose();
    clip.is_finite().then_some(clip)
}

impl Renderer {
    /// After the frame's sky, before the water is prepared.
    pub(in crate::renderer) fn tick_water_sun(&mut self, encoder: &mut wgpu::CommandEncoder, eye: Vec3, shader_time: f32) {
        let shadow = self.water_sun_shadow(encoder, eye, shader_time);
        if let Some(ocean) = self.ocean.as_mut() { ocean.set_lake_sun_shadow(&self.queue, shadow.as_ref()); }
        self.source_rivers.set_sun_shadow(&self.queue, shadow.as_ref());
    }

    fn water_sun_shadow(&mut self, encoder: &mut wgpu::CommandEncoder, eye: Vec3, shader_time: f32) -> Option<SunShadow> {
        let lakes = self.ocean.as_ref().and_then(crate::ocean::OceanGpu::lake_bounds);
        let [low, high] = match (lakes, self.source_rivers.sun_bounds()) {
            (Some(a), Some(b)) => [a[0].min(b[0]), a[1].max(b[1])],
            (a, b) => a.or(b)?,
        };
        let light = self.scene_sky.sky(&self.ponlai_relight)?.light;
        let toward = light.direction.normalize_or_zero();
        if light.intensity <= 0.0 || toward.y < LOWEST || crate::renderer::collision_world_only() { return None; }
        match self.prepare_ponlai_bsp_shadow() {
            Ok(true) => {}
            _ => return None,
        }
        let world = self.world.as_ref()?;
        if let Some(drawn) = self.water_sun.drawn.as_ref().filter(|d| d.map == world.remap_asset_hash
            && d.water == [low, high] && d.toward.dot(toward) > TURN) {
            return Some(drawn.shadow.clone());
        }
        // A wall lets no light through from behind either.
        let casters: Vec<_> = bsp_shadow::candidates(world).map(|coarse_index| Caster { coarse_index, sides: Sides::TwoSided }).collect();
        let bounds = casters.iter().map(|c| &world.coarse_batches[c.coarse_index])
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[a, b], batch|
                [a.min(Vec3::from_array(batch.bounds_min)), b.max(Vec3::from_array(batch.bounds_max))]);
        if casters.is_empty() || !bounds.iter().all(|v| v.is_finite()) { return None; }
        // An open lake runs on past the map, where nothing casts.
        let reach = Vec3::splat(4096.0);
        let water = [low.max(bounds[0] - reach), high.min(bounds[1] + reach)];
        let clip = fit(toward, [water[0].min(water[1]), water[0].max(water[1])], bounds)?;
        let view = self.water_sun.texture.get_or_insert_with(|| {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Water sun shadow"),
                size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            (texture, view)
        }).1.clone();
        self.ponlai_shadow_pipelines.as_ref()?.encode(&self.device, encoder, world, &view, clip, eye, shader_time, &casters);
        let scale = crate::ocean::OCEAN_UNITS_PER_METER;
        let row = |r: Vec4, gain: f32, offset: f32| (r.truncate() * gain * scale).extend(r.w * gain + offset).to_array();
        let shadow = SunShadow {
            rows: [row(clip.row(0), 0.5, 0.5), row(clip.row(1), -0.5, 0.5), row(clip.row(2), 1.0, 0.0)],
            size: SIZE as f32,
            view,
        };
        self.water_sun.drawn = Some(Drawn { map: world.remap_asset_hash, water: [low, high], toward, shadow: shadow.clone() });
        Some(shadow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_sees_all_of_the_water_and_every_caster_before_it() {
        let water = [Vec3::new(-900.0, 10.0, -300.0), Vec3::new(1200.0, 40.0, 2000.0)];
        let casters = [Vec3::new(-3000.0, -500.0, -3000.0), Vec3::new(3000.0, 2500.0, 3000.0)];
        for toward in [Vec3::new(0.5, 0.3, -0.8).normalize(), Vec3::Y] {
            let clip = fit(toward, water, casters).unwrap();
            for i in 0..8 {
                let corner = Vec3::new(water[i & 1].x, water[i >> 1 & 1].y, water[i >> 2].z);
                let at = clip.transform_point3(corner);
                assert!(at.x.abs() < 1.0 && at.y.abs() < 1.0 && (0.0..1.0).contains(&at.z), "{at}");
                // Toward the light is nearer, and stays on the same texel.
                let over = clip.transform_point3(corner + toward * 100.0);
                assert!(over.z < at.z && (over.truncate() - at.truncate()).length() < 1e-4);
            }
        }
    }
}
