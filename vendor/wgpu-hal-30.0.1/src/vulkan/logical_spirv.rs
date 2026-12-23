//! DinurdoJK patch: passthrough SPIR-V that keeps its source binding numbers.
//!
//! wgpu numbers Vulkan bindings by their position in the bind group layout, so
//! ordinary passthrough callers must know that layout when they create the
//! module. A module whose header carries `DJK_LOGICAL_SPIRV_SCHEMA` instead
//! keeps the bindings it was written with; they are renumbered here from the
//! layout of the pipeline that uses it. Core has no reflection for passthrough
//! modules, so each resource is also checked against its layout entry: a
//! mismatch is a pipeline error instead of undefined behaviour on the GPU.

use alloc::{collections::BTreeMap, format, string::String, vec::Vec};

const STORAGE_BUFFER: u32 = 12;
const UNIFORM: u32 = 2;
const BUFFER_BLOCK: u32 = 3;
const NON_WRITABLE: u32 = 24;

pub(super) fn is_logical(words: &[u32]) -> bool {
    words.len() > 5 && words[4] == crate::DJK_LOGICAL_SPIRV_SCHEMA
}

#[derive(Default)]
struct Decorations {
    /// Word offsets of the literal operands.
    group: Option<usize>,
    binding: Option<usize>,
    non_writable: bool,
    buffer_block: bool,
}

/// Renumbered words, ready for `vkCreateShaderModule`.
pub(super) fn bind(
    logical: &[u32],
    layout: &super::PipelineLayout,
    stage: wgt::ShaderStages,
) -> Result<Vec<u32>, String> {
    let mut words = logical.to_vec();
    words[4] = 0;

    let mut decorations = BTreeMap::<u32, Decorations>::new();
    let mut types = BTreeMap::<u32, &[u32]>::new();
    let mut variables = Vec::new();
    let mut offset = 5;
    while offset < logical.len() {
        let count = (logical[offset] >> 16) as usize;
        if count == 0 || offset + count > logical.len() {
            return Err("malformed SPIR-V instruction".into());
        }
        let instruction = &logical[offset..offset + count];
        match (instruction[0] & 0xffff, &instruction[1..]) {
            (71, [target, kind, ..]) => {
                let entry = decorations.entry(*target).or_default();
                match *kind {
                    33 if count == 4 => entry.binding = Some(offset + 3),
                    34 if count == 4 => entry.group = Some(offset + 3),
                    NON_WRITABLE => entry.non_writable = true,
                    BUFFER_BLOCK => entry.buffer_block = true,
                    _ => {}
                }
            }
            // Slang marks read-only buffers on the block's member.
            (72, [target, _, NON_WRITABLE, ..]) => {
                decorations.entry(*target).or_default().non_writable = true;
            }
            (19..=39 | 5341, [id, ..]) => {
                types.insert(*id, instruction);
            }
            (59, [pointer, id, class, ..]) => variables.push((*pointer, *id, *class)),
            (54, _) => break, // OpFunction: no more globals
            _ => {}
        }
        offset += count;
    }

    for (pointer, id, class) in variables {
        let Some(decoration) = decorations.get(&id) else { continue };
        let (group_at, binding_at) = match (decoration.group, decoration.binding) {
            (Some(group), Some(binding)) => (group, binding),
            (None, None) => continue, // inputs, outputs, workgroup memory
            _ => return Err("resource without both a group and a binding".into()),
        };
        let resource = naga::ResourceBinding { group: logical[group_at], binding: logical[binding_at] };
        let at = format!("@group({}) @binding({})", resource.group, resource.binding);
        let (Some(physical), Some(entry)) = (
            layout.binding_map.get(&resource),
            layout.entries.iter().find(|(group, entry)| *group == resource.group && entry.binding == resource.binding)
                .map(|(_, entry)| entry),
        ) else {
            return Err(format!("{at} is used by the shader but missing from the pipeline layout"));
        };
        if !entry.visibility.contains(stage) {
            return Err(format!("{at} is not visible to {stage:?}"));
        }
        let pointee = types.get(&pointer).and_then(|ty| ty.get(3)).copied()
            .ok_or_else(|| format!("{at} has no pointer type"))?;
        let ty = types.get(&pointee).copied().ok_or_else(|| format!("{at} has no type"))?;
        let block = decorations.get(&pointee);
        let writable = !decoration.non_writable && !block.is_some_and(|d| d.non_writable);
        let storage = class == STORAGE_BUFFER
            || (class == UNIFORM && block.is_some_and(|d| d.buffer_block));
        if entry.count.is_some() || !matches(ty, &types, storage, writable, entry.ty) {
            return Err(format!("{at} does not match its layout entry {:?}", entry.ty));
        }
        words[group_at] = physical.descriptor_set;
        words[binding_at] = physical.binding;
    }
    Ok(words)
}

fn matches(
    ty: &[u32],
    types: &BTreeMap<u32, &[u32]>,
    storage: bool,
    writable: bool,
    layout: wgt::BindingType,
) -> bool {
    use wgt::{BindingType as B, BufferBindingType as Buffer, TextureViewDimension as D};
    // (Dim, Arrayed) operands of OpTypeImage.
    let dimension = |view: D| match view {
        D::D1 => (0, 0),
        D::D2 => (1, 0),
        D::D2Array => (1, 1),
        D::D3 => (2, 0),
        D::Cube => (3, 0),
        D::CubeArray => (3, 1),
    };
    match (ty[0] & 0xffff, layout) {
        (30, B::Buffer { ty: Buffer::Uniform, .. }) => !storage,
        (30, B::Buffer { ty: Buffer::Storage { read_only }, .. }) => storage && !(writable && read_only),
        (26, B::Sampler(_)) => true,
        (5341, B::AccelerationStructure { .. }) => true,
        (25, layout) if ty.len() >= 9 => {
            // OpTypeImage: result, sampled type, dim, depth, arrayed, ms, sampled, format.
            let shape = (ty[3], ty[5]);
            let (multisampled, sampled, format) = (ty[6] == 1, ty[7], ty[8]);
            // OpTypeFloat, or OpTypeInt with its signedness.
            let scalar = types.get(&ty[2]).map(|scalar| (scalar[0] & 0xffff, scalar.get(3).copied()));
            match layout {
                B::Texture { sample_type, view_dimension, multisampled: layout_ms } => {
                    let scalar_matches = match sample_type {
                        wgt::TextureSampleType::Float { .. } | wgt::TextureSampleType::Depth =>
                            matches!(scalar, Some((22, _))),
                        wgt::TextureSampleType::Sint => scalar == Some((21, Some(1))),
                        wgt::TextureSampleType::Uint => scalar == Some((21, Some(0))),
                    };
                    sampled == 1 && shape == dimension(view_dimension)
                        && multisampled == layout_ms && scalar_matches
                }
                B::StorageTexture { format: layout_format, view_dimension, .. } => {
                    // Only the formats this client's compute shaders declare; 0 is Unknown.
                    let expected = match layout_format {
                        wgt::TextureFormat::Rgba32Float => Some(1),
                        wgt::TextureFormat::Rgba16Float => Some(2),
                        wgt::TextureFormat::R32Float => Some(3),
                        wgt::TextureFormat::Rgba8Unorm => Some(4),
                        _ => None,
                    };
                    sampled == 2 && shape == dimension(view_dimension)
                        && (format == 0 || expected.is_none_or(|expected| expected == format))
                }
                _ => false,
            }
        }
        _ => false,
    }
}
