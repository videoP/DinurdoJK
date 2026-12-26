use super::*;
use crate::renderer::{
    block_on, uniform_entry, upload_texture, DynamicWireframeClass, FxGpuSpriteInstance,
    FxGpuSprites, Ghoul2GpuBone, Ghoul2GpuDrawUniform, TextureData,
};

#[test]
#[ignore = "requires a Vulkan GPU"]
fn fx_survives_raster_rt_and_back_preparation() {
    block_on(async {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY,
                required_limits: adapter.limits(),
                experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
                ..Default::default()
            })
            .await
            .unwrap();
        let camera = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &crate::foliage::camera_layout_entries(),
        });
        let white = upload_texture(
            &device,
            &queue,
            &TextureData {
                label: "state-test-white".into(),
                width: 1,
                height: 1,
                rgba: (vec![255; 4]).into(),
                source: None,
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: true,
            },
        );
        let mut models = DynamicModelRenderer::new(
            crate::renderer::image_cache::DeviceImages::new(device.clone(), queue.clone()),
            &camera,
            &crate::ocean::optics::layout(&device),
            wgpu::TextureFormat::Bgra8UnormSrgb,
            1,
            &white,
        );
        let mut jobs = PipelineJobManager::new();
        let surface = DynamicModelSurface {
            min_light: false,
            geometry_source: crate::renderer::ModelGeometrySource::Fx,
            authored_lighting: false,
            material_trace: None,
            entity_num: 7,
            wireframe_class: DynamicWireframeClass::Entity,
            raster_visible: true, portal_only: false,
            vertices: Arc::new(Vec::new()),
            indices: Arc::new(Vec::new()),
            lighting_origin: None,
            rt_rigid: None,
            ao_glm: None,
            rt_skinned_key: None,
            ghoul2_gpu: None,
            cloth_gpu: None, fx_gpu_sprites: Some(FxGpuSprites {
                resident: None,
                instances: Arc::new(vec![FxGpuSpriteInstance::zeroed(); 2]),
                blob_shadow: false, ground_marker: false, lightning: false, rope: false, saber: false,
            }),
            texture: None,
            alpha_mode: DynamicModelAlphaMode::AdditiveOne,
            authored_glow: true,
        };
        for rt in [false, true, false, true] {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                models.prepare(
                    &mut crate::renderer::brightness::BakedBrightness::default(),
                    &mut jobs,
                    &device,
                    &queue,
                    std::slice::from_ref(&surface),
                    glam::Vec3::ZERO,
                    None,
                    None,
                    false,
                    rt,
                    rt,
                    true,
                );
                assert_eq!(
                    models.fx_sprite_draws.len(),
                    1,
                    "sprite draw dropped with RT={rt}"
                );
                assert_eq!(models.fx_sprite_draws[0].instance_count, 2);
                assert!(models.fx_sprite_draws[0].authored_glow);
                if models.rt_prepared == rt && models.fx_sprite_pipeline_ready(surface.alpha_mode) {
                    break;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "FX did not become renderable with RT={rt}"
                );
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    });
}

/// Adaptive instancing must see small groups, scattered two-player groups,
/// and repeats late in a long submission list. The companion cannot be
/// instanced with other players, and transparency remains order-preserving.
#[test]
fn ghoul2_adaptive_batching_detects_real_savings_without_sampling() {
    use crate::renderer::{DynamicModelAlphaMode as Alpha, Ghoul2PendingDraw};
    use bytemuck::Zeroable;

    fn surface(entity: u16, mesh: &str, alpha: Alpha) -> Ghoul2PendingDraw {
        Ghoul2PendingDraw {
            skin_gore: None,
            entity_num: entity, portal_only: false,
            mesh_key: Arc::from(mesh),
            texture_key: Some(Arc::from("common_skin")),
            alpha_mode: alpha,
            wireframe_class: DynamicWireframeClass::Player,
            authored_glow: false,
            source_material: false,
            texture_binding_id: 1,
            uniform: Ghoul2GpuDrawUniform::zeroed(),
            sequence: 0,
            batch_hash: None,
            batch_group_id: None,
        }
    }
    let mut counts = HashMap::new();
    let mut small = vec![
        surface(1, "body", Alpha::Opaque),
        surface(1, "head", Alpha::Opaque),
        surface(2, "body", Alpha::Opaque),
        surface(2, "head", Alpha::Opaque),
    ];
    assert!(DynamicModelRenderer::should_adaptively_batch(
        &mut small, false, true, None, &mut counts));

    let mut tail: Vec<_> = (0..150)
        .map(|i| surface(i as u16, &format!("unique_mesh_{i}"), Alpha::Opaque))
        .collect();
    tail.extend([surface(201, "late", Alpha::Opaque),
        surface(202, "late", Alpha::Opaque), surface(203, "late", Alpha::Opaque)]);
    assert!(DynamicModelRenderer::should_adaptively_batch(
        &mut tail, false, true, None, &mut counts));

    let mut excluded = vec![surface(9, "body", Alpha::Opaque),
        surface(9, "body", Alpha::Opaque), surface(9, "body", Alpha::Opaque)];
    assert!(!DynamicModelRenderer::should_adaptively_batch(
        &mut excluded, false, true, Some(9), &mut counts));
    for draw in &mut excluded { draw.alpha_mode = Alpha::Blend; draw.batch_hash = None; }
    assert!(!DynamicModelRenderer::should_adaptively_batch(
        &mut excluded, false, true, None, &mut counts));

    // Same surface in different pipeline classes cannot be merged.
    let mut materials = vec![surface(1, "body", Alpha::Opaque),
        surface(2, "body", Alpha::Opaque), surface(3, "body", Alpha::Opaque)];
    materials[1].source_material = true;
    assert!(!DynamicModelRenderer::should_adaptively_batch(
        &mut materials, false, true, None, &mut counts));
    // Glow and wireframe class boundaries are only necessary in their
    // relevant render modes.
    materials[1].source_material = false;
    materials[1].authored_glow = true;
    materials[2].wireframe_class = DynamicWireframeClass::Entity;
    for draw in &mut materials { draw.batch_hash = None; }
    assert!(!DynamicModelRenderer::should_adaptively_batch(
        &mut materials, true, true, None, &mut counts));
    assert!(DynamicModelRenderer::should_adaptively_batch(
        &mut materials, false, false, None, &mut counts));
}

#[test]
fn ghoul2_material_sort_keeps_instance_keys_contiguous_and_ordered() {
    use crate::renderer::{DynamicModelAlphaMode as Alpha, Ghoul2PendingDraw};
    use bytemuck::Zeroable;
    let make = |seq: u32, mesh: &str, texture_id: u64, source: bool, alpha: Alpha| {
        Ghoul2PendingDraw {
            skin_gore: None,
            entity_num: seq as u16, portal_only: false,
            mesh_key: Arc::from(mesh),
            texture_key: Some(Arc::from(format!("skin{texture_id}"))),
            alpha_mode: alpha,
            wireframe_class: DynamicWireframeClass::Player,
            authored_glow: false,
            source_material: source,
            texture_binding_id: texture_id,
            uniform: Ghoul2GpuDrawUniform::zeroed(),
            sequence: seq,
            batch_hash: None,
            batch_group_id: None,
        }
    };
    let mut draws = vec![
        make(0, "mesh1", 5, false, Alpha::Opaque),
        make(1, "mesh1", 6, false, Alpha::Opaque),
        make(2, "overlay1", 1, false, Alpha::Blend),
        make(3, "mesh1", 5, false, Alpha::Opaque),
        make(4, "mesh2", 5, false, Alpha::Opaque),
        make(5, "mesh1", 5, true, Alpha::Opaque),
        make(6, "mesh1", 5, true, Alpha::Opaque),
        make(7, "overlay2", 1, false, Alpha::Blend),
    ];
    for draw in &mut draws {
        if draw.alpha_mode == Alpha::Opaque {
            draw.batch_hash = Some(DynamicModelRenderer::ghoul2_batch_hash(draw, false));
        }
    }
    DynamicModelRenderer::sort_ghoul2_pending(&mut draws, false, false, None);
    // Source material/pipeline is never interleaved with non-Source.
    assert!(draws[..3].iter().all(|d| !d.source_material && d.texture_binding_id == 5));
    assert_eq!(draws[3].texture_binding_id, 6);
    assert!(draws[4..6].iter().all(|d| d.source_material && d.texture_binding_id == 5));
    // The two copies of mesh1 must stay adjacent (one instanced draw).
    let non_source_mesh1: Vec<usize> = draws.iter().enumerate()
        .filter(|(_, d)| !d.source_material && d.mesh_key.as_ref() == "mesh1" && d.texture_binding_id == 5)
        .map(|(i, _)| i).collect();
    assert_eq!(non_source_mesh1.len(), 2);
    assert_eq!(non_source_mesh1[0] + 1, non_source_mesh1[1]);
    assert_eq!((draws[6].sequence, draws[7].sequence), (2, 7));
    // Even if a textured character is hidden in the companion view, it must
    // stay outside opaque instance groups, and ordered draws stay ordered.
    DynamicModelRenderer::sort_ghoul2_pending(&mut draws, false, false, Some(3));
    assert_eq!(draws.iter().filter(|d| d.alpha_mode == Alpha::Blend)
        .map(|d| d.sequence).collect::<Vec<_>>(), vec![2, 7]);
}

/// Visible grouping refreshes every rendered frame, not on server snapshots.
/// Permanent group IDs are constant; eligibility, companion view, LOD and
/// appearance are evaluated against the current submissions.
#[test]
fn cached_ghoul2_grouping_updates_every_frame_without_full_surface_sort() {
    use crate::renderer::{DynamicModelAlphaMode as Alpha, Ghoul2BatchMode, Ghoul2PendingDraw};
    use bytemuck::Zeroable;
    let make = |entity: u16, id: Option<u64>, alpha: Alpha, texture: u64| Ghoul2PendingDraw {
        skin_gore: None,
        entity_num: entity, portal_only: false,
        mesh_key: Arc::from(format!("mesh{}", id.unwrap_or(0))),
        texture_key: Some(Arc::from(format!("texture{texture}"))),
        alpha_mode: alpha,
        wireframe_class: DynamicWireframeClass::Player,
        authored_glow: false,
        source_material: false,
        texture_binding_id: texture,
        uniform: Ghoul2GpuDrawUniform::zeroed(),
        sequence: entity as u32,
        batch_hash: None,
        batch_group_id: id,
    };
    let mut lookup = HashMap::new();
    let mut groups = Vec::new();
    let mut sort = Vec::new();
    let mut order = Vec::new();
    let mut frame = vec![
        make(1, Some(41), Alpha::Opaque, 3),
        make(2, Some(90), Alpha::Opaque, 1),
        make(3, Some(41), Alpha::Opaque, 3),
        make(4, Some(90), Alpha::Opaque, 1),
        make(5, None, Alpha::Blend, 6),
        make(6, Some(41), Alpha::Opaque, 3),
    ];
    let batch = |draws: &[Ghoul2PendingDraw], excluded: Option<u16>,
        lookup: &mut HashMap<(u64, u32), usize>,
        groups: &mut Vec<crate::renderer::models::prepare::Ghoul2FrameGroup>,
        sort: &mut Vec<usize>, order: &mut Vec<usize>| {
        DynamicModelRenderer::prepare_cached_ghoul2_order(
            draws, true, excluded, Ghoul2BatchMode::Adaptive, lookup, groups, sort, order)
    };
    assert!(batch(&frame, None, &mut lookup, &mut groups, &mut sort, &mut order));
    assert_eq!(order, [1, 3, 0, 2, 5, 4]); // Texture locality, blend last.
    let first_group_capacity = groups.len();
    // Next frame: same static mesh IDs, different visibility and companion.
    frame.remove(3);
    assert!(!batch(&frame, Some(3), &mut lookup, &mut groups, &mut sort, &mut order));
    assert!(order.is_empty()); // Adaptive preserves incoming order.
    assert!(groups.len() >= first_group_capacity); // Buckets reused.
    // New model/appearance and one dynamic mask pipeline, no snapshot involved.
    frame.push(make(7, Some(91), Alpha::Mask, 7));
    frame.push(make(8, Some(91), Alpha::Mask, 7));
    frame.push(make(9, Some(91), Alpha::Mask, 7));
    assert!(batch(&frame, Some(3), &mut lookup, &mut groups, &mut sort, &mut order));
    let positioned: Vec<u16> = order.iter().map(|&i| frame[i].entity_num).collect();
    let masked = positioned.iter().position(|&entity| entity == 7).unwrap();
    assert_eq!(&positioned[masked..masked + 3], &[7, 8, 9]);
    // Excluded and blended draws retain their original relative order.
    assert_eq!(&positioned[positioned.len() - 2..], &[3, 5]);
    assert!(DynamicModelRenderer::prepare_cached_ghoul2_order(
        &frame, true, None, Ghoul2BatchMode::Force,
        &mut lookup, &mut groups, &mut sort, &mut order,
    ));
    assert_eq!(order.len(), frame.len());
    assert!(order.iter().all(|&index| index < frame.len()));
}

/// Even identical mesh/material IDs cannot cross wireframe classes when the
/// renderer requests separate classes; the fast path must match the old path.
#[test]
fn cached_ghoul2_grouping_honors_wireframe_class_and_alpha() {
    use crate::renderer::{DynamicModelAlphaMode as Alpha, Ghoul2BatchMode, Ghoul2PendingDraw};
    use bytemuck::Zeroable;
    let make = |num: u16, alpha, wireframe_class, group| Ghoul2PendingDraw {
        skin_gore: None,
        entity_num: num, portal_only: false, mesh_key: Arc::from("model#surface1"),
        texture_key: Some(Arc::from("common_skin")),
        alpha_mode: alpha, wireframe_class, authored_glow: false,
        source_material: false, texture_binding_id: 1,
        uniform: Ghoul2GpuDrawUniform::zeroed(), sequence: num as u32,
        batch_hash: None, batch_group_id: group,
    };
    let mut lookup = HashMap::new();
    let mut groups = Vec::new();
    let mut sort = Vec::new();
    let mut order = Vec::new();
    let a = make(1, Alpha::Opaque, DynamicWireframeClass::Player, Some(42));
    let b = make(2, Alpha::Opaque, DynamicWireframeClass::Entity, Some(42));
    let c = make(3, Alpha::Blend, DynamicWireframeClass::Player, None);
    let frame = [a, b, c];
    assert!(!DynamicModelRenderer::prepare_cached_ghoul2_order(
        &frame, true, None, Ghoul2BatchMode::Adaptive,
        &mut lookup, &mut groups, &mut sort, &mut order,
    ));
    assert!(DynamicModelRenderer::prepare_cached_ghoul2_order(
        &frame, false, None, Ghoul2BatchMode::Force,
        &mut lookup, &mut groups, &mut sort, &mut order,
    ));
    assert_eq!(order, [0, 1, 2]);
    assert_eq!(groups[0].indices.as_slice(), &[0, 1]);
}

/// RT-only geometry must keep casting without publishing a raster draw.
#[test]
fn rt_surface_ranges_keep_raster_and_caster_visibility_independent() {
    let mut surface = DynamicModelSurface {
        min_light: false,
        geometry_source: crate::renderer::ModelGeometrySource::Fx,
        authored_lighting: false,
        material_trace: None,
        entity_num: 7,
        wireframe_class: DynamicWireframeClass::Entity,
        raster_visible: false,
        portal_only: true,
        vertices: Arc::new(Vec::new()),
        indices: Arc::new(Vec::new()),
        lighting_origin: None,
        rt_rigid: None,
        ao_glm: None,
        rt_skinned_key: Some(Arc::from("mesh")),
        ghoul2_gpu: None,
        cloth_gpu: None,
        fx_gpu_sprites: None,
        texture: None,
        alpha_mode: DynamicModelAlphaMode::Mask,
        authored_glow: true,
    };
    let mut draws = Vec::new();
    let mut casters = Vec::new();
    record_rt_surface_ranges(&mut draws, &mut casters, &surface, None, 17, 23, 5, 9);
    assert!(draws.is_empty());
    assert_eq!(casters.len(), 1);
    assert!(casters[0].key.non_opaque);
    assert_eq!(casters[0].key.entity_num, 7);
    assert_eq!(casters[0].key.mesh_key.as_ref(), "mesh");
    assert_eq!((casters[0].first_vertex, casters[0].vertex_count), (17, 5));
    assert_eq!((casters[0].first_index, casters[0].index_count), (23, 9));

    surface.raster_visible = true;
    surface.alpha_mode = DynamicModelAlphaMode::Blend;
    record_rt_surface_ranges(&mut draws, &mut casters, &surface, Some(Arc::from("skin")), 29, 32, 3, 6);
    assert_eq!(casters.len(), 1, "blended surface must not cast");
    assert_eq!(draws.len(), 1);
    assert_eq!((draws[0].base_vertex, draws[0].first_index, draws[0].index_count), (29, 32, 6));
    assert_eq!(draws[0].texture_key.as_deref(), Some("skin"));
    assert!(draws[0].portal_only && draws[0].authored_glow);

    surface.alpha_mode = DynamicModelAlphaMode::Opaque;
    record_rt_surface_ranges(&mut draws, &mut casters, &surface, None, 40, 50, 4, 6);
    assert_eq!((draws.len(), casters.len()), (2, 2));
    assert!(!casters[1].key.non_opaque);

    surface.ao_glm = None;
    surface.rt_skinned_key = None;
    record_rt_surface_ranges(&mut draws, &mut casters, &surface, None, 60, 70, 4, 6);
    assert_eq!((draws.len(), casters.len()), (3, 2));
}
