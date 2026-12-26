//! Slang implementation of the opaque JKA minimal world fragment recipes.
use crate::material_flags::*;
use crate::renderer::{MaterialFragmentKey, WorldShaderVariantKey};
use naga::{ResourceBinding, back::spv::BindingMap};
use std::sync::OnceLock;

include!(concat!(env!("DJK_SHADER_DIR"), "/slang_bsp_minimal.rs"));

// The Slang declarations consume prefixes of these renderer uniforms.
const _: () = {
    use crate::renderer::uniforms::{CameraUniform, MaterialUniform};
    assert!(std::mem::offset_of!(CameraUniform, render_flags) == 96);
    assert!(std::mem::offset_of!(MaterialUniform, header) == 0);
    assert!(std::mem::offset_of!(MaterialUniform, color) == 176);
};

const LIGHTMAP: u32 = MATERIAL_FLAG_IMPLICIT_LIGHTMAP | MATERIAL_FLAG_EXPLICIT_LIGHTMAP;
const SPECIALIZED: u32 = LIGHTMAP | MATERIAL_FLAG_RGB_VERTEX | MATERIAL_FLAG_RGB_ONE_MINUS_VERTEX
    | MATERIAL_FLAG_ALPHA_VERTEX | MATERIAL_FLAG_ALPHA_ONE_MINUS_VERTEX | MATERIAL_FLAG_RGB_WAVE
    | MATERIAL_FLAG_ALPHA_WAVE | MATERIAL_FLAG_LEGACY_SRGB;
const SPECIALIZED_W: u32 = MATERIAL_FLAG_VANILLA_WATER_WAKE | MATERIAL_FLAG_BAKED_ADDITIVE;

pub(super) fn recipe(
    variant: WorldShaderVariantKey,
    material: Option<MaterialFragmentKey>,
    entry: &str,
    constants: &[(&str, f64)],
    map: &BindingMap,
) -> Option<usize> {
    if entry != "fs_world_minimal"
        || !variant.minimal_entry_compatible()
        || variant.jk2_legacy_color || variant.legacy_fog || variant.jump_shade || variant.static_bsp_ao
        || !constants.contains(&("ENABLE_ALPHA_TEST", 0.0))
        || constants.contains(&("LEGACY_WORLD_ENCODED_BLEND", 1.0))
    {
        return None;
    }
    let key = material?;
    if key.flags_mask & SPECIALIZED != SPECIALIZED
        || key.flags & (SPECIALIZED & !LIGHTMAP) != 0
        || key.flags_mask & (MATERIAL_FLAG_HAS_LIGHTMAP | MATERIAL_FLAG_VERTEX_LIT) != 0
        || key.flags_w_mask & SPECIALIZED_W != SPECIALIZED_W
        || key.flags_w & SPECIALIZED_W != 0
        || key.flags_w_mask & MATERIAL_FLAG_ENCODED_MODULATION != 0
    {
        return None;
    }
    let recipe = match key.flags & LIGHTMAP {
        0 => 0,
        MATERIAL_FLAG_IMPLICIT_LIGHTMAP => 1,
        MATERIAL_FLAG_EXPLICIT_LIGHTMAP => 2,
        _ => return None,
    };

    // Passthrough uses physical Vulkan slots. Check the entire resource
    // contract of the Slang source against the registered WGPU layout.
    for (group, binding) in [(0, 0), (1, 0), (1, 1), (1, 2), (1, 3), (1, 4)] {
        let physical = map.get(&ResourceBinding { group, binding })?;
        if physical.descriptor_set != group || physical.binding != binding {
            return None;
        }
    }
    Some(recipe)
}

pub(super) fn words(recipe: usize) -> Option<&'static [u32]> {
    static WORDS: [OnceLock<Option<Vec<u32>>>; 3] = [const { OnceLock::new() }; 3];
    let modules = MODULES?;
    WORDS[recipe].get_or_init(|| {
        let words: Vec<u32> = modules[recipe].chunks_exact(4)
            .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
        match super::validate_khronos(&words) {
            Ok(()) => Some(words),
            Err(error) => {
                eprintln!("[WORLD SLANG FRAGMENT] recipe={recipe} rejected: {error}");
                None
            }
        }
    }).as_deref()
}

// Exact allowlist entries are `recipe sha256` lines, reviewed with DXIL
// validation, reflected ABI and mixed Naga-vertex pipeline evidence. Empty by
// default: a compiled but unreviewed binary must never reach passthrough.
#[cfg(windows)]
pub(super) fn dxil(recipe: usize) -> Option<&'static [u8]> {
    use sha2::{Digest, Sha256};
    let bytes = DXIL_MODULES.get(recipe).copied().flatten()?;
    if bytes.len() < 32 || &bytes[..4] != b"DXBC" ||
        u32::from_le_bytes(bytes[24..28].try_into().ok()?) as usize != bytes.len() {
        return None;
    }
    let digest = format!("{:x}", Sha256::digest(bytes));
    let approved = include_str!("../../shader_modules/materials/slang-bsp-dxil-approved.txt");
    approved.lines().any(|line| {
        let mut parts = line.split_whitespace();
        parts.next().and_then(|s| s.parse::<usize>().ok()) == Some(recipe)
            && parts.next() == Some(digest.as_str()) && parts.next().is_none()
    }).then_some(bytes)
}
