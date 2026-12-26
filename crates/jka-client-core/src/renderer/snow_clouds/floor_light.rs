//! Light of the ground fog: the lightmap under it, as grass takes it at its roots.
//! The pages are the ones the world draws with, so relit and dimmed maps count too.
//! The upward lightmapped triangles are drawn from above into a texture that covers the
//! fog's window, then softened. See ground_fog_light.slang.
use super::{bind, color_pass, linear_sampler, pipeline, sampler, texture, uniform, PassDesc};
use crate::renderer::{environment::snow::spawn_snow_shell_job, textures::GpuImage, StaticAoLightmapTriangle, Vec2, Vec3};
use std::{collections::BTreeMap, ops::Range, sync::{mpsc, Arc}};
use wgpu::util::DeviceExt;

const SOURCE: &str = include_str!(concat!(env!("DJK_SHADER_DIR"), "/djk_slang/effects/ground_fog_light.slang"));
const FLOOR_BINDINGS: &[u32] = &[0, 1, 2, 4];
const SOFT_BINDINGS: &[u32] = &[0, 2, 3, 4, 5];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const FLOOR_SIDE: u32 = 256;
const SOFT_SIDE: u32 = 128;
/// Triangles are drawn in blocks of this many map units.
const BLOCK: f32 = 1024.0;
/// Least upward part of a floor's normal.
const FLOOR_NORMAL: f32 = 0.35;
/// Seconds after which it is drawn again without the player moving: the lightmaps and
/// the light grid may have changed.
const REFRESH: f32 = 0.25;

type Vertex = [f32; 5];
const VERTICES: &[Option<wgpu::VertexBufferLayout>] = &[Some(wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
})];

/// Triangles of one lightmap page in one block of the map.
struct Block {
    page: usize,
    vertices: Range<u32>,
    low: Vec2,
    high: Vec2,
}

struct Floors {
    vertices: wgpu::Buffer,
    blocks: Vec<Block>,
}

pub(super) struct FloorPipelines {
    floor: wgpu::RenderPipeline,
    soft: wgpu::RenderPipeline,
}

pub(super) struct FloorLight {
    floor_layout: wgpu::BindGroupLayout,
    soft_layout: wgpu::BindGroupLayout,
    floor_view: wgpu::TextureView,
    soft_view: wgpu::TextureView,
    soft_group: wgpu::BindGroup,
    clamp: wgpu::Sampler,
    floors: Option<Floors>,
    job: Option<mpsc::Receiver<Floors>>,
    asked: bool,
    age: f32,
}

impl FloorLight {
    /// `window` starts with the fog's window; `grid` is its light grid texture.
    pub fn new(device: &wgpu::Device, window: &wgpu::Buffer, grid: &wgpu::TextureView) -> Self {
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(
            &wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        let floor_layout = layout("JKA ground fog floor light", &[uniform(0), texture(1), texture(2), sampler(4)]);
        let soft_layout = layout("JKA ground fog soft light", &[uniform(0), texture(2), texture(3), sampler(4), sampler(5)]);
        let target = |label, side| device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label), size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        }).create_view(&Default::default());
        let floor_view = target("JKA ground fog floor light", FLOOR_SIDE);
        let soft_view = target("JKA ground fog soft light", SOFT_SIDE);
        let clamp = linear_sampler(device, wgpu::AddressMode::ClampToEdge);
        let repeat = linear_sampler(device, wgpu::AddressMode::Repeat);
        let soft_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA ground fog soft light"), layout: &soft_layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: window.as_entire_binding() },
                bind(2, &floor_view), bind(3, grid),
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&clamp) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&repeat) },
            ],
        });
        Self { floor_layout, soft_layout, floor_view, soft_view, soft_group, clamp, floors: None, job: None, asked: false, age: REFRESH }
    }

    pub fn view(&self) -> &wgpu::TextureView { &self.soft_view }

    pub fn layouts(&self) -> [&wgpu::BindGroupLayout; 2] { [&self.floor_layout, &self.soft_layout] }

    pub fn pipelines(device: &wgpu::Device, [floor, soft]: [&wgpu::PipelineLayout; 2]) -> Result<FloorPipelines, String> {
        let desc = |entries, bindings, layout, vertices| PassDesc {
            source: SOURCE, entries, bindings, layout, vertices, format: FORMAT, blend: None, cull: None, samples: 1,
        };
        Ok(FloorPipelines {
            floor: pipeline(device, desc(["floor_light_vs", "floor_light_fs"], FLOOR_BINDINGS, floor, VERTICES))?,
            soft: pipeline(device, desc(["floor_soft_vs", "floor_soft_fs"], SOFT_BINDINGS, soft, &[]))?,
        })
    }

    /// Sorts the map's floors on a worker, once.
    pub fn prepare(&mut self, device: &wgpu::Device, triangles: Option<&Arc<Vec<StaticAoLightmapTriangle>>>, dt: f32) {
        self.age += dt;
        if let Some(floors) = self.job.as_ref().and_then(|job| job.try_recv().ok()) {
            self.floors = Some(floors);
            self.job = None;
            self.age = REFRESH;
        }
        let Some(triangles) = triangles.filter(|_| !self.asked) else { return };
        self.asked = true;
        let (tx, rx) = mpsc::channel();
        let (device, triangles) = (device.clone(), Arc::clone(triangles));
        spawn_snow_shell_job(move || {
            let (vertices, blocks) = sort_floors(&triangles);
            if vertices.is_empty() { return; }
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA ground fog floors"), contents: bytemuck::cast_slice(&vertices), usage: wgpu::BufferUsages::VERTEX,
            });
            let _ = tx.send(Floors { vertices, blocks });
        });
        self.job = Some(rx);
    }

    /// Draws the light of the window at `corner` if it `changed` or is old. No `pages`:
    /// the light grid alone.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, pipelines: &FloorPipelines,
        window: &wgpu::Buffer, ground: &wgpu::TextureView, pages: Option<&[GpuImage]>, corner: Vec2, side: f32, changed: bool,
    ) {
        if !changed && self.age < REFRESH { return; }
        self.age = 0.0;
        {
            let mut pass = color_pass(encoder, "JKA ground fog floor light", &self.floor_view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            if let (Some(floors), Some(pages)) = (&self.floors, pages) {
                pass.set_pipeline(&pipelines.floor);
                pass.set_vertex_buffer(0, floors.vertices.slice(..));
                let mut bound = None;
                for block in &floors.blocks {
                    if block.low.cmpgt(corner + side).any() || block.high.cmplt(corner).any() { continue; }
                    let Some(page) = pages.get(block.page) else { continue };
                    if bound != Some(block.page) {
                        bound = Some(block.page);
                        pass.set_bind_group(0, &device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("JKA ground fog floor light"), layout: &self.floor_layout, entries: &[
                                wgpu::BindGroupEntry { binding: 0, resource: window.as_entire_binding() },
                                bind(1, ground), bind(2, &page.view),
                                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                            ],
                        }), &[]);
                    }
                    pass.draw(block.vertices.clone(), 0..1);
                }
            }
        }
        let mut pass = color_pass(encoder, "JKA ground fog soft light", &self.soft_view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&pipelines.soft);
        pass.set_bind_group(0, &self.soft_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The triangles one can stand on, by lightmap page and block.
fn sort_floors(triangles: &[StaticAoLightmapTriangle]) -> (Vec<Vertex>, Vec<Block>) {
    let mut sorted = BTreeMap::<(usize, i32, i32), Vec<Vertex>>::new();
    for triangle in triangles {
        let [a, b, c] = triangle.positions.map(Vec3::from_array);
        let normal = (b - a).cross(c - a).normalize_or_zero();
        let up = triangle.normals.iter().map(|normal| normal[1]).sum::<f32>();
        if normal.y.abs() < FLOOR_NORMAL || up <= 0.0 { continue; }
        let centre = (a + b + c) / 3.0 / BLOCK;
        let corners = (0..3).map(|i| {
            let ([x, y, z], [u, v]) = (triangle.positions[i], triangle.uvs[i]);
            [x, y, z, u, v]
        });
        sorted.entry((triangle.texture, centre.x.floor() as i32, centre.z.floor() as i32)).or_default().extend(corners);
    }
    let mut vertices = Vec::new();
    let blocks = sorted.into_iter().map(|((page, ..), block)| {
        let start = vertices.len() as u32;
        let at = |v: &Vertex| Vec2::new(v[0], v[2]);
        let low = block.iter().map(at).fold(Vec2::INFINITY, Vec2::min);
        let high = block.iter().map(at).fold(Vec2::NEG_INFINITY, Vec2::max);
        vertices.extend(block);
        Block { page, vertices: start..vertices.len() as u32, low, high }
    }).collect();
    (vertices, blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_floors_are_kept_and_sorted_by_page() {
        let triangle = |texture, positions, normal| StaticAoLightmapTriangle {
            material: 0, texture, owner: 0, patch_group: 0, positions, normals: [normal; 3], uvs: [[0.5, 0.25]; 3],
        };
        let flat = [[0.0, 8.0, 0.0], [64.0, 8.0, 0.0], [0.0, 8.0, 64.0]];
        let wall = [[0.0, 0.0, 0.0], [64.0, 0.0, 0.0], [0.0, 64.0, 0.0]];
        let up = [0.0, 1.0, 0.0];
        let (vertices, blocks) = sort_floors(&[
            triangle(3, flat, up), triangle(1, flat, up), triangle(1, flat, [0.0, -1.0, 0.0]), triangle(1, wall, [0.0, 0.0, 1.0]),
        ]);
        assert_eq!(vertices.len(), 6);
        assert_eq!(blocks.iter().map(|block| block.page).collect::<Vec<_>>(), [1, 3]);
        assert_eq!((blocks[0].low, blocks[0].high), (Vec2::ZERO, Vec2::splat(64.0)));
    }
}
