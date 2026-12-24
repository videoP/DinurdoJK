//! DinurdoJK patch: passthrough HLSL that keeps its source binding numbers.
//!
//! The DX12 counterpart of `vulkan/logical_spirv.rs`. Slang prints
//! `register(t5, space1)` for `@group(1) @binding(5)`, and the client wraps the
//! entry point so that its interface is named and ordered as Naga's
//! (`slang_hlsl.rs`). wgpu only knows the real registers, the sampler heap slots
//! and the locations the fragment stage reads once a pipeline is created, so
//! they are filled in here. Core has no reflection for passthrough modules;
//! each resource is checked against its layout entry, and a mismatch is a
//! pipeline error instead of undefined behaviour on the GPU.

use alloc::{collections::BTreeSet, format, string::String, vec::Vec};
use core::fmt::Write as _;
use naga::back::hlsl::FragmentInput;

/// Marks the module; the next line is `// inputs 0:centroid,3,...`, the locations it
/// reads with their interpolation modifiers.
pub const PREFIX: &str = "// DJK_LOGICAL_HLSL_V1\n";

pub(super) fn inputs(shader: &str) -> Option<Vec<FragmentInput>> {
    let inputs = shader.strip_prefix(PREFIX)?.lines().next()?.strip_prefix("// inputs")?;
    inputs.split(',').map(str::trim).filter(|input| !input.is_empty()).map(|input| {
        let (location, modifiers) = input.split_once(':').unwrap_or((input, ""));
        let has = |modifier: &str| modifiers.split_whitespace().any(|word| word == modifier);
        Some(FragmentInput {
            location: location.parse().ok()?,
            interpolation: if has("nointerpolation") {
                Some(naga::Interpolation::Flat)
            } else if has("noperspective") {
                Some(naga::Interpolation::Linear)
            } else {
                Some(naga::Interpolation::Perspective)
            },
            sampling: if has("centroid") {
                Some(naga::Sampling::Centroid)
            } else if has("sample") {
                Some(naga::Sampling::Sample)
            } else {
                None
            },
        })
    }).collect()
}

/// A vertex output declaration with the fragment stage's interpolation: DXC only
/// packs varyings of one mode into a register, so the stages must agree on it.
fn interpolated(line: &str, input: &FragmentInput) -> String {
    let interpolation = match input.interpolation {
        Some(naga::Interpolation::Flat | naga::Interpolation::PerVertex) => "nointerpolation ",
        Some(naga::Interpolation::Linear) => "noperspective ",
        Some(naga::Interpolation::Perspective) | None => "",
    };
    let sampling = match input.sampling {
        Some(naga::Sampling::Centroid) => "centroid ",
        Some(naga::Sampling::Sample) => "sample ",
        _ => "",
    };
    let mut out = format!("    {interpolation}{sampling}");
    for word in line.split_whitespace()
        .filter(|word| !matches!(*word, "nointerpolation" | "noperspective" | "linear" | "centroid" | "sample"))
    {
        out.push_str(word);
        out.push(' ');
    }
    out
}

pub(super) fn bind(
    shader: &str,
    options: &naga::back::hlsl::Options,
    entries: &[(u32, wgt::BindGroupLayoutEntry)],
    stage: wgt::ShaderStages,
    fragment_inputs: Option<&[FragmentInput]>,
) -> Result<String, String> {
    let shader = shader.strip_prefix(PREFIX).ok_or("not a logical HLSL module")?;
    let mut body = String::with_capacity(shader.len() + 1024);
    let (mut heap, mut comparison_heap) = (false, false);
    let mut sampler_groups = BTreeSet::new();
    for line in shader.lines() {
        // Outputs the fragment stage does not read would shift the registers of the rest.
        if let Some((_, location)) = line.split_once("//@out ") {
            let location: u32 = location.trim().parse().map_err(|_| "malformed output location")?;
            if let Some(inputs) = fragment_inputs {
                let Some(input) = inputs.iter().find(|input| input.location == location) else { continue };
                if line.contains(" : LOC") {
                    body.push_str(&interpolated(line, input));
                    body.push('\n');
                    continue;
                }
            }
        }
        let Some((declaration, register)) = line.split_once(": register(") else {
            body.push_str(line);
            body.push('\n');
            continue;
        };
        let malformed = || format!("malformed resource declaration: {line}");
        let (register, tail) = register.split_once(')').ok_or_else(malformed)?;
        let (register, space) = register.split_once(',').unwrap_or((register, "space0"));
        let class = register.chars().next().ok_or_else(malformed)?;
        let binding: u32 = register[1..].trim().parse().map_err(|_| malformed())?;
        let group: u32 = space.trim().strip_prefix("space").and_then(|n| n.parse().ok()).ok_or_else(malformed)?;
        let at = format!("@group({group}) @binding({binding})");
        let entry = entries.iter().find(|(g, entry)| *g == group && entry.binding == binding).map(|(_, entry)| entry);
        let physical = options.binding_map.get(&naga::ResourceBinding { group, binding });
        let (Some(entry), Some(physical)) = (entry, physical) else {
            return Err(format!("{at} is used by the shader but missing from the pipeline layout"));
        };
        if !entry.visibility.contains(stage) {
            return Err(format!("{at} is not visible to {stage:?}"));
        }
        if entry.count.is_some() || physical.binding_array_size.is_some() || declaration.contains('[')
            || physical.dynamic_storage_buffer_offsets_index.is_some()
        {
            return Err(format!("{at} is an array or has a dynamic storage offset"));
        }
        let declaration = declaration.trim();
        if !matches(declaration, class, entry.ty) {
            return Err(format!("{at} `{declaration}` does not match its layout entry {:?}", entry.ty));
        }
        if class == 's' {
            // wgpu keeps every sampler in one heap; the group's index buffer says where.
            let name = declaration.rsplit(char::is_whitespace).next().ok_or_else(malformed)?;
            let (ty, array) = if declaration.starts_with("SamplerComparisonState") {
                comparison_heap = true;
                ("SamplerComparisonState", "djkComparisonSamplerHeap")
            } else {
                heap = true;
                ("SamplerState", "djkSamplerHeap")
            };
            sampler_groups.insert(group);
            writeln!(body, "static const {ty} {name} = {array}[djkGroup{group}Samplers[{}]];", physical.register).unwrap();
            continue;
        }
        let declaration = match entry.ty {
            wgt::BindingType::StorageTexture { format, .. } => normalized(declaration, format),
            _ => declaration.into(),
        };
        writeln!(body, "{declaration} : register({class}{}, space{}){tail}", physical.register, physical.space).unwrap();
    }

    let mut out = String::with_capacity(body.len() + 512);
    if body.contains("_NagaConstants") {
        let target = options.special_constants_binding.as_ref().ok_or("pipeline layout has no draw constants")?;
        out.push_str("struct NagaConstants { int first_vertex; int first_instance; uint other; };\n");
        writeln!(out, "ConstantBuffer<NagaConstants> _NagaConstants: register(b{}, space{});", target.register, target.space).unwrap();
    }
    let heaps = &options.sampler_heap_target;
    if heap {
        writeln!(out, "SamplerState djkSamplerHeap[2048]: register(s{}, space{});",
            heaps.standard_samplers.register, heaps.standard_samplers.space).unwrap();
    }
    if comparison_heap {
        writeln!(out, "SamplerComparisonState djkComparisonSamplerHeap[2048]: register(s{}, space{});",
            heaps.comparison_samplers.register, heaps.comparison_samplers.space).unwrap();
    }
    for group in sampler_groups {
        let target = options.sampler_buffer_binding_map.get(&naga::back::hlsl::SamplerIndexBufferKey { group })
            .ok_or_else(|| format!("group {group} has no sampler index buffer"))?;
        writeln!(out, "StructuredBuffer<uint> djkGroup{group}Samplers : register(t{}, space{});", target.register, target.space).unwrap();
    }
    out.push_str(&body);
    Ok(out)
}

/// `RWTexture2D<float4 >` as Naga declares it for a normalized format.
fn normalized(declaration: &str, format: wgt::TextureFormat) -> String {
    use wgt::TextureFormat as F;
    let kind = match format {
        F::R8Unorm | F::Rg8Unorm | F::Rgba8Unorm | F::Bgra8Unorm | F::R16Unorm | F::Rg16Unorm | F::Rgba16Unorm
        | F::Rgb10a2Unorm => "unorm ",
        F::R8Snorm | F::Rg8Snorm | F::Rgba8Snorm | F::R16Snorm | F::Rg16Snorm | F::Rgba16Snorm => "snorm ",
        _ => return declaration.into(),
    };
    declaration.replacen("<float", &format!("<{kind}float"), 1)
}

fn matches(declaration: &str, class: char, layout: wgt::BindingType) -> bool {
    use wgt::{BindingType as B, BufferBindingType as Buffer, TextureSampleType as S, TextureViewDimension as D};
    let head = declaration.split(['<', ' ']).find(|word| *word != "globallycoherent").unwrap_or("");
    let scalar = declaration.split_once('<').map_or("", |(_, ty)| ty.trim_start());
    let dimension = |view: D| match view {
        D::D1 => "1D",
        D::D2 => "2D",
        D::D2Array => "2DArray",
        D::D3 => "3D",
        D::Cube => "Cube",
        D::CubeArray => "CubeArray",
    };
    match (class, layout) {
        ('b', B::Buffer { ty: Buffer::Uniform, .. }) => head == "cbuffer",
        ('t', B::Buffer { ty: Buffer::Storage { .. }, .. }) => head == "ByteAddressBuffer",
        ('u', B::Buffer { ty: Buffer::Storage { read_only: false }, .. }) => head == "RWByteAddressBuffer",
        ('s', B::Sampler(kind)) => {
            (head == "SamplerComparisonState") == (kind == wgt::SamplerBindingType::Comparison)
        }
        ('t', B::Texture { sample_type, view_dimension, multisampled }) => {
            let shape = head.strip_prefix("Texture").unwrap_or("");
            let shape_matches = if multisampled {
                view_dimension == D::D2 && shape == "2DMS"
            } else {
                shape == dimension(view_dimension)
            };
            shape_matches && match sample_type {
                S::Float { .. } | S::Depth => scalar.starts_with("float"),
                S::Sint => scalar.starts_with("int"),
                S::Uint => scalar.starts_with("uint"),
            }
        }
        ('t', B::AccelerationStructure { .. }) => head == "RaytracingAccelerationStructure",
        ('u', B::StorageTexture { view_dimension, .. }) => {
            head.strip_prefix("RWTexture") == Some(dimension(view_dimension))
        }
        _ => false,
    }
}

/// The inputs of a Naga fragment stage.
pub(super) fn naga_inputs(module: &naga::Module, entry: &str) -> Option<Vec<FragmentInput>> {
    let function = &module.entry_points.iter()
        .find(|ep| ep.name == entry && ep.stage == naga::ShaderStage::Fragment)?.function;
    let mut inputs = Vec::new();
    let mut add = |binding: &Option<naga::Binding>| {
        if let Some(naga::Binding::Location { location, interpolation, sampling, .. }) = *binding {
            inputs.push(FragmentInput { location, interpolation, sampling });
        }
    };
    for argument in &function.arguments {
        match module.types[argument.ty].inner {
            naga::TypeInner::Struct { ref members, .. } => members.iter().for_each(|member| add(&member.binding)),
            _ => add(&argument.binding),
        }
    }
    Some(inputs)
}
