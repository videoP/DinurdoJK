//! World bindings.
use crate::renderer::{
    detail_texture_for_source, DrawBatch, GpuImage, HashMap, ReflectionProbeGpuSet, UniformSlot,
    WorldGpu, WorldAnimationFrame, WorldBatchAnimation,
};

#[allow(clippy::too_many_arguments)]
fn select_base_texture<'a>(
    source: &DrawBatch,
    explicit_lightmap: &'a GpuImage,
    white: &'a GpuImage,
    missing: &'a GpuImage,
    textures: &'a [GpuImage],
    texture_clamp: &[bool],
    lightmap_sampler: &'a wgpu::Sampler,
    clamp_sampler: &'a wgpu::Sampler,
    repeat_sampler: &'a wgpu::Sampler,
) -> (&'a GpuImage, &'a wgpu::Sampler) {
    if source.texture_is_lightmap {
        (explicit_lightmap, lightmap_sampler)
    } else if source.texture_is_white {
        (white, clamp_sampler)
    } else {
        let base = source
            .texture
            .and_then(|index| textures.get(index))
            .unwrap_or(missing);
        let sampler = source
            .texture
            .and_then(|index| texture_clamp.get(index))
            .map(|clamp| {
                if *clamp {
                    clamp_sampler
                } else {
                    repeat_sampler
                }
            })
            .unwrap_or(clamp_sampler);
        (base, sampler)
    }
}

#[allow(clippy::too_many_arguments)]
fn select_sky_faces<'a>(
    source: &DrawBatch,
    textures: &'a [GpuImage],
    missing: &'a GpuImage,
    texture_clamp: &[bool],
    fallback_skybox: Option<[usize; 6]>,
    clamp_sampler: &'a wgpu::Sampler,
    repeat_sampler: &'a wgpu::Sampler,
    sky_sampler: &'a wgpu::Sampler,
) -> (&'a wgpu::Sampler, [&'a GpuImage; 6]) {
    // This authored overlay is not a sky texture. Bind its own sampler
    // so GL_CLAMP_TO_EDGE/GL_REPEAT remains correct even if the rock differs.
    let overlay_sampler = source.legacy_srgb_overlay
        .and_then(|index| texture_clamp.get(index).copied())
        .map(|clamp| if clamp { clamp_sampler } else { repeat_sampler })
        .unwrap_or(sky_sampler);
    let sky_faces: [&GpuImage; 6] = std::array::from_fn(|face| {
        if face < source.additive_companions.len() {
            return source.additive_companions[face].texture
                .and_then(|i| textures.get(i)).unwrap_or(missing);
        }
        if face == 0 {
            if let Some(overlay) = source.legacy_srgb_overlay.and_then(|index| textures.get(index)) {
                return overlay;
            }
        }
        source
            .skybox
            .or(fallback_skybox)
            .and_then(|indices| textures.get(indices[face]))
            .unwrap_or(missing)
    });
    (overlay_sampler, sky_faces)
}

/// Stages with encoded rgbGen modulation sample the stored (encoded) texel;
/// see `DrawBatch::legacy_encoded_modulation` and the shaders' legacy_encoded_modulate.
fn legacy_base_view<'a>(source: &DrawBatch, base: &'a GpuImage) -> &'a wgpu::TextureView {
    if source.legacy_encoded_modulation() { base.encoded_view() } else { &base.view }
}

/// Fixed binding recipe shared by both surface layouts; the full layout
/// adds its own PBR, fog and reflection resources without touching this set.
#[allow(clippy::too_many_arguments)]
fn common_surface_entries<'a>(
    local_view: &'a wgpu::TextureView,
    sun_aux_view: &'a wgpu::TextureView,
    sun_detail_view: &'a wgpu::TextureView,
    sky_share_view: &'a wgpu::TextureView,
    base_view: &'a wgpu::TextureView,
    base_sampler: &'a wgpu::Sampler,
    explicit_lightmap: &'a GpuImage,
    lightmap_sampler: &'a wgpu::Sampler,
    material_buffer: &'a UniformSlot,
    sky_faces: [&'a GpuImage; 6],
    overlay_sampler: &'a wgpu::Sampler,
    additive_uniforms: &'a [UniformSlot; 2],
    repeat_sampler: &'a wgpu::Sampler,
    surface_deformation_buffer: &'a wgpu::Buffer,
    footprint_marks: &[&'a wgpu::TextureView; 2],
    clamp_sampler: &'a wgpu::Sampler,
    deformation_field_views: [&'a wgpu::TextureView; 2],
    deformation_field_sampler: &'a wgpu::Sampler,
) -> [wgpu::BindGroupEntry<'a>; 26] {
    [
        wgpu::BindGroupEntry {
            binding: 34,
            resource: wgpu::BindingResource::TextureView(local_view),
        },
        wgpu::BindGroupEntry {
            binding: 35,
            resource: wgpu::BindingResource::TextureView(sun_aux_view),
        },
        wgpu::BindGroupEntry { binding: 38, resource: wgpu::BindingResource::TextureView(sun_detail_view) },
        wgpu::BindGroupEntry { binding: 39, resource: wgpu::BindingResource::TextureView(sky_share_view) },
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(base_view),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::Sampler(base_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::TextureView(&explicit_lightmap.view),
        },
        wgpu::BindGroupEntry {
            binding: 3,
            resource: wgpu::BindingResource::Sampler(lightmap_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 4,
            resource: material_buffer.binding(),
        },
        wgpu::BindGroupEntry {
            binding: 5,
            resource: wgpu::BindingResource::TextureView(&sky_faces[0].view),
        },
        wgpu::BindGroupEntry {
            binding: 6,
            resource: wgpu::BindingResource::TextureView(&sky_faces[1].view),
        },
        wgpu::BindGroupEntry {
            binding: 7,
            resource: wgpu::BindingResource::TextureView(&sky_faces[2].view),
        },
        wgpu::BindGroupEntry {
            binding: 8,
            resource: wgpu::BindingResource::TextureView(&sky_faces[3].view),
        },
        wgpu::BindGroupEntry {
            binding: 9,
            resource: wgpu::BindingResource::TextureView(&sky_faces[4].view),
        },
        wgpu::BindGroupEntry {
            binding: 10,
            resource: wgpu::BindingResource::TextureView(&sky_faces[5].view),
        },
        wgpu::BindGroupEntry {
            binding: 11,
            resource: wgpu::BindingResource::Sampler(overlay_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 32,
            resource: additive_uniforms[0].binding(),
        },
        wgpu::BindGroupEntry {
            binding: 33,
            resource: additive_uniforms[1].binding(),
        },
        wgpu::BindGroupEntry {
            binding: 31,
            resource: wgpu::BindingResource::Sampler(repeat_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 21,
            resource: surface_deformation_buffer.as_entire_binding(),
        },
        wgpu::BindGroupEntry {
            binding: 22,
            resource: wgpu::BindingResource::TextureView(footprint_marks[0]),
        },
        wgpu::BindGroupEntry {
            binding: 23,
            resource: wgpu::BindingResource::TextureView(footprint_marks[1]),
        },
        wgpu::BindGroupEntry {
            binding: 24,
            resource: wgpu::BindingResource::Sampler(clamp_sampler),
        },
        wgpu::BindGroupEntry {
            binding: 25,
            resource: wgpu::BindingResource::TextureView(deformation_field_views[0]),
        },
        wgpu::BindGroupEntry {
            binding: 26,
            resource: wgpu::BindingResource::TextureView(deformation_field_views[1]),
        },
        wgpu::BindGroupEntry {
            binding: 27,
            resource: wgpu::BindingResource::Sampler(deformation_field_sampler),
        },
    ]
}

#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn create_fast_world_bind_group(
    device: &wgpu::Device,
    surface_layout: &wgpu::BindGroupLayout,
    white: &GpuImage,
    missing: &GpuImage,
    repeat_sampler: &wgpu::Sampler,
    clamp_sampler: &wgpu::Sampler,
    lightmap_sampler: &wgpu::Sampler,
    sky_sampler: &wgpu::Sampler,
    textures: &[GpuImage],
    lightmaps: &[GpuImage],
    local_lightmaps: &[GpuImage],
    // Composed static-sun auxiliary pages (r_staticWorldCsm), or empty.
    sun_aux: &[GpuImage],
    sun_detail: &[Option<GpuImage>],
    // Weather light sky share pages (weather_light_sky.rs), or empty.
    sky_share: &[GpuImage],
    texture_clamp: &[bool],
    fallback_skybox: Option<[usize; 6]>,
    footprint_marks: &[&wgpu::TextureView; 2],
    source: &DrawBatch,
    material_buffer: &UniformSlot,
    additive_uniforms: &[UniformSlot; 2],
    surface_deformation_buffer: &wgpu::Buffer,
    deformation_field_views: [&wgpu::TextureView; 2],
    deformation_field_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let fallback_local = white._texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let local_view = source.lightmap.and_then(|i| local_lightmaps.get(i)).map_or(&fallback_local, |i| &i.view);
    // White marks "no auxiliary data" (G = 1); the shader then keeps baked shadows.
    let sun_aux_view = source.lightmap.and_then(|i| sun_aux.get(i)).map_or(&white.view, |i| &i.view);
    let sun_detail_view = source.lightmap.and_then(|i| sun_detail.get(i)).and_then(Option::as_ref).map_or(&white.view, |i| &i.view);
    // The 1x1 white means "no page"; the shader then asks the weather field.
    let sky_share_view = source.lightmap.and_then(|i| sky_share.get(i)).map_or(&white.view, |i| &i.view);
    let explicit_lightmap = source
        .lightmap
        .and_then(|index| lightmaps.get(index))
        .unwrap_or(white);
    let (base, base_sampler) = select_base_texture(
        source, explicit_lightmap, white, missing, textures, texture_clamp,
        lightmap_sampler, clamp_sampler, repeat_sampler,
    );
    let (overlay_sampler, sky_faces) = select_sky_faces(
        source, textures, missing, texture_clamp, fallback_skybox,
        clamp_sampler, repeat_sampler, sky_sampler,
    );
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("JKA fast BSP surface bind group"),
        layout: surface_layout,
        entries: &common_surface_entries(
            local_view, sun_aux_view, sun_detail_view, sky_share_view, legacy_base_view(source, base), base_sampler, explicit_lightmap,
            lightmap_sampler, material_buffer, sky_faces, overlay_sampler,
            additive_uniforms, repeat_sampler, surface_deformation_buffer,
            footprint_marks, clamp_sampler, deformation_field_views, deformation_field_sampler,
        ),
    })
}

#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn create_world_bind_group(
    device: &wgpu::Device,
    surface_layout: &wgpu::BindGroupLayout,
    white: &GpuImage,
    missing: &GpuImage,
    flat_normal: &GpuImage,
    repeat_sampler: &wgpu::Sampler,
    clamp_sampler: &wgpu::Sampler,
    pbr_repeat_sampler: &wgpu::Sampler,
    pbr_clamp_sampler: &wgpu::Sampler,
    lightmap_sampler: &wgpu::Sampler,
    sky_sampler: &wgpu::Sampler,
    detail_texture: &GpuImage,
    textures: &[GpuImage],
    lightmaps: &[GpuImage],
    local_lightmaps: &[GpuImage],
    gi_lightmaps: &[GpuImage],
    // Composed static-sun auxiliary pages (r_staticWorldCsm), or empty.
    sun_aux: &[GpuImage],
    sun_detail: &[Option<GpuImage>],
    // Weather light sky share pages (weather_light_sky.rs), or empty.
    sky_share: &[GpuImage],
    deluxemaps: &[GpuImage],
    texture_clamp: &[bool],
    fallback_skybox: Option<[usize; 6]>,
    footprint_marks: &[&wgpu::TextureView; 2],
    reflection_probes: &ReflectionProbeGpuSet,
    source: &DrawBatch,
    material_buffer: &UniformSlot,
    additive_uniforms: &[UniformSlot; 2],
    fog_buffer: &UniformSlot,
    surface_deformation_buffer: &wgpu::Buffer,
    deformation_field_views: [&wgpu::TextureView; 2],
    deformation_field_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let fallback_local = white._texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let local_view = source.lightmap.and_then(|i| local_lightmaps.get(i)).map_or(&fallback_local, |i| &i.view);
    let gi_view = source.lightmap.and_then(|i| gi_lightmaps.get(i)).map_or(&fallback_local, |i| &i.view);
    // White marks "no auxiliary data" (G = 1); the shader then keeps baked shadows.
    let sun_aux_view = source.lightmap.and_then(|i| sun_aux.get(i)).map_or(&white.view, |i| &i.view);
    let sun_detail_view = source.lightmap.and_then(|i| sun_detail.get(i)).and_then(Option::as_ref).map_or(&white.view, |i| &i.view);
    // The 1x1 white means "no page"; the shader then asks the weather field.
    let sky_share_view = source.lightmap.and_then(|i| sky_share.get(i)).map_or(&white.view, |i| &i.view);
    let explicit_lightmap = source
        .lightmap
        .and_then(|index| lightmaps.get(index))
        .unwrap_or(white);
    let deluxemap = source
        .lightmap
        .and_then(|index| deluxemaps.get(index))
        .unwrap_or_else(|| &deluxemaps[0]);
    let (base, base_sampler) = select_base_texture(
        source, explicit_lightmap, white, missing, textures, texture_clamp,
        lightmap_sampler, clamp_sampler, repeat_sampler,
    );
    let companion_clamp = [
        source.normal_texture,
        source.roughness_texture,
        source.height_texture,
        source.metallic_texture,
        source.specular_texture,
    ]
    .into_iter()
    .flatten()
    .find_map(|index| texture_clamp.get(index).copied())
    .unwrap_or_else(|| {
        source
            .texture
            .and_then(|index| texture_clamp.get(index))
            .copied()
            .unwrap_or(true)
    });
    let pbr_sampler = if companion_clamp {
        pbr_clamp_sampler
    } else {
        pbr_repeat_sampler
    };
    let normal = source
        .normal_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(flat_normal);
    let roughness = source
        .roughness_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(white);
    let height = source
        .height_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(white);
    let metallic = source
        .metallic_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(white);
    let specular = source
        .specular_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(white);
    let emissive = source
        .emissive_texture
        .and_then(|index| textures.get(index))
        .unwrap_or(white);
    let reflection_probe = source
        .reflection_probe
        .and_then(|index| reflection_probes.probes.get(index))
        .unwrap_or(&reflection_probes.probes[0]);
    let (overlay_sampler, sky_faces) = select_sky_faces(
        source, textures, missing, texture_clamp, fallback_skybox,
        clamp_sampler, repeat_sampler, sky_sampler,
    );
    let [b34, b35, b38, b39, b0, b1, b2, b3, b4, b5, b6, b7, b8, b9, b10, b11, b32, b33, b31, b21, b22, b23, b24, b25, b26, b27] = common_surface_entries(
        local_view, sun_aux_view, sun_detail_view, sky_share_view, legacy_base_view(source, base), base_sampler, explicit_lightmap,
        lightmap_sampler, material_buffer, sky_faces, overlay_sampler,
        additive_uniforms, repeat_sampler, surface_deformation_buffer,
        footprint_marks, clamp_sampler, deformation_field_views, deformation_field_sampler,
    );
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("BSP surface bind group"),
        layout: surface_layout,
        entries: &[
            b34,
            wgpu::BindGroupEntry { binding: 37, resource: wgpu::BindingResource::TextureView(gi_view) },
            b35,
            b38,
            b39,
            b0,
            b1,
            b2,
            b3,
            b4,
            b5,
            b6,
            b7,
            b8,
            b9,
            b10,
            b11,
            wgpu::BindGroupEntry {
                binding: 12,
                resource: wgpu::BindingResource::TextureView(&normal.view),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: wgpu::BindingResource::TextureView(&roughness.view),
            },
            wgpu::BindGroupEntry {
                binding: 14,
                resource: wgpu::BindingResource::TextureView(&height.view),
            },
            wgpu::BindGroupEntry {
                binding: 15,
                resource: fog_buffer.binding(),
            },
            wgpu::BindGroupEntry {
                binding: 16,
                resource: wgpu::BindingResource::TextureView(&metallic.view),
            },
            wgpu::BindGroupEntry {
                binding: 17,
                resource: wgpu::BindingResource::TextureView(&specular.view),
            },
            wgpu::BindGroupEntry {
                binding: 18,
                resource: wgpu::BindingResource::TextureView(&emissive.view),
            },
            wgpu::BindGroupEntry {
                binding: 19,
                resource: wgpu::BindingResource::TextureView(&reflection_probe.view),
            },
            wgpu::BindGroupEntry {
                binding: 20,
                resource: wgpu::BindingResource::Sampler(&reflection_probes.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 36,
                resource: wgpu::BindingResource::TextureView(&reflection_probes.brdf_view),
            },
            b32,
            b33,
            b21,
            b22,
            b23,
            b24,
            b25,
            b26,
            b27,
            wgpu::BindGroupEntry {
                binding: 28,
                resource: wgpu::BindingResource::Sampler(pbr_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 29,
                resource: wgpu::BindingResource::TextureView(&deluxemap.view),
            },
            wgpu::BindGroupEntry {
                binding: 30,
                resource: wgpu::BindingResource::TextureView(&detail_texture.view),
            },
            b31,
        ],
    })
}

/// Everything a batch's full, fast and authored-glow surface bind groups read
/// from that batch (`create_world_bind_group`, `create_fast_world_bind_group`).
/// Every other input is shared by all batches of one build, so batches with
/// equal keys get identical bind groups. PVS pieces of one material (21k FULL
/// pieces from 1.4k materials on racepack8) then share one set instead of each
/// creating their own; wgpu bind group creation does not scale across threads.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::renderer) struct WorldBindKey {
    lightmap: Option<usize>,
    texture: Option<usize>,
    texture_is_lightmap: bool,
    texture_is_white: bool,
    /// Textures of an animated stage: each frame has its own bind groups.
    frames: Vec<usize>,
    /// normal, roughness, height, metallic, specular, emissive.
    pbr: [Option<usize>; 6],
    reflection_probe: Option<usize>,
    overlay: Option<usize>,
    /// Sky slots 0..6 read additive companion textures before the skybox.
    companion_textures: [Option<Option<usize>>; 6],
    skybox: Option<[usize; 6]>,
    detail: wgpu::TextureView,
    /// Which lightmap/local/sun-aux page set the caller binds for this batch.
    lighting_set: u8,
    material: (wgpu::Buffer, u64),
    additive: [(wgpu::Buffer, u64); 2],
    fog: (wgpu::Buffer, u64),
    glow_fog: Option<(wgpu::Buffer, u64)>,
}

impl WorldBindKey {
    pub(in crate::renderer) fn new(
        source: &DrawBatch,
        detail: &GpuImage,
        lighting_set: u8,
        material: &UniformSlot,
        additive: &[UniformSlot; 2],
        fog: &UniformSlot,
        glow_fog: Option<&UniformSlot>,
    ) -> Self {
        let slot = |slot: &UniformSlot| (slot.buffer.clone(), slot.offset);
        Self {
            lightmap: source.lightmap,
            texture: source.texture,
            texture_is_lightmap: source.texture_is_lightmap,
            texture_is_white: source.texture_is_white,
            frames: source.animation.as_ref().filter(|animation| animation.frames.len() > 1)
                .map(|animation| animation.frames.to_vec()).unwrap_or_default(),
            pbr: [
                source.normal_texture,
                source.roughness_texture,
                source.height_texture,
                source.metallic_texture,
                source.specular_texture,
                source.emissive_texture,
            ],
            reflection_probe: source.reflection_probe,
            overlay: source.legacy_srgb_overlay,
            companion_textures: std::array::from_fn(|face| {
                source.additive_companions.get(face).map(|companion| companion.texture)
            }),
            skybox: source.skybox,
            detail: detail.view.clone(),
            lighting_set,
            material: slot(material),
            additive: [slot(&additive[0]), slot(&additive[1])],
            fog: slot(fog),
            glow_fog: glow_fog.map(slot),
        }
    }
}

/// For each item, the index of the first item with an equal key (itself when
/// it is the first): only those create bind groups.
pub(in crate::renderer) fn bind_group_representatives<'a>(
    keys: impl Iterator<Item = &'a WorldBindKey>,
) -> Vec<usize> {
    let mut first = HashMap::<&WorldBindKey, usize>::new();
    keys.enumerate()
        .map(|(index, key)| *first.entry(key).or_insert(index))
        .collect()
}

/// AUTO 4 batches share FULL's GPU resources: the first `auto4_variant_base`
/// entries alias FULL 1:1 and each recipe uses its representative piece's
/// bind state. Copy handles instead of creating a bind group per recipe.
/// The FULL batch whose bind groups an AUTO batch mirrors.
fn auto4_bind_source(index: usize, variant_base: usize, variant_members: &[Vec<usize>]) -> Option<usize> {
    match index.checked_sub(variant_base) {
        None => Some(index),
        Some(variant) => variant_members.get(variant).and_then(|members| members.first().copied()),
    }
}

pub(in crate::renderer) fn sync_auto4_bind_groups(world: &mut WorldGpu) {
    let WorldGpu {
        full_batches,
        auto4_batches,
        auto4_variant_members,
        auto4_variant_base,
        ..
    } = world;
    for (index, batch) in auto4_batches.iter_mut().enumerate() {
        let source = auto4_bind_source(index, *auto4_variant_base, auto4_variant_members);
        if let Some(full) = source.and_then(|source| full_batches.get(source)) {
            batch.bind_group = full.bind_group.clone();
            batch.fast_bind_group = full.fast_bind_group.clone();
            batch.authored_glow_bind_group = full.authored_glow_bind_group.clone();
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn rebuild_world_bind_groups(
    device: &wgpu::Device,
    surface_layout: &wgpu::BindGroupLayout,
    fast_surface_layout: &wgpu::BindGroupLayout,
    white: &GpuImage,
    missing: &GpuImage,
    flat_normal: &GpuImage,
    repeat_sampler: &wgpu::Sampler,
    clamp_sampler: &wgpu::Sampler,
    pbr_repeat_sampler: &wgpu::Sampler,
    pbr_clamp_sampler: &wgpu::Sampler,
    lightmap_sampler: &wgpu::Sampler,
    sky_sampler: &wgpu::Sampler,
    detail_texture: &GpuImage,
    detail_texture_auto: bool,
    detail_auto_textures: &HashMap<String, GpuImage>,
    surface_deformation: &crate::surface_deformation::SurfaceDeformationGpu,
    world: &mut WorldGpu,
    wanted: impl Fn(&crate::renderer::WorldBatch) -> bool,
) {
    let WorldGpu {
        coarse_batches,
        full_batches,
        textures,
        lightmaps,
        baked_sun_cache,
        static_sun,
        deluxemaps,
        texture_clamp,
        detail_texture_by_base,
        primary_skybox,
        reflection_probes,
        footprint_mark_textures,
        rnm_lightmaps,
        rnm_lightmaps_id,
        ..
    } = world;
    // `world.lightmaps` already contains the selected original or composed pages.
    // Inline BSP models must share those pages with the world so they do not
    // snap back to their authored/daytime lightmaps when relighting completes.
    let footprint_marks = surface_deformation.mark_views(std::array::from_fn(|slot| {
        &footprint_mark_textures[slot]
            .and_then(|index| textures.get(index))
            .unwrap_or(white)
            .view
    }));
    let surface_deformation_buffer = surface_deformation.buffer();
    let deformation_field_views = surface_deformation.field_views();
    let deformation_field_sampler = surface_deformation.field_sampler();
    // Resolve the cache/sun state once; the per-batch work below then only
    // reads shared wgpu handles and writes its own batch, so it runs on the
    // rayon pool. wgpu bind group creation is thread-safe, and a full rebuild
    // (lightmap composition, snow field, AO) is ~25k batches on large maps.
    // Direct lamp composition and indirect irradiance have independent slots.
    let composed_local_flux = if baked_sun_cache.as_ref().is_some_and(|c| c.active && c.has_composition())
        && static_sun.local_ready() { static_sun.local_flux.as_slice() } else { &[] };
    let sun_aux = baked_sun_cache.as_ref().filter(|c| c.active).map_or(&[][..], |c| c.sun_aux());
    let sun_detail = baked_sun_cache.as_ref().filter(|c| c.active).map_or(&[][..], |c| c.sun_detail());
    let sky_share = static_sun.weather_light.pages.as_slice();
    let world_lightmaps = static_sun.weather_light.lightmaps(lightmaps);
    let unbaked_inline_lightmaps = baked_sun_cache.as_ref().filter(|c| c.active)
        .map_or(lightmaps.as_slice(), |c| c.original.as_slice());
    let textures = textures.as_slice();
    let deluxemaps = deluxemaps.as_slice();
    let texture_clamp = texture_clamp.as_slice();
    let reflection_probes = &*reflection_probes;
    let detail_texture_by_base = &*detail_texture_by_base;
    let primary_skybox = &*primary_skybox;
    let footprint_marks = &footprint_marks;
    use rayon::prelude::*;
    // Batches with an equal WorldBindKey get identical bind groups: create one
    // set per distinct key (in parallel) and share the handles.
    let surfel_atlas = *rnm_lightmaps_id & crate::renderer::lighting::surfel_gi::ATLAS_PAGE_ID_BIT != 0;
    let lighting_set = |batch: &crate::renderer::WorldBatch| {
        let unbaked_inline = batch.is_inline_entity && !batch.inline_baked_lightmap;
        let exclude_atlas = batch.is_inline_entity && surfel_atlas;
        u8::from(unbaked_inline) | (u8::from(exclude_atlas) << 1)
    };
    let mut batches: Vec<&mut crate::renderer::WorldBatch> = coarse_batches.iter_mut().chain(full_batches.iter_mut())
        .filter(|batch| wanted(batch)).collect();
    let keys: Vec<WorldBindKey> = batches.iter()
        .map(|batch| {
            let detail = detail_texture_for_source(
                &batch.source, detail_texture, detail_texture_auto,
                detail_auto_textures, detail_texture_by_base,
            );
            WorldBindKey::new(
                &batch.source, detail, lighting_set(batch), &batch._material_buffer,
                &batch.additive_uniforms, &batch._fog_buffer,
                batch._authored_glow_fog_buffer.as_ref(),
            )
        })
        .collect();
    let representatives = bind_group_representatives(keys.iter());
    drop(keys);
    let created: Vec<Option<(wgpu::BindGroup, wgpu::BindGroup, Option<wgpu::BindGroup>, Option<WorldBatchAnimation>)>> =
        batches.par_iter().enumerate().map(|(index, batch)| {
        if representatives[index] != index {
            return None;
        }
        crate::thread_activity::label_rayon_worker();
        let local_lightmaps = if !batch.is_inline_entity || batch.inline_baked_lightmap {
            composed_local_flux
        } else { &[] };
        let gi_lightmaps = if !batch.is_inline_entity || (batch.inline_baked_lightmap && !surfel_atlas) {
            rnm_lightmaps.as_slice()
        } else { &[] };
        // Only model surfaces with original BSP lightmap charts use the
        // composed bake; vertex-lit/no-chart surfaces retain authored pages.
        let lightmaps = if batch.is_inline_entity && !batch.inline_baked_lightmap {
            unbaked_inline_lightmaps
        } else { world_lightmaps };
        // Do not apply a static correction to an authored-only moving inline page.
        let sun_detail = if batch.is_inline_entity && !batch.inline_baked_lightmap { &[][..] } else { sun_detail };
        // Nor the sky share: nothing was traced for that page region.
        let sky_share = if batch.is_inline_entity && !batch.inline_baked_lightmap { &[][..] } else { sky_share };
        let selected_detail_texture = detail_texture_for_source(
            &batch.source,
            detail_texture,
            detail_texture_auto,
            detail_auto_textures,
            detail_texture_by_base,
        );
        let bind_group = create_world_bind_group(
            device,
            surface_layout,
            white,
            missing,
            flat_normal,
            repeat_sampler,
            clamp_sampler,
            pbr_repeat_sampler,
            pbr_clamp_sampler,
            lightmap_sampler,
            sky_sampler,
            selected_detail_texture,
            textures,
            lightmaps, local_lightmaps, gi_lightmaps, sun_aux, sun_detail, sky_share,
            deluxemaps,
            texture_clamp,
            *primary_skybox,
            footprint_marks,
            reflection_probes,
            &batch.source,
            &batch._material_buffer,
            &batch.additive_uniforms,
            &batch._fog_buffer,
            surface_deformation_buffer,
            deformation_field_views,
            deformation_field_sampler,
        );
        let fast_bind_group = create_fast_world_bind_group(
            device,
            fast_surface_layout,
            white,
            missing,
            repeat_sampler,
            clamp_sampler,
            lightmap_sampler,
            sky_sampler,
            textures,
            lightmaps, local_lightmaps, sun_aux, sun_detail, sky_share,
            texture_clamp,
            *primary_skybox,
            footprint_marks,
            &batch.source,
            &batch._material_buffer,
            &batch.additive_uniforms,
            surface_deformation_buffer,
            deformation_field_views,
            deformation_field_sampler,
        );
        let authored_glow_bind_group = batch._authored_glow_fog_buffer.as_ref().map(|glow_fog| {
            create_world_bind_group(
                device, surface_layout, white, missing, flat_normal,
                repeat_sampler, clamp_sampler, pbr_repeat_sampler, pbr_clamp_sampler,
                lightmap_sampler, sky_sampler, selected_detail_texture,
                textures, lightmaps, local_lightmaps, gi_lightmaps, sun_aux, sun_detail, sky_share, deluxemaps, texture_clamp, *primary_skybox,
                footprint_marks, reflection_probes, &batch.source,
                &batch._material_buffer, &batch.additive_uniforms, glow_fog, surface_deformation_buffer,
                deformation_field_views, deformation_field_sampler,
            )
        });
        let animation = build_world_animation(
            &batch.source, &bind_group, &fast_bind_group,
            &authored_glow_bind_group,
            |alternate| WorldAnimationFrame {
                full: create_world_bind_group(
                    device, surface_layout, white, missing, flat_normal,
                    repeat_sampler, clamp_sampler, pbr_repeat_sampler, pbr_clamp_sampler,
                    lightmap_sampler, sky_sampler, selected_detail_texture,
                    textures, lightmaps, local_lightmaps, gi_lightmaps, sun_aux, sun_detail, sky_share, deluxemaps, texture_clamp, *primary_skybox,
                    footprint_marks, reflection_probes, alternate,
                    &batch._material_buffer, &batch.additive_uniforms, &batch._fog_buffer, surface_deformation_buffer,
                    deformation_field_views, deformation_field_sampler,
                ),
                fast: create_fast_world_bind_group(
                    device, fast_surface_layout, white, missing, repeat_sampler, clamp_sampler,
                    lightmap_sampler, sky_sampler, textures, lightmaps, local_lightmaps, sun_aux, sun_detail, sky_share, texture_clamp,
                    *primary_skybox, footprint_marks, alternate, &batch._material_buffer,
            &batch.additive_uniforms,
                    surface_deformation_buffer, deformation_field_views, deformation_field_sampler,
                ),
                glow: batch._authored_glow_fog_buffer.as_ref().map(|glow_fog| {
                    create_world_bind_group(
                        device, surface_layout, white, missing, flat_normal,
                        repeat_sampler, clamp_sampler, pbr_repeat_sampler, pbr_clamp_sampler,
                        lightmap_sampler, sky_sampler, selected_detail_texture,
                        textures, lightmaps, local_lightmaps, gi_lightmaps, sun_aux, sun_detail, sky_share, deluxemaps, texture_clamp, *primary_skybox,
                        footprint_marks, reflection_probes, alternate,
                        &batch._material_buffer, &batch.additive_uniforms, glow_fog, surface_deformation_buffer,
                        deformation_field_views, deformation_field_sampler,
                    )
                }),
            },
        );
        Some((bind_group, fast_bind_group, authored_glow_bind_group, animation))
    }).collect();
    let mut created = created;
    for (index, batch) in batches.iter_mut().enumerate() {
        let representative = representatives[index];
        if representative == index {
            let (bind_group, fast_bind_group, glow, animation) =
                created[index].clone().expect("representative bind groups were created");
            batch.bind_group = bind_group;
            batch.fast_bind_group = fast_bind_group;
            batch.authored_glow_bind_group = glow;
            batch.animation = animation;
        } else {
            let (bind_group, fast_bind_group, glow, animation) = created[representative]
                .as_ref()
                .expect("representative precedes its sharers");
            batch.bind_group = bind_group.clone();
            batch.fast_bind_group = fast_bind_group.clone();
            batch.authored_glow_bind_group = glow.clone();
            batch.animation = animation.clone();
        }
    }
    created.clear();
    sync_auto4_bind_groups(world);
}

/// Cache frame-specific bind groups at upload/rebuild time, never during draw.
/// Factory is skipped entirely for static stages and the first animation image
/// reuses the ordinary stage's already allocated resource group.
pub(in crate::renderer) fn build_world_animation(
    source: &DrawBatch,
    first_full: &wgpu::BindGroup,
    first_fast: &wgpu::BindGroup,
    first_glow: &Option<wgpu::BindGroup>,
    mut make: impl FnMut(&DrawBatch) -> WorldAnimationFrame,
) -> Option<WorldBatchAnimation> {
    let animation = source.animation.as_ref()?;
    if animation.frames.len() <= 1 {
        return None;
    }
    let mut frames = Vec::with_capacity(animation.frames.len());
    frames.push(WorldAnimationFrame {
        full: first_full.clone(),
        fast: first_fast.clone(),
        glow: first_glow.clone(),
    });
    for &texture in animation.frames.iter().skip(1) {
        let mut alternate = source.clone();
        alternate.texture = Some(texture);
        alternate.animation = None;
        frames.push(make(&alternate));
    }
    Some(WorldBatchAnimation { frames, selected: 0 })
}

/// TaystJK uses shaderTime = refdef.floatTime - shader.timeOffset.
/// Scan only world batches; static batches have no animation and do no work.
pub(in crate::renderer) fn advance_world_animations(world: &mut WorldGpu, shader_time: f32) {
    let mut changed = false;
    let animated = world.animated_batches.get_or_insert_with(|| {
        let coarse = world.coarse_batches.iter().enumerate().map(|(i, b)| (false, i, b));
        let full = world.full_batches.iter().enumerate().map(|(i, b)| (true, i, b));
        let batches = coarse.chain(full)
            .filter(|(_, _, batch)| batch.source.animation.is_some())
            .map(|(set, i, _)| (set, i))
            .collect();
        let auto4 = (0..world.auto4_batches.len())
            .filter_map(|index| {
                let source = auto4_bind_source(index, world.auto4_variant_base, &world.auto4_variant_members)?;
                world.full_batches.get(source)?.source.animation.is_some().then_some((index, source))
            })
            .collect();
        super::types::AnimatedBatches { batches, auto4 }
    });
    for &(full, index) in &animated.batches {
        let batch = if full { &mut world.full_batches[index] } else { &mut world.coarse_batches[index] };
        let Some(animation) = batch.animation.as_mut() else { continue };
        let Some(definition) = batch.source.animation.as_ref() else { continue };
        let time = jka_assets::shader::shader_time(shader_time, batch.source.shader_time_offset, batch.source.shader_clamp_time);
        let selected = definition.frame_index(time);
        if animation.selected == selected { continue; }
        let frame = &animation.frames[selected];
        batch.bind_group = frame.full.clone();
        batch.fast_bind_group = frame.fast.clone();
        batch.authored_glow_bind_group = frame.glow.clone();
        animation.selected = selected;
        changed = true;
    }
    if changed {
        for &(index, source) in &animated.auto4 {
            let full = &world.full_batches[source];
            let batch = &mut world.auto4_batches[index];
            batch.bind_group = full.bind_group.clone();
            batch.fast_bind_group = full.fast_bind_group.clone();
            batch.authored_glow_bind_group = full.authored_glow_bind_group.clone();
        }
    }
}
