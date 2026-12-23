//! Static ao types.
use crate::renderer::{scene, Arc, GpuVertex, Receiver, Vec3};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::renderer) struct StaticAoJobKey {
    pub(in crate::renderer) map_hash: u64,
    pub(in crate::renderer) samples: u32,
    /// World units per atlas texel.
    pub(in crate::renderer) texel: u32,
    pub(in crate::renderer) strength: u32,
    pub(in crate::renderer) range: u32,
    pub(in crate::renderer) current_cell_only: bool,
}

impl StaticAoJobKey {
    pub(in crate::renderer) fn density_label(&self) -> String {
        format!("{} units/texel", self.texel)
    }
}

#[derive(Clone)]
pub(in crate::renderer) struct StaticAoLightmapTriangle {
    /// Source material used to keep unrelated surfaces from sharing bake normals.
    pub(in crate::renderer) material: u32,
    pub(in crate::renderer) texture: usize,
    pub(in crate::renderer) owner: u32,
    /// Nonzero side tag only on matched reverse-patch candidates in cached relighting.
    pub(in crate::renderer) patch_group: u32,
    pub(in crate::renderer) positions: [[f32; 3]; 3],
    pub(in crate::renderer) normals: [[f32; 3]; 3],
    pub(in crate::renderer) uvs: [[f32; 2]; 3],
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct StaticAoRenderTriangle {
    pub(in crate::renderer) positions: [[f32; 3]; 3],
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct StaticAoTraceTriangle {
    pub(in crate::renderer) origin: Vec3,
    pub(in crate::renderer) edge1: Vec3,
    pub(in crate::renderer) edge2: Vec3,
    pub(in crate::renderer) minimum: Vec3,
    pub(in crate::renderer) maximum: Vec3,
    pub(in crate::renderer) centroid: Vec3,
}

#[derive(Clone)]
pub(in crate::renderer) struct StaticAoWorldSource {
    pub(in crate::renderer) cache: scene::StaticBspAoCacheInfo,
    pub(in crate::renderer) vertices: Arc<Vec<GpuVertex>>,
    /// Per source vertex: 0 = not a q3map LIGHTMAP_BY_VERTEX baked-light
    /// receiver, otherwise 1 + its corner in its (non-indexed) triangle.
    pub(in crate::renderer) vertex_ao_receivers: Arc<Vec<u8>>,
    pub(in crate::renderer) lightmap_triangles: Arc<Vec<StaticAoLightmapTriangle>>,
    /// First source vertex of each lightmap triangle (its three vertices are
    /// consecutive), so atlas coordinates can be written per vertex.
    pub(in crate::renderer) lightmap_triangle_vertices: Arc<Vec<u32>>,
    pub(in crate::renderer) render_triangles: Arc<Vec<StaticAoRenderTriangle>>,
    /// Per render triangle: unit geometric normal oriented to its shading
    /// normals (zero when unknown), to recognise rays that start inside solids.
    pub(in crate::renderer) render_facing: Arc<Vec<[f32; 3]>>,
    pub(in crate::renderer) lightmap_sizes: Arc<Vec<[u32; 2]>>,
    /// Inline `*N` models for the atlas only: each is baked against its own
    /// geometry, so its AO is valid in any pose. World AO never includes them.
    pub(in crate::renderer) inline_atlas: Arc<Vec<StaticAoInlineAtlasSource>>,
}

/// One inline BSP model's self-occlusion inputs, in compiled render space.
pub(in crate::renderer) struct StaticAoInlineAtlasSource {
    /// Lightmapped receiver triangles (the same rules as world receivers).
    pub(in crate::renderer) triangles: Vec<StaticAoLightmapTriangle>,
    /// Draw-buffer (GPU) index of each receiver triangle's first vertex; its
    /// other two vertices follow it.
    pub(in crate::renderer) gpu_vertices: Vec<u32>,
    /// This model's opaque triangles, the only occluders of its charts.
    pub(in crate::renderer) occluders: Arc<Vec<StaticAoRenderTriangle>>,
    /// Per occluder: geometric normal oriented by the shading normals.
    pub(in crate::renderer) facing: Arc<Vec<[f32; 3]>>,
}

/// Everything is streamed through `StaticAoWorkerUpdate`; the final result
/// only reports what happened.
pub(in crate::renderer) struct StaticAoWorkerResult {
    pub(in crate::renderer) key: StaticAoJobKey,
    pub(in crate::renderer) cache_hit: bool,
    /// Superseded (settings/map change or AO disabled); progress was saved.
    pub(in crate::renderer) cancelled: bool,
    pub(in crate::renderer) resumed_tiles: usize,
    pub(in crate::renderer) baked_tiles: usize,
    pub(in crate::renderer) elapsed_ms: f64,
}

/// Shared between the render thread and the bake worker: cancellation and
/// the live camera that orders the remaining tiles nearest-first.
#[derive(Default)]
pub(in crate::renderer) struct StaticAoJobControl {
    cancel: AtomicBool,
    camera: [AtomicU32; 3],
}

impl StaticAoJobControl {
    pub(in crate::renderer) fn with_camera(position: Vec3) -> Self {
        let control = Self::default();
        control.set_camera(position);
        control
    }

    pub(in crate::renderer) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub(in crate::renderer) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub(in crate::renderer) fn set_camera(&self, position: Vec3) {
        for (slot, value) in self.camera.iter().zip(position.to_array()) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
    }

    pub(in crate::renderer) fn camera(&self) -> Vec3 {
        Vec3::from_array(self.camera.each_ref().map(|v| f32::from_bits(v.load(Ordering::Relaxed))))
    }
}

/// A freshly baked atlas tile fading in from no occlusion.
pub(in crate::renderer) struct StaticAoAtlasFade {
    pub(in crate::renderer) rect: [u32; 4],
    pub(in crate::renderer) occlusion: Vec<u8>,
    pub(in crate::renderer) started: std::time::Instant,
}

pub(in crate::renderer) enum StaticAoWorkerUpdate {
    VertexAo {
        key: StaticAoJobKey,
        values: Vec<u8>,
    },
    /// Atlas layout: allocate the texture and the per-vertex coordinates.
    AtlasInit {
        key: StaticAoJobKey,
        width: u32,
        height: u32,
        /// Effective world units per texel (raised when a map would not fit).
        texel: f32,
        /// Per source vertex atlas UV in [0, 1]; negative for no atlas texels.
        vertex_uv: Vec<[f32; 2]>,
        /// Inline model vertices: (draw-buffer vertex index, atlas UV).
        inline_uv: Vec<(u32, [f32; 2])>,
    },
    /// Strength-applied R8 occlusion for one atlas rect (only non-neutral
    /// tiles are sent). `fade` is false for tiles restored from the cache.
    AtlasTile {
        key: StaticAoJobKey,
        rect: [u32; 4],
        occlusion: Vec<u8>,
        fade: bool,
    },
}

pub(in crate::renderer) struct StaticAoPendingJob {
    pub(in crate::renderer) key: StaticAoJobKey,
    pub(in crate::renderer) rx: Receiver<Result<StaticAoWorkerResult, String>>,
    pub(in crate::renderer) progress_rx: Receiver<(u32, u32)>,
    pub(in crate::renderer) update_rx: Receiver<StaticAoWorkerUpdate>,
    pub(in crate::renderer) control: Arc<StaticAoJobControl>,
}

#[derive(Clone, Copy)]
pub(in crate::renderer) struct StaticAoTexelSample {
    pub(in crate::renderer) patch_group: u32,
    pub(in crate::renderer) position: [f32; 3],
    pub(in crate::renderer) normal: [f32; 3],
}
