//! Diagnostics inspector.
use crate::renderer::{
    barycentric_coordinates, legacy_dlight_diagnostic, legacy_dlight_surface_mask, ocean_surface_key, ray_hits_aabb,
    scene, vertex_dlight_cpu, BlendMode, Camera, DrawClass, DynamicLightsMode, DynamicModelSurface,
    DynamicShadowsMode, DynamicWireframeClass, InspectorEntityHint, Mat4, PathBuf, Renderer,
    SurfaceInspectorInfo, SurfaceInspectorSection, TcGen, TextureData, Vec2, Vec3, Vec4,
    OceanPromotionDecision, PBR_PROFILE_MATERIALS, PBR_PROFILE_PARALLAX_OCCLUSION,
    SHADOW_CASCADES,
};

/// `color` is exactly the RGBA supplied to the BSP vertex shader, after lightstyle selection.
pub(in crate::renderer) type InspectorVertex = crate::renderer::GpuVertex;

/// The map's decoded triangle list as `DrawBatch::vertices` indexes it: the
/// world, then the inline models in their compiled pose. The world part is the
/// array the baked-light caches keep, not a copy.
pub(in crate::renderer) struct InspectorVertices {
    pub(in crate::renderer) world: std::sync::Arc<Vec<InspectorVertex>>,
    pub(in crate::renderer) inline: Vec<InspectorVertex>,
}

impl InspectorVertices {
    pub(in crate::renderer) fn len(&self) -> usize { self.world.len() + self.inline.len() }

    /// `None` outside the map, or across the end of the world part: no batch spans both.
    pub(in crate::renderer) fn get(&self, range: std::ops::Range<usize>) -> Option<&[InspectorVertex]> {
        let world = self.world.len();
        if range.start < world || range.end <= world {
            self.world.get(range)
        } else {
            self.inline.get(range.start - world..range.end - world)
        }
    }
}

#[derive(Debug, Clone)]
pub(in crate::renderer) struct InspectorTextureMeta {
    pub(in crate::renderer) label: String,
    pub(in crate::renderer) source: Option<PathBuf>,
    pub(in crate::renderer) width: u32,
    pub(in crate::renderer) height: u32,
    pub(in crate::renderer) mip_level_count: u32,
    pub(in crate::renderer) clamp: bool,
    pub(in crate::renderer) srgb: bool,
    pub(in crate::renderer) sampled_rgb_min: [u8; 3],
    pub(in crate::renderer) sampled_rgb_max: [u8; 3],
    pub(in crate::renderer) sampled_alpha_min: u8,
    pub(in crate::renderer) sampled_alpha_max: u8,
    pub(in crate::renderer) sampled_alpha_mean: f32,
    pub(in crate::renderer) sampled_alpha_opaque_percent: f32,
    pub(in crate::renderer) sampled_luma_mean: f32,
    pub(in crate::renderer) sampled_luma_stddev: f32,
}

pub(in crate::renderer) fn inspector_texture_meta(texture: &TextureData) -> InspectorTextureMeta {
    // Keep this cheap even on huge texture packs: sample at most ~4096 base-level
    // pixels. This lets Surface Inspector distinguish a genuinely flat source image
    // from a textured image that is being flattened later by UV/mip sampling.
    let pixel_count = (texture.width as usize)
        .saturating_mul(texture.height as usize)
        .min(texture.rgba.len() / 4);
    let step = pixel_count.div_ceil(4096).max(1);
    let mut minimum = [u8::MAX; 3];
    let mut maximum = [u8::MIN; 3];
    let mut alpha_min = u8::MAX;
    let mut alpha_max = u8::MIN;
    let mut alpha_sum = 0_u64;
    let mut alpha_opaque_count = 0_u64;
    let mut luma_sum = 0.0_f64;
    let mut luma_sq_sum = 0.0_f64;
    let mut samples = 0_u64;
    for pixel in (0..pixel_count).step_by(step) {
        let offset = pixel * 4;
        let rgb = [
            texture.rgba[offset],
            texture.rgba[offset + 1],
            texture.rgba[offset + 2],
        ];
        for channel in 0..3 {
            minimum[channel] = minimum[channel].min(rgb[channel]);
            maximum[channel] = maximum[channel].max(rgb[channel]);
        }
        let alpha = texture.rgba[offset + 3];
        alpha_min = alpha_min.min(alpha);
        alpha_max = alpha_max.max(alpha);
        alpha_sum += u64::from(alpha);
        alpha_opaque_count += u64::from(alpha == u8::MAX);
        let luma =
            0.2126 * f64::from(rgb[0]) + 0.7152 * f64::from(rgb[1]) + 0.0722 * f64::from(rgb[2]);
        luma_sum += luma;
        luma_sq_sum += luma * luma;
        samples += 1;
    }
    let (mean, stddev) = if samples == 0 {
        (0.0, 0.0)
    } else {
        let mean = luma_sum / samples as f64;
        let variance = (luma_sq_sum / samples as f64 - mean * mean).max(0.0);
        (mean as f32, variance.sqrt() as f32)
    };
    InspectorTextureMeta {
        label: texture.label.clone(),
        source: texture.source.clone(),
        width: texture.width,
        height: texture.height,
        mip_level_count: texture.mip_level_count,
        clamp: texture.clamp,
        srgb: texture.srgb,
        sampled_rgb_min: minimum,
        sampled_rgb_max: maximum,
        sampled_alpha_min: if samples == 0 { 0 } else { alpha_min },
        sampled_alpha_max: alpha_max,
        sampled_alpha_mean: if samples == 0 { 0.0 } else { alpha_sum as f32 / samples as f32 },
        sampled_alpha_opaque_percent: if samples == 0 { 0.0 } else { 100.0 * alpha_opaque_count as f32 / samples as f32 },
        sampled_luma_mean: mean,
        sampled_luma_stddev: stddev,
    }
}

/// Snapshot the already-prepared stage animations and their last GPU bind-
/// group selection. This intentionally runs only for an explicit /trace: it
/// does not inspect/re-resolve shader assets or add work to a render frame.
fn shader_animation_trace(
    bsp_shader: Option<&str>,
    debug: Option<&scene::MaterialDebugEntry>,
    prepared: &[&crate::renderer::WorldBatch],
    textures: &[InspectorTextureMeta],
    raw_time: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    lines.push(format!("BSP SOURCE SHADER: {}", bsp_shader.unwrap_or("<unknown>")));
    match debug.and_then(|entry| entry.remapped_to.as_deref()) {
        Some(target) => {
            lines.push(format!("REMAP DESTINATION: {target}"));
            lines.push(format!("REMAP RESOLUTION: {}",
                if debug.is_some_and(|entry| entry.remap_target_resolved) {
                    "APPLIED (destination stages prepared)"
                } else {
                    "TARGET NOT FOUND (original stages retained)"
                }));
        }
        None => lines.push("REMAP DESTINATION: <none; original material>".into()),
    }
    lines.push(format!("RENDERER ANIMATION CLOCK: {raw_time:.6} s (snapshot when trace was taken)"));
    lines.push("STAGE NUMBERS BELOW ARE PREPARED GPU STAGES (not necessarily authored stages after lightmap folding).".into());

    let mut animated_stages = 0;
    for (draw_index, draw) in prepared.iter().enumerate() {
        for (stage_index, stage) in std::iter::once(&draw.source)
            .chain(draw.source.additive_companions.iter())
            .enumerate()
        {
            let Some(definition) = stage.animation.as_ref() else { continue; };
            animated_stages += 1;
            let shader_time = jka_assets::shader::shader_time(
                raw_time, stage.shader_time_offset, stage.shader_clamp_time,
            );
            let expected = definition.frame_index(shader_time);
            // A fused stage should not be animated, because additive fusion
            // explicitly excludes animMaps. Report this if that invariant is
            // ever violated rather than claiming it has an independent binding.
            let gpu_selected = (stage_index == 0)
                .then(|| draw.animation.as_ref().map(|animation| animation.selected))
                .flatten();
            lines.push(format!(
                "PREPARED DRAW {} / STAGE {}: animMap fps={:.6} frames={} mode={}",
                draw_index + 1, stage_index + 1, definition.fps,
                definition.frames.len(),
                if definition.one_shot { "ONE-SHOT" } else { "LOOP" },
            ));
            lines.push(format!(
                "  timeOffset={:.6} s clampTime={} effective shaderTime={shader_time:.6} s",
                stage.shader_time_offset,
                stage.shader_clamp_time.map_or_else(|| "<none>".to_owned(), |s| format!("{s:.6} s")),
            ));
            lines.push(format!(
                "  CALCULATED FRAME: {expected}    GPU-BOUND FRAME: {}",
                gpu_selected.map_or_else(|| "<not separately bound>".to_owned(), |f| f.to_string()),
            ));
            if let Some(selected) = gpu_selected {
                if selected != expected {
                    lines.push("  FRAME DIFFERENCE: calculated index and last installed GPU binding differ; the render thread can be one frame ahead/behind this snapshot".into());
                }
            } else if stage_index > 0 {
                lines.push("  WARNING: animated additive companion was fused without its own frame binding".into());
            } else if definition.frames.len() <= 1 {
                lines.push("  NOTE: single-frame animation uses its static texture binding".into());
            } else {
                lines.push("  WARNING: no world animMap frame bindings were built for this stage".into());
            }
            if definition.frames.len() > 64 {
                lines.push(format!("  FRAME LIST: first 64 plus calculated/bound ({} total)", definition.frames.len()));
            }
            for (frame_index, texture_index) in definition.frames.iter().copied().enumerate() {
                if frame_index >= 64 && frame_index != expected && gpu_selected != Some(frame_index) {
                    continue;
                }
                let selected_label = if gpu_selected == Some(frame_index) { " <GPU-BOUND>" } else { "" };
                let expected_label = if frame_index == expected { " <CALCULATED>" } else { "" };
                if let Some(meta) = textures.get(texture_index) {
                    let provider = meta.source.as_deref()
                        .map_or_else(|| "<not recorded; check missing/generated fallback>".to_owned(),
                            |path| path.display().to_string());
                    lines.push(format!(
                        "  FRAME {frame_index}: {} [image #{texture_index}] {}x{} {} provider={}{}{}",
                        meta.label, meta.width, meta.height,
                        if meta.clamp { "CLAMP" } else { "REPEAT" },
                        provider, selected_label, expected_label,
                    ));
                } else {
                    lines.push(format!(
                        "  FRAME {frame_index}: [image #{texture_index}] NOT IN UPLOADED TEXTURE TABLE{selected_label}{expected_label}",
                    ));
                }
            }
            if let Some(first) = definition.frames.first() {
                if stage.texture != Some(*first) {
                    lines.push(format!(
                        "  WARNING: base binding image {:?} does not match frame 0 image #{}",
                        stage.texture, first,
                    ));
                }
            }
        }
    }
    if animated_stages == 0 {
        lines.push("ANIMMAP: no animated stages in the prepared draws for this face".into());
    } else {
        lines.push(format!("ANIMMAP STAGES: {animated_stages} (inspect GPU-BOUND vs CALCULATED and the frame providers above)"));
    }
    lines
}

/// Reconstruct the *exact* key used in world upload from the traced batch's
/// original vertices (not its FFT-padded render bounds). Shader stages sharing
/// the same face therefore find the same promotion decision.
fn inspector_ocean_face_key(vertices: &[InspectorVertex], material: u32) -> Option<[u32; 6]> {
    if vertices.is_empty() { return None; }
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for v in vertices {
        for axis in 0..3 {
            low[axis] = low[axis].min(v.position[axis]);
            high[axis] = high[axis].max(v.position[axis]);
        }
    }
    if !low.iter().chain(high.iter()).all(|x| x.is_finite()) { return None; }
    Some(ocean_surface_key(high[1], [low[0], low[2]], [high[0], high[2]], material))
}

fn inspector_ocean_is_upward(vertices: &[InspectorVertex]) -> bool {
    let mut lowest = f32::INFINITY;
    let mut highest = f32::NEG_INFINITY;
    let mut facing = 0.0;
    for v in vertices {
        lowest = lowest.min(v.position[1]);
        highest = highest.max(v.position[1]);
        facing += v.normal[1];
    }
    lowest.is_finite() && facing > 0.0 && lowest >= highest - 1.0
}

/// Generated only when Trace is invoked; zero formatting in the frame loop.
fn ocean_promotion_report(
    map_built: bool,
    ocean_enabled: bool,
    water_primary: bool,
    upward: bool,
    ocean_replaced: bool,
    decision: Option<OceanPromotionDecision>,
) -> Vec<String> {
    let mut lines = vec![
        format!("OCEAN: runtime={} map_clipmap_prep={} capacity={}",
            if ocean_enabled { "ON" } else { "OFF" },
            if map_built { "YES" } else { "NO" },
            crate::ocean::OCEAN_MAX_SURFACES),
        format!("WATER FACE: upward={} primary_stage={} BATCH_OWNED_BY_OCEAN={}",
            if upward { "YES" } else { "NO" },
            if water_primary { "YES" } else { "NO" },
            if ocean_replaced { "YES" } else { "NO" }),
    ];
    if !map_built {
        lines.push("PROMOTION: NOT EVALUATED (ocean clipmaps were not built for this map; enable ocean and reload)".into());
    } else if let Some(decision) = decision {
        let detail = format!("rank {}/{} by triangle area {:.0} u^2; {} face(s)",
            decision.rank, decision.total, decision.area, decision.faces);
        if let Some(slot) = decision.slot {
            lines.push(format!("PROMOTION: SELECTED slot {} ({detail})", slot));
            lines.push(format!("REPLACEMENT DRAW: {}",
                if ocean_enabled && ocean_replaced { "ACTIVE" }
                else if !ocean_enabled { "INACTIVE (r_ocean is OFF)" }
                else { "NOT OWNED BY THIS BATCH (check stage/face association)" }));
        } else {
            lines.push(if decision.rank > crate::ocean::OCEAN_MAX_SURFACES {
                format!("PROMOTION: REJECTED: SURFACE CAP ({detail}; only top {} selected)",
                    crate::ocean::OCEAN_MAX_SURFACES)
            } else {
                format!("PROMOTION: REJECTED: OUTLINE BUDGET ({detail}; its outline does not fit)")
            });
            lines.push("REPLACEMENT DRAW: AUTHORED STAGES (no ocean slot)".into());
        }
    } else if !upward {
        lines.push("PROMOTION: NOT ELIGIBLE (side/underside or non-horizontal water geometry)".into());
    } else if !water_primary {
        lines.push("PROMOTION: NOT A PRIMARY WATER STAGE (no matching promoted face key)".into());
    } else {
        lines.push("PROMOTION: NO MATCHING FOOTPRINT (eligible-looking face not collected; inspect grouping/key)".into());
    }
    lines
}

fn pick_world_triangle(
    world: &crate::renderer::WorldGpu,
    ray_origin: Vec3,
    ray_direction: Vec3,
) -> Option<(f32, usize, u32, Vec3)> {
    // Pick from the *render* triangles, not the collision world. In
    // particular `surfaceparm nonsolid` / translucent / water surfaces
    // have no MASK_SHOT collision hit, but are still selectable here.
    // Inline brush models must be sampled in their presented pose: the
    // inspector_vertices array is an immutable copy of the *compiled*
    // geometry, whereas their GPU buffer is moved by CGame each frame.
    let mut best: Option<(f32, usize, u32, Vec3)> = None;
    for (batch_index, batch) in world.coarse_batches.iter().enumerate() {
        let inline_pose = if batch.inline_model_slot == u32::MAX {
            None
        } else {
            let Some(model) = world.inline_models.get(batch.inline_model_slot as usize) else {
                continue;
            };
            match model.uploaded {
                Some(None) => continue, // explicitly absent in this snapshot
                Some(Some(pose)) => Some(pose),
                None => None, // compiled pose, before the first CGame update
            }
        };
        if !ray_hits_aabb(
            ray_origin,
            ray_direction,
            Vec3::from_array(batch.bounds_min),
            Vec3::from_array(batch.bounds_max),
        ) {
            continue;
        }
        let start = usize::try_from(batch.source.vertices.start).unwrap_or(usize::MAX);
        let end = usize::try_from(batch.source.vertices.end)
            .unwrap_or(usize::MAX)
            .min(world.inspector_vertices.len());
        if start >= end || end - start < 3 {
            continue;
        }
        for (triangle_index, triangle) in world.inspector_vertices.get(start..end).unwrap_or_default()
            .chunks_exact(3)
            .enumerate()
        {
            let position = |vertex: &InspectorVertex| {
                Vec3::from_array(inline_pose.map_or(vertex.position, |pose| {
                    pose.transform_point(vertex.position)
                }))
            };
            let a = position(&triangle[0]);
            let b = position(&triangle[1]);
            let c = position(&triangle[2]);
            let Some(distance) = ray_triangle_distance(ray_origin, ray_direction, a, b, c)
            else {
                continue;
            };
            let replace = match best {
                None => true,
                Some((best_distance, best_index, _, _)) => {
                    distance + 0.001 < best_distance
                        || ((distance - best_distance).abs() <= 0.001
                            && batch.source.texture.is_some()
                            && world.coarse_batches[best_index].source.texture.is_none())
                }
            };
            if replace {
                best = Some((
                    distance,
                    batch_index,
                    batch.source.vertices.start + (triangle_index as u32) * 3,
                    ray_origin + ray_direction * distance,
                ));
            }
        }
    }
    best
}

fn pick_dynamic_triangle(
    dynamic_models: &[DynamicModelSurface],
    ray_origin: Vec3,
    ray_direction: Vec3,
) -> Option<(f32, usize, usize, Vec3)> {
    // Dynamic entity geometry is not part of the BSP CPU inspector copy.
    // Trace the final CPU-presented MD3/GLM triangles too so `trace` can
    // identify visible entities and their material instead of always
    // falling through to the wall behind them. GPU-skinned Ghoul2 surfaces
    // are intentionally not guessed from bind-pose data; the CGame collision
    // hint below still identifies those entities.
    let mut dynamic_best: Option<(f32, usize, usize, Vec3)> = None;
    for (surface_index, surface) in dynamic_models.iter().enumerate() {
        if !surface.raster_visible || surface.wireframe_class == DynamicWireframeClass::Effect {
            continue;
        }
        // A GPU-drawn MD3 keeps its placed CPU vertices.
        let bind_pose = surface.ghoul2_gpu.is_some()
            && surface.geometry_source != crate::renderer::ModelGeometrySource::Md3;
        if bind_pose || surface.fx_gpu_sprites.is_some() {
            continue;
        }
        for (triangle_index, triangle) in surface.indices.chunks_exact(3).enumerate() {
            let Some(a) = surface.vertices.get(triangle[0] as usize) else {
                continue;
            };
            let Some(b) = surface.vertices.get(triangle[1] as usize) else {
                continue;
            };
            let Some(c) = surface.vertices.get(triangle[2] as usize) else {
                continue;
            };
            let Some(distance) = ray_triangle_distance(
                ray_origin,
                ray_direction,
                Vec3::from_array(a.position),
                Vec3::from_array(b.position),
                Vec3::from_array(c.position),
            ) else {
                continue;
            };
            if dynamic_best.is_none_or(|(best_distance, _, _, _)| distance < best_distance) {
                dynamic_best = Some((
                    distance,
                    surface_index,
                    triangle_index,
                    ray_origin + ray_direction * distance,
                ));
            }
        }
    }
    dynamic_best
}

impl Renderer {
    pub(in crate::renderer) fn inspect_surface(
        &mut self,
        camera: &Camera,
        dynamic_models: &[DynamicModelSurface],
        x: f32,
        y: f32,
        width: u32,
        height: u32,
        entity_hint: Option<InspectorEntityHint>,
    ) -> Option<SurfaceInspectorInfo> {
        // The resident static props are picked like any other model.
        let with_props = self.dynamic_model_renderer.static_prop_frame.as_ref().map(|props| props.expand(dynamic_models));
        let dynamic_models = with_props.as_deref().unwrap_or(dynamic_models);
        let Some(world) = &self.world else {
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        };
        if width == 0 || height == 0 {
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        }

        let uv = Vec2::new(
            (x / width as f32).clamp(0.0, 1.0),
            (y / height as f32).clamp(0.0, 1.0),
        );
        let ndc = Vec4::new(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 1.0, 1.0);
        let inv_view_proj = camera.view_projection(width, height).inverse();
        let world_near = inv_view_proj * ndc;
        if world_near.w.abs() <= 1e-6 {
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        }
        let ray_point = world_near.truncate() / world_near.w;
        let ray_origin = camera.position;
        let ray_direction = (ray_point - ray_origin).normalize_or_zero();
        if ray_direction.length_squared() <= 1e-8 {
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        }

        let best = pick_world_triangle(world, ray_origin, ray_direction);
        let dynamic_best = pick_dynamic_triangle(dynamic_models, ray_origin, ray_direction);

        let world_distance = best.map_or(f32::INFINITY, |entry| entry.0);
        let dynamic_distance = dynamic_best.map_or(f32::INFINITY, |entry| entry.0);

        // The CGame trace only sees MASK_SHOT solids. It is a fallback for
        // GPU-skinned entities / collision-only bounds, NOT an occlusion test
        // for visible non-solid faces (glass, water, translucent inline models,
        // and non-solid MD3 meshes). A visible triangle at the same depth as
        // the collision hit wins; only a *strictly nearer* entity can occlude it.
        let hinted_entity = entity_hint.filter(|hint| {
            collision_hint_precedes_geometry(hint.distance, world_distance)
                && collision_hint_precedes_geometry(hint.distance, dynamic_distance)
        });

        let dynamic_wins = dynamic_best.is_some_and(|(distance, _, _, _)| {
            distance <= world_distance + 0.001
                && !entity_hint.is_some_and(|hint| {
                    collision_hint_precedes_geometry(hint.distance, distance)
                })
        });

        if dynamic_wins {
            let (distance, surface_index, triangle_index, hit) = dynamic_best.unwrap();
            let surface = &dynamic_models[surface_index];
            if self.inspector_entity_num == Some(surface.entity_num)
                && self.inspector_vertex_range.is_none()
            {
                self.inspector_entity_num = None;
                return None;
            }
            self.inspector_vertex_range = None;
            self.inspector_entity_num = Some(surface.entity_num);
            let texture = surface.texture.as_ref();
            let texture_name =
                texture.map_or("<untextured / generated>", |texture| texture.label.as_str());
            let entity_kind = match surface.wireframe_class {
                DynamicWireframeClass::Player => "PLAYER MODEL",
                DynamicWireframeClass::Entity => "ENTITY MODEL",
                DynamicWireframeClass::Effect => "EFFECT GEOMETRY",
            };
            let mut lines = vec![
                format!(
                    "ENTITY: #{}    GEOMETRY: {}",
                    surface.entity_num, entity_kind
                ),
                format!(
                    "DISTANCE: {distance:.2}    HIT: {:.1}, {:.1}, {:.1}",
                    hit.x, hit.y, hit.z
                ),
                format!("TRIANGLE: {triangle_index}    SURFACE SLOT: {surface_index}"),
                format!(
                    "VERTICES: {}    INDICES: {}    TRIANGLES: {}",
                    surface.vertex_count(),
                    surface.index_count(),
                    surface.index_count() / 3
                ),
                format!(
                    "ALPHA MODE: {:?}    WIREFRAME CLASS: {:?}",
                    surface.alpha_mode, surface.wireframe_class
                ),
                format!("TEXTURE: {texture_name}"),
            ];
            if let Some(texture) = texture {
                lines.push(format!(
                    "TEXTURE DETAIL: {}x{}    MIPS {}    {} {}",
                    texture.width,
                    texture.height,
                    texture.mip_level_count,
                    if texture.srgb { "sRGB" } else { "linear" },
                    if texture.clamp { "clamp" } else { "repeat" },
                ));
                lines.push(format!(
                    "IMAGE PROVIDER: {}",
                    texture.source.as_deref().map_or_else(
                        || "<generated / unknown>".to_owned(),
                        |path| path.display().to_string(),
                    )
                ));
            }
            if let Some(trace) = &surface.material_trace {
                lines.extend(trace.lines().map(str::to_owned));
            }
            let mut sections = vec![SurfaceInspectorSection {
                title: "RENDER GEOMETRY".into(),
                lines: vec![
                    format!(
                        "Hit triangle {triangle_index} at {:.1}, {:.1}, {:.1}",
                        hit.x, hit.y, hit.z
                    ),
                    format!("Blend/alpha: {:?}", surface.alpha_mode),
                    format!("Texture: {texture_name}"),
                ],
            }];
            if let Some(trace) = &surface.material_trace {
                sections.push(SurfaceInspectorSection {
                    title: "MD3 SHADER SOURCE / RESOLUTION".into(),
                    lines: trace.lines().map(str::to_owned).collect(),
                });
            }
            return Some(SurfaceInspectorInfo {
                kind: entity_kind.into(),
                title: format!("ENTITY #{}", surface.entity_num),
                summary: vec![
                    (
                        "ENTITY".into(),
                        format!("#{} Ã‚Â· {}", surface.entity_num, entity_kind),
                    ),
                    ("DISTANCE".into(), format!("{distance:.2} u")),
                    ("MATERIAL".into(), texture_name.to_owned()),
                    (
                        "GEOMETRY".into(),
                        format!(
                            "{} tris Ã‚Â· {} verts",
                            surface.index_count() / 3,
                            surface.vertex_count()
                        ),
                    ),
                ],
                sections,
                lines,
                hit_entity_num: (surface.entity_num < 1022).then_some(surface.entity_num),
                hit_inline_model: None,
            });
        }

        if let Some(hint) = hinted_entity {
            if self.inspector_entity_num == Some(hint.entity_num)
                && self.inspector_vertex_range.is_none()
            {
                self.inspector_entity_num = None;
                return None;
            }
            self.inspector_vertex_range = None;
            self.inspector_entity_num = Some(hint.entity_num);
            let hit = Vec3::from_array(hint.hit);
            let lines = vec![
                format!("ENTITY: #{}", hint.entity_num),
                format!(
                    "DISTANCE: {:.2}    HIT: {:.1}, {:.1}, {:.1}",
                    hint.distance, hit.x, hit.y, hit.z
                ),
                "GEOMETRY: protocol collision trace (exact bmodel or encoded entity bounds)".into(),
            ];
            return Some(SurfaceInspectorInfo {
                kind: "ENTITY".into(),
                title: format!("ENTITY #{}", hint.entity_num),
                summary: vec![
                    ("ENTITY".into(), format!("#{}", hint.entity_num)),
                    ("DISTANCE".into(), format!("{:.2} u", hint.distance)),
                    ("HIT".into(), format!("{:.1}, {:.1}, {:.1}", hit.x, hit.y, hit.z)),
                ],
                sections: vec![SurfaceInspectorSection {
                    title: "TRACE".into(),
                    lines: vec!["OpenJK-style CGame collision hit; entity state is resolved on the game thread.".into()],
                }],
                lines,
                hit_entity_num: Some(hint.entity_num),
                hit_inline_model: None,
            });
        }

        let Some((distance, batch_index, triangle_start, hit)) = best else {
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        };
        self.inspector_entity_num = None;
        let hit_range = triangle_start..triangle_start.saturating_add(3);
        if self.inspector_vertex_range.as_ref() == Some(&hit_range) {
            // `trace` is a selection toggle: tracing the already-selected BSP
            // triangle exits inspection and removes its highlight.
            self.inspector_vertex_range = None;
            self.inspector_entity_num = None;
            return None;
        }
        self.inspector_vertex_range = Some(hit_range);
        let batch = &world.coarse_batches[batch_index];
        let source = &batch.source;
        // Trace the *active/installed* world variant, not the requested cvar:
        // background PSO compilation may still be in flight. We can also
        // predict the specialized program without switching modes or drawing.
        let active_variant = world.active_pipeline_variant;
        let active_mode = crate::renderer::world::programs::active_mode(active_variant);
        let mut fragment_report = vec![format!(
            "REQUESTED MODE {}  ACTIVE MODE {}",
            self.fragment_shader_mode, active_mode
        )];
        let actual_program = world.pipeline_variants.get(&active_variant)
            .and_then(|pipelines| pipelines.binding(batch).1)
            .map(|key| key.program);
        fragment_report.push(format!(
            "INSTALLED BASE PASS: {}",
            actual_program.map_or_else(|| "General (no per-material PSO)".to_owned(),
                |program| format!("{program:?}")),
        ));
        fragment_report.push(format!(
            "MATERIAL KEY: flags={:#010x} flags_w={:#010x} tcGen={} alpha={} tcMods={:?}",
            batch.fragment_key.flags, batch.fragment_key.flags_w,
            batch.fragment_key.tc_gen, batch.fragment_key.alpha_func,
            batch.fragment_key.vertex_recipe.tc_mods,
        ));
        let candidate = crate::renderer::WorldShaderVariantKey { material_specialization: true, ..active_variant };
        let reasons = crate::renderer::world::programs::stage_rejection_reasons(
            candidate, source.pipeline, batch.fragment_key,
        );
        if reasons.is_empty() {
            let predicted = crate::renderer::world::programs::program_key(
                candidate, source.pipeline, batch.fragment_key,
            );
            fragment_report.push(format!(
                "SPECIALIZED MODE: ELIGIBLE -> {:?} (if installed)", predicted.program,
            ));
            if active_variant.material_specialization && actual_program != Some(predicted.program) {
                fragment_report.push(
                    "  WARNING: installed PSO does not match eligible mode; check compile/job selection or batch variant".to_owned()
                );
            }
        } else {
            fragment_report.push("SPECIALIZED MODE: FALLBACK -> specialized full program (or general special path)".to_owned());
            for reason in reasons {
                fragment_report.push(format!("  - {reason}"));
            }
        }
        fragment_report.push(
            "Scope: primary BSP material pass only; sky, effect, fog and reflection redraws have independent programs.".to_owned()
        );

        let triangle_offset = usize::try_from(triangle_start).unwrap_or(usize::MAX);
        let hit_triangle = triangle_offset
            .checked_add(3)
            .and_then(|end| world.inspector_vertices.get(triangle_offset..end));
        // Use the same presented vertices for UV/color interpolation as the
        // intersection above. The source UVs remain unchanged by mover poses.
        let inline_pose = (batch.inline_model_slot != u32::MAX)
            .then(|| world.inline_models.get(batch.inline_model_slot as usize))
            .flatten()
            .and_then(|model| model.uploaded.flatten());
        let hit_barycentric = hit_triangle.and_then(|triangle| {
            let position = |vertex: &InspectorVertex| {
                Vec3::from_array(inline_pose.map_or(vertex.position, |pose| {
                    pose.transform_point(vertex.position)
                }))
            };
            barycentric_coordinates(
                hit,
                position(&triangle[0]),
                position(&triangle[1]),
                position(&triangle[2]),
            )
        });
        let hit_base_uv = hit_triangle
            .zip(hit_barycentric)
            .map(|(triangle, weights)| interpolate_uv(triangle, weights, |vertex| vertex.uv));
        let hit_lightmap_uv = hit_triangle
            .zip(hit_barycentric)
            .map(|(triangle, weights)| {
                interpolate_uv(triangle, weights, |vertex| vertex.lightmap_uv)
            });
        let hit_vertex_color = hit_triangle.zip(hit_barycentric).map(|(triangle, weights)| {
            let mut rgba = [0.0; 4];
            for (vertex, weight) in triangle.iter().zip(weights) {
                for (channel, value) in rgba.iter_mut().enumerate() {
                    *value += vertex.color[channel] * weight;
                }
            }
            rgba
        });

        let texture = source
            .texture
            .and_then(|index| world.inspector_textures.get(index));
        let lightmap = source
            .lightmap
            .and_then(|index| world.inspector_lightmaps.get(index));
        let texture_label = texture.map(|texture| texture.label.as_str());
        let has_bsp_shader = source.bsp_shader_index != u32::MAX;
        let debug_entry = if has_bsp_shader {
            // BSP draws carry the exact material-debug entry resolved from the
            // BSP shader-table index at map load. Never infer a BSP shader from
            // its stage texture: many unrelated shaders legitimately reference
            // the same image (for example terrain_0 -> yavin/ground.jpg).
            (source.material_debug_index != u32::MAX)
                .then_some(source.material_debug_index as usize)
                .and_then(|index| world.material_debug.entries.get(index))
        } else {
            // Source .map rendering has no BSP shader-table index, so retain the
            // legacy best-effort lookup for that developer-only path.
            texture_label.and_then(|label| {
                let label_lower = label.to_ascii_lowercase();
                world.material_debug.entries.iter().find(|entry| {
                    entry.name.eq_ignore_ascii_case(label)
                        || entry
                            .lines
                            .iter()
                            .any(|line| line.to_ascii_lowercase().contains(&label_lower))
                })
            })
        };
        let title = debug_entry
            .map(|entry| entry.name.clone())
            .or_else(|| has_bsp_shader.then(|| format!("BSP SHADER #{}", source.bsp_shader_index)))
            .or_else(|| texture.map(|texture| texture.label.clone()))
            .unwrap_or_else(|| format!("WORLD BATCH {batch_index}"));

        let current_cluster = world
            .visibility
            .as_ref()
            .and_then(|vis| vis.cluster_at(scene::jka_position(camera.position.to_array())));
        let pvs_visible = current_cluster.is_none_or(|cluster| {
            if source.pvs_signature.is_empty() {
                return true;
            }
            let word = cluster / 64;
            let bit = cluster % 64;
            source
                .pvs_signature
                .get(word)
                .is_none_or(|value| *value & (1_u64 << bit) != 0)
        });

        let vertex_count = source.vertices.end.saturating_sub(source.vertices.start);
        let mut lines = vec![
            format!(
                "BATCH: {batch_index}    TRIANGLES: {}    VERTICES: {vertex_count}",
                vertex_count / 3
            ),
            format!(
                "DISTANCE: {distance:.2}    HIT: {:.1}, {:.1}, {:.1}",
                hit.x, hit.y, hit.z
            ),
            format!(
                "CLASS: {:?}    BLEND: {:?}    CULL: {:?}",
                source.pipeline.class, source.pipeline.blend, source.pipeline.cull
            ),
            format!(
                "DEPTH WRITE: {}    DEPTH EQUAL: {}    POLYGON OFFSET: {}",
                source.pipeline.depth_write, source.pipeline.depth_equal, source.pipeline.offset
            ),
            format!(
                "TCGEN: {:?}    TCMODS: {}    RGBGEN: {:?}    ALPHAGEN: {:?}",
                source.tc_gen,
                source.tc_mods.len(),
                source.rgb_gen,
                source.alpha_gen
            ),
            format!(
                "RENDER FLAGS: MODULATE LIGHTMAP: {}    TEXTURE IS LIGHTMAP: {}    TEXTURE IS WHITE: {}",
                source.modulate_lightmap, source.texture_is_lightmap, source.texture_is_white
            ),
        ];
        if self.weather.rain.enabled {
            match self.weather.rain.contact_at(hit.x, hit.z) {
                Some((kind, y)) => lines.push(format!(
                    "RAIN CONTACT: {kind} at {y:.2} u, {:+.2} u above trace", y - hit.y)),
                None => lines.push("RAIN CONTACT: no local water or inline receiver".to_owned()),
            }
        }
        // Count uploaded draw batches for *this exact traced BSP face*, not
        // parsed shader stages. The prepared world can have fewer batches than
        // the authored stage list because additive stages are already fused.
        // These are upload/preparation facts, not a claim that every batch
        // survived the current frame's PVS, frustum or ocean replacement.
        let same_face = |other: &&crate::renderer::WorldBatch| {
            other.source.vertices == source.vertices
                && other.source.bsp_shader_index == source.bsp_shader_index
                && other.source.material_debug_index == source.material_debug_index
                && other.is_inline_entity == batch.is_inline_entity
        };
        let prepared: Vec<_> = world.coarse_batches.iter().filter(same_face).collect();
        // Read the same clock used by advance_world_animations, not a new
        // system timestamp or the (possibly fixed) unrelated post-FX clock.
        let animation_trace = shader_animation_trace(
            debug_entry.map(|entry| entry.name.as_str()), debug_entry,
            &prepared, &world.inspector_textures,
            self.scene_time.unwrap_or_else(|| self.started.elapsed().as_secs_f32()),
        );
        lines.extend(animation_trace.iter().map(|line| format!("ANIM TRACE: {line}")));
        let prepared_stages: usize = prepared.iter()
            .map(|b| b.source.represented_stages()).sum();
        if let Some(entry) = debug_entry {
            lines.push(format!("AUTHORED STAGES: {}    RESOLVED STAGES: {}",
                entry.authored_stage_count, entry.resolved_stage_count));
        }
        lines.push(format!(
            "GPU DRAW BATCHES PREPARED (TRACED FACE): {}    RESOLVED STAGES REPRESENTED: {}",
            prepared.len(), prepared_stages,
        ));
        lines.push(format!("STAGE FUSION (PREPARED): {} -> {}",
            prepared_stages, prepared.len()));
        for (i, draw) in prepared.iter().enumerate() {
            let stages = draw.source.represented_stages();
            let entry = match draw.source.pipeline.additive_fusion_count {
                2 => "fs_additive_fused2",
                3 => "fs_additive_fused3",
                _ if draw.source.opaque_stack() => "fs_legacy_srgb_three_stage (opaque stack)",
                _ if draw.source.pipeline.legacy_srgb_three_stage => "fs_legacy_srgb_three_stage",
                _ => "ordinary stage pipeline",
            };
            lines.push(format!(
                "PREPARED DRAW {}: stages={} pipeline={} authored_glow={}",
                i + 1, stages, entry, draw.source.authored_glow,
            ));
        }
        for pair in prepared.windows(2) {
            let last = pair[0].source.additive_companions.last().unwrap_or(&pair[0].source);
            let next = &pair[1].source;
            let reason = scene::additive_fusion_rejection_reason(last, next)
                .unwrap_or_else(|| {
                    if pair[0].source.pipeline.additive_fusion_count >= 3 {
                        "maximum three additive stages per draw"
                    } else {
                        "ELIGIBLE BUT NOT FUSED (check cvar/uploaded map vs cache)"
                    }
                });
            lines.push(format!("FUSION BOUNDARY: {reason}"));
        }
        let glow_batches = prepared.iter().filter(|b| b.source.authored_glow).count();
        if glow_batches > 0 {
            lines.push(format!(
                "AUTHORED GLOW REPLAY: {} additional prepared draw(s) if glow enabled and face visible",
                glow_batches,
            ));
        }
        lines.push("DRAW COUNT SCOPE: map-prepared coarse world batches; not executed-frame draw calls. PVS/frustum, ocean promotion and other passes can change submissions. See renderperf capture for frame totals.".into());
        if let Some(overlay_index) = source.legacy_srgb_overlay {
            lines.push(format!(
                "AUTHORED STAGES: 3 -> 1 GPU draw; exact-sRGB legacy composition; overlay image index={overlay_index} (alphaGen vertex; not a shader tint override)"
            ));
        }
        if has_bsp_shader {
            let shader_index = source.bsp_shader_index;
            lines.insert(
                1,
                format!(
                    "BSP SHADER: #{shader_index}    {}",
                    debug_entry
                        .map(|entry| entry.name.as_str())
                        .unwrap_or("<unresolved>")
                ),
            );
        }
        // SOURCE ALPHA describes the sampled image, NOT `alphaGen vertex`.
        // These GPU vertex attributes decide whether all five additive stages
        // of shaders such as oceanwater are visible at all.
        let range_start = source.vertices.start as usize;
        let range_end = (source.vertices.end as usize).min(world.inspector_vertices.len());
        if let Some(batch_vertices) = world.inspector_vertices.get(range_start..range_end) {
            if !batch_vertices.is_empty() {
                let (minimum, maximum, sum) = batch_vertices.iter().fold(
                    (1.0_f32, 0.0_f32, 0.0_f64),
                    |(lo, hi, sum), vertex| {
                        (lo.min(vertex.color[3]), hi.max(vertex.color[3]), sum + f64::from(vertex.color[3]))
                    },
                );
                lines.push(format!(
                    "BSP VERTEX ALPHA (SOURCE): min {:.3} max {:.3} avg {:.3} ({} vertices)",
                    minimum, maximum, sum / batch_vertices.len() as f64, batch_vertices.len()
                ));
            }
        }
        lines.push(format!("GPU VERTEX ALPHA OVERRIDE: {}", if self.debug_world_vertex_alpha_one { "FORCED 1.000" } else { "AUTHORED" }));
        lines.push(format!(
            "ALPHA TEST INPUT: {}",
            if source.alpha_test_texture_only {
                "TEXTURE ONLY (GE128/127 depth-seed recovery; BSP RGBA remains authored)"
            } else {
                "AUTHORED TEXEL * ALPHAGEN"
            }
        ));
        if let Some(color) = hit_vertex_color {
            lines.push(format!(
                "BSP VERTEX RGBA AT HIT: {:.3}, {:.3}, {:.3}, {:.3} (interpolated authored bytes/255)",
                color[0], color[1], color[2], color[3],
            ));
            lines.push(format!("ENCODED RGBGEN MODULATION: {} (raw texel view x rgbGen bytes, decoded once)",
                source.legacy_encoded_modulation()));
        }
        if let Some(uv) = hit_base_uv {
            lines.push(format!("BASE UV HIT: {:.5}, {:.5}", uv.x, uv.y));
        }
        if let Some(uv) = hit_lightmap_uv {
            lines.push(format!("LIGHTMAP UV HIT: {:.5}, {:.5}", uv.x, uv.y));
        }
        if let Some(triangle) = hit_triangle {
            let base_edges = uv_edge_lengths(triangle, |vertex| vertex.uv);
            let lm_edges = uv_edge_lengths(triangle, |vertex| vertex.lightmap_uv);
            lines.push(format!(
                "BASE UV EDGE DELTAS: {:.5}, {:.5}, {:.5}",
                base_edges[0], base_edges[1], base_edges[2]
            ));
            lines.push(format!(
                "LIGHTMAP UV EDGE DELTAS: {:.5}, {:.5}, {:.5}",
                lm_edges[0], lm_edges[1], lm_edges[2]
            ));
        }
        if let Some(texture) = texture {
            lines.push(format!(
                "TEXTURE: {}    {}x{}    MIPS {}    {} {}",
                texture.label,
                texture.width,
                texture.height,
                texture.mip_level_count,
                if texture.srgb { "sRGB" } else { "linear" },
                if texture.clamp { "clamp" } else { "repeat" },
            ));
            lines.push(format!(
                "IMAGE PROVIDER: {}",
                texture.source.as_deref().map_or_else(
                    || "<generated / unknown>".to_owned(),
                    |path| path.display().to_string()
                )
            ));
            lines.push(format!(
                "SOURCE DETAIL: RGB {}..{} / {}..{} / {}..{}    LUMA AVG {:.1} STDDEV {:.1}",
                texture.sampled_rgb_min[0],
                texture.sampled_rgb_max[0],
                texture.sampled_rgb_min[1],
                texture.sampled_rgb_max[1],
                texture.sampled_rgb_min[2],
                texture.sampled_rgb_max[2],
                texture.sampled_luma_mean,
                texture.sampled_luma_stddev,
            ));
            lines.push(format!(
                "SOURCE ALPHA: {}..{}    AVG {:.1}/255    OPAQUE {:.1}%",
                texture.sampled_alpha_min,
                texture.sampled_alpha_max,
                texture.sampled_alpha_mean,
                texture.sampled_alpha_opaque_percent,
            ));
            if let Some(triangle) = hit_triangle {
                let density = texture_edge_density(triangle, texture.width, texture.height);
                lines.push(format!(
                    "BASE TEXELS/WORLD UNIT: {:.3}, {:.3}, {:.3}",
                    density[0], density[1], density[2]
                ));
            }
        } else if source.texture_is_lightmap {
            lines.push("TEXTURE: $lightmap".into());
        } else {
            lines.push("TEXTURE: <white / shader-generated>".into());
        }
        if let Some(lightmap) = lightmap {
            lines.push(format!(
                "LIGHTMAP: {}    {}x{}    PAGE {:?}",
                lightmap.label, lightmap.width, lightmap.height, source.lightmap
            ));
            lines.push(format!(
                "LIGHTMAP PROVIDER: {}",
                lightmap.source.as_deref().map_or_else(
                    || "<embedded / generated>".to_owned(),
                    |path| path.display().to_string()
                )
            ));
        } else if source.vertex_lit {
            lines.push("LIGHTMAP: Vertex-lit (LIGHTMAP_BY_VERTEX / -3; no page)".into());
        } else {
            lines.push(format!("LIGHTMAP: {:?}", source.lightmap));
        }
        let fog_assignment = if source.fog[3] > 0.001 {
            if source.fog_is_global {
                "GLOBAL"
            } else {
                "LOCAL"
            }
        } else {
            "NONE"
        };
        lines.push(format!(
            "FOG: {}    RGB {:.3},{:.3},{:.3}    DEPTH {:.1}    STAGE OVERRIDE {:?}    ADDITIVE-ONLY {}    L1 POST {}",
            fog_assignment,
            source.fog[0],
            source.fog[1],
            source.fog[2],
            source.fog[3],
            source.fog_color_override,
            if source.legacy_additive_only { "YES" } else { "NO" },
            if source.global_fog_post_eligible {
                "YES"
            } else {
                "NO"
            },
        ));
        let drawfog = self.weather.fog.legacy_drawfog_value();
        let fog_path = match drawfog {
            1 | 2 if source.fog[3] > 0.001 && source.legacy_additive_only =>
                "ADDITIVE IN-STAGE ATTENUATION",
            1 | 2 if source.blend_local_fog_in_stage => "LOCAL DISPLAY-SPACE IN-STAGE",
            1 if source.fog[3] > 0.001
                && source.fog_is_global
                && source.global_fog_post_eligible =>
            {
                "GLOBAL DISPLAY-SPACE (SQRT TABLE)"
            }
            1 if source.fog[3] > 0.001 => "SEPARATE PASS (SQRT TABLE)",
            2 if source.fog[3] > 0.001 && source.fog_is_global => "GLOBAL EXP2 SEPARATE PASS",
            2 if source.fog[3] > 0.001 => "LOCAL SEPARATE PASS",
            _ => "NONE",
        };
        lines.push(format!(
            "FOG MODE: r_drawfog {}    PATH: {}",
            drawfog, fog_path,
        ));
        lines.push(format!(
            "PVS CLUSTER: {}    PVS VISIBLE: {}",
            current_cluster.map_or_else(|| "none".into(), |cluster| cluster.to_string()),
            if pvs_visible { "YES" } else { "NO" },
        ));
        lines.push(format!(
            "PLANAR: {}    ENV CANDIDATE: {}    AUTHORED ENV EFFECT: {}    REFLECTION PROBE: {:?}",
            source.planar_reflection,
            source.planar_environment_candidate,
            source.authored_environment_composite,
            source.reflection_probe,
        ));
        lines.push(format!("FOLIAGE WIND: {}", if source.foliage_wind {
            if self.foliage_wind_enabled { "AUTO (shared atmospheric wind)" } else { "AUTO (disabled by r_foliageWind)" }
        } else { "OFF" }));
        lines.push(format!(
            "REFLECTION POLICY: quality={}    planar_mode={}    tcGen environment={}",
            self.reflection_quality.label(),
            self.planar_reflection_mode.label(),
            if self.reflection_quality.omits_environment_stages() {
                if source.authored_environment_composite {
                    "PRESERVED (integral authored effect; enhancements OFF)"
                } else if matches!(source.tc_gen, TcGen::Environment) {
                    "PRESERVED (authored environment stage still drawn; enhancements OFF)"
                } else {
                    "STRIPPED (optional environment stages; reflections OFF)"
                }
            } else {
                "PRESERVED"
            },
        ));
        let ocean_report = if source.water {
            let source_vertices = world.inspector_vertices.get(range_start..range_end).unwrap_or(&[]);
            let key = inspector_ocean_face_key(source_vertices, source.bsp_shader_index);
            let decision = key.and_then(|key| world.ocean_promotion_decisions.get(&key).copied());
            Some(ocean_promotion_report(
                world.built.ocean,
                self.ocean_enabled,
                source.water_primary,
                inspector_ocean_is_upward(source_vertices),
                batch.ocean_owners != 0,
                decision,
            ))
        } else { None };
        if let Some(report) = &ocean_report {
            lines.push("WATER PROMOTION (map-load decision)".into());
            lines.extend(report.iter().cloned());
        }
        lines.push(format!(
            "BOUNDS MIN: {:.1}, {:.1}, {:.1}",
            batch.bounds_min[0], batch.bounds_min[1], batch.bounds_min[2]
        ));
        lines.push(format!(
            "BOUNDS MAX: {:.1}, {:.1}, {:.1}",
            batch.bounds_max[0], batch.bounds_max[1], batch.bounds_max[2]
        ));
        if world.source_map {
            let map_receiver = !source.texture_is_lightmap
                && !source.vertex_lit
                && source.pipeline.class != DrawClass::Sky
                && source.pipeline.blend == BlendMode::Opaque;
            let q3map_lights = world
                .dynamic_lights
                .iter()
                .filter(|light| {
                    light.falloff != scene::DynamicLightFalloff::Smooth && light.surface_lighting
                })
                .count();
            lines.push(format!(
                "MAP LIGHT SIM: toggle={} receiver={} q3map_surface_lights={} ambient={:.3},{:.3},{:.3} minlight={:.3},{:.3},{:.3}",
                if self.map_light_simulation_enabled { "ON" } else { "OFF" },
                if map_receiver { "YES" } else { "NO" },
                q3map_lights,
                world.source_map_lighting.ambient[0],
                world.source_map_lighting.ambient[1],
                world.source_map_lighting.ambient[2],
                world.source_map_lighting.minlight[0],
                world.source_map_lighting.minlight[1],
                world.source_map_lighting.minlight[2],
            ));
        }
        // Dynamic-light diagnostics live in the surface inspector rather than a
        // continuously running GPU/CPU counter. Pressing Trace/Q therefore gives
        // exact per-triangle numbers with effectively zero cost during normal play.
        if matches!(
            self.dynamic_lights_mode,
            DynamicLightsMode::Legacy
                | DynamicLightsMode::Vertex
        ) {
            let shader_key = self.world_shader_variant_key();
            let dlight_eligible = !source.texture_is_lightmap
                && source.pipeline.class != DrawClass::Sky
                && source.pipeline.blend == BlendMode::Opaque;
            lines.push(format!(
                "DLIGHT DEBUG: mode={} variant={} runtime={} transient={} active={} surface_eligible={}",
                self.dynamic_lights_mode.config_value(),
                shader_key.short_label(),
                if self.runtime_transient_lights_enabled() { "YES" } else { "NO" },
                self.transient_lights.len(),
                self.active_transient_light_count(),
                if dlight_eligible { "YES" } else { "NO" },
            ));
            lines.push(format!(
                "DLIGHT PIPELINE FLAGS: legacy={} vertex={} classic_r_vertexLight={}",
                u8::from(shader_key.legacy_dlights),
                u8::from(shader_key.vertex_dlights),
                u8::from(self.classic_vertex_light),
            ));
            if self.dynamic_lights_mode == DynamicLightsMode::Legacy {
                let source_triangle = triangle_start / 3;
                if let Some(&surface_index) = world
                    .legacy_dlight_triangle_surfaces
                    .get(source_triangle as usize)
                {
                    if let Some(surface) = world.legacy_dlight_surfaces.get(surface_index as usize)
                    {
                        let transient_count = self.active_transient_light_count().min(32);
                        let mask = legacy_dlight_surface_mask(
                            surface,
                            &self.transient_lights,
                            transient_count,
                        );
                        let kind = match surface.cull_kind {
                            0 => "REJECT",
                            1 => "BOUNDS+FACE-PLANE",
                            2 => "BOUNDS",
                            _ => "UNKNOWN",
                        };
                        lines.push(format!(
                            "LEGACY OPENJK CULL: surface={} kind={} candidate_lights={}/{} mask=0x{:08x}",
                            surface_index,
                            kind,
                            mask.count_ones(),
                            transient_count,
                            mask,
                        ));
                    }
                }
            }

            let primary_light =
                self.transient_lights
                    .iter()
                    .take(32)
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        let da = (Vec3::from_array(a.position) - hit).length() / a.radius.max(1.0);
                        let db = (Vec3::from_array(b.position) - hit).length() / b.radius.max(1.0);
                        da.total_cmp(&db)
                    });
            if let Some((light_index, light)) = primary_light {
                let light_position = Vec3::from_array(light.position);
                let hit_distance = (light_position - hit).length();
                lines.push(format!(
                    "DLIGHT #{light_index}: POS {:.1},{:.1},{:.1} R={:.2} HIT_DIST={:.2} ({:.3}R) RGB={:.3},{:.3},{:.3} I={:.3}",
                    light.position[0], light.position[1], light.position[2],
                    light.radius, hit_distance, hit_distance / light.radius.max(1.0),
                    light.color[0], light.color[1], light.color[2], light.intensity,
                ));

                if let Some(triangle) = hit_triangle {
                    match self.dynamic_lights_mode {
                        DynamicLightsMode::Vertex => {
                            let samples = [
                                vertex_dlight_cpu(
                                    Vec3::from_array(triangle[0].position),
                                    Vec3::from_array(triangle[0].normal),
                                    &self.transient_lights,
                                ),
                                vertex_dlight_cpu(
                                    Vec3::from_array(triangle[1].position),
                                    Vec3::from_array(triangle[1].normal),
                                    &self.transient_lights,
                                ),
                                vertex_dlight_cpu(
                                    Vec3::from_array(triangle[2].position),
                                    Vec3::from_array(triangle[2].normal),
                                    &self.transient_lights,
                                ),
                            ];
                            let weights = hit_barycentric.unwrap_or([1.0 / 3.0; 3]);
                            let interpolated = samples[0] * weights[0]
                                + samples[1] * weights[1]
                                + samples[2] * weights[2];
                            let vertex_distances = [
                                (Vec3::from_array(triangle[0].position) - light_position).length()
                                    / light.radius.max(1.0),
                                (Vec3::from_array(triangle[1].position) - light_position).length()
                                    / light.radius.max(1.0),
                                (Vec3::from_array(triangle[2].position) - light_position).length()
                                    / light.radius.max(1.0),
                            ];
                            lines.push(format!(
                                "VERTEX DLIGHT: vertex_dist_R={:.3},{:.3},{:.3} sample_len={:.5},{:.5},{:.5} interp_len={:.5}",
                                vertex_distances[0], vertex_distances[1], vertex_distances[2],
                                samples[0].length(), samples[1].length(), samples[2].length(),
                                interpolated.length(),
                            ));
                            lines.push(format!(
                                "VERTEX INTERP RGB: {:.5},{:.5},{:.5} bary={:.3},{:.3},{:.3}",
                                interpolated.x,
                                interpolated.y,
                                interpolated.z,
                                weights[0],
                                weights[1],
                                weights[2],
                            ));
                        }
                        DynamicLightsMode::Legacy => {
                            if let Some(diag) = legacy_dlight_diagnostic(triangle, hit, light) {
                                let predicted = Vec3::from_array(light.color)
                                    * light.intensity.max(0.0)
                                    * diag.plane_modulate
                                    * diag.blob
                                    * 0.225;
                                lines.push(format!(
                                    "LEGACY DLIGHT: smooth radial cubic plane_dist={:.3} proj_R={:.3} radial_sq={:.4} plane_mod={:.4}",
                                    diag.plane_distance, diag.projected_radius, diag.radial_sq, diag.plane_modulate,
                                ));
                                lines.push(format!(
                                    "LEGACY RESPONSE: blob={:.5} gain=0.225 predicted_len={:.5}",
                                    diag.blob,
                                    predicted.length(),
                                ));
                            }
                        }
                        _ => {}
                    }
                }
            } else {
                lines.push(
                    "DLIGHT DEBUG: no transient/runtime lights are currently submitted.".into(),
                );
            }
        }
        if let Some(entry) = debug_entry {
            if let Some(file) = entry.definition_file.as_deref() {
                lines.push(format!("SHADER FILE: {file}"));
            }
            if let Some(provider) = entry.definition_source.as_deref() {
                lines.push(format!("SHADER PROVIDER: {}", provider.display()));
            }
            lines.push(format!(
                "SHADER SOURCE: {}{}",
                entry.source,
                if entry.mtr_override {
                    " (MTR OVERRIDE)"
                } else {
                    ""
                }
            ));
            for resolution in &entry.resolution_lines {
                lines.push(resolution.clone());
            }
            lines.push(format!(
                "ACTUAL BSP DRAW: texture_is_white={} texture_is_lightmap={} modulate_lightmap={}",
                source.texture_is_white, source.texture_is_lightmap, source.modulate_lightmap
            ));
            for image in &entry.image_sources {
                lines.push(image.clone());
            }
            for detail in &entry.lines {
                lines.push(detail.clone());
            }
        } else if has_bsp_shader {
            lines.push("SHADER SOURCE: <no exact BSP material-debug entry>".into());
        } else {
            lines.push("SHADER SOURCE: <no direct material-debug match>".into());
        }

        let texture_summary = texture
            .map(|texture| texture.label.clone())
            .or_else(|| source.texture_is_lightmap.then(|| "$lightmap".into()))
            .unwrap_or_else(|| "<generated / white>".into());
        let lighting_summary = if let Some(lightmap) = lightmap {
            format!("lightmap {}", lightmap.label)
        } else if source.vertex_lit {
            "vertex-lit".into()
        } else {
            format!("lightmap {:?}", source.lightmap)
        };
        let summary = vec![
            ("MATERIAL".into(), title.clone()),
            ("DISTANCE".into(), format!("{distance:.2} u")),
            (
                "DRAW".into(),
                format!(
                    "{:?} Ã‚Â· {:?} Ã‚Â· {:?}",
                    source.pipeline.class, source.pipeline.blend, source.pipeline.cull
                ),
            ),
            ("TEXTURE".into(), texture_summary.clone()),
            ("LIGHTING".into(), lighting_summary.clone()),
        ];
        let mut sections = vec![
            SurfaceInspectorSection {
                title: "FRAGMENT SHADER / PSO ELIGIBILITY".into(),
                lines: fragment_report,
            },
            SurfaceInspectorSection {
                title: "SURFACE".into(),
                lines: vec![
                    format!(
                        "Batch {batch_index} Ã‚Â· {} triangles Ã‚Â· {vertex_count} vertices",
                        vertex_count / 3
                    ),
                    format!("Hit {:.1}, {:.1}, {:.1}", hit.x, hit.y, hit.z),
                    format!(
                        "Depth: write={} equal={} offset={}",
                        source.pipeline.depth_write,
                        source.pipeline.depth_equal,
                        source.pipeline.offset
                    ),
                ],
            },
            SurfaceInspectorSection {
                title: "MATERIAL / LIGHTING".into(),
                lines: vec![
                    format!("Texture: {texture_summary}"),
                    format!("Lighting: {lighting_summary}"),
                    format!("Foliage wind: {}", if source.foliage_wind { if self.foliage_wind_enabled { "AUTO (shared atmospheric wind)" } else { "AUTO (disabled by r_foliageWind)" } } else { "OFF" }),
                    format!(
                        "Fog: {fog_assignment} Ã‚Â· PVS visible: {}",
                        if pvs_visible { "YES" } else { "NO" }
                    ),
                    format!(
                        "Planar: {} Ã‚Â· env candidate: {} Ã‚Â· probe: {:?}",
                        source.planar_reflection,
                        source.planar_environment_candidate,
                        source.reflection_probe
                    ),
                ],
            },
        ];
        sections.push(SurfaceInspectorSection {
            title: "STAGE FUSION / DRAW PREPARATION".into(),
            lines: lines.iter()
                .filter(|line| line.starts_with("AUTHORED STAGES:")
                    || line.starts_with("GPU DRAW BATCHES PREPARED")
                    || line.starts_with("STAGE FUSION (PREPARED)")
                    || line.starts_with("PREPARED DRAW ")
                    || line.starts_with("FUSION BOUNDARY:")
                    || line.starts_with("AUTHORED GLOW REPLAY:")
                    || line.starts_with("DRAW COUNT SCOPE:"))
                .cloned().collect(),
        });
        if let Some(entry) = debug_entry {
            let mut resolution = entry.resolution_lines.clone();
            resolution.push(format!(
                "Draw texture: {} | lightmap modulate: {}",
                texture_summary, source.modulate_lightmap
            ));
            sections.insert(0, SurfaceInspectorSection {
                title: "MATERIAL RESOLUTION".into(),
                lines: resolution,
            });
        }
        if let Some(report) = ocean_report {
            sections.push(SurfaceInspectorSection {
                title: "WATER PROMOTION".into(),
                lines: report,
            });
        }
        if let Some(definition_text) =
            debug_entry.and_then(|entry| entry.definition_text.as_deref())
        {
            sections.insert(
                0,
                SurfaceInspectorSection {
                    title: if debug_entry.and_then(|entry| entry.remapped_to.as_ref()).is_some() {
                        "ORIGINAL BSP SHADER SCRIPT (BEFORE REMAP)".into()
                    } else {
                        "SHADER SCRIPT".into()
                    },
                    lines: definition_text.lines().map(str::to_owned).collect(),
                },
            );
        }

        sections.insert(0, SurfaceInspectorSection {
            title: "SHADER REMAP / ANIMMAP".into(),
            lines: animation_trace,
        });
        let patch_report=world.patch_lod.describe(triangle_start);
        if let Some(report)=&patch_report {
            lines.extend(report.iter().cloned());
            sections.push(SurfaceInspectorSection {title:"PATCH LOD".into(),lines:report.clone()});
        }
        Some(SurfaceInspectorInfo {
            kind: if patch_report.is_some() {"PATCH SURFACE"} else {"WORLD SURFACE"}.into(),
            title,
            summary,
            sections,
            lines,
            hit_entity_num: None,
            hit_inline_model: None,
        })
    }

    pub(in crate::renderer) fn dump_materials(&self, filter: Option<&str>, all: bool) {
        println!("\n=== JKA MATERIAL DEBUG ===");
        let Some(world) = &self.world else {
            println!("No world is loaded.");
            println!("=== END JKA MATERIAL DEBUG ===\n");
            return;
        };

        let debug = &world.material_debug;
        println!(
            "library: .shader files={} parsed_defs={} | .mtr files={} parsed_defs={}",
            debug.shader_files, debug.shader_definitions, debug.mtr_files, debug.mtr_definitions,
        );
        println!(
            "runtime: PBR={} POM={} clustered_lights={} dynamic_lights={} local_shadows={} cascaded_sun={} static_lightgrid={} hdr_lightgrid={} reflection_probes={}",
            self.pbr_enabled && PBR_PROFILE_MATERIALS,
            self.pbr_enabled && PBR_PROFILE_PARALLAX_OCCLUSION,
            self.point_lighting_enabled(),
            world.light_count,
            self.local_light_shadows_enabled,
            self.cascaded_shadows_enabled,
            world._static_light_grid.enabled,
            world._static_light_grid.external_hdr,
            world.reflection_probes.source_count,
        );
        if self.pbr_enabled
            && PBR_PROFILE_MATERIALS
            && !world._static_light_grid.enabled
            && world.reflection_probes.source_count == 0
            && (!self.point_lighting_enabled() || world.light_count == 0)
        {
            println!(
                "NOTE: PBR companions are enabled, but no static directional lightgrid, reflection probes, or active clustered lights are available to make normal/roughness/metallic/specular visibly respond."
            );
        }
        if self.pbr_enabled && PBR_PROFILE_MATERIALS && world._static_light_grid.enabled {
            println!(
                "NOTE: baked lightmaps are directionally relit from the JKA/Rend2 lightgrid for normal/specular response{}.",
                if world._static_light_grid.external_hdr {
                    " (external HDR lightgrid.raw loaded)"
                } else {
                    ""
                }
            );
        }
        if self.pbr_enabled && PBR_PROFILE_MATERIALS && world.reflection_probes.source_count > 0 {
            println!(
                "NOTE: Rend2 reflection probes are loaded; roughness/metallic/specular materials sample the nearest assigned cubemap."
            );
        }
        println!(
            "NOTE: POM is independent of clustered lighting. Emissive companions are also applied directly when PBR is ON."
        );

        let mut enhanced_batches = 0usize;
        let mut pbr_eligible_batches = 0usize;
        let mut pom_eligible_batches = 0usize;
        let mut probe_assigned_batches = 0usize;
        for batch in &world.coarse_batches {
            let source = &batch.source;
            let enhanced = source.normal_texture.is_some()
                || source.roughness_texture.is_some()
                || source.height_texture.is_some()
                || source.metallic_texture.is_some()
                || source.specular_texture.is_some()
                || source.emissive_texture.is_some()
                || source.roughness_override.is_some()
                || source.specular_reflectance.is_some();
            if !enhanced {
                continue;
            }
            enhanced_batches += 1;
            let eligible = source.pbr_eligible();
            if eligible {
                pbr_eligible_batches += 1;
                if source.height_texture.is_some() {
                    pom_eligible_batches += 1;
                }
                if source.reflection_probe.is_some() {
                    probe_assigned_batches += 1;
                }
            }
        }
        println!(
            "prepared coarse batches: total={} enhanced={} pbr_eligible={} pom_eligible={} reflection_probe_assigned={}",
            world.coarse_batches.len(),
            enhanced_batches,
            pbr_eligible_batches,
            pom_eligible_batches,
            probe_assigned_batches
        );

        let normalized_filter = filter.map(|value| value.to_ascii_lowercase());
        println!(
            "listing: {}{}",
            if all {
                "ALL used materials"
            } else if normalized_filter.is_some() {
                "matching materials"
            } else {
                "enhanced materials only"
            },
            normalized_filter
                .as_deref()
                .map(|filter| format!(" (filter={filter})"))
                .unwrap_or_default()
        );

        let mut shown = 0usize;
        for entry in &debug.entries {
            if !all && normalized_filter.is_none() && !entry.enhanced {
                continue;
            }
            if let Some(filter) = normalized_filter.as_deref() {
                let name_match = entry.name.to_ascii_lowercase().contains(filter);
                let source_match = entry.source.to_ascii_lowercase().contains(filter);
                let line_match = entry
                    .lines
                    .iter()
                    .any(|line| line.to_ascii_lowercase().contains(filter));
                if !name_match && !source_match && !line_match {
                    continue;
                }
            }
            shown += 1;
            println!(
                "\n[MATERIAL] {} | source={}{} | enhanced={}",
                entry.name,
                entry.source,
                if entry.mtr_override {
                    " [MTR OVERRIDE]"
                } else {
                    ""
                },
                entry.enhanced,
            );
            for line in &entry.lines {
                println!("  {line}");
            }
        }
        if shown == 0 {
            println!("No material entries matched this dump.");
        } else {
            println!("\nshown materials: {shown}/{}", debug.entries.len());
        }
        println!("=== END JKA MATERIAL DEBUG ===\n");
    }

    /// App-selected cascade mode; the applied mode may be lifted for the
    /// Cached sun-drag preview (see `sync_cached_sun_preview_shadows`).
    pub(in crate::renderer) fn request_cascaded_shadows(&mut self, mode: DynamicShadowsMode) {
        if !mode.character_maps() {
            self.capsule_shadows.release_targets();
        }
        self.requested_cascaded_shadow_mode = mode;
        let applied = self.cached_sun_preview_shadow_mode();
        self.set_cascaded_shadows(applied);
    }

    /// Cached relighting normally composes baked sun visibility over entity-only
    /// cascades. While a sun slider is held, the old bake is wrong for the new
    /// direction, so the live sun needs world casters in the cascades. Hold
    /// them after release until the rebake is resident, then drop back.
    fn cached_sun_preview_shadow_mode(&mut self) -> DynamicShadowsMode {
        let requested = self.requested_cascaded_shadow_mode;
        let eligible = requested == DynamicShadowsMode::CascadedShadowMapsEntities
            && self.sun_override && self.relighting_mode == 1
            && self.baked_sun_cache && self.baked_sun_debug_mode == 0
            && (self.sun_lighting || self.blue_water_night());
        if !eligible {
            self.cached_sun_preview_hold = false;
            return requested;
        }
        if self.sun_bake_deferred {
            self.cached_sun_preview_hold = true;
        } else if self.cached_sun_preview_hold {
            let rebaking = self.world.as_ref().is_some_and(|w| w.static_sun.bake_pending() || !w.static_sun.ready());
            if !rebaking { self.cached_sun_preview_hold = false; }
        }
        if self.cached_sun_preview_hold { DynamicShadowsMode::CascadedShadowMaps } else { requested }
    }

    /// Per frame, before the lightmap composition: apply preview transitions.
    pub(in crate::renderer) fn sync_cached_sun_preview_shadows(&mut self) {
        let applied = self.cached_sun_preview_shadow_mode();
        if applied != self.cascaded_shadow_mode || self.shadow_map_needed(applied) != self.cascaded_shadows_enabled {
            self.set_cascaded_shadows(applied);
        }
    }

    /// Whether a map has a sun that can cast. Without one the cascades would follow
    /// `FALLBACK_SUN_DIRECTION`, a light the map does not have. Relighting brings its
    /// own sun; a native or custom sky does too, where the map shows sky.
    pub(in crate::renderer) fn sun_shadows_possible(&self, map_sun: bool, map_sky: bool) -> bool {
        self.sun_override || map_sun || (map_sky && (self.sky_backend != 0 || self.sky_sun_custom))
    }

    /// The loaded map has no sun: none of its own, nor one a sky or relighting brings.
    pub(in crate::renderer) fn map_sunless(&self) -> bool {
        self.world.as_ref().is_some_and(|world| !self.sun_shadows_possible(world.sun.is_some(), world.has_sky))
    }

    /// The Entity map is receiver-compatible with the cascade path (same shader
    /// variant, one cascade), so it shares the enabled flag. Character shadow
    /// tiles do not depend on it.
    fn shadow_map_needed(&self, mode: DynamicShadowsMode) -> bool {
        mode == DynamicShadowsMode::EntityMap
            || (mode.is_csm() && self.world.as_ref()
                .is_none_or(|world| self.sun_shadows_possible(world.sun.is_some(), world.has_sky)))
    }

    pub(in crate::renderer) fn set_cascaded_shadows(&mut self, mode: DynamicShadowsMode) {
        if self.cascaded_shadow_mode != mode {
            // Entity-map mode overwrites layer zero. Recapture static depths
            // before CSM uses those layers again; lightmap pixels remain valid.
            self.shadow_resources.rendered_generations = [0; SHADOW_CASCADES];
            self.shadow_resources.last_csm_mode = None;
            self.shadow_resources.forget_live_layers();
        }
        self.cascaded_shadow_mode = mode;
        self.cascaded_shadows_enabled = self.shadow_map_needed(mode);
        self.capsule_shadow_mode = u8::from(mode.character_maps() && self.thermal_vision == 0);
        if mode == DynamicShadowsMode::CascadedShadowMapsEntities {
            self.shadow_resources.sky_snapshot = None;
            self.shadow_resources.dynamic_sky_layers = 0;
        }
        // Shadow-mode transitions must synchronously rebuild lamp pipeline
        // specialization and GPU inputs. UI greying alone is not a gate.
        self.set_lamp_shadow_sources(self.baked_local_sources);
        self.update_lighting_settings();
        // Re-aim on entry instead of easing from a stale light.
        self.entity_shadow.initialized = false;
        self.rebuild_weather_surface_receiver_bind_group();
        self.rebuild_frame_plan();
        self.activate_world_pipeline_variant();
        if !self.cascaded_shadows_enabled {
            self.write_shadow_uniforms(
                &[Mat4::IDENTITY; SHADOW_CASCADES],
                &[0.0; SHADOW_CASCADES],
                &[0.0; SHADOW_CASCADES],
                false,
                Vec3::Z,
                [0.0; 4],
                false,
            );
        }
    }
}

pub(in crate::renderer) fn interpolate_uv(
    triangle: &[InspectorVertex],
    weights: [f32; 3],
    uv: impl Fn(&InspectorVertex) -> [f32; 2],
) -> Vec2 {
    let a = Vec2::from_array(uv(&triangle[0]));
    let b = Vec2::from_array(uv(&triangle[1]));
    let c = Vec2::from_array(uv(&triangle[2]));
    a * weights[0] + b * weights[1] + c * weights[2]
}

pub(in crate::renderer) fn uv_edge_lengths(
    triangle: &[InspectorVertex],
    uv: impl Fn(&InspectorVertex) -> [f32; 2],
) -> [f32; 3] {
    let a = Vec2::from_array(uv(&triangle[0]));
    let b = Vec2::from_array(uv(&triangle[1]));
    let c = Vec2::from_array(uv(&triangle[2]));
    [(b - a).length(), (c - b).length(), (a - c).length()]
}

pub(in crate::renderer) fn texture_edge_density(
    triangle: &[InspectorVertex],
    width: u32,
    height: u32,
) -> [f32; 3] {
    let positions = [
        Vec3::from_array(triangle[0].position),
        Vec3::from_array(triangle[1].position),
        Vec3::from_array(triangle[2].position),
    ];
    let uvs = [
        Vec2::from_array(triangle[0].uv),
        Vec2::from_array(triangle[1].uv),
        Vec2::from_array(triangle[2].uv),
    ];
    let size = Vec2::new(width as f32, height as f32);
    let pairs = [(0usize, 1usize), (1, 2), (2, 0)];
    pairs.map(|(a, b)| {
        let world = (positions[b] - positions[a]).length();
        if world <= 1e-6 {
            0.0
        } else {
            ((uvs[b] - uvs[a]) * size).length() / world
        }
    })
}

/// Collision is only a fallback: a rendered face at the same depth must be
/// selectable even when it has no gameplay collision of its own. Half a unit
/// absorbs the small collision-vs-render precision mismatch on BSP faces.
fn collision_hint_precedes_geometry(collision_distance: f32, geometry_distance: f32) -> bool {
    collision_distance + 0.5 < geometry_distance
}

pub(in crate::renderer) fn ray_triangle_distance(
    origin: Vec3,
    direction: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
) -> Option<f32> {
    let edge1 = b - a;
    let edge2 = c - a;
    let p = direction.cross(edge2);
    let determinant = edge1.dot(p);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let t = origin - a;
    let u = t.dot(p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = t.cross(edge1);
    let v = direction.dot(q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = edge2.dot(q) * inverse;
    (distance > 0.001 && distance.is_finite()).then_some(distance)
}

#[cfg(test)]
mod inspector_nonsolid_pick_tests {
    use super::{collision_hint_precedes_geometry, ray_triangle_distance};
    use crate::renderer::Vec3;

    #[test]
    fn visible_face_in_front_of_solid_is_not_stolen_by_collision_hint() {
        // Even though the world collision ray can only hit the distant solid
        // wall, the nearer nonsolid face is present in the render triangles.
        let origin = Vec3::ZERO;
        let direction = Vec3::X;
        let distance = ray_triangle_distance(
            origin,
            direction,
            Vec3::new(3.0, -1.0, -1.0),
            Vec3::new(3.0, 1.0, -1.0),
            Vec3::new(3.0, 0.0, 1.0),
        ).expect("render triangle must be raycast regardless of collision contents");
        assert!((distance - 3.0).abs() < 0.001);
        assert!(!collision_hint_precedes_geometry(7.0, distance));
        assert!(!collision_hint_precedes_geometry(3.0, distance));
    }

    #[test]
    fn nearer_solid_entity_still_occludes_rendered_geometry() {
        assert!(collision_hint_precedes_geometry(2.0, 5.0));
        assert!(collision_hint_precedes_geometry(2.0, f32::INFINITY));
        assert!(!collision_hint_precedes_geometry(5.0, 5.0));
    }
}

#[cfg(test)]
mod ocean_promotion_diagnostic_tests {
    use super::{inspector_ocean_face_key, inspector_ocean_is_upward, ocean_promotion_report,
        InspectorVertex, OceanPromotionDecision};

    fn example() -> OceanPromotionDecision {
        OceanPromotionDecision { rank: 40, total: 43, area: 5248.0, faces: 2, slot: None }
    }

    #[test]
    fn reports_cap_rejection_from_actual_rank() {
        let report = ocean_promotion_report(true, true, true, true, false, Some(example())).join(" ");
        assert!(report.contains("REJECTED: SURFACE CAP"));
        assert!(report.contains("rank 40/43"));
        assert!(report.contains("AUTHORED STAGES"));
    }

    #[test]
    fn selected_but_runtime_off_is_not_a_cap_rejection() {
        let report = ocean_promotion_report(true, false, true, true, true,
            Some(OceanPromotionDecision { rank: 3, slot: Some(2), ..example() })).join(" ");
        assert!(report.contains("SELECTED slot 2"));
        assert!(report.contains("INACTIVE (r_ocean is OFF)"));
    }

    #[test]
    fn handles_no_map_clipmaps_and_non_upward_faces() {
        let unbuilt = ocean_promotion_report(false, false, true, true, false, None).join(" ");
        assert!(unbuilt.contains("NOT EVALUATED"));
        let side = ocean_promotion_report(true, true, false, false, false, None).join(" ");
        assert!(side.contains("side/underside"));
    }

    #[test]
    fn shader_stage_key_uses_real_geometry_not_padded_bounds() {
        let vertex = |position, normal| InspectorVertex {
            position, normal, uv: [0.0; 2], lightmap_uv: [0.0; 2], color: [1.0; 4], alpha_cutoff: 0.0,
        };
        let vertices = [
            vertex([4.0, 20.0, 6.0], [0.0, 1.0, 0.0]),
            vertex([8.0, 20.0, 6.0], [0.0, 1.0, 0.0]),
            vertex([4.0, 20.0, 9.0], [0.0, 1.0, 0.0]),
        ];
        assert!(inspector_ocean_is_upward(&vertices));
        assert_eq!(inspector_ocean_face_key(&vertices, 277),
            Some(super::ocean_surface_key(20.0, [4.0, 6.0], [8.0, 9.0], 277)));
    }
}
