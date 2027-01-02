//! Pure CPU packing work. Workers never touch WGPU, presenter state or draw order.
use crate::renderer::{scene, DynamicModelVertex, Vec3};
use std::ops::Range;

/// These authored blend modes bypass classic vertex lighting in both paths.
/// Visibility, SkinGore and the light-grid/dlight selection remain caller policy.
#[inline]
pub(super) fn classic_light_alpha_allowed(alpha_mode: crate::renderer::DynamicModelAlphaMode) -> bool {
    use crate::renderer::DynamicModelAlphaMode;
    !matches!(
        alpha_mode,
        DynamicModelAlphaMode::AdditiveOne
            | DynamicModelAlphaMode::Additive
            | DynamicModelAlphaMode::BlendUnlit
            | DynamicModelAlphaMode::Modulate
            | DynamicModelAlphaMode::DstColorAdd
            | DynamicModelAlphaMode::Modulate2x
            | DynamicModelAlphaMode::Darken
            | DynamicModelAlphaMode::Screen
            | DynamicModelAlphaMode::ForceProtect
    )
}

/// `skin_draws.params.w` bit 1: the irradiance volume lights this surface per pixel, so body folds darken
/// its colour (model_ghoul2_vertex.slang). Unlit stages have no lighting origin.
pub(super) fn volume_lit_bit(
    surface: &crate::renderer::DynamicModelSurface,
    mode: crate::renderer::EntityAmbientLightingMode,
) -> u32 {
    let lit = mode == crate::renderer::EntityAmbientLightingMode::BevyIrradianceVolume
        && surface.lighting_origin.is_some()
        && classic_light_alpha_allowed(surface.alpha_mode);
    u32::from(lit) << 1
}

/// rd-vanilla's byte product applies to every lit entity surface. Source 1
/// materials keep their own per-pixel lighting (model_surface_adapters.slang),
/// where an `r_pbr` MD3 follows the same curve to stay as bright as without it.
pub(super) fn uses_byte_light(surface: &crate::renderer::DynamicModelSurface) -> bool {
    surface.ghoul2_gpu.as_ref().is_none_or(|skin| skin.source_material.as_ref()
        .is_none_or(|material| material.pbr.is_some()))
}

/// Append the same CPU-lit vertex stream for raster or RT. Index rebasing,
/// raw-color capture and translation remain specific to each caller.
#[inline]
pub(super) fn append_classic_lit_vertices(
    vertices: &mut Vec<DynamicModelVertex>,
    source_vertices: &[DynamicModelVertex],
    classic_light: Option<scene::ClassicEntityLight>,
) {
    if let Some(light) = classic_light {
        for source in source_vertices.iter() {
            let normal = Vec3::from_array(source.normal).normalize_or_zero();
            let mut vertex = *source;
            super::types::apply_classic_light(&mut vertex.color, &light, normal);
            vertices.push(vertex);
        }
    } else {
        vertices.extend_from_slice(source_vertices);
    }
}

/// Distinguish the textured custom MD3 from procedural untextured tackle.
/// Custom rod color.rg carries roughness/metalness only until CPU packing.
pub(super) fn is_fishing_textured_rod(surface: &crate::renderer::DynamicModelSurface) -> bool {
    surface.texture.is_some() && surface.material_trace.as_deref() == Some("Fishing textured MD3 rod")
}

/// Only the fishing tackle opts into this path. Other models keep their
/// original shader, light calculation, caches and threaded packing unchanged.
pub(super) fn is_fishing_tackle(surface: &crate::renderer::DynamicModelSurface) -> bool {
    is_fishing_textured_rod(surface) || (surface.texture.is_none() && surface.material_trace.as_deref()
        .is_some_and(|name| matches!(name,"Tidewater bobber"|"Tidewater lure")))
}

// Tidewater engine/render/wgsl/lighting.js: F_Schlick, V_GGX_SmithCorrelated,
// D_GGX and BRDF_GGX. Evaluate on the already deformed tackle vertices; this
// is a vertex-lit integration, not the upstream fragment/IBL pipeline.
fn tackle_ggx(l:Vec3,v:Vec3,n:Vec3,f0:Vec3,rough:f32)->Vec3 {
    let nl=n.dot(l).clamp(0.0,1.0); let nv=n.dot(v).clamp(0.0,1.0);
    if nl<=0.0 || nv<=0.0 {return Vec3::ZERO;}
    let h=(l+v).normalize_or_zero();let nh=n.dot(h).clamp(0.0,1.0);let vh=v.dot(h).clamp(0.0,1.0);
    let a2=rough.max(0.04).powi(4);
    let gv=nl*(a2+(1.0-a2)*nv*nv).sqrt();let gl=nv*(a2+(1.0-a2)*nl*nl).sqrt();
    let visibility=0.5/(gv+gl).max(1e-6);
    let d=nh*nh*(a2-1.0)+1.0;
    let distribution=std::f32::consts::FRAC_1_PI*a2/(d*d).max(1e-12);
    let fresnel=((-5.55473*vh-6.98316)*vh).exp2();
    (f0*(1.0-fresnel)+Vec3::splat(fresnel))*visibility*distribution
}

pub(super) fn append_fishing_tackle_vertices(vertices:&mut Vec<DynamicModelVertex>, source:&[DynamicModelVertex],light:Option<scene::ClassicEntityLight>,eye:Vec3,textured:bool) {
    let Some(light)=light else { if textured { vertices.extend(source.iter().map(|v| { let mut v=*v;v.color=[1.0;4];v })); } else {vertices.extend_from_slice(source);} return; };
    let ambient=Vec3::from_array(light.ambient)/255.0;
    let lights=[(Vec3::from_array(light.direction),Vec3::from_array(light.directed)/255.0),
                (Vec3::from_array(light.sun_direction),Vec3::from_array(light.sun_directed)/255.0)];
    for src in source {
        let mut dst=*src;
        let n=Vec3::from_array(src.normal).normalize_or_zero();
        let v=(eye-Vec3::from_array(src.position)).normalize_or_zero();
        let base=if textured{Vec3::ONE}else{Vec3::new(src.color[0],src.color[1],src.color[2])};
        let rough=if textured{src.color[0]}else{src.uv[0]}.clamp(0.04,1.0);
        let coat=if textured{None}else if src.uv[1]>=4.0 {Some(0.04)}else if src.uv[1]>=2.0{Some(0.05)}else{None};
        let metal=if textured{src.color[1]}else{src.uv[1]-if src.uv[1]>=4.0{4.0}else if src.uv[1]>=2.0{2.0}else{0.0}}.clamp(0.0,1.0);
        let f0=Vec3::splat(0.04).lerp(base,metal);
        let diffuse=base*(1.0-metal);
        // The lightgrid has no directional IBL mip chain; retain its ambient
        // as a diffuse/metal reflection proxy. Direct lobes use the actual
        // incoming map and relit sun directions, not a camera-fixed light.
        let mut rgb=base*ambient;
        for (l,radiance) in lights {
            let nl=n.dot(l).max(0.0);if nl<=0.0{continue;}
            let mut spec=tackle_ggx(l,v,n,f0,rough);
            if let Some(r)=coat {spec+=tackle_ggx(l,v,n,Vec3::splat(0.04),r);}
            rgb+=radiance*nl*(diffuse+spec*std::f32::consts::PI);
        }
        // Very narrow clearcoat lobes cannot be accurately resolved by the
        // vertex stream. Bound output to avoid a single vertex flashing HDR.
        let rgb=rgb.clamp(Vec3::ZERO,Vec3::splat(4.0));
        dst.color=[rgb.x,rgb.y,rgb.z,src.color[3]];
        vertices.push(dst);
    }
}

/// Pack the shared GPU draw ABI. Raster supplies the probe and Source material;
/// RT compute supplies its output vertex offset and disables those features.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn pack_ghoul2_uniform(
    out: &mut crate::renderer::Ghoul2GpuDrawUniform,
    skin: &crate::renderer::Ghoul2GpuSkinning,
    classic_light: Option<scene::ClassicEntityLight>,
    bone_base: u32,
    base_vertex: u32,
    gore_has_probe: bool,
    source_material: Option<&crate::renderer::SourceMaterialParams>,
    water: Option<&crate::water_wetness::WaterProfile>,
    frame_seconds: f32,
) {
    use crate::renderer::{ghoul2_specular_light, ghoul2_specular_viewer, source_fresnel, source_phong, Ghoul2GpuDrawUniform};
    *out = Ghoul2GpuDrawUniform {
        axis0: [skin.axis[0][0], skin.axis[0][1], skin.axis[0][2], if skin.foliage_wind { crate::foliage::model_tag(skin.origin) } else { 0.0 }],
        // w: first-person weapon, pulled in front of the world.
        axis1: [skin.axis[1][0], skin.axis[1][1], skin.axis[1][2], f32::from(u8::from(skin.view_model))],
        axis2: [skin.axis[2][0], skin.axis[2][1], skin.axis[2][2], f32::from(u8::from(gore_has_probe))],
        // w: thermal heat-source matrix index (ghoul2_skin.wgsl thermal_body_heat).
        origin: [skin.origin[0], skin.origin[1], skin.origin[2], skin.heat_bone as f32],
        color: skin.color,
        params: [
            bone_base,
            super::types::classic_light_bits(classic_light.as_ref()),
            base_vertex,
            u32::from(skin.env_map),
        ],
        classic_ambient: classic_light
            .map(|light| [light.ambient[0], light.ambient[1], light.ambient[2], 0.0])
            .unwrap_or([0.0; 4]),
        classic_directed: classic_light
            .map(|light| [light.directed[0], light.directed[1], light.directed[2], 0.0])
            .unwrap_or([0.0; 4]),
        classic_direction: classic_light
            .map(|light| {
                [
                    light.direction[0],
                    light.direction[1],
                    light.direction[2],
                    0.0,
                ]
            })
            .unwrap_or([0.0; 4]),
        classic_sun_directed: classic_light
            .map(|light| {
                [
                    light.sun_directed[0],
                    light.sun_directed[1],
                    light.sun_directed[2],
                    0.0,
                ]
            })
            .unwrap_or([0.0; 4]),
        classic_sun_direction: classic_light
            .map(|light| {
                [
                    light.sun_direction[0],
                    light.sun_direction[1],
                    light.sun_direction[2],
                    0.0,
                ]
            })
            .unwrap_or([0.0; 4]),
        uv_xform: skin.uv_xform,
        uv_cross: skin.uv_cross,
        spec_light: ghoul2_specular_light(skin.specular),
        spec_viewer: ghoul2_specular_viewer(skin.specular, skin.deform.steps.iter().map(|step| match step {
            jka_assets::shader::VertexDeform::Bulge(bulge) if bulge.is_static() => bulge.height,
            _ => 0.0,
        }).sum()),
        jiggle0: skin.jiggle_offsets[0],
        jiggle1: skin.jiggle_offsets[1],
        jiggle2: skin.jiggle_offsets[2],
        jiggle3: skin.jiggle_offsets[3],
        jiggle4: skin.jiggle_offsets[4],
        source_phong: source_phong(source_material),
        source_fresnel: source_fresnel(source_material),
        water_bands0: water.map_or([0.0; 4], |p| [p.bands[0],p.bands[1],p.bands[2],p.bands[3]]),
        water_bands1: water.map_or([0.0; 4], |p| [p.bands[4],p.bands[5],p.bands[6],p.bands[7]]),
        water_base: water.map_or([0.0; 4], |p| [p.first_z, 0.0, 0.0, 1.0]),
        deform_ops: if skin.deform.steps.is_empty() { Default::default() }
            else { skin.deform.steps.gpu_ops_at(skin.deform.seconds.unwrap_or(frame_seconds)) },
    };
}

#[derive(Default)]
pub(in crate::renderer) struct BatchKeyCache {
    keys: std::collections::HashMap<(usize, u64, bool, Option<bool>), u64>,
    // Permanent material/mesh variant identities, allocated only on first use.
    group_ids: super::texture_keys::FastMap<(usize, u64, bool, Option<bool>), u64>,
}

impl BatchKeyCache {
    /// The mesh owns this cache; texture IDs are monotonic for this renderer.
    /// Keep the exact legacy hash so sorting and grouping order remain identical.
    pub fn resolve(
        &mut self,
        draw: &crate::renderer::Ghoul2PendingDraw,
        texture_id: u64,
        glow: bool,
    ) -> (u64, bool) {
        let key = (
            draw.alpha_mode.index(),
            texture_id,
            draw.source_material,
            glow.then_some(draw.authored_glow),
        );
        if let Some(&hash) = self.keys.get(&key) {
            return (hash, true);
        }
        let hash = crate::renderer::DynamicModelRenderer::ghoul2_batch_hash(draw, glow);
        self.keys.insert(key, hash);
        (hash, false)
    }
    /// A collision-free ID for the exact mesh + material/pipeline variant.
    /// The renderer owns the monotonically increasing ID space; `BatchKeyCache`
    /// is owned by the already-resident Ghoul2 mesh. No string/Arc hashing or
    /// cross-frame snapshot dependency is needed to group visible instances.
    pub fn resolve_group_id(
        &mut self,
        draw: &crate::renderer::Ghoul2PendingDraw,
        texture_id: u64,
        glow: bool,
        next_id: &mut u64,
    ) -> (u64, bool) {
        let key = (
            draw.alpha_mode.index(), texture_id, draw.source_material,
            glow.then_some(draw.authored_glow),
        );
        if let Some(&id) = self.group_ids.get(&key) {
            return (id, true);
        }
        let id = *next_id;
        *next_id = next_id.checked_add(1).expect("Ghoul2 group ID overflow");
        self.group_ids.insert(key, id);
        (id, false)
    }

}

/// Reused per-frame bucket. The indices keep Ghoul2PendingDraw in its original
/// storage; only *distinct* groups need sorting. Group vectors are retained
/// across frames rather than allocating one Vec per visible player surface.
#[derive(Default)]
pub(in crate::renderer) struct Ghoul2FrameGroup {
    pub sort_key: (u8, u32, bool, u64, u64),
    pub indices: Vec<usize>,
}

#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct GeometryCounts {
    pub surfaces: u32,
    pub vertices: u64,
    pub indices: u64,
}

#[derive(Clone, Copy, Default)]
pub(in crate::renderer) struct PreparePerf {
    pub cpu_sources: [GeometryCounts; 5],
    /// Set by the frame after `prepare` (which resets this struct): the
    /// capsule-shadow prepare and blob/contact-mark build that run before it.
    pub capsule_prepare_ms: f64,
    pub blob_marks_ms: f64,
    pub capsule: crate::renderer::lighting::capsule_shadows::CapsulePrepareStats,
    pub gather_ms: f64,
    pub cpu_pack_ms: f64,
    pub ghoul2_group_ms: f64,
    pub upload_ms: f64,
    pub parallel_used: bool,
    pub vertex_upload_bytes: u64,
    pub md3_cache_hits: u32,
    pub md3_cache_misses: u32,
    pub md3_reused_vertices: u64,
    pub md3_vertex_skipped_bytes: u64,
    pub md3_index_skipped_bytes: u64,
    pub index_upload_bytes: u64,
    pub index_skipped_bytes: u64,
    pub ghoul2_instanced_groups: u32,
    pub ghoul2_singleton_groups: u32,
    pub ghoul2_ordered_instances: u32,
    pub ghoul2_excluded_instances: u32,
    pub ghoul2_largest_group: u32,
    pub batch_key_hits: u32,
    pub batch_key_misses: u32,
}

pub(in crate::renderer) struct CpuPackJob {
    pub vertices: Range<usize>,
    pub indices: Range<usize>,
    pub light: Option<scene::ClassicEntityLight>,
    pub water: Option<crate::water_wetness::WaterProfile>,
    pub translation: Option<Vec3>,
}

pub(super) fn translate_vertices(vertices: &mut [DynamicModelVertex], offset: Vec3) {
    for vertex in vertices {
        vertex.position = (Vec3::from_array(vertex.position) + offset).to_array();
    }
}

/// Split only at surface boundaries, retaining exact primitive order. Gaps may
/// contain already-packed blob geometry and are deliberately left untouched.
pub(in crate::renderer) fn pack_jobs(
    jobs: &[CpuPackJob],
    vertices: &mut [DynamicModelVertex],
    indices: &mut [u32],
    vertex_base: usize,
    index_base: usize,
    splits: u32,
) {
    if jobs.len() >= 2 && splits != 0 && (vertices.len() >= 4096 || indices.len() >= 8192) {
        let midpoint = vertex_base + vertices.len() / 2;
        let split = jobs
            .partition_point(|job| job.vertices.start < midpoint)
            .clamp(1, jobs.len() - 1);
        let v = jobs[split].vertices.start;
        let i = jobs[split].indices.start;
        let (left_vertices, right_vertices) = vertices.split_at_mut(v - vertex_base);
        let (left_indices, right_indices) = indices.split_at_mut(i - index_base);
        rayon::join(
            || {
                pack_jobs(
                    &jobs[..split],
                    left_vertices,
                    left_indices,
                    vertex_base,
                    index_base,
                    splits - 1,
                )
            },
            || {
                pack_jobs(
                    &jobs[split..],
                    right_vertices,
                    right_indices,
                    v,
                    i,
                    splits - 1,
                )
            },
        );
        return;
    }
    for job in jobs {
        if let Some(offset) = job.translation {
            translate_vertices(&mut vertices[job.vertices.start - vertex_base..job.vertices.end - vertex_base], offset);
        }
        if let Some(water) = job.water {
            for vertex in &mut vertices[job.vertices.start - vertex_base..job.vertices.end - vertex_base] {
                vertex.water_wetness = water.wetness_at_z(vertex.position[1]);
            }
        }
        if let Some(light) = &job.light {
            for vertex in
                &mut vertices[job.vertices.start - vertex_base..job.vertices.end - vertex_base]
            {
                let normal = Vec3::from_array(vertex.normal).normalize_or_zero();
                super::types::apply_classic_light(&mut vertex.color, light, normal);
            }
        }
        let base_vertex = job.vertices.start as u32;
        for index in &mut indices[job.indices.start - index_base..job.indices.end - index_base] {
            *index = base_vertex.saturating_add(*index);
        }
    }
}

#[derive(Default)]
pub(in crate::renderer) struct IndexUploadCache {
    resident: Vec<u32>,
}

impl IndexUploadCache {
    pub fn clear(&mut self) {
        self.resident.clear();
    }

    /// Compare in memcmp-sized blocks before narrowing to individual indices.
    /// A shorter matching prefix requires no GPU write: trailing indices are
    /// unreachable by this frame's draws. The returned span is in index units.
    pub fn update(&mut self, incoming: &[u32]) -> Option<Range<usize>> {
        const BLOCK: usize = 1024;
        let common = self.resident.len().min(incoming.len());
        let mut first = 0;
        while first + BLOCK <= common
            && self.resident[first..first + BLOCK] == incoming[first..first + BLOCK]
        {
            first += BLOCK;
        }
        while first < common && self.resident[first] == incoming[first] {
            first += 1;
        }
        if first == incoming.len() {
            self.resident.truncate(incoming.len());
            return None;
        }
        let mut end = incoming.len();
        if end <= self.resident.len() {
            while end >= first + BLOCK
                && self.resident[end - BLOCK..end] == incoming[end - BLOCK..end]
            {
                end -= BLOCK;
            }
            while end > first && self.resident[end - 1] == incoming[end - 1] {
                end -= 1;
            }
        }
        self.resident.resize(incoming.len(), 0);
        self.resident[first..end].copy_from_slice(&incoming[first..end]);
        Some(first..end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytemuck::Zeroable;

    #[test]
    fn cached_batch_keys_match_legacy_keys_across_texture_alpha_and_glow_variants() {
        use crate::renderer::{
            DynamicModelAlphaMode, DynamicModelRenderer, DynamicWireframeClass,
            Ghoul2PendingDraw,
        };
        let mut cache = BatchKeyCache::default();
        let mut draw = Ghoul2PendingDraw {
            skin_gore: None,
            entity_num: 7, portal_only: false,
            mesh_key: "model#lod0#surface1".into(),
            texture_key: Some("skin1".into()),
            alpha_mode: DynamicModelAlphaMode::Opaque,
            wireframe_class: DynamicWireframeClass::Player,
            authored_glow: false,
            source_material: false,
            texture_binding_id: 1,
            sequence: 0,
            batch_hash: None,
            batch_group_id: None,
        };
        for (texture, texture_id, alpha, authored_glow, prepare_glow) in [
            ("skin1", 1, DynamicModelAlphaMode::Opaque, false, false),
            ("skin1", 1, DynamicModelAlphaMode::Opaque, true, false),
            ("skin1", 1, DynamicModelAlphaMode::Opaque, true, true),
            ("skin1", 1, DynamicModelAlphaMode::Opaque, false, true),
            ("skin2", 2, DynamicModelAlphaMode::Opaque, false, false),
            ("skin2", 2, DynamicModelAlphaMode::Mask, false, false),
        ] {
            draw.texture_key = Some(texture.into());
            draw.alpha_mode = alpha;
            draw.authored_glow = authored_glow;
            let expected = DynamicModelRenderer::ghoul2_batch_hash(&draw, prepare_glow);
            assert_eq!(cache.resolve(&draw, texture_id, prepare_glow).0, expected);
            assert_eq!(
                cache.resolve(&draw, texture_id, prepare_glow),
                (expected, true)
            );
        }
        draw.source_material = true;
        let expected = DynamicModelRenderer::ghoul2_batch_hash(&draw, true);
        assert_eq!(cache.resolve(&draw, 2, true), (expected, false));
        assert_eq!(cache.resolve(&draw, 2, true), (expected, true));
    }

    #[test]
    fn group_ids_are_persistent_unique_across_mesh_and_material_variants() {
        use crate::renderer::{
            DynamicModelAlphaMode, DynamicWireframeClass, Ghoul2PendingDraw,
        };
        let mut next_id = 1;
        let mut mesh_a = BatchKeyCache::default();
        let mut mesh_b = BatchKeyCache::default();
        let mut draw = Ghoul2PendingDraw {
            skin_gore: None,
            entity_num: 1, portal_only: false, mesh_key: "model#surface1".into(),
            texture_key: Some("skin".into()), alpha_mode: DynamicModelAlphaMode::Opaque,
            wireframe_class: DynamicWireframeClass::Player,
            authored_glow: false, source_material: false, texture_binding_id: 9,
            sequence: 0,
            batch_hash: None, batch_group_id: None,
        };
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, false, &mut next_id), (1, false));
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, false, &mut next_id), (1, true));
        assert_eq!(mesh_b.resolve_group_id(&draw, 9, false, &mut next_id), (2, false));
        draw.source_material = true;
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, false, &mut next_id), (3, false));
        draw.source_material = false;
        draw.authored_glow = true;
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, false, &mut next_id), (1, true));
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, true, &mut next_id), (4, false));
        draw.alpha_mode = DynamicModelAlphaMode::Mask;
        assert_eq!(mesh_a.resolve_group_id(&draw, 9, true, &mut next_id), (5, false));
        draw.alpha_mode = DynamicModelAlphaMode::Opaque;
        assert_eq!(mesh_a.resolve_group_id(&draw, 10, true, &mut next_id), (6, false));
        assert_eq!(next_id, 7);
    }

    #[test]
    fn index_updates_preserve_the_active_buffer_after_growth_shrink_and_interior_changes() {
        let mut cache = IndexUploadCache::default();
        let mut gpu = Vec::<u32>::new();
        let cases = [
            vec![1, 2, 3, 4],
            vec![1, 2, 3, 4],
            vec![1, 8, 3, 4],
            vec![1, 8],
            vec![1, 8, 9, 10, 11],
            vec![],
            vec![7, 6, 5],
        ];
        for input in cases {
            if let Some(span) = cache.update(&input) {
                gpu.resize(gpu.len().max(input.len()), 0);
                gpu[span.clone()].copy_from_slice(&input[span]);
            }
            assert_eq!(&gpu[..input.len()], input.as_slice());
        }
        cache.clear();
        assert_eq!(cache.update(&[7, 6, 5]), Some(0..3));
    }

    #[test]
    fn index_updates_narrow_changes_across_block_boundaries() {
        let mut cache = IndexUploadCache::default();
        let mut input = vec![3; 4096];
        assert_eq!(cache.update(&input), Some(0..4096));
        assert_eq!(cache.update(&input), None);
        input[1023] = 8;
        input[2048] = 9;
        assert_eq!(cache.update(&input), Some(1023..2049));
        assert_eq!(cache.update(&input), None);
    }

    #[test]
    fn bounded_parallel_packing_matches_serial_bytes_and_preserves_gaps() {
        let mut input = vec![DynamicModelVertex::zeroed(); 9000];
        for (i, vertex) in input.iter_mut().enumerate() {
            vertex.normal = [1.0, 0.0, 0.0];
            vertex.color = [0.2, 0.4, 0.8, 0.5];
            vertex.position = [i as f32, 1.0, 2.0];
            vertex.depth_hack = 1.0;
        }
        let light = scene::ClassicEntityLight {
            ambient: [20.0, 40.0, 60.0],
            directed: [30.0; 3],
            direction: [1.0, 0.0, 0.0],
            sun_directed: [0.0; 3],
            sun_direction: [0.0; 3],
            ..Default::default()
        };
        let jobs = [
            CpuPackJob {
                vertices: 4..4000,
                indices: 3..4000,
                light: Some(light),
                water: None,
                translation: None,
            },
            CpuPackJob {
                vertices: 4004..9000,
                indices: 4003..9000,
                light: None,
                water: None,
                translation: Some(Vec3::new(1.0, 2.0, 3.0)),
            },
        ];
        let mut serial_vertices = input.clone();
        let mut parallel_vertices = input;
        let mut serial_indices = vec![2; 9000];
        let mut parallel_indices = serial_indices.clone();
        pack_jobs(&jobs, &mut serial_vertices, &mut serial_indices, 0, 0, 0);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        pool.install(|| {
            pack_jobs(
                &jobs,
                &mut parallel_vertices,
                &mut parallel_indices,
                0,
                0,
                2,
            )
        });
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&serial_vertices),
            bytemuck::cast_slice::<_, u8>(&parallel_vertices)
        );
        assert_eq!(serial_indices, parallel_indices);
        assert_eq!(parallel_indices[4000..4003], [2; 3]);
        assert_eq!(parallel_vertices[4000].color, [0.2, 0.4, 0.8, 0.5]);
        assert_eq!(parallel_vertices[4004].position, [4005.0, 3.0, 5.0]);
    }
}
