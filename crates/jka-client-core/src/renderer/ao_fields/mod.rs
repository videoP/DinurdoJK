//! Cached, model-space AO fields. Reference: Nathan Reed, GDC 2012,
//! https://www.reedbeta.com/talks/ao-fields/ . No hardware RT required.
//! Receivers are rebuilt from final depth and scene color is multiplied; there is no G-buffer.
//! `bake` makes a field from outward-facing triangles, `casters` collects what is posed where, `pass` draws
//! the fields. Every caster type uses all three.
mod bake;
mod casters;
mod debug;
mod pass;
use crate::renderer::static_ao::types::StaticAoRenderTriangle;
use crate::renderer::{outward_triangle, DynamicModelSurface, StaticPropFrame, TriangleList};
use casters::{AssetId, AssetSource, Casters, PropCasters};
pub use debug::{ao_debug, set_ao_debug, AoDebugView};
pub(in crate::renderer) use debug::DebugWorld;
use glam::{Mat4, Vec3};
use jka_assets::md3::Model;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
};

const MAX_FIELDS: usize = 512;
const MAX_INSTANCES: usize = 512;
pub(in crate::renderer) const MAX_REEF_CASTERS: usize = 128;
const STRENGTH: f32 = 0.8;
const GLM_STRENGTH: f32 = 0.9;
const REEF_STRENGTH: f32 = 0.65;
/// Bones smaller than this in every direction (fingers) draw no field: its padding alone is larger
/// than they are, and a hand full of them costs more than the rest of the body.
const TINY_BONE_UNITS: f32 = 4.0;
/// Distance LOD: a field has full strength out to `FADE_START` of its range, fades to nothing at the range,
/// and costs no pass work beyond it. Range follows r_lodscale (5 = the reference below, clamped 0.25x..2x).
const FADE_START: f32 = 0.6;
const MODEL_RANGE_UNITS: f32 = 2048.0;
pub(in crate::renderer) fn range_scale(lod_scale: f32) -> f32 {
    if lod_scale.is_finite() { (lod_scale / 5.0).clamp(0.25, 2.0) } else { 1.0 }
}
/// Model/mover field range in game units for the current r_lodscale.
pub(in crate::renderer) fn model_range_units(lod_scale: f32) -> f32 { MODEL_RANGE_UNITS * range_scale(lod_scale) }
/// 1 inside `FADE_START * range`, smoothly 0 at `range`.
pub(in crate::renderer) fn distance_fade(distance: f32, range: f32) -> f32 {
    let t = ((distance / range.max(1e-3) - FADE_START) / (1.0 - FADE_START)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// One posed caster whose triangles the world already holds: a `*N` mover or a coral.
pub(in crate::renderer) struct AoCaster {
    pub(in crate::renderer) triangles: TriangleList,
    pub(in crate::renderer) matrix: Mat4,
    pub(in crate::renderer) strength: f32,
}
impl AoCaster {
    /// A mover at full strength; `transform` is its row-major 3x4 `rt_transform`.
    pub(in crate::renderer) fn mover(triangles: TriangleList, transform: [f32; 12]) -> Self {
        Self { triangles, matrix: casters::row_major_matrix(transform), strength: 1.0 }
    }
}
struct GpuField {
    field: bake::Field,
    _texture: wgpu::Texture,
    binding: wgpu::BindGroup,
}
// Hold source Arcs for the lifetime of the pointer-based resident identities.
struct Entry {
    _source: AssetSource,
    gpu: Option<GpuField>,
    seen: u64,
}
struct Pending {
    id: AssetId,
    source: AssetSource,
    rx: mpsc::Receiver<Result<bake::Field, String>>,
}
/// What every field shares, and the passes for the current target formats.
struct Gpu {
    field_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    late: pass::FieldPass,
    /// Stands in for `late` while `r_aoHalfRes` is on.
    half: Option<pass::HalfPass>,
    reef: Option<pass::FieldPass>,
    surfaces: Option<pass::Surfaces>,
}

pub(super) struct AoFields {
    directory: PathBuf,
    gpu: Option<Gpu>,
    entries: HashMap<AssetId, Entry>,
    pending: Option<Pending>,
    props: Option<PropCasters>,
    debug: Option<debug::DebugPass>,
    generation: u64,
}

fn triangles(model: &Model, frame: u32, surfaces: &[u32]) -> Vec<StaticAoRenderTriangle> {
    let mut tris = Vec::new();
    for &index in surfaces {
        let Some(s) = model.surfaces.get(index as usize) else {
            continue;
        };
        let Some(v) = s.frame_vertices(frame as usize) else {
            continue;
        };
        for t in s.indices.chunks_exact(3) {
            if tris.len() >= 250_000 {
                return Vec::new();
            }
            if let (Some(a), Some(b), Some(c)) = (
                v.get(t[0] as usize),
                v.get(t[1] as usize),
                v.get(t[2] as usize),
            ) {
                let area = (Vec3::from_array(b.position) - Vec3::from_array(a.position))
                    .cross(Vec3::from_array(c.position) - Vec3::from_array(a.position));
                if area.length_squared() > 1e-12 {
                    tris.push(StaticAoRenderTriangle {
                        positions: outward_triangle(
                            [a.position, b.position, c.position],
                            [a.normal, b.normal, c.normal],
                        ),
                    });
                }
            }
        }
    }
    tris
}
fn start(id: AssetId, source: AssetSource, directory: PathBuf) -> Option<Pending> {
    let (tx, rx) = mpsc::sync_channel(1);
    let collect: Box<dyn FnOnce() -> Vec<StaticAoRenderTriangle> + Send> = match (&id, &source) {
        (AssetId::Md3 { frame, surfaces, .. }, AssetSource::Md3(model)) => {
            let (model, frame, surfaces) = (Arc::clone(model), *frame, surfaces.clone());
            Box::new(move || triangles(&model, frame, &surfaces))
        }
        (AssetId::Triangles(_), AssetSource::Triangles(parts)) => {
            let parts = parts.clone();
            Box::new(move || parts.iter().flat_map(|part| part.iter())
                .map(|&positions| StaticAoRenderTriangle { positions }).collect())
        }
        _ => unreachable!("AO source and asset identity must match"),
    };
    thread::Builder::new()
        .name("ao-field-bake".into())
        .spawn(move || { let _ = tx.send(bake::load_or_bake(&directory, collect())); })
        .ok()?;
    Some(Pending { id, source, rx })
}

impl Gpu {
    fn new(device: &wgpu::Device, target: pass::Target) -> Self {
        let field_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO field texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("AO field trilinear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let late = pass::FieldPass::new(device, &field_layout, target, MAX_INSTANCES);
        Self { field_layout, sampler, late, half: None, reef: None, surfaces: None }
    }
    fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue, field: bake::Field) -> GpuField {
        let [width, height, depth_or_array_layers] = field.dims;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Cached model AO field"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &field.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AO field binding"),
            layout: &self.field_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        GpuField {
            field,
            _texture: texture,
            binding,
        }
    }
}

/// How far each character is from being upright on its legs: 0 standing or crouching, 1 lying
/// (corpses, ragdolls and knockdowns) or without legs, such as a droid.
fn lying(casters: &Casters, fields: &[Option<&GpuField>]) -> Vec<f32> {
    #[derive(Clone, Default)]
    struct Body { lowest: Option<Vec3>, sum: Vec3, bones: f32 }
    let mut bodies = vec![Body::default(); casters.characters];
    for bone in &casters.placements {
        let (Some(character), Some(field)) = (bone.character, fields[bone.asset]) else { continue; };
        let center = bone.matrix.transform_point3((field.field.min + field.field.max) * 0.5);
        let body = &mut bodies[character];
        if !bone.lower_leg {
            body.sum += center;
            body.bones += 1.0;
        } else if body.lowest.is_none_or(|lowest| center.y < lowest.y) {
            body.lowest = Some(center);
        }
    }
    bodies.into_iter().map(|body| {
        let Some(lowest) = body.lowest else { return 1.0; };
        // The rise from the lowest leg bone to the middle of the body above the knees. A corpse on
        // the steepest walkable slope (45 degrees) still rises less than 0.75.
        let rise = (body.sum / body.bones.max(1.0) - lowest).normalize_or_zero().y;
        let upright = ((rise - 0.75) / 0.15).clamp(0.0, 1.0);
        1.0 - upright * upright * (3.0 - 2.0 * upright)
    }).collect()
}

/// The resident field of each asset.
fn fields<'a>(entries: &'a HashMap<AssetId, Entry>, casters: &Casters) -> Vec<Option<&'a GpuField>> {
    casters.assets.iter().map(|asset| entries.get(&asset.id)?.gpu.as_ref()).collect()
}
/// Each posed character's bounds in render space, from the bones whose fields are resident.
fn character_bounds(casters: &Casters, fields: &[Option<&GpuField>]) -> Vec<Option<(Vec3, Vec3)>> {
    let mut bounds = vec![None; casters.characters];
    for bone in &casters.placements {
        let (Some(character), Some(field)) = (bone.character, fields[bone.asset]) else { continue; };
        let (low, high) = (field.field.min + field.field.padding, field.field.max - field.field.padding);
        // The box of a turned box: its center moved, its half size through the absolute matrix.
        let center = bone.matrix.transform_point3((low + high) * 0.5);
        let half = (high - low) * 0.5;
        let half = bone.matrix.x_axis.truncate().abs() * half.x
            + bone.matrix.y_axis.truncate().abs() * half.y
            + bone.matrix.z_axis.truncate().abs() * half.z;
        let (min, max) = bounds[character].get_or_insert((center - half, center + half));
        *min = min.min(center - half);
        *max = max.max(center + half);
    }
    bounds
}
/// One group per field, from each asset's casters in the order of `fields`.
fn groups<'a>(fields: &[Option<&'a GpuField>], placed: Vec<Vec<pass::Caster>>) -> Vec<(&'a wgpu::BindGroup, Vec<pass::Caster>)> {
    fields.iter().zip(placed).filter(|(_, casters)| !casters.is_empty())
        .filter_map(|(field, casters)| Some((&(*field)?.binding, casters))).collect()
}

impl AoFields {
    pub(super) fn new(base: &Path) -> Self {
        Self {
            directory: jka_assets::pk3::dinurdojk_cache_directory(base).join("ao").join("models"),
            gpu: None,
            entries: HashMap::new(),
            pending: None,
            props: None,
            debug: None,
            generation: 0,
        }
    }

    pub(super) fn disable(&mut self) {
        // Do not detach a new worker on every rapid toggle. At most one bake
        // remains outstanding; it can finish to disk while AO is disabled.
        self.entries.clear();
        self.props = None;
        self.gpu = None;
    }
    /// Replace the scene with the start of the `r_aoDebug` view, before `draw`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn begin_debug(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, world: Option<&DebugWorld<'_>>,
        depth: &wgpu::TextureView, color: &wgpu::TextureView, vp: Mat4, size: (u32, u32), format: wgpu::TextureFormat, samples: u32) {
        let Some(view) = pass::View::new(vp, size) else { return; };
        let target = pass::Target { format, color_samples: 1, depth_samples: samples, step: 1 };
        debug::begin(&mut self.debug, device, encoder, &view, target, world, depth, color);
    }
    /// Corals, drawn into the opaque scene before refraction captures it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_reef(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
        casters: &[AoCaster], depth: &wgpu::TextureView, color: &wgpu::TextureView, resolve: Option<&wgpu::TextureView>,
        vp: Mat4, size: (u32, u32), format: wgpu::TextureFormat, samples: u32) {
        // The late pass owns the cache, the target formats and the bake worker. After a
        // target change it has to run before fields can be used here again.
        let Some(gpu) = self.gpu.as_mut()
            .filter(|gpu| gpu.late.target.format == format && gpu.late.target.depth_samples == samples) else { return; };
        let Some(view) = pass::View::new(vp, size) else { return; };
        // Bound the projected fragment work as well as the instance count: a dense reef at the
        // camera would stack many full-screen fields. Casters come sorted by apparent size.
        let mut remaining = view.pixels();
        let mut reef_casters = Casters::default();
        for caster in casters.iter().take(MAX_REEF_CASTERS) { reef_casters.place(caster, REEF_STRENGTH); }
        let fields = fields(&self.entries, &reef_casters);
        let mut placed = vec![Vec::new(); fields.len()];
        for caster in &reef_casters.placements {
            let Some(field) = fields[caster.asset] else { continue; };
            let Some(drawn) = view.caster(&field.field, caster.matrix, caster.strength, pass::Spared::Nothing) else { continue; };
            let Some(left) = remaining.checked_sub(drawn.pixels()) else { continue; };
            remaining = left;
            placed[caster.asset].push(drawn);
        }
        let groups = groups(&fields, placed);
        if groups.is_empty() { return; }
        let Gpu { reef, field_layout, surfaces, .. } = gpu;
        let reef = reef.get_or_insert_with(|| pass::FieldPass::new(device, field_layout,
            pass::Target { format, color_samples: samples, depth_samples: samples, step: 1 }, MAX_REEF_CASTERS));
        let surfaces = pass::Surfaces::sized(surfaces, device, &view, reef.target);
        reef.draw(device, queue, encoder, None, &view, surfaces, &groups, depth, color, resolve);
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        surfaces: &[DynamicModelSurface],
        static_props: Option<&StaticPropFrame>,
        inline: &[AoCaster],
        reef: &[AoCaster],
        models: crate::ui::AoModels,
        half_res: bool,
        depth: &wgpu::TextureView,
        color: &wgpu::TextureView,
        vp: Mat4,
        eye: Vec3,
        range: f32,
        water: (&[crate::ocean::WaterVolume], &crate::ocean::OceanMasks, f32),
        size: (u32, u32),
        format: wgpu::TextureFormat,
        samples: u32,
    ) {
        let Some(view) = pass::View::new(vp, size) else { return; };
        let dynamic = Casters::posed(surfaces, inline);
        if static_props.is_none_or(|frame| self.props.as_ref().is_some_and(|props| !props.belongs_to(frame))) {
            self.props = None;
        }
        let props = static_props.map(|frame| self.props.get_or_insert_with(|| PropCasters::new(frame)).visible(frame));
        // What poses every frame first, so that a map full of props cannot crowd out its players.
        let sources: Vec<(&Casters, Vec<usize>)> = std::iter::once((&dynamic, (0..dynamic.placements.len()).collect()))
            .chain(props).filter(|(_, order)| !order.is_empty()).collect();
        if sources.is_empty() && reef.is_empty() {
            return;
        }
        let target = pass::Target { format, color_samples: 1, depth_samples: samples, step: 1 };
        if self.gpu.as_ref().is_none_or(|gpu| gpu.late.target != target) {
            // Resident fields are bound with the old layout.
            self.entries.clear();
            self.gpu = Some(Gpu::new(device, target));
        }
        let gpu = self.gpu.as_mut().unwrap();
        self.generation = self.generation.wrapping_add(1);
        if let Some(pending) = self.pending.take() {
            match pending.rx.try_recv() {
                Ok(result) => {
                    let field = match result {
                        Ok(field) => Some(gpu.upload(device, queue, field)),
                        Err(e) => {
                            eprintln!("AO FIELDS: {e}");
                            None
                        }
                    };
                    if self.entries.len() >= MAX_FIELDS {
                        if let Some(old) = self
                            .entries
                            .iter()
                            .min_by_key(|(_, e)| e.seen)
                            .map(|(k, _)| k.clone())
                        {
                            self.entries.remove(&old);
                        }
                    }
                    self.entries.insert(
                        pending.id,
                        Entry {
                            _source: pending.source,
                            gpu: field,
                            seen: self.generation,
                        },
                    );
                }
                Err(mpsc::TryRecvError::Empty) => self.pending = Some(pending),
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.entries.len() < MAX_FIELDS {
                        self.entries.insert(
                            pending.id,
                            Entry {
                                _source: pending.source,
                                gpu: None,
                                seen: self.generation,
                            },
                        );
                    }
                }
            }
        }
        let mut missing: Option<(AssetId, AssetSource)> = None;
        let mut missing_first = false;
        for (casters, order) in &sources {
            let mut used = vec![false; casters.assets.len()];
            for &index in order { used[casters.placements[index].asset] = true; }
            for (asset, _) in casters.assets.iter().zip(used).filter(|(_, used)| *used) {
                if let Some(entry) = self.entries.get_mut(&asset.id) {
                    entry.seen = self.generation;
                } else if self.pending.is_none() && (missing.is_none() || (asset.character && !missing_first)) {
                    // Still only launch one background bake. Character fields are numerous
                    // and would otherwise queue behind every prop's bake.
                    missing_first = asset.character;
                    missing = Some((asset.id.clone(), asset.source.clone()));
                }
            }
        }
        // The reef's early pass uses the same resident fields; only schedule
        // missing templates after ordinary model/mover requests have priority.
        for caster in reef {
            let id=AssetId::of(&caster.triangles);
            if let Some(entry)=self.entries.get_mut(&id) { entry.seen=self.generation; }
            else if missing.is_none() && self.pending.is_none() {
                missing=Some((id,AssetSource::Triangles(vec![Arc::clone(&caster.triangles)])));
            }
        }
        if let Some((id, source)) = missing {
            if self.entries.len() < MAX_FIELDS
                || self.entries.values().any(|e| e.seen != self.generation)
            {
                self.pending = start(id, source, self.directory.clone());
            }
        }
        let lying = if models == crate::ui::AoModels::LowerLegs {
            lying(&dynamic, &fields(&self.entries, &dynamic))
        } else {
            Vec::new()
        };
        let characters = if matches!(models, crate::ui::AoModels::Clean | crate::ui::AoModels::LowerLegs) {
            character_bounds(&dynamic, &fields(&self.entries, &dynamic))
        } else {
            Vec::new()
        };
        // The overlap view counts boxes on the scene itself, at full resolution.
        let half_res = half_res && ao_debug() != AoDebugView::Overlap;
        let view = if half_res { view.halved() } else { view };
        let mut drawn = Vec::new();
        let mut remaining = MAX_INSTANCES;
        for (casters, order) in &sources {
            let fields = fields(&self.entries, casters);
            let mut placed = vec![Vec::new(); fields.len()];
            for &index in order {
                let caster = &casters.placements[index];
                let Some(field) = fields[caster.asset] else { continue; };
                if remaining == 0 { break; }
                let f = &field.field;
                let mut strength = caster.strength;
                if let Some(character) = caster.character {
                    if (f.max - f.min - 2.0 * f.padding).max_element() < TINY_BONE_UNITS { continue; }
                    if !caster.lower_leg { strength *= lying.get(character).copied().unwrap_or(1.0); }
                    if strength <= 0.0 { continue; }
                }
                // Distance LOD: nearest point of the field's bounding sphere to the eye, plus the
                // water crossed on the way (clearer water adds less; air and beaches add none).
                let center = caster.matrix.transform_point3((f.min + f.max) * 0.5);
                let radius = (f.max - f.min).length() * 0.5 * caster.matrix.x_axis.truncate().length().max(1e-3);
                let in_water = crate::ocean::optics::water_path_length(eye.to_array(), center.to_array(), water.0, water.1);
                let distance = ((center - eye).length() - radius).max(0.0) + in_water * water.2;
                let fade = distance_fade(distance, range);
                if fade <= 0.0 { continue; }
                let spared = if let Some(&Some((min, max))) = caster.character.and_then(|character| characters.get(character)) {
                    pass::Spared::Character(min, max)
                } else if models != crate::ui::AoModels::Full && casters.assets[caster.asset].is_prop() {
                    pass::Spared::Caster
                } else {
                    pass::Spared::Nothing
                };
                if let Some(caster_on_screen) = view.caster(f, caster.matrix, strength * fade, spared) {
                    placed[caster.asset].push(caster_on_screen);
                    remaining -= 1;
                }
            }
            drawn.extend(groups(&fields, placed));
        }
        if !half_res { gpu.half = None; }
        if drawn.is_empty() { return; }
        if half_res {
            gpu.half.get_or_insert_with(|| pass::HalfPass::new(device, &gpu.field_layout, target, MAX_INSTANCES))
                .draw(device, queue, encoder, &view, &drawn, depth, color);
            return;
        }
        let surfaces = pass::Surfaces::sized(&mut gpu.surfaces, device, &view, gpu.late.target);
        let overlap = (ao_debug() == AoDebugView::Overlap).then_some(&gpu.field_layout);
        gpu.late.draw(device, queue, encoder, overlap, &view, surfaces, &drawn, depth, color, None);
    }
}
