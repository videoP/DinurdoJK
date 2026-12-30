//! Caster effects use the same animated hand bolt as CG_ForceGripEffect.
use super::{
    angles_to_axis, bodies::dismemberment::detached_limb_surface_set, ghoul2_model_scale,
    model_bolt_matrix_timed, presentation::posed_joint, scene, transform_jka_model_vector, Arc,
    DismemberPart, DynamicModelAlphaMode, DynamicModelSurface, DynamicModelVertex, DynamicWireframeClass,
    Matrix3x4, PlayerModelAsset, PlayerPresenter, PresentedEntity, Vec3,
};

pub(super) struct GripHand {
    pub origin: [f32; 3],
    pub hand: Matrix3x4,
}

fn translation(m: &Matrix3x4) -> [f32; 3] {
    [m[0][3], m[1][3], m[2][3]]
}

// A custom shader can request both faces even when the underlying skin did
// not. Match submission::mesh's layout without changing the body's GPU key.
fn make_two_sided(surface: &mut DynamicModelSurface) {
    let front = surface.indices.as_slice();
    let half = front.len() / 2;
    if front.len() % 6 == 0
        && front[..half]
            .chunks_exact(3)
            .zip(front[half..].chunks_exact(3))
            .all(|(a, b)| a[0] == b[0] && a[1] == b[2] && a[2] == b[1])
    {
        return;
    }
    let mut indices = Vec::with_capacity(front.len() * 2);
    indices.extend_from_slice(front);
    for tri in front.chunks_exact(3) {
        indices.extend([tri[0], tri[2], tri[1]]);
    }
    surface.indices = Arc::new(indices);
    if let Some(skin) = &mut surface.ghoul2_gpu {
        skin.indices = Arc::clone(&surface.indices);
        skin.mesh_key = crate::renderer::MeshKey::new(format!("{}#twosided", skin.mesh_key));
    }
}

/// Across a ribbon of light: place and intensity.
pub(super) const WISP_PROFILE: [(f32, f32); 5] = [(-1.0, 0.0), (-0.24, 0.38), (0.0, 1.0), (0.24, 0.38), (1.0, 0.0)];

/// Tapered strips in the joint's plane. The palm spirals inward while the
/// throat tightens on the same beat, even when the victim tumbles.
fn crush_wisps(
    entity_num: u16,
    eye: Vec3,
    center: Vec3,
    axis: Vec3,
    scale: f32,
    time: f32,
    throat: bool,
) -> DynamicModelSurface {
    use std::f32::consts::TAU;
    const STEPS: usize = 24;
    let count = if throat { 2 } else { 3 };
    let mut vertices = Vec::with_capacity(count * (STEPS + 1) * WISP_PROFILE.len());
    let mut indices = Vec::with_capacity(count * STEPS * (WISP_PROFILE.len() - 1) * 12);
    let (right, up) = axis.any_orthonormal_pair();
    let beat = (0.5 + 0.5 * (time * TAU * 1.5).cos()).powi(5);
    for strand in 0..count {
        let phase = TAU * (strand as f32 / count as f32 + time * if throat { 0.5 } else { 1.25 });
        let point = |u: f32| {
            let theta = phase - u * TAU * if throat { 0.74 } else { 1.1 };
            let (s, c) = theta.sin_cos();
            let curl = (2.0 * theta + time * TAU).sin();
            let (radius, along) = if throat {
                (6.3 - 2.1 * beat + 0.35 * curl, 0.85 * curl)
            } else {
                (2.0 + (1.0 - u) * (8.0 + 1.3 * curl), 8.0 * (1.0 - u) + 1.5 * curl)
            };
            center + scale * ((right * c + up * s) * radius + axis * along)
        };
        let points: [_; STEPS + 1] = std::array::from_fn(|i| point(i as f32 / STEPS as f32));
        for step in 0..=STEPS {
            let u = step as f32 / STEPS as f32;
            let p = points[step];
            let tangent = points[(step + 1).min(STEPS)] - points[step.saturating_sub(1)];
            let normal = (eye - p).normalize_or_zero();
            let taper = (u * (1.0 - u) * 4.0).sqrt();
            let width = normal.cross(tangent).normalize_or_zero() * scale * taper * (1.3 + 0.6 * beat);
            let energy = taper
                * if throat {
                    0.28 + 0.72 * beat
                } else {
                    0.4 + 0.5 * u + 0.1 * beat
                };
            for (lane, (offset, intensity)) in WISP_PROFILE.into_iter().enumerate() {
                let i = vertices.len() as u32;
                vertices.push(DynamicModelVertex {
                    position: (p + width * offset).to_array(),
                    normal: normal.to_array(),
                    uv: [0.5; 2],
                    color: [1.0, 0.16 * intensity * intensity, 0.055, energy * intensity],
                    depth_hack: 0.0,
                    water_wetness: 0.0,
                    foliage_wind: 0.0,
                });
                if step > 0 && lane > 0 {
                    let j = i - WISP_PROFILE.len() as u32;
                    // Both windings for the back-face culled model pipeline.
                    indices.extend([j - 1, j, i, j - 1, i, i - 1, i, j, j - 1, i - 1, i, j - 1]);
                }
            }
        }
    }
    wisp_surface(entity_num, vertices, indices)
}

/// Glowing additive ribbons in render axes.
pub(super) fn wisp_surface(
    entity_num: u16, vertices: Vec<DynamicModelVertex>, indices: Vec<u32>,
) -> DynamicModelSurface {
    DynamicModelSurface {
        geometry_source: crate::renderer::ModelGeometrySource::Fx,
        entity_num,
        wireframe_class: DynamicWireframeClass::Effect,
        vertices: Arc::new(vertices),
        indices: Arc::new(indices),
        alpha_mode: DynamicModelAlphaMode::Additive,
        texture: None,
        authored_lighting: false,
        authored_glow: true,
        min_light: false,
        material_trace: None,
        raster_visible: true,
        portal_only: false,
        lighting_origin: None,
        rt_rigid: None,
        ao_glm: None,
        rt_skinned_key: None,
        ghoul2_gpu: None,
        fx_gpu_sprites: None,
        cloth_gpu: None,
    }
}

impl PlayerPresenter {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn append_force_grip(
        &mut self,
        entity: &PresentedEntity,
        model: &PlayerModelAsset,
        pose: &[Matrix3x4],
        axis: [[f32; 3]; 3],
        origin: [f32; 3],
        lod: usize,
        grip: Option<GripHand>,
        now: i32,
        draws: &mut Vec<DynamicModelSurface>,
    ) -> Result<(), String> {
        let victim = self.force_grip_style == 3 && self.force_gripped_entities.contains(&entity.number);
        if grip.is_none() && !victim {
            return Ok(());
        }
        let scale = ghoul2_model_scale(entity);
        if self.force_grip_style == 3 {
            let Some(eye) = self.stage_view_position.map(Vec3::from_array) else {
                return Ok(());
            };
            let time = now.rem_euclid(60_000) as f32 * 0.001;
            if let Some(grip) = grip {
                let palm = Vec3::from_array(scene::render_position(grip.origin));
                let elbow = posed_joint(&model.gla, pose, axis, origin, "lowerarm_l", Some("lradius"));
                let reach = elbow
                    .and_then(|p| (palm - p).try_normalize())
                    .unwrap_or_else(|| Vec3::from_array(scene::render_position(axis[0])).normalize_or_zero());
                draws.push(crush_wisps(entity.number, eye, palm, reach, scale, time, false));
            }
            // The victim can be presented before the caster. Use the same snapshot
            // target set as the living ragdoll, including the followed player.
            if victim {
                if let Some(neck) = posed_joint(&model.gla, pose, axis, origin, "neck_01", Some("cervical")) {
                    let head = posed_joint(&model.gla, pose, axis, origin, "head", Some("cranium"));
                    let up = head.and_then(|p| (p - neck).try_normalize()).unwrap_or(Vec3::Y);
                    let throat = head.map_or(neck, |p| neck.lerp(p, 0.42));
                    draws.push(crush_wisps(entity.number, eye, throat, up, scale, time, true));
                }
            }
            return Ok(());
        }

        let Some(grip) = grip else { return Ok(()) };
        let spectral = self.force_grip_style == 2;
        let arm = DismemberPart::LeftArm;
        let selected = detached_limb_surface_set(model, arm, None);
        let elbow = model_bolt_matrix_timed(
            &mut self.perf,
            &model.glm,
            &model.gla,
            pose,
            arm.spec().rotate_bone,
        )?;
        let Some(elbow) = elbow.filter(|_| !selected.is_empty()) else {
            // A custom rig may have a usable *l_hand but no independent l_arm.
            if spectral {
                self.queue_grip_puffs(grip.origin);
            }
            return Ok(());
        };
        let palm = Vec3::from_array(grip.origin);
        let local_hand = translation(&grip.hand);
        let local_elbow = translation(&elbow);
        let (arm_axis, center, pivot, color, mode) = if spectral {
            let forearm = Vec3::from_array(local_hand) - Vec3::from_array(local_elbow);
            let reach =
                Vec3::from_array(transform_jka_model_vector(forearm.to_array(), axis)).normalize_or_zero();
            let center = palm + reach * (13.0 * scale);
            let [x, y, z] = scene::render_position(center.to_array());
            // (-1, 0) selects the spectral shader and encodes the model scale.
            (
                axis.map(|v| v.map(|c| c * 1.6)),
                center,
                local_hand,
                [x, y, z, -1.0 / (1.0 + scale)],
                DynamicModelAlphaMode::ForceProtect,
            )
        } else {
            // MVSDK CG_Player offsets along the hand's -Y and +X, then
            // G2API_SetNewOrigin places lradius there. Only 1.02 rolls the arm.
            let direction = |i: usize| {
                let v = [grip.hand[0][i], grip.hand[1][i], grip.hand[2][i]];
                Vec3::from_array(transform_jka_model_vector(v, axis)).normalize_or_zero()
            };
            let (angles, dz) = if self.assets.jk2_version() == Some(2) {
                ([entity.angles[0], entity.angles[1], -90.0], 8.0)
            } else {
                ([0.0, axis[0][1].atan2(axis[0][0]).to_degrees(), 0.0], -4.0)
            };
            let center = palm - direction(1) * 8.0 + direction(0) * 4.0 + Vec3::Z * dz;
            let wave = (now as f32 * 0.003).sin() * 0.08 + 0.1;
            let tint = (255.0 - wave * 900.0).clamp(30.0, 255.0) / 255.0;
            (
                angles_to_axis(angles),
                center,
                local_elbow,
                [tint, tint, tint, 1.0],
                DynamicModelAlphaMode::AdditiveOne,
            )
        };
        let arm_origin = center - Vec3::from_array(transform_jka_model_vector(pivot, arm_axis));
        let mut surfaces = self.render_glm_surfaces_tinted_selected(
            entity.number,
            &model.key,
            &model.glm,
            &model.gla,
            &model.surfaces,
            None,
            pose,
            lod,
            arm_axis,
            arm_origin.to_array(),
            color,
            [1.0; 3],
            Some((None, mode, spectral)),
            false,
            Some(&selected),
            true,
        )?;
        for surface in &mut surfaces {
            surface.lighting_origin = None;
            surface.rt_skinned_key = None;
            surface.rt_rigid = None;
            surface.ao_glm = None;
            if let Some(skin) = surface.ghoul2_gpu.as_mut() {
                skin.capsule_proxy = None;
            }
        }
        if spectral {
            draws.extend(surfaces);
        } else {
            // JK2MV RF_RGB_TINT overrides rgbGen on both scrolling passes.
            let material = self.resolve_surface_material("gfx/misc/red_portashield");
            if material.two_sided {
                for base in &mut surfaces {
                    make_two_sided(base);
                }
            }
            // A mod can replace the stock two passes with a single image.
            if material.stages.is_empty() {
                if let Some(texture) = material.texture {
                    for mut base in surfaces {
                        base.texture = Some(Arc::clone(&texture));
                        draws.push(base);
                    }
                }
                return Ok(());
            }
            let time = jka_assets::shader::shader_time(
                self.stage_time_ms as f32 * 0.001,
                material.shader_time_offset,
                material.shader_clamp_time,
            );
            for stage in &material.stages {
                let Some(texture) = &stage.texture else { continue };
                let uv = super::stage_uv_affine(&stage.tc_mods, time);
                for base in &surfaces {
                    draws.push(Self::clone_surface_with_material_xform(
                        base,
                        Some(Arc::clone(texture)),
                        stage.alpha_mode,
                        color,
                        Some(uv),
                        None,
                        Some(stage.env_map),
                    ));
                }
            }
        }
        Ok(())
    }
}
