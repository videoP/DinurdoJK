//! Water light on maps without a sun: each pool's ambient light, from the map's light grid.
use super::{OceanMasks, OCEAN_MAX_SURFACES, OCEAN_UNITS_PER_METER};
use crate::scene::{ClassicEntityLightGrid, EntityLightGridStamp};

/// One texel per light grid probe (q3map2's default spacing), at most `MAX_TEXELS` a side.
const TEXEL_UNITS: f32 = 64.0;
const MAX_TEXELS: usize = 128;
/// Units above the still surface to sample at: clear of the water's own volume.
const ABOVE: f32 = 24.0;

/// The ambient light over one pool.
pub(super) struct RoomLight {
    /// rgb: light (E / PI, as the sky's), a: 1 where no sky reflects either.
    pub(super) view: wgpu::TextureView,
    /// Metres to texture coordinates: minimum x, z, then the inverse span. The shaders' switch.
    pub(super) rect: [f32; 4],
    minimum: [f32; 2],
    maximum: [f32; 2],
    size: [usize; 2],
    texels: Vec<[f32; 3]>,
}

impl RoomLight {
    /// The light nearest to `at` (renderer x, z).
    pub(super) fn at(&self, at: [f32; 2]) -> [f32; 3] {
        let cell = |axis: usize| {
            let along = (at[axis] - self.minimum[axis]) / (self.maximum[axis] - self.minimum[axis]).max(1.0);
            ((along * self.size[axis] as f32) as usize).min(self.size[axis] - 1)
        };
        self.texels[cell(1) * self.size[0] + cell(0)]
    }
}

struct Source {
    grid: Option<EntityLightGridStamp>,
    masks: std::sync::Arc<OceanMasks>,
    pools: Vec<(usize, super::OceanSurface)>,
    enclosed: bool,
    fallback: [f32; 3],
}

impl Source {
    fn same(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.masks, &other.masks) && self.grid == other.grid && self.enclosed == other.enclosed
            && self.fallback == other.fallback && self.pools.len() == other.pools.len()
            && self.pools.iter().zip(&other.pools).all(|((i, a), (j, b))| i == j
                && a.plane_height == b.plane_height && a.minimum == b.minimum && a.maximum == b.maximum)
    }
}

/// Every pool's room light. None of them while the map has a sun.
#[derive(Default)]
pub(super) struct RoomLights {
    source: Option<Source>,
    pools: [Option<RoomLight>; OCEAN_MAX_SURFACES],
    /// Changes whenever a view does: what binds them has to bind again.
    pub(super) revision: u64,
}

impl RoomLights {
    pub(super) fn active(&self) -> bool { self.source.is_some() }
    pub(super) fn get(&self, index: usize) -> Option<&RoomLight> { self.pools.get(index)?.as_ref() }

    fn clear(&mut self) {
        if self.source.take().is_some() {
            self.pools = Default::default();
            self.revision += 1;
        }
    }

    fn update(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, grid: Option<&ClassicEntityLightGrid>, source: Source) {
        if self.source.as_ref().is_some_and(|old| old.same(&source)) { return; }
        self.pools = Default::default();
        for (index, surface) in &source.pools {
            if let Some(pool) = self.pools.get_mut(*index) {
                *pool = Some(build(device, queue, grid, &source, *index, surface));
            }
        }
        self.source = Some(source);
        self.revision += 1;
    }
}

impl super::OceanGpu {
    /// Each frame, after the masks, the environment and the pools. `sunless`: the map has no sun
    /// (`Renderer::map_sunless`); Tidewater and the lakes then take the light grid's light instead
    /// of the stand-in sun. `enclosed`: it shows no sky either.
    /// The pools are lit by their rooms: the map has no sun (`set_room_light`).
    pub fn lit_by_rooms(&self) -> bool { self.room_lights.active() }

    pub fn set_room_light(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, sunless: bool, enclosed: bool,
        grid: Option<&ClassicEntityLightGrid>) {
        if !sunless || !matches!(self.settings.backend, 3 | 4) {
            self.room_lights.clear();
            return;
        }
        let ambient = self.environment.sky_ambient;
        let source = Source {
            grid: grid.map(ClassicEntityLightGrid::ambient_stamp),
            masks: self.masks.clone(),
            pools: self.promoted_surfaces.iter().map(|p| (p.descriptor.index, p.descriptor.surface)).collect(),
            enclosed,
            fallback: [ambient[0], ambient[1], ambient[2]],
        };
        self.room_lights.update(device, queue, grid, source);
    }
}

fn texel_count(span: f32) -> usize { ((span / TEXEL_UNITS).ceil() as usize).clamp(1, MAX_TEXELS) }

fn build(device: &wgpu::Device, queue: &wgpu::Queue, grid: Option<&ClassicEntityLightGrid>, source: &Source,
    index: usize, surface: &super::OceanSurface) -> RoomLight {
    // The bounding box also covers walls, whose probes are dark.
    bake(device, queue, grid, surface.minimum, surface.maximum, source.enclosed, source.fallback,
        |at| source.masks.contains(index, at).then_some(surface.plane_height))
}

/// The light over water in `minimum..maximum` (xz) whose surface stands at `level`, None beside it.
pub(super) fn bake(device: &wgpu::Device, queue: &wgpu::Queue, grid: Option<&ClassicEntityLightGrid>, minimum: [f32; 2],
    maximum: [f32; 2], enclosed: bool, fallback: [f32; 3], level: impl Fn([f32; 2]) -> Option<f32>) -> RoomLight {
    let span = [0, 1].map(|axis| (maximum[axis] - minimum[axis]).max(1.0));
    let size = span.map(texel_count);
    let mut known = vec![None; size[0] * size[1]];
    for (i, texel) in known.iter_mut().enumerate() {
        let at = [0, 1].map(|axis| minimum[axis]
            + span[axis] * ([i % size[0], i / size[0]][axis] as f32 + 0.5) / size[axis] as f32);
        let Some(level) = level(at) else { continue };
        *texel = grid.and_then(|grid| grid.sample_classic_entity_light(
            crate::scene::jka_position([at[0], level + ABOVE, at[1]])))
            // As `Renderer::water_light` reads the grid.
            .map(|light| std::array::from_fn(|c| ((light.ambient[c]
                + light.directed[c] * light.direction[1].max(0.0)) / 255.0).clamp(0.0, 1.0)));
    }
    let texels = spread(known, size, fallback);
    let alpha = if enclosed { 3u32 << 30 } else { 0 };
    let packed: Vec<u32> = texels.iter().map(|texel| {
        let [r, g, b] = texel.map(|c| (c.clamp(0.0, 1.0) * 1023.0).round() as u32);
        r | g << 10 | b << 20 | alpha
    }).collect();
    use wgpu::util::DeviceExt;
    let view = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
        label: Some("Water room light"),
        size: wgpu::Extent3d { width: size[0] as u32, height: size[1] as u32, depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgb10a2Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
    }, wgpu::util::TextureDataOrder::LayerMajor, bytemuck::cast_slice(&packed)).create_view(&Default::default());
    RoomLight {
        view,
        rect: [minimum[0] / OCEAN_UNITS_PER_METER, minimum[1] / OCEAN_UNITS_PER_METER,
            OCEAN_UNITS_PER_METER / span[0], OCEAN_UNITS_PER_METER / span[1]],
        minimum, maximum, size, texels,
    }
}

/// Fills texels outside the pool from their neighbours, so the filter does not mix walls in at its edge.
fn spread(mut known: Vec<Option<[f32; 3]>>, size: [usize; 2], fallback: [f32; 3]) -> Vec<[f32; 3]> {
    let mean = |values: &mut dyn Iterator<Item = [f32; 3]>| {
        let (sum, count) = values.fold(([0.0f32; 3], 0.0f32), |(sum, count), value|
            (std::array::from_fn(|c| sum[c] + value[c]), count + 1.0));
        (count > 0.0).then(|| sum.map(|c| c / count))
    };
    for _ in 0..2 {
        let from = known.clone();
        for (i, texel) in known.iter_mut().enumerate().filter(|(_, texel)| texel.is_none()) {
            let (x, z) = (i % size[0], i / size[0]);
            *texel = mean(&mut (z.saturating_sub(1)..(z + 2).min(size[1]))
                .flat_map(|z| (x.saturating_sub(1)..(x + 2).min(size[0])).map(move |x| z * size[0] + x))
                .filter_map(|j| from[j]));
        }
    }
    let rest = mean(&mut known.iter().flatten().copied()).unwrap_or(fallback);
    known.into_iter().map(|texel| texel.unwrap_or(rest)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_take_the_light_beside_them() {
        let lit = [0.5, 0.25, 0.0];
        assert_eq!(spread(vec![Some(lit), None, None, None, None], [5, 1], [1.0; 3]), vec![lit; 5]);
        assert_eq!(spread(vec![None; 4], [2, 2], [0.1; 3]), vec![[0.1; 3]; 4]);
    }

    #[test]
    fn texels_follow_the_grid_and_stay_bounded() {
        assert_eq!([0.0, 64.0, 65.0, 1.0e6].map(texel_count), [1, 1, 2, MAX_TEXELS]);
    }
}
