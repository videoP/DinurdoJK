//! Native Vulkan input for ordinary BSP fragments.
use super::{
    CACHE_ROOT, cache_id, cache_write_lock, hex_id, module, persist_cache, read_words,
    validate_khronos,
};
use super::super::programs::{GeneratedInterface, braced_body};
use crate::renderer::{MaterialFragmentKey, WorldShaderVariantKey};
use naga::back::spv::BindingMap;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt::Write,
    sync::OnceLock,
};

const COMPAT: &str = include_str!("../../shader_modules/slang/bsp/full_compat.slang");
const PROFILE: &str = "spirv_1_3";
const FLAGS: &[&str] = &[
    "-emit-spirv-directly", "-fvk-use-entrypoint-name", "-fvk-use-gl-layout",
    "-matrix-layout-row-major", "-O2",
];
const VERSION: &str = "2026.8";

#[derive(Clone, Copy)]
pub(super) enum FragmentSource {
    Encoded,
    Enhanced,
    Lean,
    RtEnhanced(bool),
    RtLean(bool),
    Generated(WorldShaderVariantKey, MaterialFragmentKey),
}

impl FragmentSource {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Encoded => "encoded",
            Self::Enhanced => "enhanced",
            Self::Lean => "lean",
            Self::RtEnhanced(false) => "rt-enhanced-scalar",
            Self::RtEnhanced(true) => "rt-enhanced-glass",
            Self::RtLean(false) => "rt-lean-scalar",
            Self::RtLean(true) => "rt-lean-glass",
            Self::Generated(..) => "generated",
        }
    }

    fn is_rt(self) -> bool {
        matches!(self, Self::RtEnhanced(_) | Self::RtLean(_))
    }

    fn profile(self) -> &'static str {
        if self.is_rt() { "spirv_1_4" } else { PROFILE }
    }
}

struct Source {
    text: String,
    digest: [u8; 32],
    override_types: BTreeMap<&'static str, &'static str>,
}

fn make_source(template: &'static str) -> Source {
    let override_types = template.lines().filter_map(|line| {
        let (declaration, initializer) = line.strip_prefix("static const ")?.split_once(" = DJK_")?;
        let (ty, name) = declaration.split_once(' ')?;
        (initializer.strip_suffix(';')? == name).then_some((name, ty))
    }).collect();
    let text = template.replace("#include \"full_compat.slang\"", COMPAT);
    Source { digest: Sha256::digest(text.as_bytes()).into(), text, override_types }
}

fn private_snow() -> bool {
    jka_ninja::snow_material_wgsl(jka_ninja::SnowProfile::Minimal).is_some()
}

fn rt_source(route: FragmentSource, glass: bool) -> &'static Source {
    static ENHANCED_SCALAR: OnceLock<Source> = OnceLock::new();
    static ENHANCED_GLASS: OnceLock<Source> = OnceLock::new();
    static LEAN_SCALAR: OnceLock<Source> = OnceLock::new();
    static LEAN_GLASS: OnceLock<Source> = OnceLock::new();
    let enhanced = matches!(route, FragmentSource::RtEnhanced(_));
    let slot = match (enhanced, glass) {
        (true, false) => &ENHANCED_SCALAR,
        (true, true) => &ENHANCED_GLASS,
        (false, false) => &LEAN_SCALAR,
        (false, true) => &LEAN_GLASS,
    };
    slot.get_or_init(|| make_source(match (enhanced, glass, private_snow()) {
        (true, false, false) => include_str!("../../shader_modules/slang/bsp/rt_enhanced_scalar_public.slang"),
        (true, false, true) => include_str!("../../shader_modules/slang/bsp/rt_enhanced_scalar_private.slang"),
        (true, true, false) => include_str!("../../shader_modules/slang/bsp/rt_enhanced_glass_public.slang"),
        (true, true, true) => include_str!("../../shader_modules/slang/bsp/rt_enhanced_glass_private.slang"),
        (false, false, false) => include_str!("../../shader_modules/slang/bsp/rt_lean_scalar_public.slang"),
        (false, false, true) => include_str!("../../shader_modules/slang/bsp/rt_lean_scalar_private.slang"),
        (false, true, false) => include_str!("../../shader_modules/slang/bsp/rt_lean_glass_public.slang"),
        (false, true, true) => include_str!("../../shader_modules/slang/bsp/rt_lean_glass_private.slang"),
    }))
}

fn source(route: FragmentSource) -> &'static Source {
    static ENCODED: OnceLock<Source> = OnceLock::new();
    static ENHANCED: OnceLock<Source> = OnceLock::new();
    static LEAN: OnceLock<Source> = OnceLock::new();
    let slot = match route {
        FragmentSource::Encoded => &ENCODED,
        FragmentSource::Enhanced => &ENHANCED,
        FragmentSource::Lean | FragmentSource::Generated(..) => &LEAN,
        FragmentSource::RtEnhanced(glass) | FragmentSource::RtLean(glass) => return rt_source(route, glass),
    };
    slot.get_or_init(|| {
        let template = match (route, private_snow()) {
            (FragmentSource::Encoded, true) => include_str!("../../shader_modules/slang/bsp/full_encoded_private.slang"),
            (FragmentSource::Encoded, false) => include_str!("../../shader_modules/slang/bsp/full_encoded_public.slang"),
            (FragmentSource::Enhanced, true) => include_str!("../../shader_modules/slang/bsp/full_enhanced_private.slang"),
            (FragmentSource::Enhanced, false) => include_str!("../../shader_modules/slang/bsp/full_enhanced_public.slang"),
            (FragmentSource::Lean | FragmentSource::Generated(..), true) => include_str!("../../shader_modules/slang/bsp/full_lean_private.slang"),
            (FragmentSource::Lean | FragmentSource::Generated(..), false) => include_str!("../../shader_modules/slang/bsp/full_lean_public.slang"),
            _ => unreachable!("RT sources have a separate cache"),
        };
        make_source(template)
    })
}

fn generated_fragment(
    template: &str, v: WorldShaderVariantKey, material: MaterialFragmentKey,
) -> Result<String, String> {
    let interface = GeneratedInterface::new(v, material);
    let mut source = template.to_owned();
    if interface.has_wave {
        // Read the flat result of the existing vertex waveform evaluator.
        let definition = "float4 apply_wave_gens(float4 color) {";
        let wave_call = "wave = rgb_wave_glow(material.wave_funcs.x, material.wave_rgb, shader_stage_time());";
        if !source.contains(definition) || !source.contains(wave_call) {
            return Err("generated Slang waveform anchors missing".into());
        }
        source = source.replacen(definition, "float4 vertex_wave_gens(float4 color) {", 1)
            .replace(wave_call, "wave = generated_wave_color.x;")
            .replacen(
                "float4 apply_wave_gens(float4 color);",
                "static float4 generated_wave_color = float4(0.0);\nfloat4 apply_wave_gens(float4 color);",
                1,
            );
        source.push_str("
float4 apply_wave_gens(float4 color) {
    if ((material_flags() & MATERIAL_FLAG_RGB_WAVE) != 0u)
        color = float4(generated_wave_color.rgb, color.a);
    if ((material_flags() & MATERIAL_FLAG_ALPHA_WAVE) != 0u)
        color.a = generated_wave_color.a;
    return color;
}
");
    }
    let (entry, input_type) = if interface.enhanced {
        (if v.legacy_fog { "fs_main_legacy_fog" } else { "fs_main" }, "VertexOut")
    } else {
        ("fs_world_minimal", "MinimalVertexOut")
    };
    let signature = format!("float4 {entry}({input_type} input) : SV_Target0 {{");
    let body = source.split_once(&signature).and_then(|(_, body)| braced_body(body))
        .ok_or_else(|| format!("generated Slang body missing: {entry}"))?;
    let mut generated = String::from("\nstruct GeneratedVertexOut {\n    float4 clip_position : SV_Position;\n");
    for (location, &(name, ty)) in interface.fields.iter().enumerate() {
        let qualifier = if GeneratedInterface::flat(name, ty) { "nointerpolation " } else { "" };
        let ty = match ty {
            "f32" => "float",
            "u32" => "uint",
            "vec2<f32>" => "float2",
            "vec3<f32>" => "float3",
            "vec4<f32>" => "float4",
            _ => return Err(format!("unsupported generated Slang varying type: {ty}")),
        };
        let _ = writeln!(generated, "    [[vk::location({location})]] {qualifier}{ty} {name} : TEXCOORD{location};");
    }
    generated.push_str("};\n[shader(\"fragment\")]\nfloat4 fs_generated(GeneratedVertexOut input) : SV_Target0 {\n");
    if interface.has_wave {
        generated.push_str("    generated_wave_color = input.wave_color;\n");
    }
    if interface.enhanced {
        generated.push_str("    VertexOut surface = (VertexOut)0;\n    surface.clip_position = input.clip_position;\n");
        for &(name, _) in &interface.fields {
            if name != "wave_color" {
                let _ = writeln!(generated, "    surface.{name} = input.{name};");
            }
        }
        generated.push_str(&body.replace("input.", "surface.").replace("shade_surface(input)", "shade_surface(surface)"));
    } else {
        let position = if interface.needs_position { "input.world_position" } else { "float3(0.0)" };
        let ao = if v.static_bsp_ao { "input.sky_dir_ao.w" } else { "1.0" };
        let mut body = body.replace("input.world_ao.xyz", position).replace("input.world_ao.w", ao);
        if !interface.needs_color {
            body = body.replace("input.color", "float4(1.0)");
        }
        if !interface.needs_lm {
            body = body.replace("input.lightmap_uv", "float2(-1.0)");
        }
        generated.push_str(&body);
    }
    generated.push_str("\n}\n");
    source.push_str(&generated);
    Ok(source)
}

fn definitions(source: &Source, constants: &[(&str, f64)]) -> Result<BTreeMap<String, String>, String> {
    let mut defines = BTreeMap::new();
    for &(name, value) in constants {
        let Some(&ty) = source.override_types.get(name) else {
            continue; // The selected template does not declare this override.
        };
        let value = match ty {
            "bool" if value == 0.0 || value == 1.0 => (value != 0.0).to_string(),
            "uint" if value == f64::from(value as u32) => format!("{}u", value as u32),
            "int" if value == f64::from(value as i32) => (value as i32).to_string(),
            "float" if value.is_finite() => format!("{value:e}"),
            _ => return Err(format!("invalid Slang override {name} ({ty}): {value}")),
        };
        defines.insert(format!("DJK_{name}"), value);
    }
    Ok(defines)
}

// Remap the actual active descriptors in the emitted entry. The HAL packs
// sparse logical bindings into consecutive physical Vulkan descriptor slots.
fn remap_bindings(words: &mut [u32], map: &BindingMap) -> Result<(), String> {
    let mut descriptors = BTreeMap::<u32, (Option<usize>, Option<usize>)>::new();
    let mut offset = 5;
    while offset < words.len() {
        let instruction = words[offset];
        let count = (instruction >> 16) as usize;
        if count == 0 || offset + count > words.len() {
            return Err("malformed Slang SPIR-V instruction".into());
        }
        if instruction & 0xffff == 71 && count == 4 { // OpDecorate
            match words[offset + 2] {
                33 => descriptors.entry(words[offset + 1]).or_default().1 = Some(offset + 3),
                34 => descriptors.entry(words[offset + 1]).or_default().0 = Some(offset + 3),
                _ => {}
            }
        }
        offset += count;
    }
    for (group, binding) in descriptors.into_values() {
        let (Some(group), Some(binding)) = (group, binding) else {
            return Err("incomplete Slang SPIR-V descriptor decoration".into());
        };
        let logical = naga::ResourceBinding { group: words[group], binding: words[binding] };
        let physical = map.get(&logical)
            .ok_or_else(|| format!("Slang descriptor missing from BSP layout: {logical:?}"))?;
        words[group] = physical.descriptor_set;
        words[binding] = physical.binding;
    }
    Ok(())
}

fn validate_fragment(words: &[u32], route: FragmentSource) -> Result<(), String> {
    if !route.is_rt() {
        return validate_khronos(words);
    }
    use spirv_tools::{val::Validator, TargetEnv};
    spirv_tools::val::create(Some(TargetEnv::Vulkan_1_2)).validate(words, None)
        .map_err(|error| format!("RT Khronos spirv-val (Vulkan 1.2): {error:?}"))
}

pub(super) fn prepare(
    device: &wgpu::Device, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
) -> Result<wgpu::ShaderModule, String> {
    let source = source(route);
    let defines = definitions(source, constants)?;
    let (text, source_digest) = match route {
        FragmentSource::Generated(variant, material) => {
            let generated = generated_fragment(&source.text, variant, material)?;
            let digest = Sha256::digest(generated.as_bytes()).into();
            (Cow::Owned(generated), digest)
        }
        _ => (Cow::Borrowed(source.text.as_str()), source.digest),
    };
    let mut identity = Sha256::new();
    identity.update(b"dinurdojk/slang-encoded-vulkan-remap-dll-v2\0");
    identity.update(VERSION.as_bytes());
    identity.update(route.profile().as_bytes());
    if route.is_rt() {
        identity.update(b"\0rt-world-v1\0");
        identity.update(route.name().as_bytes());
    }
    identity.update([0]);
    for flag in FLAGS {
        identity.update(flag.as_bytes());
        identity.update([0]);
    }
    identity.update(entry.as_bytes());
    identity.update(source_digest);
    for (name, value) in &defines {
        identity.update(name.as_bytes());
        identity.update([0]);
        identity.update(value.as_bytes());
        identity.update([0]);
    }
    let digest = cache_id(&identity.finalize().into(), "", &[], 5, Some(map));
    let path = CACHE_ROOT.get().map(|root| root.join(format!("{}.spv", hex_id(&digest))));
    let (words, hit) = {
        let _lock = cache_write_lock(&digest);
        let existing = path.as_ref().and_then(|path| read_words(path, &digest))
            .filter(|words| validate_fragment(words, route).is_ok());
        if let Some(words) = existing {
            (words, true)
        } else {
            let binary = crate::slang_runtime::compile_fragment(&text, entry, &defines, FLAGS, route.profile(), VERSION)?;
            if binary.len() < 20 || binary.len() % 4 != 0 {
                return Err("unaligned or truncated Slang SPIR-V".into());
            }
            let mut words: Vec<u32> = binary.chunks_exact(4)
                .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
            remap_bindings(&mut words, map)?;
            validate_fragment(&words, route)?;
            if let Some(path) = &path {
                persist_cache(path, &digest, words.iter().flat_map(|word| word.to_le_bytes()).collect());
            }
            (words, false)
        }
    };
    let module = module(device, words, entry, 3)?;
    if crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[WORLD SLANG FRAGMENT] route={} entry={entry} shader_cache_hit={hit}", route.name());
    }
    Ok(module)
}
