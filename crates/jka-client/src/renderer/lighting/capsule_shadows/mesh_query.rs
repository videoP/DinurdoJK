//! Triangle queries for mesh shadows. The scene contains only the current
//! visible skeletal casters, independent of world RT lighting and its TLAS.
use super::{Capsule, Group, MeshBounds, MeshOrder, Vec3, MAX_SHAPE_RECORDS};
use crate::renderer::lighting::ray_tracing::RayTracedSkinnedBlas;

// Each light list and contact bias belongs to one caster. Never allow a
// second instance to answer its rays, even for coincident characters.
pub(super) const MAX_INSTANCES: usize = u8::BITS as usize;

pub(super) fn supported(device: &wgpu::Device) -> bool {
    let limits = device.limits();
    device.adapter_info().backend == wgpu::Backend::Vulkan
        && device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
        && limits.max_tlas_instance_count >= MAX_INSTANCES as u32
        && limits.max_blas_geometry_count >= 1
        && limits.max_blas_primitive_count >= MAX_SHAPE_RECORDS as u32
        && limits.max_acceleration_structures_per_shader_stage >= 1
        && std::env::var("JKA_MESH_SHADOW_RAY_QUERY").as_deref() != Ok("0")
}

// Two float4 positions per existing shape record. Pad only the last record
// of an odd-sized stream. The BLAS uses the unpadded vertex count.
pub(super) fn gather(order: &MeshOrder, points: &[Vec3], out: &mut Vec<Capsule>) -> (MeshBounds, usize) {
    let start = out.len();
    let remaining = MAX_SHAPE_RECORDS.saturating_sub(start);
    out.reserve((order.triangles.len() * 3).div_ceil(2).min(remaining));
    // Stream validated faces straight into the BLAS upload. The first face
    // of a pair leaves the final half-record for the next valid face.
    let mut odd = false;
    let result = order.gather(points, |t| {
        if t.a.x.is_nan() || out.len() == MAX_SHAPE_RECORDS { return; }
        let [a, b, c] = [t.a, t.b, t.c].map(|v| v.extend(0.0).to_array());
        if odd {
            out.last_mut().unwrap().b = a;
            out.push(Capsule { a: b, b: c });
        } else {
            if out.len() + 2 > MAX_SHAPE_RECORDS { return; }
            out.push(Capsule { a, b });
            out.push(Capsule { a: c, b: [0.0; 4] });
        }
        odd = !odd;
    });
    // An over-budget caster must be rejected as a whole, even if most of
    // its faces fit. Degenerate faces do not consume the budget.
    if (result.1 * 3).div_ceil(2) > remaining { out.truncate(start); }
    result
}

pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("skeletal shadow ray queries"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::AccelerationStructure { vertex_return: false },
            count: None,
        }],
    })
}

struct Slot {
    geometry: RayTracedSkinnedBlas,
    capacity: u32,
}

impl Slot {
    fn new(device: &wgpu::Device, vertices: u32) -> Self {
        // Faces can collapse for a single pose. Reserve by triangle count
        // and rebuild only the active prefix into the same allocation.
        let capacity = (vertices / 3).next_power_of_two() * 3;
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count: capacity,
            index_format: None,
            index_count: None,
            flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some("skeletal shadow triangles"),
                flags: wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        );
        Self { geometry: RayTracedSkinnedBlas { size, blas }, capacity }
    }
}

pub(super) struct MeshQueries {
    slots: Vec<Slot>,
    tlas: wgpu::Tlas,
    pub(super) bind: wgpu::BindGroup,
}

impl MeshQueries {
    pub(super) fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> Self {
        let tlas = device.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("skeletal shadow casters"),
            max_instances: MAX_INSTANCES as u32,
            flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skeletal shadow queries"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: tlas.as_binding() }],
        });
        Self { slots: Vec::new(), tlas, bind }
    }

    pub(super) fn build(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
                        buffer: &wgpu::Buffer, groups: &[Group]) {
        let identity = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        let groups = &groups[..groups.len().min(MAX_INSTANCES)];
        for (i, group) in groups.iter().enumerate() {
            let vertices = group.span[1];
            if i == self.slots.len() {
                self.slots.push(Slot::new(device, vertices));
            } else if vertices > self.slots[i].capacity {
                self.slots[i] = Slot::new(device, vertices);
            }
            let geometry = &mut self.slots[i].geometry;
            geometry.size.vertex_count = vertices;
            self.tlas[i] = Some(wgpu::TlasInstance::new(&geometry.blas, identity, 0, 1u8 << i));
        }
        for i in groups.len()..self.slots.len() {
            self.tlas[i] = None;
        }
        let entries: Vec<_> = self.slots.iter().zip(groups).map(|(slot, group)| {
            wgpu::BlasBuildEntry {
                blas: &slot.geometry.blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                    size: &slot.geometry.size,
                    vertex_buffer: buffer,
                    first_vertex: group.span[0] * 2,
                    vertex_stride: 16,
                    index_buffer: None,
                    first_index: None,
                    transform_buffer: None,
                    transform_buffer_offset: None,
                }]),
            }
        }).collect();
        encoder.build_acceleration_structures(entries.iter(), [&self.tlas]);
    }
}
