//! Resident `misc_model_static` props (`r_staticMd3Buffer`).
//!
//! The front of the dynamic model vertex buffer keeps every placed prop surface, already lit, for as
//! long as the presenter's set lives. Nothing is re-packed while the light on it stays the same. In
//! front of the dynamic indices sits one list with only the visible surfaces, in the presenter's draw
//! order, so props sharing a texture still become one draw. Both live in the shared buffers because
//! every model pass already draws ranges out of them.
use super::types::{add_entity_dlights, sample_entity_base_light, EntityDlight, EntityMapGrade, EntitySunRelight, EntityWeatherLight};
use crate::renderer::{
    scene, DynamicModelVertex, EntityAmbientLightingMode, StaticPropFrame, StaticPropSet,
};
use glam::Vec3;
use std::{collections::HashMap, ops::Range, sync::Arc};

/// Dirty surfaces this many vertices apart share one buffer write; what lies between is lit again.
const MERGE_GAP_VERTICES: u32 = 256;
/// Past this many writes the gap doubles until they fit.
const MAX_WRITES: usize = 64;

type Light = scene::ClassicEntityLight;

/// What the props' light depends on this frame.
pub(super) struct StaticPropLight<'a> {
    pub grid: Option<&'a scene::ClassicEntityLightGrid>,
    pub mode: EntityAmbientLightingMode,
    pub linear: bool,
    pub relight: Option<EntitySunRelight>,
    pub weather: Option<&'a EntityWeatherLight>,
    pub map_grade: Option<EntityMapGrade>,
    pub dlights: &'a [EntityDlight],
}

/// Everything but the dynamic lights: a change re-samples each prop's base light.
#[derive(PartialEq)]
struct LightKey {
    grid: Option<scene::EntityLightGridStamp>,
    mode: EntityAmbientLightingMode,
    linear: bool,
    relight: Option<EntitySunRelight>,
    weather: Option<EntityWeatherLight>,
    map_grade: Option<EntityMapGrade>,
}

/// Surfaces lit alike: one prop's, normally.
struct Group {
    origin: Option<[f32; 3]>,
    authored: bool,
    min_light: bool,
    base: Option<Light>,
    base_serial: u64,
    light: Option<Light>,
    light_serial: u64,
}

struct Slot {
    group: u32,
    /// Position in `layout`, the vertex order.
    position: u32,
    first_vertex: u32,
    /// Range in `indices`.
    first_index: u32,
    index_count: u32,
    /// The light in the GPU copy; None when there is none yet.
    baked: Option<Option<Light>>,
}

/// Consecutive visible surfaces that draw as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    /// A surface of the set with this run's texture and state.
    pub surface: u32,
    pub first_index: u32,
    pub index_count: u32,
}

#[derive(Default)]
pub(in crate::renderer) struct StaticPropBuffer {
    /// Held so a recycled address can never look like the previous frame's Arc.
    frame: Option<Arc<StaticPropFrame>>,
    merge: bool,
    slots: Vec<Slot>,
    layout: Vec<u32>,
    groups: Vec<Group>,
    vertex_len: u32,
    /// Every surface's indices, already offset to its resident vertices.
    indices: Vec<u32>,
    visible_indices: Vec<u32>,
    /// `visible_indices` from here on is not on the GPU yet.
    index_dirty_from: Option<usize>,
    runs: Vec<Run>,
    visible_changed: bool,
    key: Option<LightKey>,
    key_serial: u64,
    dlights: Vec<EntityDlight>,
    light_serial: u64,
    buffers: Option<(wgpu::Buffer, wgpu::Buffer)>,
    dirty: Vec<u32>,
    scratch: Vec<DynamicModelVertex>,
}

/// Whether relighting from `a` to `b` cannot be seen. The bound is exact for any normal, and it is
/// against the light in the buffer, so small changes cannot add up. Byte light is a display value;
/// linear light needs the tighter limit because the display curve is steep near black.
fn same_light(a: Option<&Light>, b: Option<&Light>) -> bool {
    let (a, b) = match (a, b) {
        (None, None) => return true,
        (Some(a), Some(b)) => (a, b),
        _ => return false,
    };
    if a.byte_modulate != b.byte_modulate { return false; }
    let limit = if a.byte_modulate { 0.125 } else { 0.01 };
    let facing = |direction: [f32; 3], amount: f32| Vec3::from_array(direction) * amount;
    (0..3).all(|c| {
        let change = (a.ambient[c] - b.ambient[c]).abs()
            + (facing(a.direction, a.directed[c]) - facing(b.direction, b.directed[c])).length()
            + (facing(a.sun_direction, a.sun_directed[c]) - facing(b.sun_direction, b.sun_directed[c])).length();
        // Written so that NaN counts as a change.
        change <= limit
    })
}

/// Group sorted layout positions into runs whose gaps are at most `gap` vertices.
fn write_spans(dirty: &[u32], first_vertex: impl Fn(u32) -> u32, end_vertex: impl Fn(u32) -> u32, mut gap: u32) -> Vec<Range<u32>> {
    loop {
        let mut spans: Vec<Range<u32>> = Vec::new();
        for &position in dirty {
            match spans.last_mut() {
                Some(span) if first_vertex(position) - end_vertex(span.end - 1) <= gap => span.end = position + 1,
                _ => spans.push(position..position + 1),
            }
        }
        if spans.len() <= MAX_WRITES { return spans; }
        gap = gap.saturating_mul(2);
    }
}

impl StaticPropBuffer {
    /// Vertices in front of the dynamic ones.
    pub fn vertex_base(&self) -> u32 { self.vertex_len }

    /// Indices in front of the dynamic ones. Room for every surface, so turning the camera never
    /// moves the dynamic stream.
    pub fn index_base(&self) -> u32 { self.indices.len() as u32 }

    pub(super) fn runs(&self) -> &[Run] { &self.runs }

    /// Take this frame's props. Touches no GPU state.
    pub fn sync(&mut self, frame: Option<&Arc<StaticPropFrame>>, merge: bool) {
        let Some(frame) = frame.filter(|frame| !frame.set.surfaces.is_empty()) else {
            // Frees the CPU side; the GPU region belongs to the dynamic stream again.
            if self.frame.is_some() { *self = Self::default(); }
            return;
        };
        let same_set = self.frame.as_ref().is_some_and(|last| Arc::ptr_eq(&last.set, &frame.set));
        if !same_set { self.install(&frame.set); }
        if same_set && self.merge == merge && self.frame.as_ref().is_some_and(|last| Arc::ptr_eq(last, frame)) {
            return;
        }
        // Everything up to the first difference stays where it is.
        let mut kept = 0;
        if let Some(last) = self.frame.as_ref().filter(|_| same_set) {
            for (a, b) in last.visible.iter().zip(&frame.visible) {
                if a != b { break; }
                kept += 1;
            }
        }
        let start: usize = frame.visible[..kept].iter().map(|&index| self.slots[index as usize].index_count as usize).sum();
        self.visible_indices.truncate(start);
        for &index in &frame.visible[kept..] {
            let slot = &self.slots[index as usize];
            self.visible_indices.extend_from_slice(
                &self.indices[slot.first_index as usize..(slot.first_index + slot.index_count) as usize]);
        }
        if start < self.visible_indices.len() {
            self.index_dirty_from = Some(self.index_dirty_from.map_or(start, |from| from.min(start)));
        } else if self.index_dirty_from.is_some_and(|from| from >= start) {
            self.index_dirty_from = None;
        }
        self.build_runs(frame, merge);
        self.visible_changed = true;
        self.merge = merge;
        self.frame = Some(Arc::clone(frame));
    }

    fn build_runs(&mut self, frame: &StaticPropFrame, merge: bool) {
        self.runs.clear();
        let mut first_index = 0;
        for &index in &frame.visible {
            let surface = &frame.set.surfaces[index as usize].surface;
            let index_count = surface.indices.len() as u32;
            let joins = merge && self.runs.last().is_some_and(|run| {
                let last = &frame.set.surfaces[run.surface as usize].surface;
                last.texture.as_ref().map(Arc::as_ptr) == surface.texture.as_ref().map(Arc::as_ptr)
                    && last.alpha_mode == surface.alpha_mode
                    && last.authored_glow == surface.authored_glow
                    && last.wireframe_class == surface.wireframe_class
                    && last.entity_num == surface.entity_num
            });
            match self.runs.last_mut().filter(|_| joins) {
                Some(run) => run.index_count += index_count,
                None => self.runs.push(Run { surface: index, first_index, index_count }),
            }
            first_index += index_count;
        }
    }

    fn install(&mut self, set: &StaticPropSet) {
        *self = Self::default();
        let mut groups = HashMap::new();
        for prop in &set.surfaces {
            let surface = &prop.surface;
            // Additive stages bypass the light grid and dynamic lights on the CPU path too.
            let origin = surface.lighting_origin.filter(|_| super::prepare::classic_light_alpha_allowed(surface.alpha_mode));
            let key = (origin.map(|origin| origin.map(f32::to_bits)),
                surface.authored_lighting, surface.min_light);
            let group = *groups.entry(key).or_insert_with(|| {
                self.groups.push(Group {
                    origin, authored: surface.authored_lighting, min_light: surface.min_light,
                    base: None, base_serial: 0, light: None, light_serial: 0,
                });
                self.groups.len() as u32 - 1
            });
            self.slots.push(Slot { group, position: 0, first_vertex: 0, first_index: 0,
                index_count: surface.indices.len() as u32, baked: None });
        }
        // One LOD at a time, each prop's surfaces together: what is seen and relit together lies together.
        self.layout = (0..set.surfaces.len() as u32).collect();
        self.layout.sort_by_key(|&index| (set.surfaces[index as usize].lod, self.slots[index as usize].group, index));
        for (position, &index) in self.layout.iter().enumerate() {
            let surface = &set.surfaces[index as usize].surface;
            let slot = &mut self.slots[index as usize];
            slot.position = position as u32;
            slot.first_vertex = self.vertex_len;
            slot.first_index = self.indices.len() as u32;
            self.indices.extend(surface.indices.iter().map(|index| slot.first_vertex + index));
            self.vertex_len += surface.vertices.len() as u32;
        }
    }

    /// Bring the resident region up to date. Returns the vertex and index bytes written.
    pub(super) fn upload(
        &mut self,
        queue: &wgpu::Queue,
        vertex_buffer: &wgpu::Buffer,
        index_buffer: &wgpu::Buffer,
        light: &StaticPropLight,
    ) -> (u64, u64) {
        let Some(frame) = self.frame.clone() else { return (0, 0) };
        let (vertices_lost, indices_lost) = self.buffers.as_ref()
            .map_or((true, true), |(vertices, indices)| (vertices != vertex_buffer, indices != index_buffer));
        if vertices_lost || indices_lost {
            self.buffers = Some((vertex_buffer.clone(), index_buffer.clone()));
        }
        if indices_lost { self.index_dirty_from = Some(0); }
        let mut index_bytes = 0;
        if let Some(from) = self.index_dirty_from.take().filter(|&from| from < self.visible_indices.len()) {
            let bytes = bytemuck::cast_slice(&self.visible_indices[from..]);
            queue.write_buffer(index_buffer, from as u64 * 4, bytes);
            index_bytes = bytes.len() as u64;
        }

        if vertices_lost {
            for slot in &mut self.slots { slot.baked = None; }
        }
        let light_changed = self.update_light_key(light);
        let visible_changed = std::mem::take(&mut self.visible_changed);
        if !(light_changed || vertices_lost || visible_changed) {
            return (0, index_bytes);
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        dirty.clear();
        for &index in &frame.visible {
            let group_light = self.group_light(self.slots[index as usize].group, light);
            let slot = &self.slots[index as usize];
            if slot.baked.as_ref().is_none_or(|baked| !same_light(baked.as_ref(), group_light.as_ref())) {
                dirty.push(slot.position);
            }
        }
        dirty.sort_unstable();
        let first = |position: u32| self.slots[self.layout[position as usize] as usize].first_vertex;
        let end = |position: u32| self.layout.get(position as usize + 1)
            .map_or(self.vertex_len, |&next| self.slots[next as usize].first_vertex);
        let spans = write_spans(&dirty, first, end, MERGE_GAP_VERTICES);
        let mut scratch = std::mem::take(&mut self.scratch);
        let mut vertex_bytes = 0;
        for span in spans {
            scratch.clear();
            let first_vertex = self.slots[self.layout[span.start as usize] as usize].first_vertex;
            for position in span {
                let index = self.layout[position as usize] as usize;
                let group_light = self.group_light(self.slots[index].group, light);
                super::prepare::append_classic_lit_vertices(
                    &mut scratch, &frame.set.surfaces[index].surface.vertices, group_light);
                self.slots[index].baked = Some(group_light);
            }
            let bytes = bytemuck::cast_slice(&scratch);
            queue.write_buffer(vertex_buffer, u64::from(first_vertex) * std::mem::size_of::<DynamicModelVertex>() as u64, bytes);
            vertex_bytes += bytes.len() as u64;
        }
        self.scratch = scratch;
        self.dirty = dirty;
        (vertex_bytes, index_bytes)
    }

    /// Whether any prop's light may differ from the last upload.
    fn update_light_key(&mut self, light: &StaticPropLight) -> bool {
        let key = LightKey {
            grid: light.grid.map(scene::ClassicEntityLightGrid::stamp),
            mode: light.mode,
            linear: light.linear,
            // A grid that already carries the relit probes ignores this; its stamp covers them.
            relight: light.relight.filter(|_| light.grid.is_some_and(|grid| !grid.sun_relight_cached())),
            weather: light.weather.cloned(),
            map_grade: light.map_grade,
        };
        let key_changed = self.key.as_ref() != Some(&key);
        if key_changed {
            self.key = Some(key);
            self.key_serial += 1;
        }
        let dlights_changed = self.dlights != light.dlights;
        if dlights_changed {
            self.dlights.clear();
            self.dlights.extend_from_slice(light.dlights);
        }
        if key_changed || dlights_changed { self.light_serial += 1; }
        key_changed || dlights_changed
    }

    /// The same light the per-frame path computes for a surface of this group (`prepare`).
    fn group_light(&mut self, group: u32, light: &StaticPropLight) -> Option<Light> {
        let (key_serial, light_serial) = (self.key_serial, self.light_serial);
        let group = &mut self.groups[group as usize];
        if group.light_serial == light_serial { return group.light; }
        let lit = light.mode == EntityAmbientLightingMode::BspLightgridClassic
            || (group.authored && light.mode == EntityAmbientLightingMode::Off);
        let source = light.grid.zip(group.origin).filter(|_| lit);
        if group.base_serial != key_serial {
            group.base_serial = key_serial;
            group.base = source.and_then(|(grid, origin)| sample_entity_base_light(grid, origin, light.relight, light.weather, light.map_grade.as_ref()));
        }
        group.light_serial = light_serial;
        group.light = group.base;
        if let (Some(result), Some((grid, origin))) = (group.light.as_mut(), source) {
            add_entity_dlights(result, Vec3::from_array(scene::render_position(origin)), light.dlights);
            result.byte_modulate = !light.linear;
            if group.min_light { grid.add_min_light(result); }
        }
        group.light
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::{DynamicModelAlphaMode, DynamicModelSurface, DynamicWireframeClass, ModelGeometrySource};

    fn surface(origin: f32, alpha_mode: DynamicModelAlphaMode) -> DynamicModelSurface {
        DynamicModelSurface {
            min_light: false, geometry_source: ModelGeometrySource::Md3, authored_lighting: false,
            material_trace: None, entity_num: 1023, wireframe_class: DynamicWireframeClass::Entity,
            raster_visible: true, portal_only: false,
            vertices: Arc::new((0..3).map(|i| DynamicModelVertex {
                foliage_wind: 0.0, position: [origin + i as f32, 2.0, 3.0], normal: [0.0, 1.0, 0.0],
                uv: [0.0; 2], color: [1.0; 4], depth_hack: 0.0, water_wetness: 0.0,
            }).collect()),
            indices: Arc::new(vec![0, 2, 1]),
            lighting_origin: Some([origin, 0.0, 0.0]),
            rt_rigid: None, ao_glm: None, rt_skinned_key: None, ghoul2_gpu: None,
            cloth_gpu: None, fx_gpu_sprites: None, authored_glow: false, texture: None, alpha_mode,
        }
    }

    fn set() -> Arc<StaticPropSet> {
        use DynamicModelAlphaMode::{Mask, Opaque};
        // Draw order mixes the LODs; the vertices do not.
        Arc::new(StaticPropSet::new([
            (surface(0.0, Opaque), 0), (surface(0.0, Opaque), 1), (surface(50.0, Opaque), 0),
            (surface(50.0, Opaque), 1), (surface(90.0, Mask), 0),
        ]))
    }

    /// The vertex positions each visible index resolves to.
    fn drawn(buffer: &StaticPropBuffer, set: &StaticPropSet) -> Vec<f32> {
        let vertices: Vec<f32> = buffer.layout.iter()
            .flat_map(|&index| set.surfaces[index as usize].surface.vertices.iter().map(|v| v.position[0])).collect();
        buffer.visible_indices.iter().map(|&index| vertices[index as usize]).collect()
    }

    #[test]
    fn visible_list_follows_draw_order_and_merges_like_the_ordinary_path() {
        let set = set();
        let mut buffer = StaticPropBuffer::default();
        let frame = |visible: Vec<u32>| Some(Arc::new(StaticPropFrame::new(Arc::clone(&set), visible)));
        buffer.sync(frame(vec![0, 2, 4]).as_ref(), true);
        assert_eq!((buffer.vertex_base(), buffer.index_base()), (15, 15));
        assert_eq!(drawn(&buffer, &set), [0.0, 2.0, 1.0, 50.0, 52.0, 51.0, 90.0, 92.0, 91.0]);
        assert_eq!(buffer.runs(), [
            Run { surface: 0, first_index: 0, index_count: 6 },
            Run { surface: 4, first_index: 6, index_count: 3 },
        ]);
        assert_eq!(buffer.index_dirty_from, Some(0));

        // Only the part after the first difference is written again, and the region keeps its size.
        buffer.index_dirty_from = None;
        buffer.sync(frame(vec![0, 3, 4]).as_ref(), true);
        assert_eq!(buffer.index_dirty_from, Some(3));
        assert_eq!(drawn(&buffer, &set), [0.0, 2.0, 1.0, 50.0, 52.0, 51.0, 90.0, 92.0, 91.0]);
        assert_eq!((buffer.vertex_base(), buffer.index_base()), (15, 15));

        // A shorter list with the same start needs no write.
        buffer.index_dirty_from = None;
        buffer.sync(frame(vec![0]).as_ref(), true);
        assert_eq!((buffer.index_dirty_from, buffer.visible_indices.len()), (None, 3));

        buffer.sync(frame(vec![0, 2]).as_ref(), false);
        assert_eq!(buffer.runs().len(), 2, "batching off keeps one draw per surface");
        buffer.sync(None, true);
        assert_eq!((buffer.vertex_base(), buffer.index_base(), buffer.runs().len()), (0, 0, 0));
    }

    #[test]
    fn relighting_ignores_only_invisible_changes() {
        let light = |ambient: f32, byte_modulate| Light {
            ambient: [ambient; 3], directed: [80.0; 3], direction: [0.0, 1.0, 0.0], byte_modulate, ..Default::default()
        };
        let base = light(40.0, true);
        assert!(same_light(Some(&base), Some(&light(40.1, true))));
        assert!(!same_light(Some(&base), Some(&light(40.2, true))));
        assert!(!same_light(Some(&light(40.0, false)), Some(&light(40.1, false))));
        assert!(!same_light(Some(&base), Some(&light(40.0, false))));
        assert!(!same_light(Some(&base), Some(&light(f32::NAN, true))));
        assert!(!same_light(Some(&base), None));
        let turned = Light { direction: [1.0, 0.0, 0.0], ..base };
        assert!(!same_light(Some(&base), Some(&turned)));
    }

    #[test]
    fn write_spans_join_neighbours_and_stay_bounded() {
        // 10 vertices per surface.
        let spans = |dirty: &[u32], gap| write_spans(dirty, |p| p * 10, |p| (p + 1) * 10, gap);
        assert_eq!(spans(&[0, 1, 3, 9], 10), [0..4, 9..10]);
        assert_eq!(spans(&[], 10), Vec::<Range<u32>>::new());
        let scattered: Vec<u32> = (0..400).map(|i| i * 3).collect();
        assert!(spans(&scattered, 1).len() <= MAX_WRITES);
    }
}
