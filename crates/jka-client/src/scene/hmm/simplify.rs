//! Experimental JKA HMM simplification after clipping to the BSP surface.

use super::{GpuVertex, HmmMesh};
use meshopt::{SimplifyOptions, VertexDataAdapter};
use std::mem::size_of;

pub(super) struct Reduction {
    indices: Vec<u32>,
    /// Original vertex for every compacted vertex, shared across light styles.
    vertices: Vec<usize>,
}

impl Reduction {
    pub(super) fn new(mesh: &HmmMesh, tolerance: f32) -> Option<Self> {
        if mesh.indices.len() <= 6 || tolerance <= 0.0 {
            return None;
        }
        let positions = VertexDataAdapter::new(
            bytemuck::cast_slice(&mesh.vertices),
            size_of::<GpuVertex>(),
            0,
        ).ok()?;
        // Treat authored positions as attributes as well, so collapses preserve
        // the flat end of the fade and the interpolation of both UV sets.
        let attributes = mesh.vertices.iter().zip(&mesh.records)
            .flat_map(|(v, record)| {
                let [x, y, z] = record.base;
                [x, y, z, v.uv[0], v.uv[1], v.lightmap_uv[0], v.lightmap_uv[1]]
            })
            .collect::<Vec<_>>();
        let weights = [1.0; 7];
        let locks = vec![false; mesh.vertices.len()];
        let indices = meshopt::simplify_with_attributes_and_locks(
            &mesh.indices,
            &positions,
            &attributes,
            &weights,
            size_of::<[f32; 7]>(),
            &locks,
            0,
            tolerance,
            SimplifyOptions::LockBorder | SimplifyOptions::ErrorAbsolute,
            None,
        );
        if indices.is_empty() || indices.len() >= mesh.indices.len() {
            return None;
        }
        let mut remap = vec![u32::MAX; mesh.vertices.len()];
        let mut vertices = Vec::new();
        let indices = indices.into_iter().map(|index| {
            let index = index as usize;
            let mapped = &mut remap[index];
            if *mapped == u32::MAX {
                *mapped = vertices.len() as u32;
                vertices.push(index);
            }
            *mapped
        }).collect();
        Some(Self { indices, vertices })
    }

    pub(super) fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub(super) fn apply(&self, mesh: &mut HmmMesh) {
        mesh.vertices = self.vertices.iter().map(|&index| mesh.vertices[index]).collect();
        mesh.records = self.vertices.iter().map(|&index| mesh.records[index]).collect();
        mesh.indices = self.indices.clone();
    }
}
