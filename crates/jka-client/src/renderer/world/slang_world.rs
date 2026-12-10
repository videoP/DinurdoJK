//! Slang SPIR-V input for BSP world and sky stages (native Vulkan or validated DX12 bridge).
use super::{
    CACHE_ROOT, cache_write_lock, hex_id, module, persist_cache, read_words,
    validate_khronos, dx12_slang_bridge_enabled, dx12_bridge_module, logical_binding_map,
};
use super::super::programs::{GeneratedInterface, braced_body};
use crate::slang_runtime::Stage;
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
    /// `fs_sky` / `fs_sky_outer`; true selects the enhanced composition.
    Sky(bool),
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
            Self::Sky(true) => "sky-enhanced",
            Self::Sky(false) => "sky-lean",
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

/// The Ninja snow compositions live in the private repository; builds without
/// it use the checked-in public template.
fn snow_template(private: jka_ninja::SnowWorldSlang, public: &'static str) -> &'static str {
    jka_ninja::snow_world_slang(private).unwrap_or(public)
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
    use jka_ninja::SnowWorldSlang as Snow;
    slot.get_or_init(|| make_source(match (enhanced, glass) {
        (true, false) => snow_template(Snow::RtEnhancedScalar, include_str!("../../shader_modules/slang/bsp/rt_enhanced_scalar_public.slang")),
        (true, true) => snow_template(Snow::RtEnhancedGlass, include_str!("../../shader_modules/slang/bsp/rt_enhanced_glass_public.slang")),
        (false, false) => snow_template(Snow::RtLeanScalar, include_str!("../../shader_modules/slang/bsp/rt_lean_scalar_public.slang")),
        (false, true) => snow_template(Snow::RtLeanGlass, include_str!("../../shader_modules/slang/bsp/rt_lean_glass_public.slang")),
    }))
}

/// Sky entries reach no Ninja code, so public and private builds share them.
/// Regenerate with `shader_modules/slang/bsp/generate_sky.py`.
fn sky_source(enhanced: bool) -> &'static Source {
    static ENHANCED: OnceLock<Source> = OnceLock::new();
    static LEAN: OnceLock<Source> = OnceLock::new();
    if enhanced {
        ENHANCED.get_or_init(|| make_source(include_str!("../../shader_modules/slang/bsp/sky_enhanced.slang")))
    } else {
        LEAN.get_or_init(|| make_source(include_str!("../../shader_modules/slang/bsp/sky_lean.slang")))
    }
}

fn source(route: FragmentSource) -> &'static Source {
    static ENCODED: OnceLock<Source> = OnceLock::new();
    static ENHANCED: OnceLock<Source> = OnceLock::new();
    static LEAN: OnceLock<Source> = OnceLock::new();
    let slot = match route {
        FragmentSource::Encoded => &ENCODED,
        FragmentSource::Enhanced => &ENHANCED,
        FragmentSource::Lean | FragmentSource::Generated(..) => &LEAN,
        FragmentSource::Sky(enhanced) => return sky_source(enhanced),
        FragmentSource::RtEnhanced(glass) | FragmentSource::RtLean(glass) => return rt_source(route, glass),
    };
    use jka_ninja::SnowWorldSlang as Snow;
    slot.get_or_init(|| {
        let template = match route {
            FragmentSource::Encoded => snow_template(Snow::Encoded, include_str!("../../shader_modules/slang/bsp/full_encoded_public.slang")),
            FragmentSource::Enhanced => snow_template(Snow::Enhanced, include_str!("../../shader_modules/slang/bsp/full_enhanced_public.slang")),
            FragmentSource::Lean | FragmentSource::Generated(..) => snow_template(Snow::Lean, include_str!("../../shader_modules/slang/bsp/full_lean_public.slang")),
            _ => unreachable!("sky and RT sources have separate caches"),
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
        if !interface.fields.iter().any(|&(name, _)| name == "static_ao_uv") {
            body = body.replace("input.static_ao_uv", "float2(-1.0)");
        }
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

/// The vertex half of a generated material, appended to the same module text
/// `fs_generated` is built from. Mirrors `programs::generated_source`.
fn generated_vertex(
    template: &str, v: WorldShaderVariantKey, material: MaterialFragmentKey,
) -> Result<String, String> {
    let interface = GeneratedInterface::new(v, material);
    let mut source = generated_fragment(template, v, material)?;
    let mut vertex = String::from("[shader(\"vertex\")]\nGeneratedVertexOut vs_generated(\n    VertexIn input,\n");
    if interface.baked {
        vertex.push_str("    [[vk::location(6)]] uint legacy_dlight_surface_id : TEXCOORD6,\n");
    }
    vertex.push_str("    uint instance_index : SV_VulkanInstanceID,\n    uint vertex_index : SV_VulkanVertexID) {\n    GeneratedVertexOut output = (GeneratedVertexOut)0;\n");
    if interface.enhanced {
        let surface_id = if interface.baked { "legacy_dlight_surface_id" } else { "0xffffffffu" };
        let _ = writeln!(vertex, "    VertexOut surface = world_vertex(input, instance_index, {surface_id});\n    output.clip_position = surface.clip_position;");
        for &(name, _) in &interface.fields {
            if name != "wave_color" {
                let _ = writeln!(vertex, "    output.{name} = surface.{name};");
            }
        }
    } else {
        vertex.push_str("    output.clip_position = mul(float4(input.position, 1.0), camera.view_proj);\n    output.uv = generated_uv(input);\n");
        if interface.needs_lm {
            vertex.push_str("    output.lightmap_uv = input.lightmap_uv;\n");
        }
        if interface.needs_color {
            vertex.push_str("    output.color = input.color;\n    if ((material_flags_w() & MATERIAL_FLAG_WORLD_SPECULAR_ALPHA) != 0u)\n        output.color.a = world_specular_alpha(input.position, input.normal, camera.camera_pos_time.xyz);\n");
        }
        if interface.needs_position {
            vertex.push_str("    output.world_position = input.position;\n");
        }
        if v.static_bsp_ao {
            vertex.push_str("    output.sky_dir_ao = float4(float3(0.0), input.static_ao);\n");
        }
    }
    if interface.fields.iter().any(|&(name, _)| name == "static_ao_uv") {
        vertex.push_str("    float2 ao_uv = static_ao_vertex_uv(vertex_index, instance_index);\n    if (ao_uv.x >= 0.0) {\n        output.static_ao_uv = ao_uv;\n        output.sky_dir_ao.w = 3.0;\n    }\n");
    }
    if interface.has_wave {
        vertex.push_str("    output.wave_color = vertex_wave_gens(float4(1.0));\n");
    }
    vertex.push_str("    return output;\n}\n");
    source.push_str(&vertex);
    Ok(source)
}

/// The templates number vertices with `SV_InstanceID` / `SV_VertexID`, which
/// subtract the draw's base. WGSL's builtins include it.
fn vulkan_indices(text: &str) -> String {
    text.replace(": SV_InstanceID", ": SV_VulkanInstanceID")
        .replace(": SV_VertexID", ": SV_VulkanVertexID")
}

/// Slang drops `[[vk::invariant]]`, so decorate the position output here:
/// world passes with an Equal depth test must rasterize identical depths.
fn decorate_invariant_position(words: &mut Vec<u32>) -> Result<(), String> {
    const DECORATE: u32 = 71;
    const INVARIANT: u32 = 18;
    const BUILTIN: u32 = 11;
    const POSITION: u32 = 0;
    let mut offset = 5;
    while offset < words.len() {
        let count = (words[offset] >> 16) as usize;
        if count == 0 || offset + count > words.len() {
            return Err("malformed Slang SPIR-V instruction".into());
        }
        if words[offset] & 0xffff == DECORATE && count == 4
            && words[offset + 2] == BUILTIN && words[offset + 3] == POSITION
        {
            let decoration = [(3 << 16) | DECORATE, words[offset + 1], INVARIANT];
            words.splice(offset + count..offset + count, decoration);
            return Ok(());
        }
        offset += count;
    }
    Err("Slang vertex SPIR-V has no position output".into())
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
pub(super) fn remap_bindings(words: &mut [u32], map: &BindingMap) -> Result<(), String> {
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
    prepare_stage(device, Stage::Fragment, route, entry, constants, map)
}

/// A vertex entry from the same templates as the fragment route.
pub(super) fn prepare_vertex(
    device: &wgpu::Device, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
) -> Result<wgpu::ShaderModule, String> {
    prepare_stage(device, Stage::Vertex, route, entry, constants, map)
}

fn prepare_stage(
    device: &wgpu::Device, stage: Stage, route: FragmentSource, entry: &str,
    constants: &[(&str, f64)], map: &BindingMap,
) -> Result<wgpu::ShaderModule, String> {
    let bridge = dx12_slang_bridge_enabled(device);
    let logical_map;
    let map = if bridge { logical_map = logical_binding_map(map); &logical_map } else { map };
    let vertex = matches!(stage, Stage::Vertex);
    let source = source(route);
    let defines = definitions(source, constants)?;
    let text = match route {
        FragmentSource::Generated(variant, material) if vertex => {
            Cow::Owned(vulkan_indices(&generated_vertex(&source.text, variant, material)?))
        }
        FragmentSource::Generated(variant, material) => {
            Cow::Owned(generated_fragment(&source.text, variant, material)?)
        }
        _ if vertex => Cow::Owned(vulkan_indices(&source.text)),
        _ => Cow::Borrowed(source.text.as_str()),
    };
    let source_digest: [u8; 32] = match &text {
        Cow::Owned(text) => Sha256::digest(text.as_bytes()).into(),
        Cow::Borrowed(_) => source.digest,
    };
    // Key only the Slang compiler's own inputs. The descriptor remap below is
    // a cheap word patch applied per load, so a BSP layout change elsewhere in
    // the renderer must not invalidate the Slang output. Entries store the
    // unmapped Slang output (v3); v2 entries stored remapped words.
    let mut identity = Sha256::new();
    identity.update(b"dinurdojk/slang-encoded-vulkan-unmapped-v3\0");
    if vertex {
        identity.update(b"vertex-invariant-v1\0");
    }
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
    let digest: [u8; 32] = identity.finalize().into();
    // One file per shader variant, whatever its source says today: `digest`
    // (which covers the source) is checked inside the file, so a source change
    // overwrites the entry instead of adding another one beside it.
    let slot = slot_digest(route, entry, &defines);
    let id = hex_id(&slot);
    let root = CACHE_ROOT.get().map(|root| root.join("slang"));
    let path = root.as_ref().map(|root| root.join(format!("{id}.spv")));
    let (words, hit) = {
        let _lock = cache_write_lock(&slot);
        let existing = path.as_ref().and_then(|path| read_words(path, &digest))
            .and_then(|mut words| {
                remap_bindings(&mut words, map).ok()?;
                validate_fragment(&words, route).is_ok().then_some(words)
            });
        if let Some(words) = existing {
            (words, true)
        } else {
            let binary = crate::slang_runtime::compile_stage(&text, entry, stage, &defines, FLAGS, route.profile(), VERSION)?;
            if binary.len() < 20 || binary.len() % 4 != 0 {
                return Err("unaligned or truncated Slang SPIR-V".into());
            }
            let mut words: Vec<u32> = binary.chunks_exact(4)
                .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
            if vertex {
                decorate_invariant_position(&mut words)?;
            }
            let unmapped: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
            remap_bindings(&mut words, map)?;
            validate_fragment(&words, route)?;
            if let (Some(root), Some(path)) = (&root, &path) {
                if !vertex && !bridge {
                    retire_replaced(path, &unmapped, map);
                }
                persist_cache(path, &digest, unmapped);
                report_miss(root, &id, &miss_record(route, entry, &source_digest, &defines));
            }
            (words, false)
        }
    };
    let module = if bridge { dx12_bridge_module(device, words, entry)? }
        else { module(device, words, entry, 3)? };
    if crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[WORLD SLANG {}] route={} entry={entry} shader_cache_hit={hit}",
            if vertex { "VERTEX" } else { "FRAGMENT" }, route.name());
    }
    Ok(module)
}

/// Everything that selects a shader variant, excluding anything an edit to the
/// shader or compiler setup changes.
fn slot_digest(route: FragmentSource, entry: &str, defines: &BTreeMap<String, String>) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(b"dinurdojk/slang-slot-v1\0");
    for part in [route.name(), route.profile(), entry] {
        sha.update(part.as_bytes());
        sha.update([0]);
    }
    if let FragmentSource::Generated(variant, material) = route {
        sha.update(format!("{variant:?}{material:?}").as_bytes());
        sha.update([0]);
    }
    for (name, value) in defines {
        sha.update(name.as_bytes());
        sha.update([0]);
        sha.update(value.as_bytes());
        sha.update([0]);
    }
    sha.finalize().into()
}

/// A recompile is about to overwrite `path`. If the output changed, the driver
/// pipelines built from the old output are dead, so drop them. An edit that
/// compiles to the same words keeps them.
fn retire_replaced(path: &std::path::Path, unmapped: &[u8], map: &BindingMap) {
    // The trailing 32 bytes are the old identity's checksum.
    let Ok(old) = std::fs::read(path) else { return };
    let Some(old) = old.len().checked_sub(32).map(|len| &old[..len]) else { return };
    if old == unmapped || old.len() < 20 || old.len() % 4 != 0 {
        return;
    }
    let mut words: Vec<u32> = old.chunks_exact(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap())).collect();
    if remap_bindings(&mut words, map).is_err() {
        return;
    }
    #[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
    wgpu::hal::vulkan::djk_retire_fragment_spirv(&words);
}

/// Readable cache-key inputs, written beside each entry as `<id>.key`.
fn miss_record(
    route: FragmentSource, entry: &str, source_digest: &[u8; 32], defines: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut lines = vec![
        format!("route={}", route.name()),
        format!("entry={entry}"),
        format!("profile={}", route.profile()),
        format!("slang={VERSION}"),
        format!("flags={}", FLAGS.join(" ")),
        format!("source={}", &hex_id(source_digest)[..16]),
    ];
    lines.extend(defines.iter().map(|(name, value)| format!("{name}={value}")));
    lines
}

/// Log which key input differs from the entry this one replaces, so a release
/// that misses names its cause in latest.log. Runs only on a miss (a real Slang
/// compile follows anyway).
fn report_miss(root: &std::path::Path, id: &str, record: &[String]) {
    fn fields<'a>(lines: impl Iterator<Item = &'a str>) -> BTreeMap<&'a str, &'a str> {
        lines.filter_map(|line| line.split_once('=')).collect()
    }
    let current = fields(record.iter().map(String::as_str));
    let key = root.join(format!("{id}.key"));
    let previous = std::fs::read_to_string(&key).ok();
    let _ = std::fs::write(key, record.join("\n"));
    let cause = match previous {
        None => "new shader variant".to_owned(),
        Some(text) => {
            let other = fields(text.lines());
            let changed: Vec<_> = current.keys().chain(other.keys())
                .collect::<std::collections::BTreeSet<_>>().into_iter()
                .filter(|name| other.get(*name) != current.get(*name))
                .map(|name| format!("{name} {}->{}",
                    other.get(name).unwrap_or(&"-"), current.get(name).unwrap_or(&"-")))
                .collect();
            if changed.is_empty() {
                "same inputs as before (file missing or failed validation)".to_owned()
            } else {
                format!("changed: {}", changed.join("; "))
            }
        }
    };
    eprintln!("[SLANG CACHE MISS] {} {}: {cause}", record[0], record[1]);
    crate::logging::shader_event(crate::logging::ShaderEvent::CacheMiss,
        &format!("Slang {} {}: {cause}", record[0], record[1]));
}
