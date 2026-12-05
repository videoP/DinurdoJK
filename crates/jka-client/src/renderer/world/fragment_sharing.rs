//! WP5: opt-in, process-frozen experiments on fixed-interface world base passes.
//! Unmask only existing uniform-driven operations; never change material data.
use super::{StageProgram, WorldProgramMode};
use crate::material_flags::*;
use crate::renderer::{DrawClass, MaterialFragmentKey, PipelineKey, WorldShaderVariantKey};
use std::sync::OnceLock;

const ALPHA_DIRECTION: u8 = 1;
const MASK_SOURCE: u8 = 2;
const VERTEX_ALPHA_DIRECTION: u8 = 4;
const MINIMAL_RGB_DIRECTION: u8 = 8;
const RMO_SPECULAR_ALPHA: u8 = 16;
const ALL: u8 = ALPHA_DIRECTION
    | MASK_SOURCE
    | VERTEX_ALPHA_DIRECTION
    | MINIMAL_RGB_DIRECTION
    | RMO_SPECULAR_ALPHA;

static CONFIG: OnceLock<u8> = OnceLock::new();

fn config() -> u8 {
    *CONFIG.get_or_init(|| match std::env::var("DINURDOJK_FRAGMENT_SHARE") {
        Ok(value) => match value.parse::<u8>() {
            Ok(bits) if bits & !ALL == 0 => {
                println!("[WORLD FRAGMENT SHARE] experimental mask={bits}");
                bits
            }
            _ => {
                eprintln!(
                    "[WORLD FRAGMENT SHARE] invalid mask {value:?}; disabled (expected 0..31)"
                );
                0
            }
        },
        Err(_) => 0,
    })
}

pub(super) fn apply_configured(
    variant: WorldShaderVariantKey,
    pipeline: PipelineKey,
    raw: MaterialFragmentKey,
    key: MaterialFragmentKey,
) -> MaterialFragmentKey {
    apply(config(), variant, pipeline, raw, key)
}

fn unmask(key: &mut MaterialFragmentKey, bits: u32) {
    key.flags &= !bits;
    key.flags_mask &= !bits;
}

fn fixed_on(key: MaterialFragmentKey, bits: u32) -> bool {
    key.flags_mask & bits == bits && key.flags & bits == bits
}

fn fixed_direction(key: MaterialFragmentKey, a: u32, b: u32) -> bool {
    let bits = a | b;
    let direction = key.flags & bits;
    key.flags_mask & bits == bits && (direction == a || direction == b)
}

fn apply(
    options: u8,
    variant: WorldShaderVariantKey,
    pipeline: PipelineKey,
    raw: MaterialFragmentKey,
    mut key: MaterialFragmentKey,
) -> MaterialFragmentKey {
    // Generated source uses flags to choose varyings and effective features;
    // never mutate that key here. Scope to mode 5 and ordinary fixed entries.
    if options == 0
        || !variant.material_specialization
        || variant.program_mode != WorldProgramMode::Hybrid
        || variant.ray_traced_shadows
        || !matches!(
            key.program,
            StageProgram::Specialized | StageProgram::SpecializedLean | StageProgram::Minimal
        )
        || !crate::renderer::world::pipelines::material_specialization_eligible(&pipeline)
        || pipeline.auto_sprite
        || pipeline.auto_sprite2
        || pipeline.deform_move
        || pipeline.legacy_srgb_three_stage
        || raw.tc_gen > 3
        || raw.flags_w
            & (MATERIAL_FLAG_GLASS
                | MATERIAL_FLAG_BAKED_ADDITIVE
                | MATERIAL_FLAG_VANILLA_WATER_WAKE)
            != 0
    {
        return key;
    }

    // These are genuine cutouts only. Keep the no-cutoff shader and opaque
    // early-depth path specialized. The existing alpha helper's mode 0 uses
    // the signed material.params.x to select exactly the old comparison.
    let cutout = pipeline.class != DrawClass::Opaque && matches!(raw.alpha_func, 2 | 3);
    if cutout {
        if options & ALPHA_DIRECTION != 0 && matches!(key.alpha_func, 2 | 3) {
            key.alpha_func = 0;
        }
        // Both expressions use the same already-sampled texture. This does
        // not force another fetch or change the mask cutoff/texture itself.
        if options & MASK_SOURCE != 0 && key.flags_mask & MATERIAL_FLAG_MASK_TEXTURE_ALPHA != 0 {
            unmask(&mut key, MATERIAL_FLAG_MASK_TEXTURE_ALPHA);
        }
    }

    // Vertex versus one-minus-vertex only; do not add a vertex-color path to
    // constant/wave-only stages. Both fixed entry interfaces already carry color.
    if options & VERTEX_ALPHA_DIRECTION != 0
        && raw.flags & MATERIAL_FLAG_ALPHA_WAVE == 0
        && fixed_direction(
            key,
            MATERIAL_FLAG_ALPHA_VERTEX,
            MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX,
        )
    {
        unmask(
            &mut key,
            MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX,
        );
    }
    // RGB_VERTEX also controls baked/PBR lighting in fs_main. Limit RGB
    // sharing to the compact minimal entry where it only modulates color.
    if options & MINIMAL_RGB_DIRECTION != 0
        && key.program == StageProgram::Minimal
        && raw.flags & MATERIAL_FLAG_RGB_WAVE == 0
        && fixed_direction(
            key,
            MATERIAL_FLAG_RGB_VERTEX,
            MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX,
        )
    {
        unmask(
            &mut key,
            MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX,
        );
    }

    // RMO and RMOS use the SAME packed roughness texture fetch. The A channel
    // is either ignored or used as a scalar specular scale. Keep all actual
    // map presence, packed-layout and expensive lighting flags specialized.
    if options & RMO_SPECULAR_ALPHA != 0
        && variant.pbr
        && fixed_on(key, MATERIAL_FLAG_PACKED_RMO | MATERIAL_FLAG_ROUGHNESS_MAP)
        && key.flags_mask & MATERIAL_FLAG_RMO_SPECULAR_ALPHA != 0
    {
        unmask(&mut key, MATERIAL_FLAG_RMO_SPECULAR_ALPHA);
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variant() -> WorldShaderVariantKey {
        WorldShaderVariantKey {
            material_specialization: true,
            program_mode: WorldProgramMode::Hybrid,
            ..Default::default()
        }
    }

    fn pipeline(class: DrawClass) -> PipelineKey {
        let mut p = crate::renderer::world::pipelines::ocean_pipeline_key();
        p.class = class;
        p
    }

    fn raw(flags: u32, cutoff: f32) -> MaterialFragmentKey {
        MaterialFragmentKey::from_material([0, 0, flags, 0], cutoff)
    }

    fn key(
        v: WorldShaderVariantKey,
        p: PipelineKey,
        m: MaterialFragmentKey,
        program: StageProgram,
    ) -> MaterialFragmentKey {
        MaterialFragmentKey {
            program,
            ..m.for_variant(v, p.class != DrawClass::Opaque)
        }
    }

    fn choose(
        bits: u8,
        v: WorldShaderVariantKey,
        p: PipelineKey,
        m: MaterialFragmentKey,
        program: StageProgram,
    ) -> MaterialFragmentKey {
        apply(bits, v, p, m, key(v, p, m, program))
    }

    fn reconstructed_flags(raw: MaterialFragmentKey, key: MaterialFragmentKey) -> u32 {
        (raw.flags & !key.flags_mask) | (key.flags & key.flags_mask)
    }

    #[test]
    fn cutout_direction_and_source_share_but_no_cutoff_does_not() {
        let v = variant();
        let p = pipeline(DrawClass::Mask);
        let a = raw(0, 0.5);
        let b = raw(MATERIAL_FLAG_MASK_TEXTURE_ALPHA, -0.5);
        let no = raw(0, 0.0);
        let program = StageProgram::Specialized;
        let bits = ALPHA_DIRECTION | MASK_SOURCE;
        let ka = choose(bits, v, p, a, program);
        let kb = choose(bits, v, p, b, program);
        assert_eq!(ka, kb);
        assert_eq!(ka.alpha_func, 0);
        assert_ne!(ka, choose(bits, v, p, no, program));
        assert_eq!(reconstructed_flags(a, ka), a.flags);
        assert_eq!(reconstructed_flags(b, kb), b.flags);
        // Options are independent; neither alone merges both differences.
        for bit in [ALPHA_DIRECTION, MASK_SOURCE] {
            assert_ne!(choose(bit, v, p, a, program), choose(bit, v, p, b, program));
        }
    }

    #[test]
    fn vertex_direction_sharing_keeps_constant_and_full_rgb_specialized() {
        let v = variant();
        let p = pipeline(DrawClass::Opaque);
        for (bit, a, b, program) in [
            (
                VERTEX_ALPHA_DIRECTION,
                MATERIAL_FLAG_ALPHA_VERTEX,
                MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX,
                StageProgram::Specialized,
            ),
            (
                MINIMAL_RGB_DIRECTION,
                MATERIAL_FLAG_RGB_VERTEX,
                MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX,
                StageProgram::Minimal,
            ),
        ] {
            let a = raw(a, 0.0);
            let b = raw(b, 0.0);
            let ka = choose(bit, v, p, a, program);
            let kb = choose(bit, v, p, b, program);
            assert_eq!(ka, kb);
            assert_ne!(ka, choose(bit, v, p, raw(0, 0.0), program));
            assert_eq!(reconstructed_flags(a, ka), a.flags);
            assert_eq!(reconstructed_flags(b, kb), b.flags);
        }
        let rgb = raw(MATERIAL_FLAG_RGB_VERTEX, 0.0);
        assert_eq!(
            choose(MINIMAL_RGB_DIRECTION, v, p, rgb, StageProgram::Specialized),
            key(v, p, rgb, StageProgram::Specialized)
        );
        let wave = raw(MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_WAVE, 0.0);
        assert_eq!(
            choose(
                VERTEX_ALPHA_DIRECTION,
                v,
                p,
                wave,
                StageProgram::Specialized
            ),
            key(v, p, wave, StageProgram::Specialized)
        );
    }

    #[test]
    fn packed_alpha_sharing_never_merges_different_map_presence() {
        let v = WorldShaderVariantKey {
            pbr: true,
            ..variant()
        };
        let p = pipeline(DrawClass::Opaque);
        let program = StageProgram::Specialized;
        let flags = MATERIAL_FLAG_PACKED_RMO | MATERIAL_FLAG_ROUGHNESS_MAP;
        let a = raw(flags, 0.0);
        let b = raw(flags | MATERIAL_FLAG_RMO_SPECULAR_ALPHA, 0.0);
        let ka = choose(RMO_SPECULAR_ALPHA, v, p, a, program);
        let kb = choose(RMO_SPECULAR_ALPHA, v, p, b, program);
        assert_eq!(ka, kb);
        assert_eq!(reconstructed_flags(a, ka), a.flags);
        assert_eq!(reconstructed_flags(b, kb), b.flags);
        assert_ne!(
            ka,
            choose(
                RMO_SPECULAR_ALPHA,
                v,
                p,
                raw(flags | MATERIAL_FLAG_NORMAL_MAP, 0.0),
                program
            )
        );
        assert_ne!(
            ka,
            choose(
                RMO_SPECULAR_ALPHA,
                v,
                p,
                raw(MATERIAL_FLAG_ROUGHNESS_MAP, 0.0),
                program
            )
        );
    }

    #[test]
    fn default_and_excluded_paths_leave_keys_unchanged() {
        let v = variant();
        let p = pipeline(DrawClass::Mask);
        let m = raw(
            MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_MASK_TEXTURE_ALPHA,
            0.5,
        );
        let program = StageProgram::Specialized;
        assert_eq!(choose(0, v, p, m, program), key(v, p, m, program));
        for program in [
            StageProgram::GeneratedBasic,
            StageProgram::GeneratedEnhanced,
            StageProgram::SharedBasic,
            StageProgram::SharedEnhanced,
        ] {
            assert_eq!(choose(ALL, v, p, m, program), key(v, p, m, program));
        }
        for v in [
            WorldShaderVariantKey {
                ray_traced_shadows: true,
                ..v
            },
            WorldShaderVariantKey {
                program_mode: WorldProgramMode::Specialized,
                ..v
            },
        ] {
            assert_eq!(choose(ALL, v, p, m, program), key(v, p, m, program));
        }
        for p in [
            PipelineKey {
                auto_sprite: true,
                ..p
            },
            PipelineKey {
                legacy_srgb_three_stage: true,
                ..p
            },
            PipelineKey {
                additive_fusion_count: 2,
                ..p
            },
            crate::renderer::world::pipelines::ocean_pipeline_key(),
        ] {
            assert_eq!(choose(ALL, v, p, m, program), key(v, p, m, program));
        }
        for flags_w in [
            MATERIAL_FLAG_GLASS,
            MATERIAL_FLAG_BAKED_ADDITIVE,
            MATERIAL_FLAG_VANILLA_WATER_WAKE,
        ] {
            let m = MaterialFragmentKey::from_material([0, 0, m.flags, flags_w], 0.5);
            assert_eq!(choose(ALL, v, p, m, program), key(v, p, m, program));
        }
    }
}
